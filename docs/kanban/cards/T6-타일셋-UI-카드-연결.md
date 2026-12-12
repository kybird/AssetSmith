---
title: T6 타일셋 UI 카드 연결
status: doing
ordinal: 52000
created: 2026-12-12
milestone: 무소속
claimed_by: worker
claimed_at: 2026-12-12T14:57+09:00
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

## Result
