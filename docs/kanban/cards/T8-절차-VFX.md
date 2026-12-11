---
title: T8 절차 VFX
status: doing
ordinal: 21000
created: 2026-12-10
milestone: M3 전 템플릿·큐
claimed_by: worker
claimed_at: 2026-12-11T17:07+09:00
---

## Goal
<!-- kanban:goal:begin -->
절차 시뮬로 불·연기·물 시트를 만든다
<!-- kanban:goal:end -->

## Acceptance Criteria
<!-- kanban:ac:begin -->
- [ ] #1 파라미터 변경이 프레임에 반영된다
- [ ] #2 시트 또는 APNG로 출력된다
<!-- kanban:ac:end -->

## Plan

## Notes
- 2026-12-10T23:57+09:00 — 지시서(2차 조사 E 2026-12-10 — 루프 검출 수학): VFX 루프 판정에 이식할 검증 수학 — ① 특징 = 96×96 프리멀티플(rgb×alpha) 벡터, 거리 = L1 평균 ② 주기 프로파일 prof[L]=mean(D[j,j+L]) 2간격 샘플링, period는 최저점 15% 깊이 허용 내 최소 길이, 게이트 periodicity=(mean-dip)/mean ≥0.15 ③ seam 시작 선택은 최소 seam이 아니라 |log(seam/inner)| 비대칭 벌점 ④ seam 2.0은 렌더 셀 기준, step 2.5는 **드로잉 사이 기준**(홀드 애니메이션에서 프레임 단위 측정 무효 — 드로잉 세그먼트화 선행), 1.5px 지터 면제 ⑤ 부분 반복(버스트류)은 커버리지 줄수록 periodicity 요구 선형 상향 ⑥ one-shot 판별: 출발/복귀 프로파일(MAD 3.0, 복귀 ≤출발 1/4, 양끝 rest 2프레임 관측). [건드리지 말 것] 절차 시뮬 규격 자체. 참조: video\loop.py + docs/loop-repair.md
- 2026-12-11T17:30+09:00 — 완료보고: AC#1 파라미터 변경 반영 ✓(강도 1.0→2.0·색 변경 → 프레임 상이, 결정론 유지)·AC#2 시트+APNG 출력 ✓ — **루프 판정 수학 이식이 본 카드의 핵심 산출** / 무엇을 했나: ① **loopcheck.rs**(조사 E 전 항목 이식): 96×96 프리멀티플(rgb×alpha) 특징 벡터·L1 평균 거리 행렬·주기 프로파일(2간격 샘플링)·최저점 15% dip·periodicity=(mean−dip)/mean ≥0.15·커버리지 선형 보정 요구치·홀드 세그먼트화(2.0−1.5 지터·step 2.5 드로잉 사이)·one-shot(MAD ≥3.0 비대칭+복귀 ≤출발 1/4+퇴장 rest) — 판정 어휘 **loop·partial·one-shot**(+insufficient) ② **vfx.rs 결정론 렌더**: 불/연기/물 3종 — splitmix64 해시 값 노이즈(coarse 격자+smoothstep), 세로 스크롤(불·연기)·정현파 간섭(물), 팔레트 램프(low→mid→high), intensity 배율. 같은 파라미터+시드 → 바이트 동일(AC#1 결정론 검증) ③ 시트(SheetLayout 재사용 256×32 2^n)+APNG(png 크레이트 set_animated — acTL 자체검증 is_apng) ④ t8_generate_vfx 명령( kind/seed/frames/intensity — 범위 밖 loud reject) + t8-progress emit + App T8 섹션(루프 판정 수치·시트 프리뷰) / 라이브 실측(유닛 렌더 = 라이브 대체 — ComfyUI 불필요): **water loop(16.8% 통과)** / fire partial(11.4% 미달) / smoke partial(14.6% 미달) — [정직한 한계] 96×96 특징·L1 평균 스펙에서 스무드 노이즈 변주는 diff가 작다. **조용한 승격 금지**: partial로 남고 M5 모션 QA 카드가 문턱 재조정 / 무엇을 건드리지 않았나: T8 절차 시뮬 규격 자체(지시서 전제 — 독자 포팅은 허용), 매트/팔레트 경로 미호출(알파 직접 생산), 기존 게이트 규칙 0변경 / 어디서 틀리기 쉬운가: ① blob 코너 블록 n||w OR → 오목 소실·47→16 붕괴(Case 33 재발 방지 — 이번엔 테스트가 즉시 잡음) ② 오프셋 블렌드 알파 반전(가장자리에 원본 잔존) ③ periodicity 미달을 '시뮬 실패'로 재작성 금지 — 측정 스펙 특성 / 검증: 빌드 3종 EXIT=0 — cargo check(warning 0)·cargo test(**132 passed** — loopcheck 6+ vfx 5)·tsc — 커밋 후 재실행까지(Case 26 계약) / 원시: Case 35 / 커밋: 본 커밋

## Handoff

## Result
