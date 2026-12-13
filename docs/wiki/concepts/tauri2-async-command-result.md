---
status: active
description: "Tauri 2 명령 계약 — async 커맨드는 Result 반환 강제, AppHandle은 Wry 별칭이라 테스트는 Runtime 일반화, 인자 이름 자동 변환"
tags: [concept, tauri, rust]
aliases: [tauri-async-command-bare-return, AsyncCommandMustReturnResult]
created: 2026-12-13
confidence: 3
---

# Tauri 2 async 명령·Result·AppHandle

Tauri 2(2.13.0, rustc 1.97.1 edition 2024)에서 async 커맨드는 Result 반환이 강제되고, `tauri::AppHandle`은 제네릭이 아니라 `AppHandle<Wry>` 타입 별칭이다. invoke 인자 이름은 프론트 camelCase와 뒷단 snake_case가 달라도 자동 변환된다.

## First Principles

- async 커맨드는 에러를 IPC 거부(resolve vs reject)로 전달할 수 없으면 빌린 `State<'_>`를 'static 퓨처에 담을 방법이 없다 — 매크로가 Result를 강제한다.
- 시그니처에 기본 타입 매개변수가 찍힌 별칭을 쓰면 런타임 불가지론이 닫힌다.
- 실패 사유는 콘솔 탭이 아니라 단추 옆에 보인다.

## Details

**async 커맨드와 Result (Case 2)**
- 증상: `&ComfyStatus` 에서 `&dyn _::AsyncCommandMustReturnResult` 로의 캐스트에 필요 — `F: Future<Output = T> + Send + 'static,`의 requirement that the value outlives `'static`.
- 원인: comfy_status만 async인데 값을 직접 반환했다.
- 수정: `async fn comfy_status(state: tauri::State<'_, ComfyManager>) -> Result<ComfyStatus, String>` — JS invoke는 자동 언랩, 프론트 타입은 변경 불필요.
- 혼동 포인트: sync 커맨드(fn)는 그대로 값 반환 가능하다.

**AppHandle 별칭과 Runtime 일반화 (Case 28)**
- 증상: `error[E0308]: mismatched types ... expected struct AppHandle<tauri_runtime_wry::Wry<EventLoopMessage>> found struct AppHandle<MockRuntime>` — `cargo test batch`.
- 원인: `tauri::test::mock_app()`의 핸들은 `AppHandle<MockRuntime>`이라 시그니처의 `AppHandle`에 못 들어간다.
- 수정: dev-dependencies `tauri = { features = ["test"] }`(테스트 빌드에만 feature 통합 — 릴리스 빌드 불변) + generate/stream_until_done/emit만 `<R: tauri::Runtime>`으로 일반화. 명령 계층은 별칭 그대로(Wry 추론)라 호출부 변경 0.
- 결과: 라이브 테스트는 `Rc<ComfyManager>`+mock_app으로 통과 경로 확보(ignored — `cargo test live_batch_three_icons -- --ignored`).
- 덤: `gen`은 Rust 2024 에디션 예약어 — 변수명 `generated`로.

**invoke 인자와 실패 표시 (Case 69)**
- Tauri 프론트 인자(camelCase)와 뒷단(snake_case) 이름이 달라도 invoke 는 자동 변환된다.
- 증상: `Unity 내보내기 실패: 출력 폴더는 절대 경로여야 한다 — 'assets\out' 는 상대 경로다 (loud reject)` 가 콘솔 탭에만 남아 단추를 눌러도 아무 일도 없어 보였다.
- 수정: 뒷단 거절(상대 경로 loud reject) + 시험, 결과를 단추 옆 한 줄(`exportFailedNote`/`exportSavedNote`)로도 표시. `Error` 객체를 글로 바꿀 때 붙는 `Error: ` 접두는 시험이 잡아 걷어냈다.
- 교훈: 성공하면 안 되는 입력의 빨강 확인은 부작용을 남길 수 있다 — 상대 경로 시험이 `src-tauri/assets/out/x/curated/{manifest.json,sheet.png,sheet.png.meta}`를 소스 트리에 실제로 썼다.
- 근거 등급: Case 69에는 Confidence 줄이 없어 페이지 confidence는 3.

## Related

- [[studio-integration]] — 이 커맨드 계약을 호출하는 스튜디오 화면
- [[assetsmith-m1]] — 이 계약으로 노출된 M1 커맨드(comfy_status)
- [[verification-layers]] — 빨강 확인의 부작용까지 보는 검증
- [[recovery-policy]] — 뒷단 loud reject를 앞단에 보이는 사례

## Grounding (References)

- [[2026-12-10]] — Case 2
- [[2026-12-11]] — Case 28 · hash:ea23463
- [[2026-12-12]] — Case 69 · hash:f69d006, hash:8e151a6
