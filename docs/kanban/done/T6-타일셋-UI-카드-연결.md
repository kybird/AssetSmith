---
title: T6 타일셋 UI 카드 연결
status: done
ordinal: 52000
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
- 2026-12-12T14:48+09:00 — **무엇을 할 것**: App.tsx 에 T6Section 을 추가해 t6_generate_tileset 명령(prompt, negative, seed, tile_size 16|32, asset_id, output_dir)을 화면에서 쓸 수 있게 한다. t6-progress 이벤트 구독(T4Section 의 t4-progress 패턴 복제), 결과 표시(시밀러 tile-seamless·tile-32·시트 — 명령이 serde_json::Value 로 돌려주는 필드 확인해서 표기). tile-seamless/tile-32/시트를 img 로 미리보기. **무엇을 건드리지 말 것**: lib.rs t6_generate_tileset 본체·tile.rs 파이프라인·게이트 0변경 — UI 연결만. T7Section 을 복제해도 되지만 T7 자체는 만지지 않는다. **어디서 틀리기 쉬운가**: 명령 반환 필드 이름은 Rust snake_case 그대로 온다(Tauri 인자는 camelCase, 응답 키는 그대로). tile_size 는 16|32 만 허용(서버 거절 메시지 그대로 표시). ComfyUI 미기동 시 disabled 상태 유지. 빌드 3종+vitest 물증.

## Handoff
- 2026-12-12T14:59+09:00 — QUESTION: 구현 완료(UX 묶음 2/5): T6Section 신설(App.tsx, T5-T7 사이) — 프롬프트·네거티브·타일 크기 16|32 select(서버 거절 메시지 그대로 표시 정책)·시드·에셋 ID·출력 폴더(BrowseField 연동)·t6_generate_tileset invoke·t6-progress 구독(T4Section 패턴). 결과 표시: 시트 PNG 미리보기(imageRendering pixelated)+G8 before→after verdict·wrapMismatchPx·cuts. 명령 반환 필드 실측: tileSize·seed·g8Before/After·cuts·sheetPngBase64·manifestJson — **tile-seamless/tile-32 개별 미반환 확인**(라이브 테스트 디버그 산출에만 존재 — 명령 본체 0변경 원칙으로 시트 미리보기만 제공, 개별 노출 필요 시 명령 확장은 별도 카드). 경계: lib.rs t6 본체·tile.rs·게이트 0변경. 검증: 빌드 3종+vitest EXIT=0. 묶음 보고는 최종 handoff에서 통합.
- 2026-12-12T15:05+09:00 — QUESTION: 추가 보고(방향 보정 반영): T6Section을 src/components/TilesetForm.tsx 부품 파일로 이동 — '타일 생성 폼+결과 표시' 부품으로만 컴파일 유지(카드 모양 폴리시 없음, 화면 재배치는 설계 승인 뒤 별도 발령). 명령 반환 필드 실측은 앞서 보고한 그대로(tile-seamless/tile-32 개별 미반환 — 명령 본체 0변경).

## Result
- 2026-12-12T15:12+09:00 — 리뷰어 재검증 통과(재실행 명령·EXIT 기록). 빌드 3종 2804d17 기준 직접 재실행: cargo check EXIT=0(warning 0)·cargo test 196 passed/0 failed/18 ignored EXIT=0·tsc EXIT=0·npm test 10 passed EXIT=0. T6Section(2804d17, +175행) — 타일 프롬프트·네거티브·타일 크기(16|32)·시드·에셋 ID·출력 폴더(BrowseField 재사용)+t6-progress 구독(T4Section 패턴)+결과 표시(시트 PNG 미리보기·G8 before→after verdict·wrap px·cuts). 명령 반환은 serde_json::Value 그대로 소비 — tile-seamless/tile-32 개별 미반환은 라이브 테스트 디버그 산출에만 존재(명령 본체 0변경 — git stat으로 tile.rs·게이트 0변경 확인). t6_generate_tileset 연결·t6-progress 구독 전부 실재. 부품성: TilesetForm({ reachable } props만 — 전역 상태·App 의존 없음)으로 5433752에서 부품 파일로 이동 완료. AC#1(타일셋 UI 연결) 충족 — done 종결.
