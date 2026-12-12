---
title: live_t7 디버그 산출 PNG 인코딩 누락(소)
status: done
ordinal: 40000
created: 2026-12-11
milestone: 무소속
---

## Goal
<!-- kanban:goal:begin -->

<!-- kanban:goal:end -->

## Acceptance Criteria
<!-- kanban:ac:begin -->
- [x] #1 #1 live_t7 테스트의 디버그 저장 파일이 PNG 디코더로 열린다
<!-- kanban:ac:end -->

## Plan

## Notes
- 2026-12-11T17:07+09:00 — [소건 — 리뷰어 발견 2026-12-11, T7 리뷰] live_t7 디버그 저장(%TEMP%/asm-t7-live/texture-seamless.png)이 raw RGBA를 .png 확장자로 그대로 씀(1,048,576B=512×512×4) — PNG 인코딩 없음. AC 무영향(g8_inspect_seam은 raw 직접 소비)이나 확장자-내용 불일치. 픽업 시 t7.rs 디버그 저장에 PNG 인코딩 적용. 우선순위 최하 — 사람 판단.
- 2026-12-12T12:48+09:00 — [오케스트레이터 2026-12-12] 회귀 테스트 스위트의 Case 48(28271d5)로 부분 해소됐다 — 앱의 t7 texture_png_base64와 output_dir 저장은 이제 진짜 PNG다. 남은 것은 live_t7 테스트의 temp 디버그 저장(%TEMP%/asm-t7-live/texture-seamless.png)이 아직 raw RGBA라는 점. 이 카드는 그 저장 한 곳만 고치면 끝.

## Handoff
- 2026-12-12T12:54+09:00 — QUESTION: 완료보고: 확장자-내용 일치 고정 ✓. 실측 전제 정정: 디버그 저장 자체는 Case 48(28271d5)로 이미 PNG bytes를 쓰고 있었다(소건은 48 이전 상태 기준 — '아직 raw RGBA'는 이미 해소). 이 커밋이 남은 것을 잡는다: ① 저장 직후 PNG 시그니처(89504e47) 단언 ② image::open 재개방 단언(요청 크기 일치) — raw RGBA 회귀가 조용히 지나가지 않게 고정. 라이브 실측: live_t7 1회 통과(4.55s 웜), 산출물 %TEMP%/asm-t7-live/texture-seamless.png = 347,370B PNG(수정 전 실측 1,048,576B raw RGBA). 경계: t7.rs 디버그 저장 한 곳만(지시서 범위) — 관찰: live_t6의 tile-seamless.png 저장도 동류(raw RGBA .png 기록, tile.rs live 테스트) — 본 카드 범위 밖이라 손안대고 handoff로 올린다. 검증: 빌드 3종 EXIT=0(189 passed). 원시: 본 노트+Case 48 참조. 판단 요청: live_t6 동류 저장을 후속 소건으로 넣을지

## Result
- 2026-12-12T13:12+09:00 — 리뷰어 재검증 통과(재실행 명령·EXIT 기록). 빌드 3종 5e95d91 기준 직접 재실행: cd src-tauri && cargo check → EXIT=0(warning 0), cargo test → **193 passed/0 failed/16 ignored EXIT=0**, npx tsc → EXIT=0 — PIPESTATUS/0 캡처. **전제 정정 검증(질문 A-④)**: git 이력으로 사실 확인 — 28271d5(Case 48)부터 t7.rs:152 texture_png_base64 = encode(&png)(PNG 인코딩)·:218 decode(report.texture_png_base64)이므로 live_t7 저장은 그 시점부터 PNG bytes였음(4b5382e 시점엔 encode(&final_rgba) raw였음 — 리뷰어 1,048,576B 관찰은 그 시점 기준으로 맞았으나 이미 해소된 뒤였음). 추가 단언이 raw RGBA 회귀를 실제로 잡는지: PNG 시그니처 단언은 raw RGBA(첫 4바이트=픽셀 데이터)를 1/2^32 확률 외 항상 거절 — 회귀 검출 구조 유효. image::open 재개방+요청 크기 일치 단정도 추가 확인. **temp 실측(질문 A-③)**: %TEMP%/asm-t7-live/texture-seamless.png = **347,370B·first16 89504e470d0a1a0a...49484452(PNG 시그니처+IHDR)** — 정상 PNG, 수정 전 1,048,576B raw와 대조. 라이브 1회 통과(4.55s·EXIT=0 — 리뷰어 재실행도 4.62s EXIT=0). 부수 발견(live_t6 tile-seamless.png 동류 — raw RGBA .png 기록, tile.rs live 테스트): 본 카드 범위 밖 — 후속 소건으로 보고(오케스트레이터 카드화 대기). AC#1(live_t7 디버그 저장 파일이 PNG 디코더로 열린다) 충족 — done 종결.
