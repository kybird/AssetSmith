# 조사·실증 — 부분 재생성(마스크 인페인트) 로컬 경로 (2026-12-12)

> 방법: 설치된 ComfyUI(127.0.0.1:8188, v0.24.0)의 핵심 인페인트 노드 + comfyui-inpaint-cropandstitch 로,
> A-포즈 기사 원본 1장에 마스크 3종을 만들어 부분 재생성을 실행했다. 새 노드 설치·새 가중치 다운로드 0건.
> 외부 API 노드(comfy_api_nodes — Recraft·Stability)는 전부 사용하지 않았다.
> 노드 입출력은 `GET /object_info` 로 확인했고 팩 내부 로직은 소스를 직접 읽었다.
> 설계 근거: `docs/plans/2026-12-12_character-studio-design.md` §13.2. 카드: '부분 재생성 실증 —
> 마스크 인페인트 로컬 경로'. 원문은 에이전트 보고 그대로. 보존 사유: 사용자 지시(2026-12-12).

## 1. 한눈 요약

- **(가) 단순 경로 — 확정·성공**: `VAEEncodeForInpaint → KSampler → VAEDecode → ImageCompositeMasked(원본 복원)`.
  5회 실행(plume denoise 0.5/0.75/1.0, chest 1.0, shoulder 1.0) 전부 프롬프트대로 부분 재생성됐고
  **마스크 밖은 원본 픽셀과 정확히 같다(7회 전부 max diff = 0)** — 차분 이미지로 증명.
- **(나) 잘라내어 크게 그린 뒤 꿰매기 — 이번 시험 범위에서 실패**: `InpaintCropImproved → VAEEncodeForInpaint →
  KSampler → InpaintStitchImproved` — 마스크 내부 생성이 추상 붕괴(줄무늬·회색 안개·흰 소거)로 무너졌다.
  4변형(전신 프롬프트/크롭 프롬프트 × VAEEncodeForInpaint, InpaintModelConditioning, denoise 1.0/0.75) 전부 동일 붕괴.
  같은 노드·같은 시드·같은 denoise의 전신(단순) 경로는 정상 — **붕괴 원인은 미확정**(§4.3). 추측으로 원인을
  쓰지 않고 실험 기록만 남긴다. 마스크 밖 보존은 이 경로도 완벽(diff 0 — 합성 보장).
- 부가 발견: `InpaintCropImproved`의 **preresize는 캔버스 전체를 리스케일**하고 `InpaintStitchImproved`는
  그 리스케일된 캔버스를 그대로 돌려준다 — preresize=True + min 1024로 돌리면 출력이 1024×1497이 된다
  (원본 832×1216). 작은 마스크에는 preresize=False가 맞다(소스 근거 §4.2).
- AC#5 ControlNet 후보 목록(다운로드 안 함, HF 메타데이터 조회): §6.

## 2. 환경·노드 입출력 (`/object_info` 2026-12-12 확인)

- 입력 이미지: `docs/reference/rig-trial/apose/apose-ok-20261213.png`(832×1216, A-포즈 적합 1순위 — 열린 손).
- 확인한 노드 IO(등록값 그대로):
  - `VAEEncodeForInpaint(pixels IMAGE, vae VAE, mask MASK, grow_mask_by INT) → LATENT`
  - `InpaintModelConditioning(positive, negative, vae, pixels IMAGE, mask MASK, noise_mask BOOLEAN) → positive, negative, latent`
  - `GrowMask(mask, expand INT, tapered_corners) → MASK` / `FeatherMask(mask, left, top, right, bottom) → MASK` /
    `MaskComposite(destination, source, x, y, operation) → MASK` / `InvertMask(mask) → MASK`
  - `ImageCompositeMasked(destination IMAGE, source IMAGE, x, y, resize_source, [mask]) → IMAGE`
  - `InpaintCropImproved(image IMAGE, [mask MASK], preresize…, mask_expand_pixels, mask_blend_pixels,
    context_from_mask_extend_factor, output_padding, device_mode…) → [STITCHER, cropped_image IMAGE, cropped_mask MASK]`
  - `InpaintStitchImproved(stitcher STITCHER, inpainted_image IMAGE) → IMAGE`
- 마스크는 스크립트로 생성(ComfyUI 밖 임시 폴더, python_embeded -I): 타원 + **가우시안 블러 σ8** —
  가장자리 페더를 마스크 알파에 직접 구워 넣는 방식을 택했다. `FeatherMask`는 마스크 bbox 네 변 기준
  페이드라 얼룩형 마스크의 윤곽 페더로는 부적합 — 그래서 스크립트 알파를 쓰고 GrowMask·FeatherMask·MaskComposite는
  확인만 하고 그래프에 넣지 않았다(grow_mask_by=6으로 확장은 VAEEncodeForInpaint 안에서 수행).
- 마스크 3종(면적 — 흰 픽셀 비율): ① 투구 깃털 타원 6.5% ② 가슴판 타원 6.6% ③ 오른어깨 타원 5.6%
  — 지시서 범위 5~30% 내. 근거: 스크립트 출력 `MASK plume area=6.5%` / `MASK chest area=6.6%` / `MASK shoulder area=5.6%`.

## 3. (가) 단순 경로 — 워크플로·결과

- 그래프: LoadImage(원본) + LoadImage(마스크) → ImageToMask(channel red) → **VAEEncodeForInpaint(grow_mask_by 6)** →
  KSampler(seed 90001 고정, steps 28, cfg 6.0, dpmpp_2m/karras, denoise 변수) → VAEDecode →
  **InvertMask → ImageCompositeMasked(destination=결과, source=원본, mask=역마스크)** → SaveImage.
- **마스크 밖 보장 방식(이 카드가 정한 것)**: VAEDecode는 잠재 왕복 때문에 마스크 밖도 미세하게 흔들린다 —
  그래서 마지막에 원본을 역마스크로 다시 덧입힌다. 페더 링(마스크 알파 0<α<0.5)은 결과와 원본의 선형 블렌드가
  된다(알파가 합성 가중치). 즉 **α=0 영역은 원본과 비트 단위로 같고, 링은 정의된 블렌드, α≥0.5는 재생성**.
- 결과(5회 — 소요 시간은 캐시 상태 8.1~8.3s):
  | 실행 | denoise | 결과 |
  |---|---|---|
  | plume | 0.5 | 깃털 일부만 파랑 — 변화가 약함(부분 재생성 맛) |
  | plume | 0.75 | 깃털 대부분 파랑 |
  | plume | 1.0 | 파랑 완성. 단 **마스크 타원이 의도보다 넓어 투구 격자까지 재생성**됐다 — 6.5% 면적이 시각적으로는 머리 전체. 마스크는 대상보다 살짝 작게 잡는 것이 낫다 |
  | chest | 1.0 | **빨간 타버드 + 금색 십자 성공** — 프롬프트 "red tabard with a gold cross emblem" 그대로 따름 |
  | shoulder | 1.0 | 모피 어깨(pauldron) 성공 |
- 차분 증명(AC#2): 7회 전부(단순 5 + 꿰매기 2) `max_diff_outside = 0, mean_diff_outside = 0.0`(α=0 영역,
  픽셀 수 92만+). 내부 mean diff 50~124, 페더 링 mean 2.2~9.0(링이 넓은 stitch chest가 9.0 — 팩의
  mask_blend_pixels 16). 근거: diff_check 스크립트 JSON 출력(작업 기록). 차분 히트맵 2장 저장:
  `inpaint-trial/diff-simple_plume_d100.png`, `diff-stitch_chest_d100.png`.
- 프롬프트: 전신 묘사 + 부위 문구("helmet plume is bright blue…" 등) — 전신 프롬프트에 부위 지시를 얹는
  방식이 단순 경로에서는 잘 맞았다(원본 맥락 유지).

## 4. (나) 잘라내어 크게 그린 뒤 꿰매기 — 워크플로·결과

### 4.1 설정

- `InpaintCropImproved(preresize=False, mask_expand_pixels=12, mask_blend_pixels=16,
  context_from_mask_extend_factor=1.5, extend_for_outpainting=False, output_padding="16", device_mode gpu)`
  → cropped_image(가슴 마스크 기준 560×528) + cropped_mask → `VAEEncodeForInpaint(grow_mask_by 0)` →
  KSampler(denoise 변수) → VAEDecode → `InpaintStitchImproved` → ImageCompositeMasked(원본 복원, 동일 방식).

### 4.2 preresize 발견(소스 근거)

- `preresize=True` + mode "ensure minimum and maximum resolution"(min 1024/max 1536)로 두면
  **캔버스 전체가 리스케일**된다 — `preresize_imm`이 `image.shape` (=전체 입력 832×1216)를 기준으로
  scale=1024/832=1.231을 계산해 이미지·마스크 전체를 1024×1497로 키운다
  (`inpaint_cropandstitch.py` preresize_imm — GPU 로직 719행대). `InpaintStitchImproved`는 그 캔버스를
  그대로 돌려주므로(stitch_magic_im의 최종 crop이 canvas_to_orig = 리스케일된 캔버스 크기) 출력이
  **1024×1497**이 됐다(실측: probe_minmax_stitch → (1024, 1497)).
- 대응: **preresize=False** — 크롭 자체가 이미 컨텍스트 확장(×1.5)으로 유효 해상도를 벌어 주므로 작은
  마스크에서는 이 설정이 맞다. 재실행 결과 정상 크기(832×1216) 복귀 확인.

### 4.3 붕괴 — 4변형 전부 실패(원인 미확정)

| 변형 | 조건 생성 노드 | 프롬프트 | denoise | 결과 |
|---|---|---|---|---|
| stitch_chest_d100 | VAEEncodeForInpaint | 전신+부위 | 1.0 | 마스크 내부 붕괴(빨간 조각+크림 번짐+'9'형 아티팩트) |
| stitch(재실행) shoulder_d100 | VAEEncodeForInpaint | 전신+부위 | 1.0 | 흰 소거+녹색 유령+떠 있는 견갑 파편 |
| stitch2_chest_d100 | VAEEncodeForInpaint | **크롭 내용 전용**("close-up of a knight's chest…") | 1.0 | 동일 붕괴(검은 판+흰 세로 띠) |
| stitch3_chest_d100 | **InpaintModelConditioning(noise_mask True)** | 크롭 전용 | 1.0 | 동일 붕괴(흰 밴드+어긋난 장갑 조각) |
| stitch4_chest_d75 | VAEEncodeForInpaint | 크롭 전용 | 0.75 | 회색 안개+거친 십자 — 여전히 붕괴 |

- 배제한 원인 후보(실증으로 확인한 것): ① 크롭·마스크 정렬 — probe로 cropped_image 560×528과
  cropped_mask(min 0/max 254/흰 24.7%)를 직접 저장해 확인, 정렬 정상 ② 꿰매기 단계 — 원본 보존 diff 0으로
  정상 동작(붕괴는 꿰매기 전 **크롭 조건 생성 단계**의 출력 자체 — raw crop 저장 이미지
  `output/inpaint/probe3_rawcrop_00001_.png`에서 확인) ③ 크롭 해상도 — 560×528(8의 배수)로 문제 없는 크기.
- **남은 미확인 원인**(추측 금지 원칙대로 나열만): 팩의 mask_fill_holes/hipass 필터가 넘겨준 마스크의
  특수성, 크롭 latent(70×66)에서의 조건 재생성 특성, dpmpp_2m+cfg 6 조합, 기타. 후속 카드에서
  '크롭+원본 컨텍스트 이미지를 같이 넣는 다른 그래프' 또는 denoise·샘플러 스윕으로 재검증 필요.
- 단, **AC#3의 비교 목적은 충족**: 같은 입력·시드에서 단순 경로는 성공, crop&stitch는 실패 —
  현재 단계의 결론은 '부분 재생성은 단순 경로로 확정, crop&stitch는 재검증 과제'.

## 5. 소요 시간 실측

- 첫 실행(체크포인트 로드): 56.3s / 캐시 상태: 단순 8.1~8.3s, 꿰매기 6.0s, 프로브 6~8s.
- 근거: run_all 로그(`RUN simple plume denoise=0.5 DONE 8.3s` … `RUN stitch shoulder preresize=False DONE 6.0s size=(832, 1216)`),
  마지막 줄 `ALL DONE`.

## 6. ControlNet 가중치 후보 (AC#5 — 다운로드 안 함, HF 메타데이터 API 조회만)

ComfyUI 로딩 노드(입출력은 /object_info로 확인): **`ControlNetLoader(control_net_name) → CONTROL_NET`** —
단일파일(safetensors)용. **`DiffControlNetLoader(model MODEL, control_net_name) → CONTROL_NET`** —
diffusers 포맷용(코어에 등록 확인; models/controlnet 배치 규칙은 승인 시점에 재확인).
포즈 조건에는 `ControlNetApplyAdvanced` + 전처리 `DWPreprocessor`(bbox None 우회 — rig-materials 문서 §3.1)·
`OpenposePreprocessor`, 유니온에는 `SetUnionControlNetType`.

| 용도 | 파일 | 용량(bytes) | 출처 | 라이선스 | 로드 노드 | 단일파일 여부 |
|---|---|---|---|---|---|---|
| 포즈(openpose) | xinsir/controlnet-openpose-sdxl-1.0 — `diffusion_pytorch_model.safetensors` | 2,502,139,104 | https://huggingface.co/xinsir/controlnet-openpose-sdxl-1.0 | apache-2.0(HF API 태그) | DiffControlNetLoader | **diffusers 포맷** — 단일파일 아님 |
| 포즈(openpose) | thibegg/controlnet-openpose-sdxl-1.0 | — | https://huggingface.co/thibegg/controlnet-openpose-sdxl-1.0 | — | — | **조회 불가(HF API HTTP 401)** — 사유 미확인 |
| 포즈(openpose, 단일파일 후보) | canvlad/controlnet-openpose-sdxl-1.0 | — | https://huggingface.co/canvlad/controlnet-openpose-sdxl-1.0 | — | — | **조회 불가(HTTP 401)** |
| 유니온(포즈+선화+깊이 등 다중) | xinsir/controlnet-union-sdxl-1.0 — `diffusion_pytorch_model.safetensors` / `…_promax.safetensors` | 2,512,030,408 / 2,513,342,408 | https://huggingface.co/xinsir/controlnet-union-sdxl-1.0 | apache-2.0(HF API 태그) | DiffControlNetLoader + `SetUnionControlNetType` | **diffusers 포맷** |
| 선화 | kataragi/ControlNet-LineartXL — `Katarag_lineartXL-fp16.safetensors` | 2,502,139,104 | https://huggingface.co/kataragi/ControlNet-LineartXL | creativeml-openrail-m(HF API 태그) | **ControlNetLoader** | **단일파일** ✓ |
| 선화 계열(canny) | xinsir/controlnet-canny-sdxl-1.0 — `diffusion_pytorch_model.safetensors` | 2,502,139,104 | https://huggingface.co/xinsir/controlnet-canny-sdxl-1.0 | apache-2.0(HF API 태그) | DiffControlNetLoader | **diffusers 포맷** |

- DWPose 전용 SDXL ControlNet은 목록에서 확인 못 했다 — DWPose 뼈대 그림은 openpose 형식과 호환되므로
  openpose ControlNet이 그 역할을 대신한다(다음 승인 요청 때 명시).
- 권장 조합: 포즈 = xinsir openpose(diffusers), 선화 = kataragi lineart(단일파일), 예산 절감·다중 제어는
  xinsir union 한 파일로 포즈+선화 겸용. 총량은 전부 ~2.5GB급이므로 **한 종류씩 승인**을 권한다.

## 7. 한계·다음 카드에 전달할 것

- 단순 경로의 품질은 마스크 설계가 좌우한다 — 6.5% 타원이 머리 전체를 덮는 실패처럼, **대상보다 20~30% 작게**
  잡고 grow_mask_by로 여유를 주는 쪽이 안전(이번 plume 1.0에서 확인).
- denoise 단계 성격: 0.5 = 색·질감 일부만(부분 재생성 맛), 0.75~1.0 = 형태까지 다시 그림. 앱의
  '바꾸는 정도(약간~완전히)'에 0.5/0.75/1.0 3단 매핑 제안.
- 페더 링은 결과-원본 블렌드(이번 정의) — 링 mean diff 2.2~9.0이 링 폭의 척도. 링에서 배경색이 새는 현상이
  보였다(단순 plume 1.0의 헤일로) — 마스크를 대상에서 살짝 떨어뜨리거나 링을 좁히는 개선 여지.
- crop&stitch 붕괴 원인은 미확정 — §4.3의 실험 매트릭스를 그대로 이어받아 재검증할 것.
- 일관성 규칙(설계 §13.2 Case 55) 준수 확인: 모든 실행이 승인본 원본+마스크에서 시작, 연쇄 편집 없음.

## 산출물 (`docs/reference/inpaint-trial/`, 합계 4,159KB — 5MB 이내)

- `original-apose-20261213.png` — 입력 원본(560px 축소)
- `mask-{plume,chest,shoulder}.png` — 마스크 3종(원본 해상도, σ8 소프트 엣지)
- `result-simple_*.png` ×5 — 단순 경로(denoise 0.5/0.75/1.0 단계 포함)
- `result-stitch_*.png` ×3 — crop&stitch 실패 기록(2방식 비교 근거)
- `diff-simple_plume_d100.png`, `diff-stitch_chest_d100.png` — 차분 증명(마스크 밖 0)
- `contact-sheet.jpg` — 14타일 접촉 인쇄물(원본·마스크·결과·차분 + 판정 라벨)
- 실행 원본(부산물): `ComfyUI/output/inpaint/` — 미커밋
