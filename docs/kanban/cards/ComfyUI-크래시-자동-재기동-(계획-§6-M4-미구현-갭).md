---
title: ComfyUI 크래시 자동 재기동 (계획 §6 M4 미구현 갭)
status: doing
ordinal: 45000
created: 2026-12-12
milestone: 무소속
claimed_by: 재건-작업자2
claimed_at: 2026-12-13T23:13+09:00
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

## Handoff

## Result
