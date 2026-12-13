---
status: active
description: "DWPose 뼈대 검출이 전흑이거나 0건일 때는 대조군 사진으로 모델과 입력을 가르고 bbox None 과 꽉 찬 크롭, 배경색 변형 행렬을 차례로 본다"
tags: [answer, dwpose, rigging]
aliases: [DWPose 검출 0건, 뼈대 전흑, DWPreprocessor 사람 0, 관절 검출 실패]
created: 2026-12-13
confidence: 3
---
# 뼈대(DWPose) 검출이 전흑이거나 0건일 때 무엇부터 보나?
대조군 사진 한 장으로 모델과 입력을 가른 뒤, bbox 없음 + 꽉 찬 크롭, 배경색 변형 행렬 순으로 본다 — 실패 프레임은 제외하고 기록한다.

## Answer
1. **대조군 사진 한 장으로 모델 자체와 입력을 갈라본다.** 갑옷 기사 일러스트의 사람 최고점수 0.013(최고 클래스 점수 0.804 cls 33 — 연으로 판정), 픽셀 2× 는 9.999999747378752e-05, 대조군 사진은 0.943 — 모델·전처리는 정상이고 입력이 문제다. 진단은 임시 스크립트로 검출기만 단독 실행했다(Case 61).
2. **`bbox_detector: "None"` + 캐릭터를 꽉 채운 크롭.** COCO 사진으로 학습한 YOLO-X 검출기는 갑옷·픽셀아트 인물을 사람 클래스로 보지 않지만, 포즈 추정기는 검출 상자만 있으면 작동한다. `ImageCrop` x200 y40 w440 h1160 으로 몸·얼굴·손 관절 JSON(5,275B)을 얻었다. `pose_estimator: "dw-ll_ucoco_384.onnx"` 를 지정해야 하고(기본값은 torchscript), 가중치는 `custom_nodes/comfyui_controlnet_aux/ckpts/yzd-v/DWPose/` 를 본다(`models/DWPose` 가 아니다). CUDA 공급자 경고는 무해하다 — OpenVINO 실패 뒤 CPU 로 동작한다(Case 61). 확정 경로는 LoadImage → ImageCrop → DWPreprocessor(bbox None, res 1024) → SavePoseKpsAsJsonFile: 일러스트 18/18, 픽셀 기사 최고 11/18(Case 82).
3. **배경을 변형 행렬로 바꿔본다.** 걷기 셀(4×4 512², 크로마 그린, 셀 128²): 그린 원본 front f0 0‰(전흑) · 서버측 resolution 1024 → 0‰ · NEAREST 512² 사전확대 → 0‰ · 행 크롭 → 점 2개 · 투명 알파 PNG → 0‰(LoadImage 가 검정에 합성 — 검정 배경도 실패) · 크로마 매트 뒤 흰 배경 합성 → front 72‰·left 124‰(유일한 회복 경로). 흰 매트 뒤에도 프레임마다 편차가 있다(left 행 124·46·31‰). 흰 배경 합성이 뼈대 추출의 첫 단계다(`walk_cnet::matte_to_white`, Case 74).
4. **검출 실패 프레임은 제외하고 기록한다.** 프레임별 잉크 비율(ink_permille)을 전수 기록하고, 잉크 0 프레임은 생성에서 제외·기록한다 — 조용히 txt2img 로 대체하지 않는다(Case 74).
5. **c=1.000 은 위치 정확도가 아니다.** 일러스트 18/18 이 전부 c=1.000 인데도 양고반이 실제 골반보다 위·안쪽이고 팔꿈치가 장갑 경계에 1~2픽셀 낮다 — 신뢰도 점수와 위치 정확도는 별개다. 관절 좌표는 사람이 고치는 초안이다(Case 82).

**배경색은 입력마다 반대다.** 걷기 셀은 흰 배경 합성만 회복(Case 74). 픽셀 기사는 흰 배경 0/18 전멸이고 검은 배경 유지가 최선이며, 크롭에 방패·깃털을 남기고(타이트 크롭은 전멸) 스무딩은 악화다(Case 82). 입력이 달라 어느 쪽이 일반 규칙인지는 미검증 — Case 74 의 검증은 흰/회색만 했다.

**판정은 원본 위 겹침 그림과 좌표 데이터로.** DWPose 렌더 이미지의 토폴로지 선을 좌표 결함으로 보고하지 않는다 — JSON 좌표는 골반 좌우 125px 분리·다리 평행이다(Case 82).

정정: 1차(Case 61)는 다리가 X자로 교차하고 골반이 한 점이라고 적었으나 2차(Case 82)가 렌더 이미지의 시각 인상으로 재판정했다 — 데이터는 교차하지 않는다.

## Related
[[dwpose-stylized-characters]] · [[walk-hd-pipeline]] · [[pose-skeleton-source]] · [[single-variable-ab-control]]

## Grounding (References)
- [[2026-12-12]] — Case 61 · hash:0dab58e
- [[2026-12-13]] — Case 74, 82 · hash:890795b, hash:8197a6f
