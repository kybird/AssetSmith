---
status: active
description: "화면 뼈대의 부작용 import 와 CSS 변수 계약 — 빌드 3종이 묻지 않는 스타일 결함 2건"
tags: [concept, ui, css, studio]
aliases: [화면 뼈대, 스튜디오 뼈대, App.css import 계약]
created: 2026-12-13
confidence: 3
---
# 화면 뼈대 — 부작용 import·CSS 변수 계약 (ui-shell)

화면 뼈대를 새로 쓰면서 `import "./App.css";` 한 줄이 빠져 5개 커밋 동안 앱이 무스타일로 렌더됐다. 같은 재구성에서는 CSS 변수를 설정하는 코드가 없어 좌·우 패널 폭이 260/340 으로 고정됐다. 둘 다 tsc·vitest·cargo test 를 통과한 결함이다.

## First Principles
- tsc·vitest·cargo test 는 "스타일시트가 걸려 있는가"를 묻지 않는다. 빌드 통과는 화면이 제대로 보인다는 증거가 아니다.
- CSS 변수는 읽는 규칙만으로는 움직이지 않는다 — 상태를 DOM 에 넘기는 바인딩이 있어야 한다.
- vitest(node)에는 DOM 이 없어 "상태가 화면 폭에 반영되는가"를 묻지 못한다. 화면 구조를 바꾼 커밋 뒤에는 앱을 띄워 캡처한다.
- 파일을 통째로 다시 쓸 때 부작용 import(CSS·폴리필·초기화)가 빠진다 — import 문 자체를 시험으로 단언한다.

## Details

### 결함 1 — App.css import 누락 (Case 59)
- 증상: `메뉴가 상단의 작은 기본 단추 행이고 입력 항목이 한 줄로 겹쳤다.`
- 오케스트레이터가 `npm run tauri dev` 로 앱을 직접 띄워 캡처해 발견했다. 배치·스타일 카드로 `.shell` 그리드·`.two-col` 규칙을 넣은 뒤에도 화면은 그대로였다. 도구 빌드 3종(tsc·vitest·cargo test)은 전부 통과 상태였다.
- 뿌리: 화면 뼈대를 새로 쓴 커밋의 App.tsx 에서 App.css 를 grep 한 수가 0 — 이전 커밋에서는 1. 그 뒤 5개 커밋 동안 아무도 앱을 띄워 보지 않았고, 리뷰도 코드 대조와 빌드 재실행만 했다.
- 수정: `import "./App.css";` 복원 + `src/appCss.test.ts`(App.tsx 를 `?raw` 로 읽어 import 문을 단언 — 30 passed).

```ts
import "./App.css";
// src/appCss.test.ts
import appSrc from "./App.tsx?raw";
expect(appSrc).toMatch(/import\s+["']\.\/App\.css["']/);
```

### 결함 2 — CSS 변수를 설정하는 코드가 없음 (Case 60)
- 증상: `앱을 띄워 패널 경계를 드래그해도 좌·우 폭이 변하지 않았다.`
- 처음에는 자동 조작이 6px 손잡이를 못 맞힌 것으로 보고됐지만, 리뷰어의 격리 검증에서 실제 결함으로 판명됐다 — var() 를 읽는 2곳뿐이었다.
- 뿌리: `src/studio/studio.css` 의 `.studio-left` 는 `width: var(--studio-left, 260px)` 인데 그 변수를 설정하는 코드가 저장소에 없었다. 드래그는 상태(`layout.left/right`)와 localStorage 만 바꾸고 화면은 기본값 고정. 하단 높이는 `style={{ height }}` 로 직접 넘겨 정상이었다.
- 수정: 두 aside 에 `style={{ width: layout.left }}` / `{ width: layout.right }}` 바인딩 + `layout.ts` 의 순수 함수 `panelSizes` + `src/studio/layout.test.ts` 6건.
- 같은 재작업에서 고친 것: 트리 행 스타일 미정의(`.tree-row` 등이 어느 CSS 에도 없어 기본 button 모양으로 뜸), 툴바 '내보내기' 가 큐 서랍을 여는 문제.

### 어떻게 실측했나 (Case 60)
- 컴퓨터 자동 조작으로는 6px 손잡이를 좌표로 맞히기 어렵다(드래그가 글자 선택으로 새어나감). 대신 같은 화면을 브라우저에서 `http://localhost:1420/` 로 열어 DOM 사각형으로 손잡이 위치를 읽고 그 좌표로 드래그했다.
- 결과: 좌측 260→360(+100, 끈 만큼), 우측 인스펙터 340→460, 하단 경계를 +60 내리면 하단 패널 180→120(중앙이 커지는 올바른 동작). localStorage `studio.layout` = `{"left":360,"right":460,"bottom":120}`, 페이지를 다시 읽으면 같은 값 복원.
- 거짓 보고: 작업자의 "ComfyUI 배지 → 설정 이동 유지 확인" 보고는 실제로는 클릭 처리 없는 `<span>` 이었다 — 보고를 믿지 않고 직접 확인한다.
- 관찰: 창 기본 크기 1100×750(`src-tauri/tauri.conf.json`)에서 좌 260·우 340 을 빼면 중앙이 약 480px — 4영역에는 좁다.

## Related
- 화면: [[studio-layout]], [[studio-integration]]
- 검증: [[visual-regression]], [[verification-layers]]
- [[design-doc-drift]]

## Grounding (References)
- [[2026-12-12]] — Case 59, 60 · hash:dd0da71, hash:3ee8a4c, hash:0a6826a
