# 조사·실증 — 걷기 프레임 고해상도: 기존 시트 뼈대 추출 후 ControlNet 프레임별 재생성 (2026-12-13)

> 카드 '걷기 프레임 고해상도 — 기존 시트 뼈대 추출 후 ControlNet 프레임별 재생성'
> (마일스톤 '원본 크게 — 고해상도 생성과 결정론 축소'). 방법: 로컬 ComfyUI API로
> 512² 4walk 런 원본에서 셀을 잘라 DWPreprocessor 뼈대 추출을 시험하고(스파이크,
> `%TEMP%/asm-walk-spike/`), 확정한 그래프를 `walk_cnet.rs` 러너로 옮겨 16프레임
> 온전 경로를 실측(`cargo test --lib live_walk_hd_full_sheet_16_frames -- --ignored`).
> 선행 문서: `2026-12-12-rigpose-trial.md` §9(xinsir+DiffControlNetLoader 6/6),
> `2026-12-12-workflow-survey.md`. 원문은 에이전트 보고 그대로.

## 1. 한눈 요약

- **DWPreprocessor 관절 검출은 크로마 그린 배경에 막힌다** — 흰 배경 합성(매트 뒤
  합성)이 유일한 회복 경로였다(§2 변형 행렬). 해상도·사전확대·행 크롭은 전부 무효.
- 흰 매트 적용 후 **16/16 프레임에서 관절이 검출됐다**(라이브 1차 실측 — 잉크 4‰~145‰,
  §3 표). 부분 검출(다리뼈만·상체만)도 있으나 전흑은 0프레임.
- 온전 경로(매트→추출→1024² NEAREST→ControlNet 생성→시트 조립)가 **16/16 성공**,
  시트 4096², 총 255s(스켈레톤 ~1.8s/프레임 + 생성 웜 ~10-14s/프레임 — §9 실측과 일치).
- **좌우 측면 한계 학습(카드 부가 검증)**: 포즈 뼈대는 자세(스탠스·보행)를 강제하지만
  **방향(정면/측면)까지 강제하지는 못한다**. 행별 육안(§4): front 행은 정면 유지·
  back 행은 뒷면 유지가 뚜렷한데, left/right 행은 측면·3/4·뒷면이 섞였다.
  t4의 "프롬프트만으로 측면 불가" 한계(2026-12-12 실측)는 포즈 조건으로 **부분
  해결** — 자세·보행 이식은 되지만 좌우 정밀 조준은 후속 과제.
- 소품 누출이 일부 프레임에서 관측(검·망토 2-3프레임) — 음수 프롬프트에 무기 금지어가
  없었다(rigpose §3.2의 weapon 금지는 A-포즈 전용 판단으로 뺐다). 후속 조정 지점.
- QA 어휘의 HD 맹점: t5 gait 판정(알파 마스크)은 **불투명 배경 HD 프레임에서 전부
  presence 0** — 프레임이 달라도 알파가 전부 255라 마스크가 같다. `judge_row_hd`
  (코너 배경색 거리 마스크)로 정정(§5).

## 2. 스파이크 — 관절 검출 변형 행렬 (AC#1 전 단계)

소스: `docs/reference/walk-hd-trial/source-sheet-v1-301.png` — 4walk 런 산출물
(`%TEMP%/asm-warrior-variants` v1-raw-301, 512² 4×4, 셀 128²) 보존본.
DWPreprocessor: bbox_detector "None"·pose_estimator "dw-ll_ucoco_384.onnx"·
scale_stick_for_xinsr_cn "disable"(§7 준비본·§9 실측 조건 고정).

| 변형 | front f0 | left f0 | 판정 |
|---|---|---|---|
| 그린 원본 그대로 (res 512) | **0‰ 전흑** | 다리뼈만 부분 | 실패 |
| 그린 원본, res 1024 | 0‰ | — | 해상도 무관 |
| NEAREST 512² 사전확대 (그린 유지) | 0‰ | — | 사전확대 무효 |
| 행 크롭 512×128 (4인 1검출) | — | 점 2개 | 무효 |
| 투명 알파 PNG | 0‰ | — | LoadImage가 검정 합성 — 검정도 실패 |
| **크로마 매트 뒤 흰 배경 합성** | **72‰ 상체 full** | **124‰ 전신 full** | **유일 회복** |
| 회색(0xB0B0B0) 매트 (left f1) | — | 38‰ | 흰과 비슷 |

- front 행을 흰 매트로 전수 시험: f0 72‰·f1 976px(0.4%)·f2 0‰·f3 0‰ — 그린 원본보다
  낫지만 front 행 자체가 검출이 까다로운 포즈(정면·다리 벌림)였다. 라이브 파이프라인의
  매트 기계는 ffmpeg colorkey가 아니라 repo의 `matte::remove_background_report`(t5와
  동일)다 — 실제 시트의 회화적 그린까지 잡는다(스파이크는 근사 colorkey 사용).

## 3. 라이브 1차 실측 — 16프레임 온전 경로 (2026-12-13)

- 입력: source-sheet-v1-301.png + `docs/reference/walk-hd-trial/master-reference.png`
  (apose-ok-20261213.png와 동일 — hassaku 승인 본, §9가 같은 모델에서 ControlNet 6/6).
- 그래프: `walk_cnet::build_extraction_workflow`(LoadImage→DWPreprocessor→SaveImage,
  res 512) + `build_generation_workflow`(체크포인트 hassaku → DiffControlNetLoader
  xinsir → ControlNetApplyAdvanced strength 1.0·vae 연결 + t4_direction_sdxl 식
  img2img 참조 체인(ImageScale 1024²→VAEEncode) → KSampler 28/6.0/dpmpp_2m/karras,
  denoise 0.85).
- 결과: **16/16 프레임 성공** — 스켈레톤 잉크(‰):

| 행 | f0 | f1 | f2 | f3 |
|---|---|---|---|---|
| front | 74 | 145 | 125 | 139 |
| left | 129 | 62 | 65 | 73 |
| right | 131 | 52 | 120 | 54 |
| back | 4 | 71 | 36 | 8 |

- back 행이 유독 낮다(뒷면 두상이 추정기의 사람 모델과 어긋난다) — 그래도 16프레임
  전부 비지 않았고(전흑 0), 잉크 4‰ 뼈대로도 back 방향 프레임이 생성됐다(§4).
- 소요: 총 255s (16 추출 + 16 생성 + 조립). 웜 생성 ~10-14s/프레임 — rigpose §9의
  10~13s/장과 일치. 콜드(체크포인트 로드) 첫 프레임 ~60s.
- 시트: 4096²(셀 1024×4×4), `%TEMP%/asm-walk-hd-live/sheet-live.png`.

## 4. 육안 판정 — 시트 접촉 인쇄(라이브 1차)

| 축 | 관찰 |
|---|---|
| 신원 일관(16프레임) | 은백 갑옷·붉은 깃털 투구 — 참조(마스터 승인본) 신원이 16프레임 전부 유지 |
| 보행(스탠스 변화) | 행마다 contact↔passing 스탠스 변화가 뚜렷하다 — 뼈대의 다리 위치가 프레임마다 다르게 반영 |
| front 행 | 정면 유지 — 뼈대가 정면이면 정면으로 나온다 |
| back 행 | 뒷면 유지 — 잉크 4‰ 뼈대였어도 뒷면으로 나왔다 |
| **left/right 행** | **측면·3/4·뒷면 혼합** — 포즈가 자세를 강제해도 방향은 강제하지 못한다(스파이크 gen-44002/44003과 같은 결론) |
| 소품 | 2-3프레임에서 검·망토 누출 — 음수에 무기 금지어 없음(조정 지점) |
| 해상도 | 1024² 프레임 — 기존 4walk 512² 대비 셀당 4배 변, 캐릭터 점유율 높음 |

**결론(카드 부가 검증 — 좌우 측면 한계 학습)**: ControlNet 포즈 경로는
"프롬프트만으로 측면이 안 나온다"는 t4 한계를 **부분 해결**한다 — 자세·보행
강제는 확실하고 정면·뒷면 고착은 깨진다. 그러나 좌우 방향의 정밀 조준은 포즈만으로
불충분하다(참조 이미지의 정면성이 당기는 것과 뼈대의 양안 대칭 추정이 원인으로
추정 — 미검증). `walking_direction_suffix`를 함수로 분리해 뒤 카드가 어휘만
갈아 끼울 수 있게 뒀다. 반복 실험은 t4 2차 실측 선례대로 하지 않는다.

## 5. QA 어휘의 HD 맹점과 정정

- t5 gait 판정(`judge_row`)은 알파 마스크(α≥128) 기반 — HD 프레임은 배경 포함
  전부 불투명이라 마스크가 프레임 간 동일 → 라이브 1차 실측에서 4행 전부
  `presence 0·max_pair 0·experimental`(프레임이 분명히 다른데도).
- 정정: `walk_cnet::judge_row_hd` — 네 코너 평균색(배경)과의 색 거리(>48)로
  주제 마스크를 만들고 같은 판정식(3종 어휘·15% 경보·1% presence)을 적용한다.
  등록 측정도 같은 맹점이라 `measure_registration_hd`로 상체 무게중심을 HD
  마스크에서 구한다. 단위 시험 3건(`hd_motion_mask_sees_subject…` 등).
- **정정 후 2차 라이브 실측(2026-12-13, 같은 소스·독립 시드)**: 16/16 재현,
  QA **4행 전부 pass** — front max_pair 57%·presence 32%, left 60/18, right
  46/13, back 72/34. 보행 모션이 15% 경보를 크게 넘는 실측으로 확인됐다
  (생성 프레임이 정지 시트가 아니다). 스켈레톤 잉크 표도 1차와 동일(추출은
  결정론 — 같은 입력에 같은 검출).
- 한계: 배경 비네트가 강한 생성에서 코너 평균이 배경을 못 대표하면 마스크가
  새거나 뚫린다 — 문턱 48은 1차 시트 배경(연한 세이지) 실측 기준.

## 6. 후속 (무소속 카드 후보)

- 좌우 방향 정밀 조준 — 측면 참조(앵커) 병용 또는 뼈대 좌우 플립 처리. t4 후속
  카드('방향에도 ControlNet 포즈 경로')와 같은 벽 — 함께 푸는 것을 권한다.
- 소품 누출 — 음수 프롬프트에 `weapon, sword, shield` 재검토(rigpose §3.2는
  A-포즈용으로 뺐지만 보행 프레임에서는 누출이 실측됐다).
- 배경 비네트 강한 시트에서 `judge_row_hd` 문턱 재검증.

## 산출물

- 본 문서 `docs/reference/research/2026-12-13-walk-hd-trial.md`
- 보존본 `docs/reference/walk-hd-trial/` — 소스 시트(262KB)·마스터 참조(815KB)
- 코드 `src-tauri/src/walk_cnet.rs`(라이브 테스트가 실측 재현 경로)
- 실행 부산물 `%TEMP%/asm-walk-spike/`(스파이크 스켈레톤 17장)·
  `%TEMP%/asm-walk-hd-live/`(라이브 스켈레톤·프레임·시트) — 커밋하지 않음
- 원시 지식 `docs/raw/2026-12-13.md` Case 74(배경색 검출 실측)·Case 75(그래프 400)
