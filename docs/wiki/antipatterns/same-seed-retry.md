---
status: active
description: "같은 프롬프트·같은 시드로 다시 제출하면 ComfyUI가 노드 캐시를 재사용해 0.01s에 끝나므로 재시도와 라이브 시험이 헛돈다"
tags: [anti-pattern, comfyui, seed, retry]
aliases: [fixed-seed-live-generation-test, 노드 캐시 재생]
created: 2026-12-13
confidence: 5
---
# 같은 프롬프트·같은 시드로 다시 제출해 재시도·라이브 시험을 한다
실패한 입력을 그대로 다시 보내면 KSampler가 돌지 않고 캐시 재생으로 즉시 끝난다.

## Failure Mode
- **노드 캐시로 즉시 완료**(12-10 Case 11): 같은 프롬프트+같은 시드를 재제출하면 ComfyUI가 전 노드 출력을 캐시 재사용해 execution_start→execution_cached→execution_success가 0.01s 만에 종료된다. KSampler가 실행되지 않으므로 progress 이벤트가 원천 발생하지 않는다 — 스트림 버그가 아니라 정상 동작.
- 증상: `test progress::tests::live_ws_stream_tracks_generation_and_matches_history ... FAILED … finished in 0.01s` (2회차, seed=7 고정)
- "이벤트가 안 온다=구독이 깨졌다"로 오독하기 쉽다 — 직전 런에서 같은 파라미터를 썼기 때문에 2회차 라이브 테스트가 캐시 히트했다. 고정 시드는 재현이 아니라 캐시 재생이다.
- **재시도 정책의 근거**(12-10 Case 19): 실패 시드 재사용은 노드 캐시 괴물을 낳는다 — Deterministic은 재시도해도 같으므로 즉시 hold, 런타임 실패만 시드 갱신 재시도.
- 라이브 kill 시나리오: `[live-retry] killed ComfyUI pid Some(22104) mid-generation` → `attempt 1 classified Retryable: history poll: 20 consecutive failures` → `held after 3 attempts — last_error=POST /prompt failed: … ComfyUI running?`

## Prevention Checklist
- 라이브 검증 테스트는 시드를 매번 난수(nanotime)로 뽑는다(12-10 Case 11) — 시드를 바꾼 뒤 `[ws] terminal event execution_success matches history status_str=success` 를 실증했다.
- 재시도마다 nanotime 신규 시드로 params를 교체한다 — `run_with_retry(initial_seed, MAX_RETRIES=2, attempt_fn)`, 시도 1 + 재시도 2 = 총 3회.
- 시도별 시드 전체를 seeds 벡터에 evidence로 보관한다 — 시드 갱신으로 깨진 재현성(핀 시드 유저라도 정책 우선)은 seeds 기록으로 원 시드 추적.
- 정책 검증은 단위 4건 + 라이브 kill 시나리오 — 시드 3개 전부 상이 단정.
- UI는 progress 이벤트 부재를 정상으로 처리한다 — 제품에서도 캐시 재생성은 진행 바 없이 즉시 완료 이벤트만 온다(현 구현: execution_success에 100% 표시로 자연 처리).

## Related
- [[randomize-seed-in-live-tests]] · [[recovery-policy]] · [[comfyui-api]] · [[comfyui-ws-sid-routing]]

## Grounding (References)
- [[2026-12-10]] — Case 11, 19 · hash:ff8df83, hash:0e1cc36
