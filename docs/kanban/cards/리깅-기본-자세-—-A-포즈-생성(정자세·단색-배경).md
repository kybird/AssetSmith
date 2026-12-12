---
title: 리깅 기본 자세 — A-포즈 생성(정자세·단색 배경)
status: todo
ordinal: 81000
created: 2026-12-12
milestone: 캐릭터 리그와 키프레임 애니메이션
---

## Goal
<!-- kanban:goal:begin -->
리깅하기 좋은 기본 자세(A-포즈) 그림을 만든다 — 팔다리가 몸통에서 떨어져 보이고 배경은 단색
<!-- kanban:goal:end -->

## Acceptance Criteria
<!-- kanban:ac:begin -->
- [ ] #1 프롬프트만으로(새 가중치 없이) 로컬 Illustrious 체크포인트로 A-포즈 정면 전신 후보 3장 이상을 생성해 저장한다 — 팔다리가 몸통과 겹치지 않는지 접촉 인쇄물로 확인
- [ ] #2 A-포즈 프롬프트 규격(팔·다리 벌림, 정면, 단색 배경, 금지어)과 적합성 판정 기준이 문서로 남는다
- [ ] #3 ControlNet 뼈대 그림(A-포즈 스켈레톤) 조건 경로는 워크플로만 준비하고, 가중치 승인 뒤 프롬프트-only 결과와 비교해 기록한다
<!-- kanban:ac:end -->

## Plan

## Notes
- 2026-12-12T17:38+09:00 — 범위 변경: 마일스톤 '캐릭터 리그와 키프레임 애니메이션' 소속 추가 — 범위 변경 — 사용자 제공 참고 파이프라인 반영(2026-12-12, 설계 14절): 리깅은 A-포즈 정자세에서 시작해야 한다는 지시
- 2026-12-12T17:39+09:00 — 지시서(2026-12-12). 설계 `docs/plans/2026-12-12_character-studio-design.md` §14 를 먼저 읽는다.

**무엇을 할 것**
- 입력 없이(또는 캐릭터 묘사만으로) A-포즈 정면 전신 후보를 만든다: 팔을 몸통에서 30~45° 벌리고 다리를 어깨너비로 벌린 정자세, 전신, 정면, 단색 배경. 로컬 Illustrious 체크포인트(`hassakuXLIllustrious_v30`, 사용자가 고른 charsheet LoRA 가 `models/loras` 에 있으면 함께)로 ComfyUI API 를 직접 호출한다. 시드를 바꿔 6장 이상 뽑고 쓸 만한 3장 이상을 저장한다.
- 적합성 판정 기준을 문서로 남긴다: 팔이 몸통과 겹치지 않는가, 손이 허벅지에 닿지 않는가, 다리 사이가 떨어져 있는가, 소품(검·방패)이 팔다리를 가리지 않는가 — 접촉 인쇄물(contact sheet)로.
- 프롬프트 규격(권장 문구·금지어)을 문서로 남긴다. 앱 연결(뒤 단 템플릿·방법 카드 항목)은 일러스트리어스 기본 템플릿 작업과 함께 간다 — 이 카드에서 앱 코드를 고치지 않는다.
- ControlNet 뼈대 그림(A-포즈 스켈레톤) 조건 경로는 워크플로만 준비하고, 가중치는 사용자 승인 뒤에 프롬프트-only 결과와 비교한다.
- 기록: `docs/reference/research/2026-12-12-rigpose-trial.md`, 결과물 `docs/reference/rig-trial/apose/`(합계 5MB 이내). 먼저 읽을 것: `docs/reference/research/2026-12-12-rig-materials-trial.md`(입력 이미지 만든 방법·API 노트).

**무엇을 건드리지 말 것**
- 새 노드 설치·pip 설치·가중치 다운로드 금지(자동 다운로드 포함). 외부 API 금지(`comfy_api_nodes` 계열 사용 금지).
- ComfyUI 재기동·종료 금지. 설치 폴더는 읽기만(내가 돌린 실행의 `output/` 제외). 앱 코드(`src/**`, `src-tauri/**`) 수정 금지. 다른 프로젝트 폴더는 읽기만.
- `done`·push 금지. `docs/kanban` 카드 파일은 커밋하지 않는다. `git add -A` 금지.

**어디서 틀리기 쉬운가**
- 모델이 팔을 내린 자세로 되돌리기 쉽다 — 부정어(arms down, crossed arms, hands on hips…)와 벌림 각도를 명시하고 시드를 여러 개 돌린다.
- 'A-pose' 를 T-pose(팔 수평)로 그리기도 한다 — 둘 다 리깅에 쓸 수 있지만 나온 자세를 분류해 기록한다.
- 2인·반신 결함: 앞서 첫 시도에 캐릭터 2명이 그려졌다. 'solo, full body, feet visible' 을 넣는다. 이 ComfyUI 에는 `EmptySDXLLatentImage` 가 없다 — `EmptyLatentImage` 를 쓴다.
- GPU 는 1장 — 한 번에 하나씩. 실행하지 않은 것은 보고하지 않는다. 판단이 애매하면 `handoff --question` 으로 물어라.

## Handoff

## Result
