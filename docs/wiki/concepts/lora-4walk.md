---
status: active
description: "4walk LoRA(svntax_dev)의 설계 사양과 klein 4B base 전용 조건, 16GB 실측, T5 시트 통생성 결과, 현재 파이프라인에서의 위치"
tags: [concept, model, lora, klein, comfyui]
aliases: [4walk LoRA, 4-Walk Small, FLUX.2 klein 4B, pixel-art-xl]
confidence: 3
created: 2026-12-13
---
# lora-4walk
4walk LoRA(svntax_dev)는 klein 4B base 위에서 512² 캔버스에 4×4 방향별 시트를 뽑도록 학습된 LoRA다. "캐릭터가 작다"는 버그가 아니라 설계 사양이고, T5 시트 통생성 실측은 best-effort·experimental 판정이며 화면은 걷기 HD 본대만 부른다.

## First Principles
- LoRA는 학습 해상도에 갇힌다(검증 전) — 4walk의 학습 해상도는 512²이고 1024² 확장 검증 사례는 조사 시점 어디에도 없었다(Case 53).
- distilled와 base는 별개 파일이다 — 둘 다 7,751,105,712B라 헤더를 안 보면 구분 불가(Case 29). LoRA README: "Does this LoRA work with FLUX.2 Klein 4B distilled? — No. It's technically compatible, but the distilled model ruins the quality of the pixels and the consistency. Use the base model."
- 모델 교체만으로 "작다"는 풀리지 않는다 — 구조적 한계(Case 53). 캐릭터 절대 크기는 칸 크기 실험으로 따로 실측했다([[model-selection]]).

## Details
**설계 사양**(Case 53·80)
- 사양은 "512²에서 4×4 시트, 캐릭터 32×32". 학습 해상도 512², k-centroid 4배 다운 권장(512² 고정 권장, 4배 다운→128²). 파일 88MB, bf16 ~13GB / fp8 ~10GB.
- 뒷면 행 드리프트는 제작자 자인. 논리해상 32×32라 HD 청키 기준과 불일치(Case 78).
- E1(4walk@1024)은 미검증 영역 테스트였다 → 뒤에 T4Direction1024(klein base·1024² 4×4 4방향)로 실측: 4세대 전부 성공 34.7s/장, 칸 256px·캐릭터높이 max 188~204px(Case 80 비고).

**base 전용**(Case 29)
- `flux-2-klein-4b.safetensors`(distilled)와 `flux-2-klein-base-4b.safetensors`(base)는 HF에 나란히 있다. LoRA 파일 `pixel_4walk_small_flux2_klein_base_4b_v1.safetensors` 92,426,736B(헤더 160 tensors BF16, step 3000·epoch 149).
- 템플릿은 ckpt_name으로 어느 파일인지 명시해야 한다 — "klein"만으로는 distilled/base가 갈린다. 상수는 `DEFAULT_KLEIN_BASE`로 base만 가리킨다.

**공식 워크플로**(Case 29) — `flux2_klein_image_edit_4b_base_pixel_spritesheet_workflow.json`(48,828B). 템플릿 `t4_direction.json`은 이 그래프의 API 형식 이식.
- UNETLoader → LoraLoaderModelOnly(4walk, 1.0) → CFGGuider(cfg 5) ← ReferenceLatent ×2(positive·negative 양쪽 conditioning에 참조 latent 부착) ← VAEEncode(ImageScaleToTotalPixels nearest-exact 1MP).
- Flux2Scheduler(20 steps, 512, 512)·EmptyFlux2LatentImage(512², 1)·KSamplerSelect(euler)·CLIPLoader(qwen_3_4b, flux2). 512²는 "the size of the spritesheets used in training"(README).

**klein 4B 16GB 실측**(Case 17 — distilled·1024²·CFGGuider 1.0·4 steps. base 변형은 cfg 5·20 steps)
- 구성: diffusion 7.75GB(7,751,105,712B·149 tensors) + Qwen3-4B TE 8.04GB(8,044,982,048B·398 tensors) + Flux2 VAE 0.34GB(336,211,292B·251 tensors). 커스텀 노드 0개.
- VRAM 피크 15,744MiB / 16,384MiB(96%) — nvidia-smi 174 샘플, TE 인코딩 후 오프로드 관측(15.6GB→13.5GB). baseline idle 2,037MiB.
- cold 170.54s(재시작 직후) / 선행 런 93.49s — 범위로 기록. warm 2.82s(4-step 1024²), wall 3.4s.
- 피크 96%는 타이트 — 1024² 초과·배치·레퍼런스 다중 입력 시 FP8 TE(qwen_3_4b_fp4_flux2 3.85GB) 또는 --lowvram 검토 대상.

**T5 4×4 시트 통생성**(Case 32 — klein base+4walk 512²·20 steps·cfg 5)
- 라이브 2회: 1차 실패 1803.43s(600s 타임아웃×3 — 가이드를 raw RGBA로 전송해 LoadImage가 "cannot identify image file" 거부), 2차 성공 57.5s(생성 55.9s).
- 4행이 뚜렷이 다른 방향, 경계 100% 플랫 그린(가이드 재출력 금지 조항 작동). 등록 오차(상체 무게중심 드리프트) 0~1px, shared 팔레트 32색, 셀당 가시 192~270/1024.
- 행별 gait max_pair — front 27%·left 31%·right 32%·back 18% → 전 행 40% 미만 → overall=best-effort, walk_status=experimental.
- T4 1차 라이브(Case 30): klein 특유의 회화적 그린(26,210,12)에서 매트 키 검출 실패 → 마젠타 기본값(keyed_px 0). 방향 게이트는 2회 연속 4/4 inconclusive — 중앙 정렬 스프라이트는 알파 무게중심 쏠림이 없다.

**pixel-art-xl LoRA**(Case 13)
- `pixel-art-xl.safetensors` 170,543,052 bytes — HF resolve URL 무토큰 200 OK(CivitAI v1.1과 동일 크기). 트리거 `pixelartstyle`, SDXL Base와 조합.
- 헤더 길이 311,840 → tensor 2,166개 전부 lora 키, network_dim 32 — 끊긴 다운로드·HTML 에러페이지를 걸러내는 검증.

**현재 위치**(Case 76·86·87·88, 12-12 Case 72)
- 걷기: 권고된 경로는 실행 기록 없음 — 이후 걷기 실측은 SDXL OpenPose 프레임별 재생성. 입력은 4walk 런 산출물 `source-sheet-v1-301.png`(512² 4×4, 셀 128²) — 셀에서 매트→뼈대 추출→1024² ControlNet 생성→조립 16/16, 시트 4096², 총 255s.
- 방향: t4 방향 생성을 klein 512²(캐릭터 32px 잠금)에서 hassaku 1024²로 교체(Case 72 HD 방향 시트).
- t5_generate_walksheet는 화면이 부르지 않는다(화면 배선 없는 10개 중 하나) — "구 t5 4walk 경로의 와이어는 폴백 존치(백엔드 t5_generate_walksheet)와 함께 백엔드가 소유한다 — 프론트는 걷기 HD 본대만 안다."
- spritekiln Workflow 09 — FLUX.2 klein base + svntax 4-walk sheet LoRA, 512 렌더→128×128 4방향 시트(52초). 같은 접근(계획 v1도 24GB — 미채택, 기법만 차용).

## Related
- [[t4-direction-hd]] — 4walk T4 템플릿 계열의 방향 생성과 hassaku 1024² 전환
- [[walk-hd-pipeline]] — 4walk 시트에서 뼈대를 추출해 프레임별 재생성하는 현행 걷기 경로
- [[model-selection]] — 4walk 사양이 모델 선정 방향 전환으로 이어진 경위
- [[candidate-license-vram-matrix]] — 4walk·klein 계열 후보의 라이선스·VRAM 축
- [[local-only-constraint]] — klein·LoRA 전부 로컬 16GB 실행 전제
- [[assetsmith-m1]] — T4·T5가 속한 마일스톤

## Grounding (References)
- [[2026-12-10]] — Case 13, 17 · hash:6df3d27, hash:39c50ae
- [[2026-12-11]] — Case 29, 30, 32 · hash:da40164, hash:9b71fa4, hash:bdb73d7
- [[2026-12-12]] — Case 53, 72(HD 방향 시트 매트)
- [[2026-12-13]] — Case 76, 78, 80, 86, 87, 88 · hash:a8d09e2
