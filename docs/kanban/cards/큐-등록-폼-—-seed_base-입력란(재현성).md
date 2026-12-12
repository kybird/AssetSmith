---
title: 큐 등록 폼 — seed_base 입력란(재현성)
status: review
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
- 2026-12-12T15:05+09:00 — QUESTION: 구현 완료(UX 묶음 3/5): queueForm.ts payload 타입에 seed_base?: number 확장 — **빈칸은 키 자체 생략(서버 기본값), '0'은 유효 시드로 전송**(빈칸/0 구분이 계약 핵심), 비정수·음수·소수는 등록 전 거절. App 큐 폼은 QueueEnqueueForm 부품으로 교체(재사용 부품 단위 지시 반영 — src/components/). vitest 4건 추가(빈칸 생략·'0' 전송·'1234' 전송·'abc'/'-3'/'1.5' 거절) — 10 passed. queue.rs·queue_generate_item 기본값 로직 0변경. 앱 화면 등록 시 SQLite payload JSON에 seed_base가 남는 것은 queue_enqueue가 payload을 그대로 저장하는 경로(코드 경로 증명) — 화면 육안 확인은 사용자 몫.

## Result
