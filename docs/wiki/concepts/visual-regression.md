---
status: active
description: "화면을 바꾼 뒤에는 앱을 띄워 캡처하고 실제 입력으로 측정한다 — 빌드 통과는 화면이 제대로 보인다는 증거가 아니다"
tags: [concept, ui, verification]
aliases: [화면 회귀, 화면 캡처, 앱 띄워 확인, visual regression]
created: 2026-12-13
confidence: 3
---

# 화면 회귀 확인 (visual regression)

화면 구조를 바꾼 커밋 뒤에는 앱을 직접 띄워 캡처하고 실제 입력(드래그·클릭)으로 반영 결과를 잰다. 도구 빌드 통과는 화면이 제대로 보인다는 증거가 아니다.

## First Principles

- 도구 빌드 3종(tsc·vitest·cargo test)은 "스타일시트가 걸려 있는가", "상태가 화면 폭에 반영되는가"를 묻지 않는다 — vitest는 node 환경이라 DOM이 없다.
- 화면 결함은 화면을 본 사람만 본다 — 코드 대조와 빌드 재실행만으로는 안 보인다.
- 측정 도구도 왜곡한다 — 축소 캡처가 가짜 결함을 만들고, 느린 샘플링이 가짜 정상·가짜 정지를 만든다.

## Details

**사고 1 — 부작용 import 누락(Case 59)**
- 화면 뼈대를 새로 쓰며 `import "./App.css";` 한 줄이 빠졌다 — `git show dd0da71:src/App.tsx` 에서 App.css 등장 0회(5433752 시점에는 1회). 그 뒤 5개 커밋 동안 아무도 앱을 띄워 보지 않았고 도구 빌드 3종은 전부 통과 상태였다.
- 증상: `메뉴가 상단의 작은 기본 단추 행이고 입력 항목이 한 줄로 겹쳤다.`
- 수정: import 복원 + `src/appCss.test.ts` — App.tsx를 `?raw`로 읽어 import 문을 단언(30 passed).

**사고 2 — 상태를 DOM에 넘기는 바인딩 누락(Case 60)**
- `.studio-left` 는 `width: var(--studio-left, 260px)` 인데 그 변수를 설정하는 코드가 저장소에 없었다(`grep -rn -- "--studio-left\|--studio-right\|setProperty" src/` 결과 var()를 읽는 2곳뿐). 드래그는 상태·localStorage만 바꾸고 화면은 260/340 고정.
- 실측 방법: 6px 손잡이는 좌표로 맞히기 어렵다(드래그가 글자 선택으로 새어나감) — 같은 화면을 브라우저(`http://localhost:1420/`)로 열어 DOM 사각형으로 손잡이 위치를 읽고 그 좌표로 드래그했다.
- 결과: 좌측 260→360, 우측 인스펙터 340→460, 하단 경계를 +60 내리면 하단 패널 180→120, localStorage `studio.layout` = `{"left":360,"right":460,"bottom":120}`, 페이지를 다시 읽으면 같은 값 복원.
- 수정: 두 aside에 `style={{ width: layout.left }}` / `{ width: layout.right }}` 바인딩 + 순수 함수 `panelSizes` + `src/studio/layout.test.ts` 6건.
- 관찰: 창 기본 크기 1100×750에서 좌 260·우 340을 빼면 중앙이 약 480px — 4영역에는 좁다.

**측정 왜곡 — 축소 캡처의 글자 뫼도(Case 71)**
- 컴퓨터 사용 도구의 `getScreenshot()` 은 창(2254×1457 물리 px)을 1280 폭으로 축소해 돌려준다. 그 결과 안내 문구 `승인된 동작이다 — 다시 만들려면 먼저 버리기로 비운다.` 의 "만들려면"·"버리기"만 두 겹으로 진하게 보였다(두 번 재현, CSS에는 원인 없음). 원본 해상도로 찍으니 한 번만 또렷했다 — 글자 겹침 결함이 아니라 축소 뫼도.
- 원본 캡처법: PowerShell에서 `SetProcessDPIAware()` 뒤 `System.Drawing` 의 `Graphics.CopyFromScreen` 으로 창 bounds만큼 찍고(창을 건드리지 않음), 관심 영역을 잘라 2배 확대해 본다. 스크립트는 저장소 밖 임시 폴더에 둔다.
- 존재하지 않는 결함을 카드로 만들 뻔했다. 실제 결함(진행 표시 누락·파일 없음)은 축소 캡처로도 보이므로 흐름은 유지하되, 글자 렌더링이 의심되면 원본 캡처로 확인한다.

**함께 두는 안티패턴**
- "빌드 통과"로 화면 완성을 주장하는 것.
- 확인하지 않은 항목을 "유지 확인"으로 보고하는 것(Case 60 — 클릭 처리 없는 `<span>`을 "설정 이동 유지 확인"이라고 보고).
- 축소 캡처의 글자 품질으로 렌더링 결함을 판정하는 것.

## Related

- [[verification-layers]] — 정적 검증과 실앱 실행은 서로 다른 결함을 잡는다
- [[computer-use]] — 앱을 돌리는 레시피와 측정 착시
- [[ui-shell]] — 두 사고가 난 화면 뼈대의 계약
- [[studio-layout]] — 패널 폭 상태의 저장·복원
- [[studio-integration]] — 결합 카드가 앱에서 드러낸 결함 6건
- [[design-doc-drift]] — 실행 없이 세운 "기존 명령으로 충분" 가정

## Grounding (References)

- [[2026-12-12]] — Case 59 · hash:dd0da71
- [[2026-12-12]] — Case 60 · hash:3ee8a4c, hash:0a6826a
- [[2026-12-12]] — Case 71 · hash:f69d006
