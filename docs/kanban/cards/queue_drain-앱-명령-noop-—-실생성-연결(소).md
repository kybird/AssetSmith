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
- [ ] #1 #1 앱의 큐 드레인 명령이 실제 생성 worker로 항목을 종결시킨다(done 또는 failed+이유)
<!-- kanban:ac:end -->

## Plan

## Notes
- 2026-12-11T20:03+09:00 — [소건 — 리뷰어 발견 2026-12-11, 배치 30건 리뷰] lib.rs queue_drain 앱 명령의 클로저가 여전히 noop — 실제 ComfyManager 연결은 라이브 테스트 하네스에만 존재. 지시서 문언('run_queue에 클로저 연결')은 충족이라 AC 통과였으나, 앱 UI 드레인 버튼의 실생성 연결은 후속 과제. 픽업 시 lib.rs queue_drain 클로저를 live_batch_30 하네스와 동일한 실생성 worker로 교체. 우선순위 낮음 — 사람 판단.
- 2026-12-12T12:48+09:00 — [보강 — 오케스트레이터 2026-12-12] 범위는 lib.rs의 queue_drain 클로저 하나 — live_batch_30 하네스가 쓰는 것과 같은 실생성 worker(ComfyManager::generate 경유)로 교체. 큐 로직(queue.rs)은 변경하지 않는다. 실연결은 목킹 worker 테스트로 증명하고, 라이브 1회(항목 3개 수준)로 실제 종결을 확인. 앱 큐 UI의 드레인 버튼이 그 명령을 부르는지 대조.

## Handoff

## Result
