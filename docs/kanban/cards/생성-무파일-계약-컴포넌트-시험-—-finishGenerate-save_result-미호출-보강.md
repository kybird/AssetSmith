---
title: 생성 무파일 계약 컴포넌트 시험 — finishGenerate save_result 미호출 보강
status: doing
ordinal: 119000
created: 2026-12-14
milestone: 무소속
claimed_by: 재건-작업자1
claimed_at: 2026-12-15T00:20+09:00
---

## Goal
<!-- kanban:goal:begin -->
생성 시 save_result 미호출(무파일 계약)을 컴포넌트 시험이 감시한다 — 검토자가 찾은 시험 갭
<!-- kanban:goal:end -->

## Acceptance Criteria
<!-- kanban:ac:begin -->
- [ ] #1 finishGenerate 실행 시 save_result invoke가 호출되지 않는다를 시험한다(mock invoke)
- [ ] #2 승인 경로(approve·approveRegen·approveSingleView)는 save_result를 호출한다를 같은 방식으로 시험한다
<!-- kanban:ac:end -->

## Plan

## Notes
- 2026-12-14T23:34+09:00 — 무엇을 할 것: CharacterStudio 컴포넌트 시험에서 invoke를 mock하고, 기본 생성 1경로 실행 → save_result 미호출 단언 + 승인 3경로 실행 → save_result 호출 단언(인자의 path 사용 포함). | 무엇을 건드리지 말 것: 프로덕션 코드(시험만)·기존 시험. | 어디서 틀리기 쉬운가: 컴포넌트 시험이 finishGenerate에 도달하려면 생성 폼 도달 경로(608364c의 ideationEntry 패턴)가 필요 — '대상이면 렌더'만 하는 시험은 갈림길을 못 지나감(Case 90 교훈). 검토자 근거: 뮤테이션 (b) 재삽입이 360 passed를 깨지 않음.

## Handoff

## Result
