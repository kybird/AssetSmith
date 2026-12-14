# 조사 — 오픈소스 로컬 이미지 생성 프론트엔드의 "생성 세션·후보 관리" 구조 (2026-12-14)

> 조사 방법: GitHub 저장소 구조·소스 원문(images.py, execution.py, server.py, folder_paths.py, private_logger.py, meta_parser.py, async_worker.py, user_manager.py, image_files_disk.py, DB schema)·공식 아키텍처 문서(InvokeAI docs, webv2 ARCHITECTURE.md) 1차 확인. 코드 인용은 원문에서 발췌.
> 배경: AssetSmith(Tauri Rust + React)가 ComfyUI를 로컬 구동 중이며, 브라우저 기반 전환 가능성 검토. 보존함(생성된 이미지 재사용)·한 장 흐름 설계에 쓸 결정 목록이 목적.
> 확실도: 높음 = 소스 원문/공식 문서 직접 확인. 중 = 공식 문서·검색 결과의 간접 확인.

## 0. 총괄 비교표

| 항목 | InvokeAI | A1111 WebUI | Fooocus | ComfyUI 코어 | ComfyUI 프론트 |
|---|---|---|---|---|---|
| 프론트 기술 | React(webv2, pnpm) — 저장소 내 `invokeai/frontend/webv2` | Gradio(파이썬 동일 프로세스) | Gradio(파이썬 동일 프로세스) | 원래 static dir → npm 패키지로 분리 | Vue 3 + Vite pnpm monorepo(22패키지) |
| 경계 계약 | FastAPI 라우터 + Socket.IO 타입 이벤트 | 없음(함수 호출) — 경계가 아예 안 갈라짐 | 없음(쓰레드 + yields 리스트) | REST(/prompt·/view·/history) + WS 바이너리 | api-client 패키지가 WS/REST 캡슐 |
| 결과 저장 | 파일(PNG, outputs/) + DB 행(SQLite, 42도메인 스키마) + 썸네일(웹P 별도 폴더) | 파일만. 규칙 폴더+파일명 토큰 | 파일만 + `log.html` 단일 인덱스 | 파일만(output/temp/input 3분리) | 서버 /userdata(워크플로) + localStorage(초안) |
| 파라미터 보존 | PNG tEXt 4키(invokeai_metadata/workflow/graph/resolved_inputs) | PNG "parameters" 청크 / JPEG EXIF UserComment | EXIF UserComment(JSON) + MakerNote 스킴명 | PNG "prompt"+"workflow" 청크 | 백엔드 저장 규칙 따름 |
| 배치·후보 | 큐 DB(session_queue) — enqueue 시 배치 확장·멱등 수령증 | batch_size 루프 + 그리드 1장 | 전역 리스트 FIFO + image_number 시드 증가 | PromptQueue heap + history(메모리 1만) | 백엔드 큐 표시(Pinia) |
| 재사용(핵심) | 다운로드만으로 완전 복원("DB 없이 recallable") | PNG info 탭 → Send to 버튼 | 이미지 메타 → UI 전체 복원 버튼 | 결과 이미지 드래그 → 워크플로 로드 | 같음(api-client로) |
| 보존함 대응물 | `starred` 플래그 + Boards(별도 join) | 없음(파일명·폴더가 전부) | 없음(log.html 최신순) | 없음(output 폴더 뿐) | 없음 |

---

## 1. InvokeAI (invoke-ai/InvokeAI) — DB+파일 분리·큐 스냅샷의 표준

### ① 프론트엔드-백엔드 경계
- 백엔드: Python/FastAPI + Socket.IO(`invokeai/app/api/`), 프론트: React(`invokeai/frontend/webv2`, 레포 내 pnpm 프로젝트). 구 webv1은 유예 폴더로 남아 있다(webv1→webv2 전환 흔적).
- webv2 `ARCHITECTURE.md`의 의존성 단방향 규칙: **"app -> workbench/features -> platform"** — platform(transport/state/query/i18n/ui)은 도메인 중립 인프라, features는 Gallery·Queue·Generation·Workflow 등 도메인. `useEffect` 직접 사용 금지, `pnpm architecture:check`로 강제.
- 이벤트 계약: platform/transport는 **"raw socket events"만 발행하고 해석 금지** — 도메인(Queue 등)이 해석. 소켓 라우팅은 `app/api/sockets.py`가 이벤트별 방(room)에 배정: `user:{id}`, `admin`, `queue:{id}`. `InvocationProgressEvent`는 소유자 룸만(고빈도), `QueueItemStatusChangedEvent`는 전체+**sanitize 동반 이벤트**(user_id "redacted")까지 큐 룸에 발행 — 권한 계층을 이벤트 프로토콜에 넣은 사례.
- 출처: https://invoke.ai/development/architecture/overview , https://github.com/invoke-ai/InvokeAI/tree/main/invokeai/frontend/webv2

### ② 생성 결과 저장·조회 (보존함 관점 핵심)
- 원칙: schema 주석 그대로 **"Image records; the files themselves are on disk"** — DB는 행(메타·조회 인덱스), 파일은 디스크. 둘은 `image_name`(서비스가 발급한 UUID류 이름)으로 연결.
- `images` 테이블(`services/shared/database/schema/images.py`): `image_name`(PK)·width·height·**session_id**(생성 세션 추적)·node_id·metadata·**is_intermediate**·**starred**·has_workflow·user_id·image_subfolder·**file_size_bytes**. 인덱스: created_at·category·starred 등, is_intermediate 부분 인덱스로 중간산과 최종산을 물리적으로 분리.
- **board_id는 images에 없다** — 보드 소속은 별도 `board_image_records` 서비스/쿼리가 담당(board↔image 다대다 join). 보드 `boards` 테이블: board_id·board_name·**cover_image_name**(FK→images, `ondelete="SET NULL"` — 표지 이미지가 삭제돼도 보드는 살고 표지만 NULL)·archived·**project_id(NULL = Library)**·general_access.
- **썸네일은 저장 시점 트랜잭션**(`image_files_disk.py` save()): PNG 원본 + `thumbnails/` 폴더에 웹P 256px 동시 기록, 실패 시 "A thumbnail failure must not leave a full-size image with no thumbnail" — 둘 다 새 파일이면 전부 unlink, 캐시에서도 제거. 디스크 스캔은 임시 inventory.sqlite로 OOM 방지.
- 삭제는 저널링: `stage_delete`→`.delete_` 임시 디렉터리로 옮긴 뒤 DB 확인 후 purge(`__purge_if_record_absent`) — 파일이 DB보다 먼저 사라지는 깨진 링크를 원천 차단.
- DB 접근은 전부 한 곳(`services/shared/database/`)으로 강제 — 가드 테스트(`test_database_access_guard.py`)가 서비스 코드가 DB 드라이버를 직접 import하면 실패시킨다. SQLite(기본)/MySQL/MariaDB 중립.
- 출처: https://invoke.ai/development/guides/database-layer , https://github.com/invoke-ai/InvokeAI/tree/main/invokeai/app/services/shared/database/schema

### ③ 배치·후보 관리
- `session_queue` 테이블: item_id(PK autoincrement, "it orders the queue and pages through it")·batch_id·session_id(unique)·**field_values**(배치 확장 결과)·**session**(그래프 스냅샷 — 큐 항목이 실행 당시 그래프 전체를 들고 있어 재현 가능)·status(pending/...)·priority("Higher runs first")·error_type/message/traceback·retried_from_item_id·parent/root_item_id(루프 노드용)·session_revision(낙천 동시성).
- 배치 확장은 **enqueue 시점**에 수행하고 `session_queue_enqueue_receipts`에 requested/enqueued 수·**payload_hash**·item_ids를 남긴다 — "sending it again does not enqueue it twice"(재시도 멱등).
- 중간산(intermediate)은 is_intermediate 플래그 + 별도 인덱스 + 정리 정책으로 최종 후보와 분리. 
- 출처: https://github.com/invoke-ai/InvokeAI/blob/main/invokeai/app/services/shared/database/schema/session_queue.py

### ④ 재사용 흐름 — "DB 없는 완전 복원"
- 모든 산출물이 자기 생성 기록을 파일 안에 품는 봉투(envelope) 계약: PNG tEXt 청크 4키 — `invokeai_metadata`(버전 있는 평탄 JSON, 현재 1.4.0)·`invokeai_workflow`(워크플로 JSON 원문)·`invokeai_graph`(원본 그래프)·`invokeai_resolved_inputs`(활성 invocation의 해소된 입력). 공식 문장: **"a download dropped into any Invoke instance is recallable and remixable without access to the database that produced it."**
- recall 시 모델 해소 순서: "by key, then by hash, then by name + base + type". DB가 날아가도 파일만으로 세션 재구성이 된다.
- 갤러리 재사용 UI: 이미지→같은 워크플로로 재실행, starred로 즐겨찾기, 보드로 프로젝트별 정리("Boards and stars keep your images and videos in order").
- 출처: https://invoke.ai/development/architecture/media-metadata

### ⑤ AssetSmith가 배울 결정
- 파일/DB/썸네일 3분리, 그리고 썸네일을 **저장 트랜잭션의 일부**로.
- 보존함 = **starred 플래그(1비트 상태) + 보드 소속(join, 취소 가능)**의 2층 — 컬렉션은 복사가 아니라 소속 관계.
- 큐 항목에 그래프 스냅샷과 배치 확장값을 저장 → 무인 재시작·재현·재시도 멱등.
- 표지 이미지 FK는 SET NULL로 — 참조 대상이 없어져도 컬렉션은 죽지 않는다.

---

## 2. A1111 stable-diffusion-webui — 파일 우선·파라미터 임베드의 사실상 표준

### ① 경계
- **경계가 없다**: Gradio UI가 Python 백엔드와 같은 프로세스, 상태는 전역 `opts`. 갤러리·버튼·파일 다운로드가 전부 Gradio 컴포넌트. 브라우저로 갈라낼 인터페이스가 원천 부재 — AssetSmith가 이미 넘어선 단계가 이 구조다.
- 출처: https://github.com/AUTOMATIC1111/stable-diffusion-webui

### ② 저장 규칙 (`modules/images.py` + `modules/shared_options.py`)
- 기본 출력: `outputs/txt2img-images`, `outputs/img2img-images`, `outputs/extras-images`(grids는 빈 값이면 파생). 
- 서브폴더: `save_to_dirs=True` + `directories_filename_pattern="[date]"` → **날짜 폴더**(`outputs/txt2img-images/2026-12-14/`). 패턴은 사용자 교체 가능(프롬프트 단어·모델명 등 토큰).
- 파일명: 기본 데코레이션 `opts.samples_filename_pattern or "[seed]-[prompt_spaces]"` + 5자리 연번. 연번은 `get_next_sequence_number`가 **폴더를 스캔해 기존 파일 선행 정수의 max+1** — 디스크 자체가 카운터. 쓰기는 `.tmp` + `os.replace`(경합 안전).
- **파라미터 임베드**: PNG는 `PngInfo` 텍스트 청크 키 **`"parameters"`**(한 텍스트 블록: 프롬프트, Negative prompt:, Steps: 30, Sampler: euler, Seed: ...), JPEG/WebP/AVIF는 piexif EXIF UserComment, GIF는 주석. `opts.enable_pnginfo`로 토글. 별도 사이드카는 `save_txt` 켤 때 `.txt` 1종뿐.
- 그리드는 같은 save_image로 저장되므로 **후보 묶음의 대표 이미지도 같은 메타를 품는다**.
- 출처: https://raw.githubusercontent.com/AUTOMATIC1111/stable-diffusion-webui/master/modules/images.py , https://raw.githubusercontent.com/AUTOMATIC1111/stable-diffusion-webui/master/modules/shared_options.py

### ③ 배치·후보 관리
- batch_size × n_iter 루프 + 그리드 1장. 세션·DB·후보 식별자가 없고, **파일명의 seed+연번이 유일한 후보 신원**. `generation_info` JSON(항목별 `infotexts` 배열 포함)이 숨은 Gradio 텍스트박스로 갤러리를 따라다니며, 이미지 아래 infotext 표시에 쓰인다(`ui_common.py` `update_generation_info` — "generation_info["infotexts"][img_index]"로 이미지 인덱스별 infotext 선택).

### ④ 재사용 — 인포텍스트가 곧 인터페이스
- PNG info 탭: 이미지를 드래그하면 `parse_generation_parameters`(정규식 `re_param`으로 마지막 줄 파싱) → 화면에 재구성.
- **Send to txt2img / img2img / inpaint / extras** 버튼(`ui_common.py`)과 Paste(`connect_paste` + paste_fields 매핑) — 이미지 메타 → UI 컴포넌트 채우기가 재사용의 전부.
- A1111의 `"parameters"` infotext는 Fooocus·ComfyUI 생태계까지 파싱 호환되는 **업계 표준 포맷**이 됐다.

### ⑤ 배울 결정
- **폴더+파일명 토큰 시스템은 DB 없는 조회 인덱스**가 될 수 있다(날짜 폴더·seed·모델명 토큰). 소규모 자산 도메인이면 이 규모의 단순함이 유리.
- 후보 배치의 "대표 이미지"(그리드)에도 동일 메타 임베드.
- 인포텍스트 1텍스트블록 포맷은 파서 하나로 전 도구 호환 — AssetSmith 내보내기 PNG에도 같은 원칙 적용 가능.

---

## 3. Fooocus — 극단적으로 단순한 큐 + log.html 단일 인덱스

### ① 경계
- Gradio 단일 프로세스. 생성은 데몬 워커 쓰레드 1개, UI와는 `async_task.yields` 리스트(`['preview', (진행률, 텍스트, 프리뷰)]`, `['results']`, `['finish']`)를 폴링하는 구조.
- 출처: https://github.com/lllyasviel/Fooocus

### ②·③ 저장·세션 이력·배치
- 큐: **전역 리스트 `async_tasks = []`, FIFO `pop(0)`, 0.01초 폴링** — 큐 클래스도 DB도 없다. 작업 유형은 goals 플래그(`['vary']`, `['upscale']`, `['inpaint']`, `['cn']`, `['enhance']`).
- 배치: `image_number` 루프, **seed+i 증가**(randomize 해제 시 고정), 와일드카드·배열은 `random.Random(task_seed)`로 작업별 해소. 배열 문법 `[[red, green, blue]] flower`는 요소당 1장 왼쪽→오른쪽. 그리드 옵션이면 `build_image_wall`로 하나로 합침.
- 저장: `private_logger.log`가 outputs의 날짜 폴더에 이미지 기록(PNG는 parameters+`fooocus_scheme` 청크, JPEG/WEBP는 q95 EXIF).
- **세션 이력 = `log.html` 한 파일**: `<!--fooocus-log-split-->` 마커로 begin/middle/end 3분절, 항목은 최신순 선행 삽입, 썸네일+메타 테이블+원문 프롬프트 `<details>`. 메타는 `json.dumps`→URL 인코딩→버튼 onclick에 심고, `to_clipboard`가 `decodeURIComponent`로 복구 — **클립보드 복사 후 프롬프트 칸에 붙여넣으면 세팅 전체가 복원**된다. 파싱된 middle 부분은 메모리 캐시(`log_cache`). 갤러리는 outputs의 log.html들을 스캔해 재구성 — **파일 시스템이 DB이자 인덱스**.
- 출처: https://raw.githubusercontent.com/lllyasviel/Fooocus/main/modules/private_logger.py , https://raw.githubusercontent.com/lllyasviel/Fooocus/main/modules/async_worker.py

### ④ 재사용 (`modules/meta_parser.py`)
- EXIF UserComment(0x9286)에 전체 JSON, MakerNote(0x927C)에 스킴명("Fooocus"/"A1111"), Software(0x0131)에 버전. 스킴 JSON은 full_prompt·negative·steps·sampler·**base_model+SHA256 해시**·**loras(name, weight, hash) 튜플**·seed 등.
- `load_parameter_button_click`이 Gradio 컴포넌트 순서와 1:1인 gr.update 리스트를 만들어 **UI 전체를 한 번에 복원**. seed는 `[False, seed]`로 반환해 랜덤화 체크를 푼다. A1111 스킴 역파서도 내장(상호 호환).
- 출처: https://raw.githubusercontent.com/lllyasviel/Fooocus/main/modules/meta_parser.py

### ⑤ 배울 결정
- **"이미지가 자기 기록을 전부 품으면 세션 복원은 사이드카·DB 없이도 가능하다"**의 최소 증명.
- log.html의 "URL 인코딩된 메타를 붙여넣기로 복원" 패턴 — AssetSmith의 한 장 흐름에서 프롬프트 복원에 그대로 쓸 수 있는 UX.
- 배치는 시드 증가 배열이면 후보 4장의 신원이 자동 정리된다(seed+i).

---

## 4. ComfyUI 코어 — 큐·프리뷰·저장 3폴더의 최소 계약

### ① 경계
- aiohttp 서버(`server.py`)가 REST+WS 계약의 전부. 프론트엔드는 원래 `web/` static → 이제 npm 패키지(§5). 모든 경로가 **모든 라우트를 `/api` 접두로도 등록**(프론트 dev-server 프록시용).

### ② 저장 구조 (`folder_paths.py` + `nodes.py`)
- 4폴더 분리: `input/`(업로드), `temp/`, `output/`(결과), `user/`(사용자 데이터). `get_directory_by_type("output"|"temp"|"input")`이 유일한 원격 접근 화이트리스트 — 주석에 "used in http server so don't put folders that should not be accessed remotely".
- SaveImage: `filename_prefix`(기본 "ComfyUI")의 `%date%`류 플레이스홀더 확장 → prefix를 **subfolder/파일명으로 분리**, 카운터는 기존 파일 스캔 max+1, 경로 이탈(경로 역추적) 차단. `/view`가 filename+type+subfolder로 파일을 서빙, `preview` 파라미터로 웹P/JPEG 재인코딩 저해상도 응답(썸네일 서빙을 서버가 담당).
- 업로드 `/upload/image`: **해시 비교 중복 제거**(`compare_image_hash`) + 자동 개명 "name (i).ext".
- 출처: https://raw.githubusercontent.com/comfyanonymous/ComfyUI/master/folder_paths.py , https://raw.githubusercontent.com/comfyanonymous/ComfyUI/master/server.py

### ③ 배치·큐 (`execution.py`)
- `PromptQueue`: heapq 리스트 + RLock/Condition. 항목 = `(number, prompt_id, prompt, extra_data, outputs_to_execute, sensitive)` 튜플, number는 우선순위(앞으로 넣기 = 음수). running은 dict, **history는 메모리 dict, 상한 10000 FIFO 퇴거** — 히스토리는 세션 로그이지 저장소가 아니다(재시작 시 소실).
- WS 이벤트 명세: `status`(queue_remaining)·`execution_start`·`executing`(노드 단위)·`executed`(노드 출력)·`execution_cached`·`execution_success`·`execution_error`(traceback 포함)·`execution_interrupted`.
- 부분 재실행: 캐시(CacheSet: CLASSIC/LRU/RAM_PRESSURE/NONE) 히트 노드는 `execution_cached` 보고, `execute_outputs` 지정 출력 노드만 실행. 프리뷰는 `latent_preview.py`→WS **바이너리 프레임**(4바이트 이벤트 헤더 + 1=JPEG/2=PNG 타입 헤더).
- 출처: https://raw.githubusercontent.com/comfyanonymous/ComfyUI/master/execution.py

### ④ 재사용
- 결과 PNG에 `prompt`(API 그래프)와 `workflow`(UI 그래프) 청크를 임베드하고, 프론트가 **결과 이미지를 캔버스로 드래그하면 워크플로가 로드**된다 — "생성 결과가 곧 워크플로 전송 매체".
- 사용자 데이터는 `/userdata/{file}`: per-user 디렉터리(`user/{user_id}/`)에 워크플로 JSON·user.css 등을 원자적 쓰기(mkstemp+os.replace)로 저장, overwrite=false면 409.
- 출처: https://raw.githubusercontent.com/comfyanonymous/ComfyUI/master/app/user_manager.py

### ⑤ 배울 결정
- **temp/output/input 3분리 + /view 단일 출구**: 프리뷰는 temp(사라져도 됨), 결과는 output(보존), 참조는 input(재사용 원료). AssetSmith가 브라우저 전환 시 asset:// 대신 이 구조를 HTTP로 그대로 갈 수 있다.
- history(세션 로그)와 저장소를 분리하고 history는 휘발성 캐시로 — "남은 것"과 "기록"을 다른 수명으로.
- 큐 이벤트 이름 명세(위 8종)는 AssetSmith progress.rs가 이미 유사 구조 — 명세를 고정해 두면 프론트 교체가 자유로워진다.

---

## 5. ComfyUI 프론트엔드 (Comfy-Org/ComfyUI_frontend) — 프론트 분리의 대표 사례

### ① 분리 방식
- 2024년 코어에서 분리된 **Vue 3 + Vite + pnpm monorepo**(관리 13.7k 커밋). `packages/` 22개: **api-client**(WS/REST 캡슐), graph-model, mask-editor, layer-editor, design-system, settings-core, keybindings 등 도메인별 패키지.
- 배포: `comfyui_frontend_package/`를 npm/GitHub Releases로 배포하고, **백엔드가 `--front-end-version Comfy-Org/ComfyUI_frontend@latest` 플래그로 특정 버전을 고정 로드** — 코어와 프론트의 릴리스 주기를 완전히 독립(2주 개발→2주 동결→배포, 일일 패치).
- 확장 계약: `app.extensionManager`로 설정·다이얼로그·토스트·사이드바 탭·명령·키바인딩을 공식 API화. Electron 데스크톱에는 window.prompt가 없어 다이얼로그 API를 만든 경험("dialogs replacing window.prompt/confirm/alert")이 Tauri에도 동일하게 유효.
- 출처: https://github.com/Comfy-Org/ComfyUI_frontend

### ② 워크플로·상태 저장
- 브라우저: 초안은 localStorage(`DraftIndexV2` — `v===2` 버전 검사 + 항목 메타; 초안 본문은 `draftPayload:{workspaceId}:{key}` 별도 키), 열린 경로 포인터는 **sessionStorage(탭 범위)+localStorage(재시작) 이중 기록**. 세션스토리지→로컬스토리지 폴백, 스키마 V1은 이행 없이 purge("no code path reads since V2 drafts replaced them").
- 서버: 저장된 워크플로는 /userdata로 서버 파일로. 상태 관리는 Pinia.
- 출처: https://raw.githubusercontent.com/Comfy-Org/ComfyUI_frontend/main/src/platform/workflow/persistence/base/storageIO.ts , https://github.com/Comfy-Org/ComfyUI_frontend/discussions/4480

### ③ 배울 결정
- **프론트 분리 = npm 패키지 + 버전 핀 플래그**가 가장 가벼운 계약이다. AssetSmith의 브라우저 전환 검토에서 "React 앱을 그대로 정적 배포 + Rust 서버가 로드" 시나리오의 선례.
- WS/REST 접속부를 별도 패키지(api-client)로 격리 — 백엔드 교체·목업 시험의 경계.
- 브라우저 저장은 "초안(휘발성 허용)"과 "저장(서버 파일)"의 수명 이중화가 기본값.

---

## 6. AssetSmith 채택 결정 목록 — 보존함·한 장 흐름 설계에

> 기존 계약과의 정합: AssetSmith에는 이미 curation.json 사이드카(선택/순서/**보관함(deleted)**/복제/변형 소유, 프레임 PNG 불변), 원본 보존 계약(HD 원본 무가공, 가공은 내보내기에서), SQLite 복원 큐(queue.rs)가 있다. 아래 결정은 그 위에 얹는다.

**A. 보존함(kept) 정의**
1. **보존함은 복사가 아니라 상태 플래그+소속 관계**다(InvokeAI: images.starred Boolean + board join 분리). 프레임 파일을 "보존함 폴더로 옮기지" 않는다 — 사이드카에 kept 플래그·소속 필드를 두고 굽기/내보내기가 읽게 한다(curation-sidecar 소유권 계약 연장). 보관함(deleted)과 대칭을 이룬다.
2. **컬렉션(보드)은 표지를 잃어도 죽지 않게** — 표지 참조는 SET NULL 의미론(InvokeAI boards.cover_image_name). AssetSmith 프로젝트 트리의 컬렉션 카드에 적용.
3. **중간산과 최종 후보를 물리적으로 분리**(InvokeAI is_intermediate + 부분 인덱스). ComfyUI temp(프리뷰·휘발) vs output(보존) 3분리도 같은 원리 — 프리뷰/검토용 산출과 납품 후보의 수명을 다르게.

**B. 저장·인덱스**
4. **썸네일은 저장 시점 트랜잭션**: 썸네일 실패 시 원본도 남기지 않는다(InvokeAI save()). 갤러리/보존함 목록은 항상 웹P 썸네일(256px급)만 스캔 — 브라우저 전환 시에도 같은 계약이 HTTP 서빙으로 성립.
5. **폴더+파일명 토큰 규칙을 조회 인덱스로 유지**(A1111 [date] 폴더·[seed]·연번 스캔 max+1). AssetSmith 자산 도메인은 DB 도입 전까지 이 규모로 충분하며, SQLite 큐와 갤러리 인덱스가 필요해지면 InvokeAI식 "행=DB, 파일=디스크"로 승격한다(그때도 파일명은 유지).
6. **삭제는 저널링**(InvokeAI stage_delete→DB 확인→purge): 파일 먼저 지우기 금지 — 깨진 참조 원천 차단. curation unlinked 처리와 정합.

**C. 재사용·한 장 흐름**
7. **결과 이미지가 자기 기록을 품게**: 내보내기/생성 PNG에 파라미터 봉투 임베드 — 최소한 A1111 호환 "parameters" 텍스트(외부 도구 상호운용) + AssetSmith 내부용 JSON 키 1개(InvokeAI invokeai_metadata식, 버전 필드 포함). "DB/사이드카 없이 파일만으로 세팅 복원"이 보존함의 물리적 기반.
8. **이미지→입력 흐름을 1동작으로**(ComfyUI 드래그→워크플로 로드, A1111 Send to, Fooocus 클립보드 복원): 한 장 흐름에서 뷰포트 이미지의 컨텍스트 메뉴에 "새 생성의 참조로 보내기"를 두고, 입력은 input/ 원료 폴더로 등록(ComfyUI input 폴더 개념). 업로드는 해시 중복 제거(ComfyUI compare_image_hash).
9. **배치 후보 신원 = (seed+i)**(Fooocus): 리롤 대상 행만 바뀌는 curation 행 접두 구제와 정합하며, 후보 4장의 2차 식별자가 공짜로 생긴다.
10. **큐 항목에 그래프·확장값 스냅샷 저장**(InvokeAI session_queue.session/field_values): 재시작 복원된 큐가 "무엇을 실행할지"뿐 아니라 "무엇을 실행했는지"까지 재현. 배치 enqueue는 payload_hash 수령증으로 멱등.

**D. 경계·전환 대비(브라우저 전환 가능성)**
11. **이미지 접근은 단일 출구 라우트로 고정**(ComfyUI /view: filename+type+subfolder+preview 변환). Tauri asset protocol → HTTP /view로 같은 계약 이식 가능. 프리뷰 저해상도 변환은 서버(또는 Rust)가 담당.
12. **WS 이벤트 명세 고정**(ComfyUI 8종: status/execution_start/executing/executed/execution_cached/execution_success/execution_error/execution_interrupted): 프론트가 이 명세만 알면 백엔드가 Rust든 브라우저 프록시든 자유. 고빈도 진행 이벤트와 상태 전이 이벤트의 권한·빈도 분리는 InvokeAI 룸 라우팅 선례.
13. **프론트는 정적 패키지 + 백엔드가 버전 핀으로 로드**(ComfyUI --front-end-version): React 빌드물을 Rust가 서빙하는 형태가 곧 브라우저 전환의 준비이기도 하다. WS/REST 접속부는 api-client식 별도 모듈로 격리(AssetSmith wire.ts에 해당).
14. **의존성 단방향 + 플랫폼/피처 분리**(InvokeAI webv2 app→workbench/features→platform, raw event는 transport만): React 코드베이스가 커져도 화면 교체·포팅 비용을 통제하는 규칙.

**기각/보류**
- InvokeAI식 즉시 풀 DB 스키마(42 도메인)·MySQL 중립: 자산 규모에 과잉 — 보류(결정 5의 승격 경로로만).
- Fooocus식 log.html 단일 인덱스: 파싱 취약성(URL 인코딩 onclick)과 성장 한계 — 채택하지 않고 사이드카+폴더 규칙 유지.
- A1111식 경계 없는 구조: 이미 넘어섰고, 역행 금지(결정 11~13의 이유).
- ComfyUI history 메모리 캐시(1만) 그대로: AssetSmith는 SQLite 영속 큐가 이미 우수 — 유지.

## 출처 URL
- InvokeAI: https://github.com/invoke-ai/InvokeAI , https://invoke.ai/development/architecture/overview , https://invoke.ai/development/guides/database-layer , https://invoke.ai/development/architecture/media-metadata , https://github.com/invoke-ai/InvokeAI/tree/main/invokeai/frontend/webv2 (ARCHITECTURE.md), schema 원문: https://github.com/invoke-ai/InvokeAI/tree/main/invokeai/app/services/shared/database/schema (images.py, boards.py, session_queue.py), https://github.com/invoke-ai/InvokeAI/blob/main/invokeai/app/services/image_files/image_files_disk.py , https://github.com/invoke-ai/InvokeAI/blob/main/invokeai/app/api/sockets.py
- A1111: https://github.com/AUTOMATIC1111/stable-diffusion-webui , https://raw.githubusercontent.com/AUTOMATIC1111/stable-diffusion-webui/master/modules/images.py , https://raw.githubusercontent.com/AUTOMATIC1111/stable-diffusion-webui/master/modules/shared_options.py , https://raw.githubusercontent.com/AUTOMATIC1111/stable-diffusion-webui/master/modules/infotext_utils.py , https://raw.githubusercontent.com/AUTOMATIC1111/stable-diffusion-webui/master/modules/ui_common.py
- Fooocus: https://github.com/lllyasviel/Fooocus , https://raw.githubusercontent.com/lllyasviel/Fooocus/main/modules/private_logger.py , https://raw.githubusercontent.com/lllyasviel/Fooocus/main/modules/meta_parser.py , https://raw.githubusercontent.com/lllyasviel/Fooocus/main/modules/async_worker.py
- ComfyUI: https://github.com/comfyanonymous/ComfyUI , https://raw.githubusercontent.com/comfyanonymous/ComfyUI/master/execution.py , https://raw.githubusercontent.com/comfyanonymous/ComfyUI/master/server.py , https://raw.githubusercontent.com/comfyanonymous/ComfyUI/master/folder_paths.py , https://raw.githubusercontent.com/comfyanonymous/ComfyUI/master/app/user_manager.py
- ComfyUI frontend: https://github.com/Comfy-Org/ComfyUI_frontend , https://raw.githubusercontent.com/Comfy-Org/ComfyUI_frontend/main/src/platform/workflow/persistence/base/storageIO.ts , https://github.com/Comfy-Org/ComfyUI_frontend/discussions/4480
