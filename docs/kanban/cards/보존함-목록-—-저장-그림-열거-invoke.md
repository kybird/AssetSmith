---
title: 보존함 목록 — 저장 그림 열거 invoke
status: doing
ordinal: 107000
created: 2026-12-14
milestone: 한 장 반복 고도화와 보존함
claimed_by: 재건-작업자1
claimed_at: 2026-12-14T23:30+09:00
---

## Goal
<!-- kanban:goal:begin -->
작업 폴더의 저장된 그림 전부를 앱이 열거한다(뒷단)
<!-- kanban:goal:end -->

## Acceptance Criteria
<!-- kanban:ac:begin -->
- [ ] #1 invoke가 작업/ 아래 저장 이미지(경로·종류·라벨·시각)를 최신순으로 반환한다 — 시험
- [ ] #2 존재하지 않는 폴더·빈 결과에서 오류가 아닌 빈 목록 — 시험
<!-- kanban:ac:end -->

## Plan

## Notes
- 2026-12-14T21:25+09:00 — 무엇을 할 것: src-tauri에 저장 그림 열거 invoke 추가(예: list_saved_images) — src-tauri/작업/ 아래 이미지 폴더(character_master·character_directions·character_walk 등)를 훑어 {path, kind(폴더명), label(파일명 접두어), mtime, size} 목록을 mtime 최신순으로 반환. 상한(예: 500개) 두고 초과 시 최신 우선. 빈 폴더·부재 폴더는 빈 목록. 단위 시험(임시 폴더 픽스처). | 무엇을 건드리지 말 것: 기존 저장 계약(생성·승인 시 저장 경로)·이미지 변환 invoke·게이트·납품. | 어디서 틀리기 쉬운가: 한글 경로·파일명(작업\character_master\기본-*.png) — 파싱은 문자열 접두어만, 유니코드 안전. 이 카드는 러스트 수정이라 dev 앱이 재시작된다 — 사용자가 앱을 쓰고 있으면 시작 전에 오케스트레이터에게 알려 조율할 것(무인 실행이면 진행).

## Handoff

## Result
