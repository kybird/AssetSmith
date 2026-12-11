---
title: G8 최적화 루프 — 블렌드 폭 자동 확대(고주파 텍스처 Warn 해소)
status: todo
ordinal: 39000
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
- 2026-12-11T16:44+09:00 — [기록+실험 카드 — 오케스트레이터 2026-12-11, T6 리뷰어 권고] T6 라이브 실측: 고주파 텍스처(grass seed B)는 오프셋 블렌드 후에도 이음새/내부 기준선 4.5×로 G8 3× 문턱 미달 Warn(strict=false로 진행·기록). 후속: Warn 시 블렌드 폭 자동 확대 재시도 루프(상한 포함)로 Pass 승격 시도 — G8이 있어야 측정 가능하므로 게이트 먼저 원칙은 이미 충족. 픽업 여부는 사람 판단(M4/M5 시점 권장 — 텍스처 품질이 상용 입력 전). 참조: Case 33 수치, tile.rs offset_blend.

## Handoff

## Result
