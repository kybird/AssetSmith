---
status: active
description: "ComfyUI WebSocket 진행 이벤트는 페이로드가 아니라 소켓(sid)으로 라우팅된다 — client_id 조건부 대조, 노드 캐시로 progress 0개인 정상 완료"
tags: [concept, comfyui, websocket, progress]
aliases: [comfyui-node-cache, conditional-payload-field-check]
created: 2026-12-13
confidence: 5
---

# ComfyUI WS sid 라우팅

ComfyUI는 progress/executing/execution_* 이벤트를 해당 sid 소켓에만 직접 보내고 페이로드에 client_id를 싣지 않는다. 구독자는 소켓 라우팅을 신뢰하고, progress 이벤트 0개도 노드 캐시 재생의 정상으로 처리한다.

## First Principles

- 라우팅 키는 소켓이다 — WS URL `?clientId=<id>`와 POST `client_id`의 정합성은 필터가 아니라 라우팅 키다.
- 페이로드에 client_id가 없는 것이 기본형이다 — 어떤 포크는 브로드캐스트+client_id 동봉.
- 이벤트 부재는 구독 붕괴가 아니다 — KSampler가 실행되지 않으면 progress는 원천 발생하지 않는다.

## Details

**소켓 라우팅 (Case 10)**
- 원시 스트림(WS_RAW_LOG): `{"type": "execution_start", "data": {"prompt_id": "9e69670a-…", "timestamp": 1796911697087}}` — client_id 필드 부재.
- 증상: `thread 'progress::tests::live_ws_stream_tracks_generation_and_matches_history' panicked at src\progress.rs:236:13:` — 240초 동안 status 브로드캐스트만 도착, terminal 이벤트 없음.
- 원인: ComfyUI는 progress/executing/execution_* 를 `send_sync(event, data, sid=client_id)`로 해당 sid 소켓에만 직접 전송한다 — 페이로드에 client_id를 재기록하지 않는다. 이벤트 필터링을 페이로드 필드 기준으로 설계했다.
- 수정(parse_ws_event): client_id가 data에 있으면 대조(방어), 없으면 소켓 라우팅 신뢰. 테스트 `sid_routed_events_without_client_id_accepted`.
- 노이즈: 이 설치엔 crystools 모니터 노드가 상주해 `progress_state`/`crystools.monitor` 이벤트가 스트림에 섞인다 — kind 화이트리스트(5종)라 자동 스킵. 5종의 목록은 raw에 명시되지 않았다(본문에 등장한 이름은 progress·executing·execution_start·execution_cached·execution_success).
- 환경: tokio-tungstenite 0.30, ComfyUI Easy-Install.

**노드 캐시 — progress 이벤트 0개 (Case 11)**
- 같은 프롬프트+같은 시드를 재제출하면 ComfyUI가 전 노드 출력을 캐시 재사용해 execution_start→execution_cached→execution_success가 0.01s 만에 종료된다 — 스트림 버그가 아니라 정상 동작.
- 증상: `test progress::tests::live_ws_stream_tracks_generation_and_matches_history ... FAILED … finished in 0.01s` — 2회차, seed=7 고정.
- 함정: 고정 시드는 재현이 아니라 캐시 재생이다 — 라이브 테스트 시드를 nanotime 난수로 변경. 이후 `[ws] terminal event execution_success matches history status_str=success` 실증.
- 제품 UI: 캐시 재생성은 진행 바 없이 즉시 완료 이벤트만 온다 — UI는 progress 이벤트 부재를 정상으로 처리해야 한다(현 구현: execution_success에 100% 표시로 자연 처리).

## Related

- [[comfyui-api]] — HTTP 쪽 계약(/prompt·/history·/view)
- [[randomize-seed-in-live-tests]] — 고정 시드는 재현이 아니라 캐시 재생
- [[same-seed-retry]] — 재시도에서 같은 시드를 다시 쓰는 함정
- [[assetsmith-m1]] — WS 진행을 얹은 M1 파이프라인

## Grounding (References)

- [[2026-12-10]] — Case 10, 11 · hash:ff8df83
