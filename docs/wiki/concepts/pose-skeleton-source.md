---
status: active
description: "포즈 뼈대를 어디서 얻는가 — 합성(WalkingPoseGenerator·3D 추출), 기존 시트에서 DWPreprocessor 추출, A-포즈 원본 한 장 — 과 흰 배경 합성 전제"
tags: [concept, pose, openpose, dwpose, controlnet]
aliases: [포즈 뼈대 출처, 뼈대 추출, DWPreprocessor 배경색 전제]
confidence: 3
created: 2026-12-13
---
# pose-skeleton-source
뼈대는 세 갈래에서 얻는다 — (가) 합성(WalkingPoseGenerator·Blender/Mixamo 3D 렌더), (나) 기존 시트에서 DWPreprocessor 추출, (다) A-포즈 원본 한 장. 현행 걷기 HD는 (나), 리깅 A-포즈 비교 실험은 (다)이며, 추출의 전제는 배경색이다 — 크로마 그린·검정 배경은 검출이 막히고 흰 배경 합성만 회복했다.

## First Principles
- 검출 실패의 원인은 검출기 선택이 아니라 배경색일 수 있다 — bbox_detector "None"·dw-ll onnx 명시는 이미 지켜졌는데도 검출이 안 됐다(Case 74).
- 실패 원인 분리는 변형 행렬(배경색 × 해상도 × 사전확대 × 크롭)로 한다 — 한 변수만 바꿔 단언하지 않는다(Case 74, [[single-variable-ab-control]]).
- 추출(결정론)과 생성을 나눈다 — 잉크 표로 재현을 확인한다(Case 88).

## Details
**(가) 합성**
- WalkingPoseGenerator(AnotherUtils): 코드로 2~16프레임 OpenPose 스켈레톤 배치, VRAM 0. 약점 — 키포인트가 512 캔버스 기준 하드코딩, 512 근처 유지 필요(Case 54·87).
- Blender/Mixamo 추출: 일관성 1위 경로의 첫 실험이 "걷기 8프레임 OpenPose(Blender/Mixamo 추출)"(Case 79). 3D 렌더→ControlNet(Mixamo류)은 구체 사례 URL 미확보 — 확실도 낮음·미검증(Case 87).
- 달성 사례 공통점 ①움직임·정렬은 3D/스켈레톤 — 근접 로컬 경로(3D/믹사모 실루엣 고정 → 로컬 이미지 모델 리페인트 → 결정론 후처리)는 프로젝트 실행 기록이 없다(Case 85).
- 걷기 실측은 WalkingPoseGenerator 합성이 아니라 기존 4walk 시트의 DWPreprocessor 추출이다(Case 87 비고).

**(나) 기존 시트에서 추출 — 현행 걷기 HD**
- 입력: `source-sheet-v1-301.png`(4walk 런 산출물 512² 4×4, 셀 128², 크로마 그린 배경). DWPreprocessor(bbox_detector "None"·pose_estimator "dw-ll_ucoco_384.onnx"·resolution 512).
- 변형 행렬(Case 74 — 잉크 비율 = 비검정 픽셀 ‰):
| 변형 | front f0 | left f0 | 비고 |
|---|---|---|---|
| 그린 원본 그대로 | 0‰ (전흑) | 다리뼈만 부분 | front 행 4프레임 중 3프레임 0% |
| 서버측 resolution 1024 | 0‰ | — | 해상도 상향 무효 |
| NEAREST 512² 사전확대(그린 유지) | 0‰ | — | 사전확대 무효 |
| 행 크롭(512×128 4인) | — | 점 2개 | 무효 |
| 투명 알파 PNG | 0‰ | — | LoadImage가 검정에 합성 — 검정 배경도 실패 |
| 크로마 매트 뒤 흰 배경 합성 | 72‰ 상체 full | 124‰ 전신 full | 유일한 회복 경로 |
- gray 배경(3.8%)도 white와 비슷. 흰 매트 후에도 프레임마다 편차 — left 행 f0 전신 124‰·f1 다리뼈만 46‰·f3 부분 31‰. 투명 알파 실패는 '채도 있는 단색이면 뭘로든 막힌다'는 뜻일 수 있다 — 검증은 흰/회색만(검정은 실패 실측).
- 첫 단계 고정: `walk_cnet::matte_to_white`(매트 기계는 t5와 같은 matte::remove_background_report). 프레임별 검출 편차는 [FrameSkeleton] ink_permille로 전수 기록, 잉크 0 프레임은 생성에서 제외·기록(조용한 폴백 금지).
- 라이브 1차(Case 88) 잉크(‰) f0~f3: front 74/145/125/139 · left 129/62/65/73 · right 131/52/120/54 · back 4/71/36/8 — 16/16 성공, 전흑 0프레임. back 행이 유독 낮다(뒷면 두상이 추정기의 사람 모델과 어긋난다). 스켈레톤 ~1.8s/프레임, 2차 실측에서 잉크 표 동일(추출은 결정론).
- 스파이크(근사 colorkey)의 front 행은 f0 72‰·f1 976px(0.4%)·f2 0‰·f3 0‰ — 라이브 매트 기계(회화적 그린까지 잡는다)와 다르다. 이 차이가 front 행 회복의 원인인지는 미검증.

**(다) A-포즈 원본 한 장**
- 리깅 비교 실험: 뼈대 원본 `apose-ok-20261213.png`(단색 beige 배경 A-포즈) → DWPreprocessor(bbox None·dw-ll_ucoco_384·scale_stick_for_xinsr_cn=disable) → ControlNetApplyAdvanced(strength 1.0, vae 연결)(Case 83).
- 걷기에 쓸 때는 방향 어휘만 갈아 끼운다 — `walking_direction_suffix`를 함수로 분리해 카드가 어휘만 갈아 끼우게 했다(Case 88).

**배경색 상충**(Case 83 비고): 같은 DWPreprocessor 설정의 배경색 결론이 문서 간 다르다 — 픽셀 기사에서는 흰 배경 0/18 전멸·검은 배경 유지(rig-materials-trial §6.1), 걷기 셀에서는 검정 합성 실패·흰 배경 합성만 회복(Case 74). 입력 도메인이 달라 일반 규칙은 미확정이다(뼈대 원본은 단색 beige 배경 A-포즈).

**픽셀화 노드**(Case 87): PixelArt-Detector(다운스케일+팔레트+픽셀퍼펙트 — AI 산출은 비정수 픽셀 섞임), UnFaker(자동 스케일 감지 — "스케일 감지 실패 시 1로 귀결"). 순서 원칙: 고해상도 생성 → 배경 제거(BiRefNet) → 정수 축소 → 제한 팔레트.

## Related
- [[walk-hd-pipeline]] — (나) 갈래를 실측한 현행 걷기 경로
- [[dwpose-stylized-characters]] — 스타일화 캐릭터의 검출기 조건과 한계
- [[pose-conditioning-consistency]] — 뼈대가 고정하는 것(자세)과 못 하는 것(방향)
- [[walk-sprite-workflow-survey]] — (가) 합성 갈래의 순위와 문헌 수치
- [[rig-materials]] — 관절 좌표·파츠 분리의 승인 가중치 경로

## Grounding (References)
- [[2026-12-12]] — Case 54
- [[2026-12-13]] — Case 74, 79, 83, 85, 87, 88 · hash:890795b, hash:a8d09e2
