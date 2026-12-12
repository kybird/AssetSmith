# 조사 — 로컬 걷기 스프라이트 시트 워크플로우·기법 (2026-12-12)

> 조사 방법: 웹(ComfyUI 공식 문서·커뮤니티·블로그), 1차 사용 사례 우선. 하드 제약: 외부 API 금지·로컬 16GB.
> 보존 사유: 사용자 지시(2026-12-12) — 조사 결과 전부 보존. 원문은 에이전트 보고 그대로.

## 1. 포즈 주도 생성 (ControlNet·포즈 시퀀스)

| 기법 | 출처 URL | 필요한 것 | VRAM·시간 | 기대 효과 | 알려진 약점 | 확실도 |
|---|---|---|---|---|---|---|
| 코드로 걷기 포즈 시퀀스 생성: `WalkingPoseGenerator`(AnotherUtils) — 사인파 오프셋으로 2~16프레임 OpenPose 스켈레톤 배치 출력, NN 없음·즉시·VRAM 0 | comfy.icu/node/WalkingPoseGenerator | 커스텀 노드 1개(github.com/marcoc2/ComfyUI-AnotherUtils), cv2·numpy만 | 0 VRAM, 실시간 | 방향·프레임 수를 코드로 완전 제어 → 포즈 일관성 | 키포인트가 512 캔버스 기준 하드코딩 — 512 근처 유지 필요, 해부학적으로 단순 | 높음(노드 문서 1차 확인) |
| SDXL + OpenPose ControlNet 2-pass로 프레임별 생성 | docs.comfy.org/tutorials/controlnet/pose-controlnet-2-pass | SDXL openpose ControlNet 가중치(수백 MB) | SDXL@16GB 여유, 프레임당 수십 초 | 포즈 고정 → 프레임 간 자세 일관 | 캐릭터 의상·색은 여전히 프레임마다 표류 가능 | 높음(공식 문서) |
| Flux 2 Klein에 포즈/뎁스/라인아트 ControlNet 적용 | youtube.com/watch?v=-ZyGkd0uRk8, reddit.com/r/comfyui/comments/1qezwag | FLUX.2-dev-Fun-Controlnet-Union(github.com/bryanmcguire/comfyui-flux2fun-controlnet) + Flux.2 전용 노드 | klein 4B라 16GB 여유(추정 — 명시 수치 확인 못함) | 기존 klein+walk LoRA 파이프라인에 포즈 고정 직결 | Union은 dev 기준 학습 — klein 4B 호환성 불확실 | 중(사례 존재, klein 명시 여부 미확인) |
| 3D 모델→걷기 렌더→ControlNet (Mixamo류) | 확인 못함(구체 ComfyUI 사례 URL 미확보). 3D툴 렌더→시트 경로의 존재만 sorceress.games 블로그가 언급 | Blender+Mixamo 걷기 애니메이션 | - | 정확한 방향별 포즈 | - | 낮음(간접 언급만) |

## 2. 비디오 모델 → 프레임 분할

| 기법 | 출처 URL | 필요한 것 | VRAM·시간 | 기대 효과 | 알려진 약점 | 확실도 |
|---|---|---|---|---|---|---|
| **Wan 2.2 i2v 14B GGUF + Lightx2v 4-step 증류 → mp4 → BiRefNet 배경제거 → 시트 조립.** 스프라이트 시트 전용으로 전 파이프라인 공개(모르-오 파이프라인) | github.com/mor-o/comfyui-2d-character-pipeline | Wan2.2 i2v Q5_K_M, ComfyUI-GGUF, comfyui_controlnet_aux, ComfyUI-RMBG(BiRefNet), VRAM eviction 노드 | 24GB 튜닝(peak ~22.5GB) — **16GB는 Q4 양자화 필요**, 디스크 80~120GB | 캐릭터가 화면을 채움(셀 속 작아짐 직해), 프레임 간 신원 유지는 비디오 모델이 담당 | 24GB 기준 설계라 16GB에서 재튜닝 필요 | 높음(1차 사용 사례, 샘플 산출물 공개) |
| Wan 2.2 Animate 14B — 참조 이미지+모션 소스 비디오(직접 걷는 영상)로 캐릭터 애니메이션(Mix/Move 모드) | docs.comfy.org/tutorials/video/wan/wan2-2-animate, huggingface.co/Wan-AI/Wan2.2-Animate-14B/discussions/4 | Animate GGUF(huggingface.co/realrebelai/Wan-Animate-2_GGUFs), 모션 비디오 | FP8 ~14–16GB, GGUF Q4/Q5 8–12GB. 16GB Q8로 5초 1024×574 ≈ 7분+ | 실제 걷기 모션 품질 + 신원 유지 | 모션 소스 영상을 준비해야 함; 루프 끊김은 별도 처리 | 높음(공식 문서+VRAM 수치 보고) |
| Wan 2.2 Fun Control — OpenPose/뎁스/경로 컨트롤 비디오로 포즈 주도 영상 생성(first-last-frame으로 80프레임 포즈 시퀀스 사례) | docs.comfy.org/tutorials/video/wan/wan2-2-fun-control, reddit.com/r/comfyui/comments/1tnbz8d | Wan2.2 Fun Control 가중치 | FP8/GGUF로 16GB 가능(832×480 권장) | 포즈 시퀀스를 영상처럼 일관되게 | 모델 추가 다운로드 | 중~높음(공식 문서+커뮤니티) |
| **LTX-2.3 22B dev fp8 (파일 보유 중)** — i2v 후 first-last-frame으로 같은 포즈 시작/끝 → seamless 루프 | comfy.org/hub/workflows/ltx-2-3-image-to-video-7cc1d3bd2802, thundercompute.com/blog/ltx-2-3-comfyui, runpod.io/articles/guides/comfyui-ltx-2-runpod, reddit.com/r/StableDiffusion/comments/1q6of3f | 보유 fp8 가중치 + block swap/CPU offload, ComfyUI-LTXVideo 노드 | 16GB에서 offload로 동작, 실속 540p 수준. distilled fp8 540×960 @16GB(4090 노트북) ≈ 250초 — 22B fp8은 그보다 느릴 것(추정) | 캐릭터가 프레임을 채움, 25fps 121프레임≈5초 | 22B@16GB는 메모리 압박 큼; 루프는 first-last-frame(youtube.com/watch?v=5nPzKukT9-Y) 필요 | 중~높음(수치는 distilled 기준) |
| FramePack — 6GB VRAM으로 60~120초 i2v | comfyui-wiki.com/en/tutorial/advanced/video/frame-pack | FramePack(ComfyUI 노드 또는 단독 앱) | 6GB~ | 저사양 i2v 대안 | 긴 클립 불필요(시트엔 3~5초면 충분) | 중 |

## 3. 일관성 기법 (신원 유지)

| 기법 | 출처 URL | 필요한 것 | VRAM·시간 | 기대 효과 | 알려진 약점 | 확실도 |
|---|---|---|---|---|---|---|
| Flux 2 Klein으로 캐릭터 턴어라운드 시트 생성(레퍼런스→다각도) | reddit.com/r/StableDiffusion/comments/1tkf9uc | klein 4B(보유) | 확인 못함(스레드 열람 차단) | 방향별 신원 유지 | 본문 검증 실패 — 내용 미확인 | 낮음(존재만 확인) |
| FLUX.1 Kontext dev 12B 로컬 편집 — 첫 프레임 참조해 포즈 변경 | docs.comfy.org/tutorials/flux/flux-1-kontext-dev | Kontext dev(fp8) | 12B fp8@16GB 가능(커뮤니티 통상치) | "첫 프레임 유지 + 포즈만 변경" 직접 지원 | 4B klein에는 직접 적용 불가(별 모델), 16GB 경계 | 높음(공식 문서) |
| Qwen-Image-Edit 2509 GGUF — 포즈 전이·다중 이미지 편집, mor-o 파이프라인도 W1에 채용(Qwen-Image-Edit 2509 + InstantX ControlNet-Union) | huggingface.co/QuantStack/Qwen-Image-Edit-2509-GGUF, thundercompute.com/blog/qwen-image-edit-comfyui, github.com/mor-o/comfyui-2d-character-pipeline | Q5 GGUF + 8-step Lightning LoRA | Q5가 16GB 내장 | 레퍼런스+OpenPose 스켈레톤→포즈 입힌 새 프레임 | 20B라 Q4 이하는 품질 저하 | 높음 |
| PuLID 계열 — SDXL에서 IPAdapter FaceID 대비 얼굴 일관 우위 보고, FLUX.2용 PuLID 구현 존재 | github.com/iFayens/ComfyUI-PuLID-Flux2, reddit.com/r/comfyui/comments/1lai5yi | PuLID 노드+인코더 | 경량 | 참조 1장→일관 캐릭터 | 얼굴 중심 — 전신 의상·실루엣 일관은 보조 수단 | 중 |
| 3D화 후 다방향 뷰: Hunyuan3D 2.x 멀티뷰(턴어라운드 시트→4뷰→메시→렌더), TripoSR(~6GB, 단일 이미지·품질 최하) | docs.comfy.org/tutorials/3d/hunyuan3D-2, triposr.org/blog/free-image-to-3d | Hunyuan3D 노드/모델 | TripoSR ~6GB, Hunyuan3D는 공식 문서 참조 | 완벽한 방향별 회전 뷰 | 캐주얼 픽셀 스타일 캐릭터는 메시 품질 한계; 파이프라인이 김 | 중(공식 문서, 픽셀아트 적용 사례는 확인 못함) |

## 4. 해상도·선명도

| 기법 | 출처 URL | 필요한 것 | VRAM·시간 | 기대 효과 | 알려진 약점 | 확실도 |
|---|---|---|---|---|---|---|
| **프레임당 단독 고해상도 생성(1024²급) → 정수배 축소 → 팔레트 양자화.** 통그리드 생성 금지가 커뮤니티 표준 해법(문제 3개 동시 완화) | github.com/dimtoneff/ComfyUI-PixelArt-Detector, inzaniak.github.io/blog/articles/the-pixel-art-comfyui-workflow-guide.html | PixelArtDetectorConverter/ToImage 노드(다운스케일+팔레트+픽셀퍼펙트) | 사실상 0(후처리) | 128px 셀을 캐릭터가 꽉 채움, 뭉개짐 해소, 팔레트 통일 | AI 산출은 비정수 픽셀 섞임 | 높음 |
| 비정수 픽셀 스냅: Unfaker/pixel-snapper — 자동 스케일 감지 후 수학적으로 완벽한 픽셀로 복원 | github.com/CalaKuad1/ComfyUI-PixelArt-Unfaker, reddit.com/r/comfyui/comments/1uy53ca | 노드/스크립트 | 0 | 흐릿한 결과를 선명하게 | 스케일 감지 실패 시 1로 귀결 | 높음 |
| 순서 원칙: 고해상도 생성 → 배경 제거(BiRefNet) → 정수 축소 → 제한 팔레트(게임 전체 단일 팔레트로 드리프트 제거) | sorceress.games/blog/ai-sprite-generator-pixel-walk-cycles-idles-and-vfx | 위 노드들 | 0 | 팔레트 드리프트 제거·스타일 통합 | 해당 블로그 도구는 외부 서비스(원칙만 채택) | 높음(원칙) |
| 스프라이트 시트 전용 모델 Retro Diffusion `rd-animation` — 프레임 정렬까지 학습된 모델의 존재 증명 | sorceress.games 위 글 | 유료 앱/API — **외부 API라 제약 위반, 참고만** | - | on-model 정렬 | 로컬 무료 아님 | 중 |

## 5. 픽셀아트 걷기 사이클 작법 (검증 기준)

| 항목 | 출처 | 내용 |
|---|---|---|
| 프레임 수 | slynyrd.com/blog/2024/5/24/pixelblog-50-human-walk-cycle | 8프레임이 최적 유체성, 4프레임이 핵심 키포즈(contact·passing·up·down) — 자동 생성은 8프레임에서 접촉/경과 포즈가 맞는지 검사 |
| 2/4/6/8 프레임 단계별 작법 | lospec.com/pixel-art-tutorials/how-to-pixel-art-tutorials-17-walk-cycle-6-8-frames-by-dual-core-studio (및 동일 저자 12편) | 저프레임부터 확장하는 표준 절차 — 생성 결과를 4프레임으로 자르고 보간 검증에 사용 |
| 검증 기준 | spritefy.com/blog/pixel-art-walk-cycle | 최소 4프레임, 6~8이 무게감·바운스, 재생 6~8FPS, **foot sliding 방지**, 셀 내 실루엣 위치 고정(정렬 안 되면 엔진에서 떨림) — sorceress 블로그도 "wobble=정렬 실패"로 동일 진단 |

참고: comfy.org Hub의 "Sprite Sheet Generator", "character turnaround" 워크플로는 확인 결과 **Nano Banana Pro(Google API) 기반**이라 외부 API 금지 제약 위반 — 배제. "Syncretic PARTNR"류는 확인 못함. Reddit klein 턴어라운드 스레드(1tkf9uc)는 네트워크 차단으로 본문 검증 실패.

## 기존 자산으로 바로 시험 (klein 4B, SDXL, pixel-art-xl, ltx-2.3-22b-dev-fp8 보유)

1. **SDXL + pixel-art-xl + OpenPose ControlNet, 프레임별 단독 생성**(노드만 추가, ControlNet 가중치 수백 MB) — WalkingPoseGenerator(AnotherUtils)로 8프레임 포즈 시퀀스 코드 생성 → 각 프레임을 1024²로 단독 생성 → PixelArt-Detector로 8배 축소+팔레트. 문제 3개(작음·뭉개짐·불일치)를 직격하며 VRAM 부담 최소. **1순위.**
2. **LTX-2.3(보유 파일) i2v** — 캐릭터 1장에서 3~5초 클립(first-last-frame으로 루프 고정) → Video Combine 프레임 저장 → 같은 픽셀화 체인. 16GB에서는 offload 필수·540p 수준. **2순위.**
3. **klein 4B 레퍼런스→턴어라운드/포즈별 1장씩**(Reddit 1tkf9uc 워크플로 재현 시도) — klein이 레퍼런스 편집을 지원하는지 커뮤니티 사례로 시험. **3순위.**

## 새로 받아야 하는 조합 (다운로드 필요)

4. **Wan 2.2 i2v 14B GGUF Q4/Q5 + Lightx2v 4-step** — mor-o 파이프라인(W2→W3) 재현. 유일한 "스프라이트 시트 전용" 1차 사례라 LTX 결과가 부실하면 이쪽. **4순위.**
5. **Qwen-Image-Edit 2509 Q5 GGUF + Lightning LoRA** — 포즈 스켈레톤 입히기(방향 전환 프레임). **5순위.**
6. FLUX.2-dev-Fun-Controlnet-Union(klein 호환 불확실), Wan 2.2 Animate(모션 소스 영상 필요), Hunyuan3D/TripoSR(3D 뷰) — **6순위 이하.**

공통 노드(모두 무료·로컬): ComfyUI-PixelArt-Detector, ComfyUI-PixelArt-Unfaker, ComfyUI-GGUF, comfyui_controlnet_aux, ComfyUI-RMBG(BiRefNet), ComfyUI-LTXVideo.
