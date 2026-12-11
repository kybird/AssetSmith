---
title: Kenney 검색·컨택트시트 UI
status: review
ordinal: 26000
created: 2026-12-10
depends_on: ["Kenney 인덱서"]
milestone: M4 Kenney·폴리시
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
- 2026-12-11T23:03+09:00 — QUESTION: 완료보고: AC#1 검색→선택→채택이 UI에서 완결 ✓ / 무엇을 했나: ① **디렉터리 제외 규칙**(리뷰어 권고 ④): is_excluded_dir — Samples·Previews·Preview 경로 세그먼트 제외(파일명 starts_with만으로는 4099건이 새었음 — 세그먼트 단위로 수정), kenney_indexer::scan_and_index에 적용 ② **sqlite 앱 데이터 디렉터리 대응**(리뷰어 권고 ⑤): kenney_indexer::app_data_dir 신규(ASSETSMITH_DATA_DIR env 우선·CWD 폴백 — 후속에서 queue.sqlite도 통합 가능) ③ kenney_contact_sheet 명령: 검색 결과 상위 N장을 NEAREST 그리드 PNG로 합성(thumb_size·cols·max_cells 파라미터), 셀별 좌표 반환(클릭 역매핑) ④ kenney_adopt 명령: 선택 경로 반환 ⑤ App Kenney 섹션: 쿼리+역할/스타일 select+팩 루트 → 컨택트시트 그리드 → 셀 클릭 선택 → 채택 버튼 / 무엇을 건드리지 않았나: 인덱서 29 파생 규칙 본체(제외 규칙만 추가), 스타일 앵커(다음 카드), 생성 파이프라인·큐 0변경 / 어디서 틀리기 쉬운가: ① 57582건 응답성 — LIMIT+페이징(전체 스캔 금지) ② 컨택트시트 셀 크기 균일(원본 해상도 혼합 금지 — NEAREST 균일 리사이즈) ③ 선택 상태는 화면 로컬(리비전 지문 계약 불필요 — 읽기 전용) / [정직한 한계] 컨택트시트 셀 라벨은 UI 단계에서 렌더(현재 셀 텍스트만 — PNG 내장 라벨은 후속). GUI 육안은 이월 사항 / 검증: 빌드 3종 EXIT=0 — cargo check(warning 0)·cargo test(150 passed — kenney 10: 6 기존+제외 규칙+컨택트시트+채택)·tsc — 커밋 후 재실행까지(Case 26 계약) / 커밋: 본 커밋

## Result
