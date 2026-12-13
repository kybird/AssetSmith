---
status: active
description: "작업자와 워킹트리를 공유한 채 git add -A를 쓰면 작업자 WIP이 커밋에 무차별 흡수되고 미검토 커밋이 조상이 되어 함께 푸시된다"
tags: [anti-pattern, git, workloop]
aliases: [WIP 무차별 흡수, 미검토 커밋 푸시]
created: 2026-12-13
confidence: 3
---
# 작업자와 저장소를 공유하면서 git add -A를 쓴다
커밋 작성 주체가 둘 이상인 워킹트리에서 통째로 add하면 남의 WIP이 내 커밋에 들어간다.

## Failure Mode
- **오케스트레이터 `git add -A`가 작업자 WIP를 흡수**(12-10 Case 12): 커밋 `7b640ee` "kanban: sprite-gen 조사 반영..."에 `src-tauri/src/progress.rs`(create)·Cargo.toml·comfy.rs·lib.rs·App.tsx 변경이 함께 들어감 — "카드 1장=커밋 1개" 계약 붕괴.
- 환경 — 오케스트레이터/작업자 서브에이전트가 같은 워킹트리를 공유(워크트리 분리 안 함), 작업자가 카드 수행 중. 원인은 `git add -A` 습관적 사용.
- 커밋 원자성 계약(카드=커밋)은 커밋 작성 주체가 둘 이상일 때 add 범위 규율 없이는 유지되지 않는다. 이번엔 합산 리뷰로 흡수했다(히스토리 재작성 회피) — 작업자 보고서는 7b640ee 대량 + 6df3d27 델타 43행으로 분할 서술했다.
- **미검토 커밋이 조상이 되어 함께 푸시**(12-12 Case 63): 작업자의 미검토 커밋(3ee8a4c)이 오케스트레이터 문서 커밋의 조상이 되어 함께 푸시됐다.

## Prevention Checklist
- 경로 한정 add — `git add docs/kanban docs/raw`.
- 전체 add는 작업자 유휴 창(보고 후~다음 발령 전)에서만 허용한다.
- 푸시 전 `git log origin/main..HEAD` 로 미검토 커밋이 조상인지 확인하고, 있으면 검토 뒤 푸시한다.

## Related
- [[workloop]] · [[verification-layers]] · [[bash-pipestatus]]

## Grounding (References)
- [[2026-12-10]] — Case 12 · hash:7b640ee
- [[2026-12-12]] — Case 63 · hash:2f0fca4
