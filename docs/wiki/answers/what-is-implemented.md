---
status: active
description: "2026-12-13 기준 구현 기능 스냅숏 — 뒤단 명령 40개 중 화면 배선 30개, 기능의 됨 안 됨은 명령 존재가 아니라 화면 배선으로 판정한다"
tags: [answer, inventory, studio]
aliases: [구현 기능 목록, 기능 인벤토리, 화면 배선 대조]
created: 2026-12-13
confidence: 4
---
# 지금 구현된 기능은 무엇이고 어떻게 확인하나? (2026-12-13 기준)
뒤단 명령 수와 화면 배선을 전수 대조해 센다 — 2026-12-13 기준 명령 40개, 화면이 부르는 것 30개, 부르지 않는 것 10개. 기능의 됨·안 됨은 명령 존재가 아니라 화면 배선으로 판정한다.

## Answer
**세는 방법**
- 뒤단 명령: `src-tauri/src/lib.rs` 의 `#[tauri::command]` — `grep -c "#\[tauri::command\]" src-tauri/src/lib.rs` → 40(`generate_handler!` 등록도 40).
- 화면 배선: UI 소스(`src/` 의 .ts·.tsx, .test.* 제외) **전체를 한 번에 읽어** `invoke` 호출의 첫 인자 문자열을 명령 목록과 대조한다 — 2026-12-13 실측 배선 30·미배선 10.
- 함정 둘(둘 다 2026-12-13에 실제로 걸렸다): (1) **여러 줄 호출** — `invoke<{ dir: string; files: string[]; bytes: number }>(` 의 다음 줄에 `"save_unity_deliverable",` 이 오면 줄 단위 grep 이 놓친다(`src/studio/CharacterStudio.tsx` 916~917줄) (2) **겹친 제네릭** — `invoke<Record<string, unknown>>(` 처럼 `>` 가 닫히는 순간이 둘일 때 단순한 제네릭 패턴이 놓친다(`src/screens/Review.tsx` 549줄). 줄 단위 도구로 세지 않는다.

정정: raw Case 76 은 1차에 배선 29·미배선 11 이라 적었다가 같은 날 30·10 으로 바로잡았다 — `save_unity_deliverable` 이 여러 줄 invoke 로 배선돼 있었다. 1차의 "리터럴이 아닌 invoke 0건" 확인도 줄 단위라 여러 줄 호출 자체를 못 본 것이었다.

**화면 배선 없음(10)** — 구현됨으로 세면 안 된다: `kenney_scan`·`kenney_search`·`kenney_stats`(소재 검색은 `kenney_contact_sheet` 의 query 인자로 처리)·`matte_remove_background`·`pixel_snap_frame`·`queue_gpu_plan`·`t5_gate_get`·`t5_gate_set`·`templates_list`·`t5_generate_walksheet`(구 4walk 경로 — 폴백 존치, 프론트는 걷기 HD 본대만 안다). 이 10개가 다른 명령 안에서 간접으로 쓰이는지는 이 대조로 확인하지 않았다(미검증).

**스냅숏 — 화면과 결과 크기**

| 화면·경로 | 화면이 부르는 명령 | 결과 크기 |
|---|---|---|
| 캐릭터·방향 4장 | `t4_generate_sheet` | hassaku 1024² 로 방향별 생성, 셀 1024 의 4행 시트 1024×4096 |
| 캐릭터·걷기 | `walk_generate_hd_sheet` | 1024² 프레임 16장 → 4096² 시트 (4walk 생성은 폴백으로 존치) |
| 캐릭터·내보내기 | `export_scaled_deliverable` → `save_unity_deliverable`, `export_matte_preview` | 셀 32·64·128·256 선택 → 납품 3종 |
| 아이콘·배치 | `batch_generate_icons` | 원본 1024² 를 curated/orig/ + index.json 으로 보존, 32px 시트는 납품물 |

- 나머지 화면 배선의 결과 크기는 이 페이지에서 재지 않았다 — 아이콘·타일·텍스처·VFX 단일 생성(`comfy_generate`), 타일(`t6_generate_tileset`), 텍스처(`t7_generate_texture`), VFX(`t8_generate_vfx`), 소재(`kenney_contact_sheet`·`kenney_adopt`), 다시 그리기(`partial_regen`), 검토(`unity_generate_deliverable` 등), 큐, ComfyUI 기동·상태.
- 확인물: 완료 기록 두 장(docs/kanban/done/원본-크게-완료기록.md, docs/kanban/done/캐릭터-스튜디오-구성-완료기록.md)과 앱 캡처 docs/reference/ui-screens/. 앱 실측 — 방향 1024×4096 시트 4행 온전, 내보내기 셀 64 납품 3종(투명 배경·기사 4기 온전·유령 부재), 걷기 4096² 시트 승인·재생·정렬 확인, 아이콘 배치 3건(curated/orig/ 1024² 3파일 + index.json, 납품 시트 128×32 병존).

**주의**
- 이 페이지는 날짜가 박힌 스냅숏이다 — 코드가 바뀌면 위 명령으로 다시 센다.
- 화면의 안내 카드 설명이 실제 경로와 어긋날 수 있다: 걷기 방법 카드는 `t5_generate_walksheet`·참고용·512×512 을 안내하지만 화면은 `walk_generate_hd_sheet` 를 부른다. 카드 무결성 시험은 command 껍데가 KNOWN_COMMANDS 안에 있는지만 본다. 정정은 무소속 카드(걷기 방법 카드 설명 갱신)에 맡겼다 — 2026-12-13 기준 todo.

## Related
[[original-preservation]] · [[walk-hd-pipeline]] · [[t4-direction-hd]] · [[sheet-spec]] · [[studio-integration]] · [[unity-deliverable]] · [[generation-queue]]

## Grounding (References)
- [[2026-12-13]] — Case 76 · hash:a8d09e2
