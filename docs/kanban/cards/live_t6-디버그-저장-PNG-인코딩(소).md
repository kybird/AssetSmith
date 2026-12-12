---
title: live_t6 디버그 저장 PNG 인코딩(소)
status: review
ordinal: 49000
created: 2026-12-12
milestone: 무소속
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
- 2026-12-12T13:30+09:00 — QUESTION: 완료보고: ✓ (da6f370). **테스트 것**: live_t6 디버그 저장 2곳 수정 — 소건은 tile-seamless.png 1곳을 지칭했으나 같은 줄의 tile-32.png도 raw RGBA .png 기록이라 동일 결함류로 함께 수정. encode_png 헬퍼로 PNG 인코딩+저장 직후 PNG 시그니처(89504e47) 단언+image::open 재개방 단언(live_t7 5e95d91 방식). 라이브 실측: live_t6_seamless_tileset 통과(6.12s — #[ignore] 유지), 산출 tile-seamless.png 1.75MB·tile-32.png 2.7KB 모두 진짜 PNG. **앱 것(구분 보고)**: t6 저장 경로 확인 — lib.rs t6 명령이 write_deliverable로 쓰는 sheet_png은 unity_meta::generate_deliverable이 PNG 인코딩한 것이라 깨끗함 — 앱 쪽 문제 없음. 검증: 빌드 3종 EXIT=0(196 passed). 라이브는 #[ignore] 유지. 판단 요청: 없음.

## Result
