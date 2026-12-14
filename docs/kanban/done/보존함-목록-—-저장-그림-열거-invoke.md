---
title: 보존함 목록 — 저장 그림 열거 invoke
status: done
ordinal: 107000
created: 2026-12-14
milestone: 한 장 반복 고도화와 보존함
---

## Goal
<!-- kanban:goal:begin -->
작업 폴더의 저장된 그림 전부를 앱이 열거한다(뒷단)
<!-- kanban:goal:end -->

## Acceptance Criteria
<!-- kanban:ac:begin -->
- [x] #1 invoke가 작업/ 아래 저장 이미지(경로·종류·라벨·시각)를 최신순으로 반환한다 — 시험
- [x] #2 존재하지 않는 폴더·빈 결과에서 오류가 아닌 빈 목록 — 시험
<!-- kanban:ac:end -->

## Plan

## Notes
- 2026-12-14T21:25+09:00 — 무엇을 할 것: src-tauri에 저장 그림 열거 invoke 추가(예: list_saved_images) — src-tauri/작업/ 아래 이미지 폴더(character_master·character_directions·character_walk 등)를 훑어 {path, kind(폴더명), label(파일명 접두어), mtime, size} 목록을 mtime 최신순으로 반환. 상한(예: 500개) 두고 초과 시 최신 우선. 빈 폴더·부재 폴더는 빈 목록. 단위 시험(임시 폴더 픽스처). | 무엇을 건드리지 말 것: 기존 저장 계약(생성·승인 시 저장 경로)·이미지 변환 invoke·게이트·납품. | 어디서 틀리기 쉬운가: 한글 경로·파일명(작업\character_master\기본-*.png) — 파싱은 문자열 접두어만, 유니코드 안전. 이 카드는 러스트 수정이라 dev 앱이 재시작된다 — 사용자가 앱을 쓰고 있으면 시작 전에 오케스트레이터에게 알려 조율할 것(무인 실행이면 진행).

## Handoff
- 2026-12-14T23:38+09:00 — QUESTION: 완료보고: ①preview.rs(작업 레이아웃 소유 모듈 — root 주입 관습 유지)에 list_saved_images_into 추가: <app_data_dir>/작업/<RESULT_KINDS 7종> 폴더의 .png 만 열거해 {path, kind(폴더명), label(파일명 접두어), mtime_ms, size} 를 mtime 최신순 정렬 → 상한 500(LIST_SAVED_CAP) 절단(최신 우선). 부재 폴더·빈 결과는 오류가 아닌 빈 목록(AC#2). 라벨은 저장 이름 규약(<label>-<밀리초>[-연번])의 꼬리 숫자 런을 벗긴 접두어 — 한글 라벨(기본-*.png) 유니코드 안전(문자열 연산만), 라벨 안 하이픈 보존. mtime 은 File::set_modified 로 굳힌 임시 폴더 픽스처 시험(최신순·메타·png 필터·대소문자 무시·limit 절단·부재 폴더 5건). ②lib.rs 명령 래퍼 list_saved_images(app_data_dir 주입) + invoke_handler 등록 — 저장 계약(save_result 이름 규칙·경로)·이미지 변환·게이트·납품 0변경, 읽기만 추가(기존 파일 삭제 없음). ③wire.ts SavedImageEntry 타입(보존함 UI 카드가 소비). cargo test --lib 271 passed(preview 22 포함) / npx tsc 0 오류 / npx vitest 360 passed (커밋 dc73fb3). AC#1·#2 시험 통과 — 실압(앱에서 invoke)은 다음 보존함 UI 카드와 함께.

## Result
- 2026-12-14T23:54+09:00 — 뒷단(러스트) 카드 — cargo 시험 증거로 done. 커밋 dc73fb3: preview.rs list_saved_images_into(작업/ 7종 폴더·.png 열거·mtime 최신순·상한 500·부재 폴더=빈 목록·라벨 접두어 파싱 한글 안전) + lib.rs list_saved_images 등록 + wire.ts SavedImageEntry. 격리 검토자 판정: 통과 — AC#1(최신순·메타)·AC#2(부재·빈 폴더=빈 목록) cargo 시험 통과, 뮤테이션 2건 저격(a: 정렬 뒤집기 → 최신순 2건 실패 / b: 하이픈 보존 제거 → 라벨 파싱 실패), 한글 경로·파일명 실제 픽스처 시험 통과, 저장 계약·파일 삭제 부재·읽기 전용 확인. cargo 271 passed·tsc 0·vitest 360. invoke 실압은 보존함 UI 카드(의존)에서 함께 확인.
