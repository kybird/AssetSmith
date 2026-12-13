---
status: active
description: "걷기 스프라이트 시트 워크플로 조사(2026-12-12) — 프레임별 고해상도 생성 표준, 순위 1~6, mor-o 16GB 조건, 걷기 검증 기준, 문서 간 상충(보류 중)"
tags: [concept, walk-cycle, workflow, survey]
aliases: [걷기 스프라이트 워크플로 조사, mor-o W2 W3, workflow survey]
confidence: 3
created: 2026-12-13
---
# walk-sprite-workflow-survey
2026-12-12 커뮤니티 워크플로 조사 결론 — 걷기 시트의 표준은 "프레임당 단독 고해상도 생성(1024²급) → 정수배 축소 → 팔레트 양자화"이고 통그리드 생성은 금지다. 조사 문서마다 1위가 다르고 수치는 전부 문헌이라 순위 1~6 전부 미검증이며, 사용자 방향 전환으로 보류 중이다.

## First Principles
- 순위는 품질 비교가 아니라 보유 여부로 갈린다 — 1~3순위는 보유 모델, 4순위부터 다운로드(Case 87).
- 샘플 없는 저장소는 README 주장만으로 채택하지 않는다 — 채택 전에 워크플로 JSON·샘플을 직접 연다(Case 86).
- 비디오 모델의 시간 일관성으로 프레임 정렬을 해결하고 픽셀화·팔레트는 뒤에 붙인다(Case 86).
- 문헌의 VRAM·시간 수치를 실측처럼 인용하지 않는다(Case 87).

## Details
**표준 해법·검증 기준**(Case 54·87)
- WalkingPoseGenerator(AnotherUtils): 코드로 2~16프레임 OpenPose 스켈레톤 배치, VRAM 0. 약점 — 키포인트가 512 캔버스 기준 하드코딩, 512 근처 유지 필요.
- 걷기 검증 기준: 8프레임 최적, foot sliding 방지, 셀 내 실루엣 위치 고정("wobble=정렬 실패"). 최소 4프레임, 재생 6~8FPS.
- 순서 원칙: 고해상도 생성 → 배경 제거(BiRefNet) → 정수 축소 → 제한 팔레트(게임 전체 단일 팔레트).
- SDXL OpenPose 2-pass(프레임당 수십 초)도 포즈만 고정 — 의상·색은 프레임마다 표류 가능.

**순위 1~6**(Case 87 — 문서가 적은 전제)
| 순위 | 조합 | 문서가 적은 전제 |
|---|---|---|
| 1 | SDXL + pixel-art-xl + OpenPose ControlNet, 프레임별 단독 생성 — WalkingPoseGenerator 8프레임 포즈 → 각 프레임 1024² → PixelArt-Detector 8배 축소+팔레트 | 노드만 추가, ControlNet 가중치 수백 MB |
| 2 | LTX-2.3(보유) i2v — 3~5초 클립, first-last-frame 루프 → Video Combine 프레임 저장 | 16GB은 offload 필수·540p 수준 |
| 3 | klein 4B 레퍼런스→턴어라운드/포즈별 1장 | 출처 스레드(1tkf9uc) 본문 검증 실패 — 지원 여부 자체를 시험 |
| 4 | Wan 2.2 i2v 14B GGUF Q4/Q5 + Lightx2v 4-step(mor-o W2→W3 재현) | LTX 결과가 부실하면 이쪽 |
| 5 | Qwen-Image-Edit 2509 Q5 GGUF + Lightning LoRA — 포즈 스켈레톤 입히기 | Q5가 16GB 내장, "20B라 Q4 이하 품질 저하" |
| 6 이하 | FLUX.2-dev-Fun-Controlnet-Union·Wan 2.2 Animate·Hunyuan3D/TripoSR | klein 호환 불확실·모션 소스 영상 필요·3D 뷰 |
- 보유 모델: klein 4B·SDXL·pixel-art-xl·ltx-2.3-22b-dev-fp8. 보드 실험 순서 E는 이 표와 같지 않다 — 3순위·5순위를 빼고 klein 9B를 넣었다.
- 비디오 계열 문헌 수치: mor-o 24GB 튜닝(peak ~22.5GB)·디스크 80~120GB. Wan 2.2 Animate FP8 ~14–16GB·GGUF Q4/Q5 8–12GB. LTX-2.3 distilled fp8 540×960 @16GB ≈ 250초(4090 노트북). FramePack 6GB VRAM 60~120초.

**mor-o W2→W3 골격**(Case 57·86)
- 샘플 직접 확인(4224×128·33프레임) — 셀 기준선·크기 안정, 지각 변동 없음. 단 안티앨리어스드 화풍이라 픽셀 격자 스냅 없음. 4방향은 키프레임 4장(각 방향)→W2 4회.
- W2(영상): `WanImageToVideo` 단일 키프레임 i2v — high/low noise lightx2v Q5_K_M GGUF 각 ~10.8GB, `umt5-xxl-encoder-Q5_K_M.gguf`, `wan_2.1_vae.safetensors`(2.2 VAE를 쓰면 "36 vs 64 channels"). 512×512·33프레임(4n+1)·16fps, KSamplerAdvanced 2단계(각 4 steps), seed 12345.
- W3(조립): BiRefNetRMBG → 알파 브랜치(마스크 반전 필수) + Rec.601 그레이스케일 → `ImageScale` 128 → `ImageFromBatch`+`ImageStitch`. 픽셀화·팔레트는 spritekiln `SK Pixel Perfect`/`SK Palette` 노드를 W3 뒤에 붙임(모델 추가 다운로드 없음).
- 16GB 조건: 측정 피크 ~18GB(stage 로드 16→샘플링 18→언로드 6→VAE 8) → 두 expert를 Q4_K_M(~8.5GB) 또는 Q3_K_M, UMT5도 Q4(~2.5GB), NUM_FRAMES 33→17~25, 해상도 512 유지. `VRAMUnloadModel` 언로드 훅이 생존 조건.
- 다운로드(Q4 교체 가정, 핵심 걷기 루프): 약 20~22GB. Q4 전환 피크 약 12~14GB는 문서 근거가 아닌 용량 산술 추정 — 첫 실행 실측 필수.

**Tidwell32·Civitai V1·V2**(Case 57·86)
- Tidwell32: Qwen-Edit-2509 Q3_K_M + 스켈레톤 병렬 참조 구조는 16GB 이식성 최고이나 공개 샘플 산출물이 없어 품질 판정 불가. 프레임 간 정렬 장치·시트 조립 노드 없음(기각 — 포즈별 개별 생성).
- Civitai V1(fellowricky): 갤러리 직접 확인 — 검 형상이 프레임마다 변형·소실, 망토 윤곽 흔들림(64px 셀). Civitai V2(Eloque)는 Qwen-Image-Edit-2511 bf16 ~40GB급 — 16GB 직행 사실상 막힘(GGUF 존재 여부 미확인).

**문서 간 상충**
- 1위가 문서마다 다르다: survey는 SDXL+OpenPose 프레임별, autopsy는 mor-o W2→W3, deep-dive는 Qwen 병렬 이관 — 셋 다 실측 전이라 어느 것도 확정이 아니다(Case 86·87).
- mor-o 피크: autopsy ~18GB vs survey ~22.5GB(24GB 튜닝).
- 포즈별 개별 생성(Tidwell32) 대 비디오 시간 일관성(mor-o)의 우열이 반대다 — autopsy는 포즈별 개별 생성을 더 불안정하다고 보고, survey 1순위·deep-dive 1위는 포즈별 개별 생성이다(Case 86).
- 이후 걷기 실측은 1순위 레시피와 다르다 — 체크포인트 hassaku, 뼈대는 WalkingPoseGenerator 합성이 아니라 기존 4walk 시트의 DWPreprocessor 추출(Case 87 비고). 권고된 경로(`WanImageToVideo`·`image_qwen_image_edit`·`PixelArt-Detector`)는 실행 기록이 없다(Case 86 비고).

**상태**: 걷기(애니메이션) 단계로 돌아올 때의 1순위 경로로 기록, 현재는 보류 — 캐릭터 시트 모델 선정이 우선(Case 57).

## Related
- [[pose-skeleton-source]] — 순위별 뼈대 합성과 기존 시트 추출 갈래
- [[identity-drift]] — 비디오 시간 일관성·편집 참조가 푸는 프레임 간 신원
- [[controlnet-sdxl-graph]] — 1순위(SDXL + OpenPose 프레임별)의 그래프
- [[walk-hd-pipeline]] — 조사 뒤 실제로 실측한 걷기 경로
- [[local-only-constraint]] — 외부 API 워크플로를 뺀 전제
- [[candidate-license-vram-matrix]] — 후보별 VRAM·라이선스 축
- [[character-sheet-quality]] — 걷기 보류의 근거가 된 품질 판정

## Grounding (References)
- [[2026-12-12]] — Case 54, 57
- [[2026-12-13]] — Case 86, 87 · hash:a8d09e2
