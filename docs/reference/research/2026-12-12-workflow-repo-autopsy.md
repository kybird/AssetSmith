# 조사 — 공개 걷기 스프라이트 파이프라인 워크플로 파일 해부 (2026-12-12)

> 조사 방법: 워크플로 JSON·README·문서 원문 직접 열람, 갤러리 이미지 육안 확인. 다운로드·로컬 수정 없음.
> 하드 제약: 외부 API 금지·로컬 16GB. 보존 사유: 사용자 지시(2026-12-12). 원문은 에이전트 보고 그대로.

## 1. Tidwell32/comfyui-sprite-generator

**(a) 노드 체인** (`sprite-generator.json` 직접 해석 — 단일 파일, 배치 노드 없음, 1024²·batch 1):
1. Qwen-Edit 단계: `UnetLoaderGGUF` → **`Qwen-Image-Edit-2509-Q3_K_M.gguf`**, `CLIPLoader` → **`qwen_2.5_vl_7b_fp8_scaled.safetensors`**, `VAELoader` → **`Qwen_Image-VAE.safetensors`**, `LoraLoaderModelOnly` → **`Qwen-Image-Lightning-4steps`**(위젯은 V2.0, 메타데이터는 V1.0), `ModelSamplingAuraFlow shift=3` + `CFGNorm`. KSampler: seed 1001 fixed, 4 steps, CFG 1, res_multistep/beta, denoise 1. 캐릭터 이미지(lanczos 1MP) + 포즈 스켈레톤(OpenPose BODY_25, 폴더 증분 로드)이 `TextEncodeQwenImageEditPlus`로 함께 인코딩됨 — 프롬프트는 "clean cutout floating on pure white".
2. 그림자 제거: `ImageRemoveBackground+`(RemBG u2net) → 흰 배경 합성 → `CropByMask V2`(8px 정렬).
3. 픽셀화: SDXL(`sd_xl_base_1.0_0.9vae`) + **`Pixel_Art_SDXL.safetensors`** LoRA + **`pixelateX8VAEForSDXL_v10.safetensors`** VAE로 img2img 4 steps, CFG 5, **denoise 0.15**, seed randomize.
4. 축소: `ImageScaleBy` nearest-exact ×0.125 → ×8(8px 그리드 스냅) → 최종 `scale_to_height=64`(easy int) → `easy imageRemBg`(BEN2) → 번호 카운터로 저장.

**(b) 일관성**: 캐릭터 참조 이미지를 Qwen-Edit 프롬프트로 전달 + 시드 고정(1001). 그러나 **프레임 간 정렬 장치가 전혀 없고**, 시트 조립 노드도 없다 — 프레임마다 개별 실행·개별 파일 저장이라 걷기 시트를 만들려면 외부 조립 필수. SDXL 픽셀 단계는 시드 랜덤이라 프레임마다 질감이 달라질 수 있다.

**(c) 팔레트**: 그래프 내 없음. README가 "Aseprite에서 indexed 모드로" 수동 변환을 안내.

**(d) 16GB**: Q3_K_M 양자라 유일하게 **16GB 이식 가능성이 가장 높은 구조**. Qwen 20B Q3_K_M(~8.4GB)+VL fp8(~8GB)은 ComfyUI 자동 오프로드로 순차 상주하면 16GB에서 돌 가능성 있음(실측 필요, SDXL 단계는 Qwen 해제 후 실행되므로 여유). 다만 이 파이프라인은 포즈 1장당 1회 실행이라 "시트 통생성"이 아니라 N회 반복이다.

**(e) 품질**: **공개 샘플 산출물 없음** — README에는 `workflow.png`(그래프 프리뷰)만 있고 결과 이미지는 없음. 이슈 0건(실패 보고도, 성공 보고도 없음). 스타 12. 문서 주장만 확인했을 뿐 품질은 **판정 불가**.

## 2. mor-o/comfyui-2d-character-pipeline

**(a) 노드 체인** (docs 5종 + `workflows/*/workflow_api.json` 직접 열람):
- **W1 포즈 편집**: Qwen-Image-Edit-2509 **Q5_K_M GGUF(~10GB)** + `Qwen2.5-VL-7B-Instruct-Q5_K_M.gguf`(~5GB)+mmproj F16 + `Qwen-Image-InstantX-ControlNet-Union.safetensors`(~2.5GB, openpose 서브타입) + Lightning 4steps LoRA → 캐릭터 PNG+스켈레톤→포즈된 키프레임.
- **W2 영상 생성(걷기 핵심)**: `WanImageToVideo` 단일 키프레임 i2v. **`wan2.2_i2v_high_noise_lightx2v_Q5_K_M.gguf` / `..._low_noise_...` (각 ~10.8GB)**, `umt5-xxl-encoder-Q5_K_M.gguf`, `wan_2.1_vae.safetensors`(2.2 VAE 쓰면 "36 vs 64 channels" 오류 — 문서 명시). 512×512, **33프레임(4n+1 규칙: 9/13/17/21/25/33/49/81)**, 16fps, KSamplerAdvanced 2단계(각 4 steps, high 0→2 / low 2→10000, shift 8), seed 12345 공통. 자체 `VRAMUnloadModel`이 stage 사이에 전 단계 expert를 `meta` 텐서로 강제 언로드 + 캐시 무효화.
- **W3 시트 조립**: `BiRefNetRMBG`(BiRefNet_toonout, ~300MB) → 알파 브랜치(마스크 반전 필수 — 문서에 버그성 주의 명시) + YUV 변환으로 Rec.601 그레이스케일 → `ImageScale` 128 → 프레임별 `ImageFromBatch`+`ImageStitch`(right, spacing 0) → **128px 셀, 33프레임 = 4224×128 RGBA PNG**.

**(b) 일관성**: 단일 베이스 PNG가 W2 start_image로 전체 영상의 정체성 고정(비디오 모델 시간 일관성) → 프레임 정렬이 모델 내재적으로 유지됨. W4는 VACE 인페인트로 마스크 외 픽셀 "bit-exact" 보존을 보장.

**(c) 팔레트·픽셀화**: **없음(의도적)** — 그레이스케일 RGBA를 런타임 틴팅용으로 설계. 픽셀아트 양자화는 범위 밖이라 별도 단계 필요.

**(d) 16GB 이식**: 설계 기준 24GB(3090), 측정 피크 **~18GB**(stage 로드 16→샘플링 18→언로드 6→VAE 8). 16GB로 내리려면: ① 두 expert를 Q4_K_M(~8.5GB) 또는 Q3_K_M GGUF로 교체, ② UMT5도 Q4(~2.5GB), ③ NUM_FRAMES 33→17~25, ④ 해상도 512 유지. 이때 피크 약 12~14GB 추정(추정치이지 문서 검증 아님). 언로드 훅이 ComfyUI 업그레이드에서 깨지는 failure mode를 문서가 경고 — 16GB에서는 이 훅이 생존 조건. W1은 Q5 기준 ~17GB로 16GB 초과 → Q4 교체 또는 W1 생략(선택 헬퍼).

**(e) 품질 — 샘플을 직접 봄**: `samples/base_animations/walking/walking.png`(4224×128)을 브라우저에서 확대 열람. 치비 그레이스케일 캐릭터, 프레임별 보행 포즈가 자연스럽고 **셀 기준선·크기가 안정적, 지각 변동/림 뭉개짐 없음**. 단 안티앨리어스드 부드러운 화풍 — 픽셀아트 격자로 스냅되어 있지 않음. 검증일 2026-04-18, 이슈는 "모델 링크 깨짐 1건(수정됨)"뿐.

## 3. Civitai — fellowricky V1 / Eloque V2

**V1** (model 2425415, creator **fellowricky**): Wan 2.2 I2V-A14B 기반, 입력 480×480 → first+last 프레임 지정 영상 → 프레임 추출 → nearest-exact 64px 축소 → 수평 시트 스티치. v1.2(11KB zip)에 그린스크린 제거·컬러 코렉션 추가. **직접 열람**(갤러리 jpeg 2장, 320×192 = 64px 셀 5×3): 도마뱀 기사 픽셀 화풍의 품질은 "그럴듯한 픽셀아트" 수준이나, **검(세이버) 형상이 프레임마다 변형·소실되고 망토 윤곽이 흔들리며** 얇은 명선에 nearest 다운스케일 톱니 잔상. 배경 흰색(투명 없음). 1.6k 다운로드/좋아요 30 — 실패 보고성 댓글은 API 404로 확인 불가. **워크플로 zip 내부 JSON은 다운로드 금지라 미확인** — 위 구조는 페이지 설명 근거만.

**V2** (model 3021972, creator **Eloque** — V1과 동일인 여부 미확인): "Posed Sprite Sheet Generator" v2.0/v2.1(~58MB zip). 구성: ① Qwen-Image-Edit-**2511** bf16 + 4-step Lightning + Qwen2.5-VL 7B fp8(측면 스틸 생성), ② **SCAIL-Preview Q8_0 GGUF** + lightx2v 480p distill LoRA + umt5 fp8 + Wan2.1 VAE + CLIP vision H + BiRefNet(포즈 조건부 영상), ③ DWPose + 자작 **PoseCapture** 노드(깊이 버퍼된 3D 실린더 포즈 — 겹치는 팔다리 계층 명확화). 워크/숏 어퍼컷/헤비 어퍼컷 3종 투명 시트 출력. **직접 열람**(v2.1 워크 프리뷰 jpeg): 경찰 캐릭터 **32프레임(8×4)**, 동일 인물 비율·선화 유지가 매우 우수, contact-down-passing-up 사이클 판독 가능, 근 팔다리가 원 팔다리 앞에 유지됨. 단 **HD 화풍이지 픽셀아트가 아니며**, 16GB 판단은 불가. SCAIL-Preview의 파라미터 수·VRAM 요구를 확인 못 했고 Qwen-Edit-2511 bf16은 ~40GB급이라 **16GB 직행은 사실상 막힘(GGUF 교체 필요하며 존재 여부 미확인)**. 다운로드 111회, 리뷰 소수 — 표본 부족.

## 4. 추가 발견 파이프라인

**brunocpf/spritekiln** (GPL-3.0, 노드 41개+워크플로 30개): 가장 방대. 픽셀 후처리 체인이 내장 — `SK Pixel Perfect`(그리드 스냅, auto_detect는 첫 프레임 격자를 배치 전체에 적용), `SK Palette`(OKLab k-means, PICO-8/GameBoy/Endesga 프리셋, Bayer 2/4/8 — "애니메이션은 고정 패턴이어서 안 심함"/Floyd–Steinberg), `SK Pixel Cleanup+Outline`, `SK Frames→Spritesheet`+Aseprite 호환 `_sheet.json`(행당 방향 태그). **Workflow 09** = FLUX.2 klein base + **svntax 4-walk sheet LoRA**, 512 렌더→128×128 4방향 시트(52초) — **우리가 품질 부족 판정한 "klein+4walk 통생성"과 동일 접근**. **Workflow 16** = Wan2.2 I2V-14B GGUF **Q4_K_M** + styly-agents pixel-animate LoRA + Lightning, 640×640 캔버스(아트픽셀당 영상픽셀 8개), 4n+1 프레임. VRAM 안내 "~24GB 또는 48GB unified가 모든 워크플로에 여유" — **NVIDIA는 미검증, 개발은 Apple MPS**. LoRA 정확한 파일명은 README 미기재(확인 못함).

**japaneserunic/blubs-pixel-nodepack**: MiniMax **H3 외부 API** 영상 → 픽셀 시트 변환 노드팩. 후처리 아이디어는 우수(배치 공유 팔레트 양자화, Crawl Killer 히스테리시스, 루프 트림, 앵커 크롭)지만 **외부 API 금지 조건에 위배 — 탈락**.

**Comfy Hub "Single Image to Animated Sprite Sheet"**(Purz): Nano Banana 2 **Comfy Cloud 유료 API** 의존 — **탈락**.

## 결론: 가장 완성도 높은 파이프라인 1개

**mor-o W2→W3 골격 + 픽셀화 단계만 보강**하는 조합을 권한다. 이유: ① 샘플 품질을 직접 눈으로 검증한 유일한 걷기 파이프라인이고(정렬·일관성 우수), ② GGUF 양자화를 전제로 설계돼 16GB 이식 경로가 문서로 명시된 유일 사례(MoE 단계 언로드 전략까지 문서화), ③ 프레임 정렬을 비디오 모델의 시간 일관성으로 해결 — 포즈별 개별 생성(Tidwell32)이나 first-last 보간(V1)보다 근본적으로 안정적. 부족한 픽셀화·팔레트는 spritekiln의 `SK Pixel Perfect`/`SK Palette` 노드를 W3 뒤에 붙이는 식으로 보간(모델 추가 다운로드 없음). 4방향은 키프레임 4장(각 방향)→W2 4회.

**모델 다운로드 목록(16GB 이식용, Q4 교체 가정)** — 핵심 걷기 루프:
| 파일 | 대상 폴더 | 용량(문서 기준 Q5, Q4는 미검증 추정) |
|---|---|---|
| `wan2.2_i2v_high_noise` Distill-Lightx2v-4step GGUF Q4_K_M | unet | Q5=10.8GB → Q4 ≈ 8~9GB |
| `wan2.2_i2v_low_noise` 동일 | unet | ≈ 8~9GB |
| `umt5-xxl-encoder` GGUF Q4_K_M | text_encoders | Q5=5GB → Q4 ≈ 3GB |
| `wan_2.1_vae.safetensors` (2.1 필수) | vae | ~250MB |
| BiRefNet_toonout (자동 다운로드) | RMBG | ~0.3GB |
| 합계(핵심) | | **약 20~22GB** |

선택(W1 포즈 편집 포함 시): Qwen-Image-Edit-2509 GGUF Q4_K_M(~8.5GB) + Qwen2.5-VL-7B GGUF Q4+mmproj(~4GB) + InstantX ControlNet-Union(~2.5GB) + Qwen VAE(~250MB) + Lightning 4steps LoRA(~600MB) → +16GB. 선택(픽셀화를 SDXL로 할 경우): `sd_xl_base_1.0_0.9vae`(6.5GB)+`Pixel_Art_SDXL`+`pixelateX8VAE` → +7GB.

**명시적 미확인 항목**: Civitai V1/V2 워크플로 zip 내부 JSON(다운로드 금지), SCAIL-Preview의 용량·16GB feasibility, jayn7 GGUF 저장소의 Q4_K_M 존재 여부(세션에서 Q5만 문서 확인), Tidwell32 실출력 품질(샘플 부재), spritekiln LoRA 정확 파일명, V2 시트 셀 크기 수치(프리뷰에서 8×4 추정만). Q4 전환 시 피크 12~14GB는 **문서 근거가 아닌 용량 산술 추정**이므로 첫 실행에서 실측 필수.
