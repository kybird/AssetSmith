# 조사 — 프레임 시퀀스 캐릭터 일관성 심층 (2026-12-12)

> 조사 방법: 공식 문서·GitHub issue·arXiv·HuggingFace·블로그 원문 직접 확인(Reddit은 차단 → 검색 요약 보강, 명시).
> 하드 제약: 외부 API 금지·로컬 16GB. 보존 사유: 사용자 지시(2026-12-12). 원문은 에이전트 보고 그대로.

## 1. 캐릭터 전용 LoRA

**FLUX.2 klein 4B — 16GB 학습 가능, 공식 지원.** BFL 공식 문서: 4B Base는 **12GB+ VRAM / 32GB RAM**이면 충분(4060 Ti 16GB가 예시 카드로 명시), 캐릭터 LoRA는 공식 유스케이스로 **1500–3000 스텝, LR 8e-5~1e-4, 1024px+ 이미지, 다양한 포즈·각도·조명 데이터셋**(턴어라운드 포함 권장), 학습 시간 "1–3 hours on consumer GPUs" ([BFL docs](https://docs.bfl.ml/flux_2/flux2_klein_training)). [HF 공식 블로그](https://huggingface.co/blog/black-forest-labs/flux-2-klein-lora): bf16 가중치 ~13GB, 4090에서 1800스텝 1시간 미만, LR 1e-4. 9B는 공식 기준 22GB+라 16GB 미달이나, 커뮤니티에서 "train Flux2 Klein 9b on 12gb VRAM / 32gb RAM" 성공 보고 존재(aggressive offload 시) ([PSA 스레드](https://www.reddit.com/r/StableDiffusion/comments/1qgg7j1/)). RunComfy 분석: 16GB에서는 **4B가 실용 선택**(512/768 해상도, batch 1, 양자화), 9B는 레이어 오프로드 버그로 조기 OOM 사례 보고 ([RunComfy](https://www.runcomfy.com/trainer/ai-toolkit/flux-2-klein-16gb-vram-training)).

**캐릭터 유사도 실전 보고(4B)**: 38장·5000스텝·LR 1e-4로 "excellent likeness"(단, 일부 body 변형) 보고와, "많은 사람이 유사도 확보에 실패" 보고가 공존 — 변동성 큼 ([메가스레드 요약](https://www.reddit.com/r/StableDiffusion/comments/1qg2sjg/), [tips 스레드](https://www.reddit.com/r/StableDiffusion/comments/1qoiv8j/)). 9B 고유사도 세팅: repeats 90–120/장, rank 16, grad-accum 1 권장 ([RunComfy 9B 가이드](https://www.runcomfy.com/trainer/ai-toolkit/ai-toolkit-flux-klein-9b-high-likeness-character-training)).

**Qwen-Image LoRA**: ai-toolkit에서 **6bit 양자화로 16GB 학습 확인**. ostris issue #550: 최소 VRAM 설정으로 6–10장, 1024 해상도 학습 성공 ([GitHub](https://github.com/ostris/ai-toolkit/issues/550)); 15–20장으로 충분하다는 보고 ([Diffusion Doodles](https://diffusiondoodles.substack.com/p/how-to-train-a-lora-ostris-ai-toolkit)).

**걷기 프레임 시퀀스 실증**: LoRA 단독이 아니라 **LoRA + OpenPose ControlNet** 조합이 정석(프레임마다 스켈레톤 투입). SDXL용 [thibaud OpenPose](https://huggingface.co/thibaud/controlnet-openpose-sdxl-1.0) 성숙. **klein 4B LoRA로 걷기 프레임 시퀀스를 만들었다는 직접 실증은 확인 못함**(2026년 모델이라 사례 축적 전). SDXL 콤보의 img2img 딜레마("낮은 denoise=포즈 안 바뀜, 높은 denoise=신원 붕괴")는 OpenPose로 해결한다는 것이 커뮤니티 합의 ([Lateno 토론](https://community.latenode.com/t/why-is-pose-transfer-with-character-consistency-still-so-difficult-in-2025-looking-for-reliable-image-to-image-solutions-beyond-current-limitations/33329)).

## 2. Qwen-Image-Edit 2509 포즈 이관

**다중 참조 네이티브**: 최대 3장 입력(캐릭터+포즈 분리 참조), OpenPose 스켈레톤을 네이티브 인식 — "supplying one signals a pose-transfer task directly—no LoRA required" ([myAIForce 비교](https://myaiforce.com/flux-kontext-pose-transfer)). ComfyUI 템플릿 `image_qwen_image_edit_2509.json` 공식 제공 ([ComfyUI 블로그](https://blog.comfy.org/p/wan22-animate-and-qwen-image-edit-2509)).

**연쇄 표류 — 정량 확인됨 (중요)**:
- [GitHub Qwen-Image issue #200](https://github.com/QwenLM/Qwen-Image/issues/200) (2025-11-03, 미해결): 로컬에서 **"starts to show strong noise and degradation from around the 5th round, which is even more pronounced in qwen-image-edit-2509"**, HF 데모는 10연속 라운드 유지. 원인으로 반복 VAE encode/decode와 해상도 불일치가 지목됨.
- [FreqEdit 논문 (arXiv 2512.01755)](https://arxiv.org/html/2512.01755): FLUX.1 Kontext와 Qwen-Image 모두 **~5턴까지 안정, 10턴 이상 급격 실패**. 실패 양상: 주제 변형(deformation), 가장자리 과샤프닝, 텍스처 붕괴. **변형은 "as early as the third editing turn"** 발생. 근본 원인은 고주파 정보의 점진 손실이며, 이것이 모델을 "정준(canonical) 표현 — 정면 포즈, 평균적 얼굴"로 회귀시킨다고 분석. Qwen 10턴 LPIPS 0.566 → FreqEdit 적용 시 0.374.

**결론**: 출력을 다음 입력으로 쓰는 **연쇄 전략은 3~5프레임부터 누적 표류**. 대안은 매 프레임을 "원본 캐릭터 1장 + 스켈레톤" 병렬 참조로 처리하는 것 — 다중 참조 기능이 정확히 이 용도. **2511 버전**이 편집 일관성·신원 유지를 추가 개선 ([Qwen 블로그](https://qwen.ai/blog?id=qwen-image-edit-2511), [ComfyUI 블로그](https://blog.comfy.org/p/qwen-image-edit-2511-and-qwen-image)) — 2509보다 2511 우선 검토 권장.

**16GB**: Q4_K_M(13.2GB)/Q5_K_S(14.3GB) GGUF ([LocalAI Master](https://localaimaster.com/blog/qwen-image-edit-local-guide)). 12GB 3060에서 1MP당 ~4분 보고 → 4070 Ti SUPER 16GB에서 프레임당 수 분, Lightning LoRA(4–8스텝)로 단축.

## 3. Flux Kontext dev / Flux2

- 공식 Kontext 논문 자체가 **"character identity drift across edit sequences produced by FLUX.1 Kontext"** 를 시연하며 문제 인정 ([arXiv 2506.15742](https://arxiv.org/html/2506.15742v2)).
- 완화 노하우: "as long as you're not repeatedly editing the same part of the image it shouldn't drift at all" ([r/comfyui 스레드 요약](https://www.reddit.com/r/comfyui/comments/1lsdqeu/)), 주기적 원본 재앵커링.
- **포즈 이관 품질은 Kontext가 Qwen 2509보다 우위**: "Kontext generally preserves facial features more reliably... a warped identity is far harder to fix", 복잡한 포즈 변화에서 "Kontext usually wins". Kontext ~2MP 안정 vs Qwen ~1MP. 속도는 Qwen+Lightning이 빠름 ([myAIForce](https://myaiforce.com/flux-kontext-pose-transfer)).
- **12B Kontext vs 4B klein**: Kontext dev 12B는 16GB에서 FP8+오프로드 추론 가능하나 무거움. klein 4B는 base 모델(학습용)이고 Kontext류 즉석 편집 weights는 별도 — **klein 4B로 Kontext 대체 편집을 했다는 커뮤니티 데이터는 확인 못함**. klein의 역할은 위 1번(LoRA 학습).

## 4. IP-Adapter / PuLID 전신

합의된 역할 분담: **PuLID=얼굴 신원, IP-Adapter=전신·의상**. "PuLID doesn't fully replace IPAdapter — it excels at facial consistency... weaker for full-body/costume transfer, which is where IPAdapter still wins" ([Medium](https://medium.com/@tchpnk/pulid-consistent-faces-for-flux-blazing-fast-2024-54c15faf82dd)). 실전 정석은 **PuLID(얼굴) + IPAdapter+ClipVision(의상/몸)** 조합 ([r/comfyui 사례](https://www.reddit.com/r/comfyui/comments/1lengyg/)). SDXL 쪽 성숙도 최고 ([RunComfy 가이드](https://learn.runcomfy.com/create-consistent-characters-with-ipadapter)), Flux 계열 전신 어댑터는 상대적으로 부실. **의상·실루엣 유지 성공률의 정량 데이터는 확인 못함** — 정성 보고만 존재. 포즈 변화 시 실루엣 유지엔 결국 OpenPose/Depth 제어가 병행되어야 하므로 단독 채택은 부적합.

## 5. 비디오 모델 신원 유지

**Wan2.2 Animate**: 수행자 영상→캐릭터 이식 단일 아키텍처, "It solves character consistency!"류 호평과 동시에 **장시간/장컷에서 얼굴 연화·신원 표류 보고** — 완화책으로 block-swap 활성화 + 고해상도 유지 ([RunComfy 워크플로 팁](https://www.runcomfy.com/comfyui-workflows/wan-2-2-animate-swap-characters-lip-sync-workflow-comfyui)). i2v 신원 드리프트는 인간마다 편차 큼: "near-perfect character consistency (even without a character LoRA)" 사례와 drift 사례 혼재 ([r/comfyui](https://www.reddit.com/r/comfyui/comments/1sgq8eu/)). "첫 프레임 품질이 전체를 결정"이라는 문구의 1차 원문은 확인 못함 — 다만 i2v 구조상 첫 프레임이 조건 이미지라는 점에서 커뮤니티 통념으로 반복 인용됨.

**16GB 실측**: 5070 Ti(16GB)에서 Wan2.2 I2V 14B **Q8 GGUF, 1200×944·121프레임 = 4분** 보고; 12GB에서 Q4+Lightning(5스텝)으로 640p 5초 ~5분. 권장: Q4/Q5 GGUF + T5 오프로드 + Lightning LoRA ([벤치 요약](https://www.reddit.com/r/StableDiffusion/comments/1mmdm8b/)). Animate 14B도 5060 Ti 16GB 가이드 존재 ([HF discussion](https://huggingface.co/Wan-AI/Wan2.2-Animate-14B/discussions/4)), Kijai WanVideoWrapper + GGUF 경로. **프레임당(=81프레임 세트당) 4–10분**.

## 6. 하이브리드

- **실증 사례**: r/aigamedev "Pipeline To Create 2D Walking Animation Sprite Sheets With AI" — 캐릭터 이미지 → FramePack(i2v)으로 걷기 영상 → 프레임 추출 → 배경 제거 → 시트화 ([스레드](https://www.reddit.com/r/aigamedev/comments/1kie75h/)).
- **상용 파이프라인의 정석 절차**(sorceress Auto-Sprite v2): 영상/3D 렌더 입력 → 프레임 추출(4·6·8장, "deduplication and motion-quantization") → 배경 제거 → **실루엣 정렬로 셀 간 wobble 방지** → PNG+JSON. 복구 절차도 정돈: wobble→재정렬, **팔레트 드리프트→팔레트 양자화(True Pixel)**, 특정 프레임 문제→해당 행만 재생성. 단, "Motion blur in source video is the one issue the import side can't fix" ([sorceress 블로그](https://sorceress.games/blog/ai-sprite-generator-pixel-walk-cycles-idles-and-vfx)).
- "좋은 프레임 선별 → 편집 모델 수복" 단계를 명시한 공개 사례는 **확인 못함** — 다만 Qwen-Edit 2511의 편집 일관성 개선으로 이 단계의 기술적 준비는 됨. Wan2.2 Animate + Qwen-Edit 2509는 ComfyUI에서 네이티브 공존(같은 템플릿 릴리스) ([ComfyUI 블로그](https://blog.comfy.org/p/wan22-animate-and-qwen-image-edit-2509)).

## 최종 추천: 걷기 8~16프레임 기준 일관성 확보 가능성 순

**1위 — Qwen-Image-Edit(2509/2511) "원본+스켈레톤" 병렬 포즈 이관.** 근거: 스켈레톤 네이티브 입력, 얼굴 유지 우수, 16GB GGUF 확인, 프레임당 수 분. 표류 문제는 **연쇄를 배제하고 매 프레임을 원본 참조 고정 + 프레임별 스켈레톤**으로 풀면 2512.01755가 문서화한 누적 열화를 원천 회피.
첫 실험: ComfyUI 공식 `image_qwen_image_edit_2509` 템플릿 → 모델 Q4_K_M GGUF, 캐릭터 참조 1장 고정, 걷기 8프레임 OpenPose 스켈레톤(Blender/Mixamo에서 추출), 프롬프트에 프레임별 포즈 서술 + "keep outfit, colors, proportions identical". 검증: 프레임 간 얼굴 임베딩 유사도(InsightFace) + 팔레트 히스토그램 비교로 자동 채점.

**2위 — Wan2.2 Animate로 걷기 영상 → 선별 8프레임 → (1위 노드로) 수복.** 근거: 보행의 자연성은 이미지 모델 대결 불가, 16GB 실측(4–10분), Animate+Qwen-Edit 공식 템플릿 세트. 리스크: 프레임 간 색/디테일 떨림 → 스프라이트용으로는 선별+수복·팔레트 정합이 필수(sorceress 절차 차용).
첫 실험: Kijai WanVideoWrapper, Q4/Q5 GGUF, 480–720p, 81프레임(5초) 1회 생성 → 고품질 8프레임 추출 → 중복 제거·실루엣 정렬 → 열화 프레임만 Qwen-Edit로 원본 참조 수복.

**3위 — klein 4B 캐릭터 LoRA(ai-toolkit) + OpenPose.** 근거: 공식 캐릭터 유스케이스·12GB 학습 가능·1–3시간 학습으로 "한번 학습하면 프레임 무제한" 경제성. 리스크: 유사도 변동성 크고 걷기 시퀀스 직접 실증 부재 → 1·2위 대비 검증 비용이 첫 실험에 집중됨.
첫 실험: ai-toolkit `flux2_klein_4b`, 30–40장(턴어라운드 + 다양 포즈, 1024px), LR 1e-4, rank 16, 1500–3000스텝, 512–768 해상도 학습 → 추론 시 프레임별 스켈레톤 투입(OpenPose ControlNet류 결합 가능 여부는 이 실험에서 확인). 실패 시 폴백: SDXL LoRA+thibaud OpenPose(성숙도 최고, 화질 낮음).

**공통 권고**: 어떤 경로든 최종 프레임은 팔레트 양자화 1회로 통일(sorceress True Pixel 방식) — 스프라이트 시트에서 색 떨림은 가장 저렴하게 고정 가능한 표류다.
