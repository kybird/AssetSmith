---
title: live_t7 디버그 산출 PNG 인코딩 누락(소)
status: todo
ordinal: 40000
created: 2026-12-11
milestone: 무소속
---

## Goal
<!-- kanban:goal:begin -->

<!-- kanban:goal:end -->

## Acceptance Criteria
<!-- kanban:ac:begin -->
- [ ] #1 #1 live_t7 테스트의 디버그 저장 파일이 PNG 디코더로 열린다
<!-- kanban:ac:end -->

## Plan

## Notes
- 2026-12-11T17:07+09:00 — [소건 — 리뷰어 발견 2026-12-11, T7 리뷰] live_t7 디버그 저장(%TEMP%/asm-t7-live/texture-seamless.png)이 raw RGBA를 .png 확장자로 그대로 씀(1,048,576B=512×512×4) — PNG 인코딩 없음. AC 무영향(g8_inspect_seam은 raw 직접 소비)이나 확장자-내용 불일치. 픽업 시 t7.rs 디버그 저장에 PNG 인코딩 적용. 우선순위 최하 — 사람 판단.
- 2026-12-12T12:48+09:00 — [오케스트레이터 2026-12-12] 회귀 테스트 스위트의 Case 48(28271d5)로 부분 해소됐다 — 앱의 t7 texture_png_base64와 output_dir 저장은 이제 진짜 PNG다. 남은 것은 live_t7 테스트의 temp 디버그 저장(%TEMP%/asm-t7-live/texture-seamless.png)이 아직 raw RGBA라는 점. 이 카드는 그 저장 한 곳만 고치면 끝.

## Handoff

## Result
