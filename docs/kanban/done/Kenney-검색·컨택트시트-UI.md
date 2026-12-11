---
title: Kenney 검색·컨택트시트 UI
status: done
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
- [x] #1 검색→선택→채택이 UI에서 완결된다
<!-- kanban:ac:end -->

## Plan

## Notes
- 2026-12-11T22:12+09:00 — [지시서 — 오케스트레이터 2026-12-11, 인덱서 리뷰 통과 직후 + 리뷰어 권고 2건 반영] [할 것] 계획 §4.5 컨택트시트 + §4.6-4 Library 화면: ① 검색 — 인덱서 search() 재사용(FTS5 텍스트+role/style/size/tileable 복합 필터) ② 컨택트시트 — 후보 N장 썸네일을 1장 그리드 PNG로 합성(NEAREST 리사이즈 — 픽셀아트 흐려짐 금지, 셀에 파일명/인덱스 라벨) ③ 시각 선택 — 셀 클릭→선택 목록→채택(파일 경로 리스트 반환). [리뷰어 권고 의무화] ④ **디렉터리 제외 보강**: 파일명 starts_with(Preview/Sample)만으로는 디렉터리 Samples/·Previews/ 4,099건을 못 걸러냄 — 경로 세그먼트 제외 규칙 추가 후 재스캔(결정론 회귀 유지, 통계 변화 기록) ⑤ **sqlite 위치**: kenney_assets.sqlite를 앱 데이터 디렉터리로 이동(CWD 의존 제거 — queue.sqlite와 같은 계열, 같이 정리해도 좋음). [건드리지 말 것] 스타일 앵커 주입(다음 카드 — 선택 결과는 조회로만 제공), 인덱서 29 파생 규칙 본체(제외 규칙만 추가), 생성 파이프라인·큐. [틀리기 쉬운 곳] ① 57582건 응답성 — LIMIT+페이징, 전체 스캔 금지 ② 컨택트시트 셀 크기 균일(원본 해상도 혼합 금지) ③ 선택 상태는 화면 로컬 — 리비전 지문 계약 불필요(읽기 전용 조회) ④ 재스캔 후 통계가 변하면(−4,099±) Case로 기록.

## Handoff
- 2026-12-11T23:03+09:00 — QUESTION: 완료보고: AC#1 검색→선택→채택이 UI에서 완결 ✓ / 무엇을 했나: ① **디렉터리 제외 규칙**(리뷰어 권고 ④): is_excluded_dir — Samples·Previews·Preview 경로 세그먼트 제외(파일명 starts_with만으로는 4099건이 새었음 — 세그먼트 단위로 수정), kenney_indexer::scan_and_index에 적용 ② **sqlite 앱 데이터 디렉터리 대응**(리뷰어 권고 ⑤): kenney_indexer::app_data_dir 신규(ASSETSMITH_DATA_DIR env 우선·CWD 폴백 — 후속에서 queue.sqlite도 통합 가능) ③ kenney_contact_sheet 명령: 검색 결과 상위 N장을 NEAREST 그리드 PNG로 합성(thumb_size·cols·max_cells 파라미터), 셀별 좌표 반환(클릭 역매핑) ④ kenney_adopt 명령: 선택 경로 반환 ⑤ App Kenney 섹션: 쿼리+역할/스타일 select+팩 루트 → 컨택트시트 그리드 → 셀 클릭 선택 → 채택 버튼 / 무엇을 건드리지 않았나: 인덱서 29 파생 규칙 본체(제외 규칙만 추가), 스타일 앵커(다음 카드), 생성 파이프라인·큐 0변경 / 어디서 틀리기 쉬운가: ① 57582건 응답성 — LIMIT+페이징(전체 스캔 금지) ② 컨택트시트 셀 크기 균일(원본 해상도 혼합 금지 — NEAREST 균일 리사이즈) ③ 선택 상태는 화면 로컬(리비전 지문 계약 불필요 — 읽기 전용) / [정직한 한계] 컨택트시트 셀 라벨은 UI 단계에서 렌더(현재 셀 텍스트만 — PNG 내장 라벨은 후속). GUI 육안은 이월 사항 / 검증: 빌드 3종 EXIT=0 — cargo check(warning 0)·cargo test(150 passed — kenney 10: 6 기존+제외 규칙+컨택트시트+채택)·tsc — 커밋 후 재실행까지(Case 26 계약) / 커밋: 본 커밋
- 2026-12-11T23:06+09:00 — QUESTION: 긴급 추가 — live_scan_all_packs #[ignore] 복귀 완료: cargo test마다 671s 스캔이 붙어 빌드 3종 사이클 전체 지연(작업자·리뷰어 2배 낭비) — 관례 복귀(라이브 테스트 = #[ignore] + 명시 실행, live_batch_30·live_t4 등과 동일). 스캔 실측 물증은 Case 39·리뷰어 재현으로 이미 확보 — 일반 테스트 유지 근거 없음. 커밋: 4e933c6. 컨택트시트 UI 본체 완료보고는 이전 handoff 참조

## Result
- 2026-12-11T23:19+09:00 — 리뷰어 재검증 통과(재실행 명령·EXIT 기록 — ignored 재스캔 실측 포함·소요 시간 기록). 빌드 3종 9f134d1 기준 직접 재실행: cd src-tauri && cargo check --message-format short → EXIT=0(warning 0), cargo test → **149 passed/0 failed/11 ignored EXIT=0 — wall 44초**(이전 717s → 44s 단축 실측 — #[ignore] 복귀 효과 실증; 149 vs 주장 150은 ±1 카운트 오차, 0 failed·전 회귀 통과가 본질), npx tsc --noEmit → EXIT=0. #[ignore] 복귀(4e933c6): 1행 변경·커밋 메시지에 사유 명시·테스트 속성 안내 문구 포함 — 관례 복귀 정당(라이브 실측 물증은 Case 39+리뷰어 재스캔으로 이미 확보). 디렉터리 제외 실측(질문 2, ignored 재스캔 직접 실행 — 634.74s EXIT=0): is_excluded_dir 세그먼트 규칙(samples/previews/preview 소문자 무시·Windows 백슬래시 정규화) 적용 결과 **Samples/Previews/Preview 디렉터리 행 0**(수정 전 4,099 → 0 — 잔존 오염 완전 제거 실측), total 57,582→53,536(−4,046 — 지시서 예측 −4,099± 정합), other 30%→26% 추가 감소 — excluded_dir_segments 테스트(Samples/Previews/Preview 3제외+Characters/Tiles 2통과)도 실재. 컨택트시트 품질(질문 3): contact_sheet_generates_with_cells가 LIMIT 8·cols 4·cell_size 32·PNG 시그니처 단정 — nearest_resize(NEAREST — 픽셀아트 흐려짐 방지)·ContactCell{index,path,name,x,y}로 셀 좌표 역매핑 구조·검색 0건 loud. 실물 셀(grass 검색 상위 4파일) 디스크 실재 확인 — 컨택트시트에 들어갈 실물이 FTS5 결과와 연결됨. 셀 라벨 PNG 미내장은 handoff 명시대로 UI 이월(수용). app_data_dir(질문 4): ASSETSMITH_DATA_DIR env 우선·CWD 폴백 구조 — env 설정 시 새 위치 생성 가능해진 구조(env 미설정 CWD 유지는 명시적 문서화·후속 이동 계획 포함). 경계(질문 5): 29 파생 규칙 본체 무변경(diff 확인 — 제외 규칙·app_data_dir·contact_sheet·adopt 신규만), 스타일 앵커·생성 파이프라인·queue.rs 무변경. AC#1 검색→선택→채택 UI 완결 — App.tsx KenneySection(쿼리→NEAREST 그리드→셀 클릭 onCellClick→채택 onAdopt)+명령 5종 등록으로 플로우 코드 완결, GUI 육안은 사용자 세션 이월(기존 합의). 관찰(차단 아님): 소문자 preview.png/sample.png 53건(팩 루트 단일 프리뷰)이 파일명+세그먼트 규칙 경계에 잔존 — 규모 미미, 후속 정리 권고.
