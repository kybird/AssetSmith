---
title: 큐 UI — 항목 종류·프롬프트 입력(noop 하드코딩 해소)
status: done
ordinal: 50000
created: 2026-12-12
milestone: 무소속
---

## Goal
<!-- kanban:goal:begin -->
큐 화면에서 실제 생성 항목을 등록할 수 있게 한다
<!-- kanban:goal:end -->

## Acceptance Criteria
<!-- kanban:ac:begin -->
- [x] #1 #1 화면에서 아이콘 항목을 등록해 드레인하면 실제로 생성되어 done으로 종결된다
<!-- kanban:ac:end -->

## Plan

## Notes
- 2026-12-12T13:13+09:00 — [지시서 — 오케스트레이터 2026-12-12, queue_drain 카드 리뷰에서 나온 것] [배경] queue_drain 명령은 실생성 worker에 연결됐지만(8d60d76), App.tsx onEnqueue가 kind를 'noop'으로 하드코딩한다(1097행) — 화면에서는 여전히 실제 작업을 등록할 수 없다. [할 것] ① 항목 등록 폼에 종류 선택과 프롬프트 입력 — queue_item_plan이 받는 값(icon 종류, payload.prompt 필수, width 512|1024)과 맞춘다 ② 지원하는 종류만 선택지에 올린다(가짜 선택지 금지) ③ 등록 인자가 명령 시그니처와 맞는지 타입과 테스트로 확인 ④ 그동안 큐 화면에 '지금은 빈 작업만 등록됨' 같은 안내를 남기지 않아도 된다 — 이 카드가 끝나면 실제 등록이 되니까 [건드리지 말 것] queue.rs 큐 로직(배분·복원·우선순위), queue_drain의 worker 연결 [틀리기 쉬운 곳] ① 프롬프트가 비었을 때 조용히 빈 문자열로 등록하지 말 것 — 등록 전에 거절 ② 화면 상태와 큐 상태가 어긋나지 않게 등록 뒤 목록을 다시 읽는다 ③ GUI 육안 확인은 사용자 몫이므로 코드 경로와 호출 인자 테스트로 증명한다

## Handoff
- 2026-12-12T13:34+09:00 — QUESTION: 완료보고: ①②③④ 전부 ✓. ① 등록 폼: 종류 선택(icon 실생성/noop 빈 작업 — 실기록 계약에 맞춘 2종)+프롬프트 입력+크기 선택(512/1024) 추가. onEnqueue는 **queueForm.ts buildEnqueueArgs**로만 인자 조립 — 계약 위반(빈 이름·빈 프롬프트·width 256 등)은 invoke 전에 거절하고 화면 메시지로 loud 표시(조용한 빈 문자열 등록 없음). 등록 뒤 refresh로 목록 재읽기(화면·큐 상태 정합) ② QUEUE_KINDS는 icon|noop만 — queue_item_plan이 지원하는 종류만 선택지(가짜 선택지 없음) ③ **타입+테스트 증명**: queueForm.ts가 queue_item_plan 계약(Rust)을 TS 타입으로 미러 — payload {prompt 필수·width 512|1024}, noop payload null, 미지정 kind 거절. vitest 신설(dev-dep+test 스크립트) 6건 — icon 정상 payload 프리셋·빈 프롬프트 거절·빈 이름 거절·width 프리셋 양단·noop null·미지정 kind 거절 — 전부 통과. Rust 쪽 대응 증명은 기존 queue_item_plan_routes_kinds(같은 payload 형태를 명령 경로에서 수용). tsc EXIT=0으로 타입 정합 확인 ④ '빈 작업만 등록됨' 안내 제거 대상 아님 — 이제 실제 등록. 경계: queue.rs 큐 로직(배분·복원·우선순위)·queue_drain worker 연결 0변경 — 변경은 App.tsx 큐 섹션+queueForm.ts(+테스트)+package.json(vitest)만. 검증: 빌드 3종 EXIT=0(cargo check·cargo test 196 passed·tsc)+vitest 6 passed. GUI 육안은 사용자 몫 — 코드 경로·호출 인자 테스트로 증명. 판단 요청: 없음.

## Result
- 2026-12-12T13:41+09:00 — 리뷰어 재검증 통과(재실행 명령·EXIT 기록 — 호출 체인·인자 대조 포함). 빌드 3종 b2a7a1b 기준 직접 재실행: cargo check EXIT=0(warning 0)·cargo test → **196 passed/0 failed/16 ignored EXIT=0**·npx tsc → EXIT=0·**npm test(vitest run) → 6 passed EXIT=0**(신규 도입 — package.json test 스크립트+devDependencies vitest ^5.1.2, 기존 빌드·tsc 무영향 실측). **호출 인자 대조(질문 (a))**: App.tsx onEnqueue → buildEnqueueArgs(빈 이름·빈 프롬프트·width 256 등 프리셋 밖 등록 전 거절 — 화면 메시지 loud) → validation.args = {name, kind, priority: 100, payload: {prompt, width}|null} → invoke('queue_enqueue', args). Rust queue_enqueue(name: String, kind: String, priority: Option<i64>, payload: Option<Value>) — Tauri camelCase 변환으로 인자 정합(단일 단어라 변환 무차별), payload는 Option<Value>라 객체·null 모두 수용 — **런타임 조용히 실패할 구멍 없음**. 등록 뒤 refresh로 목록 재읽기(질문 (d) 충족). queueForm.ts는 queue_item_plan 계약을 TS 타입으로 미러(QUEUE_KINDS icon|noop·QUEUE_WIDTHS 512|1024·buildEnqueueArgs 빈 이름·빈 프롬프트·프리셋 밖 등록 전 거절) — vitest 6건이 계약을 고정. **noop 선택지(질문 (c))**: 가짜가 아니다 — queue_item_plan이 noop → Ok(None)을 지원하는 유효 kind이며, 화면 표시가 'noop' 그대로라 의미 파악이 어려우면 UI 라벨 개선 여지(관찰·후속). **AC#1 호출 체인 완결(질문 (e))**: App 등록 → queue_enqueue(SQLite) → onDrain → queue_drain → run_queue → queue_item_plan(icon→T1Icon 계획) → queue_generate_item → ComfyManager::generate(M1 재시도·시드 갱신) → done — 전 경로 코드로 연결 확인, 큐 로직 0변경(8d60d76 이후 queue.rs 무변경 — 이번 커밋도 queue.rs 0변경으로 AC 계약 준수). **GUI 육안은 사용자 세션 이월**(기존 합의대로 코드+호출 인자 테스트 기준 판정). AC#1 충족 — done 종결.
