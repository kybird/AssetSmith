---
status: active
description: "마스크 부분 재생성의 단순 경로 — 마스크 밖 diff 0(7/7)은 뒤단 역마스크 합성이 보장, crop and stitch는 붕괴"
tags: [concept, inpaint, partial-regen, comfyui, mask, hassaku]
aliases: [부분 재생성, 마스크 인페인트, 단순 경로 인페인트, VAEEncodeForInpaint, crop and stitch]
created: 2026-12-13
confidence: 4
---
# 부분 재생성 단순 경로 — VAEEncodeForInpaint 계약

원본 1장 + 마스크를 넣으면 그 부분만 바뀌고 마스크 밖은 원본 픽셀 그대로다. 단순 경로(VAEEncodeForInpaint)가 5회 전부 성공하고 마스크 밖 diff 0(7/7)이라 확정됐고, 잘라내어 크게 그린 뒤 꿰매기(crop&stitch)는 5행 전부 붕괴해 재검증 과제로 남았다.

## First Principles
- 보존은 모델 출력이 아니라 뒤단 합성(역마스크)이 보장한다 — VAEDecode만으로는 잠재 왕복 흔들림이 남는다(Case 81).
- 모든 실행은 승인본 원본 + 마스크에서 시작한다 — 결과를 이어서 다시 편집하지 않는다(Case 81).
- 붕괴 원인은 추측하지 않는다 — 배제 목록·실험 매트릭스만 넘긴다(Case 81).
- 전신 프롬프트에 부위 지시를 얹는다(Case 81).

## Details
### 단순 경로 그래프(Case 81)
`VAEEncodeForInpaint(grow_mask_by 6) → KSampler(seed 90001 고정, steps 28, cfg 6.0, dpmpp_2m/karras) → VAEDecode → InvertMask → ImageCompositeMasked(destination=결과, source=원본, mask=역마스크)`
- 조건: ComfyUI v0.24.0 + comfyui-inpaint-cropandstitch, 입력 A-포즈 기사 832×1216, 마스크 3종(타원 + 가우시안 블러 σ8 — plume 6.5%·chest 6.6%·shoulder 5.6%). 새 노드 설치·새 가중치 다운로드 0건.
- 결과 5회(plume denoise 0.5/0.75/1.0, chest 1.0, shoulder 1.0) 전부 프롬프트대로 성공. chest 1.0은 빨간 타버드 + 금색 십자, shoulder 1.0은 모피 어깨.
- 소요: 첫 실행(체크포인트 로드) 56.3s, 이후 단순 8.1~8.3s·꿰매기 6.0s.

### 마스크 밖 보존 증명(Case 81)
- 7회 전부(단순 5 + 꿰매기 2) α=0 영역 `max_diff_outside = 0, mean_diff_outside = 0.0`(픽셀 수 92만+). 내부 mean diff 50~124, 페더 링 2.2~9.0.
- 합성 규칙: α=0 원본, 0<α<0.5 선형 블렌드, α≥0.5 재생성.

### denoise 3단(Case 81)
| denoise | plume 결과 | 바뀌는 범위 |
|---|---|---|
| 0.5 | 깃털 일부만 파랑(변화 약함) | 색·질감 일부 |
| 0.75 | 대부분 파랑 | 형태까지 |
| 1.0 | 파랑 완성 — 마스크 타원이 의도보다 넓어 투구 격자까지 재생성 | 형태까지 |

- 앱 '바꾸는 정도(약간~완전히)'에 0.5/0.75/1.0 3단 매핑을 제안했다(앱 연결 실측은 없음).
- 미검증: 페더 링 헤일로(단순 plume 1.0)의 개선안 — 마스크를 대상에서 살짝 떨어뜨리기·링 좁히기.

### crop&stitch — 5행 전부 붕괴(Case 81)
`InpaintCropImproved(preresize=False, mask_expand_pixels=12, mask_blend_pixels=16, context_from_mask_extend_factor=1.5) → VAEEncodeForInpaint(grow_mask_by 0) → KSampler → VAEDecode → InpaintStitchImproved`

| 변형 | 조건 생성 노드 | 프롬프트 | denoise | 결과 |
|---|---|---|---|---|
| stitch_chest_d100 | VAEEncodeForInpaint | 전신+부위 | 1.0 | 빨간 조각+크림 번짐+'9'형 아티팩트 |
| stitch(재실행) shoulder_d100 | VAEEncodeForInpaint | 전신+부위 | 1.0 | 흰 소거+녹색 유령+떠 있는 견갑 파편 |
| stitch2_chest_d100 | VAEEncodeForInpaint | 크롭 내용 전용 | 1.0 | 검은 판+흰 세로 띠 |
| stitch3_chest_d100 | InpaintModelConditioning(noise_mask True) | 크롭 전용 | 1.0 | 흰 밴드+어긋난 장갑 조각 |
| stitch4_chest_d75 | VAEEncodeForInpaint | 크롭 전용 | 0.75 | 회색 안개+거친 십자 — 여전히 붕괴 |

- 배제(실증) 3가지: 크롭·마스크 정렬(cropped_image 560×528·cropped_mask 흰 24.7%)·꿰매기 단계(보존 diff 0 — 붕괴는 꿰매기 전 크롭 조건 생성 출력)·크롭 해상도(560×528, 8의 배수). 붕괴 원인은 미확정 — 문서는 후보를 나열만 했다.
- 함정: `InpaintCropImproved`의 preresize=True + min 1024는 캔버스 전체를 리스케일(scale=1024/832=1.231)하고 출력이 1024×1497(원본 832×1216)이 된다. preresize=False로 832×1216 복귀.

### 설계 권고(Case 81)
- 마스크는 대상보다 20~30% 작게 잡고 grow_mask_by로 여유 — plume 1.0 실패 1건(6.5% 타원이 머리 전체를 덮음)에서 도출.
- `FeatherMask`는 마스크 bbox 네 변 기준 페이드라 얼룩형 마스크의 윤곽 페더로는 부적합(σ8 스크립트 알파로 대체).
- 외부 API 노드(comfy_api_nodes — Recraft·Stability)는 전부 사용하지 않았다.

## Related
- [[original-preservation]] — 같은 원리: 원본 픽셀은 뒤단 합성으로 지킨다.
- [[identity-drift]] — 연쇄 편집 없음(승인본 원본 + 마스크에서 시작).
- [[controlnet-sdxl-graph]] — 같은 시험에서 후보를 조회한 포즈 ControlNet.
- [[studio-integration]] — 앱 연결. Case 81은 스파이크 실증이고 화면 배선 실측은 없다.
- [[walk-hd-pipeline]] — Case 81이 조회한 포즈 가중치를 로드한 경로.

## Grounding (References)
- [[2026-12-13]] — Case 81 · hash:6cd82ca
