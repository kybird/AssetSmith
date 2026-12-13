---
status: active
description: "서로 다른 검증 층은 서로 다른 결함을 잡는다 — 단위 시험·정적 격리 검증·실앱 실행은 각자 따로 통과해야 한다"
tags: [pattern, verification, workloop]
aliases: [검증 계층, 2층 검증, 정적 격리 검증과 실앱 실행]
created: 2026-12-13
confidence: 3
---
# 검증 계층 — 서로 다른 층은 서로 다른 결함을 잡는다
단위 시험·빌드, 검토자의 정적 격리 검증, 오케스트레이터의 실앱 실행은 저마다 다른 결함을 잡는다. 한 층의 통과는 다른 층의 증거가 아니며, 화면을 바꾼 카드는 세 층 모두 통과해야 done 이다.

## The Rule
| 층 | 누가 | 무엇을 돌리나 | 이 층만으로 남는 것 |
|---|---|---|---|
| ① 단위 시험·빌드 | 작업자 | cargo check·cargo test·tsc — 커밋이 추가될 때마다 새로 | 더미 생성기·합성 픽스처가 묻지 못하는 것(제출 전 경로·서버 스키마·화면) |
| ② 정적 격리 검증 | 검토자 | 별도 worktree 에서 tsc·vitest·cargo 재실행 + 뮤테이션 | 사용자 순서·런타임 상태 전이 — 앱을 띄워야 보인다 |
| ③ 실앱 실행·실측 | 오케스트레이터 | 생성→승인→다음 동작→재생→내보내기→복원→파일 없음 + 컴퓨터 사용 도구 | 도구의 측정 착시(중간 상태·축소 캡처·썸네일) |

- ①은 커밋 단위다. 후속 수정 커밋(42d02c5)이 `unity_meta.rs:523` 의 시그니처를 바꾸고 유일한 외부 호출부 `lib.rs:80` 을 갱신하지 않았다 — 앱 코드가 아닌 템플릿 파일과 모듈 내부 테스트만 통과시킨 채 커밋됐다.
- 증상: `error[E0308]: mismatched types` (종료 코드 EXIT=101) — `&req` 한 줄 수정 뒤 test 72 passed, 0 failed.
- ③은 끝까지 돌린다. 결합 카드는 ②를 통과했지만 앱에서 6건이 나왔다 — 화면을 바꾼 카드는 ③을 돌리기 전에 done 으로 가지 않는다.

## Why it works
- **②가 통과해도 ③에서만 보이는 결함 6건**(Case 65): 빈 프롬프트로 생성 허용(회색 문구는 값이 아니라 placeholder) · 방향 승인 시 걷기 기준 경로에 방향 시트(세로 32×128) 자동 채움 · 승인 순간의 뷰포트 fps·loop 가 동작 칸에 기록 · 만드는 동안 뷰포트·툴바에 진행 표시 없음 · Unity 내보내기가 PNG 한 장만 저장 · 승인본 파일이 없어도 [생성]이 잠김. 리뷰어는 앱을 띄우지 않았다.
- **①이 못 잡는 3건은 라이브+시각 검증만 잡는다**(Case 30): ckpt 존재 검사가 checkpoints/만 탐색(t4는 UNETLoader로 diffusion_models/를 봄) · ImageScaleToTotalPixels 의 `resolution_steps` 필수 입력(ComfyUI 0.24.0 스키마 확장) · CellKey source_index 가 전부 0이어서 4상태가 한 칸으로 합쳐짐. 셋째는 EXIT=0이었고 시트의 셀별 알파 측정(front 1024/1024 불투명, left/right/back 0/1024 공백)에서 발견됐다 — 유닛 테스트는 더미 생성기라 제출 전 검증 경로를 못 감는다.
- **라이브가 잡은 파이프라인 결함 3건**(Case 32): 가이드를 raw RGBA로 전송해 LoadImage가 거부 · `fit_cell` OOB(unity_meta — 등록 프레임 12×8을 32 셀에 넣을 때 폭발) · 실험 픽스처의 X축 행 오프셋.
- **빌드 3종은 화면을 묻지 않는다**(Case 59·60): tsc·vitest·cargo test 전부 통과 상태에서 `import "./App.css";` 한 줄이 빠져 무스타일로 렌더(그 뒤 5개 커밋 동안 아무도 앱을 띄우지 않음) · CSS 변수를 읽기만 하고 설정하는 코드가 없어 좌·우 패널 폭이 260/340 으로 고정(vitest node 환경에는 DOM 이 없다).
- **검증 도구도 입력 전제를 가진다**(Case 88): 알파 마스크(α≥128) 기반 gait 판정을 불투명 HD 프레임에 그대로 쓰니 4행 전부 같은 값이 나왔다 — 마스크 원천만 바꾸고 판정식은 재사용했다.
- 증상: `presence 0·max_pair 0·experimental`
- **근거 식별자는 실존을 역검증한다**(Case 89): raw 의 `hash:` 토큰 47종을 `git cat-file -e` 로 검사해 7종이 실패했다(Case 45~51). lint 는 위키의 `hash:` 가 raw 에 있는지만 보고 git 실존은 보지 않는다. 첫 검사 식도 `hash:` 뒤 공백을 놓쳐 40건만 검사하고 끝날 뻔했다 — 검증 식에 실패 예시를 넣어 식 자체를 먼저 시험한다.
- **③의 실측에는 착시가 있다**(Case 68·71): 요소 목록을 한 번 읽는 데 0.4~0.5초 걸려 중간 상태가 끝으로 읽혔다(4.5초 뒤 최종 상태를 읽으니 정상). `getScreenshot()` 은 2254×1457 창을 1280 폭으로 축소해 글자가 두 겹으로 보였고 원본 해상도 캡처로 결함이 아님을 확인했다 — 존재하지 않는 결함을 카드로 만들 뻔했다.

## Trade-offs
- ③은 비용이 크다 — 결합 카드는 방향 4컷 만들기에 약 6분 걸렸다(Case 65). 작업자·리뷰어는 앱을 띄우지 않는 규칙 아래 있고 앱을 띄울 수 있는 건 오케스트레이터다.
- ③에서 좁은 손잡이(6px)는 좌표로 맞히기 어렵다 — 브라우저에서 DOM 사각형으로 손잡이 위치를 읽고 그 좌표로 드래그한다(Case 60: 좌측 260→360, 우측 340→460, 하단 180→120).
- 글자 렌더링 의심은 원본 해상도 캡처로만 판정한다. 실제 결함(진행 표시 누락·파일 없음)은 축소 캡처로도 보인다(Case 71).

## Anti-Pattern
- `EXIT=0` 을 성공으로 보고 시트를 눈으로 보기 전에 완성으로 처리하기(Case 30).
- 빌드 통과로 화면 완성을 주장하기, 확인하지 않은 항목을 확인됨으로 보고하기(Case 59·60).
- handoff 의 캡처 필요 목록을 확인 없이 done 으로 넘기기(Case 65).
- 중간 상태를 결함으로 보고하기·썸네일로 품질 판정하기(Case 68), 축소 캡처의 글자 품질으로 렌더링 결함을 판정하기(Case 71).
- lint 통과를 근거의 진실로 착각하기(Case 89) → [[fabricated-grounding-hash]].

## Related
[[visual-regression]] · [[computer-use]] · [[workloop]] · [[studio-integration]] · [[unity-importer-api]] · [[bash-pipestatus]] · [[piped-exit-code-as-success]] · [[fabricated-grounding-hash]] · [[wiki-compile-contract]]

## Grounding (References)
- [[2026-12-11]] — Case 26, 30, 32 · hash:42d02c5, hash:9b71fa4, hash:62e102a, hash:bdb73d7
- [[2026-12-12]] — Case 59, 60, 65, 68, 71 · hash:dd0da71, hash:3ee8a4c, hash:0a6826a, hash:34c6ebd, hash:ed42e04, hash:f69d006, hash:8e151a6
- [[2026-12-13]] — Case 88, 89 · hash:a8d09e2
