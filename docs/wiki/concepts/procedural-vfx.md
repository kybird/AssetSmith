---
status: active
description: "T8 절차 VFX — splitmix64 해시 노이즈의 결정론 렌더와 96×96 L1 루프 판정(fire 11.4%·smoke 14.6% partial, water 16.8% loop)"
tags: [concept, vfx, loop, t8]
aliases: [loopcheck, t8-procedural-vfx]
created: 2026-12-13
confidence: 5
---

# 절차 VFX (T8)와 루프 판정

불·연기·물 CPU 절차 시뮬을 Rust로 포팅해 결정론 프레임 시퀀스를 만들고, 96×96 프리멀티플 특징의 주기성으로 루프를 판정한다. 실측은 water만 loop 통과 — fire·smoke는 partial이고 이는 시뮬 결함이 아니라 측정 스펙의 특성이다.

## First Principles

- 결정론: 같은 파라미터+시드 → 프레임 바이트 동일. 노이즈는 splitmix64 해시(무상태).
- 루프 판정은 모션 존재(주기성)를 잰다 — 재시도로 극복하는 것이 아니다.
- 조용한 승격 금지: partial은 큐레이션·사람이 승격하지 않고 M5 모션 QA 카드가 임계치를 재조정할 때까지 partial로 남는다.

## Details

**판정 수학(조사 E)**
- 96×96 프리멀티플 특징 · L1 평균 · 2간격 주기 프로파일 · 15% dip · periodicity ≥0.15 · 커버리지 선형 보정 · one-shot MAD 비대칭(MAD ≥3.0 + 복귀 ≤출발 1/4 + 퇴장 rest). hold 세그먼트화(2.0−1.5 지터)까지 전부 구현.
- 구현 규모: loopcheck.rs 130줄(루프 판정 수학), vfx.rs 240줄(결정론 렌더).

**루프 판정 실측 (Case 35)**

| 시뮬 | 판정 | periodicity | 원인 |
|---|---|---|---|
| fire | partial | 11.4% (required 15.0%) | period 2·seam 2.56 — 32px에서 화염 노이즈가 4× 축소로 평활화되어 pair diff가 40%에 못 미친다 |
| smoke | partial | 14.6% | 알파 감쇠로 premultiplied 특징 차이가 작다 |
| water | loop | 16.8% | 정현파 간섭은 프레임 간 차이가 뚜렷하다 |

- 결정론(AC#1): 같은 시드·강도 1.0→2.0 → 프레임 바이트 상이, 색 팔레트 변경 → 상이, 같은 파라미터+시드 → 바이트 동일.
- 산출(AC#2): SheetLayout 재사용(8프레임 256×32 2^n·8칸) + png 크레이트 set_animated APNG(acTL 검증 `is_apng`).
- 원인 판정: 시뮬 자체가 틀린 게 아니라 판정 해상도의 문제 — 스무드 노이즈 변주는 96×96 특징에서 L1 차이가 작다. 재시도로 극복하는 게 아니라 해상도 96×96·L1 평균이라는 측정 스펙의 특성이다.
- 구현 실수 2건(blob 코너 블록 OR 붕괴, 오프셋 블렌드 알파 반전 — 가장자리에 원본 잔존)은 전부 테스트가 잡았다.

**어휘 3체계**
- loop·partial·one-shot(패턴) ≠ pass·best-effort·experimental(모션 품질) ≠ walk_status(experimental 원칙) — 3체계가 각자 다른 것을 검사한다.
- 안티패턴: periodicity 미달을 "시뮬 실패"로 재작성 — 측정 스펙의 특성이지 콘텐츠 결함이 아니다.

**잔여**
- fire·smoke partial → M5 모션 QA 카드에서 L1 문턱 재조정 또는 특징 해상도 상향 검토.
- one_shot의 MAD ≥3.0 방향(비대칭 확인)은 조사 원문과 다를 수 있음 — loop.py 원본 대조는 후속(미검증).

## Related

- [[quality-gates]] — 루프 판정이 지나가는 게이트 체계
- [[named-not-judged]] — loop·partial·one-shot은 판정 이름
- [[no-silent-fallback]] — partial의 조용한 승격 금지
- [[tune-from-measured-distribution]] — L1 문턱 재조정은 M5 모션 QA 카드 몫
- [[generation-queue]] — 같은 날짜 로그의 인접 카드(큐 매니저)

## Grounding (References)

- [[2026-12-11]] — Case 35 · hash:b02ebb3
