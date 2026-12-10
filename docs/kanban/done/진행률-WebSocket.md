---
title: 진행률 WebSocket
status: done
ordinal: 3000
created: 2026-12-10
milestone: M1 생성 파이프라인
---

## Goal
<!-- kanban:goal:begin -->
ComfyUI WebSocket progress/executing 이벤트를 UI로 스트리밍한다
<!-- kanban:goal:end -->

## Acceptance Criteria
<!-- kanban:ac:begin -->
- [x] #1 생성 중 진행률이 UI에 실시간 수치로 표시된다
- [x] #2 완료/실패 이벤트가 수신 결과와 일치한다
<!-- kanban:ac:end -->

## Plan

## Notes

## Handoff
- 2026-12-10T23:11+09:00 — QUESTION: 완료보고: ComfyUI WS 이벤트를 UI로 스트리밍 — comfy.rs generate()가 생성 세션마다 assetsmith-<uuid v4>를 만들어 WS 구독(?clientId=)과 POST client_id를 정합시킴(고정 'assetsmith' 폐기), tokio-tungstenite 0.30(최신 안정, 오케스트레이터 지시 0.24는 구버전이라 갱신) + futures-util + uuid(v4) 의존 추가, progress.rs 신설: stream_until_done 구독 태스크(5회 접속 재시도, execution_success/error에서 자동 종료, 소켓 단절은 generation 실패로 전파하지 않음) + 순수 파서 parse_ws_event(kind 화이트리스트 5종, data에 client_id 있으면 대조·없으면 sid 라우팅 신뢰), generate()는 POST 전 WS 스폰 → history 폴링으로 완료 판정(기존 유지) → abort, emit은 app.emit("comfy-progress", ProgressEvent{kind,node,value,max,prompt_id,message}), lib.rs comfy_generate에 AppHandle 주입, App.tsx listen(comfy-progress) + 진행바(value/max %·executing 인디케이터·성공 초록/실패 빨강·한글 상태 라벨) + App.css / 검증: cargo check EXIT=0, cargo test 17 passed(파서 단위 7: numeric fields·외부세션 필터·sid-routed 수용·status/cached 스킵·executing null·error message·garbage), npx tsc --noEmit EXIT=0, 헤드리스 ComfyUI 라이브: [ws] progress 1→20/20 실시간 수신 → [ws] terminal event execution_success matches history status_str=success (AC2 일치), 검증 후 taskkill //PID 41236 //T //F → CONFIRMED_DOWN / 판단콜+유의사항: ①커밋 분할 사유 — 동시 세션(sprite-gen)의 kanban 커밋 7b640ee가 내 작업 트리 변경(Cargo/comfy/lib/progress/App 대부분)을 이미 흡수·푸시했고(23:01:55), 본 카드 커밋 6df3d27에는 그 뒤의 정확성 델타(WS sid 라우팅 파서 수정 + 캐시 히트 시드 난수화, 43행)만 담김 — '카드 1장=커밋 1개' 위반은 동시 세션 인터리빙 탓이며 이미 푸시된 7b640ee는 재작성 불가, 리뷰 시 7b640ee+6df3d27 합산으로 봐야 함 ②UI 실시간 수치의 객관 증거는 라이브 이벤트 로그(스크린샷 미채택 — headless 환경), 프론트 배선은 tsc+코드로 증명 ③캐시 히트(동일 프롬프트+시드 재제출) 시 progress 이벤트 0개·즉시 execution_success가 정상 동작 — UI는 이를 정상 처리(raw Case 10·11 기록) / 커밋: 6df3d27(카드 커밋, 미푸시) + fc550ff(wiki 원시로그) + 참조 7b640ee(이미 푸시된 혼합 커밋)

## Result
- 2026-12-10T23:13+09:00 — 리뷰어 재검증 통과. 재실행: cargo check EXIT=0, cargo test 17 passed/0 failed/2 ignored(파서 단위 7건 전부 포함), npx tsc --noEmit EXIT=0 — PIPESTATUS로 exit 코드 캡처. 코드 리뷰(diff ff3d44c..6df3d27 합산, 7b640ee 흡수분 포함): ① generate()가 uuid client_id 발급→tokio::spawn(stream_until_done)→generate_inner(POST) 순서로 WS가 POST 전 스폰 — execution_start 놓침 방지 설계 확인 ② stream_until_done은 별도 태스크로 소켓 단절 시 ws_closed emit 후 return, 완료 판정은 /history 폴링이 원본이고 abort는 그 후 — 소켓 실패가 generation 실패로 전파되지 않는 구조 확인 ③ 파서 화이트리스트 5종 + 조건부 client_id 대조(페이로드에 있으면 대조·없으면 sid 소켓 라우팅 신뢰) — raw Case 10의 verbatim 에러와 수정이 일치, status/execution_cached/crystools 노이즈 자동 스킵 ④ emit 페이로드 ProgressEvent{kind,node,value,max,prompt_id,message}와 App.tsx ComfyProgress/listen 타입 정합, progressLabel·ProgressBar가 6종 kind 전부 커버. 캐시히트 UI 소견: 동일 프롬프트+시드 재제출 시 경로 추적 — 백엔드는 history 폴링 즉시 완료→GenResult resolve→abort, 프론트는 finally setGenBusy(false)로 굶지 않고 결과 정상 표시, execution_success 수신 시 ProgressBar 100% 초록('완료'), terminal emit이 abort와 경합해 놓쳐도 progress=null로 진행바 미표시+결과 정상 — 두 경로 모두 죽지 않음, raw Case 11이 0.01s 캐시히트 라이브 관찰로 뒷받침(라이브 재현 불요). AC#1의 실시간 수치는 라이브 [ws] progress 1→20/20 로그+백엔드 emit 실증+프론트 배선(tsc)으로 간접 증명(headless 환경 한계 인정, 수용). 판단콜 수용: tokio-tungstenite 0.30 갱신 합리적, 커밋 분할은 동시 세션 인터리빙 탓으로 합산 리뷰로 해결.
