---
title: 미리보기 — image_preview·save_result 명령과 미리보기 부품
status: todo
ordinal: 58000
created: 2026-12-12
milestone: 화면 재구성 — 만들 것별 메뉴
---

## Goal
<!-- kanban:goal:begin -->
경로 문자열만 보이던 곳에 실제 그림이 보이게 한다 — 파일 경로를 받아 축소한 이미지를 돌려주는 명령과, 결과 이미지를 파일로 저장해 경로를 돌려주는 명령을 만들고 화면 부품으로 쓴다
<!-- kanban:goal:end -->

## Acceptance Criteria
<!-- kanban:ac:begin -->
- [ ] #1 image_preview 가 png·jpg·webp 파일을 긴 변 512px 이하로 줄인 data_url 과 가로세로를 돌려준다
- [ ] #2 없는 파일·이미지가 아닌 파일은 사람 말 오류를 돌려준다
- [ ] #3 save_result 가 앱 작업 폴더에 이미지를 저장하고 경로를 돌려주며 같은 이름을 덮어쓰지 않는다
- [ ] #4 세 동작 모두 cargo test 단언이 있고 파일 자산 프로토콜이나 fs 플러그인 권한은 추가하지 않았다
<!-- kanban:ac:end -->

## Plan

## Notes
- 2026-12-12T15:13+09:00 — **무엇을 할 것**: src-tauri/src/preview.rs 를 신설하고 lib.rs 에 명령 2개를 등록한다. image_preview(path, max_edge 옵션) → {data_url, width, height} — png·jpg·webp 만, 긴 변 기본 512px 상한으로 축소. save_result(data_url, kind, label) → {path} — 앱 데이터 폴더의 작업/<kind>/<label>-<시각>.png, 같은 이름 덮어쓰기 금지, kind·label 은 허용 문자만. 단위 테스트(축소·오류·덮어쓰지 않음). 프론트 부품: ImagePreview(path, maxEdge) 와 BrowseField 의 미리보기 옵션. **무엇을 건드리지 말 것**: 생성 파이프라인·게이트·기존 명령 시그니처. capabilities·tauri.conf 의 권한 추가 금지(파일 자산 프로토콜·fs 플러그인 쓰지 않는다 — 설계 §6). App.tsx·screens(다른 작업자가 작업 중) — 프론트는 src/components/ 부품만. **어디서 틀리기 쉬운가**: data_url 의 접두사(data:image/png;base64,)를 빼고 디코드할 것. 큰 이미지 메모리 — image 로딩에 상한(limit)을 건다. kind 로 경로를 조립할 때 목록 화이트리스트로 제한(경로 탈출 방지). app_data_dir 함수를 재사용해 위치를 하나로.

## Handoff

## Result
