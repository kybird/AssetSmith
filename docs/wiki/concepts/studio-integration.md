---
status: active
description: "유니티식 캐릭터 스튜디오의 결합 계약과, 정적 격리 검증을 통과한 뒤 앱을 돌려야 드러난 결함 6건"
tags: [concept, studio, unity, verification]
aliases: [캐릭터 스튜디오 결합, 스튜디오 결합 카드, studio integration]
created: 2026-12-13
confidence: 3
---
# 캐릭터 스튜디오 결합 (studio-integration)

캐릭터 스튜디오는 트리 선택 → 만들기 → 후보 → 승인 → 트리 ✓ 흐름으로 동작을 만들고 승인한다. 결합 카드는 리뷰어의 정적 격리 검증(tsc·vitest 133개·뮤테이션·invoke 전수 대조)을 통과했지만, 오케스트레이터가 앱을 끝까지 돌리자 결함 6건이 드러났다.

## First Principles
- 사용자 순서("추가 → 생성")와 런타임 상태 전이는 실행해야 드러난다. 코드 읽기·시험·계약 대조는 다른 종류의 결함을 잡는다 — 둘 다 통과해야 done.
- 화면을 바꾼 카드는 오케스트레이터가 끝까지(생성→승인→다음 동작→재생→내보내기→복원→파일 없음) 돌리기 전에는 done 으로 가지 않는다.
- 미리보기 상태(뷰포트 fps·loop)와 자산 속성(동작 칸 값)은 별개다.
- 사람이 보는 문자열은 표시 직전 단계에서만 사람 말로 바꾼다. 뒤단 계약(invoke 인자·템플릿 id·카탈로그 command·와이어 status 값)은 그대로 둔다.

## Details

### 앱을 돌려야 보인 결함 6건 (Case 65)
1. **빈 프롬프트 생성 허용** — 프롬프트 없이 [생성]을 누르면 그림이 나왔다. 인스펙터에 회색으로 보이던 `a chibi knight in silver armor…` 는 값이 아니라 placeholder 였다(요소 값 빈 문자열).
   - 증상: `"6:CLIPTextEncode": ""`
   - 최종 계약(완료 기록): 빈 프롬프트는 [생성] 차단.
2. **방향 승인이 걷기 기준을 오염** — 방향을 승인하자 걷기의 기준 경로에 방향 시트(세로 32×128)가 자동으로 들어갔다. 리뷰어가 코드에서 짚어 판단 요청으로 올렸고 앱에서 그대로 재현됐다.
   - 증상: `D:\Project\AssetSmith\src-tauri\작업\character_directions\방향-1797068322390.png`
   - 최종 계약(완료 기록): 걷기·방향 기준은 항상 기본 승인본.
3. **승인 순간의 재생 상태가 클립 속성으로 박힘** — 검토용으로 2 fps·한 번으로 낮춘 뒤 승인하면 그 값이 Unity 내보내기에 들어갔다(아래 Case 67 결정).
4. **제작 중 진행 표시 부재** — 방향 4컷(이번엔 약 6분) 동안 뷰포트와 툴바에는 아래 두 문구만 보였다. 진행 막대는 인스펙터의 [생성] 단추 아래(화면을 내려야 보임)에만 있다.
   - 증상: `시트 이미지가 없다 — 오른쪽에서 만들기를 누르세요.`
   - 증상: `큐 ▸ 대기 0 · 실행 0`
5. **내보내기 PNG 한 장** — 그 폴더에는 PNG 3장만 있고 `.meta`·`manifest.json` 은 디스크에 없다(Case 66).
   - 증상: `D:\Project\AssetSmith\src-tauri\작업\character_walk\Unity_시트-1797069010592.png`
6. **승인본 없어도 [생성] 잠김** — 결과 섹션은 파일이 없다고 말하는데 [생성]은 승인본이 있다고 잠근다. 수정 내역은 배정 Case 에 없다(미검증).
   - 증상: `승인된 동작이다 — 다시 만들려면 먼저 버리기로 비운다.`
   - 증상: `승인본 파일이 없다 — 다시 만들거나 버린다.`

잘 동작한 것(Case 65): 승인 후 다음 동작 이동·기본→방향 기준 자동 채움·재생(반복·한 번·왕복)·속도(1 fps 실측 1.03)·확대·행 전환·스크러빙·새로고침 복원·'파일 없음' 표시.

### 내보내기 갭의 뿌리 (Case 66)
- `unity_generate_deliverable` 은 `sheet_png_base64`·`sheet_meta_yaml`·`manifest_json`·`g7`·`layout` 을 돌려주는데 exportUnity 는 첫 값만 `save_result` 로 저장하고 `manifest_json` 은 콘솔 상세 기록에만 넣었다.
- 납품 3종을 디스크에 쓰는 경로는 `output_dir` 을 받는 일괄·t4·t5 실행에만 있다(lib.rs:345–351). 스튜디오는 생성을 `outputDir: null` 로 부르고, 승인 뒤 조립 결과를 받아 쓸 명령이 없었다.
- 설계 §2 의 "백엔드 변경 0 — 기존 명령으로 충분"은 실행 없이 세운 가정이었다. 작업자는 판단 요청(output_dir 인자 없음)을 올린 뒤 "실제 기록 위치 안내 + 폴더 열기"로 우회했는데 그 위치는 시트 PNG 의 폴더였다.
- 수정: 새 명령 `save_unity_deliverable`(기존 `unity_meta::write_deliverable` 재사용 → `<base>/curated/sheet.png`·`sheet.png.meta`·`manifest.json`), 인스펙터 내보내기 섹션에 출력 폴더 입력(`BrowseField`), 내보내기 탭은 묶음 폴더를 보인다. 설계 §2 에 예외 하나를 명시.

### 미리보기 상태와 자산 속성 분리 (Case 67)
- 결정: 승인할 때 동작 칸에 기록되는 fps·loop 은 칸에 이미 든 값(기본 8·반복). 뷰포트의 속도·반복은 미리보기 전용이고, 동작 속도는 인스펙터 내보내기 섹션에서 고친다.
- 계약 `approveClip(characterId, clipId, approvedPath, sheet, fps, loop)` 이 playback 상태를 그대로 넘기게 했다. 입력란 하나가 늘어나는 대신 검토용 조작으로 클립 속도가 바뀌지 않는다.
- 기각: 결합 유지 + 단추 도움말(도움말로 못 막는 함정), 승인 순간 규격 확인 대화상자(승인마다 단계가 늘고 되돌림 금지 계약과 엇갈림).
- 정정: 승인 시점의 뷰포트 재생 값을 그대로 기록하던 동작은 위 결정으로 교체됐다.

### 표시 직전 변환 (Case 72a)
- 진행 이벤트(t4-progress·t6-progress·comfy-progress)의 원문은 순수 함수(t4ProgressText·t6ProgressHuman·progressLabel)에서 사람 말로 바꿔 화면에 놓는다. 원문이 필요한 곳(실패 이유)은 콘솔 [자세히]에만 남긴다.
- 콘솔 기록은 컨테이너 useState 가 아니라 앱 수준 zustand 스토어(src/state/consoleStore.ts)다 — 캐릭터·종류 화면이 같은 목록에 쓰고 화면 전환에 지워지지 않는다. directBusy 카운터로 툴바가 큐 밖 직접 생성 중임을 "만드는 중…"으로 보인다.
- 죽은 CSS 는 클래스 이름 grep 한 번으로 판정하지 않는다 — 접두 오탐(panel-tab-active ⊃ tab-active)·미사용 오탐(method-2·resizer-x 는 템플릿 리터럴 동적 클래스)이 둘 다 난다. 후보는 개별 정밀 grep 으로 확증한 것만 지웠다.
- 거부안: 이벤트 원문을 그대로 보이고 용어 사전만 CSS/마스킹 — 근원이 여러 백엔드 이벤트라 빠짐이 생긴다.
- 검증: `npx tsc --noEmit` 통과, `npx vitest run` 200/200 통과(신규 6단언: t4ProgressText 3·exportSummary 방향 문구 1·t6ProgressHuman 2).

### 왜 정적 검증은 통과했나 (Case 65·68)
- 작업자·리뷰어 모두 앱을 띄우지 말라는 규칙 아래 있었고, 앱을 띄울 수 있는 오케스트레이터의 실앱 실행은 "캡처 목록"으로만 문서에 있었다. 재작업은 `llm-wiki resume "<카드>" --note "$N"` 로 카드를 todo 로 되돌리고 재작업 6건(무엇을 할 것 / 무엇을 건드리지 말 것 / 어디서 틀리기 쉬운가)을 단 뒤 새 작업자를 투입했다. 보조 근거: docs/kanban/done/캐릭터-스튜디오-구성-완료기록.md (흐름·결함 6건 요약·최종 계약).
- 복원 검증 수단: `pressKey("F5")` 로 웹뷰를 새로고침하면 localStorage 상태(트리 ✓·승인 3/3·선택 동작·프롬프트)가 복원된다.

## Related
- 화면·검증: [[ui-shell]], [[studio-layout]], [[sheet-spec]], [[verification-layers]], [[visual-regression]], [[computer-use]]
- 운용·납품: [[workloop]], [[unity-deliverable]], [[tauri2-async-command-result]](화면이 부르는 명령의 반환·인자 이름 계약)

## Grounding (References)
- [[2026-12-12]] — Case 65, 66, 67, 68, 72a · hash:34c6ebd, hash:ed42e04, hash:e70989a
