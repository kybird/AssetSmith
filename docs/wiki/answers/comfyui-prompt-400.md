---
status: active
description: "ComfyUI POST /prompt 의 400 은 응답 본문의 node_errors 를 통째로 읽는다 — 노드 번호·에러 타입·필드가 원인을 말해준다"
tags: [answer, comfyui]
aliases: [ComfyUI prompt 400, node_errors 읽는 법, required_input_missing, return_type_mismatch]
created: 2026-12-13
confidence: 5
---
# ComfyUI POST /prompt가 400을 돌려줄 때 어디를 보나?
응답 본문의 node_errors 를 통째로 읽는다 — 노드 번호·에러 타입·필드가 원인을 말해준다.

## Answer
`prompt_outputs_failed_validation` 본문의 `node_errors` 는 노드 번호를 키로 하고, 각 항목의 type·details·input_name 이 원인이다. 상태 코드만 보고 그래프를 고치지 않는다 — 본문을 character-for-character 로 읽고 배선만 고치면 2차 시도에 그래프가 수용됐다(Case 75). 앱의 실패 이유 문자열에도 `POST /prompt HTTP 400 Bad Request` 와 본문이 함께 실린다(Case 30).

| 에러 타입 | 노드 | details | 원인 | 수정 |
|---|---|---|---|---|
| `required_input_missing` | 80 | `resolution_steps` | 서버 버전 변화: ComfyUI 0.24.0 스키마가 확장돼 ImageScaleToTotalPixels 에 필수 입력이 생겼고, 공식 워크플로 JSON 은 구버전 스키마라 키 자체가 없다 | 템플릿에 `resolution_steps: 1` 추가 |
| `return_type_mismatch` | 10 (KSampler) | `model, received_type(CONTROL_NET) mismatch input_type(MODEL)` | 로더 출력 타입 착각: DiffControlNetLoader 의 CONTROL_NET 출력을 KSampler model 입력에 꽂음 | model 입력을 `["2", 0]` 에서 `["1", 0]`(CheckpointLoaderSimple model 출력)으로 |

- 증상: `required_input_missing` (Case 30 — 노드 80, details `resolution_steps`)
- 증상: `model, received_type(CONTROL_NET) mismatch input_type(MODEL)` (Case 75 — 노드 10)

**흔한 원인 둘**
1. **서버 버전 변화** — 새 필수 입력 `io.Int.Input("resolution_steps", default=1, advanced=True)`(nodes_post_processing.py). 수정은 템플릿의 최소 동기화인데, EXIT=0 실증이 필수 산출이라 카드 경계 예외로 처리하고 handoff 에 명시했다(Case 30).
2. **로더 출력 타입 착각** — DiffControlNetLoader 는 model 을 입력으로 받아 CONTROL_NET 만 돌려주는 측지 노드다. t4_direction 템플릿 계열의 LoraLoader 체인(model → LoraLoader → KSampler)과 모양이 비슷해 통과 로더로 착각했다. ControlNetApplyAdvanced 의 control_net 이 `["2", 0]` 을 받는 건 그대로다(Case 75).

**고친 뒤 실측**: 2차 시도에 그래프 수용, 3차 실행에서 1024² 프레임 생성(웜 10.1s/장·콜드 183s, Case 75).

**400 이 아닌 것도 구분한다**: ckpt 부재는 400 이 아니라 앱의 제출 전 거부다 — t4는 UNETLoader 로 diffusion_models/ 를 보는데 검사가 checkpoints/만 탐색했다. 둘 중 하나에 있으면 통과하도록 고쳤다(Case 30).

## Related
[[comfyui-api]] · [[controlnet-sdxl-graph]] · [[workflow-template-engine]] · [[comfyui-ws-sid-routing]]

## Grounding (References)
- [[2026-12-11]] — Case 30 · hash:9b71fa4, hash:62e102a
- [[2026-12-13]] — Case 75 · hash:890795b
