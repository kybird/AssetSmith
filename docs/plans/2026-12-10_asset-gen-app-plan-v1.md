# 애셋 생성 자동화 앱 — 프로젝트 계획서 v1.0 (완전판)

> 작성: 2026-12-10 · 상태: **기획 확정본** (프로토타입 단계 생략, 전체 프로젝트 일괄 계획)
> 이전 조사문서(2026-12-09_asset-gen-app-research.md)의 리서치 내용을 모두 흡수·보존하여 통합.

---

## 0. 한 줄 정의

**로컬 ComfyUI를 생성 엔진으로 쓰는, Rust(Tauri)+React 기반 2D 게임 애셋 생성 전용 데스크톱 앱.**
생성 → 픽셀 후처리 → 품질 게이트 → Unity 임포트 세트(PNG+.meta) 출력까지 원스톱. 파이썬 코드 0줄.

---

## 1. 목표 및 범위

### 1.1 목표
- 유저(게임서버 20년 시니어, C++)가 **파이썬·ComfyUI 노드 지식 없이** 2D 게임 애셋을 대량 생산
- 생성물은 **Unity 픽셀퍼펙트 규격을 자동 충족** (Point 필터·정수스케일·PPU 일치·.meta 동봉)
- 두 GPU(16GB 메인 + 8GB 서브)를 모두 활용하는 큐 시스템

### 1.2 스코프 (In)
- 2D 애셋: 아이콘 / 캐릭터 정지·4방향 / 걷기시트 / 타일·타일셋 / 시밀러 텍스처 / UI 프레임 / 절차적 VFX
- Unity 2D (URP) 프로젝트로의 임포트 세트 출력
- Kenney CC0 애셋 인덱싱·검색·스타일 앵커
- ComfyUI 프로세스 라이프사이클 관리 (실행·헬스체크·종료)

### 1.3 스코프 (Out — 이번 버전 안 함)
- 3D 생성 (Hunyuan3D 등 — VRAM 한계, 추후 별도)
- 동영상 기반 애니메이션 (Wan I2V 14B — 16GB 불가)
- Aseprite/Godot 내보내기 (Unity만. 포맷 추상화는 해두어 추후 확장 여지만 기본은 Unity)
- 온라인 배포/스토어 출시 (개인 사용 우선, 추후 판단)
- LoRA 학습 UI (학습은 CLI로 별도 수행, 앱은 학습된 LoRA 로드만)

### 1.4 사용자 제약 (설계에 반영된 것)
| 제약 | 대응 |
|---|---|
| 파이썬 못 함 | 앱 전부 Rust+React. ComfyUI는 외부 프로세스로만 취급 |
| ComfyUI 노드 에디터 복잡 | 노드는 앱에 내장된 워크플로 템플릿으로 해결. 에디터 열 일 없음 |
| GPU 16GB+8GB | 2인스턴스 큐 라우팅 (§6) |
| C++ 경력 | Rust = 같은 계열 언어, 유저가 코드 읽고 수정 가능 |

---

## 2. 확정된 설계 원칙 (대화에서 확정된 것들)

1. **"픽셀은 생성이 아니라 후처리에서 만든다"** — 수집 자료 3종(sprite-gen, agent-sprite-forge, perfect pixel)이 전부 같은 결론. 이미지 모델에 논리 픽셀 그리드를 요구하지 않고, HD 생성 → 결정론적 finish(스냅·팔레트·알파)로 픽셀화.
2. **검증 게이트 내장** — 깨진 애셋은 게임(Unity) 도달 전 차단. 통과 기준: pixel_size GCD·알파 컴포넌트·프레임 수·크기.
3. **manifest 동봉** — 모든 출력물은 `manifest.json`(frame_layout 포함)과 함께. 파생물 재생성 가능해야(소스 오브 트루스).
4. **픽셀 규격 투트랙, 프로젝트 단위 선택** — 16px/32px 프리셋. 한 프로젝트 혼용 금지(앱이 차단).
5. **Kenney = 소재 라이브러리 + 스타일 앵커** (CC0).
6. **UI: React + TypeScript** on Tauri 웹뷰 (12/10 확정).

---

## 3. 시스템 아키텍처

### 3.1 전체 구조
```
┌─────────────────────────────────────────────────────────┐
│                   Tauri 2 앱 (Rust)                      │
│  ┌──────────────────────┐  ┌──────────────────────────┐ │
│  │  React UI (웹뷰)      │  │  Rust 백엔드 (main)       │ │
│  │  · 프로젝트/프리셋 관리 │◀▶│  · tauri commands (IPC)  │ │
│  │  · 템플릿 갤러리       │  │  · 생성 큐 매니저         │ │
│  │  · 파라미터 폼        │  │  · 후처리 엔진 (image)    │ │
│  │  · 결과 갤러리/큐레이션 │  │  · 품질 게이트           │ │
│  │  · ComfyUI 상태 표시   │  │  · Unity .meta 생성기    │ │
│  └──────────────────────┘  │  · Kenney 인덱서(SQLite)  │ │
│                            └──────────┬───────────────┘ │
│                                       │ sidecar spawn    │
│                            ┌──────────▼───────────────┐ │
│                            │  ComfyUI #1 (16GB, :8188) │ │
│                            │  ComfyUI #2 (8GB,  :8189) │ │
│                            │  (portable zip, 설치자동화)│ │
│                            └──────────────────────────┘ │
└─────────────────────────────────────────────────────────┘
          │ 출력: PNG + .meta + manifest.json
          ▼
   [Unity 프로젝트 Assets/ 폴터 (유저가 지정한 출력 루트)]
```

### 3.2 데이터 흐름 (1회 생성)
```
UI: 템플릿 선택 → 파라미터 입력 → 생성 클릭
 → Rust: 워크플로 템플릿 JSON + 파라미터 치환 → POST /prompt (GPU 선택)
 → ComfyUI: 생성 (WebSocket 진행률 → UI 프로그레스)
 → Rust: GET /view 결과 수신 (HD 이미지)
 → Rust 후처리 엔진:
    ① 배경제거 (alpha matting, ToonOut 방식 대체 구현 or rembg류 Rust 포팅)
    ② 픽셀 스냅 (k-centroid 다운스케일 — 4walk LoRA 표준 방식)
    ③ 팔레트 락 (프리셋 팔레트 or 자동 팔레트 추출, 디더 금지)
    ④ 1px 아웃라인 (인접색 기반, flat black 금지)
 → 품질 게이트 (§5.3) — 실패 시 자동 재생성 or 스냅 재시도 (max 2회, 이후 보류함행)
 → 출력: sheet.png + .meta + manifest.json → Unity Assets 루트에 기록
```

### 3.3 Tauri ↔ ComfyUI 연동 (조사 확정)
- **sidecar**: `tauri_plugin_shell` → `shell().sidecar("comfyui")` spawn/kill. `capabilities/default.json`에 실행 권한 등록.
- 실제로는 ComfyUI portable의 `main.py`를 시스템 파이썬으로 돌리는 구조가 아니라, **Windows embeddable python이 포함된 ComfyUI portable zip**을 앱 데이터 폴더에 압축해제하는 방식 (앱 첫 실행 시 "ComfyUI 구성 요소 설치" 마법사). 파이썬 지식은 불필요 — 앱이 전부 처리.
- **헬스체크**: `GET /` 200 응답 대기 → UI에 "준비 완료" 표시.
- **생성 요청**: `POST /prompt` (workflow_api.json + prompt_id). **진행률**: WebSocket(`progress`/`executing` 메시지). **수신**: `GET /history/{id}` + `GET /view?filename=`.
- **큐잉**: ComfyUI 자체 큐 사용. 앱은 우선순위 큐(긴급 단건 vs 배치)만 관리.

### 3.4 2-GPU 라우팅
| 워크플로 클래스 | 라우팅 | 비고 |
|---|---|---|
| FLUX.2 klein 4B + 4walk LoRA (걷기시트) | GPU0 (16GB) | 메인 생성 |
| SDXL + pixel-art-xl (아이콘·타일·단일 스프라이트) | GPU1 (8GB) | 동시에 병렬 처리 |
| SDXL 배치 (아이콘 N개) | GPU1 | 큐로 순차 처리 |
| 업스케일·ControlNet 포함 워크플로 | GPU0 | VRAM 여유 필요 |
- 설정에서 GPU별 담당 워크플로 클래스 재배정 가능하게 (기본값 위 표).
- `CUDA_VISIBLE_DEVICES=0 / 1` 로 ComfyUI 2프로세스 분리, 포트 8188/8189.

---

## 4. 기능 명세

### 4.1 템플릿 (앱 내장 워크플로 — 초기 8종)
| # | 템플릿 | 입출력 | 엔진 |
|---|---|---|---|
| T1 | 아이콘 (단건) | 프롬프트 → NxN PNG 1장 (투명배경) | SDXL+pixel-art-xl |
| T2 | 아이콘 배치 | 프롬프트+목록 → NxN PNG 시트 (그리드) | SDXL (배치 큐) |
| T3 | 캐릭터 마스터 스틸 | 프롬프트+레퍼런스 → 1장 (승인 단계 있음) | klein 4B / SDXL |
| T4 | 캐릭터 4방향 정지 | 마스터 스틸 → 4컷 시트 (front/left/right/back) | klein 4B + 4walk LoRA (정지 프레임만) |
| T5 | 캐릭터 4방향 걷기시트 | 마스터 스틸 → 4×4 시트 (방향×3프레임+기타) | klein 4B + 4walk LoRA |
| T6 | 타일·타일셋 | 프롬프트 → 시밀러 타일 + 오토바리컬 47컷 세트 | SDXL + seamless |
| T7 | 시밀러 텍스처 | 프롬프트 → 512/1024 시밀러 PNG (2^n 강제) | SDXL seamless |
| T8 | VFX (불·연기·물) | 파라미터(색·강도) → APNG/시트 | **Pixelbolt식 절차 시뮬 (CPU, GPU 불필요)** |
- 마스터 스틸 승인(Codixel식): T3에서 뽑은 스틸을 UI에서 보고 채택/재생성. 채택 전 T4·T5 진행 불가.
- 모든 템플릿은 **프리셋(16/32) 인식** → 출력 크기·스냅 배율·LoRA 자동 결정.

### 4.2 프로젝트 프리셋
```
Preset {
  name: string
  tile_size: 16 | 32
  char_size: 16 | 24 | 32 | 48
  ppu: = tile_size (Unity)
  base_resolution: 320×180 (16px) | 640×360 (32px)
  palette: 파일경로 | null(자동)
  lora_overrides: { char_sheet?: path }
  output_root: Unity Assets 절대경로
}
```
- 생성 요청 시 프리셋 불일치 애셋(예: 32px 프로젝트에 16px 시트)은 게이트가 차단.

### 4.3 품질 게이트 (Rust 구현, 순서대로)
| G# | 검사 | 내용 | 실패 시 |
|---|---|---|---|
| G1 | 크기·그리드 | 시트 W×H가 프레임×cols/rows 정확히 일치 | 재슬라이스 시도 |
| G2 | pixel_size GCD | 모든 인접 동일픽셀 run 길이 GCD ≥ 프레임 픽셀 단위 | 스냅 재시도 |
| G3 | 알파 위생 | 투명 영역에 반투명 잔상(헤이즈)·고립 픽셀 없음 | 클린업 재시도 |
| G4 | 프레임 bbox 정합 | 프레임별 주요 알파 컴포넌트 bbox가 프레임 간 ≤1px 차이 (등록 정합) | 재생성 |
| G5 | 프레임 수 | 기대 프레임 수 = 실제 컴포넌트 수 | 재생성 |
| G6 | 팔레트 준수 | 프리셋 팔레트 외 색 0개 (자동 팔레트면 최대 32색) | 팔레트 재매핑 |
| G7 | Unity .meta 유효성 | rect 합계=텍스처 크기, spriteID 중복 없음, NPOT 검사 | 재생성 (캔버스 2^n) |
| G8 | 이음새 (T6·T7만) | 타일 경계 이어짐 (Seamless 검사) | 재생성 |
- 게이트 결과는 manifest.json에 기록 (`gate_results`).

### 4.4 Unity 출력 (§4.7 상세는 조사문서 참조)
- `sheet.png` (Filter Point·Compression None 전제, 2^n 캔버스)
- `sheet.png.meta` (spriteImportMode Multiple, grid rect 배열, spriteID, bottom-left Y 변환)
- `manifest.json` (frame_layout, palette, gate_results, 생성 파라미터 원본 — 재생성 가능)
- 출력 루트: 프리셋에 지정된 Unity Assets 하위 (예: `Assets/Art/{project}/{category}/`)

### 4.5 Kenney 인덱서
- All-in-1 (529MB, 60k+) 최초 1회 스캔 → SQLite FTS 인덱스 (kenney-agent 방식 참고)
- 검색: 역할(character/tile/ui/pickup)·스타일·크기·타일가능 필터
- 컨택트시트: 후보 N개를 1장 이미지로 → UI에서 시각 선택
- 채택 시: 파일+참조 에셋(gltf 버퍼 등)을 output 루트로 복사 + manifest 기록
- **스타일 앵커**: 선택한 Kenney 이미지(1~5장)를 T3 레퍼런스로 주입 → 일관 스타일 생성

### 4.6 UI 화면 구성 (React)
1. **Home**: 프로젝트(프리셋) 목록 · ComfyUI 상태 배지(기동중/준비/오류)
2. **Create**: 템플릿 8종 카드 → 파라미터 폼(프롬프트·시드·레퍼런스 업로드) → 생성 → 프로그레스
3. **Review**: 마스터 스틸 승인 · 결과 갤러리 · 채택/기각/재생성 · 게이트 결과 표시
4. **Library**: Kenney 검색 · 생성 이력 검색 (SQLite FTS)
5. **Queue**: 배치 작업 현황 (T2 등), GPU별 큐 상태
6. **Settings**: GPU 라우팅 · ComfyUI 설치/업데이트 · 출력 루트 · 모델·LoRA 관리

---

## 5. 데이터 모델

### 5.1 manifest.json (출력 아티팩트)
```json
{
  "schema_version": "1.0.0",
  "asset_id": "uuid",
  "template": "T5_walksheet",
  "preset": { "name": "myGame-32", "tile": 32, "ppu": 32 },
  "generation": { "model": "flux2-klein-4b", "lora": "pixel_spritesheet_4walk@3000", "seed": 123, "prompt": "..." },
  "sheet": { "file": "sheet.png", "cols": 4, "rows": 4, "frame_w": 32, "frame_h": 32 },
  "frame_layout": {
    "rows": [ {"action":"walk_down","frames":[0,1,2]}, {"action":"walk_left","frames":[3,4,5]},
              {"action":"walk_right","frames":[6,7,8]}, {"action":"walk_up","frames":[9,10,11]} ],
    "fps": 8, "loop": true, "pivot": "bottom_center"
  },
  "gate_results": { "G1": "pass", "G2": "pass", "...": "..." },
  "unity": { "meta_file": "sheet.png.meta", "sprite_prefix": "hero" }
}
```

### 5.2 앱 내부 DB (SQLite)
- `projects` (프리셋), `generations` (요청·결과·게이트 이력), `assets` (채택된 애셋, 파일 경로)
- `kenney_index` (FTS5: 파일·태그·역할·스타일·크기)
- `workflows` (내장 템플릿 JSON, 버전)

---

## 6. 개발 로드맵 (마일스톤 5단계 — 프로토타입 생략, 기능 단위 완성 기준)

### M0. 인프라 (1~2주)
- Tauri 2 + React + TS 프로젝트 골격, Rust 워크스페이스 구성
- ComfyUI portable 설치 자동화 (다운로드·압축해제·첫실행 마법사)
- sidecar spawn/kill/헬스체크, 2-GPU 2인스턴스 기동
- **완료 기준**: 앱 실행 → "ComfyUI 준비 완료" 표시 → 기본 SDXL 프롬프트 1장 생성·표시
- **리스크**: embeddable python 패키징. → 실패 시 공식 portable zip 그대로 사용(설치 마법사가 압축만 해제)

### M1. 생성 파이프라인 (2~3주)
- 워크플로 템플릿 엔진 (JSON 치환·제출·WebSocket 진행률·history/view 수신)
- T1(아이콘 단건)·T3(마스터 스틸) 완성, klein 4B+4walk LoRA 워크플로 (16GB 실측)
- **완료 기준**: UI에서 T1·T3로 실제 이미지 생성, 진행률 표시, 실패 재시도

### M2. 후처리·게이트·Unity 출력 (2~3주)
- Rust 후처리: 배경제거 → k-centroid 스냅 → 팔레트 락 → 아웃라인
- 게이트 G1~G7 구현 + manifest.json 출력
- Unity .meta 생성기 (YAML 직접 기록, Y축 변환, spriteID)
- **완료 기준**: 생성물이 Unity에 드래그없이 복사만으로 슬라이스된 스프라이트로 로드됨 (에디터 검증 스크립트로 스프라이트 수 일치 확인). **이 마일스톤이 프로젝트의 핵심 가치.**

### M3. 전 템플릿 + 큐 (2~3주)
- T2(배치)·T4·T5(걷기시트)·T6·T7·T8(VFX 절차 시뮬 포팅)
- 2-GPU 라우팅 큐, 배치 작업 관리 UI
- **완료 기준**: 걷기시트가 16GB에서 품질·속도 실측 통과(방향별 3프레임, 등록 오차 ≤1px), 배치 30건 무인 처리

### M4. Kenney 인덱서 + 폴리시 (1~2주)
- All-in-1 스캔·FTS 인덱스·컨택트시트·스타일 앵커 주입
- Review 화면 큐레이션 UX, 설정, 오류 복구(ComfyUI 크래시 재기동)
- **완료 기준**: Kenney 검색→채택→Unity 복사 플로우, 스타일 앵커로 일관 톤 생성 확인

### M5. 검증·정리 (1주)
- 4walk LoRA 품질 한계 확인 → 미달 시 폴백(정지 4방향만 허용하도록 T5 비활성)
- 전 템플릿 회귀 테스트, Unity 실제 게임 씬 투입 테스트
- **완료 기준**: 유저가 실제 게임에서 생성 애셋 사용 완료

**총 예상: 9~14주** (단독 개발 기준; Hermes가 코드 생성 병행하면 단축 가능)

---

## 7. 기술 스택 (확정)
| 레이어 | 선택 | 근거 |
|---|---|---|
| 앱 | Tauri 2.x (Rust) | 유저 결정. C++ 경력과 적합, 번들 경량 |
| UI | React + TypeScript | 유저 결정 (12/10) |
| 상태관리 | Zustand (경량) | React 표준 대비 보일러플레이트 적음 |
| Rust 이미지 | `image`, `imageproc`, `palette` | 후처리 전부 Rust |
| DB | SQLite (`rusqlite` + FTS5) | Kenney 인덱스·이력 |
| 생성 엔진 | ComfyUI (외부 프로세스, API만) | 오픈웨이트·로컬·자동화 API |
| 모델 | SDXL+pixel-art-xl(8GB) / FLUX.2 klein 4B+4walk LoRA(16GB) | VRAM 실측 기반 |
| Unity 연동 | PNG+.meta 직접 기록 | 에디터 수작업 제거 |

---

## 8. 리스크 및 대응
| # | 리스크 | 대응 |
|---|---|---|
| R1 | 4walk LoRA 품질 미달 (방향 일관성·얼굴) | M5 폴백: T5 비활성, T4(정지 4방향)+Pixelbolt 골격 보행으로 부분 커버 |
| R2 | klein 4B가 16GB에서 OOM | FP8 양자화 / sequential load 옵션 / 최악 시 SDXL walk LoRA 대안 조사 |
| R3 | Unity .meta 포맷 변경(버전별) | Unity LTS 버전 고정 + meta 생성기 버전 상수화, manifest에 기록 |
| R4 | ComfyUI 커스텀 노드 의존(배경제거 등) | 노드 최소화 — 후처리는 Rust 자체 구현이 원칙. 부득부득한 노드는 설치 마법사가 함께 설치 |
| R5 | embeddable python 패키징 실패 | 공식 portable zip 그대로 + 앱은 압축해제만 |
| R6 | 사용자 라이선스: Hunyuan류 미사용으로 클린 | 사용 모델 전부 SD(Apache/SDXL 라이선스)·klein(Apache 계열 확인)·LoRA(Apache-2.0)·Kenney(CC0) — 상용 가능 조합만 |

---

## 9. 보존: 수집 자료·리서치 인벤토리 (요약 — 상세는 이전 문서 참조)
- **수집 7종**: sprite-gen(파이프라인·게이트 설계), perfect pixel(렌더 규격 8법칙·GCD 검증), Kenney(CC0 60k+), agent-sprite-forge(마스터스틸→행동세트·finish 원칙), Codixel(레퍼런스 필수·spine·디더/휴시프팅), Pixelbolt(절차 VFX·JSON 레시피), Sprite-Sheet-Diffusion(학술 경로)
- **발견**: svntax 4walk LoRA(klein 4B, 16GB 가능 — T5의 근거), SpriteKiln/spritehatch(24GB — 미채택, 기법만 차용), ComfyUI API 스펙, Unity .meta/PixcelPerfect 규격, SwarmUI/Docker(폐기 기록)
- 이전 문서: `/opt/data/.hermes/plans/2026-12-09_asset-gen-app-research.md`
