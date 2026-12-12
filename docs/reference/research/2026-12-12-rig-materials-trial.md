# 조사·실증 — 리그 재료: 관절 좌표·파츠 분리 (2026-12-12)

> 조사 방법: 로컬 ComfyUI(127.0.0.1:8188, v0.24.0)의 `GET /object_info`(전체 1,837 노드 등록 확인)와
> `custom_nodes` 소스 코드를 직접 읽어 입출력을 확정했다. 미설치 후보 2종(ComfyUI-Magos-Nodes,
> ComfyUI-See-through)은 GitHub README로만 확인했다(코드 없음 — 소켓 타입 일부 '미확인' 표기).
> 가중치 용량은 HuggingFace 메타데이터 API(`?blobs=true`)로 조회한 것(다운로드 아님)이다.
> **가중치 자동 다운로드 금지 규칙 준수** — 필요 가중치가 비어 있는 포즈·세그멘테이션 노드는
> 단 하나도 실행하지 않았다. 실행한 것은 §6에 별도 기록.
> 카드: '리그 재료 실증 — 관절 좌표·파츠 분리' (마일스톤 '캐릭터 리그와 키프레임 애니메이션').
> 원문은 에이전트 보고 그대로. 보존 사유: 사용자 지시(2026-12-12).

## 1. 한눈 요약

- **관절 좌표(JSON)**: `DWPreprocessor`(comfyui_controlnet_aux, 설치됨) → `SavePoseKpsAsJsonFile` 경로가 최소다.
  필요 가중치 2개(합계 351,145,849 bytes ≈ 335MB) — `models/DWPose` 가 비어 있어 **실행은 승인 후**.
- **파츠 분리**: `BodySegment`(comfyui-rmbg, 설치됨)가 최소 경로 — 모델 47,210,581 bytes, **CC0-1.0**(HF API 확인).
  단 팔·다리가 통째 클래스라 **상완/전완·허벅지/종아리 분리는 불가** → 그 단계는 SAM3(`SAM3_Detect`, 텍스트
  프롬프트 분할, 가중치 3.45GB)가 맡는다.
- **다운로드 없이 지금 되는 것**: 관절 좌표·파츠 분리 모두 불가(필요 가중치 전부 부재). 대신 입력 이미지 2종은
  로컬 체크포인트 생성 + 픽셀 크롭으로 만들어 `docs/reference/rig-trial/` 에 저장했다.
- **Magos-Nodes**: 스켈레톤 '편집·리타게팅·렌더' 팩 — 검출기가 아니라 검출 결과를 고치는 쪽. AssetSmith의
  '리그 편집기' 카드(다음 카드)와 정확히 겹치는 역할. 미설치.
- **See-through**: 단일 일러스트 → 의미 레이어(최대 ~24층, hair/face/eyes/clothes…) RGBA + 브라우저 PSD 내보내기.
  리그가 원하는 상완/전완 granularity가 아니고, SDXL 기반 파이프라인 2종이 필요해 무겁다. 미설치.

## 2. 사전 확인(가중치 방어)

- `models/` 에서 이 카드와 관련된 폴더는 **전부 실질 비어 있음**: `DWPose`(0)·`yolo`(0)·`ultralytics`(0)·`sam3`(0)·
  `detection`(0)·`nlf`(폴더 없음)·`RMBG`(없음)·`clip_vision`·`controlnet`·`background_removal`은
  `put_*_here` placeholder(0 bytes)뿐. `models/checkpoints` = hassakuXLIllustrious_v30(6.9GB)·sd_xl_base_1.0(6.9GB)·ltx-2.3(29GB).
- `custom_nodes` 전체를 훑어 **>1MB 가중치 번들 검색**: 포즈·분할에 쓸 것이 1개도 없다
  (나온 것: WanVideoWrapper `fantasyportrait/models/face_landmark.onnx` 3MB — 얼굴 랜드마크용, 전신 리그 무관;
  multitalk `encoded_silence.safetensors` 2MB; controlnet_aux mesh_downsampling.npz — MeshGraphormer용).
- `python_embeded` 에 `onnxruntime`·`torch`·`torchvision`·`transformers` 있음(mmpose·ultralytics 없음) —
  onnx 계열 노드의 실행 의존성은 갖춰져 있다.
- ComfyUI 서버 살아있음 확인(`GET /system_stats` — comfyui_version 0.24.0). 재기동 안 함.

## 3. 관절 좌표(JSON) 경로

### 3.1 경로 A — DWPreprocessor + SavePoseKpsAsJsonFile (권장 최소, 설치됨)

- 근거: `custom_nodes/comfyui_controlnet_aux/node_wrappers/dwpose.py`(repo id·파일명),
  `node_wrappers/pose_keypoint_postprocess.py`(JSON 형식·저장), `/object_info` 등록값(입출력).
  등록 노드명은 **DWPreprocessor**("DWPose Estimator" 아님).
- 입출력(`/object_info` 2026-12-12 기준):
  - IN: `image IMAGE`, `detect_hand/body/face enable|disable`, `resolution INT`,
    `bbox_detector` 콤보 `[None, yolox_l.torchscript.pt, yolox_l.onnx, yolo_nas_l_fp16.onnx, yolo_nas_m_fp16.onnx, yolo_nas_s_fp16.onnx]`,
    `pose_estimator` 콤보 `[dw-ll_ucoco_384_bs5.torchscript.pt, dw-ll_ucoco_384.onnx, dw-ll_ucoco.onnx]`
  - OUT: `IMAGE`(스켈레톤 오버레이), `POSE_KEYPOINT`
- JSON 형식(코드 주석 그대로): OpenPose 스타일
  `people[].pose_keypoints_2d = [x1,y1,c1]…[x17,y17,c17]`(몸 17), `face_keypoints_2d`(68),
  `hand_left/right_keypoints_2d`(각 21), 캔버스 크기 동봉. 몸 17 = 코·목·양어깨·양팔꿈치·양손목·양엉덩이·양무릎·양발목
  (+눈·귀 계열) — **뼈 배치 초안으로 충분. 상완/전완 구분은 어깨-팔꿈치-손목 3점을 앱이 분리해 쓰면 된다.**
- `SavePoseKpsAsJsonFile`(같은 팩, 등록 확인): IN `pose_kps POSE_KEYPOINT`, `filename_prefix STRING`, OUT 없음(OUTPUT_NODE) —
  ComfyUI `output/` 에 JSON 파일을 쓴다. 앱은 이 파일을 읽으면 된다.
- 필요 가중치(코드의 다운로드 로직 + HF 메타데이터 API 조회):
  - `yolox_l.onnx` — **216,746,733 bytes**, HF `yzd-v/DWPose`, 출처 https://huggingface.co/yzd-v/DWPose ,
    라이선스 **미확인**(repo 페이지 표기 확인 못 함; DWPose 원저자 idealo 코드는 Apache-2.0 계열이나 이 가중치 배포에 대한 표기는 미확인)
  - `dw-ll_ucoco_384.onnx` — **134,399,116 bytes**, 같은 repo, 라이선스 **미확인**
  - (선택) torchscript 변형 `dw-ll_ucoco_384_bs5.torchscript.pt`는 HF `hr16/DWPose-TorchScript-BatchSize5`,
    `yolox_l.torchscript.pt`는 기본값이나 repo 표기 코드상 `yzd-v/DWPose` — 용량 **미확인**(조회 안 함)
- 저장 위치: controlnet_aux가 hf_hub_download로 내려받아 `models/DWPose/` 에 둔다(폴더 현재 비어 있음 — 승인 후 첫 실행 때 채워짐).
- 소요 시간: **미측정**(실행 못 함 — 가중치 부재, 자동 다운로드 금지). onnxruntime CUDA provider 있어 실행 의존성은 OK.
- 한계: 몸 17점은 정면·측면 인간형 기준. 3/4 뷰·소품(대검·방패)으로 손목이 가려지면 신뢰도(c)가 떨어진다.
  픽셀 아트 저해상 입력은 확대해 넣어야 한다(§7 관찰).

### 3.2 경로 B — WanAnimatePreprocess(ViTPose+YOLO onnx) (설치됨, 가중치 부재)

- 근거: `custom_nodes/ComfyUI-WanAnimatePreprocess/nodes.py`(models/detection 로딩), `readme.md`(출처 URL), `/object_info`.
- 입출력(`/object_info`): `PoseDetectionVitPoseToDWPose` — IN `vitpose_model POSEMODEL`, `images IMAGE` → OUT `DWPOSES`.
  `PoseAndFaceDetection` — IN `model POSEMODEL`, `images IMAGE`, `width INT`, `height INT` → OUT `pose_data POSEDATA`,
  `face_images IMAGE`, `key_frame_body_points STRING`, `bboxes BBOX`. POSEDATA/DWPOSES는 JSON 직접 저장 노드가 없어
  (등록된 저장 노드는 POSE_KEYPOINT용 SavePoseKpsAsJsonFile뿐) **JSON 출력은 경로 A가 더 직접적**.
- 필요 가중치(readme 명시, 용량 미확인):
  - `yolov10m.onnx` — https://huggingface.co/Wan-AI/Wan2.2-Animate-14B (process_checkpoint/det/) — repo 라이선스 Apache-2.0(Wan2.2, 미확인)
  - ViTPose wholebody onnx — https://huggingface.co/Kijai/vitpose_comfy (onnx/) 또는 https://huggingface.co/JunkyByte/easy_ViTPose (onnx/wholebody) —
    파일 `vitpose_h_wholebody_model.onnx` + `vitpose_h_wholebody_data.bin`, 라이선스 **미확인**
- 저장 위치: `ComfyUI/models/detection/`(노드 tooltip 명시). 소요 시간 **미측정**.
- 한계: 2D 키포인트(전신+손+얼굴). 이 팩은 Wan 애니메이션 전처리용이라 사람 비디오 기준 — 단장 이미지도 동작하나 미검증.

### 3.3 경로 C — SCAIL-Pose NLF 3D (설치됨, 가중치 부재)

- 근거: `custom_nodes/ComfyUI-SCAIL-Pose/readme.md` + `nodes.py`, `/object_info`.
- 입출력(`/object_info`): `NLFPredictPoses` — IN `nlf_model NLF_MODEL`, `images IMAGE` → OUT `pose_results NLFPRED`, `bboxes BBOX`.
  `DrawNLFPoses`(IN poses NLFPRED, width, height → IMAGE), `SaveNLFPosesAs3D`(IN nlf_poses NLFPRED, filename_prefix, fps, cylinder_radius →
  STRING output_path — 3D 데이터 저장). **NLF_MODEL 로더 노드는 미확인**(등록 목록에서 로더로 보이는 노드를 확정하지 못했다 — 미확인으로 남긴다).
- 필요 가중치: `nlf_l_multi_0.3.2_fp16.safetensors` — **383,029,610 bytes**, HF `Kijai/WanVideo_comfy` 의 `SCAIL/` 폴더
  (readme 명시, HF 메타데이터 API로 용량 확인), 저장 위치 `ComfyUI/models/nlf`(readme 명시), 라이선스 **미확인**.
- 특징: **3D 관절(깊이 포함)** — 뷰포트에서 뼈를 3D로 끌 때 유리. 단 2D JSON 경로보다 체인이 길다(NLF + ViTPose detector 전제).
- 소요 시간 **미측정**.

## 4. 파츠 분리 경로

### 4.1 경로 A — BodySegment (comfyui-rmbg, 설치됨) — 권장 최소

- 근거: `custom_nodes/comfyui-rmbg/py/AILab_BodySegment.py`(모델 repo·파일명·클래스 목록), `/object_info`.
- 입출력(`/object_info`): IN `images IMAGE` + 12개 클래스 BOOLEAN(`Hair, Glasses, Top-clothes, Bottom-clothes, Torso-skin, Face,
  Left-arm, Right-arm, Left-leg, Right-leg, Left-foot, Right-foot`) + `mask_blur/mask_offset/invert_output/background/background_color` →
  OUT `IMAGE, MASK, MASK_IMAGE`. 클래스당 PNG·마스크를 뽑으려면 노드를 클래스 수만큼 돌리거나 MASK를 자르는 그래프가 필요하다.
- 필요 가중치: `deeplabv3p-resnet50-human.onnx` — **47,210,581 bytes**, HF https://huggingface.co/Metal3d/deeplabv3p-resnet50-human ,
  **라이선스 CC0-1.0(HF 메타데이터 API로 직접 확인)** — 상업 이용 제약 없음. 저장 위치 `models/RMBG/body_segment/`(코드).
- 소요 시간: **미측정**(가중치 부재).
- 한계(리그 부위 대응표):
  | 리그가 원하는 부위 | BodySegment 클래스 | 판정 |
  |---|---|---|
  | 머리 | Hair + Face(+Glasses) | 조합 가능(정확한 '머리' 단일 클래스는 없음) |
  | 몸 | Torso-skin + Top-clothes | 조합 가능 |
  | 상완 / 전완 | Left-arm, Right-arm (**팔 통째**) | **분리 불가** |
  | 허벅지 / 종아리 | Left-leg, Right-leg (**다리 통째**) | **분리 불가** |
  - 팔꿈치/무릎 기준 하위 분할은 앱이 마스크를 관절 좌표(§3)로 잘라내거나(좌표 기반 크롭), SAM3(§4.2) 텍스트 프롬프트로 보강해야 한다.
- 같은 팩의 `FaceSegment`(HF `1038lab/segformer_face`, 3파일, 용량 미확인 — 16 얼굴 세부 클래스)·`ClothesSegment`
  (18 클래스: Upper-clothes/Pants/Left-arm/Right-arm/Left-leg/Right-leg/Hat/Hair/Bag 등 — repo id 미확인)도 등록돼 있다.

### 4.2 경로 B — SAM3_Detect (comfyui-easy-sam3, 설치됨) — 부위 세분화 담당

- 근거: `custom_nodes/comfyui-easy-sam3/nodes.py`(models/sam3 로딩), `README.md`(출처 URL), `/object_info`.
- 입출력(`/object_info`): `SAM3_Detect` — IN `model MODEL`(로더 출력), `image IMAGE`, `threshold FLOAT`, `refine_iterations INT`,
  `individual_masks BOOLEAN`, 선택 `positive_coords STRING`/`negative_coords STRING`/`bboxes` → OUT `masks MASK`, `bboxes BOUNDING_BOX`.
  텍스트 프롬프트로 "head", "upper arm", "forearm", "thigh", "calf" 같은 **리그 부위 그대로의 분할**이 가능한 것이 이 경로의 값이다.
- 필요 가중치: `sam3.pt` — **3,450,062,241 bytes(≈3.2GB)**, HF https://huggingface.co/facebook/sam3 ,
  라이선스 **other(Meta 커스텀, gated — HF API에 'other' 표기)**. 대안 `sam3-fp16.safetensors`(HF yolain/sam3-safetensors, 용량 미확인).
  저장 위치 `models/sam3/`(코드). 소요 시간 **미측정**.
- 한계: 라이선스·용량 장벽이 가장 크다. gated여서 다운로드에 HF 계정·약관 동의가 필요하다(승인 시 확인 항목).

### 4.3 경로 C — easy humanSegmentation (ComfyUI-Easy-Use, 설치됨)

- 근거: `/object_info` + `custom_nodes/ComfyUI-Easy-Use/py/config.py`(model_url).
- 입출력(`/object_info`): IN `image IMAGE`, `method` 콤보 `[selfie_multiclass_256x256, human_parsing_lip, human_parts (deeplabv3p),
  segformer_b3_clothes, segformer_b3_fashion, face_parsing]`, `confidence FLOAT`, `crop_multi FLOAT`, `mask_components` → OUT `IMAGE, MASK, BBOX`.
- `human_parts (deeplabv3p)` 는 **§4.1과 동일한 Metal3d deeplabv3p-resnet50-human.onnx**(config.py의 model_url이 같은 파일)를
  Easy-Use 쪽 캐시에 내려받는다 — 첫 실행 시 자동 다운로드라 마찬가지로 승인 필요. 저장 위치는 config에 url만 확인했고 폴더명은 **미확인**.
- 한계: 클래스 세트가 §4.1과 같은 계열(팔·다리 통째). 단일 노드로 끝나는 편의가 장점.

### 4.4 미설치 후보 — ComfyUI-See-through (README 기반, 코드 미확인)

- 출처: https://github.com/jtydhr88/ComfyUI-See-through (MIT, README 명시). 원연구: https://github.com/shitagaki-lab/see-through
- 노드(README 표): `SeeThrough Load LayerDiff Model`, `SeeThrough Load Depth Model`, `SeeThrough Decompose`,
  `SeeThrough Save PSD`, `SeeThrough Parts To Layers`. 소켓 타입 명세는 README에 없어 **입출력 타입 미확인**.
- 실제 능력: 단일 애니 일러스트를 **의미 레이어로 분해** — 최대 ~24층(hair·face·eyes·clothes 등), 각 층은 캔버스 위치를 가진 RGBA.
  PSD는 **브라우저에서 ag-psd로 생성**해 내려받는 버튼 방식(파이썬 의존 없음). 깊이(Marigold)로 층 순서 정렬.
- 필요 모델(첫 실행 자동 다운로드, HF): `layerdifforg/seethroughv0.0.2_layerdiff3d`(SDXL 기반 LayerDiff 3D 파이프라인),
  `24yearsold/seethroughv0.0.1_marigold`(애니 특화 Marigold 깊이) — **용량 미확인**(SDXL 파이프라인 2종이라 수 GB급 추정, 추측 금지 원칙대로 미확인으로 남긴다).
- 리그 재료로서의 판정: 출력 granularity가 hair/face/eyes/clothes 계열 — **상완/전완·허벅지/종아리 분리가 아니다**.
  Live2D식 층 분해엔 맞지만 이 카드의 파츠 목록과는 목적이 다르다. 커뮤니티 보고로 이미지당 25분+(Reddit r/comfyui 스레드) — 무겁다.
  레이어 PNG 자체는 Save PSD 노드가 PNG+메타데이터로도 저장한다.

## 5. 미설치 후보 — ComfyUI-Magos-Nodes (README 기반, 코드 미확인)

- 출처: https://github.com/MagosDigitalStudio/ComfyUI-Magos-Nodes (매뉴얼: https://github.com/MagosDigitalStudio/ComfyUI-Magos-Nodes/blob/main/MANUAL.md )
- 노드(README 그대로): `Magos DWP Extractor`(비디오 배치에서 body/hand/face 키포인트 검출, NLF 3D 선택), `Magos DWP Editor`
  (전화면 인터랙티브 타임라인 편집기 — 관절을 끌어 고침), `Magos DWP Renderer`(편집된 스켈레톤을 이미지 배치로 렌더),
  `Magos Pose Retargeter`(body 클러스터 스케일·오프셋·회전, 카메라 투영 Perspective/Orthographic, 참조 프레임 프리뷰),
  `Wan Ratio & FPS`, `WanAnimate Sampler Presets`(유틸).
- 입출력(README 기술 기준, **타입 일부 미확인**): 팩 전체가 표준 타입(IMAGE, POSE_KEYPOINT, BBOX)과 WanAnimatePreprocess의
  POSEDATA를 오간다. Editor 출력 = `keyframe_data`, `pose_data`, `camera_matrices`, `ref_frame_pose`(타입 미확인).
  Renderer 출력 = `pose_images IMAGE` + `pose_keypoints POSE_KEYPOINT`(README 워크플로 명시).
- 전제: **ComfyUI-WanAnimatePreprocess 필수**(YOLO+ViTPose ONNX 검출 백엔드 + POSEDATA 타입 제공),
  NLF 3D를 쓰려면 `models/nlf/` 에 .safetensors + SCAIL-Pose 팩. 즉 검출 가중치는 §3.2와 동일 세트.
- 리그 재료로서의 판정: **검출기가 아니라 편집기**다. 설계 §12의 '리그 편집기 — 뼈 배치·계층·파츠 연결'(다음 카드)과 기능이
  정확히 겹친다. 이 팩을 쓰면 관절 드래그·리타게팅·렌더를 ComfyUI 그래프 안에서 해결할 수 있고, 앱 자체 뷰포트를 만들면
  이 팩 없이 앱이 그 역할을 맡는다 — 두 갈래 중 선택 지점. 참고로 채널 입력이 비디오 배치 중심이라 단장 이미지 워크플로와
  맞추려면 변환이 필요할 수 있다(미확인).

## 6. 실행한 것 / 실행 못 한 것

**실행한 것(다운로드 0 — 로컬 가중치만 사용)**
1. SDXL 입력 이미지 생성 — `POST /prompt` 직접 호출(CheckpointLoaderSimple hassakuXLIllustrious_v30 → KSampler 28steps,
   dpmpp_2m/karras, EmptyLatentImage 832×1216). 1차(prompt_id 7adcc0aa…): 캐릭터 2명 등장(프롬프트 결함), 2차(seed 20261213):
   **단일 전신 정면 기사 1장, 66.4s**. 저장 `docs/reference/rig-trial/input-illustration.png`.
   - API 노트: 이 버전엔 `EmptySDXLLatentImage`가 없다 — 400 `missing_node_type` 이 날고 `EmptyLatentImage`(코어)를 써야 한다.
2. 픽셀 아트 입력 준비 — `D:\Project\ToySurvival\Assets\_Project\Resources\Textures\knight.png`(2000×1090)에서
   meta의 `knight_0` rect(x=414, y=140 하단기준, 863×678)를 PIL 크롭(상단기준 y=272) + NEAREST 2배 확대 →
   `docs/reference/rig-trial/input-pixelart-knight2x.png`(1726×1356, 536KB). 원본 폴더는 읽기만.

**실행 못 한 것(전부 가중치 부재 — 자동 다운로드 금지 규칙 준수)**
- DWPreprocessor(models/DWPose 비어 있음), PoseDetectionVitPoseToDWPose(models/detection 비어 있음), NLFPredictPoses(models/nlf 없음),
  SAM3_Detect(models/sam3 비어 있음), BodySegment·FaceSegment·ClothesSegment(models/RMBG 없음), easy humanSegmentation.
- 따라서 관절 좌표 JSON·파츠 PNG **최종 산출물은 아직 미생성** — 승인 후 1회 실행으로 남는다(AC#1·#2의 '결과 파일 저장'은
  다운로드 승인 직후 완료 가능한 상태까지 준비됨: 입력 이미지 2종·워크플로 그래프·노드 입출력 명세 확정).

## 7. 입력 이미지 적합성 관찰 (포즈 노드를 못 돌린 상태의 '관찰' — 실행 검증 아님)

- **픽셀 아트 기사(863×678 원본, 2× nearest 확대)**: 단일 인물·정면 계열이라 검출 자체는 성공 가능성이 있으나,
  (1) 3/4 뷰 — 왼팔(방패 쪽)이 몸에 붙어 어깨-팔꿈치 구분이 어렵다, (2) 대검이 몸 밖으로 길게 뻗어 손목 위치가
  검 끝과 섞일 위험, (3) chibi 비율(머리 큼)은 COCO 학습 분포에서 벗어나 관절 신뢰도(c)가 낮게 나올 수 있다.
  (4) 픽셀 경계가 어두운 아웃라인이라 엣지 기반 전처리엔 오히려 유리할 수 있다. 확배율을 2×·4×로 바꿔 가며 비교해야 한다.
- **SDXL 일러스트(832×1216)**: 단일·전신·정면·팔 아래로·발까지 노출 — DWPose의 이상적인 입력 조건. 3.1 경로의
  1차 검증 입력으로 이 이미지를 쓰고, 성공한 뒤 픽셀 기사에 적용하는 순서를 권한다.
- 공통: 입력 이미지 관절 추정은 '몸 17점 초안'을 준다 — 파츠 경계(상완/전완 등)를 자동 주지 않으므로 §4와 짝을 지어 써야 한다.

## 8. 다운로드 승인 목록 (handoff 질문과 동일 표)

| # | 파일 | 용량(bytes) | 출처 URL | 라이선스 | 어디에 쓰는지 |
|---|---|---|---|---|---|
| 1 | yolox_l.onnx | 216,746,733 | https://huggingface.co/yzd-v/DWPose | 미확인(repo 표기 확인 못 함) | DWPreprocessor bbox_detector — 사람 검출(관절 좌표 경로 A) |
| 2 | dw-ll_ucoco_384.onnx | 134,399,116 | https://huggingface.co/yzd-v/DWPose | 미확인 | DWPreprocessor pose_estimator — 몸 17관절(관절 좌표 경로 A) |
| 3 | deeplabv3p-resnet50-human.onnx | 47,210,581 | https://huggingface.co/Metal3d/deeplabv3p-resnet50-human | **CC0-1.0**(HF API 확인) | BodySegment — 머리/몸/팔/다리 통째 마스크(파츠 경로 A) |
| 4 | sam3.pt | 3,450,062,241 | https://huggingface.co/facebook/sam3 | other(Meta 커스텀, **gated**) | SAM3_Detect — 상완/전완·허벅지/종아리 텍스트 분할(파츠 경로 B) |
| 5 | nlf_l_multi_0.3.2_fp16.safetensors | 383,029,610 | https://huggingface.co/Kijai/WanVideo_comfy (SCAIL/) | 미확인 | NLFPredictPoses — 3D 관절(관절 좌표 경로 C) |
| 6 | yolov10m.onnx | 미확인 | https://huggingface.co/Wan-AI/Wan2.2-Animate-14B (process_checkpoint/det/) | Apache-2.0(Wan2.2 repo, 미확인) | WanAnimatePreprocess 사람 검출(경로 B·C·Magos 전제) |
| 7 | vitpose_h_wholebody_model.onnx + vitpose_h_wholebody_data.bin | 미확인 | https://huggingface.co/Kijai/vitpose_comfy (onnx/) | 미확인 | WanAnimatePreprocess 관절 추정(경로 B·C·Magos 전제) |

- **최소 승인 세트 = #1+#2+#3 (합계 398,106,430 bytes ≈ 380MB)** — AC#1(관절 JSON)과 AC#2(파츠 PNG, 팔·다리 통째 단계)를 커버.
- **상완/전완·허벅지/종아리까지 자동 분할하려면 #4(SAM3, 3.2GB, gated)** — 라이선스 검토 필요.
- #5~#7은 3D 관절·Wan 계열 확장용 — 이 카드 범위 밖이면 보류 가능.

## 9. 결론

- AC#1(관절 좌표): 경로 확정 — `DWPreprocessor → SavePoseKpsAsJsonFile`(§3.1). 미확정 없음. 결과 파일은 승인 후 첫 실행 때 생성.
- AC#2(파츠 분리): 경로 확정 — 1단계 `BodySegment`(§4.1, CC0)로 머리/몸/팔/다리 통째 마스크, 2단계 `SAM3_Detect`(§4.2)
  또는 관절 좌표 기반 마스크 절단으로 상완/전완·허벅지/종아리. 팔·다리 하위 분할은 어느 설치 노드도 단독으로 못 한다(§4.1 한계표).
- AC#3(문서): 본 문서. Magos-Nodes·See-through 실제 능력은 README 근거로 확정하고 코드 미확인 항목은 '미확인'으로 표기했다(§4.4·§5).
- 다음 카드('리그 편집기') 분기점: (가) 앱이 뷰포트 편집기를 직접 만들기 — POSE_KEYPOINT JSON이 입출력 표준이라 쉽고,
  (나) ComfyUI-Magos-Nodes 도입 — 편집·리타게팅·렌더를 그래프로 위임. 팩 전제(WanAnimatePreprocess+models/detection)와
  비디오 배치 중심 입력(미확인)을 고려한 선택 필요.

## 산출물

- `docs/reference/rig-trial/input-illustration.png` — SDXL(hassaku) 생성 단일 전신 정면 기사(66.4s 실측)
- `docs/reference/rig-trial/input-pixelart-knight2x.png` — ToySurvival knight.png의 knight_0 크롭 2배(원본 읽기만)
- 원문 로그: 이 문서 §6. 승인 후 실행 결과는 이 카드 후속(resume)으로 보충 예정.
