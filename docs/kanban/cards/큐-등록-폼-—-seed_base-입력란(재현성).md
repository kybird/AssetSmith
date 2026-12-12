---
title: 큐 등록 폼 — seed_base 입력란(재현성)
status: todo
ordinal: 48000
created: 2026-12-12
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
- 2026-12-12T13:42+09:00 — **무엇을 할 것**: App 큐 등록 폼의 payload에 seed_base 를 보낸다(빈칸이면 서버 기본값 유지). queue_item_plan 은 이미 seed_base 반영 구조를 지원한다. 입력란 추가 + queueForm.ts 단위 테스트 1건 이상. **무엇을 건드리지 말 것**: queue.rs·queue_generate_item 기본값 로직, T 계열 템플릿, 게이트. **어디서 틀리기 쉬운가**: 빈칸과 0 을 구분할 것(0은 유효한 시드). Tauri 인자는 camelCase. 앱 화면에서 실제로 등록되어 SQLite 행에 seed 가 남는지까지 확인할 것 — 테스트 하네스만으로 끝내지 않는다(리뷰어 2026-12-12 관찰에서 카드화).

## Handoff

## Result
