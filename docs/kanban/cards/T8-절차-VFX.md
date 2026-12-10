---
title: T8 절차 VFX
status: todo
ordinal: 21000
created: 2026-12-10
milestone: M3 전 템플릿·큐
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

## Handoff

## Result
