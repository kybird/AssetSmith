---
status: active
description: "포즈 뼈대(ControlNet) 조건의 한계 — 자세·보행·스탠스는 강제하지만 좌우 방향은 못 잡는다; A-포즈는 6/6 일관, 걷기 left/right는 혼합(부분 해결)"
tags: [concept, controlnet, pose, consistency, walk-cycle]
aliases: [포즈 조건 일관성, 뼈대 조건 한계, 방향 강제 불가]
confidence: 4
created: 2026-12-13
---
# pose-conditioning-consistency
포즈 뼈대 조건은 자세는 고정하지만 방향은 못 잡는다. A-포즈 생성에서는 포즈 조건이 6/6(프롬프트만 4/6)이고 시드 간 자세 편차 0이지만, 걷기에서는 left/right 행이 측면·3/4·뒷면 혼합으로 나와 "방향의 정식 해법" 가설은 부분 해결로 기각됐다.

## First Principles
- 수율보다 값진 것은 일관성 — 어떤 시드를 뽑아도 같은 자세라 파츠 분리·관절 추정 계획을 미리 세울 수 있다(Case 83).
- '편차 0'은 정면 A-포즈 한 자세의 결과 — 다른 자세·방향으로 확장하지 않는다(Case 83 비고).
- 부정어는 탈락 사례의 계열별로 보강한다(v1 → v2) — 같은 자세가 필요한 단계에는 시드 다양성이 필요 없다(Case 83).

## Details
**A-포즈**(Case 83 — hassakuXLIllustrious_v30, 832×1216·steps 28·cfg 6.0)
- 1차 프롬프트만(음수 v1), 시드 8개: 적합 3 + 부분 적합 1 + 부적합 4 — 수율 37.5%. 실패 4장 전부 '손 앞 모음' 계열(합장 20261215·20261216·20261220, 상체 숙임 20261217). T-pose 0/8, 2인 0/8. 107s — 첫 장 54.4s, 이후 8.0~8.1s/장.
- 음수 v1에는 `hands on hips` 만 있고 '앞으로 모으는 손'이 빠져 있었다 → 음수 v2 = v1 + `hands together, clasped hands, praying, hands in front of chest, hunched, crouching, shrug`.
- 비교(같은 시드 6개 20261301~20261306·같은 프롬프트·음수 v2 첫 실전, 육안 판정):
| 팔 | 적합 | 관찰 |
|---|---|---|
| 프롬프트만 | 4/6 | 팔 벌림 각도가 시드마다 들쭉날쭉, 2장은 몸통에 붙기 직전 — 합장 계열 0/6 |
| 포즈 조건(strength 1.0) | 6/6 | 6장 전부 뼈대와 같은 각도 — 팔 각도·다리 벌림·정면성의 시드 간 편차 0, 갑옷·붉은 깃털 유지 |
- 소요: 프롬프트만 7.2~7.3s/장(첫 장 61.7s), 포즈 조건 10.0~13.4s/장. 12/12 성공 — hassaku+`DiffControlNetLoader` 실행 오류 0.
- 결정: 리깅 기본 자세 생성은 포즈 조건 경로, 음수 v2는 다음 실행부터 쓴다. 보류 — 앱 연결은 '포즈 조건 재그림' 카드. 미검증 — strength 0.5~0.7 중간값, 사람이 그린 뼈대 원본(v2 효과는 표본 6으로 예비적).
- 시드마다 투구·장식 세부가 달라, 리깅 대상은 시드·프롬프트를 고정하고 자세 문구만 바꾼다(20261213이 최고 품질).

**그래프 배선 함정**(Case 75) — xinsir 포즈 ControlNet은 diffusers 포맷, `DiffControlNetLoader`는 model을 입력으로 받아 CONTROL_NET만 돌려준다. KSampler의 `model`은 체크포인트 model 출력에 직결한다.
- 증상: `{"error": {"type": "prompt_outputs_failed_validation", "message": "Prompt outputs failed validation", "details": "", "extra_info": {}}, "node_errors": {"10": {"errors": [{"type": "return_type_mismatch", "message": "Return type mismatch between linked nodes", "details": "model, received_type(CONTROL_NET) mismatch input_type(MODEL)", "extra_info": {"input_name": "model", "input_config": ["MODEL", {"tooltip": "The model used for denoising the input latent."}], "received_type": "CONTROL_NET", "linked_node": ["2", 0]}}], "dependent_outputs": ["12"], "class_type": "KSampler"}}}`
- 수정: KSampler(노드 10)의 `model` 입력을 `["2", 0]`(DiffControlNetLoader 출력)에서 `["1", 0]`(CheckpointLoaderSimple model 출력)으로 — 2차 시도에 그래프 수용, 1024² 프레임 생성 실측(웜 10.1s/장·콜드 183s).

**걷기**(Case 88 — hassaku → DiffControlNetLoader xinsir → ControlNetApplyAdvanced strength 1.0, KSampler 28/6.0, denoise 0.85)
- 입력: 4walk 시트 셀 128²에서 추출한 뼈대 → 1024² NEAREST → ControlNet 생성. 1차 16/16 성공, 총 255s, 시트 4096².
- 육안: 신원(은백 갑옷·붉은 깃털 투구) 16프레임 전부 유지, contact↔passing 스탠스 변화 뚜렷, front 행 정면·back 행 뒷면 유지(back 잉크 4‰에서도). left/right 행은 측면·3/4·뒷면 혼합. 소품(검·망토) 2-3프레임 누출 — 음수 프롬프트에 무기 금지어가 없었다.
- 2차(같은 소스·독립 시드): 16/16 재현, QA 4행 전부 pass — front max_pair 57%·presence 32%, left 60/18, right 46/13, back 72/34.
- 판정: 포즈 뼈대는 자세·보행을 강제하지만 방향까지는 못 한다 — 정면·뒷면 고착은 확실, 좌우 정밀 조준은 불충분.
- 정정: 12-12 Case 72가 "정식 해법"으로 적은 ControlNet 포즈 경로는 t4의 방향 한계를 부분 해결한다 — 자세·보행 이식은 되지만 좌우 정밀 조준은 후속 과제.
- 원인은 추정·미검증: 참조 이미지의 정면성이 당기는 것·뼈대의 양안 대칭 추정. left/right 판정은 1차 시트의 육안 한 번 — 반복 실험은 하지 않았다.
- 후속(전부 미검증): 좌우 조준(측면 참조 병용 또는 뼈대 좌우 플립) · 소품 누출(음수에 `weapon, sword, shield` 재검토 — rigpose §3.2에서 A-포즈 전용 판단으로 뺀 어휘) · 비네트 강한 시트에서 `judge_row_hd` 문턱 재검증(48은 1차 시트의 연한 세이지 배경 실측 기준).

**QA 맹점**(Case 88) — t5 gait 판정 `judge_row`은 알파 마스크(α≥128) 기반인데 HD 프레임은 배경 포함 전부 불투명해 마스크가 프레임 간 동일하다.
- 증상: `presence 0·max_pair 0·experimental` — 1차 실측 4행 전부(프레임이 분명히 다른데도). 정정: `walk_cnet::judge_row_hd` — 네 코너 평균색과의 색 거리 >48로 주제 마스크, 같은 판정식(3종 어휘·15% 경보·1% presence).
- Case 46이 32px 셀에서 보정한 판정식을 1024² 프레임에 그대로 적용했다 — HD 정지 시트 대조군 실측은 문서에 없다(미검증).

## Related
- [[controlnet-sdxl-graph]] — DiffControlNetLoader 배선과 ControlNetApplyAdvanced 그래프
- [[pose-skeleton-source]] — 조건에 넣는 뼈대를 얻는 세 갈래
- [[walk-hd-pipeline]] — 뼈대 조건 걷기 재생성의 전체 경로
- [[rig-materials]] — 포즈 조건 A-포즈가 리깅 입력이 되는 이유
- [[dwpose-stylized-characters]] — 뼈대 추출 검출기의 조건
- [[identity-drift]] — 뼈대가 잡지 않는 소품 누출·편집 연쇄 표류

## Grounding (References)
- [[2026-12-13]] — Case 75, 83, 88 · hash:890795b, hash:a8d09e2
