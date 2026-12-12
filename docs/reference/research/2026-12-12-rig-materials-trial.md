# 조사·실증 — 리그 재료: 관절 좌표·파츠 분리 (2026-12-12, 2차 갱신: 가중치 승인·실행 완료)

> 조사 방법: 로컬 ComfyUI(127.0.0.1:8188, v0.24.0)의 `GET /object_info`(등록 1,837 노드)와 `custom_nodes`
> 소스를 직접 읽어 입출력을 확정했다. 미설치 후보 2종(ComfyUI-Magos-Nodes, ComfyUI-See-through)은 GitHub
> README 근거만 있다(코드 없음 — 소켓 타입 일부 '미확인'). 가중치 용량·라이선스는 HuggingFace 메타데이터
> API 조회(다운로드 아님). **1차 문서(17:20)에서 다운로드 승인을 받아 오케스트레이터가 최소 세트 3개를
> 내려받았고(사용자 "승인." 2026-12-12), 본 문서는 실행 결과까지 담은 2차 판이다.** 1차 문서의 오류 2건을
> §3.1·§4.1에서 정정했다(탐색 경로, 검출기 전제). 원문은 에이전트 보고 그대로. 보존 사유: 사용자 지시.
> 카드: '리그 재료 실증 — 관절 좌표·파츠 분리'(마일스톤 '캐릭터 리그와 키프레임 애니메이션').

## 1. 한눈 요약 (실행 후 확정)

- **관절 좌표(JSON)**: 확정·실행됨. `DWPreprocessor`(controlnet_aux) → `SavePoseKpsAsJsonFile`.
  단 **사람 검출기(yolox_l)는 스타일화 캐릭터를 사람으로 못 알아본다** — `bbox_detector: "None"` +
  캐릭터를 꽉 채운 `ImageCrop` 우회가 필수(§3.1 실측). 일러스트 18/18 관절(c=1.000), 픽셀 기사 11/18(다리·목·왼어깨 누락).
- **파츠 분리**: 확정·실행됨. `BodySegment`(comfyui-rmbg) — 일러스트 몸통 마스크는 양호(122,899px, 하의 클래스가
  갑옷 다리까지 커버)하나 **갑옷 팔·다리는 Left/Right-arm·leg 클래스가 거의 못 잡는다**(사진 학습 deeplab의 한계).
  상완/전완·허벅지/종아리는 관절 좌표 절단 시도(§6.3) — 마스크가 희박하면 절단도 무너진다.
- **검출기 실패 증거**: `rig-trial/smoke-evidence-detector-fail-*.json` — 검출기 실행 시 `"people": []`(빈 배열).
- **시간 실측**: 포즈 1장 2.0~4.2s, 파츠 7그룹 2.1~4.0s(전부 CPU — 이 설치의 onnxruntime엔 CUDA·DirectML
  공급자가 없고 OpenVINO·CPU만 있다. OpenVINO 세션 생성 실패 경고 후 CPU로 돌며 무해·충분히 빠르다).
- **미해결**: SAM3(부위 세분화 자동화)은 라이선스·gated로 미승인 — 관절 좌표 절단으로 대체 중(§6.3 한계).

## 2. 환경·가중치 상태 (갱신)

- 가중치 3개 **다운로드 완료**(사용자 승인 2026-12-12, 오케스트레이터 다운로드 — 용량 바이트 일치 확인):
  - `custom_nodes/comfyui_controlnet_aux/ckpts/yzd-v/DWPose/yolox_l.onnx` — 216,746,733B
  - `custom_nodes/comfyui_controlnet_aux/ckpts/yzd-v/DWPose/dw-ll_ucoco_384.onnx` — 134,399,116B
  - `models/RMBG/body_segment/deeplabv3p-resnet50-human.onnx` — 47,210,581B
- **정정(1차 문서 오류)**: controlnet_aux의 가중치 탐색 경로는 `models/DWPose`가 아니라
  `custom_nodes/comfyui_controlnet_aux/ckpts/<repo_id>/`다(`custom_hf_download`의 local_dir 규칙).
  연기 테스트 로그 근거: `model_path is …\custom_nodes\comfyui_controlnet_aux\ckpts\yzd-v\DWPose\yolox_l.onnx`.
- 라이선스 해소: **yzd-v/DWPose 저장소 = apache-2.0**(HF API 기준 — 1차 문서에서 '미확인'이던 것 확정).
  deeplabv3p-resnet50-human = CC0-1.0. SAM3(facebook/sam3)은 other(Meta 커스텀·gated) — **미승인·미다운로드**.
- 이 설치의 onnxruntime 공급자: **OpenVINO·CPU만 있음**(CUDA·DirectML 없음). 포즈 노드 시작 시
  OpenVINO 생성 실패 경고가 뜨고 CPU로 실행 — 무해, 1장 2~4s로 실용 속도.
- 추가 자동 다운로드 0건(연기 테스트 로그 확인). ComfyUI 재기동 없이 큐(104~106 + 본 실행)로 진행.

## 3. 관절 좌표(JSON) 경로

### 3.1 경로 A — DWPreprocessor + SavePoseKpsAsJsonFile (확정·실행됨)

- 근거: `custom_nodes/comfyui_controlnet_aux/node_wrappers/dwpose.py`, `node_wrappers/pose_keypoint_postprocess.py`,
  `/object_info`. 등록 노드명은 **DWPreprocessor**("DWPose Estimator" 아님).
- 입출력(`/object_info`): IN `image IMAGE`, `detect_hand/body/face`, `resolution INT`,
  `bbox_detector [None, yolox_l.torchscript.pt, yolox_l.onnx, yolo_nas_l_fp16.onnx, yolo_nas_m_fp16.onnx, yolo_nas_s_fp16.onnx]`,
  `pose_estimator [dw-ll_ucoco_384_bs5.torchscript.pt, dw-ll_ucoco_384.onnx, dw-ll_ucoco.onnx]` → OUT `IMAGE, POSE_KEYPOINT`.
- JSON 형식(코드 주석): OpenPose 스타일 — `people[].pose_keypoints_2d [x,y,c]×17`(몸) + face 68 + hands 21×2 + 캔버스 크기.
  `SavePoseKpsAsJsonFile`(같은 팩): IN `pose_kps POSE_KEYPOINT`, `filename_prefix STRING` → `output/` 에 JSON 저장.
- **필수 우회 1 — 검출기를 쓰면 스타일화 캐릭터에서 실패**. 연기 테스트 실측(오케스트레이터):
  | 입력 | 사람 최고점수 | 최고 클래스 |
  |---|---|---|
  | 일러스트 기사(832×1216) | **0.013** | 연(kite, cls 33) 0.804 |
  | 픽셀 기사 2배 | **0.001** | — |
  | 대조군 사진(input/DancerInWhite.png) | **0.943** | 사람(정상) |
  해상도 512·1024, 잘라내기 무관 모두 0건 — 증거 JSON `rig-trial/smoke-evidence-detector-fail-illu.json`
  (`{"people": [], ...}`). **1차 문서가 '권장 최소'라 한 검출기 경로는 실전에서 못 쓴다.**
- **필수 우회 2 — `bbox_detector: "None"` + 캐릭터를 꽉 채운 `ImageCrop`**. 이 조합에서 포즈 추정기가 관절을 낸다.
- **필수 지정 — `pose_estimator: "dw-ll_ucoco_384.onnx"`**. 노드 기본값은 `dw-ll_ucoco_384_bs5.torchscript.pt`
  (받지 않은 파일)이라 지정하지 않으면 실패한다.
- 저장 위치(다운로드): `custom_nodes/comfyui_controlnet_aux/ckpts/yzd-v/DWPose/`(위 2. 정정 참조).
- 소요 시간 실측: 1장 2.0~4.2s(CPU).
- 산출: `rig-trial/kps-illustration.json`(5,275B), `rig-trial/kps-pixel-knight.json`(4,538B) — 겹침 그림과 품질 판정은 §6.1.

### 3.2 경로 B — WanAnimatePreprocess(ViTPose+YOLO onnx) — 미실행(가중치 미승인)

- 내용 변동 없음: `models/detection/` 에 yolov10m.onnx(Wan-AI/Wan2.2-Animate-14B) + ViTPose wholebody onnx
  (Kijai/vitpose_comfy 또는 JunkyByte/easy_ViTPose) 필요 — 미확인 항목은 1차 판과 동일하게 미확인.

### 3.3 경로 C — SCAIL-Pose NLF 3D — 미실행(가중치 미승인)

- 내용 변동 없음: `models/nlf` 가중치(nlf_l_multi_0.3.2_fp16.safetensors, 383,029,610B) 미승인. NLF_MODEL 로더 노드명 미확인.

## 4. 파츠 분리 경로

### 4.1 경로 A — BodySegment (확정·실행됨)

- 근거: `custom_nodes/comfyui-rmbg/py/AILab_BodySegment.py`, `/object_info`. 입출력(등록값):
  IN `images IMAGE` + 12클래스 BOOLEAN(`Hair, Glasses, Top-clothes, Bottom-clothes, Torso-skin, Face,
  Left-arm, Right-arm, Left-leg, Right-leg, Left-foot, Right-foot`) + `mask_blur/mask_offset/invert_output/background/background_color`
  → OUT `IMAGE, MASK, MASK_IMAGE`. 처리 해상도 512 고정(노드 tooltip).
- **정정(1차 문서의 암시 전제)**: '부위별 PNG가 노드 하나로 나온다'는 식의 기대와 달리, 한 노드는 켠 클래스의
  **합집합 마스크 1장**을 낸다 — 부위별 파일은 클래스별로 노드를 여러 개 돌려야 한다(본 실행: 그룹 7종).
- **품질 실측(마스크 픽셀 수, alpha≥128)**:
  | 파츠 | 일러스트(440×1160 크롭) | 픽셀 기사(1126×1326 크롭) |
  |---|---|---|
  | head(Hair+Face) | **54px — 사실상 빈값**(투구가 얼굴·머리를 가림) | 2,063px(얼굴 부분) |
  | body(Torso-skin+Top+Bottom-clothes) | **122,899px 양호 — 하의 클래스가 갑옷 다리까지 커버** | 9,085px 파편 |
  | l_arm / r_arm | 1,272 / 240px 파편 — **갑옷 팔을 못 잡음** | 27 / 3,339px(오른팔은 덩어리로 성공) |
  | l_leg / r_leg | 3,645 / 157px 파편 | **0px — 빈값** |
  | feet | 24,693px(장화) | 461px |
  - 해석: deeplabv3p-resnet50-human은 **사진 인간 학습 모델**이라 갑옷·픽셀아트 도메인에서 팔·다리 클래스가 붕괴한다.
    다리가 필요하면 별도 Left/Right-leg 클래스가 아니라 body 그룹 마스크(하의 클래스가 다리를 포함)를 관절 좌표로
    잘라내는 쪽이 현실적(§6.3).
- 마스크 미리보기 시트(14장 전체): 작업 중 확인 — 일러스트 body는 몸통+양다리 실루엣 1덩어리, arms/legs는 파편.
- 소요 시간 실측: 7노드 1회 2.1s(일러스트)·4.0s(픽셀).
- 산출: `rig-trial/parts/parts_{illu|pixel}_{head|body|l_arm|r_arm|l_leg|r_leg|feet}.png`(14장, RGBA — 알파=마스크).

### 4.2 경로 B — SAM3_Detect (설치됨, 가중치 미승인) — 미실행

- 상완/전완·허벅지/종아리를 텍스트 프롬프트로 직접 분할할 수 있는 유일한 설치 노드. `models/sam3/sam3.pt`
  3,450,062,241B, 라이선스 other(Meta·gated) — **이번 승인 범위에서 제외됨(사용자에게 다시 묻는 항목)**.

### 4.3 경로 C — easy humanSegmentation (설치됨) — 미실행(첫 실행 시 자동 다운로드라 금지 상태)

- `human_parts (deeplabv3p)` 메서드는 §4.1과 동일한 Metal3d onnx를 Easy-Use 쪽 캐시에 내려받는다 — 승인된 파일과
  같은 모델이지만 **다운로드 경로가 노드 자동 다운로드라** 실행하면 새 파일을 받는다. 이 카드에서는 실행하지 않았다.

### 4.4 미설치 후보 — ComfyUI-See-through (README 기반, 코드 미확인 — 1차 판 유지)

- 출처: https://github.com/jtydhr88/ComfyUI-See-through (MIT). 노드: `SeeThrough Load LayerDiff Model`,
  `Load Depth Model`, `Decompose`, `Save PSD`, `Parts To Layers` — 소켓 타입 **미확인**.
- 능력: 단일 애니 일러스트 → 의미 레이어(최대 ~24층, hair/face/eyes/clothes) RGBA + 브라우저(ag-psd) PSD 내보내기.
  모델 2종(HF layerdifforg/seethroughv0.0.2_layerdiff3d, 24yearsold/seethroughv0.0.1_marigold, 용량 미확인) 자동 다운로드.
- 리그 파츠로서의 판정 유지: granularity가 hair/face/eyes/clothes 계열 — **상완/전완 분해가 아니다**. 이미지당 25분+
  커뮤니티 보고(Reddit r/comfyui). 채택 시 별도 승인 필요.

## 5. 미설치 후보 — ComfyUI-Magos-Nodes (README 기반, 코드 미확인 — 1차 판 유지)

- 출처: https://github.com/MagosDigitalStudio/ComfyUI-Magos-Nodes (+ MANUAL.md).
- 노드: `Magos DWP Extractor`(비디오 배치 검출, NLF 3D 선택), `Magos DWP Editor`(전화면 타임라인 편집),
  `Magos DWP Renderer`(스켈레톤 → pose_images IMAGE + pose_keypoints POSE_KEYPOINT), `Magos Pose Retargeter`
  (클러스터 스케일·오프셋·회전, Perspective/Orthographic), 유틸 2종.
- 전제: ComfyUI-WanAnimatePreprocess 필수(ONNX 검출 백엔드 + POSEDATA 타입), NLF는 models/nlf + SCAIL-Pose.
- 판정 유지: **검출기가 아니라 편집기** — 설계 §12의 '리그 편집기' 카드와 기능이 겹친다. 앱 자체 뷰포트 vs 팩 도입은
  다음 카드의 분기점. 비디오 배치 중심 입력이라 단장 워크플로 정합성은 미확인.

## 6. 실행한 것 / 실행한 결과

### 6.0 실행 목록 (추가 다운로드 0건 — 승인된 3개 가중치만 사용)

1. **연기 테스트(오케스트레이터, 큐 104~106)**: 검출기 실패 실측(§3.1 표) + 우회 경로 발견.
   결과물은 `ComfyUI/output/rigsmoke/`(nb_crop1024 JSON 5,275B·렌더 PNG 등). 증거 JSON 2건을
   `rig-trial/smoke-evidence-detector-fail-{illu,pixel}.json` 로 복사해 보존.
2. **관절 추정 본 실행(본 워커)** — LoadImage → ImageCrop → DWPreprocessor(bbox None, pose dw-ll_ucoco_384.onnx,
   res 1024) → SaveImage + SavePoseKpsAsJsonFile:
   - 일러스트(크롭 x200 y40 w440 h1160 — 연기 테스트와 동일): **2.1s**, JSON 5,275B, 몸 17점 전부 c=1.000.
   - 픽셀 기사 변형 실험(아래 표) — 최고 변형 pixelB: **2.0s**, 11/18.
3. **파츠 분리 본 실행** — BodySegment 그룹 7종×2 입력: 2.1s·4.0s, PNG 14장.
4. **겹침 그림·절단·시트 스크립트**(로컬 PIL — ComfyUI 밖 임시 폴더에서 python_embeded -I 실행):
   겹침 2장, 마스크 시트, 절단 PNG 6장.

### 6.1 관절 품질 — 겹침 그림 판정 (원본 위 뼈대 덧그림: `rig-trial/overlay-illu.png`, `overlay-pixel.png`)

**일러스트(18/18, 전부 c=1.000) — 초안으로 쓸 만함. 사람 보정 포인트:**
- 맞는 것: 양어깨(견갑 장갑 위)·양팔꿈치(쿠터)·양손목(장갑 팔목)·양무릎(니캡)·양발목(부츠) — 관절 위치가 실제
  관절과 일치. 코·눈·귀는 투구 바이저/측면에 찍혔다(얼굴이 없어 근접 추정).
- 어긋난 것: **양고반(Rhip 129/Lhip 254, 크롭 440px 캔버스)이 실제 골반 관절보다 위·안쪽**(파울드 상단/허리선) —
  뼈대로 쓰면 다리 길이가 길어진다. 목(neck)이 칼라에 약간 낮게. 팔꿈치는 장갑 경계에 걸쳐 1~2픽셀 낮음.
- **연기 보고의 '다리 X자 교차·골반 한 점 뭉침' 재판정**: JSON 좌표는 골반 좌우 분리(125px 차이)·다리 평행.
  X자·뭉침은 DWPose 렌더 이미지(`output/rigsmoke/nb_crop1024_00002_.png`)의 토폴로지 선(목→양고반 대각선이
  흉부에서 교차)이 만드는 시각 인상으로 판명 — 겹침 그림으로 확인됨. **데이터는 교차하지 않는다.**

**픽셀 기사(11/18) — 상체 초안만 가능:**
- 맞는 것(대략): 머리 그룹(눈·귀 얼굴 위), 오른어깨, 오른손목(검 손잡이), 양고반(파울드 좌우 — 다리 누락 대비 유일한 하반신 정보).
- 어긋난 것: 오른팔꿈치가 손(그립) 쪽에 찍힘(실제 팔꿈치보다 낮음). **왼팔꿈치가 방패 면 위에 오검출**(방패가 팔을 가림).
- 누락(c=0): 목·왼어깨·왼손목·양무릎·양발목 — 치비 비율(짧고 두꺼운 다리)·검은 외곽선·장화 병합이 원인으로 추정.
- **변형 실험표(모두 bbox_detector None·pose onnx 지정)**:
  | 변형 | 크롭 | 배경 | res | 몸+얼굴 관절 |
  |---|---|---|---|---|
  | pixel(전체 크롭) | 0,0,1726,1356 | 검정 | 1024 | 7/18 |
  | **pixelB(몸통 크롭) — 최고** | 600,30,1126,1326 | 검정 | 1024 | **11/18** |
  | pixelC = pixelB @512 | 동일 | 검정 | 512 | 11/18 |
  | pixelD = GaussianBlur2 | 동일 | 검정 | 1024 | 10/18 |
  | pixelE = 흰 배경 | 동일 | **흰색** | 1024 | **0/18 — 전멸** |
  | pixelF = 더 타이트(방패 절단) | 700,60,900,1290 | 검정 | 1024 | 0/18 — 전멸 |
  | pixelG = Blur1+흰 배경 | 동일 | 흰색 | 1024 | 4/18 |
  - 교훈: ① 검은 배경 유지가 중요(흰 배경은 전멸) ② 크롭에 방패·깃털 남기기 — 타이트하게 자르면 오히려 전멸
    ③ 스무딩은 악화 ④ 원본 2× nearest 확대 그대로가 최선.

### 6.2 파츠 품질 — §4.1 실측표 + 마스크 시트(작업 중 14장 전수 확인)

- 일러스트: body(몸통+다리 통째, 122,899px)·feet(장화)만 쓸 만하다. head는 투구에 가려 빈값,
  arm/leg 클래스는 갑옷을 못 잡아 파편. **픽셀: r_arm(3,339px 덩어리)·head(얼굴 2,063px)만 의미 있고 다리 0px.**
- 부위 PNG 14장 전부 `rig-trial/parts/`(알파=마스크, 타이트 크롭, 합계 1.2MB).

### 6.3 상완/전완·허벅지/종아리 절단(관절 좌표 기준) — 시도 결과

- 방법: 팔꿈치(다리는 무릎) 위치에서 어깨→손목 축의 수직 반평면으로 마스크 픽셀을 둘로 나눔(로컬 PIL 스크립트).
- 결과(`rig-trial/split/`):
  | 대상 | 절단 결과 | 판정 |
  |---|---|---|
  | 일러스트 왼팔 | upper 479px / fore 793px | 양쪽 생김 — 파편 수준 |
  | 일러스트 오른팔 | upper 240px / fore 빈값 | 마스크 부재로 무너짐 |
  | 일러스트 왼다리 | upper 622px / fore 3,023px | 양쪽 생김(종아리 파편 우세) |
  | 일러스트 오른다리 | upper 빈값 / fore 157px | 무너짐 |
  | 픽셀 오른팔 | upper 빈값 / fore 3,339px 전부 | 팔꿈치 오검출(손 위치)로 한쪽에 몰림 |
  | 픽셀 왼팔·양다리 | 실행 불가 | Lsho·무릎 좌표 자체가 누락 |
- 결론: 절단 알고리즘은 단순·확정됐지만 **상위 마스크 품질과 관절 정확도가 안 좋으면 결과도 무너진다**.
  실전 경로: (가) A-포즈 입력(카드 Note 17:39 보강 — '리깅 기본 자세' 카드 결과물)으로 관절 신뢰도를 올리고
  (나) body 그룹 마스크(다리 포함)를 골반·무릎 좌표로 절단하며 (다) 방패 뒤 관절은 '다시 그리기' 인페인트로
  노출시킨 뒤 다시 검출 — 이 순서가 다음 카드들로 이어질 현실적 개선안.

## 7. 입력 이미지 적합성 관찰 (실행 검증으로 갱신)

- **일러스트(832×1216, 단일 전신 정면)**: 우회 경로에서 18/18 — 이 도메인에선 실용적. 파츠는 몸통·장화만 성공
  (갑옷 팔·다리는 deeplab이 못 잡음).
- **픽셀 기사(2× nearest)**: 관절은 몸통 크롭으로 11/18까지 갔다 — **추정 자체가 불가능한 건 아니지만 다리·
  방패 뒤 팔은 사람 보정 필수**. 파츠는 다리 0px로 사실상 실패.
- 공통 결론: 관절 좌표는 '사람이 고치는 초안' 단계까지는 로컬 경로가 가능. 파츠는 도메인 갭(갑옷·픽셀)이 커서
  현재로선 **일러스트+채도 높은 노출 옷**에서만 잘린다. A-포즈·인페인트 보강이 다음 단계 전제.

## 8. 다운로드 승인 목록 (최종 상태)

| # | 파일 | 용량(bytes) | 출처 | 라이선스 | 상태 |
|---|---|---|---|---|---|
| 1 | yolox_l.onnx | 216,746,733 | https://huggingface.co/yzd-v/DWPose | **apache-2.0**(HF API 확인) | **다운로드 완료** → `ckpts/yzd-v/DWPose/` |
| 2 | dw-ll_ucoco_384.onnx | 134,399,116 | 동일 repo | **apache-2.0** | **다운로드 완료** |
| 3 | deeplabv3p-resnet50-human.onnx | 47,210,581 | https://huggingface.co/Metal3d/deeplabv3p-resnet50-human | CC0-1.0 | **다운로드 완료** → `models/RMBG/body_segment/` |
| 4 | sam3.pt | 3,450,062,241 | https://huggingface.co/facebook/sam3 | other(Meta·gated) | **미승인·미다운로드** — 부위 세분화 자동화 필요 시 재질의 |
| 5 | nlf_l_multi_0.3.2_fp16.safetensors | 383,029,610 | https://huggingface.co/Kijai/WanVideo_comfy (SCAIL/) | 미확인 | 미승인 |
| 6 | yolov10m.onnx | 미확인 | https://huggingface.co/Wan-AI/Wan2.2-Animate-14B | Apache-2.0(repo, 미확인) | 미승인 |
| 7 | vitpose_h_wholebody_model.onnx + _data.bin | 미확인 | https://huggingface.co/Kijai/vitpose_comfy (onnx/) | 미확인 | 미승인 |

## 9. AC 정리

- **AC#1 (관절 JSON)**: 달성 — `rig-trial/kps-illustration.json`(18/18)·`rig-trial/kps-pixel-knight.json`(11/18,
  pixelB 변형) + 겹침 그림 2장. 경로: DWPreprocessor(bbox None) + ImageCrop + SavePoseKpsAsJsonFile.
- **AC#2 (파츠 PNG)**: 달성(한계 명시) — `rig-trial/parts/` 14장(부위군별). 상완/전완·허벅지/종아리는 관절 절단
  시도(`rig-trial/split/` 6장) — 마스크·관절 품질 의존이 확인됐고 A-포즈·body-마스크 절단이 후속 개선안.
- **AC#3 (문서)**: 본 문서 — 노드·모델·용량·라이선스·소요 시간·한계 + 1차 문서 오류 2건 정정(§2, §3.1).
  Magos-Nodes·See-through는 README 근거로 확정(코드 미확인 항목 '미확인' 유지, §4.4·§5).

## 산출물 (docs/reference/rig-trial/, 합계 약 3.3MB)

- `input-illustration.png` — SDXL(hassaku) 생성 단일 전신 정면 기사(66.4s)
- `input-pixelart-knight2x.png` — ToySurvival knight.png knight_0 크롭 2배(원본 읽기만)
- `kps-illustration.json` / `kps-pixel-knight.json` — 관절 좌표(AC#1)
- `overlay-illu.png` / `overlay-pixel.png` — 원본 위 뼈대 겹침(AC#1 판정 근거)
- `parts/` — 부위군 PNG 14장(AC#2) / `split/` — 관절 절단 PNG 6장
- `smoke-evidence-detector-fail-illu.json` / `-pixel.json` — 검출기 실패 증거(`people: []`)
- 연기 테스트 원본(오케스트레이터)은 `ComfyUI/output/rigsmoke/`, 본 실행 원본은 `ComfyUI/output/rigtrial/`
