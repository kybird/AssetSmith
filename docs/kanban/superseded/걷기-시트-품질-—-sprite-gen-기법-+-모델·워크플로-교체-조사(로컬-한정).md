---
title: 걷기 시트 품질 — sprite-gen 기법 + 모델·워크플로 교체 조사(로컬 한정)
status: superseded
ordinal: 49000
created: 2026-12-12
milestone: 무소속
superseded_by: ["걷기 프레임 고해상도 — 기존 시트 뼈대 추출 후 ControlNet 프레임별 재생성"]
---

## Goal
<!-- kanban:goal:begin -->

<!-- kanban:goal:end -->

## Acceptance Criteria
<!-- kanban:ac:begin -->
<!-- kanban:ac:end -->

## Plan

## Notes
- 2026-12-12T14:07+09:00 — **무엇을 할 것**: 사용자 판결(2026-12-12) — v1 참조 기반 걷기 시트는 '캐릭터가 너무 작다, 퀄리티가 너무 떨어졌다'로 기각. (1) D:\Project\sprite-gen(읽기만)에서 캐릭터 점유율·선명도·프레임 간 일관성을 올리는 기법을 뽑는다. (2) 커뮤니티 조사로 로컬 16GB ComfyUI 에서 쓸 수 있는 픽셀아트 스프라이트 시트 모델·LoRA·워크플로 후보를 출처 URL 과 함께 모은다(포즈 주도 생성, 비디오 모델→프레임 분할, 편집 모델로 방향 전환, 업스케일/다운스케일 순서). (3) 후보별 실험 순서와 '확인해야 할 것'을 정하고, 같은 시드·같은 프롬프트로 현행 klein 4B + 4walk 기준선과 A/B 비교 이미지를 만든다. 결과는 사용자에게 이미지로 보고하고 사용자가 고른다.
**무엇을 건드리지 말 것**: 외부 API(클라우드 생성 서비스) 사용 금지 — 사용자의 제약. 원본 D:\Project\ToySurvival·C:\Project\ToyServer2(서브모듈 포함)·D:\Project\ToySurvival_Unity·D:\Project\sprite-gen 은 읽기만. 게이트·임계값을 통과시키려고 조정하지 말 것.
**어디서 틀리기 쉬운가**: A/B 에서 변수를 둘 이상 바꾸면 효과가 분리되지 않는다(Case 43 반패턴). 제작자 홍보용 예시만 믿고 후보로 올리지 말 것 — 가중치 크기·VRAM·라이선스·토큰 필요 여부를 출처로 확인. 자동 지표 통과는 품질 보증이 아니다(walk_status best-effort).
- 2026-12-12T14:15+09:00 — [오케스트레이터 2026-12-12 — 조사 결과와 실험 순서] 핵심 발견: 4walk LoRA 설계 사양이 '512² 시트·캐릭터 32×32'(제작자 HF 카드)라 작게 나오는 것은 스펙이다. 1024² 확장 검증 사례는 없음(학습 해상도 512²). 커뮤니티 표준 해법 = '프레임별 큰 생성 → 정확한 배수 축소(k-centroid/nearest) → 조립' (sprite-gen CELL_SIZE_DEFAULT=256, crown 19%/floor 81% 가이드, 행당 4~6프레임, 9·12프레임 금지와 일치). 후보: Limbicnation/pixel-art-lora(klein 4B, Apache 2.0, 투명배경 단일 스프라이트), SDXL+pixel-art-xl+OpenPose ControlNet(WalkingPoseGenerator 로 포즈 시퀀스), Qwen-Image-Edit 2509 GGUF(포즈 이관), Wan2.2 i2v 14B GGUF(시간적 일관성 최강, 디스크 80~120GB), LTX-2.3 22B fp8(보유), klein 9B + koute High-Res Pixel Art LoRA(베이스 non-commercial), rd-flow-64(64px 네이티브, 단일 스프라이트), Tidwell32/comfyui-sprite-generator, mor-o/comfyui-2d-character-pipeline. 제외: Comfy Hub Sprite Sheet Generator·Retro Diffusion API(클라우드). Qwen-Image 픽셀 스타일 LoRA는 그리드 부합 부정 후기. 실험 순서: E1 현행 4walk @1024(진행 중, 다운로드 0) → E2 SDXL+pixel-art-xl+OpenPose 프레임별 1024 생성 → E3 LTX-2.3 i2v → 프레임 추출 → E4 Wan2.2 i2v → E5 klein 9B(라이선스 확인 뒤). 새 노드 설치·가중치 다운로드는 사용자 확인 뒤.
- 2026-12-12T14:43+09:00 — [오케스트레이터 2026-12-12 — 사용자 방향 전환(Case 58)] '조사 결과는 보존하고. 문제는 에니메이션이 아니다. 워크플로우는 고정해야 하고. 우선 캐릭터 시트를 잘만드는 모델을 찾아보자.' → (1) 조사 결과 6건 docs/reference/research/ 보존 + Case 52~58 기록. (2) 걷기·애니메이션 실험 보류 — 이 카드의 걷기 실험 부분은 종결, E2~E5 설치·다운로드는 보류. (3) 워크플로(생성→후처리→게이트→Unity) 고정, 모델 교체만 검토. (4) 후속 카드 '캐릭터 시트 품질 모델 선정'으로 이어감.

## Handoff

## Result
