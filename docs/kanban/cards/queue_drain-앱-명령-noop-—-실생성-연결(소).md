---
title: queue_drain 앱 명령 noop — 실생성 연결(소)
status: todo
ordinal: 41000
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
- 2026-12-11T20:03+09:00 — [소건 — 리뷰어 발견 2026-12-11, 배치 30건 리뷰] lib.rs queue_drain 앱 명령의 클로저가 여전히 noop — 실제 ComfyManager 연결은 라이브 테스트 하네스에만 존재. 지시서 문언('run_queue에 클로저 연결')은 충족이라 AC 통과였으나, 앱 UI 드레인 버튼의 실생성 연결은 후속 과제. 픽업 시 lib.rs queue_drain 클로저를 live_batch_30 하네스와 동일한 실생성 worker로 교체. 우선순위 낮음 — 사람 판단.

## Handoff

## Result
