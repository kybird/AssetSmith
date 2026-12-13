---
status: active
description: "리그 재료의 로컬 도달 범위. 관절 좌표는 DWPreprocessor(bbox None) 경로로 확정, A-포즈 생성은 포즈 조건 6/6, 파츠 분리는 갑옷·픽셀 도메인에서 무너진다"
tags: [concept, rig, dwpose, bodysegment, apose, controlnet, comfyui]
aliases: [리그 재료, 관절 좌표, 파츠 분리, A-포즈 생성, BodySegment, SavePoseKpsAsJsonFile]
created: 2026-12-13
confidence: 3
---
# 리그 재료 — 관절 좌표·파츠 분리·A-포즈 입력

리깅 입력의 로컬 실증 결과다. 관절 좌표는 DWPreprocessor 경로로 확정되고(일러스트 18/18, 픽셀 기사 최고 11/18), A-포즈 생성은 포즈 조건이 프롬프트만보다 낫고(6/6 vs 4/6), 파츠 분리는 일러스트 body·feet과 픽셀 r_arm·head만 쓸 만하다.

## First Principles
- 관절 좌표는 자동 초안 + 사람 보정이 전제다(Case 61).
- 검출기는 건너뛴다 — `bbox_detector: "None"` + ImageCrop(Case 61·82).
- 같은 자세가 필요한 단계에는 뼈대 조건으로 각도를 고정한다 — 시드 다양성이 필요 없다(Case 83).
- 관절 좌표 절단 알고리즘은 단순·확정이지만 상위 마스크 품질과 관절 정확도가 안 좋으면 결과도 무너진다(Case 82).
- 미승인 가중치는 받지 않는다 — 실험은 승인 3종만(Case 82).

## Details
### 관절 좌표 — 확정 경로(Case 82)
- 경로 A: LoadImage → ImageCrop → DWPreprocessor(bbox None, pose_estimator `dw-ll_ucoco_384.onnx`, res 1024) → SavePoseKpsAsJsonFile.
- 수율: 일러스트 18/18(전부 c=1.000) 2.1s, 픽셀 기사 최고 11/18. 포즈 1장 2.0~4.2s·파츠 7그룹 2.1~4.0s(전부 CPU).
- 겹침 판정(일러스트): 어깨·팔꿈치·손목·무릎·발목은 실제 관절과 일치. 어긋남 — 양고반(Rhip 129/Lhip 254, 440px 캔버스)이 실제 골반보다 위·안쪽, 목이 칼라에 약간 낮음, 팔꿈치가 장갑 경계에 1~2픽셀 낮음, 코·눈·귀는 투구에 찍힘.
- 픽셀 기사 11/18 — 상체 초안만 가능. 맞는 것: 머리 그룹·오른어깨·오른손목·양고반. 어긋남: 오른팔꿈치가 손 쪽, 왼팔꿈치가 방패 면 위에 오검출. 누락(c=0): 목·왼어깨·왼손목·양무릎·양발목.
- 정정: 1차(Case 61)의 '다리 X자 교차·골반 한 점'은 DWPose 렌더 이미지의 토폴로지 선이 만든 시각 인상이다 — JSON 좌표는 골반 좌우 125px 분리·다리 평행.

### A-포즈 생성(Case 83)
- 리깅 입력은 A-포즈다(설계 §14.2). 체크포인트 `hassakuXLIllustrious_v30`, 832×1216·steps 28·cfg 6.0.
- 프롬프트만(음수 v1, 시드 8개): 적합 3 + 부분 적합 1 + 부적합 4 — 수율 37.5%. 실패 4장 전부 '손 앞 모음' 계열(합장 3·상체 숙임 1). T-pose 0/8, 2인 0/8.
- 음수 v2 = v1 + `hands together, clasped hands, praying, hands in front of chest, hunched, crouching, shrug`.
- 비교(같은 시드 6개·음수 v2): 프롬프트만 4/6(합장 계열 0/6, 팔 벌림 각도가 시드마다 들쭉날쭉) vs 포즈 조건 strength 1.0 6/6(6장 전부 뼈대와 같은 각도, 시드 간 편차 0). 장당 프롬프트만 7.2~7.3s·포즈 조건 10.0~13.4s.
- 결정: 리깅 기본 자세 생성은 포즈 조건 경로, 음수 v2는 다음 실행부터 쓴다. 시드마다 투구·장식 세부가 달라 시드·프롬프트를 고정하고 자세 문구만 바꾼다.
- 미검증: strength 0.5~0.7 중간값, 사람이 그린 뼈대 원본(v2 효과는 표본 6).

### 파츠 분리 — BodySegment(Case 61·82)
- 한 노드는 켠 클래스의 합집합 마스크 1장만 낸다 — 부위별 파일은 노드를 여러 개 돌린다(그룹 7종, 처리 해상도 512 고정).
- 마스크 픽셀 수(alpha≥128): 일러스트 — head 54px(투구가 얼굴·머리를 가림)·body 122,899px·l_arm/r_arm 1,272/240px·l_leg/r_leg 3,645/157px·feet 24,693px. 픽셀 — head 2,063px·body 9,085px·l_arm/r_arm 27/3,339px·l_leg/r_leg 0px·feet 461px.
- 갑옷 팔·다리는 사진 학습 Left/Right-arm·leg 클래스가 거의 못 잡는다(도메인 갭). 쓸 만한 것은 일러스트 body·feet, 픽셀 r_arm·head뿐.
- 관절 좌표 절단(팔꿈치·무릎에서 어깨→손목 축의 수직 반평면): 일러스트 왼팔 upper 479px/fore 793px·왼다리 622px/3,023px은 양쪽 생김(파편 수준). 나머지는 한쪽 빈값이거나 좌표 누락으로 실행 불가.

### 가중치·미검증 후보(Case 82)
- 승인 3종: yolox_l.onnx 216,746,733B·dw-ll_ucoco_384.onnx 134,399,116B(yzd-v/DWPose = apache-2.0), deeplabv3p-resnet50-human.onnx 47,210,581B(CC0-1.0). sam3.pt 3,450,062,241B(other·Meta gated)는 미승인·미다운로드.
- 미검증(미실행): WanAnimatePreprocess(ViTPose+YOLO onnx)·SCAIL-Pose NLF 3D — 가중치 미승인. SAM3_Detect — 미승인. easy humanSegmentation — 첫 실행 자동 다운로드라 실행 안 함. ComfyUI-See-through·ComfyUI-Magos-Nodes — README 근거만(코드 미확인).

## Related
- [[dwpose-stylized-characters]] — 검출기 우회·배경색 조건.
- [[pose-conditioning-consistency]] — 포즈 조건 6/6의 일관성 실측.
- [[controlnet-sdxl-graph]] — 포즈 조건 그래프.
- [[partial-regen-simple-path]] — 방패 뒤 관절 노출용 인페인트.
- [[local-only-constraint]] — 전부 로컬 ComfyUI 실행.
- [[candidate-license-vram-matrix]] — 가중치 라이선스·승인.

## Grounding (References)
- [[2026-12-12]] — Case 61 · hash:0dab58e
- [[2026-12-13]] — Case 82, 83 · hash:8197a6f, hash:a8d09e2
