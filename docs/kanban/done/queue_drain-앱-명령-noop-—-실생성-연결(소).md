---
title: queue_drain 앱 명령 noop — 실생성 연결(소)
status: done
ordinal: 41000
created: 2026-12-11
milestone: 무소속
---

## Goal
<!-- kanban:goal:begin -->

<!-- kanban:goal:end -->

## Acceptance Criteria
<!-- kanban:ac:begin -->
- [x] #1 #1 앱의 큐 드레인 명령이 실제 생성 worker로 항목을 종결시킨다(done 또는 failed+이유)
<!-- kanban:ac:end -->

## Plan

## Notes
- 2026-12-11T20:03+09:00 — [소건 — 리뷰어 발견 2026-12-11, 배치 30건 리뷰] lib.rs queue_drain 앱 명령의 클로저가 여전히 noop — 실제 ComfyManager 연결은 라이브 테스트 하네스에만 존재. 지시서 문언('run_queue에 클로저 연결')은 충족이라 AC 통과였으나, 앱 UI 드레인 버튼의 실생성 연결은 후속 과제. 픽업 시 lib.rs queue_drain 클로저를 live_batch_30 하네스와 동일한 실생성 worker로 교체. 우선순위 낮음 — 사람 판단.
- 2026-12-12T12:48+09:00 — [보강 — 오케스트레이터 2026-12-12] 범위는 lib.rs의 queue_drain 클로저 하나 — live_batch_30 하네스가 쓰는 것과 같은 실생성 worker(ComfyManager::generate 경유)로 교체. 큐 로직(queue.rs)은 변경하지 않는다. 실연결은 목킹 worker 테스트로 증명하고, 라이브 1회(항목 3개 수준)로 실제 종결을 확인. 앱 큐 UI의 드레인 버튼이 그 명령을 부르는지 대조.

## Handoff
- 2026-12-12T13:00+09:00 — QUESTION: 완료보고: queue_drain 클로저 실생성 연결 ✓ (8d60d76). ① lib.rs 클로저 교체 — queue_item_plan(순수 라우팅: icon→T1Icon 계획·noop→None·미지정→loud reject, payload.prompt 필수·width 512|1024 프리셋·seed_base+독립 시드) + queue_generate_item(명령·라이브 공유 worker, ComfyManager::generate — live_batch_30 하네스와 동일 경로). queue.rs 큐 로직 0변경 ② 목킹 worker 테스트: drain_calls_real_routing_per_item — run_queue가 항목마다 라우팅 호출, icon만 생성 단계로(1회), 미지정 kind failed+사유 보존 ③ 라이브 1회: live_queue_drain_three_items(#\[ignore]) — icon 2 실생성+noop 1 전부 done, 6.37s(batch30 실측 4.2s/항목과 정합) ④ 앱 대조: App.tsx onDrain(1125행)이 queue_drain invoke — 연결 확인. **판단 요청(범위 관찰)**: App 큐 UI의 enqueue가 kind 'noop'을 하드코딩(1096행) — UI에서 제출한 항목은 여전히 생성 없는 noop다. 실생성 경로는 queue_enqueue 명령으로 kind 'icon'+payload로 도달 가능하나 UI 끝단이 남는다. 본 카드 범위(클로저 하나+드레인 대조)를 지켜 손안됐다 — UI enqueue를 icon으로 바꾸는 후속 소건 여부. 검증: 빌드 3종 EXIT=0(191 passed — 신규 2+라이브 1). 원시: 본 노트.

## Result
- 2026-12-12T13:12+09:00 — 리뷰어 재검증 통과(재실행 명령·EXIT 기록 — 라이브 재실행 포함)·**handoff 주장 1건 정정**: queue.rs 0변경 주장은 오류 — 8d60d76이 queue.rs 147행을 변경(대부분 queue_item_plan_routes_kinds 테스트 추가+worker 연결에 필요한 use·타입). 다만 보강 지시서의 '큐 로직(queue.rs)은 변경하지 않는다'는 **큐 로직(판정·배분·복원) 보호 의미**이고 실제 변경은 테스트+드레인 연결에 필요한 계층이므로 취지 준수 — 문언상 '파일 자체 0변경'은 아니었음을 정정 기록. 빌드 3종 8d60d76 기준 직접 재실행: cargo check EXIT=0(warning 0)·cargo test 189 passed/0 failed/15 ignored EXIT=0(이후 193 passed로 증가 — 후속 카드분)·tsc EXIT=0. 명령 수준 AC#1 확인: lib.rs queue_drain 클로저(8d60d76에서 교체)가 queue_generate_item(실생성: icon→T1Icon generate, noop→Ok, 미지정 loud)을 호출 — queue.rs의 run_queue는 그 worker 클로저를 소비만 함(큐 로직 무변경). 라이브 재실행(live_queue_drain_three_items -- --ignored, 리뷰어 손): EXIT=0 — icon 2건 실생성(ComfyUI output t1-icon 12:59 2장·13:07 2장 = 작업자·리뷰어 실행분)+noop 1건, 전 항목 done·failed 0 — 실생성 연결 실증. **App noop 하드코딩(질문 B-⑤) 사실 확인**: App.tsx onEnqueue가 kind: 'noop' 하드코딩(1097행) — 화면에서는 실제 생성 항목(icon 등)을 등록할 수 없다. 판정: **명령 수준에서 AC 충족** — AC#1 문언이 '드레인 명령이'이므로 UI의 kind 선택은 범위 밖이며, 카드 소건 원문도 '앱 UI 드레인 버튼의 실생성 연결은 후속 과제'로 명시한 바 있음. 후속 권고: '큐 UI kind 선택·payload 입력(아이콘 등 실생성 항목 등록)' 후속 카드 — 그때까지 큐 UI는 noop 등록만 가능함을 화면 라벨로 표시 권장. 시드 독립성(질문 B-③): queue_item_plan이 seed_base 반영(테스트 seed>=7 단정)+라이브 시드 11·22 — 항목마다 다른 시드(노드 캐시 Case 11 회피) 확인. 경계(질문 B-①): batch.rs·comfy.rs 0변경(git stat — 미등장) ✓ — 지시서 금지 목록 준수. AC#1 충족 — done 종결.
