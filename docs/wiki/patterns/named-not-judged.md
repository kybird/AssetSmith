---
status: active
description: "기계는 측정하고 이름을 붙이고 판정은 사람이 한다 — 판정 어휘는 등급 이름이지 합격 선언이 아니다"
tags: [pattern, quality-gates, curation]
aliases: [named not judged, 측정과 판정 분리, 이름이지 판정이 아니다]
created: 2026-12-13
confidence: 3
---
# 기계는 이름을 붙이고 판정은 사람이 한다 (named, not judged)
기계는 재현 가능한 측정값과 등급 이름까지만 낸다. 합격·사용 가능 판정은 사람이 미리보기로 내린다. pass·warn·named·fail, walk_status, VFX 패턴 이름은 각각 다른 것을 재는 이름이지 합격 선언이 아니다.

## The Rule
- **측정과 판정을 분리한다.** inspect/score 분리 — 기계는 측정하고 감점을 계산한다(100점 감점제, row별 AND ≥90 + error 0).
- **등급은 이름으로 적는다.** walk_status 는 experimental → best-effort → pass 지만 pass 승격은 사용자 육안 확인 전까지 금지다(상수로 강제). VFX 패턴(loop·partial·one-shot)·모션 품질(pass/best-effort/experimental)·walk_status 는 3체계가 각자 다른 것을 검사한다.
- **결과는 타입으로 기명한다.** GenFail::Fatal 은 즉시 failed, Retryable 소진은 held — 실패를 하나의 메시지로 뭉개지 않는다.
- **못 믿을 측정은 경고로 이름붙인다.** 매트 시드 부재는 기록(key_unsafe_warning), 방향 검증은 경고성(record-only)이다.
- **미달은 미달로 둔다.** periodicity 미달은 partial 로 남고 큐레이션·사람이 승격하지 않는다 — 임계치를 재조정하는 카드가 정한다.
- **화면 문구는 등급을 그대로 보인다.** 참고용 등급의 결과에 사용 가능만 보여 주지 않는다.

## Why it works
- **gait 미달은 등급으로 표시**(Case 32): 행별 gait max_pair front 27%·left 31%·right 32%·back 18%(presence 10~12%) → 전 행 gait_warn(당시 임계 40% 미만) → overall=best-effort, walk_status=experimental. M5 모션 QA(사람 판정)가 승격을 결정한다.
- 정정: Case 32 는 40% 미달을 지표의 정직한 판독이라 적었으나 Case 46 은 임계 40 을 걷기 전체 오경보(9/9)로 보고 15 로 보정했다 — 등급(미달은 best-effort, pass 금지)은 그대로다.
- **임계를 보정한 뒤에도 상한은 사람 확인이다**(Case 46): 걷기로 육안 확인된 9장의 최소행 gait 16~35 — 구값 40은 걷기 전부를 오경보(9/9). GAIT_DIFF_WARN 40 → 15 보정, 수율 9/12(75%)로 walk_status 를 experimental → best-effort 로 올렸다. pass 는 여전히 금지.
- **periodicity 미달을 시뮬 실패로 재작성하지 않는다**(Case 35): fire partial 11.4%·smoke partial 14.6%(required 15.0%), water loop 16.8% 통과. 시뮬이 틀린 게 아니라 판정 해상도(96×96·L1 평균)의 특성 — M5 모션 QA 카드가 임계치를 재조정할 때까지 partial 로 남는다(조용한 승격 금지).
- **매트 실패는 named, not judged**(Case 73): 세이지 앵커 5색은 greenish 술어를 통과하지만 배경이 greenish 가 아닌 시트도 있다(가장자리 비네트 (23,22,22)·중앙 밴드 (104,139,134)) — 시드 부재는 실패가 아니라 기록으로 이름붙이고 사람은 미리보기로 판정한다.
- **참고용 등급에 사용 가능만 보여 준 사고**(Case 70): 16칸이 전부 불투명한 초록 배경인 걷기 시트에 인스펙터가 `사용 가능 — 걷기시트 · 자동 검사는 참고용 등급까지` 를 보였고 상세는 4행 전부 pass. 보행·정렬 검사는 프레임이 서로 다르기만 하면 통과한다 — 배경이 남아 있어도 검은 실루엣은 움직인다. 사용 가능만 믿고 승인·내보내면 게임에 초록 사각형이 들어간다.

## Trade-offs
- 등급은 결정을 미룬다 — partial·best-effort 는 사람 판정이나 임계 재조정 카드를 기다린다(Case 35·46).
- 보정된 임계의 분리력은 표본 안에서만 증명된다 — gait 15 는 정지 표본 1장뿐, 재검증 주석을 상수에 남겼다(Case 46).
- 계약의 출처는 sprite-gen 1·2차 조사(Case 9·16)다 — 당시 구현 전이라 AssetSmith 적용 효과는 미검증(Case 16 적용 효과 3/5).

## Anti-Pattern
- periodicity 미달을 시뮬 실패로 재작성하기(Case 35) — 측정 스펙의 특성이지 콘텐츠 결함이 아니다.
- 참고용 등급의 결과에 사용 가능만 보여 주기(Case 70).
- 측정값으로 사람의 판정을 대신하기 → [[inspect-score-separation]]. 경고를 조용히 승격하거나 폴백으로 묻히게 두기 → [[no-silent-fallback]].

## Related
[[no-silent-fallback]] · [[inspect-score-separation]] · [[quality-gates]] · [[curation-sidecar]] · [[procedural-vfx]] · [[matte-flood-limits]]

## Grounding (References)
- [[2026-12-10]] — Case 9, 16, 19 · hash:05525d8, hash:0e1cc36
- [[2026-12-11]] — Case 32, 35 · hash:bdb73d7, hash:b02ebb3
- [[2026-12-12]] — Case 46, 70 · hash:f69d006
- [[2026-12-13]] — Case 73 · hash:4229f26
