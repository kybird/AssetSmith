---
title: 걷기 프레임 고해상도 — 기존 시트 뼈대 추출 후 ControlNet 프레임별 재생성
status: doing
ordinal: 88000
created: 2026-12-12
milestone: 원본 크게 — 고해상도 생성과 결정론 축소
claimed_by: walk-cnet
claimed_at: 2026-12-13T00:22+09:00
---

## Goal
<!-- kanban:goal:begin -->
4walk LoRA(512²·캐릭터 32px 스펙 잠금)를 걷기 원본에서 은퇴시키고, 기존 시트 프레임에서 뼈대를 추출해 ControlNet으로 기본 한 장 급 해상도의 프레임을 만든다
<!-- kanban:goal:end -->

## Acceptance Criteria
<!-- kanban:ac:begin -->
- [ ] #1 기존 4walk 시트 프레임에서 뼈대 추출이 동작한다 — 관절 검출 실측 기록
- [ ] #2 ControlNet 포즈 조건으로 프레임별 1024² 걷기 프레임이 생성된다 — 기본 승인본 참조·디자인 일관
- [ ] #3 16프레임 시트가 셀 1024로 조립되고 studio에서 재생·승인된다 — 실앱
- [ ] #4 npx tsc --noEmit·npx vitest run·cargo test --lib 관련 모듈 통과
<!-- kanban:ac:end -->

## Plan

## Notes
- 2026-12-12T22:05+09:00 — 무엇을 할 것 — 걷기 원본을 4walk LoRA(512²·캐릭터 32px 스펙 잠금)에서 ControlNet 경로로 갈아탄다. ①기존 4walk 시트(M5 실측 자산·런 산출물 512² 원본)에서 프레임별 뼈대 추출 — DWPreprocessor(bbox_detector "None" 필수 — 사람 검출기가 스타일화 캐릭터를 못 알아봄, pose_estimator "dw-ll_ucoco_384.onnx" 명시 필수 — 기본 torchscript 아님). ②뼈대 그림을 1024²로 확대(NEAREST). ③기본 한 장 승인본을 참조로 ControlNetApplyAdvanced(strength 1.0·vae 연결·DiffControlNetLoader xinsir-openpose-sdxl-1.0 — 배치·sha256 검증 완료, A-포즈 비교 §9 워크플로 재사용) 프레임별 생성. ④16프레임(4방향×4) 시트를 셀 1024로 조립 — 승인 단위는 시트 한 장(방향 카드와 동일).
무엇을 건드리지 말 것 — t5 4walk 경로 존치(폴백·비교 대상). 리그 편집기(미구현)에 의존하지 않는다 — 뼈대 출처는 기존 시트 프레임. '포즈 조건 재그림' 카드(스튜디오 안 재그림 기능)와 별개 — 이 카드는 걷기 시트 생성 파이프라인 교체다.
어디서 틀리기 쉬운 곳 — ①4walk 프레임 캐릭터가 32px라 뼈대 추출 신뢰도 미검증 — 512² 런 원본에서 먼저 시험하고, 관절 검출이 안 되면 같은 시트의 행을 크롭해 시험(연기 테스트에서 일러스트 18/18·픽셀은 11/18 실측). ②뼈대 확대 시 선 굵기 계단 — xinsir 스케일 강건이지만 scale_stick_for_xinsr 옵션 확인. ③프레임 간 일관성은 ControlNet 편차 0(§9 실측)에 의존 — 참조 이미지는 프레임마다 같은 기본 승인본 하나. ④16장 생성 소요(§9 기준 ~10-13s/장·첫 회 로드 포함 수 분) — 진행 표시 필수.
- 2026-12-12T22:05+09:00 — supersede 사유 — 조사 결론(프레임별 고해상도 생성→정수 축소, docs/reference/research/)이 사용자 지적('원본이 너무 작다 — 나중에 축소해도 어느 정도 크기의 원본이 있어야 한다', 2026-12-12)으로 실행 카드로 승격. 마일스톤 '원본 크게 — 고해상도 생성과 결정론 축소' 소속.

## Handoff

## Result
