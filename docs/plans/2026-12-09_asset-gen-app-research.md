# 애셋 생성 자동화 앱 기획 — 자료조사 문서 v1

> 작성: 2026-12-09 · 상태: **자료조사 단계** (구현 전) · 방향: 2D 위주, ComfyUI 기반 전용앱

---

## 1. 결론 요약

- **생성 엔진은 ComfyUI 하나로 통일.** 전용앱은 ComfyUI를 백엔드로 쓰는 프론트엔드(HTTP `/prompt` + WebSocket). ComfyUI가 로컬 HTTP 서버로 동작하므로 별도 API 개발이 거의 불필요.
- **"진짜 픽셀아트"는 생성 후처리로 해결.** AI 출력 → 배경제거 → 픽셀그리드 스냅 → 팔레트 축소/락 → 아웃라인 파이프라인이 정답. (SpriteKiln이 이 전체를 검증済이며 노드팩으로 공개)
- **Kenney 애셋팩은 생성의 입력이자 품질 기준(reference)으로 쓴다.** CC0이라 학습·스타일 참고·재조합 모두 자유.
- **수집 3종의 역할**: sprite-gen = 파이프라인 설계 참고(로우 기반 생성+검증 게이트), perfect pixel = 렌더링/출력 규격(정수 스케일·Nearest·단일 해상도), kenney = 소재 라이브러리 + 스타일 앵커.

---

## 2. 수집 자료 분석 (보존)

### 2.1 sprite-gen (aldegad/sprite-gen, v4.0.0 · 2026-11)
- **정체**: Python CLI + Codex/Claude 스킬. "그림 1장 입력 → 게임 레디 스프라이트 출력".
- **핵심 파이프라인**: `prepare → gen/gen-set → extract → compose-atlas`
  - 로우(row) 단위 생성: 상태(state)별 행으로 이미지를 순서대로 생성하며 캐릭터 신원(identity) 고정
  - 크로마키 배경 → 실제 알파로 변환, 포즈별 투명 프레임 추출
  - 런타임 아틀라스 + **머신리더블 `manifest.json.frame_layout`** 출력
- **특기 기능**:
  - `pixel-draw`(실험): 이미지 생성이 아니라 **LLM이 픽셀 그리드(grid.txt)를 직접 작성** — 팔레트 키 + 픽셀행 문자열. PNG는 grid.txt에서 파생(재렌더 가능). 16~48px 아이콘/타일/4방향에 유효. 검증 게이트 G1~G8, 행 단위 수리, 후보 1택.
  - `video-chain`: 키잉된 클립 조각을 RIFE 보간으로 하나의 모션으로 연결.
  - 큐레이션 웹뷰: 비교·기각·수정을 베이킹 전에.
- **교훈 (우리 앱에 적용)**:
  1. **manifest(json)까지 출력하는 아틀라스** 구조 — 프레임 레이아웃을 코드가 읽어야 자동화가 됨
  2. **검증 게이트를 파이프라인에 내장** — 깨진 애셋이 게임에 도달 전에 걸러짐
  3. **소스 오브 트루스(grid.txt) 개념** — 파생물은 재생성 가능해야 함

### 2.2 perfect pixel (pixel-perfect 렌더링 규격)
- **문제 3유형**: 흐림(Linear 필터) / 울퉁불퉁(비정수 스케일) / 뭉침(스프라이트별 픽셀 크기 불일치)
- **규칙 8개** (앱 출력 규격으로 채택):
  1. 텍스처 필터 Nearest, 밉맵·손실압축 금지
  2. **단일 베이스 해상도 + 정수 배율만** (320×180 또는 384×216 — 1080p/1440p/4K 정수 배율 커버)
  3. 카메라·스프라이트 좌표 정수 픽셀 스냅
  4. 전체 픽셀 크기 통일 (플립 -1 제외 스케일 금지)
  5. 회전은 90도 단계만
  6. 픽셀 폰트 네이티브 크기, 안티앨리어싱 off
  7. 파티클도 같은 픽셀 그리드
  8. 신규 애셋 투입 전 1x 타일과 픽셀 크기 대조
- **검증 도구 아이디어**: `pixel_size = gcd(모든 인접 동일픽셀 run 길이)` → AI 생성물의 "가짜 픽셀" 검출. **앱의 품질 게이트로 그대로 구현 가능.**
- 주의: AI 생성 픽셀아트는 그리드가 지저분해 pixel_size가 1로 나옴 → 스냅 전처리 필수를 재확인시켜줌.

### 2.3 Kenney 애셋팩
- 규모: **60,000+ 애셋**(2D 스프라이트·타일·아이콘·캐릭터, UI, 사운드 1,200+, 3D, 폰트). All-in-1 529MB.
- 라이선스: **CC0** — 상용 무제한, 출처표기 불요. "No generative AI was used".
- 스타일: 전 팩 통일된 클린 아트 스타일 → **스타일 일관성의 기준점**으로 사용 가능.
- 활용 레퍼런스: `kenney-agent` 프로젝트(78k 파일 SQLite FTS 인덱스, 역할/스타일/타일가능 여부 필터 검색, 컨택트시트로 시각 비교) — **우리 앱의 Kenney 인덱싱 설계로 그대로 참고 가능**.

---

## 3. ComfyUI 로컬 리서치 (보존 — 전부 오픈웨이트·로컬)

### 2.4 수집 자료 2차 (2026-12-09 · 깃허브 레포 4종)

#### agent-sprite-forge (0x0funky/agent-sprite-forge)
- Claude Code/Codex/Grok 에이전트 스킬. "스틸 1장 승인 → 캐릭터 전 행동세트 자동 산출"
- **핵심 흐름**: master still 승인 → 행동당 image-to-video 클립 → 결정론적 Python 도구로 key·register·loop·retime·package → Godot/Aseprite/웹 내보내기
- 스킬 구성: `generate2dsprite`(마스터스틸·시트·QA·`master.json`), `video2dsprite`(행동 클립), `generate2dmap`(맵·타일·배경), `generate2dmedia`(이미지 라우팅), `codeart2d`(코드 드로잉 픽셀·오토바리컬·`codeart-meta.json`)
- **원칙 (중요)**: "이미지 모델에 논리 픽셀 그리드를 부탁하지 마라 — 픽셀 느낌은 finish(후처리)에서 온다". pixel finish = 공유팔레트+바이너리알파+논디더. `pixel_look.py`만 예외: 레퍼런스 그림 기반 1x 스프라이트를 자체 격자에 그리고 **측정해서 신뢰하지 않음**
- QA: `pipeline_meta.v2` — 알파 컴포넌트 라벨링, 앵커=발끝 지면선, 공유 샘플링 격자, 정수 스케일만 허용

#### Codixel (mankidev/codixel, MIT, ★418)
- Claude Code 픽셀아트 스킬. **"AI는 화가가 아니다 — 코드만 쓴다"** → 반드시 실사 레퍼런스 이미지에서 시작해 코드로 픽셀화
- 강점: **동물 척추(spine) 이해** — 척추선 따라 몸·다리·꼬리 배치하고 실제 보행처럼 이동
- 픽셀 규칙: 팔레트 소수 유지, **디더는 색 경계 띠에만**, **휴 시프팅**(명도별 색조 이동), 사운드는 AI 생성 금지(인터넷 조달)
- 절차: 레퍼런스→픽셀화→본/스파인→프레임 1개씩 검수→씬 배치 대조

#### Pixelbolt (skulitom/Pixelbolt, MIT, 제로의존성)
- **JSON 레시피 → 픽셀 스프라이트/타일/아이콘/VFX/단편 애니메이션** 결정론 렌더러 (이미지 모델 미사용, CPU)
- 출력: PNG 시트·텍스처 아틀라스·APNG·GIF·비디오프레임. CLI + MCP 서버 + 브라우저 스튜디오 (에이전트가 픽셀 단위 읽기·수정 가능)
- 내장: CPU 유체 시뮬 VFX(불·연기·물·슬라임 시amlless 루프), 골격 보행/달리기/점프/전투 포즈 템플릿, 오토타일, `validate/inspect/render` 명령
- **시사점**: VFX(불·연기·물)는 확산 모델이 아니라 절차적 시뮬이 정답 — 우리 앱의 VFX 카테고리는 이 방식 채택 후보

#### Sprite-Sheet-Diffusion (chenganhsieh, MIT, arXiv:2412.03685)
- 연구 코드 (Moore-AnimateAnyone 기반). **게임 캐릭터 애니메이션 스프라이트시트를 확산으로 직접 생성**
- 파인튠 가중치 공개, CC0 학습데이터. 평가: SSIM/PSNR/LPIPS + VBench 주제일관성
- 시사점: "I2V 14B 없이 애니메이션 시트"의 학술 경로 — 우리 16GB 제약과 접점

#### [신규 발견] svntax-dev/pixel_spritesheet_4walk LoRA (Apache-2.0)
- **FLUX.2 klein base 4B용 32x32 스프라이트시트 LoRA**: 4방향 걷기(각 3프레임)+양팔올림+점프+와드. 4×4 그리드 시트를 한 번에 생성, 이미지 레퍼런스로 캐릭터 지정 가능
- 사용법: klein base 워크플로 (ComfyUI), 512×512 생성 → **4배 축소(k-centroid) → 128×128** 진짜 픽셀. distilled 모델은 품질 저하 — base만
- ★ **이 LoRA가 있으면 16GB에서 4방향 걷기시트가 가능해진다** — Wan I2V 14B 불가 제약을 우회하는 경로. (기존 '애니메이션 1버전 제외' 판단 수정 대상)
- 참고: Mystic07/flux-lora-spritesheet(klein 9B, LPC 스타일, trigger `gmsspritesheet`, A100 3시간 학습)도 존재 — klein 9B는 16GB FP8로 한계선

### 3.1 2D 스프라이트/픽셀아트 (ComfyUI 공개 파이프라인)
| 도구 | 내용 | 요구사항 |
|---|---|---|
| **SpriteKiln** (brunocpf/spritekiln) | ComfyUI 노드팩 41개 + 워크플로 30개. 픽셀아트(8bit/GBA/HD-2D), 4/8방향 회전, 4방향 걷기 시트, 35종 애니메이션(Wan 2.2 I2V), 타일·타일셋, 장비 레이어 스왑, 리그파츠 분할, **노멀맵**(2D 조명) | ~24GB VRAM, ~73GB 모델, MPS/CUDA |
| **spritehatch** (ymc-crow/spritehatch) | 1캔버스 8방향 동시 생성(스타일 동기화) + chibi OpenPose 포즈락 + 미러링 + 픽셀 스냅(블록 투표, 1px 인접색 아웃라인) | M1 Pro 1.5분/시트, Z-Image-Turbo(Apache-2.0) 22GB 또는 SDXL |
| **sprite-forge-mcp** | 캐릭터 샘플→LoRA 학습→캐릭터 바이블(23컷)→임의 포즈. FastMCP로 에이전트 연동. SAM 3.1 마스크 편집 | RTX 5090급 |
| SDXL + pixel-art-xl LoRA | 네이티브 노드만, 공개 워크플로 존재 (creatures 1024²·25step·cfg7) | 최저 진입장벽 |

**핵심 인사이트**: 방향별 일관성 문제는 "한 캔버스 다중뷰 + 포즈 락 + 미러 + 스냅"으로 풀려 있음. 공짜 로컬 파이프라인이 Retro Diffusion/PixelLab 유료 기능을 사실상 커버.

### 3.2 텍스처/타일
- SDXL로 시밀러 타일 텍스처 — LoRA 없이도 가능, Seamless Checker 노드로 이음새 검증.
- img2img 저 denoise로 그레이박스→디테일 컨셉 변환.

### 3.3 3D (참고용 — 현재 스코프 외)
- Hunyuan3D-2.1: shape 10GB/texture 21GB(합 29GB), PBR, 풀 오픈소스. Tencent 커뮤니티 라이선스(대형 상업 제약) 확인 필요.
- TripoSR(MIT): 이미지→3D 초고속 블록아웃. MyMeshy: 통합 로컬 파이프라인 + MCP.

### 3.4 ComfyUI 자동화 API (앱 연동의 기술 근거)
- 기본 HTTP 서버 `127.0.0.1:8188`, 헤드리스 실행 가능(`--disable-auto-launch --port N`)
- **워크플로 제출**: `POST /prompt` (API 포맷 JSON) → `prompt_id` 반환
- **완료 대기**: WebSocket (`executing` node=null → 완료) 또는 `GET /history/{id}` 폴링
- **결과 회수**: `GET /view?filename=...` — 노드 입력값을 제출 전에 코드에서 교체 가능(시드/프롬프트/파라미터)
- 시사점: **전용앱 = ComfyUI 워크플로 템플릿 + 파라미터 치환 + 결과 수집기**. 큐잉은 ComfyUI가 처리.

---

## 4. 앱 기획 (초안 — 함께 다듬기)

### 4.0 확정 설계 원칙 (2026-12-09 3차 대화, 12/10 UI 갱신)
- **용도: 유저 본인의 게임 개발용** (⚠️ 미나리깡은 농장관리 **앱**이지 게임이 아님 — 미나리깡과 이 애셋 파이프라인을 직접 묶지 말 것. 2026-12-09 유저 정정). 배포는 추후 검토.
- **⚠️ 유저 제약 (12/10): 파이썬 못 함.** ComfyUI 노드 에디터도 복잡해서 피하려던 것. → 앱 본체의 UI·설정은 파이썬 지식 없이 조작 가능해야 하고, 파이썬 코드는 Hermes(에이전트)가 작성·유지보수하는 구조.
- **UI 확정: React + TypeScript (12/10 유저 결정).** Tauri 웹뷰에 React 앱 탑재. Rust 백엔드와는 Tauri command(IPC)로 통신.
- **Tauri-ComfyUI 연동 메커니즘 (조사 완료)**: ComfyUI 실행은 Tauri **sidecar** 패턴(`tauri_plugin_shell`의 `shell().sidecar()` → spawn/kill, capabilities/default.json에 권한 등록). stdout을 이벤트로 UI에 전달 → "ComfyUI 기동 중/준비 완료" 상태 표시 가능.

## §4.7 Unity .meta 자동 생성 상세 (조사 완료 12/10)
- Unity는 슬라이스 결과를 **PNG 옆 `.meta` YAML 파일**에 기록. PNG만 있고 .meta가 없으면 프로젝트 참조 전부 깨짐 → **앱은 PNG + .meta 세트로 출력 필수**
- **그리드 시트는 meta에 슬라이스 좌표 배열(spritesheet/sprites)을 직접 기록하는 방식** 사용:
  - `spriteImportMode: Multiple`, `filterMode: Point(0)`, `compression: None(0)`, `mipmaps: 0`
  - 프레임별 `rect`(x,y,w,h — **Unity는 Y축이 bottom-left 원점: `unityY = texH - (genY + frameH)` 변환 필수**), `name`(baseName_0..N), `pivot`(0.5, 0.5), `alignment: 0(center)`
  - 각 슬라이스는 고유 `spriteID`(GUID) 필요 — 앱이 UUID 생성해 기입
- **NPOT 주의**: 텍스처가 2의 거듭제곱이 아니면 npotScale 설정에 따라 슬라이스가 무시될 수 있음 → 앱 출력 캔버스를 2^n(512·1024)으로 강제하는 게 안전
- 검증: 생성 .meta를 Unity에 넣고 `AssetDatabase.LoadAllAssetsAtPath(path)` 스프라이트 수 = 기대 프레임 수 확인 (에디터 검증 스크립트 1회성)
- **대안 비교 기록 (폐기 포함)**: Gradio/Streamlit/Flask = 파이썬 환경 구성 필요 → 탈락. SwarmUI = 노드 설계만 대신 해줄 뿐 전용앱이 아니라서 탈락. Docker = 학습비용 → 탈락.
- **픽셀 규격: 16px / 32px 투트랙 지원.** 앱 내 "프로젝트 프리셋"으로 관리:
  - 프리셋 = {타일 크기 16|32, 캐릭터 크기(16·24·32·48), PPU=타일크기, 베이스 해상도}
  - 프리셋에 맞는 LoRA·다운스케일 배율·Kenney 팩 매칭이 자동 선택됨
  - 16트랙: Kenney 픽셀팩·스타더류 계열 ↔ 32트랙: klein 4walk LoRA(32x32 표준), 디테일 유리
  - ⚠️ 절대 규칙: 한 프로젝트에 두 크기 혼용 금지 (perfect pixel 규칙 4·8) — 생성물은 항상 프리셋 크기로 스냅·검증
- **표준 해상도 사다리** (휴대폰 세로 게임 기준):
  | 프리셋 | 베이스 해상도 | 스케일 커버 |
  |---|---|---|
  | 16px | 320×180 | 1080p=6x, 1440p=8x, 4K=12x |
  | 32px | 640×360 | 1080p=3x, 1440p=4x, 4K=6x |
  - 16:9이지만 폰은 19.5:9 → Unity에서 레터박스 or 세로 안전영역 320×568(16px) 설계. MVP는 16:9 베이스로 시작.
- **UI: 미결정 (열린 질문 유지)** — 유저 답 미도달. 내 추천: 로컬 웹앱 (FastAPI + 브라우저). 이유: ComfyUI도 이미 웹 서버라 기술스택 단일(파이썬), 후일 Tauri로 포장 가능.

### 4.1 컨셉
"로컬 ComfyUI를 백엔드로 쓰는 2D 게임 애셋 생성 전용앱" — 일반 워크플로 편집기가 아니라 **게임 애셋 타입별 템플릿 + 품질 게이트 + 팩 관리**에 특화.

### 4.2 아키텍처 (제안)
```
[전용앱 UI]  ── 템플릿 선택 → 파라미터 입력 → 생성 요청
     │ HTTP POST /prompt (workflow_api.json + 치환)
     ▼
[ComfyUI 로컬 서버]  ── 생성 → 큐 관리
     │ WebSocket / history /view
     ▼
[후처리 게이트]  배경제거 → 픽셀스냅 → 팔레트락 → pixel_size 검사 → manifest.json
     ▼
[애셋 팩 저장소]  Kenney 인덱스 + 생성 애셋 통합 관리 (SQLite FTS)
```

### 4.3 기능 후보 (우선순위 미정 — 논의 필요)
1. **타입별 템플릿**: 아이콘 / 캐릭터 4·8방향 / 걷기·idle 시트 / 타일·타일셋 / 시밀러 텍스처 / UI 프레임
2. **품질 게이트** (sprite-gen + perfect pixel 결합):
   - pixel_size 검사(GCD 방식) → 그리드 안 맞으면 재생성 or 스냅
   - 알파 경계 검사, 프레임 수·크기 검증
   - manifest.json 출력 (frame_layout 포함)
3. **스타일 앵커**: Kenney 팩 이미지 or 유저 제공 3~5장 → 참조 기반 일관 생성 (LoRA 학습은 2단계)
4. **애셋 브라우저**: Kenney(인덱스) + 생성물 통합 검색, 컨택트시트 비교, 채택/기각 큐레이션
5. **배치 모드**: 캐릭터 시트(작물 30종) 같은 대량 생성 큐

### 4.4 확정 사항 (2026-12-09 유저 답변 반영)
- **타겟 엔진: Unity 확정.**
- **하드웨어: GPU 2장 — 16GB + 8GB.** (24GB 풀세트 불가 → 워크플로 분할 전략)

#### Unity 타겟 상세 (조사 완료)
- **임포트 규격**: 모든 스프라이트 동일 PPU (통상 타일 크기 = 16 or 32), Filter Mode **Point**, Compression **None**, Mip Maps off, Pivot=Custom/픽셀 단위
- **Pixel Perfect Camera**: Assets PPU = 스프라이트 PPU 일치, Reference Resolution 320×180 (4x/6x/12x 정수 커버) or 480×270
- **자동화 포인트**: Unity의 시트 임포트는 `.meta` 파일(SpriteImporter: grid by cell size)로 제어 가능 → **앱이 PNG + .meta를 같이 출력하면 에디터 수작업 없이 임포트됨. manifest 스키마를 Unity .meta 필드와 정렬.**
- Snap Settings = 1/PPU, Sprite Atlas 패딩 권장

#### 하드웨어 전략 (16GB + 8GB) — 2차 갱신
| 카드 | 담당 | 가능한 것 |
|---|---|---|
| **16GB (메인)** | 이미지 생성 전부 | SDXL(+LoRA·ControlNet·업스케일), **FLUX.2 klein base 4B + 4walk LoRA(★4방향 걷기시트)**, Z-Image Turbo, Wan 2.2 I2V 5B 한계선 |
| **8GB (서브)** | 경량/보조 | SDXL base batch 1, 후처리·게이트·인덱싱·Pixelbolt 렌더 |
| **불가** | — | Wan 2.2 I2V 14B, Hunyuan3D-2.1 texture, SpriteKiln 풀세트, klein 9B + spritesheet LoRA(한계선) |

- **판단 수정**: svntax 4walk LoRA(klein 4B)로 **4방향 걷기시트가 16GB 내 가능** → 1버전 애니메이션 범위를 "정지 프레임+4방향"에서 **"4방향 걷기시트 포함 검토"로 상향**. 품질 실측 후 확정.
- VFX(불·연기·물)는 확산 모델 대신 **Pixelbolt식 절차적 시뮬** 채택 — GPU 무관, 결정론, 무료
- **ComfyUI 2인스턴스 구성**: `CUDA_VISIBLE_DEVICES`로 GPU별 분리, 포트 8188/8189. 앱이 큐를 두 서버에 라우팅 (klein+LoRA 워크플로→16GB, SDXL·후처리→8GB)
- 기본 모델 2트랙: ①SDXL + pixel-art-xl (8GB 동작, 안정) ②FLUX.2 klein base 4B + 4walk LoRA (16GB, 걷기시트)

### 4.5 남은 열린 질문
- [ ] UI 형태: 웹(로컬) vs 데스크톱(Tauri/Electron)
- [ ] Kenney: All-in-1 인덱싱부터? 필요한 팩만?
- [ ] Wan 2.2 5B I2V가 16GB에서 실제 품질·속도 검증 (8GB는 불가 확인됨)
- [ ] PPU 표준값: 16 vs 32 (미나리깡 타일 크기에서 결정)

### 4.6 다음 조사 항목
- Unity .meta 스키마 상세 (TextureImporter spriteImportMode, spriteSheet 슬라이스 필드) — 앱 출력 포맷 확정용
- pixel-art-xl vs Z-Image pixel LoRA 품질 비교 사례
- 픽셀 스냅 알고리즘 상세 (spritehatch 블록 투표 vs Aseprite Pixel Stylizer 방식)
- FLUX.2 klein FP8의 16GB 실측 사례 (모델 8.78GB+TE 8.07GB — 순차 로드 필요 여부)
- LoRA 학습 로컬 자동화 (sd-scripts, 캐릭터 1명당 소요시간·16GB 가능 여부)
