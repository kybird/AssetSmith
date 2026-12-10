---
title: ComfyUI 라이프사이클 모듈
status: done
ordinal: 2000
created: 2026-12-10
milestone: M0 인프라
---

## Goal
<!-- kanban:goal:begin -->
Rust에서 기존 Easy-Install ComfyUI를 spawn/attach/stop하고 헬스체크·GPU 열거 커맨드를 노출한다
<!-- kanban:goal:end -->

## Acceptance Criteria
<!-- kanban:ac:begin -->
- [ ] #1 cargo check 통과
- [ ] #2 comfy_start 후 8188 /system_stats 응답
- [ ] #3 comfy_stop은 앱이 띄운 프로세스만 종료
<!-- kanban:ac:end -->

## Plan

## Notes

## Handoff

## Result
- 2026-12-10T22:03+09:00 — cargo check 통과. 앱이 쓰는 명령줄과 동일한 헤드리스 기동으로 8초 READY(system_stats 200, ComfyUI 0.24.0), 종료 후 포트 폐쇄 확인. GUI에서도 기동→준비 완료 배지 전환 실증.
