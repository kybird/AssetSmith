---
title: 포즈 조건 재그림 — 뼈대 포즈 → 뼈대 그림 → ControlNet
status: todo
ordinal: 80000
created: 2026-12-12
depends_on: ["리그 편집기 — 뼈 배치·계층·파츠 연결","다시 그리기 — 뒤 단 명령·인스펙터 섹션·후보·승인"]
milestone: 다시 그리기 — 부분 재생성과 포즈 조건
---

## Goal
<!-- kanban:goal:begin -->
리그 포즈(또는 동작의 한 프레임)를 뼈대 그림으로 렌더해 ControlNet 조건으로 넣고 같은 캐릭터를 그 포즈로 다시 그린다
<!-- kanban:goal:end -->

## Acceptance Criteria
<!-- kanban:ac:begin -->
- [ ] #1 뼈대 데이터에서 DWPose/OpenPose 형식의 뼈대 그림을 렌더한다 — 관절 좌표·색 규칙에 vitest
- [ ] #2 원본·뼈대 그림·프롬프트를 넣은 워크플로가 로컬에서 돌아 결과가 저장된다 — ControlNet 가중치는 사용자 승인 뒤에만 받는다
- [ ] #3 스튜디오에서 포즈를 고르고 [이 포즈로 다시 그리기]로 후보를 만들 수 있다 — 캡처 물증
- [ ] #4 결과 품질(원본 닮음·포즈 일치)을 접촉 인쇄물로 남기고 사용자가 판정한다
<!-- kanban:ac:end -->

## Plan

## Notes
- 2026-12-12T17:26+09:00 — 지시서(2026-12-12). 설계 §12·§13 을 먼저 읽는다.

**무엇을 할 것**
- 뼈대 데이터(관절 좌표·계층)에서 뼈대 그림을 렌더한다 — `src/studio/poseRender.ts`(+vitest). DWPose/OpenPose 의 관절 순서·색 규칙은 `comfyui_controlnet_aux` 소스에서 확인해 주석으로 남긴다.
- 뒤 단: 원본 + 뼈대 그림 + 프롬프트 → ControlNet 조건 워크플로(포즈 강도·시드 조절).
- 앞단: 리그 편집기에서 포즈(또는 동작의 한 프레임)를 고르고 `[이 포즈로 다시 그리기]` → 후보 → 승인.
- 결과는 접촉 인쇄물(contact sheet)로 `docs/reference/` 에 남긴다.

**무엇을 건드리지 말 것**
- ControlNet 가중치는 **사용자 승인 뒤에만** 받는다 — 승인 전에는 워크플로 조립·렌더·시험까지만 하고 `handoff --question` 으로 승인을 묻는다.
- 리그 편집기·다시 그리기 계약 변경 금지. 외부 API 금지.

**어디서 틀리기 쉬운가**
- 뼈대 그림의 관절 순서·색·해상도가 추정기 출력과 다르면 조건이 틀어진다 — 원본 그림에서 추정한 뼈대 그림과 겉보기가 같아야 한다.
- 포즈 조건 강도와 시드가 결과를 크게 좌우한다 — 값별 접촉 인쇄물로 남긴다.
- 작은 픽셀 스프라이트보다 큰 일러스트에서 잘 된다. 확인 못 한 것은 '미확인'으로 적는다.
- 2026-12-12T17:39+09:00 — 보강(2026-12-12, 설계 §14): 모션 뼈대 출처는 스튜디오 리그 포즈 외에 Blender 마네킹 렌더·참고 영상 → DWPose 추정이 될 수 있다(시퀀스 일괄은 '포즈 시퀀스 일괄 재그림' 카드). 일관성을 위해 원본 1장 참조 어댑터(IP-Adapter 계열 또는 FLUX Redux)를 같이 쓰는 경로를 워크플로에 포함하되, 가중치는 사용자 승인 뒤에만 받는다 — `models/ipadapter` 폴더가 없고 `clip_vision`·`style_models` 도 비어 있다.
- 2026-12-12T19:55+09:00 — 가중치 승인(2026-12-12 사용자 "밥아~"→"밥어~"… 정확히는 "밥아"가 아니라 '받어' — 승인 확정). 포즈 조건용 xinsir/controlnet-openpose-sdxl-1.0 `diffusion_pytorch_model.safetensors` 2,502,139,104B(sha256 b8524e55…)를 `models/controlnet/` 으로 오케스트레이터가 다운로드 중. 배치 검증(크기·해시 일치) 뒤 이 카드와 '리깅 기본 자세'(이월된 AC#3 비교 실행)에서 쓴다. 로더는 DiffControlNetLoader — 단일 safetensors 파일이면 충분(config.json 불요, state-dict 키 기반 감지 — 리뷰어가 소스 확인). Illustrious(hassaku) 체크포인트와의 호환은 실행 전 미확인 — 첫 실증에서 확인한다.
- 2026-12-12T19:55+09:00 — (정정) 앞 줄의 이상한 문장("밥아~" 운운)은 오케스트레이터 오타다 — 무시한다. 요지만: 사용자가 2026-12-12 포즈 ControlNet 다운로드를 승인했다("받어"). 대상·용량·해시·배치·로더 사실은 앞 줄 그대로 유효하다.
- 2026-12-12T19:57+09:00 — 다운로드 완료(2026-12-12). `models/controlnet/xinsir-openpose-sdxl-1.0.safetensors` 배치 — 크기 2,502,139,104B·sha256 b8524e557a7df60d081f5d4a0eb109967d107df217943bf88c2d99b9ebcc06c5 둘 다 일치(HF API 값). `GET /object_info/DiffControlNetLoader` 가 이미 목록에 표시(재기동 불필요). 첫 실행에서 Illustrious(hassaku) 호환·효과 세기(strength)·해상도를 확인한다.

## Handoff

## Result
