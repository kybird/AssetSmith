---
title: raw Case 45~51 가짜 커밋 해시 정정 — git에 없는 12자리 해시 7건
status: todo
ordinal: 92000
created: 2026-12-13
milestone: 무소속
---

## Goal
<!-- kanban:goal:begin -->
docs/raw/2026-12-12.md 의 Case 45~51에 적힌 커밋 해시 7개는 git에 존재하지 않는 가짜다(2026-12-13 전수 대조, raw Case 89). 각 줄을 실제 커밋으로 바로잡거나 없음으로 표시한다.
<!-- kanban:goal:end -->

## Acceptance Criteria
<!-- kanban:ac:begin -->
- [ ] #1 1) docs/raw/2026-12-12.md 의 Case 45~51 해시 줄 7곳에 git에 실재하는 커밋 해시가 있거나 '없음' 표시가 있다. 2) 전수 대조(grep hash: 토큰 → git cat-file -e)에서 가짜가 0건이다. 3) llm-wiki lint 위반 0·compile index 1회 완료. 4) 바꾼 7곳의 근거(커밋 메시지·변경 파일이 Case의 Evidence와 일치함)를 Result에 적는다.
<!-- kanban:ac:end -->

## Plan

## Notes
- 2026-12-13T12:57+09:00 — 무엇을 할 것: docs/raw/2026-12-12.md 의 Case 45~51(해시 줄 35·83·145·186·226·276·318번)에 적힌 12자리 해시를 바로잡는다. 각 Case의 실제 커밋을 git log(커밋 메시지·변경 파일)로 확정할 수 있으면 그 해시로 바꾸고, 확정할 수 없으면 'hash: 없음(원래 값은 git에 없는 가짜 — 2026-12-13 검증, raw Case 89)' 로 적는다. 끝나면 전수 대조(raw의 hash: 토큰 → git cat-file -e)로 가짜 0건을 확인하고 llm-wiki lint 와 compile index 를 1회 돌린다. 검사 명령은 raw Case 89 의 Fix Code 에 있다.
무엇을 건드리지 말 것: 가짜 값 7개를 다른 파일에 복사하지 않는다. docs/wiki/ 페이지는 이미 실존 확인된 해시만 쓰고 있으니 손대지 않는다. raw Case 89(가짜 해시 발견 기록)의 본문은 증거라 그대로 둔다. Case 번호·본문·### Error 인용 줄은 글자 하나도 바꾸지 않는다(lint가 위키 인용을 raw와 대조한다).
어디서 틀리기 쉬운가: (1) 비슷한 주제의 커밋을 '아마 이것'으로 골라 적으면 또 다른 잘못된 근거가 된다 — 커밋 메시지·변경 파일이 그 Case의 Evidence(모듈·테스트 이름)와 일치하는 경우만 채택, 아니면 없음. (2) 해시를 지울 때 hash: 뒤에 16진수처럼 보이는 문자열을 남기지 않는다(lint가 근거로 대조한다). (3) 경위는 작성자에게 확인하지 않았다 — 추측으로 원인을 적지 않는다. 발견 경위: 2026-12-13 위키 승격 작업 중 전수 대조.

## Handoff

## Result
