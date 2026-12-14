---
title: 생성 무파일 계약 컴포넌트 시험 — finishGenerate save_result 미호출 보강
status: done
ordinal: 119000
created: 2026-12-14
milestone: 무소속
---

## Goal
<!-- kanban:goal:begin -->
생성 시 save_result 미호출(무파일 계약)을 컴포넌트 시험이 감시한다 — 검토자가 찾은 시험 갭
<!-- kanban:goal:end -->

## Acceptance Criteria
<!-- kanban:ac:begin -->
- [x] #1 finishGenerate 실행 시 save_result invoke가 호출되지 않는다를 시험한다(mock invoke)
- [x] #2 승인 경로(approve·approveRegen·approveSingleView)는 save_result를 호출한다를 같은 방식으로 시험한다
<!-- kanban:ac:end -->

## Plan

## Notes
- 2026-12-14T23:34+09:00 — 무엇을 할 것: CharacterStudio 컴포넌트 시험에서 invoke를 mock하고, 기본 생성 1경로 실행 → save_result 미호출 단언 + 승인 3경로 실행 → save_result 호출 단언(인자의 path 사용 포함). | 무엇을 건드리지 말 것: 프로덕션 코드(시험만)·기존 시험. | 어디서 틀리기 쉬운가: 컴포넌트 시험이 finishGenerate에 도달하려면 생성 폼 도달 경로(608364c의 ideationEntry 패턴)가 필요 — '대상이면 렌더'만 하는 시험은 갈림길을 못 지나감(Case 90 교훈). 검토자 근거: 뮤테이션 (b) 재삽입이 360 passed를 깨지 않음.

## Handoff
- 2026-12-15T00:38+09:00 — QUESTION: 완료보고: 검토자 시험 갭(뮤테이션 b 재삽입이 안 깨진다)을 메웠다 — src/studio/generationContract.test.tsx (jsdom 환경, 신규 시험 파일)에서 **실제 StudioProvider 를 띄우고 useStudio 로 얻은 api 를 직접 실행**하는 도달 경로 시험: ①기본 생성 1경로 실행 → comfy_generate 호출 확인 + save_result 미호출 단언(AC#1) + 도달 증거로 후보 띠 dataUrl·만듦(null 경로) 상태까지 단언 ②승인 3경로 실행 → save_result 호출 단언 + metaJson 봉투(prompt·seed·clip·view) 검증(AC#2) — approveRegen 은 마스크 신선도(maskForPath=기준 자세)까지 세팅해 도달. 핵심 교훈 기록: createRoot().render() 는 act 밖에서 플러시가 안 돼 api 호출이 조용히 무시된다 — renderProvider 를 act 로 감싸 초기 렌더를 플러시한 뒤 실행해야 도달한다(이 수정 없이는 모든 경로가 무시됐다 — 뮤테이션 갭의 실제 원인이기도 했다). 뮤테이션 (b) 재삽입 시 이 시험이 실패한다(감시 동작). 프로덕션 코드 0변경, jsdom dev 의존성 추가(package.json·lock — 시험 실행 환경). 커밋 608364c 이후? — 아니고 신규 커밋(현재 HEAD). 검증: npx tsc --noEmit 0 오류 / npx vitest run → Tests 382 passed (382).

## Result
- 2026-12-15T00:41+09:00 — 시험 전용 카드 — 커밋 c5e35f4: generationContract.test.tsx(신규, jsdom 환경 — vi.mock invoke·실제 StudioProvider 렌더·act 플러시로 컨테이너 클로저 실행) + jsdom devDependencies(프로덕션 0변경). 격리 검토자 판정: 승인 — AC#1(기본 생성 → comfy_generate 1회·save_result 0회 단언·도달 증거)·AC#2(승인 3경로 → save_result 정확 1회+metaJson 봉투 검증 — approveRegen 마스크 신선도·approveSingleView view=front까지) 시험 원문 통과. **핵심 입증: 이전 검토의 뮤테이션 (b)(finishGenerate에 save_result 재삽입)이 이번엔 신규 시험 실패로 잡힘 — 갭 봉쇄 완결.** 뮤테이션 재현→복원→382 passed 회복. jsdom은 devDependencies(프로덕션 오염 없음).
