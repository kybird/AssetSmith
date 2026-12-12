# 조사·실증 — 리깅 기본 자세(A-포즈) 프롬프트 생성 (2026-12-12)

> 방법: 로컬 Illustrious 체크포인트(`hassakuXLIllustrious_v30`)를 ComfyUI API(`POST /prompt` →
> `GET /history/{prompt_id}`)로 직접 호출해 A-포즈 후보를 시드 8개로 생성, 육안 판정 후 선정.
> 새 가중치·노드·LoRA 없음(프롬프트-only). 선행 문서: `2026-12-12-rig-materials-trial.md`
> (API 노트·입력 생성 방법 재사용). 설계 근거: `docs/plans/2026-12-12_character-studio-design.md` §14.2
> '리깅 입력은 A-포즈'. 카드: '리깅 기본 자세 — A-포즈 생성(정자세·단색 배경)'.
> 원문은 에이전트 보고 그대로. 보존 사유: 사용자 지시(2026-12-12).

## 1. 한눈 요약

- **시드 8개 → 적합 3 + 부분 적합 1 + 부적합 4(수율 37.5%)**. 생성 총 107s(첫 장 54.4s — 체크포인트 로드,
  이후 8.0~8.1s/장 캐시). 스크립트 로그 마지막 줄: `ALL DONE`.
- **최다 결함은 '양손 합장' 계열(4/8)** — 음수 프롬프트에 `hands together, clasped hands, praying, hands in
  front of chest, hunched, crouching` 계열이 빠져 있었던 것이 원인. 규격 v2에 반영(§3.3).
- 'A-pose' 프롬프트 한 세트로 **T-pose로 새는 경우는 0건** — `arms raised, arms horizontal` 금지어와
  `upper arms angled outward 40 degrees` 문구의 조합이 A-포즈를 안정적으로 끌었다.
- AC#3용 ControlNet 뼈대 조건 워크플로는 **JSON 준비만** 하고 실행하지 않았다(`models/controlnet` 비어 있음 —
  가중치 승인 후 비교 예정, §7).
- charsheet 계열 LoRA는 `models/loras` 에 없음(실재: gemma·ltx 2종·pixel-art-xl·pixel_4walk — 확인 2026-12-12) —
  지시서의 '있으면 함께' 조건 불성립으로 프롬프트-only 진행.

## 2. 실행 환경·API 노트 (선행 문서에서 재사용 + 신규 실측)

- 워크플로: `CheckpointLoaderSimple(hassakuXLIllustrious_v30)` → CLIPTextEncode×2 → **`EmptyLatentImage`**
  (832×1216 — 이 설치에 `EmptySDXLLatentImage`는 없다. 2026-12-12-rig-materials-trial.md §6.0 API 노트와 동일)
  → KSampler(seed별, steps 28, cfg 6.0, dpmpp_2m/karras, denoise 1.0) → VAEDecode → SaveImage.
- 소요 시간: 첫 시드 54.4s(체크포인트 로드 포함), 이후 시드당 **8.0~8.1s**(모델 캐시). 총 107s.
  근거: 생성 스크립트 로그(임시 폴더) — 마지막 줄 `ALL DONE`, 각 줄 예시 `SEED 20261213 DONE 54.4s` ·
  `SEED 20261220 DONE 8.0s`.
- 2인 결함: 이번 8장에서 **0건** — 선행 문서의 'solo, only one character' 문구와 부정어
  `multiple boys, 2boys, duo` 가 유효했다.
- 결과 원본은 `ComfyUI/output/rigpose/`(실행 부산물 — 설치 폴더 쓰기 예외 범위), 선정본만 `docs/reference/rig-trial/apose/` 로 복사.

## 3. 프롬프트 규격

### 3.1 양수(권장 문구) — 이번 실행에서 8장 전부 전신·정면·단색 배경이 나온 세트

```
game character illustration, solo, 1boy, only one character, knight in silver armor with red plume helmet,
A-pose, standing straight, front view, full body, head to toe, arms slightly away from body,
upper arms angled outward 40 degrees, forearms relaxed, hands open, empty hands, legs apart,
feet shoulder-width apart, symmetrical stance, no weapons, simple flat beige background,
clean lineart, anime illustration, whole body visible, feet on ground
```

- 캐릭터 절(`knight in silver armor with red plume helmet`)은 기존 마스터 이미지
  (`rig-trial/input-illustration.png`, seed 20261213)와 동일하게 유지 — 리깅 대상 일관성 목적.
- 핵심 자세 문구: `A-pose, standing straight, front view` + `arms slightly away from body,
  upper arms angled outward 40 degrees` + `legs apart, feet shoulder-width apart, symmetrical stance`.
- 배경 문구: `simple flat beige background` — 단색이면 색은 자유(누끼 단계에서 제거).

### 3.2 음수 v1(이번 실행에 쓴 것)

```
worst quality, low quality, jpeg artifacts, watermark, text, signature, cropped, out of frame,
multiple views, extra limbs, extra arms, multiple boys, 2boys, duo, chibi, close-up, portrait,
upper body only, arms down, arms touching body, crossed arms, hands on hips, hands in pockets,
T-pose, arms raised, arms horizontal, weapon, sword, shield, staff, cape covering arms, sitting, kneeling, leaning
```

- 소품 처리: 금지어로 `weapon, sword, shield` 를 빼 팔다리를 가리는 소품 원천 차단(리깅 기본 자세는 무소품이 정석 —
  소품이 필요한 캐릭터는 '파츠 세트' 카드에서 별도 합성).
- `T-pose, arms raised, arms horizontal` 를 넣어 T-pose 누수를 막았다 — 이번 8장에서 T-pose 0건.

### 3.3 음수 v2(이번 시행착오로 확정 — 다음 실행부터 쓸 것)

v1에 아래를 **추가**한다. 이번 8장 중 4장이 이 결함 계열로 탈락했다:

```
hands together, clasped hands, praying, hands in front of chest, hunched, crouching, shrug
```

- 결함 근거: 시드 20261215·20261216·20261220 = 양손 가슴 앞 합장, 20261217 = 상체 숙임+양손 무릎 사이 맞댐,
  20261219 = 전완 수평 굽은 셰러그(부분 적합). `hands on hips` 만 있었고 '앞으로 모으는 손'이 빠졌던 것이 구멍.

## 4. 적합성 판정 기준 (접촉 인쇄물 판정에 쓴 축)

| 축 | 적합 | 부적합 |
|---|---|---|
| 팔-몸통 겹침 | 상완이 몸통 실루엣에서 떨어져 있고 겨드랑이 간격이 보인다 | 팔이 몸통에 붙거나 안쪽으로 굽어 흉부와 겹친다 |
| 손-허벅지 접촉 | 손이 허벅지·골반 옆 공간에 떠 있다 | 손이 허벅지에 닿거나 합장으로 몸 앞에 뭉친다 |
| 다리 사이 | 발목~무릎 사이에 배경이 보이는 간격 | 다리가 붙거나 크라우치로 무릎이 안으로 꺾인다 |
| 소품 | 없음(또는 팔다리 밖) | 검·방패 등이 팔다리를 가린다 |
| 자세 분류 | A-포즈(팔 30~45도 하강) | T-포즈(수평)·변형(셰러그 등) — 분류해서 기록 |

- 리깅 목적 판정은 '관절이 겹치지 않는가'가 핵심 — 파츠 분리·뼈 배치 초안(DWPreprocessor bbox None)이
  이 이미지에서 바로 돌아갈 수 있어야 한다(선행 문서 §3.1 우회 경로 전제).

## 5. 시드별 결과 (8시드, 육안 판정 — 판정 근거 이미지는 접촉 인쇄물)

| 시드 | 판정 | 관찰 |
|---|---|---|
| 20261213 | **적합 — 표준 A-포즈** | 팔 30~40도 벌림, 열린 손, 다리 어깨너비, 소품 없음, 깃털 뒤로 |
| 20261214 | **적합 — 표준 A-포즈** | 팔 30~35도, 열린 손, 다리 분리 양호 |
| 20261215 | 부적합 — 합장 | 양손 가슴 앞 합장, 팔 몸쪽으로 굽음 |
| 20261216 | 부적합 — 합장+웅크림 | 합장, 굽은 무릎 넓은 크라우치 |
| 20261217 | 부적합 — 구부정 | 상체 숙임, 양손 무릎 사이 맞댐 |
| 20261218 | **적합 — A-포즈(주먹)** | 팔 40~45도, 주먹 클린치(열린 손은 아니지만 리깅 가능), 다리 분리 양호 |
| 20261219 | 부분 적합 — 셰러그 변형 | 팔은 벌어졌으나 전완 수평 굽음, 머리 3/4 — 표준 A-포즈 아님 |
| 20261220 | 부적합 — 합장+웅크림 | 양손 가슴 앞 맞댐, 머리 기울어짐 |

- 수율 3/8(부분 포함 4/8). 실패 4장이 전부 '손 앞 모음' 계열 — §3.3 음수 v2로 다음 실행 수율이 올라갈 것으로
  예측(미검증 — 다음 카드에서 재측정).
- 시드 20261213(마스터 이미지와 동일 시드)이 최고 품질 — 캐릭터 일관성이 필요하면 같은 시드 재사용이 유효.

## 6. 결과물 (`docs/reference/rig-trial/apose/`, 합계 3.1MB — 5MB 이내)

- `apose-ok-20261213.png` / `apose-ok-20261214.png` / `apose-ok-20261218.png` — 적합 3장(AC#1, 832×1216 원해상도)
- `apose-partial-20261219.png` — 부분 적합 참고(640px로 축소)
- `contact-sheet.jpg` — 8시드 전부 + 판정 라벨(접촉 인쇄물, AC#1 확인 근거)
- `apose-controlnet-workflow.json` — AC#3 워크플로(§7, 미실행)

## 7. ControlNet 뼈대 그림 조건 경로 — 워크플로 준비만(AC#3, 미실행)

- 파일: `rig-trial/apose/apose-controlnet-workflow.json`(ComfyUI API 형식, JSON 유효성 검사 통과).
  구성: LoadImage(A-포즈 후보) → **DWPreprocessor(bbox_detector "None", pose_estimator "dw-ll_ucoco_384.onnx")**
  로 스켈레톤 IMAGE 생성 → ControlNetLoader → ControlNetApplyAdvanced(strength 1.0, vae 연결) → KSampler → SaveImage.
  PLACEHOLDER 2개(controlnet 이름, 입력 이미지)는 승인 후 채운다.
- **실행하지 않은 이유**: `models/controlnet` 이 비어 있다(2026-12-12 확인) — 가중치 승인 전이라 실행 불가.
  프롬프트-only 결과(§5)와의 비교도 승인 후 카드 후속으로 남는다.
- 후보 가중치(사용자 승인 대상 — HF 메타데이터 API 조회, 다운로드 아님):
  | 파일 | 용량(bytes) | 출처 | 라이선스 | 비고 |
  |---|---|---|---|---|
  | diffusion_pytorch_model.safetensors (xinsir/controlnet-openpose-sdxl-1.0) | 2,502,139,104 | https://huggingface.co/xinsir/controlnet-openpose-sdxl-1.0 | apache-2.0(HF API 태그) | **diffusers 포맷** — ComfyUI 단일파일 로더 가부 미확인(승인 시점에 변환본 여부 재확인) |
  - 대안 후보(thibegg/controlnet-openpose-sdxl-1.0)는 HF API가 **HTTP 401**(조회 불가 — 사유 미확인)라 배제 근거로 기록만 남긴다.

## 8. 한계·다음 단계

- 수율 37.5% — §3.3 음수 v2 반영 후 재측정 필요(미검증). → **§9 에서 v2 첫 실전: 결함 0/6(예비적)**.
- 적합 3장 모두 '은색 갑옷 기사' 디자인은 유지됐으나 시드마다 투구·장식 세부가 다르다 — 리깅 대상을 하나로
  잠으려면 마스터 이미지와 시드·프롬프트를 고정한 채 자세 문구만 바꾸는 현재 방식(20261213 계열)을 이어간다.
- ControlNet 경로는 워크플로만 준비 — 승인 후 프롬프트-only 대비 비교 기록이 이 카드의 남은 항목. → **§9 완료.**
- 앱 연결(프롬프트 템플릿)은 이 카드에서 코드를 고치지 않고 일러스트리어스 기본 템플릿 작업과 함께 간다(지시서).

## 9. 비교 실행 — 프롬프트만 vs 포즈 조건(ControlNet) (2026-12-12 밤, 이월 AC#3)

사용자가 xinsir 포즈 ControlNet 다운로드를 승인("받어")해 같은 날 실행했다. 가중치:
`models/controlnet/xinsir-openpose-sdxl-1.0.safetensors` 2,502,139,104B(sha256
`b8524e557a7df60d081f5d4a0eb109967d107df217943bf88c2d99b9ebcc06c5` — HF API 값과 일치, apache-2.0).
**로더는 `DiffControlNetLoader`**(diffusers 포맷 — `model` 입력에 체크포인트를 연결). 준비된 워크플로
JSON의 노드 7(`ControlNetLoader`)을 이 형태로 바꿨다. `GET /object_info`가 배치 직후 목록에 표시했다
(ComfyUI 재기동 불필요). §7 표의 '단일파일 로더 가부 미확인'은 이걸로 해소 — diffusers 포맷 그대로
`DiffControlNetLoader` 로 로드·실행된다.

**설계**: 두 팔을 같은 시드·같은 프롬프트(양수 §3.1 + **음수 v2 §3.3 — 이번이 v2 첫 실전**)로 돌리고
5축 기준(§4)으로 판정했다. 시드 6개(20261301~20261306). 포즈 조건의 뼈대 원본은 §7 권장대로
`apose-ok-20261213.png`(마스터와 동일 시드) — `DWPreprocessor`(bbox None, dw-ll_ucoco_384,
scale_stick_for_xinsr_cn=disable) → `ControlNetApplyAdvanced(strength 1.0, 0→1, vae 연결)`.
나머지 샘플러 설정은 §2와 동일(832×1216, steps 28, cfg 6.0, dpmpp_2m/karras, denoise 1.0).

**결과(접촉 인쇄물 `apose/ctl/contact-sheet.jpg` — 윗줄 프롬프트만·아랫줄 포즈 조건)**

| 팔 | 적합(5축) | 관찰 |
|---|---|---|
| 프롬프트만(음수 v2) | 4/6 | 20261302·20261305 팔이 몸통에 붙기 직전(경계), 팔 벌림 각도가 시드마다 들쭉날쭉. **양손 합장 계열 결함 0/6** — 음수 v2 가 v1 의 최다 결함(4/8)을 막았다(표본 6, 예비적) |
| 포즈 조건(strength 1.0) | **6/6** | 6장 전부 뼈대와 같은 각도의 A-포즈 — 팔 각도·다리 벌림·정면성의 **시드 간 편차 0**. 갑옷·붉은 깃털 등 캐릭터 생김새 유지 |

**소요**: 프롬프트만 7.2~7.3s/장(첫 장 61.7s 로드), 포즈 조건 10.0~13.4s/장(전처리+ControlNet 추가).
로그 마지막 줄 `ALL DONE`(12/12 성공 — hassaku+DiffControlNetLoader 조합 실행 오류 0).

**결론**: 리깅 기본 자세 생성에서 포즈 조건 경로가 우위다 — 수율(6/6 vs 4/6)보다 값진 것은
**일관성**(어떤 시드를 뽑아도 같은 자세 → 파츠 분리·관절 추정 계획을 미리 세울 수 있다). 프롬프트만의
강점(시드 다양성으로 후보 고르기)이 필요 없는 단계다. 앱 연결은 '포즈 조건 재그림' 카드가 맡는다.
한계: strength 0.5~0.7 중간값·사람이 그린 뼈대 원본은 이번에 안 돌렸다 — 필요 시 추가 실증.

**산출물 추가**: `apose/ctl/contact-sheet.jpg`(321KB) + 대표 한 쌍 560px(20261302 — 프롬프트만 경계
사례 vs 포즈 조건 확정 사례, 합계 약 1.2MB). 12장 원본은 `ComfyUI/output/rigpose/ctl-*`(미커밋).

## 산출물 (갱신)

- `docs/reference/rig-trial/apose/` — §6 전부(합계 3,127KB) + §9 비교 물증 `ctl/`(약 1.2MB) — 합계 5MB 이내
- 본 문서 `docs/reference/research/2026-12-12-rigpose-trial.md`
- 생성 원본(실행 부산물): `ComfyUI/output/rigpose/` 8장 + `ctl-*` 12장 — 커밋하지 않음(선정본만 커밋)
