# 조사 — sprite-gen의 캐릭터 시트 품질 기법 (2026-12-12)

> 조사 방법: `D:\Project\sprite-gen`(Apache-2.0, v4.4.0, Python+Pillow+NumPy, 테스트 3,404개) 읽기 전용 분석.
> 목적: "프레임 안에서 캐릭터가 너무 작다·몸이 뭉개진다·프레임 간 신원 붕괴" 문제에 쓸 수 있는 것 추출.
> 보존 사유: 사용자 지시(2026-12-12) — 조사 결과 전부 보존. 원문은 에이전트 보고 그대로.

## 1. 구조·기능 범위

Python CLI(+Codex/Claude skill). **생성도 후처리도 한다** — 생성은 일급 엔진 모듈 `sprite_gen/gen/`이나 백엔드가 codex/grok/openai/higgsfield/antigravity 등 **외부 API 전용**이다 (`docs/gen.md:19-25`). 로컬 Diffusion(SDXL/Flux) 지원은 **없음** — ComfyUI로 생성하는 AssetSmith는 이 저장소의 **프롬프트 문법·후처리·QA 지표**를 이식하는 게 정합적이다. 파이프라인 A(atlas rows): `prepare → gen-set(행 단위 생성) → extract → compose-atlas(+curation)`. 특기 사항: `pixel-draw`는 이미지 모델 없이 **LLM이 팔레트+픽셀 격자 텍스트를 직접 쓰는** 대체 생성로(`docs/pixel-draw.md:1-30`, 8~48px에서 축소본보다 유리).

## 2. 규격·점유율 규칙 (핵심: "작게 보이는" 문제의 직접 처방)

| 항목 | 값 | 근거 |
|---|---|---|
| 기본 셀 | `CELL_SIZE_DEFAULT = 256` | `sprite_gen/gen/prepare.py:41` |
| 안전 여백 | `DEFAULT_SAFE_MARGIN_RATIO = 0.094` "9.4% keeps the same relative reserve at every cell size (256 -> 24px, 128 -> 12px)" | `prepare.py:37-40` |
| 레이아웃 가이드 | 1024px 가이드, crown_y=2×margin, floor_y=height-1-2×margin → **crown ~19%/floor ~81%, 캐릭터 세로 점유 ~62%** | `sprite_gen/gen/__init__.py:140-197` |
| 가이드 프롬프트 | "an upright crown-to-floor span of {floor - crown}% of the frame height" | `__init__.py:158` |
| 프레임 수 | 단순 동작 4, 6이 상한, **9·12 금지** | `docs/states-and-frames.md:80-88` |
| walk 상태 | experimental 명시 | `docs/qa-motion.md:22`, `states-and-frames.md:44` |

점유율에 관한 결정적 경험치: **"image_gen 은 출력 크기가 ~1024px 급 고정이라 '작게 생성'은 불가능하고… 모델이 실제로 따라가는 것은 첨부된 스타일 레퍼런스의 픽셀 블록 굵기다"** — 진짜 저해상 도트(24~64px를 NEAREST 확대)를 레퍼런스로 붙이라는 규칙 (`docs/pixel-unfake.md:109`). 행 프롬프트는 "Spread the {frames} poses evenly across the whole image width"(prepare.py:953), "at least {safe_margin_x} px … safe padding"(956), "Prefer a subtler animation over any change that mutates the character identity"(942)을 쓴다.

## 3. 후처리 — 전제는 "크게 생성 → 결정론 축소"

생성은 ~1024px, 축소·스냅은 모델 호출 없는 결정론 코드(`pixel-unfake.md:113` 역할 계약). 정수 NEAREST 업스케일은 **출력에서만**(`fit_pixel_unfake`의 `logical → NEAREST ×scale`, extract.py:2674).

- **축소 필터**: `lanczos|nearest|kcentroid`. **kcentroid = 소스 블록의 2-means 지배 클러스터 무게중심**으로 1px 아웃라인 생존 (`extract.py:1427-1453`). "LANCZOS over the keyed RGBA itself drew a light rim and key tint" — 커버리지만 LANCZOS, 색은 분리 매핑하는 `resize_cell`로 교체한 사고 기록(`extract.py:1498-1501`, `CHANGELOG.md:1702`, 합성 피그마 기준 137~978px 오염 제거).
- **pixel_unfake**: 피치 검출(소수 pitch, 위상은 `_best_phase` 실측) → 격자 스냅 → kCentroid → **행 전체 공유 팔레트(`palette_size` 기본 48, 프레임 간 색 플리커 제거)** → alpha 이진화 → 정수 NEAREST. `detail_bias` 기본 on(share ≥ 0.40, luma < 70/255), `--fit-outline` 강도 **0.62** 경계 픽셀 암화로 1 논리픽셀 외곽선 보장(`extract.py:2631-2650`, 3687).
- **프레임 정합**: `register_row_frames` — **상체 65%의 알파 겹침을 최대화하는 정수 시프트**(slack 8/3px, `extract.py:2418-2474`). 배치는 `align_x foot-centroid`(하위 20% 알파=다리) + `align_y bottom`이 기본(2026-07-04 승격, `extract.py:1478-1483`); pixel_unfake 경로에선 alpha-centroid를 **프레임마다** 적용해 등록 잔차 지터 σ 27.2px → 0.2px(`pixel-unfake.md:24`).
- **크로마키**: peel 금지, soft-alpha unmix(안티에일리어싱 머리카·얇은 외곽선 보존, `docs/chroma-alpha.md:1-5`). 키 자동 선택은 1% 백분위 거리 + **최근접 피사체 픽셀이 지우기 반경 96 이내면 경고**(`prepare.py:243,446-484`).
- **패킹/검증**: compose_atlas는 동일 인스턴스 셀 재사용, 희소 프레임 하한 `ceil(sqrt(w*h))`(character, `spec/subject.py:1-20`).

## 4. 교훈(실패·되돌린 결정)

- **축소 비율은 행당 하나**: 포즈마다 축소하면 대검을 뻗은 프레임만 몸이 작아졌다(greatsword 39px/256칸). `fit_scale` 하나로 통일, "A weapon held far to one side costs size in a square cell: give such a row a wider cell" (`CHANGELOG.md:1388`, `pixel-unfake.md:38`).
- **스타일 재기술 금지**: 2026-07-05 사고 — 기본 프롬프트의 "compact chibi/chunky/thick outline" 조항이 슬림 베이스를 계속 뭉툭하게 되돌림. `STYLE_DEFAULT` = 레퍼런스 정확 추종+금지선만(`prepare.py:60-69`).
- **conform(논리 높이 강제 축소) 제거**: "칸을 병합해 디테일(눈·아웃라인)을 갈라먹는다" — 재등장 시 요란히 거부(`pixel-unfake.md:50`).
- **피치/위상 오차**: 위상이 pitch/2 밀면 "캐릭터 눈 4행이 3행으로 병합"(`pixel-unfake.md:65-70`); own 피치가 합의 패밀리(비율 1.1) 밖이면 행 전체가 콩알로 붕괴한 회귀(2026-07-22).
- **9/12프레임**: duplicate bodies·sparse frames·slot collapse 증가(`states-and-frames.md:86`). 모션 실패 행은 **로컬 리페어 금지, 행 재생성**(`qa-motion.md:30`). 작게 그려진 워커는 비디오 모델이 리프레임한다는 교훈(`CHANGELOG.md:1545`).

## 5. 보행 지표·임계값

| 지표 | 수식/임계값 | 근거 |
|---|---|---|
| G6 걸음 대안 | `WALK_CONTACT_RATIO_MIN = 0.4` — contact 프레임 쌍 차이 < contact↔passing 평균 차이의 40%면 "weak leg alternation" | `gen/pixel_gates.py:65,214-219,343` |
| 스탠스 검증 | ≥3 고유 포즈, 발 baseline 수직이동 ≤1px, 면적 변화 ≤1.25배, 치수 변화 ≤max(1,min×0.25), 역방향 ±0.25px, 순이동 ≥1px, RMSE ≤ max(0.5, ptp×0.1) → confidence 0.9 | `qa/motion.py:204-248,408` |
| 스팬 간 속도 | 불일치 >25% → needs-review | `qa/motion.py:369-371` |
| 근접 실루엣 | `NEAR_SILHOUETTE_IOU = 0.98` | `qa/motion.py:41` |
| 행 점수 | dHash 유사도 최소 0.55 미만 −10, motion_presence < 0.01 −12, 프레임 수 불일치 −35−10×차 | `qa/score.py:27,100-104` |
| gait floor | walk 0.6s / run 0.35s 미만 컷 = 1스텝, `STEP_RATIO_MAX 0.85`, size-hold 1%/3% | `docs/video-pipeline.md:461-497` |

## 6. AssetSmith 즉시 적용 권고 (원문 보존)

| # | 권고 | 근거 | 기대 효과 | 난이도(Rust) | 리스크 |
|---|---|---|---|---|---|
| 1 | **crown/floor 레이아웃 가이드**를 시트 프롬프트+조건 이미지로 삽입. 128px 칸이면 margin 12, crown 19%/floor 81%, "crown-to-floor span of 62%" 문장까지 복제 | `__init__.py:140-165` | '너무 작다' 직격 — 스케일 고정, 머리 위 보브 여유 확보 | 중 | 모델이 가이드 자체를 그려넣을 수 있음("Do not reproduce the layout guide" 문장 필수) |
| 2 | **16프레임 한 시트 → 4~8프레임 행 분할**(방향별 1행씩, gen-set처럼). 9/12프레임 슬롯 붕괴 교훈 + walk는 실험적 상태 | `states-and-frames.md:86`, `qa-motion.md:22` | 신원 붕괴·빈 칸 감소 | 하 | 생성 호출 수 증가(로컬이니 시간만 소모) |
| 3 | **스타일 SSOT=레퍼런스 이미지**, 프롬프트에 체형/아웃라인 재기술 금지, "match the attached reference EXACTLY" 문법 | `prepare.py:60-69,944-947` | 프레임 간 신원 붕괴 완화 | 하 | LoRA만으로 레퍼런스 미첨부 시 효과 반감(추론) |
| 4 | **kcentroid 축소 포팅**(2-means 블록 중심) + 행 전체 **fit_scale 하나**(공유 팔레트 48·outline 0.62는 2차) | `extract.py:1401-1453,2631` | '몸이 뭉개진다' 완화 — 512→128 축소 시 아웃라인 생존 | 중(NumPy로 단순) | k-means 근사 시 결정론 깨질 수 있음 — 고정 시드 필요 |
| 5 | **LANCZOS 직접 축소 금지** — 커버리지/색 분리 매핑으로 대체 | `extract.py:1498-1501`, `CHANGELOG.md:1702` | 가장자리 밝은 림·키 틴트 제거 | 하 | — |
| 6 | **register_row_frames + foot-centroid/bottom 정렬** 포팅 | `extract.py:2418-2474,1478` | 프레임 간 몸통 흔들림·발 떠있음 제거 | 하(정수 시프트 탐색) | 상체 65% 가정은 인간형 전제 — 네옴형 캐릭터면 보정(추론) |
| 7 | **G6+dHash QA 게이트 자동화**: contact 비율 0.4, dHash 0.55, motion_presence 0.01, min_used_pixels ⌈√(w·h)⌉ — 통과 못한 행만 재생성 | `pixel_gates.py:65`, `qa/score.py`, `spec/subject.py` | 낮은 품질 행의 조기 선별, 재롤 비용 절감 | 하 | 인간형 외 실측 부재 |
| 8 | **크로마키 전제 생성 + unmix/despill**: 배경을 단일 키색으로 강제하고 YCbCr soft-alpha unmix, 키-피사체 최근접 거리 96 검사 | `chroma-alpha.md`, `prepare.py:243` | 배경 잔여·외곽선 침식 제거 | 중 | pixel-art-xl이 배경을 체커보드로 그리면 전멸(`gen.md:633`) — 사전 검출 필요 |
| 9 | **무기/소품이 뻗은 행은 셀 확대**(128→ wider cell) 또는 점유율 경고 | `pixel-unfake.md:38` | fit_scale 과소 축소 방지 | 하 | 게임 측 레이아웃 제약(추론) |
| 10 | 장기: **pixel_unfake 피치 검출** 이식(소수 pitch+실측 위상) — SDXL 가짜 도트를 진짜 격자로 스냅 | `pixel-unfake.md:56-58` | 청키 픽셀 완성도 | 상 | 구현 복잡, 위상 오차 시 역효과 |

핵심 전제 재확인: 이 저장소는 **"작게 생성"을 불가능으로 보고 "크게 생성 → 결정론 후처리"가 정답**이라는 철학(`pixel-unfake.md:109`)이며, AssetSmith의 128px 칸 문제는 셀을 직접 줄이는 게 아니라 **생성 해상도를 크게(칸당 ≥256px 권장, 근거 `CELL_SIZE_DEFAULT=256`)** 유지한 채 4~6번 권고로 내려앉히는 방향이 문서와 일치한다.
