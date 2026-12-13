---
title: zustand persist merge 승격 경로 무직접 커버 — 통합 시험 보강
status: done
ordinal: 101000
created: 2026-12-13
milestone: 무소속
---

## Goal
<!-- kanban:goal:begin -->
merge 경로의 옛 캐릭터 승격이 단위 테스트에 직접 잡히지 않는 구멍을 막는다(검토자 뮤테이션 b2 생존)
<!-- kanban:goal:end -->

## Acceptance Criteria
<!-- kanban:ac:begin -->
- [x] #1 merge 승격 경로를 무력화하면 실패하는 테스트가 존재한다
- [x] #2 기존 테스트 전부 통과
<!-- kanban:ac:end -->

## Plan

## Notes

## Handoff
- 2026-12-13T23:08+09:00 — QUESTION: 커밋 443b6ed 완료 — 검토 요청. 바꾼 것: projectStore.ts 의 persist merge 몸통을 순수 함수 mergePersisted(persisted, current)로 분리(스토어 merge 옵션이 위임 — 동작 동일, 테스트용 export 최소 추가), projectStore.test.ts 에 통합 시험 3건 추가 — (1) 옛 v1 localStorage 지문(zustand persist 봉투 {state, version} 그대로)이 merge 를 거쳐 기본 승인본→설정 v1 승격·뷰 임시 기록·6키 clips·선택 보존 (2) selectedClipId 부재 시 current 유지 (3) 깨진 지문 버림. 검증: tsc 0·vitest src/state 71/71. 뮤테이션 자기시험: merge 의 coerceCharacters 를 원시 패스스루로 무력화하니 새 시험 2건(승격 단언·깨진 지문 버림)이 실패 — 검토 뮤테이션 b2 생존 구멍이 닫힌 것 확인 후 되돌림(grep MUTATION 0 확인).

## Result
- 2026-12-13T23:19+09:00 — 검증 통과. 통합 시험 3건 확인(projectStore.test.ts 776~859행): '옛(v1) 지문이 merge 를 거쳐 기본 승인본→설정 v1로 승격된다'(봉투 {state,version} 그대로·6키 clips·선택 보존)·'저장에 selectedClipId 가 없으면 현재(current) 값을 지킨다'·'깨진 지문은 버려서 복원한다'. 뮤테이션 재확인(worktree 안): mergePersisted 의 coerceCharacters 를 패스스루로 무력화 → 신규 2건 실패 확인 후 복원(git checkout·MUTATION 잔존 0). 기존 전부 통과 — 격리 worktree vitest 257/257·tsc 0에러. AC#1·AC#2 충족.
