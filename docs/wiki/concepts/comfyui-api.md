---
status: active
description: "ComfyUI HTTP 엔드포인트별 계약 — prompt 400은 node_errors 본문, history는 콜론 뒤 공백 JSON, view는 subfolder 필수"
tags: [concept, comfyui, api]
aliases: [comfyui-upload-image, parse-json-not-grep]
created: 2026-12-13
confidence: 4
---

# ComfyUI API 계약

AssetSmith가 로컬 ComfyUI(8188, 0.24.0)에 호출하는 엔드포인트별 계약. 거절 사유가 본문에만 있거나(400) 실패가 빈 응답·무음으로 드러나는 지점(/view·/history)을 실측으로 가둔 기록이다.

## First Principles

- 서버는 거절 사유를 상태 코드가 아니라 본문(`node_errors`)에 넣는다 — 400은 본문을 통째로 읽는다.
- 실패가 항상 404가 아니다 — /view는 subfolder 누락 시 빈 200(0바이트)이다.
- JSON 직렬화 포맷을 셸 grep으로 가정하지 않는다 — /history는 콜론 뒤 공백, 판정은 json 파서.
- 계획에 적힌 노드가 이 설치에 있는지는 /object_info로 확인한다.

## Details

| 엔드포인트 | 계약 | 실측 |
|---|---|---|
| `/prompt` | 그래프 검증 400은 `node_errors`에 노드 번호·타입·필드 | 거부 2건(required_input_missing·return_type_mismatch) |
| `/history` | 콜론 뒤 공백 JSON — 파서로 판정 | `'"completed":true'` = 0, `'"completed": true'` = 1 |
| `/view` | outputs 항목의 subfolder를 쿼리에 전달 | 누락 시 0바이트 |
| `/upload/image` | multipart·overwrite, 응답 name을 LoadImage 입력으로 | `assetsmith-ref-live.png` |
| `/object_info` | 노드 존재 확인 | 1837 노드 |
| `/queue` | 제출된 그래프 페이로드 확인 | `"seed": 42`, `"height": 1024` |

**/prompt — 수락과 거부**

- 수락: 테스트가 `node_errors == {}` 단언 — `t1_icon accepted, prompt_id="9c045962-d6d1-4b86-b571-b195aa6146ee"`.
- 증상(스키마 확장): `POST /prompt HTTP 400 Bad Request` — `prompt_outputs_failed_validation`. 본문이 노드 번호 80·타입 `required_input_missing`·필드 `resolution_steps`을 말해준다. ImageScaleToTotalPixels의 `resolution_steps` 필수 입력이 ComfyUI 0.24.0에서 확장됐고 공식 워크플로 JSON은 구버전이라 키 자체가 없다 → 템플릿에 `resolution_steps: 1` 추가.
- 증상(배선 오류): `"node_errors": {"10": {"errors": [{"type": "return_type_mismatch"` — `"details": "model, received_type(CONTROL_NET) mismatch input_type(MODEL)"`, `"linked_node": ["2", 0]`, `"dependent_outputs": ["12"]`, `"class_type": "KSampler"`. KSampler(노드 10)의 `model` 입력을 `["2", 0]`에서 `["1", 0]`로 바꿔 2차 시도에 수용 — DiffControlNetLoader는 model을 입력으로 받아 CONTROL_NET만 돌려준다.
- ckpt 검사 결함: 존재 검사가 checkpoints/만 탐색해 t4(UNETLoader, `models/diffusion_models/`)를 못 찾았다 — 수정은 둘 중 하나에 있으면 통과. 유닛 테스트는 더미 생성기라 못 잡고 라이브로만 잡혔다.

**/history**

- 증상: `grep -c '"completed":true'` = 0 — `'"completed": true'` = 1. 같은 패턴이 3세션(템플릿 엔진·T3·klein)에서 재사용됐고 300초 풀 대기로 드러났다.
- 임시 패치 `'"completed": *true'` + 폴링 간격 1s, 근본 대책은 셸에서 JSON 상태 판정 금지 — python json 파싱.
- history 실측: `t1-icon_00001_.png`(2.07MB)·`t3-master_00001_.png`(1.27MB) success/completed.
- 라이브 증거: `[upload] reference registered as "assetsmith-ref-live.png"` → history `node 11 (LoadImage): {"image": "assetsmith-ref-live.png"}`.

**/view·/upload/image·/object_info**

- /view: filename_prefix에 디렉터리를 쓰면 outputs 이미지 항목에 `"subfolder": "assetsmith"`가 붙는다 — 상세는 하위 페이지.
- /upload/image: 레퍼런스는 base64가 아니라 파일이다 — LoadImage는 파일 시스템 입력만 받는다. 응답 name은 subfolder 접두 규약으로 합성해 LoadImage 입력으로 삽입.
- /object_info: 1837 노드 중 seamless/circular 패밀리는 HiDreamO1PatchSeamSmoothing(HiDream 전용)뿐 — TiledDiffusion은 업스케일 타일링, HyperTile은 attention 최적화. 이 설치에서 seamless는 생성 노드가 아니라 후처리로 만든다.

## Related

- [[comfyui-view-subfolder]] — /view의 subfolder 누락은 404가 아니라 빈 200
- [[comfyui-ws-sid-routing]] — 진행 이벤트는 소켓(sid)으로 라우팅, 페이로드에 client_id 없음
- [[workflow-template-engine]] — 그래프 결함은 POST 이전 render()에서 먼저 거부
- [[comfyui-prompt-400]] — 400 거부 본문을 읽는 방법
- [[recovery-policy]] — POST 4xx 그래프 기각은 GenFail::Fatal
- [[controlnet-sdxl-graph]] — return_type_mismatch가 난 DiffControlNetLoader 배선
- [[assetsmith-m1]] — 이 계약 위에 세운 M1 파이프라인
- [[bash-pipestatus]] — 셸 검증 신호가 실패를 삼키는 다른 사례

## Grounding (References)

- [[2026-12-10]] — Case 3, 8, 15, 18 · hash:ff8df83, hash:a005e7e, hash:39c50ae
- [[2026-12-11]] — Case 30, 33 · hash:9b71fa4, hash:a88918b, hash:62e102a
- [[2026-12-13]] — Case 75 · hash:890795b
