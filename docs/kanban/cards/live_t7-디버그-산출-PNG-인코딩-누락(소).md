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
<!-- kanban:ac:end -->

## Plan

## Notes
- 2026-12-11T17:07+09:00 — [소건 — 리뷰어 발견 2026-12-11, T7 리뷰] live_t7 디버그 저장(%TEMP%/asm-t7-live/texture-seamless.png)이 raw RGBA를 .png 확장자로 그대로 씀(1,048,576B=512×512×4) — PNG 인코딩 없음. AC 무영향(g8_inspect_seam은 raw 직접 소비)이나 확장자-내용 불일치. 픽업 시 t7.rs 디버그 저장에 PNG 인코딩 적용. 우선순위 최하 — 사람 판단.

## Handoff

## Result
