---
status: active
description: "모델·LoRA 후보 12종의 16GB 적재·라이선스·해상도·토큰 비교표, 후보별 프레임 간 신원 공급원, 걸러진 후보와 문서 간 상충"
tags: [concept, model, lora, license, vram]
aliases: [모델 LoRA 후보 비교표, 16GB 적재 축, 라이선스 매트릭스]
confidence: 3
created: 2026-12-13
---
# candidate-license-vram-matrix
2026-12-12 조사(Hugging Face·Civitai·GitHub·Reddit·공식 문서)로 만든 모델·LoRA 후보 비교표다. 축은 16GB 적재·라이선스·해상도·토큰이고, 하드 제약은 외부 API 금지·로컬 16GB다. 조사 시점 채택 0 — 전부 "직접 돌려야 아는 것"(미검증)이며 실험·다운로드는 하지 않았다.

## First Principles
- 라이선스는 모델·LoRA·버전 단위로 확인한다 — LoRA가 상업 허용이어도 베이스가 non-commercial일 수 있고(후보 3), v1.1과 v2.0이 다르다(Illustrious-XL)(Case 78·80).
- 토큰 필요 여부를 축에 넣어 검증 순서를 정한다 — 토큰 불필요(HF) 후보가 최우선 검증 대상(Case 78).
- 후보마다 프레임 간 신원을 어디서 얻는지가 다르다 — 같은 픽셀 스프라이트 LoRA라도 장치가 다르다(Case 80).
- 이름에 Pixel이 들어간다고 픽셀아트로 보지 않는다 — PixelWave는 픽셀아트 모델이 아니었다(Case 78).

## Details
**후보 비교표**(Case 80 — 크기·VRAM은 16GB 기준)
| # | 후보 | 크기·VRAM(16GB 기준) | 라이선스 | 해상도·판정 |
|---|---|---|---|---|
| 1 | 4-Walk Small(svntax_dev, klein 4B) — 기준선 | 88MB; bf16 ~13GB / fp8 ~10GB | Civitai상 상업 허용(데이터 CC BY 4.0) | 512² 고정 권장, 4배 다운→128² |
| 2 | Limbicnation/pixel-art-lora(klein 4B) | rank64; fp8 ~10GB | Apache 2.0(학습데이터 CC0) | 512² RGBA 투명배경 4step; 단일 스프라이트 — 시트 LoRA 아님; 월 14,205 다운로드·68 좋아요 |
| 3 | High Resolution Pixel Art(koute, klein 9B) | 260MB; fp8 ~14GB → 1024² 적재 가능, bf16 ~29GB 불가 | LoRA 상업 허용, 베이스 non-commercial | 1024²+ → 4배 nearest 다운; 제작자 "V0, 만족스럽진 않다" |
| 4 | XPixel FLUX.2 LoRA(rhinoc, klein 4B) | 94MB; fp8 ~10GB | LoRA CC BY-SA 4.0, 베이스 Apache 2.0 | image→pixel 변환기, 8배수 입력(512²→64px); 2026-12-07 공개·39 다운로드 |
| 5 | rd-flow-64(독립 271M) | fp16 542MB; 2GB GPU/CPU | 모델 non-commercial, 생성 이미지는 상업 OK | 64×64 RGBA 네이티브; T2I만; 월 11,881 다운로드 |
| 6 | RPG Top Down 4 Direction Walk Cycle [Pony] | LoRA 수 MB; SDXL fp16 ~8GB | 상업 허용, 크레딧 불요 | 384×640 고정, 출력 후 8배 다운; 3,074 다운로드 |
| 7 | Qwen-Image-2512 + Pixel Art LoRA | DiT bf16 14.2GB — Q4_K_M GGUF 권장, FP8은 오프로드 필요 | Apache 2.0 | 픽셀아트 용도 부정적; Qwen-Edit는 포즈 이관용으로 호평 |
| 8 | Tidwell32/comfyui-sprite-generator | Qwen-Edit GGUF Q3 ~8-10GB | 라이선스 명시 없음 | Qwen-Edit 포즈 이관 → SDXL 픽셀 LoRA → 64px; 별 12 |
| 9 | Wan2.2 i2v → 스프라이트 시트(fellowricky) | Wan 14B i2v 480p, GGUF 양자+오프로드, 768² 클립당 ~10분 | Wan2.2 Apache 2.0, 워크플로 라이선스 미상 | 프레임 64×64(다운 후); 이용자 후기 소수 |
| 10 | 3D 파이프라인(Hunyuan3D → Mixamo) | ~16GB VRAM 명시 | 도구별 상이(Hunyuan 3D 무료) | 시트당 프레임 6개; 최대 공수 |
- 관찰 대상·단일 프레임용: 11번 Chroma1-Radiance(파일 크기 확인 못함·실험판), 12번 Z-Image Turbo 6B(6B·~8-16GB·8step, 시트/걷기 LoRA는 발견 못함).
- 토큰: Civitai 계정 필요 = 3·4·6·9번, 나머지는 불필요. 제외 — Comfy Hub "Sprite Sheet Generator"(Nano Banana Pro = Gemini API 클라우드 생성), PixelLab(클라우드 유료).
- 커뮤니티(Qwen 픽셀 LoRA): "스타일은 흉내 내지만 픽셀 규칙은 따르지 않는다"(iChrist, +5)·"제대로 픽셀아트를 하는 모델/LoRA를 아직 못 봤다"(ih2810). 총론 — 확산 출력에 후단 다운스케일 필수.

**프레임 간 신원 공급원**(Case 80): 시트 LoRA(1·6) · edit 참조 조건(2·8) · 영상 모델의 시간 일관성(9) · 지오메트리(10) · 원본 시퀀스에 위임(4) · 프롬프트 수준(5) · 신원 장치 없음(3).

**라이선스 축**(Case 78)
- FLUX.2-klein-4B 베이스 7.76GB — Apache 2.0, gated 없음. klein 9B는 FLUX Non-Commercial v2.1 + HF gated(koute High-Res 항목).
- Illustrious-XL v2.0 6.94GB — creativeml-openrail-m = 상업 가능. v1.1은 `other`(비상업 계열)라 v2.0을 쓸 것. NoobAI-XL은 `other` — 상업 전 확인 필요.
- 상업 전면 허용: news_v_com Game Character Sprites(Illustrious) 217MB, zukemax CharSheet/Turnaround Gen(Illustrious) 162MB. RentCivit만: MiaoMiao Pixel, Pixel Art Diffusion XL(Yamer).
- 걸러진 것: MiaoMiao Pixel(진짜 청키 픽셀·품질 최상이나 상업 이미지 판매 허용 안 됨) · PixelWave(픽셀아트 모델 아님) · koute High-Res(4px 미세픽셀 — 목표의 대형 블록과 반대 방향) · Qwen-Image-2512(bf16 57.7GB — 배제 권고) · fal/flux-2-klein-4b-spritesheet-lora(오브젝트 학습·캐릭터 미검증) · svntax_dev 4-Walk Small(논리해상 32×32 — HD 청키와 불일치).

**Qwen-Image-Edit 포즈 이관 후보**(Case 79)
- 2509: 다중 참조 최대 3장, 스켈레톤 네이티브 인식("supplying one signals a pose-transfer task directly—no LoRA required"). 16GB — Q4_K_M(13.2GB) / Q5_K_S(14.3GB) GGUF, Lightning LoRA(4–8스텝)로 단축.
- 2511이 편집 일관성·신원 유지를 추가 개선 — 2509보다 2511 우선 검토 권고. 단 첫 실험은 2509 템플릿·Q4_K_M이고, autopsy는 2511의 16GB 직행이 막힌다고 적었으며, workflow-survey §3은 "20B라 Q4 이하 품질 저하"라고 적었다(Case 79 비고).

**표준 도구**(Case 80): 업스케일 4x-NXbrz / 4x-scalenx / 4x-PixelPerfectV4, k-centroid 다운스케일(PixelArtResizer 노드), 그리드 정합화 Retro-Diffusion/pixel-art-fixer. 4xNomosWebphoto류 사진업스케일러는 픽셀 그리드를 뭉개 부적합. 상세는 [[k-centroid]].

**문서 간 상충**
- 정정: 한 문서가 klein 4B base를 "bf16 16GB 내 여유, 4스텝"·1안을 "4스텝 고속"이라 적었으나 4스텝은 distilled 레시피다 — base는 cfg 5·20 steps([[lora-4walk]]).
- koute High-Res(후보 3): 이 표는 실험 순위 ④에 올렸으나 character-sheet-models(Case 78)는 반대 판정 — 순위가 문서마다 다르다.
- 후보 9(fellowricky): 이 표는 "프레임 간 시간적 일관성이 확산 모델 중 최강"이지만 갤러리 직접 확인으로는 "검 형상이 프레임마다 변형·소실, 망토 윤곽 흔들림"(Case 80 비고).
- 후보 1의 "검증 안 됨"은 문서 작성 시점 기준 — 뒤에 T4Direction1024 실측 4세대 전부 성공 34.7s/장(Case 80 비고).
- Wan2.2 I2V 14B의 16GB 수치가 두 문서가 다르다 — Q8 GGUF 1200×944·121프레임=4분(5070 Ti 16GB 보고) vs mor-o Q5·512×512 피크 ~18GB(24GB 카드 측정). 경로가 다르고(Kijai WanVideoWrapper vs `WanImageToVideo`) 어느 것도 우리 실측이 아니다(Case 79 비고).

## Related
- [[model-selection]] — 이 표가 입력된 모델 선정 결정
- [[local-only-constraint]] — 클라우드 생성 워크플로가 제외 항목인 이유
- [[lora-4walk]] — 기준선(후보 1)의 사양과 klein base/distilled 구분
- [[k-centroid]] — 표준 다운스케일 도구
- [[identity-drift]] — Qwen-Edit 병렬 참조가 푸는 문제

## Grounding (References)
- [[2026-12-13]] — Case 78, 79, 80 · hash:a8d09e2
