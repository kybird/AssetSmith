---
title: Kenney 채택→출력 복사+manifest (§4.5 미구현 갭)
status: todo
ordinal: 42000
created: 2026-12-12
milestone: 무소속
---

## Goal
<!-- kanban:goal:begin -->

<!-- kanban:goal:end -->

## Acceptance Criteria
<!-- kanban:ac:begin -->
<!-- kanban:ac:end -->

## Plan

## Notes
- 2026-12-12T01:13+09:00 — [지시서 — 오케스트레이터 2026-12-12, M4 완료기준 갭] [배경] M4 완료기준 'Kenney 검색→채택→Unity 복사 플로우'에서 **복사 단계 미구현** — kenney_adopt가 경로 반환만 함(lib.rs 주석 '복사는 이후 파이프라인 소관'). 계획 §4.5: '채택 시 파일+참조 에셋(gltf 버퍼 등)을 output 루트로 복사 + manifest 기록'. [할 것] ① adopt 시 파일을 출력 루트로 복사(충돌 시 loud — 조용한 덮어쓰기 금지) ② 참조 에셋 추적: gltf/glb의 buffer·이미지 의존 파일까지 같이 복사(규칙으로 구현) ③ manifest 기록 — 파일·출처(kenney.nl)·라이선스(CC0)·원본 경로(kenney_meta 재사용) ④ 복사 검증: 바이트 수 일치 단언 ⑤ App 채택 버튼→복사 결과 피드백. [건드리지 말 것] 인덱서 규칙·검색·컨택트시트(재사용만), 생성 파이프라인. [틀리기 쉬운 곳] ① 같은 파일 재채택 시 충돌 정책(덮어쓰기 vs 거부 — 명시적 결정 기록) ② 경로 순회 방지(채택 경로가 인덱스 밖 파일을 가리키면 거절) ③ Windows 경로 구분자.

## Handoff

## Result
