---
status: active
description: "최적화 후처리는 게이트 실측이 실패했을 때만 적용한다 — 통과한 원본에 최적화를 태우면 오히려 해친다"
tags: [pattern, quality-gates, tile]
aliases: [게이트 먼저 최적화 나중, gate-first-optimization-later, 조건부 최적화]
created: 2026-12-13
confidence: 3
---
# 게이트 먼저, 최적화 나중
최적화(블렌드·정밀화)는 게이트 실측이 실패했을 때만 적용한다. 게이트가 없거나 꺼져 있으면 최적화의 폐해가 보이지 않는다.

## The Rule
- **파이프라인 순서**: G8 before → 통과하면 원본 채택 / 실패하면 오프셋 블렌드 → G8 after.
- **어느 경로를 탔는지 기록한다** — `blend_applied` 플래그.
- **게이트가 꺼져 있으면 실험 자체가 불가능하다.** 최적화 효과는 게이트 숫자가 있어야 측정된다.
- **프롬프트만 믿지 않는다.** 이 설치에는 seamless 생성 노드가 없다(/object_info 1837 노드 중 seamless/circular 패밀리는 HiDream 전용 노드뿐) — seamless 는 합성 규칙이고, 프롬프트만 준 before 실측은 10~11× baseline 어긋남이었다.

## Why it works
오프셋 블렌드(반 시프트로 외곽 이음새를 중앙 십자로 옮기고 중앙 사각형만 램프 블렌드)의 라이브 실측:

| 실험 | before(어긋남 px·seam 배율) | after | 판정 |
|---|---|---|---|
| T6 seed A | 464px·1662/147(11.3×) | 73px·372/145(2.6×) | G8 Pass |
| T6 seed B | 462px·2002/198(10.1×) | 191px·884/195(4.5×) | Warn — 고주파 grass 는 내부 기준선도 높다 |
| T7 1차(무조건 블렌드) | 63px·595/258(2.3×) — 이미 pass | 474px·4389/245(17.9×) | 악화 |
| T7 2차(게이트 우선 수정 뒤, 다른 시드) | 363px·1577/130(12.1×) | 36px·219/130(1.68×) | G8 Pass, `blend_applied=true` |

- **before가 실패할 때만 블렌드가 돕는다**(12.1× → 1.68×). before가 통과한 원본에 블렌드를 태우면 중앙 사각형이 고주파 콘텐츠를 섞어 해친다(63px → 474px).
- **게이트가 꺼져 있으면 블렌드 남용이 보이지 않는다**(Case 34) — 무조건 후처리는 T7 1차에서 악화로 실측됐다.
- **포팅에도 같은 원칙**(Case 16·21): 픽셀 스냅 반영 항목에 게이트 먼저 최적화 나중이 있고, 소수 피치 정밀화는 M3 과제로 보류했다.

## Trade-offs
- Warn 시드는 남는다 — T6 seed B 4.5×. 근본 해법은 G8 최적화 루프(블렌드 폭 자동 확대 등) 후속 카드(Case 33).
- G8 판정은 텍스처 주파수에 따라 Pass/Warn 이 갈린다 — 3× 문턱 근처의 시드별 편차라 strict=false 기본이 정확한 선택(Case 33, Confidence 4/5).
- Case 16 은 구현 전 지시서 단계 — 적용 효과는 미검증(3/5).

## Anti-Pattern
- 무조건 후처리 — 게이트가 통과한 원본을 최적화가 해칠 수 있다(Case 34).
- seamless 프롬프트만 믿고 이음새를 검증하지 않기(Case 33).
- 톱니(주기 점프) 텍스처를 실험 픽스처로 쓰기 — 오프셋 시프트가 점프를 중앙으로 옮길 뿐이고, 블렌드가 푸는 것은 내부가 연속이고 불일치가 외곽에만 있는 표준 케이스다(Case 33).

## Related
[[quality-gates]] · [[sprite-gen-gates]] · [[inspect-score-separation]] · [[named-not-judged]] · [[procedural-vfx]] · [[assetsmith-m2]]

## Grounding (References)
- [[2026-12-10]] — Case 16, 21 · hash:05525d8, hash:d3d9c6b
- [[2026-12-11]] — Case 33, 34 · hash:a88918b, hash:002c3ac
