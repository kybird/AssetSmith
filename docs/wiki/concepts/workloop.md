---
status: active
description: "오케스트레이터·작업자·리뷰어 워크루프의 운용 계약 — pick 게이트, 동시 2장 상한, 경로 한정 커밋, 푸시 전 확인, done 판정"
tags: [concept, workloop, kanban, process]
aliases: [워크루프, 작업 루프, 오케스트레이터 운용]
created: 2026-12-13
confidence: 3
---
# 워크루프 운용 계약 (workloop)

카드는 `pick` 으로 집고 동시 진행은 보드에서 2장까지다. 같은 워킹트리를 공유하는 오케스트레이터·작업자 사이에서 커밋 범위·푸시·done 판정은 사고가 난 자리마다 계약이 붙었다.

## First Principles
- 보드가 거짓이 되지 않게 게이트는 우회하지 않는다.
- 커밋 주체가 둘 이상이면 add 범위 규율 없이 "카드 1장=커밋 1개" 계약은 유지되지 않는다.
- 정적 격리 검증과 실앱 실행은 서로 다른 결함을 잡는다 — 둘 다 통과해야 done.
- handoff 항목과 작업자 보고는 확인 없이 done 으로 넘기지 않는다.

## Details

### pick 게이트 (Case 62)
- 도움말: `Atomically claim the next eligible card (locks, WIP, deps)` · `--card names a specific card — gates are never bypassed`. 보드 전체에서 doing 은 2장까지다(`DOING (2/2 — WIP 상한)`).
- 작업자 4명을 동시에 투입하자 셋째·넷째의 `pick` 이 막혔다. 초과 작업자는 "폴링 금지·파일 생성 금지·종료"시키고 자리가 날 때 같은 에이전트를 재소환해 이어가게 했다.
- `--card` 없이 `pick --claim worker-rig` 를 돌리자 보류 중인 "실전 투입"을 집어 `unpick` 으로 되돌려야 했다 — 항상 `--card` 로 지정한다.
- `resume` 은 카드를 todo 로 돌린다(claim 해제) — 재작업자는 다시 `pick --card` 해야 한다.

### 셸·CLI 실수 4건 (Case 63)
- 카드 지시서를 큰따옴표 문자열에 넣으면서 파일 이름을 백틱으로 감싸자 셸이 명령 치환으로 해석했다. 모든 줄이 실패해 부작용은 없었다. 본문은 항상 quoted heredoc 변수(`N=$(cat <<'EOF' … EOF)`)로 만들어 `"$N"` 으로 넘긴다.
  - 증상: `src-tauri/tauri.conf.json: line 3: productName:: command not found`
- 제목에 `/` 가 있는 카드가 Git Bash 에서 안 찾아졌다 — MSYS 인수 경로 변환. `MSYS_NO_PATHCONV=1 llm-wiki …` 로 돌린다.
  - 증상: `✗ 카드를 못 찾았다: T1 크로마 근원 결함: SDXL+pixel-art-xl 플랜 크로마 비생성(0/18)`
- `llm-wiki done` 에는 `--check-ac` 가 없다 — `done --result` 뒤 `card edit --check-ac 1,2,3`.
  - 증상: `✗ 모르는 플래그: --check-ac — 쓸 수 있는 플래그: --result`
- 작업자의 미검토 커밋이 오케스트레이터 문서 커밋의 조상이 되어 함께 푸시됐다 — 푸시 전 `git log origin/main..HEAD` 로 미검토 커밋이 조상인지 확인하고, 있으면 검토 뒤 푸시한다.

### 커밋 범위 (Case 12)
- 오케스트레이터가 `git add -A` 를 습관적으로 썼다 — 같은 워킹트리에서 작업자가 카드 수행 중이므로 WIP 이 무차별 흡수됐다. 커밋 메시지는 "kanban:" 인데 작업자 진행 중 코드(`src-tauri/src/progress.rs` 등)가 함께 들어갔다.
  - 증상: `"카드 1장=커밋 1개" 계약 붕괴`
- 이번엔 합산 리뷰로 흡수했다(히스토리 재작성 회피). 예방: 오케스트레이터는 경로 한정 add(`git add docs/kanban docs/raw`) 또는 작업자 유휴 창(보고 후~다음 발령 전)에서만 전체 add.
- 작업자 쪽 경로 한정 커밋 규칙은 배정 Case 에 명문이 없다(미검증) — 위 규칙은 오케스트레이터 것이다.

### done 판정과 재작업 (Case 65)
- 화면을 바꾼 카드는 오케스트레이터가 끝까지(생성→승인→다음 동작→재생→내보내기→복원→파일 없음) 돌리기 전에는 done 으로 가지 않는다.
- 역할: 작업자·리뷰어 모두 앱을 띄우지 말라는 규칙 아래 있었고, 앱을 띄울 수 있는 오케스트레이터의 실앱 실행은 "캡처 목록"으로만 문서에 있었다. handoff 의 "캡처 필요 목록"을 확인 없이 done 으로 넘기면 결함이 남는다.
- 판단 요청으로 올라온 항목은 "그대로 두면 무엇이 나오는지"를 실행해 기록하고 지시서를 쓴다.
- 재작업 절차: `llm-wiki resume "<카드>" --note "$N"`(따옴표 heredoc 으로 만든 지시서)로 카드를 todo 로 되돌리고 재작업 6건(무엇을 할 것 / 무엇을 건드리지 말 것 / 어디서 틀리기 쉬운가)을 단 뒤 새 작업자를 투입.

## Related
- [[verification-layers]] — 정적 격리 검증과 실앱 실행
- [[git-add-a-with-concurrent-workers]] — 작업자 WIP 흡수
- [[bash-pipestatus]], [[windows-msys-path-quirks]] — 백틱 명령 치환·MSYS 인수 변환
- [[computer-use]], [[visual-regression]] — 실앱 확인 수단
- [[studio-integration]] — 결합 카드의 done 판정 사례
- [[fabricated-grounding-hash]]

## Grounding (References)
- [[2026-12-10]] — Case 12 · hash:7b640ee
- [[2026-12-12]] — Case 62, 63, 65 · hash:0c44302, hash:2f0fca4, hash:34c6ebd, hash:ed42e04
