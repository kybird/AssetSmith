---
title: raw Case 45~51 가짜 커밋 해시 정정 — git에 없는 12자리 해시 7건
status: done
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
- [x] #1 1) docs/raw/2026-12-12.md 의 Case 45~51 해시 줄 7곳에 git에 실재하는 커밋 해시가 있거나 '없음' 표시가 있다. 2) 전수 대조(grep hash: 토큰 → git cat-file -e)에서 가짜가 0건이다. 3) llm-wiki lint 위반 0·compile index 1회 완료. 4) 바꾼 7곳의 근거(커밋 메시지·변경 파일이 Case의 Evidence와 일치함)를 Result에 적는다.
<!-- kanban:ac:end -->

## Plan

## Notes
- 2026-12-13T12:57+09:00 — 무엇을 할 것: docs/raw/2026-12-12.md 의 Case 45~51(해시 줄 35·83·145·186·226·276·318번)에 적힌 12자리 해시를 바로잡는다. 각 Case의 실제 커밋을 git log(커밋 메시지·변경 파일)로 확정할 수 있으면 그 해시로 바꾸고, 확정할 수 없으면 'hash: 없음(원래 값은 git에 없는 가짜 — 2026-12-13 검증, raw Case 89)' 로 적는다. 끝나면 전수 대조(raw의 hash: 토큰 → git cat-file -e)로 가짜 0건을 확인하고 llm-wiki lint 와 compile index 를 1회 돌린다. 검사 명령은 raw Case 89 의 Fix Code 에 있다.
무엇을 건드리지 말 것: 가짜 값 7개를 다른 파일에 복사하지 않는다. docs/wiki/ 페이지는 이미 실존 확인된 해시만 쓰고 있으니 손대지 않는다. raw Case 89(가짜 해시 발견 기록)의 본문은 증거라 그대로 둔다. Case 번호·본문·### Error 인용 줄은 글자 하나도 바꾸지 않는다(lint가 위키 인용을 raw와 대조한다).
어디서 틀리기 쉬운가: (1) 비슷한 주제의 커밋을 '아마 이것'으로 골라 적으면 또 다른 잘못된 근거가 된다 — 커밋 메시지·변경 파일이 그 Case의 Evidence(모듈·테스트 이름)와 일치하는 경우만 채택, 아니면 없음. (2) 해시를 지울 때 hash: 뒤에 16진수처럼 보이는 문자열을 남기지 않는다(lint가 근거로 대조한다). (3) 경위는 작성자에게 확인하지 않았다 — 추측으로 원인을 적지 않는다. 발견 경위: 2026-12-13 위키 승격 작업 중 전수 대조.

## Handoff
- 2026-12-13T23:12+09:00 — QUESTION: 커밋 fdafdfc 완료 — 검토 요청. 정정 방식: 오케스트레이터 지시는 전건 '없음' 표시였으나 카드 Notes/AC 가 실존 커밋 확정 시 실제 해시 채택을 우선하므로 7건 전부 근거 일치로 실존 커밋(7자리)으로 교체함 — Case45→02e4c6b·Case46→e23e6a4·Case47→dfa5c27·Case48→28271d5·Case49→9e9aeee·Case50→f37cc0f·Case51→c606759. 근거(AC#4): (a) 커밋 메시지가 Case 제목과 동일하거나 (Case 47·48·49·51) 번호를 직접 인용 (b) 변경 파일이 각 Case Evidence 와 일치 — Case45 adopt.rs +650 신설·Case46 t5.rs+4walk-limit-contact-sheet.png·Case48 t7.rs·Case50 t5.rs+toysurvival-knight-walk.png·Case51 template.rs+t4_direction_1024.json (c) Case 49 본문이 스스로 'Case 47(dfa5c27)' 을 인용(교차 확인) (d) git log -S 로 가짜 해시 문자열의 기록 커밋을 확인해 대응 확정(유일 예외 Case48 은 raw 줄이 dfa5c27 에 실렸지만 작업 커밋은 28271d5 — 메시지가 Case 48 인용·t7.rs 만 변경). 검증: 7건 git cat-file -e 실패 재확인 후 정정·raw 전수 대조 가짜 0건·12자리 hex 토큰 잔존 0·llm-wiki lint 위반 0·compile index 1회 완료. 바꾼 파일: docs/raw/2026-12-12.md 7줄(해시 값만, 본문 미변경). 2026-12-13.md 미손대. 참고: docs/wiki/compile-state.json 이 compile index 로 갱신됐지만 2026-12-13.md(오케스트레이터 진행 중) 상태와 섞여 있어 커밋에서 제외 — 다음 보드 커밋이 흡수함.

## Result
- 2026-12-13T23:20+09:00 — 검증 통과 — 해시 매핑 7건 전수 검증 전부 일치(AC#4 근거): 각 매핑 ①커밋 메시지가 Case 번호 인용 ②변경 파일이 raw Evidence 와 일치 ③git cat-file -e 실존. 45→02e4c6b(adopt.rs 650줄 신설·lib.rs kenney_adopt·'Case 45 기록') 46→e23e6a4(t5.rs 681줄·4walk-limit-contact-sheet.png 신설·gait 40→15) 47→dfa5c27(recovery.rs·normalize_for_compare·'Case 47') 48→28271d5(t7.rs만·PNG 인코딩 수정·'Case 48') 49→9e9aeee(recovery.rs 175줄·verify_output_after_write·'Case 49'·recovery 16 passed) 50→f37cc0f(t5.rs 319줄·toysurvival-knight-walk.png·'Case 50 기록') 51→c606759(template.rs+t4_direction_1024.json 신설·'Case 51'). 재검증: raw 전수 대조(hash: 토큰→cat-file -e) 가짜 0건·llm-wiki lint 위반 0.
