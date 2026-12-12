# 조사 — 로컬 픽셀아트 스프라이트 시트 모델·LoRA 후보 (2026-12-12)

> 조사 방법: 웹(Hugging Face·Civitai·GitHub·Reddit·공식 문서), 1차 출처 우선. 하드 제약: 외부 API 금지·로컬 16GB.
> 보존 사유: 사용자 지시(2026-12-12) — 조사 결과 전부 보존. 원문은 에이전트 보고 그대로.

## 핵심 결론

1. **현재 쓰는 4walk LoRA는 "512²에서 4×4 시트, 캐릭터 32×32"가 설계 사양**이다. 제작자(svntax_dev) 문서에 명시: 학습 해상도 512², 픽셀 정합은 4배 다운스케일(k-centroid 권장), **klein 증류(distilled) 모델은 픽셀 품질·일관성을 망치니 base를 쓸 것**, 뒷모습 행(4행) 일관성·머리/장식 잘림이 알려진 결함. 즉 "캐릭터가 작다"는 버그가 아니라 스펙이다 — 이를 넘으려면 LoRA 교체가 아니라 **프레임 단위 생성 + 조립** 또는 **고해상도 경로**가 필요하다.
2. **1024² 이상에서 4walk가 살아나는지는 어디에도 검증 사례가 없다** (학습 해상도가 512²이므로 그리드가 무너질 가능성이 크다). 커뮤니티의 표준 해법은 "크게 생성 → 정확한 배수로 nearest/k-centroid 다운스케일"이며, 1024²에서 진짜 픽셀 그리드를 원하면 klein 9B용 별도 LoRA(koute)가 그 용도로 존재한다.
3. **klein 9B는 non-commercial 라이선스**다(4B만 Apache 2.0). 상업용 게임 에셋 파이프라인이면 이 점이 후보 탈락 요인이 될 수 있다.

## 후보 비교표

| # | 이름 / 종류 | 출처 | 크기·VRAM(16GB 기준) | 라이선스 | 토큰·로그인 | 해상도 | 일관성 평가 | 기준선 대비 | 확실도 |
|---|---|---|---|---|---|---|---|---|---|
| 1 | **Pixel Art Spritesheet 4-Walk Small** (svntax_dev) — LoRA, klein 4B base. 현재 기준선 | [HF](https://huggingface.co/svntax-dev/pixel_spritesheet_4walk_small_lora_v1) / [Civitai](https://civitai.com/models/2356302) | 88MB; klein 4B bf16 ~13GB / fp8 ~10GB | Civitai상 상업 허용(데이터 CC BY 4.0) | 불필요 | 512² 고정 권장, 4배 다운→128² | 시트 내 신원 양호하나 뒷면 행 드리프트(제작자 인정) | 없음(기준선) | 1차(제작자 문서) — **1024² 확장 검증 안 됨** |
| 2 | **Limbicnation/pixel-art-lora** — LoRA, klein 4B. 투명배경 단일 스프라이트 전용 | [HF](https://huggingface.co/Limbicnation/pixel-art-lora) | rank64 LoRA; klein 4B fp8 ~10GB | Apache 2.0 (학습데이터 CC0) | 불필요 | 512², RGBA 투명배경 4step | 시트 LoRA가 아님 — 프레임별 생성이라 신원은 edit 참조 조건에 의존 | 칸당 해상도 512px 전체 사용(4배), 투명배경 내장, 상업 안전 | 1차 + 월 14,205 다운로드·68 좋아요 |
| 3 | **High Resolution Pixel Art** (koute) — LoRA, **klein 9B**. 픽셀 크기 4로 1024²+ 생성 후 4배 다운스케일이 설계 용도 | [Civitai](https://civitai.com/models/2606611) | 260MB; klein 9B **fp8 ~14GB → 16GB에 1024² 적재 가능**, bf16 ~29GB 불가 | LoRA는 상업 허용이나 **베이스인 klein 9B가 non-commercial** | Civitai 계정 필요 | 1024²+ → 4배 nearest 다운 | 스타일 LoRA일 뿐 신원 장치 없음 — T2I 단독은 신원 흔들림 위험, edit+참조 병행 필요 | 기준선 대비 셀 4배 픽셀 수, 真쌓1024² 그리드 경로 | 1차 메타데이터 확인, 품질은 제작자 스스로 "V0, 만족스럽진 않다" |
| 4 | **XPixel FLUX.2 LoRA** (rhinoc) — image→pixel 변환기, klein 4B. 큰 이미지를 진짜 1x 그리드+RGBA로 변환 | [Civitai](https://civitai.com/models/3076719) / GitHub `rhinoc/xpixel-flux2` | 94MB; klein 4B fp8 ~10GB | LoRA CC BY-SA 4.0, 베이스 Apache 2.0 | Civitai 계정 필요 | 8배수 입력(예: 512²→64px), 16배수 아이콘 | 원본 이미지를 보존하며 픽셀화하므로 **프레임 간 신원은 원본 시퀀스 품질에 위임** | "뭉개짐·믹셀" 문제를 후단에서 해결 — 일관된 대형 프레임과 조합 시 시너지 | 1차(제작자), 단 2026-12-07 공개, 39 다운로드 — 실사용 검증 부족 |
| 5 | **rd-flow-64** (Retro Diffusion) — 독립 271M 기반모델. **진짜 64×64 RGBA 네이티브**, 팔레트+투명 내장, ComfyUI 노드 제공 | [HF](https://huggingface.co/Retro-Diffusion/rd-flow-64) | fp16 542MB, **2GB GPU/CPU 가동**, 4090에서 초당 수 장 | 모델 non-commercial(단, **생성 이미지는 상업 OK**, 재학습 금지), 텍스트 인코더 Apache 2.0 | 불필요 | 64×64 고정(단일 스프라이트) | T2I만 있고 이미지 참조 조건부 없음 → 프레임별 신원은 프롬프트 수준 | 완전히 다른 축: 그리드·투명·팔레트가 네이티브. 걷기 시퀀스 신원 문제는 미해결 | 1차 + 월 11,881 다운로드 |
| 6 | **RPG Top Down 4 Direction Walk Cycle [Pony]** (jinxit4) — LoRA, Pony(SDXL 계열) | [Civitai](https://civitai.com/models/375001) | LoRA 수 MB; SDXL fp16 ~8GB | 상업 허용, 크레딧 불요 | Civitai 계정 필요 | **384×640 고정**(그리드 정합), 출력 후 8배 다운 | 시트 네이티브지만 SDXL 세대 — 칸 간 신원·디테일 약함 | 기준선보다 낫다는 증거 없음. 대안 비교용 | 1차 메타데이터, 3,074 다운로드 |
| 7 | **Qwen-Image-2512 + Pixel Art LoRA** (prithivMLmods) — 기반 20B + 스타일 LoRA | [HF](https://huggingface.co/prithivMLmods/Qwen-Image-2512-Pixel-Art-LoRA) | DiT bf16 14.2GB; **16GB에선 Q4_K_M GGUF 권장, FP8은 오프로드 필요**([sandner.art](https://sandner.art/qwen-image-and-edit-local-gguf-generations-with-lightning)) | Apache 2.0 | 불필요 | 1280×832 "Best", 1024² 기본 | 픽셀 그리드 부합 실패 지적 다수(아래 후기) — **픽셀아트 용도 부정적**. 단 Qwen-**Edit**는 포즈 이관용으로 호평 | 단독 교체 후보로는 부적합, 포즈 이관 편집기로 유효 | 1차 + 커뮤니티 부정 후기 존재 |
| 8 | **Tidwell32/comfyui-sprite-generator** — 워크플로: Qwen-Edit-2509(GGUF Q3) 포즈 이관 → SDXL 픽셀 LoRA + PixelateX8 VAE → 64px 다운 | [GitHub](https://github.com/Tidwell32/comfyui-sprite-generator) | Qwen-Edit GGUF Q3 ~8-10GB | 라이선스 명시 없음 | 불필요 | 프레임당 64px 출력 | 같은 캐릭터 이미지를 편집 참조로 넘기므로 **프레임 간 신원이 구조적으로 보존** — 걷기 사이클 문제의 정석적 해법 | 신원 흔들림을 참조 조건부로 직격. 대신 프레임당 1회 생성이라 느림 | 1차(README), 별 12 — 소규모 |
| 9 | **Wan2.2 i2v → 스프라이트 시트** 워크플로 (fellowricky / Eloque Posed V2) — 영상 모델로 걷기 영상 생성 → 프레임 64×64 nearest-exact → 가로 스티치. 투명 셀 768×896 | [Civitai](https://civitai.com/models/2425415), [V2](https://civitai.com/models/3021972) | Wan 14B i2v 480p — 16GB에서 GGUF 양자+오프로드로 가동, 768² 기준 클립당 ~10분 | Wan2.2 Apache 2.0, 워크플로 라이선스 미상 | Civitai 계정 필요 | 프레임 64×64(다운 후) | **영상 모델이라 프레임 간 시간적 일관성이 확산 모델 중 최강**. 팔레트 드리프트·녹스크린 키잉 품질이 관건 | 신원 문제에 대한 가장 근본적 우회로 | 1차(제작자 워크플로), 이용자 후기 소수 |
| 10 | **3D 파이프라인** (Hunyuan3D → Mixamo 리깅/애니 → depth+pose ControlNet → 생성) | [itch.io 튜토리얼](https://warmthofthesun.itch.io/ai-gen-sprite-tutorial) | ~16GB VRAM 명시, 6-스프라이트 시트 가능 | 도구별 상이(Hunyuan 3D 무료) | 불필요 | 시트당 프레임 6개 | **지오메트리 기반이라 신원 보장이 가장 강함**. 대신 파이프라인이 길고 수작업 보정 필요 | 가장 확실한 일관성, 최대 공수 | 1차(튜토리얼), 저자가 "구판, 신판 대기중" |
| 11 | Chroma1-Radiance — 픽셀공간(pixel-space) 실험 모델 | [HF](https://huggingface.co/Comfy-Org/Chroma1-Radiance) | 파일 크기 확인 못함 | Apache 2.0 | 불필요 | 미상 | 픽셀공간이라 픽셀아트에 이론적으로 유리하다는 커뮤니티 기대([스레드](https://www.reddit.com/r/StableDiffusion/comments/1ogx7j4/)) 존재 | 검증 부족 — 관찰 대상 | 출처 1차이나 실험판, 실사용 후기 확인 못함 |
| 12 | Z-Image Turbo 6B + 픽셀아트 LoRA (Hard Edge 등) | [Civitai](https://civitai.com/models/681332), [HF LoRA 모음](https://huggingface.co/reverentelusarca/elusarca-pixel-art-style-lora-zimage-turbo) | 6B, ~8-16GB, 8step | LoRA별 상이(Hard Edge는 상업 제한적) | 불필요 | 1024²+ 가능, 4배 nearest 다운 | 스타일 LoRA만 있고 **시트/걷기 LoRA는 발견 못함** — 단일 프레임용 | 기준선 대비 이점 근거 부족 | 1차 메타데이터, 스프라이트 용도 후기 확인 못함 |

**제외**: Comfy Hub의 "Sprite Sheet Generator" 워크플로([comfy.org](https://comfy.org/hub/workflows/sprite-sheet-generator-fe5600667e2c))는 Nano Banana Pro(Gemini API)를 호출하는 **클라우드 생성**이라 하드 제약 위반. PixelLab은 클라우드 유료 서비스로 제외 — 로컬 재현은 사실상 rd-flow-64·Retro Diffusion 계열이 가장 근접.

## 커뮤니티 실사용 후기 (걷기 사이클 일관성 관련)

- r/StableDiffusion Qwen 픽셀 LoRA 스레드: **"스타일은 흉내 내지만 픽셀 규칙은 따르지 않는다"(iChrist, +5), "그리드에 맞지 않는 픽셀…진짜 픽셀아트가 안 나온다"(kalven, +4), "Qwen은 픽셀아트에 형편없다, image-to-pixel Flux Kontext LoRA가 낫다"(Lodarich)** — 픽셀아트 전용 확산 출력에 후단 다운스케일이 필수라는 총론.
- r/comfyui "진짜 픽셀아트 워크플로" 스레드: **"klein 9B용 LoRA를 직접 학습해라, 다른 모델은 다 쓰레기다"(Lodarich)** — klein 계열이 이 용도 커뮤니티의 실질 표준이라는 신호. 동 스레드에서 Qwen 2.1의 투명 PNG 게임 에셋 호평(AIDevUK)도 있음.
- r/comfyui "2025 픽셀아트 애니메이션 최선 모델": **"제대로 픽셀아트를 하는 모델/LoRA를 아직 못 봤다"(ih2810)** — 단일 LoRA 만능 해법은 없다는 공기감.
- 4walk 제작자(HF 카드, 1차): 뒷면 행 신원 붕괴·머리 장식 잘림을 자인. **증류 klein은 배제하라**는 명시적 경고.
- 업스케일: OpenModelDB 픽셀아트 카테고리의 **4x-NXbrz / 4x-scalenx / 4x-PixelPerfectV4**([openmodeldb.info/?t=pixel-art](https://openmodeldb.info/?t=pixel-art))와 k-centroid 다운스케일([PixelArtResizer 노드](https://comfy.icu/node/PixelArtResizer)), 그리드 정합화용 [Retro-Diffusion/pixel-art-fixer](https://github.com/Retro-Diffusion/pixel-art-fixer)가 표준 도구 세트. 주의: 4xNomosWebphoto류 사진업스케일러는 픽셀 그리드를 뭉개므로 부적합.

## 추천 순위 (실험 순서) — 각 항목의 "직접 돌려야 아는 것" 포함

1. **4walk LoRA @1024² 테스트 (다운로드 0)** — *확인할 것*: 1024²에서 4×4 그리드 정렬이 유지되는지, 칸당 픽셀이 실제로 커지는지, 증류가 아닌 base에서 CFG/스텝을 512²와 동일하게 둬도 시트 구조가 붕괴하지 않는지. 실패하면 "시트 LoRA는 학습 해상도에 갇힌다"가 확정되고 2번으로 근거가 생긴다.
2. **Limbicnation LoRA + klein 4B edit 참조로 프레임별 생성 → k-centroid 4배 다운 → 조립** (Apache 2.0, 상업 안전). *확인할 것*: edit 참조 조건으로 16프레임을 돌렸을 때 의상·머리 색·비율이 프레임 간 유지되는지(특히 뒷면), 투명배경 가장자리에 흰 테두리 잔상이 남는지, 프레임당 생성 시간이 파이프라인에 감당 가능한지.
3. **Wan2.2 i2v → 64×64 프레임 스티치** (fellowricky 워크플로). *확인할 것*: 16GB에서 480p i2v가 GGUF 양자로 실가동되는지, 녹스크린 키잉이 픽셀 경계를 오염시키지 않는지, 팔레트가 프레임마다 흔들리는지, 루프 첫·끝 프레임 연결이 매끄러운지.
4. **klein 9B(fp8) + koute High-Res Pixel Art LoRA @1024²** — *확인할 것*: 16GB에서 fp8 1024²가 오프로드 없이 도는지, 4배 nearest 다운 후 그리드가 진짜로 정합하는지, 그리고 **프로젝트가 상업용이면 non-commercial 라이선스로 막히는지** 먼저 확정.
5. **XPixel LoRA를 후단 "픽셀라이저"로 추가** (2·3번 파이프라인에 결합). *확인할 것*: 2026-12-07에 나온 신생 LoRA라 실출력 품질과 CC BY-SA 4.0(생성물 자유 이용 명시) 조건이 우리 용도에 맞는지, 8배수 다운이 기존 k-centroid 결과보다 나은지. 부수로 rd-flow-64를 아이콘/64px 단일 스프라이트 보조로 병행 평가.
