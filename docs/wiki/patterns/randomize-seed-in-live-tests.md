---
status: active
description: "라이브 생성 시험과 재시도는 매번 새 시드로 돌린다 — 같은 프롬프트 같은 시드는 노드 캐시로 즉시 끝나 progress 이벤트가 없다"
tags: [pattern, comfyui, testing]
aliases: [라이브 시험 시드 난수화, fixed-seed-live-generation-test, 노드 캐시 재생 방지]
created: 2026-12-13
confidence: 4
---
# 라이브 시험·재시도는 매번 새 시드로
ComfyUI 에 같은 프롬프트+같은 시드를 재제출하면 전 노드 출력을 캐시 재사용해 즉시 끝난다. 라이브 검증 시험은 시드를 매번 난수로, 재시도도 재시도마다 새 시드로 돌린다.

## The Rule
- **라이브 WS 시험**: 시드를 매번 난수(nanotime)로 바꾼다. 고정 시드는 재현이 아니라 캐시 재생이다.
- **재시도**: 재시도마다 nanotime 신규 시드로 params 를 교체한다 — 실패 시드 재사용은 노드 캐시 괴물을 낳는다. 시도한 시드 전부를 seeds 벡터에 남긴다.
- **고정 시드 재현 실험은 노드 캐시를 알고 설계한다.** 같은 파라미터 재제출은 생성이 아니라 캐시 읽기가 된다.
- **제품 UI**: 캐시 재생성은 진행 바 없이 즉시 완료 이벤트만 온다 — progress 이벤트 부재를 정상으로 처리한다(현 구현: execution_success 에 100% 표시).

## Why it works
- 증상(2회차, seed=7 고정): `test progress::tests::live_ws_stream_tracks_generation_and_matches_history ... FAILED … finished in 0.01s`
- 원인(Case 11): execution_start→execution_cached→execution_success 가 0.01s 만에 종료 — KSampler 가 실행되지 않으므로 progress 이벤트가 원천 발생하지 않는다. 스트림 버그가 아니라 정상 동작이고, 직전 런에서 같은 파라미터를 써서 캐시 히트했다. 이벤트가 안 오는 것과 구독이 깨진 것을 구분해야 한다.
- 시드를 nanotime 난수로 바꾼 뒤 `[ws] terminal event execution_success matches history status_str=success` 를 실증했다(Case 11).
- 재시도 정책(Case 19): `run_with_retry(initial_seed, MAX_RETRIES=2, attempt_fn)` — 시도 1 + 재시도 2 = 총 3회. 단위 4건(2회 재시도 성공·보류 evidence·Fatal 즉시·Fatal 중단) + 라이브 kill 시나리오에서 시드 3개 전부 상이를 단정했다.
- 독립 시드 재현(Case 88): 걷기 HD 는 1차 16/16, 같은 소스·독립 시드 2차도 16/16 — 추출은 결정론이라 잉크 표가 1차와 동일하고, 생성만 시드가 다르다.

## Trade-offs
- 시드 갱신으로 재현성이 깨진다(핀 시드 유저라도 정책 우선) — seeds 기록으로 원 시드 추적 가능(Case 19).
- Case 88 의 반복은 16/16 재현 확인까지다 — left/right 판정은 1차 시트의 육안 한 번이라 반복하지 않았다.

## Anti-Pattern
- 고정 시드로 라이브 생성 시험을 반복하고 이벤트 부재를 구독 결함으로 오독하기(Case 11).
- 재시도에 실패한 시드를 그대로 재사용하기 → [[same-seed-retry]].

## Related
[[comfyui-ws-sid-routing]] · [[recovery-policy]] · [[same-seed-retry]] · [[comfyui-api]]

## Grounding (References)
- [[2026-12-10]] — Case 11, 19 · hash:ff8df83, hash:0e1cc36
- [[2026-12-13]] — Case 88 · hash:a8d09e2
