---
title: live_t6 디버그 저장 PNG 인코딩(소)
status: doing
ordinal: 49000
created: 2026-12-12
milestone: 무소속
claimed_by: worker
claimed_at: 2026-12-12T13:26+09:00
---

## Goal
<!-- kanban:goal:begin -->
live_t6 테스트의 디버그 저장 파일을 진짜 PNG로 만든다
<!-- kanban:goal:end -->

## Acceptance Criteria
<!-- kanban:ac:begin -->
- [ ] #1 #1 live_t6 테스트의 디버그 저장 파일이 PNG 디코더로 열린다
<!-- kanban:ac:end -->

## Plan

## Notes
- 2026-12-12T13:13+09:00 — [지시서 — 오케스트레이터 2026-12-12, 리뷰에서 나온 것] tile.rs live_t6 테스트의 디버그 저장(tile-seamless.png)이 raw RGBA를 .png 확장자로 기록한다 — live_t7의 Case 48과 동류다. PNG 인코딩으로 바꾸고 저장 직후 PNG 시그니처 단언과 image::open 재개방 단언을 넣는다(live_t7의 5e95d91과 같은 방식). 범위는 테스트의 디버그 저장만. 앱의 t6 저장 경로에 같은 문제가 있으면 사실을 확인해서 함께 고치고, 보고에는 테스트 것과 앱 것을 구분해서 적는다. 라이브 테스트는 #[ignore] 유지.

## Handoff

## Result
