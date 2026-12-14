---
title: unity_meta 시험 순서 의존 결함 — unity-verify 픽스처 자기완결화
status: todo
ordinal: 120000
created: 2026-12-14
milestone: 무소속
---

## Goal
<!-- kanban:goal:begin -->
meta_yaml_reparses_with_unity_contract 시험이 신규 워크트리·클론에서 병렬 실행 순서에 따라 산발 실패하지 않게 고친다
<!-- kanban:goal:end -->

## Acceptance Criteria
<!-- kanban:ac:begin -->
- [ ] #1 신규 worktree에서 cargo test --lib이 순서 무관 통과한다 — 시험
<!-- kanban:ac:end -->

## Plan

## Notes
- 2026-12-14T23:55+09:00 — 무엇을 할 것: unity_meta.rs의 meta_yaml_reparses_with_unity_contract 시험이 상위 디렉터리의 unity-verify 폴더 선존재를 가정하는 부분을 픽스처가 스스로 만들게 수정(export_curated_fixture_for_unity_verify와의 병렬 경쟁 제거 — 각 시험이 자기 디렉터리를 생성). 발견 경위: 보존함 목록 검토(2026-12-14 밤) — 신규 워크트리에서 1회 산발 실패(Os code 3, NotFound) 후 재실행 통과, dc73fb3 무관 기존 결함. | 무엇을 건드리지 말 것: unity_meta 계약(메타 YAML 구조)·납품 경로 기본값. | 어디서 틀리기 쉬운가: 다른 시험이 같은 unity-verify 폴더를 공유한다면 경로 분리 필요 — 공유 자원 시험은 각자 격리 경로.

## Handoff

## Result
