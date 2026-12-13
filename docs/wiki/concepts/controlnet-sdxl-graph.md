---
status: active
description: "SDXL 포즈 ControlNet(xinsir openpose)의 ComfyUI 그래프 — 로더 출력은 CONTROL_NET뿐, KSampler model은 체크포인트 직결"
tags: [concept, controlnet, sdxl, openpose, comfyui, hassaku]
aliases: [ControlNet SDXL 그래프, xinsir openpose SDXL, DiffControlNetLoader 배선, 포즈 ControlNet]
created: 2026-12-13
confidence: 4
---
# ControlNet SDXL 그래프 — DiffControlNetLoader 배선과 가중치 후보

hassaku(Illustrious) 체크포인트에 xinsir openpose SDXL 1.0 포즈 ControlNet을 얹는 ComfyUI 그래프다. 가중치가 diffusers 포맷이라 `DiffControlNetLoader`로 로드하고, 이 로더의 출력은 CONTROL_NET뿐이라 KSampler의 model은 체크포인트에서 직결한다.

## First Principles
- DiffControlNetLoader는 model을 입력으로 받아 CONTROL_NET만 돌려준다 — model을 통과시키는 로더가 아니다(Case 75).
- ControlNetApplyAdvanced의 `control_net`만 로더 출력을 받는다. KSampler의 `model`은 CheckpointLoaderSimple의 model 출력이다(Case 75).
- 포즈 뼈대는 자세는 강제하지만 방향까지는 강제하지 못한다(Case 83·88).
- 가중치는 한 종류씩 승인 뒤 받고 외부 API 노드는 쓰지 않는다(Case 81·83).

## Details
### 그래프(Case 83·88)
- 걷기 HD: hassaku → DiffControlNetLoader xinsir → ControlNetApplyAdvanced strength 1.0·vae 연결 + t4_direction_sdxl 식 img2img 참조 체인(ImageScale 1024²→VAEEncode) → KSampler 28/6.0/dpmpp_2m/karras, denoise 0.85.
- 뼈대: `DWPreprocessor`(bbox None·dw-ll_ucoco_384·`scale_stick_for_xinsr_cn=disable`). A-포즈 실증의 뼈대 원본은 `apose-ok-20261213.png`.
- 환경: ComfyUI 0.24.0, xinsir-openpose-sdxl-1.0.safetensors, hassakuXLIllustrious_v30.

### 배선 함정 — 400(Case 75)
- 증상: `model, received_type(CONTROL_NET) mismatch input_type(MODEL)` — POST /prompt 400(`prompt_outputs_failed_validation`). node_errors가 노드 10(KSampler)과 `linked_node` ["2", 0]을 가리켰다.
- 원인: t4_direction 템플릿 계열의 LoraLoader 체인(model → LoraLoader → KSampler)과 모양이 비슷해 DiffControlNetLoader도 model을 통과시킨다고 착각했다.
- 수정: KSampler(노드 10)의 `model` 입력을 `["2", 0]`(DiffControlNetLoader 출력)에서 `["1", 0]`(CheckpointLoaderSimple model 출력)으로. 2차 시도에 그래프 수용, 3차 실행에서 1024² 프레임 생성(웜 10.1s/장·콜드 183s).

### 실측(Case 83)
- A-포즈 생성, 같은 시드 6개·같은 프롬프트: 프롬프트만 4/6 vs 포즈 조건(strength 1.0) 6/6. 포즈 조건 6장 전부 뼈대와 같은 각도 — 팔 각도·다리 벌림·정면성의 시드 간 편차 0.
- 12/12 성공 — hassaku+`DiffControlNetLoader` 실행 오류 0. 포즈 조건 10.0~13.4s/장(프롬프트만 7.2~7.3s/장). 걷기 HD에서도 생성 웜 ~10-14s/프레임(Case 88).

### 가중치 후보(Case 81·83)
| 용도 | 저장소 | 파일·용량 | 라이선스 | 로더 | 상태 |
|---|---|---|---|---|---|
| 포즈 | xinsir/controlnet-openpose-sdxl-1.0 | `diffusion_pytorch_model.safetensors` 2,502,139,104B | apache-2.0 | DiffControlNetLoader | 사용자 승인 뒤 사용 중 |
| 선화 | kataragi/ControlNet-LineartXL | `Katarag_lineartXL-fp16.safetensors` 2,502,139,104B | creativeml-openrail-m | ControlNetLoader(단일파일) | 미검증 |
| 유니온 | xinsir/controlnet-union-sdxl-1.0 | 2,512,030,408B/2,513,342,408B | apache-2.0 | +`SetUnionControlNetType` | 미검증 |

- 전부 ~2.5GB급 — 문서는 한 종류씩 승인을 권한다. 선화·유니온은 HF 메타데이터 조회만(다운로드 0건). thibegg·canvlad openpose 저장소는 HTTP 401로 조회 불가.
- 미검증: strength 0.5~0.7 중간값·사람이 그린 뼈대 원본.

### 한계(Case 83·88)
- 정정: A-포즈의 '편차 0'는 정면 한 자세의 결과다. 걷기 실측에서 정면·뒷면은 고착, left/right 행은 측면·3/4·뒷면 혼합 — 방향의 "정식 해법"이 아니라 "부분 해결"이다.
- 외부 API 노드(comfy_api_nodes — Recraft·Stability)는 전부 사용하지 않았다.

## Related
- [[walk-hd-pipeline]] — 이 그래프로 16/16을 재현한 경로.
- [[pose-conditioning-consistency]] — 포즈 조건 6/6 vs 프롬프트만 4/6.
- [[dwpose-stylized-characters]] — 뼈대 입력의 검출 조건.
- [[comfyui-api]] — POST /prompt 400의 node_errors 읽기.
- [[comfyui-prompt-400]] — 그래프 400 질의응답.
- [[local-only-constraint]] — 외부 API 노드 금지.

## Grounding (References)
- [[2026-12-13]] — Case 75, 81, 83, 88 · hash:890795b, hash:6cd82ca, hash:a8d09e2
