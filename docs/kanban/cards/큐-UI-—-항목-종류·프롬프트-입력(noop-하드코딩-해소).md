---
title: 큐 UI — 항목 종류·프롬프트 입력(noop 하드코딩 해소)
status: doing
ordinal: 50000
created: 2026-12-12
milestone: 무소속
claimed_by: worker
claimed_at: 2026-12-12T13:31+09:00
---

## Goal
<!-- kanban:goal:begin -->
큐 화면에서 실제 생성 항목을 등록할 수 있게 한다
<!-- kanban:goal:end -->

## Acceptance Criteria
<!-- kanban:ac:begin -->
- [ ] #1 #1 화면에서 아이콘 항목을 등록해 드레인하면 실제로 생성되어 done으로 종결된다
<!-- kanban:ac:end -->

## Plan

## Notes
- 2026-12-12T13:13+09:00 — [지시서 — 오케스트레이터 2026-12-12, queue_drain 카드 리뷰에서 나온 것] [배경] queue_drain 명령은 실생성 worker에 연결됐지만(8d60d76), App.tsx onEnqueue가 kind를 'noop'으로 하드코딩한다(1097행) — 화면에서는 여전히 실제 작업을 등록할 수 없다. [할 것] ① 항목 등록 폼에 종류 선택과 프롬프트 입력 — queue_item_plan이 받는 값(icon 종류, payload.prompt 필수, width 512|1024)과 맞춘다 ② 지원하는 종류만 선택지에 올린다(가짜 선택지 금지) ③ 등록 인자가 명령 시그니처와 맞는지 타입과 테스트로 확인 ④ 그동안 큐 화면에 '지금은 빈 작업만 등록됨' 같은 안내를 남기지 않아도 된다 — 이 카드가 끝나면 실제 등록이 되니까 [건드리지 말 것] queue.rs 큐 로직(배분·복원·우선순위), queue_drain의 worker 연결 [틀리기 쉬운 곳] ① 프롬프트가 비었을 때 조용히 빈 문자열로 등록하지 말 것 — 등록 전에 거절 ② 화면 상태와 큐 상태가 어긋나지 않게 등록 뒤 목록을 다시 읽는다 ③ GUI 육안 확인은 사용자 몫이므로 코드 경로와 호출 인자 테스트로 증명한다

## Handoff

## Result
