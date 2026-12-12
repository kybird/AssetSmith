---
title: 아이콘 배치 — assetId 누락으로 Tauri 거절
status: done
ordinal: 85000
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
- 2026-12-12T21:45+09:00 — 무엇을 할 것 — 아이콘 목록 배치 실행이 Tauri 거절로 항상 실패한다. 프론트(src/studio/kinds/KindInspector.tsx:275)가 `assetId: null`을 보내는데 백엔드 명령은 `asset_id: String`(필수, src-tauri/src/lib.rs:259)이라 "invalid args `assetId` for command `batch_generate_icons`"로 거절된다. 프론트에서 사람이 읽을 이름을 보내게 고친다(예: 첫 항목 이름 기반 — 백엔드에 label 살균이 있다). 백엔드 시그니처는 건드리지 않는다(런 기록·시트 이름의 계약).
무엇을 건드리지 말 것 — batch.rs의 배치 드라이버·시트 조립 계약, 단일 아이콘 경로(정상 동작 확인됨), 목록 파싱 규칙(name|prompt, 한 줄 하나).
어디서 틀리기 쉬운가 — 이 결함은 패널화 이전 src/screens/Icons.tsx 때부터 있었다(옛 화면도 null을 보냄 — M3 배치는 러스트 테스트로만 돌아 UI 미검증). 고친 뒤 실앱에서 배치 3건 실생성으로 진행 [n/m]·완료 보고까지 확인할 것(오케스트레이터 몫). vitest 문자열 단언 건드림 없음.

## Handoff

## Result
- 2026-12-12T21:47+09:00 — 오케스트레이터 직접 수정·검증. 프론트 1곳(KindInspector.tsx assetId: null → items[0]?.name || "아이콘 배치"). 검증: npx tsc --noEmit 통과 + 실앱 배치 3건 실생성 성공("red potion 세트 · 성공 3/3 · 셀 32px", 시트 3칸 — docs/reference/ui-screens/05-아이콘-배치-완료.png). 결함 근원 기록: 패널화 이전 src/screens/Icons.tsx 때부터 null이었고 UI 실동은 이번이 처음.
