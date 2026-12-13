# 조사 — 캐릭터 시트용 모델 선정: 지시 이행과 LoRA 생태계 (2026-12-13)

> 발단: 사용자(2026-12-13) — "내가 직접 이미지 모델을 학습할 여유는 없다. 적절한 모델을 찾아보자. 프롬프트를 잘 따라가는 모델이 필요하겠지?" → LoRA 학습은 완전 제외, 지시 이행축 모델 탐색.
> 조사 방법: 웹(Civitai 공개 API·HF·커뮤니티) — 읽기 전용 조사 조수 2갈래(지시 이행 강한 베이스 / 시트 LoRA 생태계·기반). 전부 웹 조사라 로컬 실행 실측이 아니다. 각 절은 조수 보고를 거의 그대로 옮겼다.
> 하드 제약: 외부 API 금지·로컬 16GB·상업 게임용(출력물 상업 허용 필요).
> 보유 현황(2026-12-13 확인): `checkpoints/` hassakuXLIllustrious_v30·sd_xl_base_1.0·ltx-2.3-22b-dev-fp8(영상용) · `diffusion_models/` flux-2-klein-4b·flux-2-klein-base-4b(텍스트 인코더 qwen_3_4b·gemma_3_12B_fp4·flux2-vae 구비) · `controlnet/` xinsir-openpose-sdxl-1.0 · `loras/` pixel-art-xl·pixel_4walk_small(klein).

## 1. 지시 이행이 강한 베이스 모델 (조사 완료)

### 결정 요약
- **Ming-Image-0.2-Design** (6B, MIT) — AA 이미지 아레나 오픈 모델 1위(Elo 1093). 단 디자인·텍스트 렌더링 특화이고 16GB 운용은 커뮤니티 퀀트 의존.
- **Qwen-Image-2.1** (7B) — 오픈 계열 상위(Elo 1045), 참조 10장+RGBA 네이티브로 파생 흐름에 최적이나 **Qwen Research License(상업 의문)** — 게임용 논외.
- **Z-Image Turbo** (6B, Apache 2.0) — GenEval 0.82 + 8스텝 + Fun ControlNet Union(pose 포함) + 턴어라운드 단일 프롬프트 사례. 16GB 여유.
- **Qwen-Image-Edit-2511** (20B, Apache 2.0) — 편집 아레나 오픈 1위 계열, 멀티 참조(3장) 입력. 16GB는 fp8/GGUF로 빠듯하게 가능.
- FLUX.2 klein 4B는 AA Elo 835로 리더보드 근거상 지시 이행 최약 — 보유분은 파생 img2img 용도로 유지.

### 후보 비교 표

| 모델 | 크기·VRAM(16GB) | 지시 이행 근거 | 참조·ControlNet | 라이선스 | ComfyUI 비고 | 출처 |
|---|---|---|---|---|---|---|
| Ming-Image-0.2-Design | 6B. 공식 검증 ~80GB이나 6B라 fp8/GGUF 퀀트 존재(16GB 가능성, 실보고 미확인) | AA T2I 아레나 **오픈 1위 Elo 1093**(직접 확인) | 편집은 Design-Layer(바운딩박스)별 모델; ControlNet 미확인 | MIT | 데이제로 지원 + 튜토리얼·커뮤니티 퀀트 | AA 리더보드(직접), comfyui-wiki·Reddit(검색) |
| Qwen-Image-2.1 / 2.1-Turbo | 7B DiT + Qwen3-VL 8B TE. GGUF 워크플로 4–7GB 보고 | AA Elo 1045(직접 확인, 랭크 33) | **참조 최대 10장**, 마스크·원 편집, RGBA 네이티브. ControlNet 언급 없음(카드 확인) | **Qwen Research License — 상업 부적합 가능** | 데이제로 지원, 저VRAM GGUF·Turbo(8스텝) 워크플로 공식 제공 | GitHub·HF 카드(직접) |
| Qwen-Image(20B)/Edit-2509/2511 | 20B. bf16 40–58GB 논외, **fp8 ~16GB, GGUF Q4 ~14GB**로 가능(빠듯) | LMArena Image Edit **오픈 1위**(2509, 공식 발표); AA T2I의 Qwen-2.1 계열과 별개 | Edit-2509/2511 **멀티 입력 3장**, 턴어라운드 전용 LoRA 존재 | Apache 2.0 (2511 카드 직접 확인) | docs.comfy.org 공식 튜토리얼, 12스텝(2511) | HF 카드(직접), qwen.ai·ThunderCompute(검색) |
| Z-Image Turbo | 6B. bf16 ~12GB(16GB OK), fp8 ~8GB, GGUF 4–6GB | **GenEval 0.82**(arXiv 2511.22699, 베이스 0.84); AA Elo 934; 출시 시 오픈 1위 발표 | Z-Image-Edit는 미출시. **Fun ControlNet Union v2/2.1(pose·depth·canny)** 커뮤니티 워크플로 있음 | Apache 2.0 | 네이티브 지원, 8 NFE(CFG 불필요) | HF 카드(직접), arXiv·comfy.org(검색) |
| FLUX.2 klein 4B / 9B | 4B 보유. 9B Elo 929 | AA Elo **835(4B)·929(9B)** — 오픈 중 하위(직접 확인). 커뮤니티: 간결 지시문에 강함, 장문 약함 | 참조 편집(FLUX.2 경로) 가능 | **4B만 Apache 2.0**, 9B는 비상업(출력물은 상업 OK) | 이미 UNETLoader로 사용 중 | AA(직접), blog.comfy.org(검색) |
| FLUX.2 dev | 32B급, 16GB 적재 미확인(아마 불가) | AA 앵커 Elo 1000 | 멀티참조 10장(FLUX.2 기능) | 모델 비상업, **출력물 상업 OK** | 지원됨 | AA(직접), BFL 라이선스(검색) |
| Chroma 계열 | Flux.1-schnell bnb-4bit 기반, 12B급, 16GB OK | **정량 근거 없음**. 커뮤니티 혼재: "FLUX.1-dev보다 지시이행 뒤짐" 보고 다수, AA 미등장 | FLUX.1 ControlNet 생태 승계 | Apache 2.0 | 사실상 ComfyUI 전용 | Reddit 스레드(검색) |
| SD3.5 Large | 8B, 16GB OK | 정량 없음. 커뮤니티 합의: SDXL보다 리터럴 이행·텍스트 렌더 우위 | SDXL용 ControlNet과 별개 생태(상대적 빈약) | Stability 커뮤니티 라이선스(출력물 소유, 소규모 상업 OK) | 지원됨 | Reddit·블로그 비교(검색) |
| Illustrious/NoobAI/Pony (현 hassakuXL 포함) | SDXL 3.5B, 16GB 여유 | **정량 벤치마크 없음**. 정성: Illustrious 계열 > Pony(태그 이행), NoobAI 태그 지식 최심 | xinsir openpose SDXL ControlNet 그대로 — **포즈 파생은 이 계열이 가장 성숙** | 체크포인트별 상이(hassaku 등 상당수 상업 허용, 개별 확인 필요) | 현재 사용 중 | localaimaster·insiderllm(검색) |
| Qwen-Image-3.0/3.0-Pro | **웨이트 미공개(API 전용) — 논외** | AA Elo 1076/1091 | — | — | — | AA(직접), orcarouter(검색) |

### 캐릭터 시트·턴어라운드 채용 사례
- **Z-Image**: "단일 프롬프트로 표정+4방향(정면/측면/후면) 턴어라운드 시트" 실사용 사례 (r/StableDiffusion 1p7ws9i, 검색).
- **Qwen-Image-Edit-2509**: 턴어라운드 전용 LoRA(`tarn59/character_turnaround_sheet_qwen_image_edit_2509`), "한 이미지에서 4방향"·"Z-Image Turbo 결합 일관 캐릭터 시트" ComfyUI 워크플로 다수(YouTube/RunComfy). "same person" 프롬프트 팁 보고(r/drawthingsapp).

### 추천 (시트 생성 + 크롭 참조 파생, 상업 게임)
1. **1안(주력): Z-Image Turbo(시트 T2I) + Qwen-Image-Edit-2511(크롭 참조 파생·멀티참조)** — 둘 다 Apache 2.0, 이 결합 워크플로가 커뮤니티에서 실증됨. Z-Image는 8스텝이라 시트 반복 생성이 빠르고 ControlNet Union으로 포즈 뼈대도 붙일 수 있음. 다운로드 대략: Z-Image Turbo fp8 ~7GB + Edit-2511 fp8/GGUF ~11GB + Qwen2.5-VL 텍스트인코더 ~8GB ≈ **26GB 내외** (정확 용량 미확인).
2. **2안(최소 변경): Z-Image Turbo 단독** + 기존 Illustrious+xinsir openpose 유지 — GenEval 0.82 근거의 지시 이행으로 시트 프롬프트 이행 개선, 파생은 Fun ControlNet Union(pose)으로. 다운로드 ~7GB.
3. **3안(지시 이행 최우선 실험): Ming-Image-0.2-Design** — 오픈 1위/MIT지만 캐릭터 일러스트 적합성과 16GB 퀀트 운용이 미검증이라 파일럿용. ~7–13GB(퀀트별).

### 출처
**직접 열어 확인**: [AA T2I 리더보드](https://artificialanalysis.ai/image/leaderboard/text-to-image) · [Z-Image-Turbo HF 카드](https://huggingface.co/Tongyi-MAI/Z-Image-Turbo) · [Qwen-Image-2.1 GitHub](https://github.com/QwenLM/Qwen-Image-2.1) · [Qwen-Image-2.1 HF 카드(라이선스)](https://huggingface.co/Qwen/Qwen-Image-2.1) · [Qwen-Image-Edit-2511 HF 카드](https://huggingface.co/Qwen/Qwen-Image-Edit-2511)
**검색 요약만**: [Z-Image arXiv(GenEval 0.82)](https://arxiv.org/html/2511.22699v2) · [Qwen-Edit-2509 공식 블로그](https://qwen.ai/blog?id=7a90090115ee193ce6a7f619522771dd9696dd93) · [LMArena 오픈 1위 발표](https://x.com/lmarena_ai/status/1958206842657743270) · [Qwen 16GB VRAM 가이드](https://www.thundercompute.com/blog/qwen-image-edit-comfyui) · [16GB 퀀트 논의](https://www.reddit.com/r/StableDiffusion/comments/1mw1n2a/best_qwen_image_edit_quants_for_16gb_vram_32gb_ram) · [Qwen-3.0 API 전용 보도](https://www.orcarouter.ai/blog/images-2-6-vs-qwen-image-3-0) · [Ming-Image comfyui-wiki](https://comfyui-wiki.com/en/news/2026-11-27-ming-image-0-2-design) · [Ming 0.2 오픈 1위 기사](https://pasqualepillitteri.it/en/news/38533/ming-image-0-2-ranks-first-among-open-models) · [Ming ComfyUI 퀀트](https://huggingface.co/kush2000/Ming-Image-0.2-Design-ComfyUI-Quants) · [Z-Image 턴어라운드 사례](https://www.reddit.com/r/StableDiffusion/comments/1p7ws9i/) · [턴어라운드 LoRA](https://huggingface.co/tarn59/character_turnaround_sheet_qwen_image_edit_2509) · [Qwen+Z-Image 일관 캐릭터](https://www.youtube.com/watch?v=4-Tar79o4YI) · [Z-Image ControlNet Union](https://comfy.org/hub/workflows/z-image-turbo-fun-union-controlnet-7553d92529e0) · [SD-Art Z-Image ControlNet](https://stable-diffusion-art.com/z-image-controlnet-union) · [FLUX.2 klein 공식 블로그](https://blog.comfy.org/p/flux2-klein-4b-fast-local-image-editing) · [FLUX.2 라이선스 정리](https://wiki.licenseware.io/wiki/black-forest-labs-licensing) · [klein Apache 2.0(VentureBeat)](https://venturebeat.com/technology/black-forest-labs-launches-open-source-flux-2-klein-to-generate-ai-images-in) · [Chroma vs Flux Reddit](https://www.reddit.com/r/StableDiffusion/comments/1lpvx3r/chroma_vs_flux/) · [SD3.5 vs SDXL Reddit](https://www.reddit.com/r/StableDiffusion/comments/1gf4wmp/) · [Illustrious vs NoobAI 가이드](https://localaimaster.com/blog/best-local-anime-image-model)

### 미확인 사항
- Ming-Image-0.2의 캐릭터 일러스트 품질, 16GB 실사용 보고 (디자인 특화라 부적합 가능성 있음)
- Qwen-Image-Edit-2511의 순수 T2I(참조 없음) 생성 품질 — 편집 모델이라 시트 생성 주력은 무리일 수 있음
- Z-Image 베이스(비 Turbo, GenEval 0.84)의 공개 여부 — 카드에는 Turbo만, 논문에만 언급
- FLUX.2 dev의 16GB 적재 가능 여부(fp8 기준 수치 미확인)
- Chroma/SD3.5/Illustrious 계열의 정량 벤치마크 — 존재하지 않는 것으로 확인됨(정성 평가만)
- Qwen-Image-2.1 Research License의 상업 출력물 조항 원문 세부 (모델 자체 연구 한정인지 출력물까지인지)
- 1안 다운로드 용량 합계의 정확치(텍스트인코더 공유 여부 등) — 대략치만 제시

## 2. 시트 LoRA 생태계와 기반 체크포인트 (조사 완료)

### 결정 요약
- **hassakuXLIllustrious 유지.** zukemax 시트 LoRA(2925755)는 제작자 문서에 "trained on Hassaku XL (Illustrious) — works across Illustrious/NoobAI models"로 명시 — 현재 쓰는 체크포인트가 바로 이 LoRA의 학습 기반이다. 기반 교체 이유가 없다.
- 시트·턴어라운드 LoRA 신작 흐름(2025 하반기~2026)은 **Illustrious(eps) 단일 우세**. Pony 시트 LoRA는 구형(2024)이고 제작자조차 SDXL계를 선호한다고 밝혔다.
- 상업 출력은 zukemax·news_v_com·hassaku 모두 "Image" 상업 허용 플래그 확인됨. hassaku는 FAIPL-1.0-SD(credit 필수)이므로 법적 확신이 필요한 부분은 미확인 항목 참조.

### LoRA × 기반 호환 표

| LoRA | 요구 기반 | 제작자 권장 설정 | 기반별 실제 동작 보고 | 상업 라이선스 | 출처 |
|---|---|---|---|---|---|
| zukemax Character Sheet/Turnaround (2925755, 2026-09) | Illustrious(eps, Standard) | 트리거 `charsheet`+태그 스트링, 0.5–0.6 최소 시트 / 0.8–1.0 꽉 찬 시트, 832×1216·1024², 중첩 시 ~0.7 출발 | "trained on Hassaku XL (Illustrious) — works across Illustrious/NoobAI models"(직접 확인) | Image/Rent/RentCivit/Sell/SellMerge 전부 허용, noCredit OK | [API](https://civitai.com/api/v1/models/2925755) 직접 확인 |
| Booyaka Turnaround Sheet (2761210, 2026-07) | Illustrious | 트리거 `turnsheet`, 가중치 0.85, Euler a 28–32단계, CFG 5–6, 광각 1344×768 | "works on Illustrious/NoobAI checkpoints"; Nova Orange XL 위에서 학습 | 전 항목 허용, noCredit OK | [API](https://civitai.com/api/v1/models/2761210) 직접 확인 |
| YeiYeiArt CD Sheet HELPER (100435) | 5버전: Z-Image Turbo / **Illustrious** / Flux / Pony / SD1.5 | Illustrious판: `CharacterDesignIllustrious`+`reference sheet, simple white background, (color guide:1.2)`, **"Recommended strength <0.8> (to be more compatible with styles)"**, 세로 768×1024, ADetailer 권장 | Illustrious판 5개 기반 중 하나로 병행 제공(직접 확인) | 전 항목 허용 | [API](https://civitai.com/api/v1/models/100435) 직접 확인 |
| Quiron Character Design Sheet (834362) | Illustrious판 + Flux판 2종 | 트리거 `characterDesignSheetxQuiron`, 0.7–1.3, CFG 3–5, ADetailer face_yolov8n | Illustrious 기반 "SFW·NSFW 모두 적합"(직접 확인) | **RentCivit만 = 이미지 상업 불가**, credit 필수 | [API](https://civitai.com/api/v1/models/834362) 직접 확인 |
| news_v_com Game Character Sprites (1936887) | Illustrious | 프롬프트 블록에 `<lora:...:0.7>` (기지식) | — | 전 항목 허용(기지식, API로 재확인) | [API](https://civitai.com/api/v1/models/1936887) |
| emon112 RPG Character Sprite (1397312) | Anima판 + Illustrious v0.1판 | Illustrious판: `rpgchara, transparent background, multiple views, chibi, reference sheet`, 768×1280 | — | **RentCivit/Rent만 = 이미지 상업 불가**(기지식, API 재확인) | [API](https://civitai.com/api/v1/models/1397312) |
| TR character sheet (1340645, 2025-03) | Illustrious | `reference sheet`, `character sheet` 트리거 외 설정 미제공("실험 단계" 설명) | — | 전 항목 허용 | [API](https://civitai.com/api/v1/models/1340645) 직접 확인 |
| Pony CharTurn (692970, 2024) | **Pony** | 메인 턴 LoRA 0.7 + 보조 0.15, 1536×1024 생성 후 1.25× 업스케일(denoise 0.3), CFG 7, clip skip 2, `(VIEWS:0)` 프롬프트 중요, OpenPose 0.6 pixel-perfect 병용, "turn on after detailer" | 제작자: "I prefer CKPTs based SDXL instead of Pony", "IL/F1 works better than Pony for me" | 전 항목 허용 | [API](https://civitai.com/api/v1/models/692970) 직접 확인 |
| 기타 신작: Warfrost game-character-turnaround-base(1867374), DAZ turnaround(2130690), Marvel Handbook Turnarounds(1937960), hoyos(2274515) | 모두 Illustrious | — | — | Warfrost·DAZ·Marvel 전 허용 / hoyos는 RentCivit만 | [query API](https://civitai.com/api/v1/models?query=turnaround&types=LORA&sort=Newest) 직접 확인 |

- 최신 신작 중 **Krea 2 / Qwen / Z-Image 기반** 턴어라운드(2937321, 2149265, 3035824)도 등장 — SDXL 바깥 생태계로의 이동 조짐이나 16GB 로컬 SDXL 환경과는 무관.

### 기반 체크포인트 비교 표

| 체크포인트 | 계열 | 태그 이행 평가·근거 | 크기 | 라이선스 | 비고 |
|---|---|---|---|---|---|
| hassakuXLIllustrious (Ikena, 140272) | Illustrious(SDXL) | Danbooru 태그 프롬프트("인원수→캐릭터→나머지"), CFG 3–7(6 추천), Euler a, 832×1216 권장 — 제작자 명시(직접 확인) | ~6.5GB급 | FAIPL-1.0-SD; Image/Rent 상업 허용, **credit 필수**, 재라이선스 변경 불가 | V1은 Illustrious-XL+WAI 추가학습, V3는 Illustrious-XL+V2.2 머지(직접 확인). zukemax LoRA의 학습 기반 |
| Illustrious-XL v2.0 (OnomaAI) | SDXL | "1536 시대의 최고 학습 베이스" 자사 평가, 강한 프롬프트 이행(SeaArt 가이드) — 검색 요약 | ~6.5GB | OpenRAIL-M(상업 OK, 행동 제한+Onoma 파생물 조항) — 검색 요약, 출처 간 불일치 있음 | zukemax·Booyaka 등 시트 LoRA 생태계의 뿌리 |
| Illustrious-XL v3.0 (EPS/VPred) | SDXL | 2048 네이티브·자연어 정렬 — 단 **vpred판은 LoRA 학습이 잘 안 된다**(공식 블로그, 검색 요약) | — | 미확인 | vpred 변형은 eps LoRA와 궁합 주의 |
| NoobAI-XL (Laxhar) | Illustrious 파인튠 | 최신 Danbooru+e621 학습 → 신규·희귀 태그 강함, 커뮤니티 "Illustrious보다 전반 품질 우위" 평가 다수; vpred는 저CFG(4.5–5.0) — 검색 요약 | ~6.5GB | FAIPL-1.0-SD | eps(=0.75/1.0 Standard)판이면 Illustrious LoRA 호환. 시트 LoRA 제작자들도 "NoobAI에서도 작동" 명시 |
| WAI-illustrious-SDXL (827184) | Illustrious | "전례 없는 Danbooru 태그 이해", 5,000+ 캐릭터 지원, 15,000+ 5성 평가 — 검색 요약 | — | 미확인 | "WAI-ichiroku"는 **정확한 이름 미확인**(WAI-V16 존재, ichiroku=16 추정만) |
| Animagine XL 4.0 (CagliostroLab) | SDXL 1.0 풀 재학습(8.4M 이미지, 2025-01) | 태그 이행 평가 미조사 | ~6.5GB | **Open RAIL++-M, 상업 OK(가장 깔끔)** — 검색 요약 | Zero 변형은 LoRA 학습 베이스용. Illustrious LoRA가 그대로 작동한다는 보장 없음 |

### 중첩·실패 처방 목록
1. **중첩 가중치**: 시트+화풍/디테일러 중첩 시 zukemax "~0.7 as a starting point when stacking style/detailer LoRAs"; 캐릭터 LoRA는 "캐릭터 트리거 + charsheet" 병렬 명시로 잘 합성(이상 직접 확인). YeiYeiArt도 스타일 호환 위해 0.8 이하. Pony CharTurn은 메인 0.7 + 보조 0.15.
2. **시트 자체가 안 나옴**: 가중치 0.5 미만이면 레이아웃이 붕괴(zukemax 문서) → 0.7로 올리고 트리거 철자 확인. 각 뷰("front view, side view, back view")를 명시 나열이 효과적(검색 요약).
3. **캐릭터 LoRA만으로는 턴어라운드 불가**: 단일 컷 학습 LoRA는 다중 뷰를 강제하지 못함 → 전용 시트 LoRA 병용(검색 요약).
4. **기반 불일치(eps vs vpred)**: eps 학습 LoRA를 vpred 체크포인트(NoobAI vpred, Illustrious v0.1-vpred)에 올리면 동작 안 함 — Illustrious계 시트 LoRA는 전부 eps(Standard)이므로 eps 체크포인트에서만 사용(공식 블로그 인용, 검색 요약).
5. **캔버스 문제**: 지나치게 넓은 해상도는 머리 스터디 반복 → negative에 `face focus, close-up`(zukemax 문서, 직접 확인). zukemax는 세로/정방(832×1216, 1024²), Booyaka는 반대로 광각 1344×768 — LoRA마다 상이하니 문서 따를 것.
6. **CFG**: Illustrious계는 낮은 CFG(3–7)가 표준 — Pony식 고CFG를 쓰지 말 것. clip skip 2 관행.

### 추천
- **hassakuXLIllustrious_v30 유지, 기반 교체 불필요.** zukemax LoRA의 학습 기반이 hassaku XL 그 자체이며, 원하는 것(832×1216 시트, Danbooru 태그 이행, 상업 Image 허용)을 모두 충족한다.
- 다운로드 없이 먼저 해볼 것: ① hassaku에서 트리거 `charsheet` + 보조 태그 스트링을 넣고 0.7에서 시작, CFG 5–6, Euler a, 832×1216 — hassaku 자체 권장값과 겹침. ② 시트가 잡히면 0.5–0.6으로 내려 최소 턴어라운드(정면/측면/후면)만 남기고 주석 텍스트를 배제. ③ 색 팔레트·소품 분해는 태그("color palette, outfit breakdown, detail callouts")로 제어. ④ 후처리 HD 픽셀화가 있으므로 베이스는 스무스 그대로 OK.
- 남성·크리처 캐릭터는 리롤 횟수를 늘릴 것(데이터셋 1girl 편향, zukemax 문서).
- 대안이 필요한 경우에만: 태그 이행 극대화가 최우선이면 NoobAI-XL **eps판**(FAIPL). LoRA 라이선스 순정리가 법적 요건이면 Animagine XL 4.0(Open RAIL++-M)이 가장 깔끔하나 Illustrious LoRA 호환은 미검증. FLUX.2 klein은 이 LoRA 생태계와 무관하므로 시트 생성용으로 쓰지 말 것.

### 출처
직접 열어 확인 (Civitai 공개 API / HF):
- zukemax 2925755: https://civitai.com/api/v1/models/2925755 (학습 기반·가중치·중첩·해상도 원문 인용)
- Booyaka 2761210: https://civitai.com/api/v1/models/2761210 / Quiron 834362: https://civitai.com/api/v1/models/834362
- YeiYeiArt 100435: https://civitai.com/api/v1/models/100435 / Pony CharTurn 692970: https://civitai.com/api/v1/models/692970
- news_v_com 1936887·emon112 1397312·TR 1340645: https://civitai.com/api/v1/models/1936887 등 동형 URL
- hassaku 140272(라이선스·프롬프트 가이드): https://civitai.com/api/v1/models/140272
- 신작 스캔: https://civitai.com/api/v1/models?query=turnaround&types=LORA&sort=Newest
- HF 미러: https://huggingface.co/John6666/hassaku-xl-illustrious-v30-sdxl (faipl-1.0-sd 태그 확인)

검색 요약만(원문 미열람):
- Illustrious vs NoobAI 비교: https://www.reddit.com/r/StableDiffusion/comments/1kti5rk/illustrious_10_vs_noobaixl , https://artificialguy.com/blog/illustrious-noobai-anime-guide
- NoobAI-XL: https://huggingface.co/Laxhar/noobai-XL-Vpred-1.0 , https://huggingface.co/Disty0/NoobAI-XL-Vpred-v1.0-SDNQ-uint4-svd-r128
- Illustrious v2.0/v3.0·라이선스: https://huggingface.co/OnomaAIResearch/Illustrious-XL-v2.0/discussions/1 , https://www.illustrious-xl.ai/blog/8 , https://www.illustrious-xl.ai/updates
- Animagine 4.0: https://huggingface.co/cagliostrolab/animagine-xl-4.0
- WAI: https://civitai.com/models/827184 , https://illustriousxl.org/wai-illustrious-sdxl
- 실패 보고 일반론: https://www.reddit.com/r/StableDiffusion/comments/1ltsm47/flux_kontext_character_turnaround_sheet_lora

### 미확인 사항
- "WAI-ichiroku"라는 이름의 모델 자체가 존재하는지 — 미발견(WAI-V16과의 대응은 추정).
- hassakuXLIllustrious "v30" 파일의 Civitai 버전 대응(v3_Base 또는 v3 WIP으로 추정; 버전 배열에 "v3.0" 명칭 없음)과 v3 라인의 Illustrious-XL 세부 버전(v2.0인지 v3.0인지 미명시).
- zukemax LoRA를 hassaku 위에서 실사용한 제3자 사례(갤러리 이미지 meta가 null이라 프롬프트·가중치 확인 불가).
- Illustrious-XL v2.0 라이선스 출처 간 불일치(OpenRAIL-M vs FAIPL) — HF 원문 직접 열람 필요.
- Booyaka의 "Nova Orange XL 학습" — API query 결과 스니펫에 나타나나 상세 버전 미확인.

## 종합

두 갈래가 답을 나눠 준다(오케스트라이터 종합): **시트의 '구조'는 LoRA 가 담당하고 '지시 이행'은 베이스가 담당한다** — 한 질문의 답이 두 층으로 갈라진다.

1. **생태계 축(조사 B)**: 시트·턴어라운드 LoRA 신작은 Illustrious(eps) 단일 우세. zukemax 는 hassaku XL 에서 학습했고 제작자가 Illustrious/NoobAI 전반 호환을 명시 — **hassaku 유지, 기반 교체 불필요**. 포즈 파생도 SDXL 계열 xinsir openpose 가 가장 성숙(우리 실증 16/16). klein 4B 는 이 생태계와 무관.
2. **정량 축(조사 A)**: 순수 지시 이행 근거(아레나·GenEval)가 있는 것은 Z-Image Turbo(GenEval 0.82·Apache·8스텝·pose ControlNet Union·턴어라운드 사례)·Ming(오픈 1위, 디자인 특화·미검증)·Qwen 계열. klein 4B 는 Elo 835로 오픈 최약급 — 시트 생성용으로 쓰지 않는다(옛 512² 경로 유지). Qwen-Image-2.1 은 참조 10장+RGBA 로 매력적이나 Research License 상업 의문 → 게임용 논외.
3. **아레나 Elo 는 일반 T2I 축**이라 캐릭터 시트 품질과 직결되지 않는다 — 정량 근거와 생태계 근거를 나눠 담고 최종 판정은 사용자 눈(비교 이미지).
4. **실험 설계(2단계 A/B)**: 1단계 hassaku + zukemax LoRA(학습 기반 일치 — 사용자가 Civitai 에서 LoRA 만 받아오면 됨, 0.7 출발·CFG 5–6·Euler a·832×1216, negative `face focus, close-up`). 2단계 Z-Image Turbo fp8(~7GB, HF 무토큰, 다운로드 승인 필요) 같은 설명글·같은 시드로 A/B. 파생(방향 크롭 참조·걷기 뼈대)은 hassaku+xinsir 유지 — 시트 생성 모델만 바꿔 끼운다.
5. 나중 확장 자리: Qwen-Image-Edit-2511(멀티 참조 3장·Apache·20B fp8 빠듯) — 크롭 참조 파생을 강화할 필요가 생겼을 때. YeiYeiArt CD Sheet HELPER 이 Z-Image Turbo 판도 내놓았다는 점은 2단계에서 함께 볼 후보.
