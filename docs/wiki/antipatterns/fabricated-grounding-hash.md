---
status: active
description: "git에 없는 커밋 해시를 근거로 적는다 — lint는 위키 해시가 raw에 있는지만 보므로 가짜 해시는 lint를 통과한 채 옮겨질 수 있다"
tags: [anti-pattern, grounding, lint]
aliases: [없는 커밋 해시 인용, 가짜 해시]
created: 2026-12-13
confidence: 5
---
# 실제로 없는 커밋 해시를 근거로 적는다
raw에 적힌 해시가 git에 존재하는지는 lint가 검증하지 않으므로, 가짜 해시는 lint를 통과한 채 위키로 옮겨질 수 있다.

## Failure Mode
- **raw Case 45~51에 12자리 가짜 해시 7개**(12-13 Case 89): `docs/raw/*.md`의 `hash:` 토큰 47종을 `git cat-file -e "<해시>^{commit}"`으로 검사해 7종 실패 — 위치 `docs/raw/2026-12-12.md` 35·83·145·186·226·276·318줄. 값은 이 페이지에 적지 않는다.
- 7건 모두 12자리 형식으로, 같은 파일의 다른 Case(7자리)와 형식도 다르다. 가짜 값 중 3건은 자릿수가 순서대로 늘어나는 패턴이라 지어낸 값으로 보인다(추정). 경위는 확인하지 않았다(작업자에게 묻지 않았다).
- **lint는 실존을 검증하지 않는다**: `llm-wiki lint`의 근거 역매칭(lib/wiki-lint.js)은 위키 페이지의 `hash:`가 raw 코퍼스에 문자 그대로 있는가만 본다 — raw에 적힌 해시가 git에 존재하는지는 보지 않는다. 가짜 해시를 위키에 옮겨도 lint는 통과한다.
- Case 89가 가짜 값 7개를 증거로 적어 두어, 그 값이 다시 위키에 인용돼도 lint는 잡지 못한다.
- **검사 식의 사각**: 첫 검사 식이 `hash:` 뒤 공백을 놓쳐(이 7건은 해시 앞에 공백이 있는 형식) 40건만 검사하고 끝날 뻔했다.

## Prevention Checklist
- 근거 해시는 실존을 확인한 목록만 인용한다 — 식별자는 발급 명령 출력에서 복사한다.
- 받는 쪽은 위키로 옮기기 전에 `git cat-file -e "<해시>^{commit}"`으로 실존을 역검증한다(전수) — 출력이 없어야 정상, FAKE 줄이 가짜.
- 검증 식은 통과 건수만 보지 말고 실패 예시를 넣어 식 자체를 시험한다.
- lint 통과를 근거의 진실로 착각하지 않는다.
- raw에 적힌 가짜 값은 그대로 남아 있다 — 정정은 무소속 카드로 분리한다(어느 커밋을 뜻한 값인지 확정할 수 없는 것은 '없음'으로 표시).

## Related
- [[verification-layers]] · [[workloop]] · [[bash-pipestatus]] · [[quality-gates]]

## Grounding (References)
- [[2026-12-13]] — Case 89 · hash:a8d09e2
