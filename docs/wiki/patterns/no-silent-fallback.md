---
status: active
description: "폴백·생략·제외는 반드시 기록하고 이름을 붙인다 — 사용자가 모르는 흐름은 믿을 수 없는 결과를 낸다"
tags: [pattern, recovery, generation-queue]
aliases: [조용한 폴백 금지, 무음 폴백 금지, 조용한 통과 금지]
created: 2026-12-13
confidence: 3
---
# 조용한 폴백 금지 — 폴백·생략·제외는 기록하고 이름을 붙인다
폴백·생략·제외가 일어나면 그 사실과 이유를 기록으로 남긴다. 기록 없이 흐르는 자동 조치는 사용자가 모르고, 사용자가 모르는 결과는 믿을 수 없다.

## The Rule
- **자동 조치는 분기마다 이름을 붙이고 이유를 남긴다.** 폴백·재시도·보류·확정 실패가 각각 기명 분기고, 미지정 유형은 조용히 통과하지 않고 Hold 로 보낸다.
- **소진·생략·제외도 결과다.** 재시도 소진은 메시지가 아니라 구조로 돌려준다 — `GenerationError{status:"held", kind:"retryable_exhausted", attempts, last_error, seeds:[시도별 전체], message}`. 시도한 시드 전부가 증거로 남는다.
- **못 고친 결함은 고치지 않은 채로 적는다.** 카드 경계 밖의 결함은 수정 대신 잔여 결함으로 기록하고 별도 카드를 권고한다.
- **검출 실패 프레임은 제외하고 기록한다.** 잉크 0 프레임은 생성에서 빼고 그 사실을 남긴다 — 조용히 txt2img 로 대체하지 않는다.
- **검증 함수가 입력을 통과시키면 그 자체를 적는다.** 거절해야 할 입력이 Ok 로 돌아온 것도 조용한 통과다.

## Why it works
- **4유형 매핑표**(Case 44): transient→Retry / matte_fallback→Fallback(기록 보존) / content_contaminated→Hold(사람 판단) / fatal→Fail(확정). 복구 루프는 자동 재생성 1회 상한, 초과 시 Hold. action_log 에 전 조치를 기록한다 — 조치 기록 없이 흐르면 사용자가 모른다.
- **분기마다 기명**(Case 19): 시도 1 + 재시도 2 = 총 3회, 초과 시 held. taskkill 라이브에서 86s 만에 held 까지 관찰. 단위 4건(2회 재시도 성공·보류 evidence·Fatal 즉시·Fatal 중단)이 분기를 단정했다.
- **잔여 결함 기록이 다음 실험의 입력이 됐다**(Case 30→31): T4 라이브에서 회화적 그린(26,210,12) 배경이 키잉되지 않고 `key: Some([255, 0, 255]), key_selection: "material_preference_safe", keyed_px: 0` — 배경이 통째로 불투명. 고치지 않고 적어 두었고, 같은 raw 를 재측정하는 실험으로 경계 연결 패밀리 홍수(투명화 6/6, overkey 1px)를 얻었다.
- 정정: 이 마젠타 폴백의 직접 원인은 painted-key 검출 실패가 아니라 `choose_chroma_key` 의 subject 샘플 오염이다(Case 31 probe 실측).
- **성공처럼 보이는 수치도 같이 적는다**(Case 31): T1 v1 변주는 투명화 1/6 이지만 overkey 32,702px(주체 침식) 동반 — keyed_px 단독 판정은 주체 침식을 숨긴다.
- **편의 함수의 조용한 통과**(Case 47): `check_output_overlap` 은 `output.canonicalize()` 실패 시 원문 경로로 폴백하고 입력은 fingerprint 시점의 verbatim 경로다. Windows 에서 두 형식의 `starts_with`/`==` 비교는 접두 컴포넌트가 달라 항상 false — 생성 전 출력(실사 공통)에서 겹침 검사 3분기가 전부 무력화됐다. 수정은 비교 전 양변을 평문으로 통일하는 `normalize_for_compare`.
- 증상: `thread 'recovery::tests::output_overlap_subdir_cases' panicked at src\recovery.rs:645:14:` · `입력 파일 경로 아래 출력은 거절: ()`
- **제외도 전수 기록**(Case 74): 프레임별 검출 편차를 ink_permille 로 전수 기록하고, 잉크 0 프레임은 생성에서 제외·기록된다.
- **검증의 일부만 성공이면 그렇게 적는다**(Case 88): 16/16 재현은 Confirmed, 좌우 방향 강제는 Refuted — 부가 검증을 본 검증과 따로 적어 부분 해결로 이름붙이고, 소품 2-3프레임 누출과 미검증 원인을 함께 남겼다.

## Trade-offs
- 기록은 고침이 아니다 — Case 30 의 마젠타 폴백은 M2 matte.rs 의 키 검출 경로 문제라 그 카드에서는 남겨 두었다.
- 계약의 출처는 sprite-gen 1·2차 조사(Case 9·16)다 — 당시 구현 전이라 AssetSmith 적용 효과는 미검증(Case 16 적용 효과 3/5, Case 9 4/5).

## Anti-Pattern
- 조용한 폴백 — 조치 기록 없이 흐르면 사용자가 모른다(Case 44).
- 검출 실패 프레임을 조용히 txt2img 로 대체하기(Case 74). keyed_px 단독 판정(Case 31).
- canonicalize 결과와 원문 경로를 직접 비교하기(Case 47).
- 빈 응답을 성공으로 받기 → [[comfyui-view-subfolder]]. 파이프 종료 코드를 성공 신호로 쓰기 → [[piped-exit-code-as-success]].
- 기계가 판정까지 내리기 → [[named-not-judged]].

## Related
[[named-not-judged]] · [[recovery-policy]] · [[inspect-score-separation]] · [[quality-gates]] · [[comfyui-view-subfolder]] · [[piped-exit-code-as-success]]

## Grounding (References)
- [[2026-12-10]] — Case 9, 16, 19 · hash:05525d8, hash:0e1cc36
- [[2026-12-11]] — Case 30, 31 · hash:9b71fa4, hash:62e102a, hash:ae25d7d
- [[2026-12-12]] — Case 44, 47
- [[2026-12-13]] — Case 74, 88 · hash:890795b, hash:a8d09e2
