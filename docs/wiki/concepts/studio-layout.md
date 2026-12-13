---
status: active
description: "스튜디오 네 영역 구성과 패널 폭·프로젝트 데이터의 저장·복원 계약"
tags: [concept, studio, layout, unity]
aliases: [스튜디오 레이아웃, 스튜디오 네 영역, 패널 리사이즈]
created: 2026-12-13
confidence: 3
---
# 스튜디오 레이아웃 — 네 영역과 저장·복원 (studio-layout)

앱 화면은 유니티식으로 툴바와 네 영역(왼쪽 트리·방법 / 가운데 뷰포트 / 오른쪽 인스펙터 / 하단 탭)으로 세워졌다. 패널 폭은 `studio.layout`(localStorage)에 저장되고 재시작 뒤 복원되며, 캐릭터·동작 상태는 studio.project 버전 1에 저장된다.

## First Principles
- 패널 크기는 상태가 원천이다. 화면은 상태를 DOM 에 넘긴 결과이고, localStorage 는 재시작 뒤를 위한 저장소다.
- 미리보기(뷰포트 속도·반복)와 자산 속성(동작 칸의 fps·loop)은 분리된다 — 검토용 조작으로 결과물이 바뀌지 않게.
- 승인된 동작에는 되돌림 금지 가드가 있고, 깨진 JSON·모르는 버전은 빈 상태로 안전 복구, 승인본 파일이 사라지면 '파일 없음' 표시다.

## Details

### 네 영역 (완료 기록)
- 툴바 / 왼쪽 프로젝트 트리·방법 / 가운데 뷰포트 / 오른쪽 인스펙터 / 하단 타임라인·콘솔·내보내기. 패널 드래그 리사이즈·공통 스타일 포함.
- 재생 부품: 시트에서 프레임 자르기(frameRect, 걷기 4×4·방향 4×1·셀 32), 뷰포트 픽셀 정확 렌더(imageSmoothing 꺼짐 + pixelated), 타임라인 클릭·드래그 스크러빙(재생과 싸우지 않게 재생을 잠시 멈춤).
- 아이콘·타일·텍스처·VFX·소재도 같은 뼈대에 결합됐다(App.tsx 116줄). invoke 인자는 옛 화면과 바이트 동일.

### 패널 폭 (Case 60)
- 증상: `앱을 띄워 패널 경계를 드래그해도 좌·우 폭이 변하지 않았다.`
- 뿌리: `.studio-left` 는 `width: var(--studio-left, 260px)` 를 읽기만 했고 변수를 설정하는 코드가 없어 좌·우 폭이 260/340 으로 고정됐다. 드래그는 상태와 localStorage 만 바꿨다.
- 수정: 두 aside 에 `style={{ width: layout.left }}` / `{ width: layout.right }}` 바인딩, `layout.ts` 의 순수 함수 `panelSizes`, `src/studio/layout.test.ts` 6건.

| 동작 | 전 | 후 |
|---|---|---|
| 좌측 패널 드래그 | 260 | 360 (+100, 끈 만큼) |
| 우측 인스펙터 | 340 | 460 |
| 하단 경계를 +60 내림 | 하단 패널 180 | 120 (중앙이 커지는 올바른 동작) |

- 저장값: localStorage `studio.layout` = `{"left":360,"right":460,"bottom":120}`. 페이지를 다시 읽으면 같은 값 복원.
- 관찰: 창 기본 크기 1100×750(`src-tauri/tauri.conf.json`)에서 좌 260·우 340 을 빼면 중앙이 약 480px — 4영역에는 좁다(Case 60: 결합 카드에서 창 크기·중앙 구성 변경).

### 프로젝트 데이터 (완료 기록)
- 캐릭터·동작 상태 저장(studio.project 버전 1).
- 보조 근거: docs/kanban/done/캐릭터-스튜디오-구성-완료기록.md (네 영역·재생 부품·프로젝트 데이터 항목).
- 승인된 동작은 되돌림 금지 가드. 깨진 JSON·모르는 버전은 빈 상태로 안전 복구. 승인본 파일이 사라지면 '파일 없음' 표시.

### 승인 속도 (Case 65 → 67)
- 결함: 승인 순간의 뷰포트 재생 상태(fps·loop)가 동작 칸에 기록됐다 — 검토용으로 2 fps·한 번으로 낮춘 뒤 승인하면 그 값이 Unity 내보내기에 들어갔다.
- 결정(Case 67): 승인할 때 동작 칸에 기록되는 fps·loop 은 칸에 이미 든 값(기본 8·반복). 뷰포트의 속도·반복은 미리보기 전용이고, 동작 속도는 인스펙터 내보내기 섹션에서 고친다.
- 계약 `approveClip(characterId, clipId, approvedPath, sheet, fps, loop)` 이 playback 상태를 그대로 넘기게 했다. 입력란 하나가 늘어나는 대신 검토용 조작으로 클립 속도가 바뀌지 않는다. Reversibility: High.
- 정정: 승인 시점의 뷰포트 재생 값을 그대로 기록하던 동작은 위 결정으로 교체됐다.

### 승인본이 사라진 동작 (Case 65)
- 승인본 파일이 없어도 [생성]이 잠긴다 — 결과 섹션은 다른 말을 한다. 수정 내역은 배정 Case 에 없다(미검증).
- 증상: `승인본 파일이 없다 — 다시 만들거나 버린다.`

## Related
- [[ui-shell]] — 뼈대의 import·CSS 변수 계약
- [[studio-integration]] — 흐름과 결함 6건
- [[sheet-spec]] — 걷기·방향 시트 규격
- [[visual-regression]] — 화면 확인

## Grounding (References)
- [[2026-12-12]] — Case 60, 65, 67 · hash:3ee8a4c, hash:0a6826a, hash:34c6ebd, hash:ed42e04
