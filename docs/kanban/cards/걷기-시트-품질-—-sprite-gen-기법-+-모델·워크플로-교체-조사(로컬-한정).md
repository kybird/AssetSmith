---
title: 걷기 시트 품질 — sprite-gen 기법 + 모델·워크플로 교체 조사(로컬 한정)
status: todo
ordinal: 49000
created: 2026-12-12
milestone: 무소속
---

## Goal
<!-- kanban:goal:begin -->

<!-- kanban:goal:end -->

## Acceptance Criteria
<!-- kanban:ac:begin -->
<!-- kanban:ac:end -->

## Plan

## Notes
- 2026-12-12T14:07+09:00 — **무엇을 할 것**: 사용자 판결(2026-12-12) — v1 참조 기반 걷기 시트는 '캐릭터가 너무 작다, 퀄리티가 너무 떨어졌다'로 기각. (1) D:\Project\sprite-gen(읽기만)에서 캐릭터 점유율·선명도·프레임 간 일관성을 올리는 기법을 뽑는다. (2) 커뮤니티 조사로 로컬 16GB ComfyUI 에서 쓸 수 있는 픽셀아트 스프라이트 시트 모델·LoRA·워크플로 후보를 출처 URL 과 함께 모은다(포즈 주도 생성, 비디오 모델→프레임 분할, 편집 모델로 방향 전환, 업스케일/다운스케일 순서). (3) 후보별 실험 순서와 '확인해야 할 것'을 정하고, 같은 시드·같은 프롬프트로 현행 klein 4B + 4walk 기준선과 A/B 비교 이미지를 만든다. 결과는 사용자에게 이미지로 보고하고 사용자가 고른다.
**무엇을 건드리지 말 것**: 외부 API(클라우드 생성 서비스) 사용 금지 — 사용자의 제약. 원본 D:\Project\ToySurvival·C:\Project\ToyServer2(서브모듈 포함)·D:\Project\ToySurvival_Unity·D:\Project\sprite-gen 은 읽기만. 게이트·임계값을 통과시키려고 조정하지 말 것.
**어디서 틀리기 쉬운가**: A/B 에서 변수를 둘 이상 바꾸면 효과가 분리되지 않는다(Case 43 반패턴). 제작자 홍보용 예시만 믿고 후보로 올리지 말 것 — 가중치 크기·VRAM·라이선스·토큰 필요 여부를 출처로 확인. 자동 지표 통과는 품질 보증이 아니다(walk_status best-effort).

## Handoff

## Result
