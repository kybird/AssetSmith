---
title: 리깅 기본 자세 — A-포즈 생성(정자세·단색 배경)
status: done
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
- [x] #1 프롬프트만으로(새 가중치 없이) 로컬 Illustrious 체크포인트로 A-포즈 정면 전신 후보 3장 이상을 생성해 저장한다 — 팔다리가 몸통과 겹치지 않는지 접촉 인쇄물로 확인
- [x] #2 A-포즈 프롬프트 규격(팔·다리 벌림, 정면, 단색 배경, 금지어)과 적합성 판정 기준이 문서로 남는다
- [x] #3 ControlNet 뼈대 그림(A-포즈 스켈레톤) 조건 경로는 워크플로만 준비하고, 가중치 승인 뒤 프롬프트-only 결과와 비교해 기록한다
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
- 2026-12-12T20:04+09:00 — 이월 AC#3 비교 실행 완료(2026-12-12 밤, 오케스트레이터 직접 실행 — 승인 가중치 배치 직후). 결과는 조사 문서 §9(docs/reference/research/2026-12-12-rigpose-trial.md)와 접촉 인쇄물 docs/reference/rig-trial/apose/ctl/ 에 있다. 요지: 같은 시드 6개·같은 프롬프트(음수 v2 첫 실전)로 ①프롬프트만 4/6 적합(팔 벌림 편차, 양손 합장 결함은 0/6 — v2 효과 예비적 확인) ②포즈 조건(DiffControlNetLoader + DWPreprocessor, strength 1.0) 6/6 적합·시드 간 자세 편차 0, 캐릭터 생김새 유지, 10~13s/장. 결론: 리깅 기본 자세 생성은 포즈 조건 경우가 표준 — 수율보다 일관성(파츠 분리 계획 가능)이 값지다. hassaku+DiffControlNetLoader 실행 오류 0(호환 확인 — §7 의 미확인 항목 해소). 앱 연결은 '포즈 조건 재그림' 카드가 맡는다.

## Handoff
- 2026-12-12T18:14+09:00 — QUESTION: 완료보고(AC#1·#2·#3 — 커밋 8da98ae, docs/reference 한정 7파일, 새 가중치·노드·pip 0건). [AC#1] hassaku 체크포인트로 시드 8개 생성(832x1216, steps 28, cfg 6, dpmpp_2m/karras, EmptyLatentImage) — 소요: 첫 장 54.4s(체크포인트 로드), 이후 장당 8.0~8.1s, 총 107s. 근거: 생성 스크립트 로그 마지막 줄 'ALL DONE'(각 줄 'SEED 20261213 DONE 54.4s' 형식). 육안 판정으로 적합 3장 선정(20261213 표준 A-포즈 열린 손·20261214 표준·20261218 주먹 클린치)+부분 적합 1장(20261219 셰러그 변형) — apose-ok-*.png 3장 원해상도+apose-partial-1장+contact-sheet.jpg(8시드 전부+한글 판정 라벨, 접촉 인쇄물). 2인 결함 0건('solo, only one character'+부정어 유효), T-pose 누수 0건('T-pose, arms raised, arms horizontal' 금지어 유효). [AC#2] 문서 docs/reference/research/2026-12-12-rigpose-trial.md — 프롬프트 규격 v1(양수·음수 전문)+음수 v2(시행착오 반영)와 적합성 판정 기준 5축(팔-몸통 겹침/손-허벅지 접촉/다리 사이/소품/자세 분류) 수록. 핵심 발견: 최다 결함은 '양손 합장' 계열 4/8(20261215·16·17·20 전부 이 결함) — 음수에 'hands together, clasped hands, praying, hands in front of chest, hunched, crouching, shrug' 추가 필요(수율 37.5% 개선 예측, 미검증). charsheet LoRA는 models/loras에 없음(실재 gemma·ltx 2종·pixel-art-xl·pixel_4walk 4파일 확인) — 프롬프트-only 진행. [AC#3] ControlNet 뼈대 조건 워크플로는 JSON 준비만(미실행 — models/controlnet 비어 있음): apose/apose-controlnet-workflow.json — LoadImage→DWPreprocessor(bbox_detector None, pose_estimator dw-ll_ucoco_384.onnx)→ControlNetLoader→ControlNetApplyAdvanced(strength 1.0, vae 연결)→KSampler. 근거: JSON 유효성 검사 출력 마지막 줄 'JSON valid'. 가중치 후보(승인 대상): xinsir/controlnet-openpose-sdxl-1.0 — diffusion_pytorch_model.safetensors 2,502,139,104B, HF API 태그 apache-2.0(용량·라이선스는 HF 메타데이터 API 조회, 다운로드 아님). 단 diffusers 포맷이라 ComfyUI 단일파일 로드 가부는 미확인(승인 시점에 변환본 재확인 필요). 대안 thibegg 저장소는 HF API가 HTTP 401로 조회 불가 — 배제 근거 기록. [산출] docs/reference/rig-trial/apose/ 합계 3,127KB(5MB 이내 — 근거: 저장 스크립트 마지막 줄 'apose total 3127 KB'). 생성 원본 8장은 ComfyUI/output/rigpose/(실행 부산물, 미커밋). [다음] 승인 후 ControlNet 비교 실행이 이 카드 남은 항목 — 프롬프트-only 후보 3장 중 20261213(마스터와 동일 시드)을 스켈레톤 소스로 쓰면 캐릭터 일관성이 유지된다. 판단 요청: ① xinsir controlnet 2.5GB 승인 여부(diffusers 포맷 로드 문제 확인 필요 포함) ② 다음 A-포즈 실행부터 음수 v2 표준 적용 여부.

## Result
- 2026-12-12T18:15+09:00 — AC#1 통과 — 로컬 Illustrious 체크포인트(hassakuXLIllustrious_v30, 새 가중치 0)로 A-포즈 후보 8장 생성(832×1216·28 steps·총 107s, 첫 장 54.4s 로드, 이후 8.0~8.1s/장). 육안 판정 적합 3장(시드 20261213 열린 손·20261214 표준·20261218 주먹) + 부분 적합 1장(20261219 셔러그 변형, 마디 3/4) 저장, 접촉 인쇄물 docs/reference/rig-trial/apose/contact-sheet.jpg. 오케스트레이터가 접촉 인쇄물을 직접 확인: 적합 3장은 팔이 몸통에서 떨어져 있고 다리가 벌어져 있으며 단색 배경 — 리깅 입력으로 쓸 만하다. 2인·T-pose 누수 0건. 최다 결함은 양손 합장 계열(4/8). AC#2 통과 — 문서 docs/reference/research/2026-12-12-rigpose-trial.md: 프롬프트 규격(양수·음수 v1·음수 v2)과 판정 기준 5축. 음수 v2 는 표준으로 채택(개선 효과는 미검증 — 문서에 명시). AC#3 부분 — ControlNet 뼈대 그림 조건 워크플로는 JSON 으로 준비(apose/apose-controlnet-workflow.json, 미실행 — models/controlnet 비어 있음). 비교 실행은 ControlNet 가중치 사용자 승인 뒤 '포즈 조건 재그림' 카드로 이관한다(이 카드에서는 미완). 후보: xinsir/controlnet-openpose-sdxl-1.0 2,502,139,104B(HF API 태그 apache-2.0, diffusers 포맷 — ComfyUI 단일파일 로드 가능 여부 미확인, DiffControlNetLoader 후보). 커밋 8da98ae(docs/reference 7파일, apose/ 3.1MB). 수율 37.5%(3/8) — 프롬프트-only 기준.
