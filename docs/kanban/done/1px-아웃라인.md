---
title: 1px 아웃라인
status: done
ordinal: 11000
created: 2026-12-10
milestone: M2 후처리·게이트·Unity 출력
---

## Goal
<!-- kanban:goal:begin -->
인접색 기반 1px 아웃라인을 입힌다
<!-- kanban:goal:end -->

## Acceptance Criteria
<!-- kanban:ac:begin -->
- [x] #1 flat black이 아닌 인접색 아웃라인이 적용된다
<!-- kanban:ac:end -->

## Plan

## Notes
- 2026-12-10T23:00+09:00 — 지시서(sprite-gen 조사 2026-12-10): [할 것] enforce_outline 포팅 — 균일 1px 실루엣 아웃라인, strength 0.62 기본. [건드리지 말 것] flat black 금지 원칙 유지(계획 §3.2). [틀리기 쉬운 곳] 아웃라인이 스냅된 팔레트 색 수에 끼는 것 — 팔레트 락 이후 순서 확인. 참조: extract.py enforce_outline()

## Handoff
- 2026-12-11T01:32+09:00 — QUESTION: 완료보고: enforce_outline 포팅 + 우리 계획 §3.2 인접색 규정 접목 — pixel.rs에 enforce_outline_adjacent 신설: 경계 픽셀(불투명+4이웃 투명/프레임 밖)의 목표 루마 = 인접 불투명 이웃 평균 루마 × (1−0.62), 하한 3000 클램프(flat black 금지), 자기 RGB 방향 유지 채널별 int() 절단 스케일(계약: 반올림 아님), factor 1.0 캡으로 어둡게만 / 순서 계약: 팔레트 락 → binarize → 아웃라인 최종 단계. 잠긴 팔레트(≤32)는 이 패스가 만지지 않고(규격 유지), 경계 픽셀은 잠긴 팔레트색의 채널별 절단 축소 '유도색'(부모 추적 가능 — 팔레트 편입 전략은 유도색 비편입으로 결정, 테스트 고정: interior ∈ 잠긴 팔레트 단정 + 경계 채널별 ≤ 부모 단정) / 버그 잡기: 1차 구현의 인접 평균이 경계 순회 순서 의존(이미 어두워진 이웃을 다시 읽음 = 결정론 위반) — matte 카드의 '판정과 처치가 같은 막대' 원칙 적용, 사전 스냅샷 2단계(pre에서 판정·처치 모두)로 순서 무관화(raw Case 22) / 리뷰어 관찰 2건 정리 동봉: ①pixel.rs:941 unused w → _w ②register 동점 주석 정정('최소 dy·dx' → '루프 순서상 음극(dy 최소→dx 최소) 우선' — 동작 불변 주석만) / 검증: cargo test 56 passed(아웃라인 신규 4 — ①경계 링 44px 전부 정확 (79,34,22)=trunc(210×0.38) 일치·interior 무변경·1px 링만 ②프레임 링만 접촉(완전 불투명 내부 보존) ③순서 계약·팔레트 규격(잠긴 팔레트 ≤32 불변+비경계 ∈ 팔레트+경계 채널별 ≤ 부모+flat black 0) ④E2E outlined_px=36 링 전용·flat black 0·링 절단 축소 ≤87 레벨), cargo check EXIT=0(warning 0 — 관찰 ① 포함), tsc EXIT=0 / 라이브 불필요(순수 함수) / 커밋: 92a8b04

## Result
- 2026-12-11T01:34+09:00 — 리뷰어 재검증 통과. 재실행: cargo check EXIT=0(lib warning 0 — 지난 관찰 _w 정리 확인), cargo test 56 passed/0 failed/3 ignored(신규 4건 전부), npx tsc EXIT=0 — PIPESTATUS 캡처. 관찰: lib test 프로파일 warning 4건은 이전 카드들의 기존 테스트 코드(matte decode 헬퍼·pixel 이전 테스트)로 본 커밋 신규 아님 — 사소. 코드 리뷰: ① 루마 유도 수학 — target=max(adjacent_mean×38/100, 3000), (79,34,22)=trunc(210×0.38)/trunc(90×0.38)/trunc(60×0.38) 픽셀 단정 검산 일치, 하한 3000은 루마 스케일 1000의 3%라는 사연 주석, factor=min(target/self,1.0) 캡으로 어둡게만(factor≥1.0 스킵 — E2E가 'not spill' 참조 동일 논리로 문서화) ② 스냅샷 2단계 — pre=rgba.to_vec() 후 판정(opaque_at(&pre))·처치(luma_at(&pre)) 모두 원본 기준, 쓰기만 rgba — 각 경계 픽셀 출력이 pre의 순수 함수라 순회 순서 완전 무관, 1차 구현의 순서 의존 버그(어두워진 이웃 재판독)를 matte 카드 '같은 막대' 원칙으로 수리한 경위가 raw Case 22에 기록 ③ 경계 정의 4이웃+프레임 밖 접촉(참조 '범위 밖 비불투명' 규칙), 경계 집합 사전 확정+알파 미변경으로 재판정 없음 → 1px 두께 구조적 보장 — 테스트가 44px 링 전용+링 바로 안쪽(7,7) 원본 단정으로 고정 ④ 유도색 — (pre[c]×factor) as u8 절단에 factor≤1.0이므로 채널별 ≤ 부모 팔레트색 구조적 보장, 잠긴 팔레트 배열 미변경+비경계 ∈ 팔레트 단정, flat black은 new luma ≥ target−절단오차로 구조적으로 불가+전 픽셀 단정 ⑤ median-cut 편입 기각 타당 — 32색 한도의 어두운 변형 중심 소모+재매핑이 유도색을 되돌려 상쇄. 순서 계약(팔레트 락→binarize→아웃라인 최종)이 pixel_snap_report에 주석과 함께 고정, lib.rs outline 기본 true(계획 §3.2). 지난 리뷰어 관찰 2건(unused _w·register 동점 주석 '음극 우선' 정정 — 동작 불변) 정리 동봉 확인.
