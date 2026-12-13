---
status: active
description: "옛 4walk 시트 셀에서 뼈대를 추출하고 ControlNet으로 1024² 프레임 16장을 그려 4096² 시트를 만드는 경로 — 16/16 재현"
tags: [concept, t5, walk, hd, controlnet, dwpose, comfyui]
aliases: [걷기 HD, 걷기 프레임 고해상도, walk_cnet, walk_generate_hd_sheet]
created: 2026-12-13
confidence: 3
---
# 걷기 HD 파이프라인 — 시트 뼈대 추출 후 ControlNet 프레임별 재생성

옛 4walk 걷기 시트(512² 4×4, 셀 128²)의 셀에서 매트→뼈대를 추출하고, 포즈 ControlNet으로 1024² 프레임 16장을 다시 그려 4096² 시트로 조립한다. 1차·2차 실측 모두 16/16 성공이고, 좌우 방향은 포즈 뼈대로 잡히지 않는다.

## First Principles
- 매 프레임을 승인 본 참조 + 프레임별 뼈대로 그린다(Case 88).
- 뼈대 검출은 배경색에 지배된다 — 흰 배경 합성만이 회복 경로다(Case 74).
- 검출 실패 프레임은 제외하고 기록한다 — 조용한 폴백 금지(Case 74).
- 추출은 결정론이다 — 잉크 표로 재현을 확인한다(Case 88).
- QA 어휘는 입력 전제(투명 알파)를 가진다 — 전제가 바뀌면 마스크 원천만 바꾼다(Case 88).

## Details
### 흐름(Case 74·88)
옛 4walk 시트 512² 4×4(셀 128²) → 매트 → 흰 배경 합성(`walk_cnet::matte_to_white`) → DWPreprocessor(res 512) 뼈대 → 1024² NEAREST → ControlNet(strength 1.0) 프레임별 생성 → 4096² 시트(셀 1024×4×4). 입력은 `source-sheet-v1-301.png`(4walk 런 산출물) + `master-reference.png`(hassaku 승인 본).
- 그래프: hassaku → DiffControlNetLoader xinsir → ControlNetApplyAdvanced strength 1.0·vae 연결 + t4_direction_sdxl 식 img2img 참조 체인(ImageScale 1024²→VAEEncode) → KSampler 28/6.0/dpmpp_2m/karras, denoise 0.85. 배선 함정은 [[controlnet-sdxl-graph]](Case 75).
- 프레임별 검출 결과는 ink_permille로 전수 기록되고 잉크 0 프레임은 생성에서 제외된다. 검출 조건은 [[dwpose-stylized-characters]].

### 실측(Case 74·88)
- 성공·소요: 1차 16/16(전흑 0프레임)·2차(같은 소스·독립 시드) 16/16 재현, QA 4행 전부 pass(max_pair 46~72%·presence 13~34%). 총 255s — 스켈레톤 ~1.8s/프레임·생성 웜 ~10-14s/프레임·콜드 첫 프레임 ~60s.
- 신원: 은백 갑옷·붉은 깃털 투구가 16프레임 전부 유지됐다 — 판정은 1차 접촉 인쇄 육안 한 번(반복 실험 없음).
- 스켈레톤 잉크(비검정 픽셀 ‰):

| 행 | f0 | f1 | f2 | f3 |
|---|---|---|---|---|
| front | 74 | 145 | 125 | 139 |
| left | 129 | 62 | 65 | 73 |
| right | 131 | 52 | 120 | 54 |
| back | 4 | 71 | 36 | 8 |

- back 행이 가장 낮다(4~71‰) — 뒷면 두상이 추정기의 사람 모델과 어긋난다. 잉크 표는 2차에서 1차와 동일했다.

### QA — `judge_row_hd`(Case 88)
- 증상: `presence 0·max_pair 0·experimental` — 1차 실측에서 4행 전부. t5 gait 판정 `judge_row`은 알파 마스크(α≥128) 기반인데 HD 프레임은 배경 포함 전부 불투명이라 마스크가 프레임 간 동일하다.
- 처방: 네 코너 평균색과의 색 거리 >48로 주제 마스크를 만들고 판정식은 그대로 쓴다(3종 어휘·15% 경보·1% presence). `measure_registration_hd`와 단위 시험 3건을 추가했다.
- 미검증: 문턱 48은 1차 시트의 연한 세이지 배경 실측 기준 — 비네트 강한 시트에서 재검증. HD 정지 시트 대조군 실측은 없다.

### 한계(Case 88)
- left/right 행은 측면·3/4·뒷면 혼합 — 포즈 뼈대는 자세·보행을 강제하지만 방향까지는 못 한다. 원인(참조 이미지의 정면성·뼈대의 양안 대칭 추정)은 추정이다.
- 소품(검·망토) 2-3프레임 누출 — 음수 프롬프트에 무기 금지어가 없었다(A-포즈 전용 판단으로 뺀 어휘).
- 후속(전부 미검증): 좌우 조준(측면 참조 병용 또는 뼈대 좌표 플립)·소품 음수 재검토. `walking_direction_suffix`는 함수로 분리해 카드가 어휘만 갈아 끼우게 했다.
- 정정: Case 72(HD 방향 시트 매트)가 ControlNet 포즈 경로를 방향의 "정식 해법"으로 적었으나 여기서 "부분 해결"로 판정됐다.

### 구 t5 4walk 경로 — 폴백(Case 46·50·64·76)
- 규격: 4방향×4프레임 128×128(32px). 수율 9/12(75%)으로 T5 유지. GAIT_DIFF_WARN 40→15 보정 — 32px 스냅 걷기 9장의 최소행 gait 16~35가 전부 40 미만이었다.
- ToySurvival 기사 실전: 12/12 pass·등록 오차 0~1px·생성 실패 0(496s).
- 화면은 `walk_generate_hd_sheet`(1024² 프레임 16장 → 4096² 시트)만 부르고 `t5_generate_walksheet`는 폴백 존치로 백엔드가 소유한다. 낡은 안내: 걷기 방법 카드는 `t5_generate_walksheet`(512², 참고용)를 안내한다 — 갱신 카드가 열려 있다(코드 대조로만 확인).

## Related
- [[dwpose-stylized-characters]] — 뼈대 검출의 배경색 조건.
- [[controlnet-sdxl-graph]] — 포즈 ControlNet 그래프.
- [[pose-conditioning-consistency]] — 뼈대가 자세를 고정한다는 근거.
- [[pose-skeleton-source]] — 뼈대 원천(옛 4walk 시트 추출).
- [[original-preservation]] — HD 생성은 가공 없이.
- [[t4-direction-hd]] — 같은 hassaku 참조 체인을 쓰는 방향 경로.
- [[sheet-spec]] — 걷기 시트 규격.
- [[identity-drift]] — 프레임 간 신원.
- [[walk-skeleton-not-detected]] — 뼈대 미검출 질의응답.

## Grounding (References)
- [[2026-12-12]] — Case 46, 50, 64 · hash:fbb02a7
- [[2026-12-13]] — Case 74, 75, 76, 88 · hash:890795b, hash:a8d09e2
