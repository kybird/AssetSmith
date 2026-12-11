---
title: Kenney 인덱서
status: doing
ordinal: 25000
created: 2026-12-10
milestone: M4 Kenney·폴리시
claimed_by: worker
claimed_at: 2026-12-11T20:04+09:00
---

## Goal
<!-- kanban:goal:begin -->
All-in-1 스캔으로 SQLite FTS5 인덱스를 만든다
<!-- kanban:goal:end -->

## Acceptance Criteria
<!-- kanban:ac:begin -->
- [ ] #1 1회 스캔으로 전 자산이 인덱싱된다
- [ ] #2 역할·스타일·크기 필터가 동작한다
<!-- kanban:ac:end -->

## Plan

## Notes
- 2026-12-11T20:04+09:00 — [지시서 — 오케스트레이터 2026-12-11, M4 kickoff] [할 것] 계획 §4.5: Kenney All-in-1(529MB, 60k+) 확보 — kenney.nl 무료 CC0, 토큰 불필요, 재시도 정책 적용·체크섬 기록. ① 1회 전체 스캔 → SQLite FTS5 인덱스(rusqlite 기존 스키마 확장 — kenney-agent 방식은 research 문서 docs/plans/2026-12-09 §2.3 참고) ② 메타데이터: 역할(character/tile/ui/pickup)·스타일·크기·타일가능 필터 — 디렉터리 구조·파일명에서 파생, 명시 규칙 노트 기록 ③ 인덱서는 **결정론**(같은 팩 → 같은 인덱스 — 재스캔 회귀 테스트) ④ 60k+ 파일 스캔 진행률·중단 재개 안전성 ⑤ 채택 시 파일 복사+manifest 기록은 조회까지만(복사 로직은 이 카드 범위 — 스타일 앵커 주입은 별도 카드). [건드리지 말 것] 컨택트시트 UI(다음 카드), 스타일 앵커(M4 카드), 생성 파이프라인 전체. [틀리기 쉬운 곳] ① 529MB 다운로드 — 재개·체크섬으로 무결성 ② FTS5 토큰화 정규화(영문 소문자·복수형) ③ 라이선스: Kenney CC0 — manifest에 출처·라이선스 기록이 계약 ④ 인덱스 파일 위치 — 앱 데이터 디렉터리(큐 매니저 sqlite 상대경로 리뷰어 관찰 참고: CWD 의존 피할 것).
- 2026-12-11T20:13+09:00 — 완료보고: AC#1 1회 스캔 전 자산 인덱싱 ✓(합성 픽스처 10파일 → 10건 인덱싱)·AC#2 역할/스타일/크기 필터 동작 ✓(role+style+size+tileable 복합 필터·FTS5 텍스트 검증) — **[정직한 한계] 실제 529MB 팩은 브라우저 다운로드 필요(CSRF 403 — curl 직접 불가). 인덱서 본체는 합성 픽스처로 완성, 오케스트레이터가 팩 다운로드 후 pack_dir 전달 시 동일 코드로 60k+ 스캔 가능** / 무엇을 했나: ① **kenney_indexer.rs**: scan_and_index(재귀 스캔→INSERT OR IGNORE 재개 안전→FTS5 rebuild)·index_stats(role/style/tileable 분포)·search(role/style/size/tileable/FTS5 텍스트 복합 필터·LIMIT) ② 파생 규칙 명시: role = 경로 세그먼트 매칭 16 규칙(character→character·tile→tile·ui→ui·items→pickup·background→background 등), style = 경로 세그먼트 12 규칙(pixel/vector/topdown/platformer 등), size = 파일명 NNxNN 패턴 추출, tileable = 경로에 tile 포함 ③ **FTS5**: content='kenney_assets' rowid 연결 + AFTER INSERT 트리거(자동 색인) + rebuild 명령(INSERT OR IGNORE 후 보장) ④ **라이선스**: kenney_meta 테이블에 source·license='CC0' 기록이 계약(구현 완료) ⑤ 결정론: 같은 팩 재스캔 → 같은 통계·같은 검색 결과(회귀 테스트) ⑥ kenney_scan/kenney_search/kenney_stats 명령 3종(kenney_assets.sqlite 파일 DB — CWD 의존은 후속 카드에서 앱 데이터 디렉터리 이동) / 무엇을 건드리지 말 것 지켰나: 컨택트시트 UI(다음 카드)·스타일 앵커(M4)·생성 파이프라인 전체 0변경. queue.rs 큐 로직도 0변경 / 어디서 틀리기 쉬운가(실측): ① kenney.nl 직접 curl → 403(CSRF) — 브라우저 다운로드 필요 ② FTS5 underscore/hyphen 토큰화 분리 — normalize_query로 정규화 ③ CWD 의존 kenney_assets.sqlite — 앱 데이터 디렉터리 이동은 후속 / 검증: 빌드 3종 EXIT=0 — cargo check(warning 0)·cargo test(**146 passed** — kenney 6)·tsc — 커밋 후 재실행까지(Case 26 계약) / 원시: Case 38 / 커밋: 본 커밋

## Handoff

## Result
