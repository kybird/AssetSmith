---
title: Kenney 검색·컨택트시트 UI
status: doing
ordinal: 26000
created: 2026-12-10
depends_on: ["Kenney 인덱서"]
milestone: M4 Kenney·폴리시
claimed_by: worker
claimed_at: 2026-12-11T22:13+09:00
---

## Goal
<!-- kanban:goal:begin -->
컨택트시트 시각 선택→채택 플로우
<!-- kanban:goal:end -->

## Acceptance Criteria
<!-- kanban:ac:begin -->
- [ ] #1 검색→선택→채택이 UI에서 완결된다
<!-- kanban:ac:end -->

## Plan

## Notes
- 2026-12-11T22:12+09:00 — [지시서 — 오케스트레이터 2026-12-11, 인덱서 리뷰 통과 직후 + 리뷰어 권고 2건 반영] [할 것] 계획 §4.5 컨택트시트 + §4.6-4 Library 화면: ① 검색 — 인덱서 search() 재사용(FTS5 텍스트+role/style/size/tileable 복합 필터) ② 컨택트시트 — 후보 N장 썸네일을 1장 그리드 PNG로 합성(NEAREST 리사이즈 — 픽셀아트 흐려짐 금지, 셀에 파일명/인덱스 라벨) ③ 시각 선택 — 셀 클릭→선택 목록→채택(파일 경로 리스트 반환). [리뷰어 권고 의무화] ④ **디렉터리 제외 보강**: 파일명 starts_with(Preview/Sample)만으로는 디렉터리 Samples/·Previews/ 4,099건을 못 걸러냄 — 경로 세그먼트 제외 규칙 추가 후 재스캔(결정론 회귀 유지, 통계 변화 기록) ⑤ **sqlite 위치**: kenney_assets.sqlite를 앱 데이터 디렉터리로 이동(CWD 의존 제거 — queue.sqlite와 같은 계열, 같이 정리해도 좋음). [건드리지 말 것] 스타일 앵커 주입(다음 카드 — 선택 결과는 조회로만 제공), 인덱서 29 파생 규칙 본체(제외 규칙만 추가), 생성 파이프라인·큐. [틀리기 쉬운 곳] ① 57582건 응답성 — LIMIT+페이징, 전체 스캔 금지 ② 컨택트시트 셀 크기 균일(원본 해상도 혼합 금지) ③ 선택 상태는 화면 로컬 — 리비전 지문 계약 불필요(읽기 전용 조회) ④ 재스캔 후 통계가 변하면(−4,099±) Case로 기록.

## Handoff

## Result
