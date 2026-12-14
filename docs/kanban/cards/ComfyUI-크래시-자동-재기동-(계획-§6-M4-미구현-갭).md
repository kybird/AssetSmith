---
title: ComfyUI 크래시 자동 재기동 (계획 §6 M4 미구현 갭)
status: review
ordinal: 45000
created: 2026-12-12
milestone: 무소속
---

## Goal
<!-- kanban:goal:begin -->
ComfyUI 프로세스가 죽었을 때 앱이 자동으로 다시 띄우고 멈춘 작업을 이어간다
<!-- kanban:goal:end -->

## Acceptance Criteria
<!-- kanban:ac:begin -->
- [ ] #1 #1 서버 사망을 감지하면 자동 재기동 후 대기 중 작업이 이어진다(라이브 1회 실증: taskkill→복구)
<!-- kanban:ac:end -->

## Plan

## Notes
- 2026-12-12T10:18+09:00 — [지시서 — 오케스트레이터 2026-12-12] [배경] 계획 §6 M4에 '오류 복구(ComfyUI 크래시 재기동)'이 있다. 현재 ComfyManager::start()는 사용자 명령 하나(lib.rs:138)에서만 불리고, 생성 중 서버가 죽으면 M1 재시도 정책이 재시도→보류(held)로 끝난다. [할 것] ① 서버 사망(연결 거부)을 Retryable로 분류한 지점에서 재기동 시도: start()(attach 우선·없으면 spawn) → 준비 대기(콜드 스타트는 수 분, 상한을 두고) → 재시도 ② 재기동은 앱이 직접 띄운 인스턴스만 대상으로 하고, 사용자가 따로 띄운 인스턴스에 붙어 있던 경우(attach)는 함부로 죽이지 말고 정책을 정해서 기록 ③ 재기동 횟수 상한(예: 작업당 1회)과 대기 시간 상한 — 무한 재기동 금지 ④ 재기동 사실은 반드시 기록하고 UI에 알림(조용한 복구 금지) ⑤ 라이브 실증: 생성 중 taskkill → 자동 재기동 → 작업 완료 또는 정직한 보류 [건드리지 말 것] M1 run_with_retry의 재시도 횟수·시드 갱신 계약 본문(재기동 훅을 넣는 최소 변경만), spawn 명령행 플래그. [틀리기 쉬운 곳] ① 콜드 스타트가 길어 재시도가 전부 깡통이 되는 경우 — 대기와 재시도 시계를 분리 ② 좀비 프로세스(포트는 닫혔는데 pid가 살아 있음) — stop()의 taskkill /T /F 계약 재사용 ③ GPU 0대·경로 오류처럼 재기동해도 소용없는 원인은 Fatal로 두고 재기동하지 말 것 ④ ComfyUI를 실제로 죽이는 라이브 테스트는 #[ignore].
- 2026-12-13T23:18+09:00 — [설계 2026-12-13 작업자2] run_with_retry 본문은 불변 — ComfyManager::generate() 의 시도 클로저 안에서 Retryable 실패 뒤에만 객관적 프로브(/system_stats 전송 실패=사망)로 서버 상태를 확인하고, 죽었을 때 restart_after_crash() 한 번: 앱이 띄운 인스턴스(child_pid Some)만 좀비 정리(stop() 의 taskkill /T /F 계약 재사용) 후 start()(attach 우선·STARTUP_TIMEOUT 120s 상한)로 재기동, attach(사용자 인스턴스)는 소유 아니므로 재기동하지 않고 NotOwned 기록(정책). 작업당 1회 상한(AtomicBool 예산 — ServerAlive 는 예산 보존). 알림: eprintln 기록 + 기존 comfy-progress 이벤트(kind ws_closed — 진행 줄 '연결이 닫혔다…') + 툴바 배지는 기존 3초 comfy_status 폴링이 사망/복구를 반영. 검증: 단위(NotOwned·RestartFailed 상한·생존 프로브 분기) + #[ignore] 라이브(자체 spawn→실행 중 우리 pid 로 taskkill→generate() 성공·pid 교체 단언).
- 2026-12-14T13:49+09:00 — 라이브 시험 2차 무한 대기 재현(오케스트레이터, 2026-12-14): cargo test live_crash_autorestart_resumes_task -- --ignored --nocapture 백그라운드 실행 → 시험 소유 ComfyUI 기동·8188 준비·큐 비어 유휴 상태인데 시험이 25분+ 완료되지 않음(1차: 어제 밤샘 동일). 외부에서 정지. 재현 2회 — 시험 자체에 내부 타임아웃이 필요하다: spawn 준비 대기·생성 완료 대기 각각에 상한을 붙이는 재작업 후 재실증. 라이브 AC는 이 재작업 카드로 이어진다.

## Handoff
- 2026-12-13T23:34+09:00 — QUESTION: 커밋 918a5f8 완료 — 검토 요청. 바꾼 파일: src-tauri/src/comfy.rs 만. 구현: (1) restart_after_crash — 사망 판정은 객관적 프로브(/system_stats), 앱 소유 인스턴스만 좀비 정리(stop() 계약 재사용) 후 start() 로 재기동(준비 상한 STARTUP_TIMEOUT 120s — 카드의 '콜드 스타트 수 분' 대비 짧을 수 있음: 상한 연장 여부는 검토 판정), attach 인스턴스는 NotOwned 로 재기동 안 함(정책 — stop() 의 소유 계약과 동일, 설계 노트에 기록). (2) generate() 시도 클로저에 훅, run_with_retry 본문 불변, 작업당 1회 상한(CRASH_RESTARTS_PER_TASK), ServerAlive 는 예산 보존. (3) 알림: eprintln + 기존 comfy-progress 이벤트(kind ws_closed — 프론트 미변경, 진행 줄 '연결이 닫혔다…' 문구로 표시) + 툴바 배지는 기존 3초 폴링. 제약: 프론트(src/) 미손대로 message 필      dumps 화면 표시는 없음 — 콘솔 노출이 필요하면 프론트 카드로. 검증: cargo test 265 passed 0 failed(신규 단위 3건 포함)·22 ignored·뮤테이션 자기시험(attach 정책 무력화→정책 시험 실패 확인 후 복원, grep MUTATION 0). AC#1 라이브 실증(#[ignore] live_crash_autorestart_resumes_task — 자체 spawn→실행 중 우리 pid 로 taskkill→재개·pid 교체 단언)은 미실행 — 오케스트레이터 실압과 병행 시 앱 재시작 간섭 때문에 보류했으니 실압 끝 후 지시 바람(실행자가 소유 인스턴스 조건 필요 — 사용자 ComfyUI 가 떠 있으면 시작 거부로 안전 가드). 참고: 선존 cargo warning 1건(lib.rs:1014 base64::Engine 미사용 — HEAD 에 이미 있음, 내 카드 범위 밖). regen.rs 의 자체 run_with_retry 경로는 이 훅 밖 — 부분 재생성 크래시 시 종래 동작(재시도→held), 커버 여부는 후속 판정.

## Result
