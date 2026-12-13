---
status: active
description: "캐릭터 시트 품질 모델 선정 — 사용자 방향 전환(2026-12-12), 칸 점유율 실험, HD 청키 기준 상위 3안·실험 순서(조사 시점 채택 0), 그 뒤 hassaku 전환"
tags: [concept, model, character-sheet, selection]
aliases: [캐릭터 시트 모델 선정, HD 청키 기준, 칸 점유율 실험]
confidence: 3
created: 2026-12-13
---
# model-selection
2026-12-12 사용자 지시로 걷기(애니메이션) 실험은 보류되고 "캐릭터 시트를 잘 만드는" 모델 선정이 우선이 됐다 — 워크플로는 고정하고 그 안에서 모델만 교체 검토한다. 조사 문서의 후보는 전부 미검증(채택 0)이고, 그 뒤 실측으로 hassaku(Illustrious) 1024²가 방향·걷기·리깅 A-포즈에 쓰였다.

## First Principles
- 품질 문제의 본질은 애니메이션이 아니라 캐릭터 시트(정지 화각) 자체의 품질이다 — 사용자 판정(Case 58).
- 점유율(칸 대비)은 변형 간 큰 차가 없다(73~91%) — 캔버스당 피사체 수와 해상도가 캐릭터 절대 크기를 결정한다(Case 51).
- 판정 축은 기준 화풍 knight.png를 직접 열어 확인한 "HD 청키 스타일"이다 — 이름에 Pixel이 들었다고 픽셀아트로 보지 않는다(Case 78).
- 문헌만 보고 미검증 후보를 채택 처리하지 않는다 — 같은 제약에서 조사 문서마다 1위가 다르다.

## Details
**사용자 방향 전환**(2026-12-12, Case 58)
- 지시: "조사 결과는 보존하고. 문제는 에니메이션이아니다....워크플로우는 고정해야하고. 우선 캐릭터 시트를 잘만드는 모델을 찾아보자"
- 조사 결과 5건을 docs/reference/research/ 6파일로 보존(Case 52~57). AssetSmith 워크플로(생성→후처리→게이트→Unity 인포트)는 고정 — 그 안에서 모델만 교체 검토.
- 기각: 걷기 절차(스켈레톤·비디오 모델)부터 도입, ComfyUI 워크플로 중심 재설계. Reversibility: High — 보존된 조사로 걷기 단계 복귀 가능.

**점유율 실험**(Case 51 — 12세대 전부 성공, 시드 301~304 공유, 텍스트 전용 'pixel art warrior')
| 변형 | 캐릭터높이 max | 점유 | 판정 |
|---|---|---|---|
| 안1 v1 — 512² 4×4 4방향, 칸 128px(기준선) | 100px | 78% | 200px 목표 미달 |
| 안2 v2 — 1024² 4×4 4방향, 칸 256px | 188~204px | 73~80% | 목표 달성 |
| 안3 v3 — 512² 2×2 front 단일방향, 칸 256px | 228~232px | 88~91% | 최고 |
- klein base 1024²: 4세대 전부 성공 34.7s/장 일정(512² 21~22s 대비 1.6×), OOM·실패 없음. 프레임 품질 — 12장 전부 뭉개짐·빈 프레임·덩어리 프레임 0, 시트 내 신원 일관.
- 배경 판정: "원본 캐릭터는 그 자체가 픽셀아트 결과물인데 캐릭터 크기가 너무 작게 나온 것 같다." — 참조 기반 경로 A·B 폐기, 프레임당 캐릭터 높이 200px+ 목표(원본 knight_0 678px 감안).
- 안3의 2×2는 실험 전용 경로 — run_t5의 분할·QA 구조는 정사각 격자 전제라 정식 채택 시 재작업 필요. 템플릿 T4Direction1024는 1024² 하드코드 복제본(UI 갤러리 미노출).
- 참조는 신원 이식이 필요할 때만 — 참조 이미지가 정체성과 화풍을 모두 고정시켜 사용자 의도(새 캐릭터·크기)와 충돌했다.

**상위 3안**(Case 78 — 갤러리 10건은 브라우저로 직접 확인, 나머지는 문서·메타데이터만)
| 안 | 조합 | 용량 | 토큰 |
|---|---|---|---|
| 1 | FLUX.2-klein-4B + Limbicnation/pixel-art-lora | 8.1GB(다운로드 합계표는 8.2GB) | 불필요(HF) |
| 2 | Illustrious-XL v2.0 + news_v_com pixel_character_sprite | 7.2GB | Civitai 계정 |
| 3 | Illustrious-XL v2.0 + zukemax charsheet → 픽셀화 후처리(k-centroid/nearest) | +162MB(2안과 베이스 공유) | Civitai 계정 |
- 셋 전부 ≈ 15.5GB. 1안이 최우선 검증 대상(HF 우선 원칙 — 토큰 불필요)이지만 채택·기각 확정은 아니다.
- 걸러진 것: MiaoMiao Pixel(품질 최상이나 RentCivit만)·PixelWave(픽셀아트 모델 아님)·koute High-Res(4px 미세픽셀 — 목표의 대형 블록과 반대 방향)·Qwen-Image-2512(bf16 57.7GB — 배제 권고). 부품별 라이선스·용량은 [[candidate-license-vram-matrix]].

**실험 순서 E1~E5**(Case 80 — 조사 시점 채택 0, 전부 "직접 돌려야 아는 것")
- ① 4walk @1024²(다운로드 0) ② Limbicnation + klein 4B edit 참조 프레임별 생성 → k-centroid 4배 다운 → 조립 ③ Wan2.2 i2v → 64×64 스티치 ④ klein 9B fp8 + koute @1024² ⑤ XPixel을 후단 "픽셀라이저"로.
- ①은 뒤에 T4Direction1024(T4 방향 템플릿 = 4walk LoRA) 실측으로 4세대 전부 성공 34.7s/장(Case 80 비고). 다운로드·A/B 실증은 하지 않았다(Case 78 Action taken).
- 일관성 1~3위(Case 79, 첫 실험 설계까지만): 1위 Qwen-Image-Edit(2509/2511) "원본+스켈레톤" 병렬 포즈 이관 / 2위 Wan2.2 Animate 걷기 영상 → 선별 8프레임 → 수복 / 3위 klein 4B 캐릭터 LoRA(ai-toolkit) + OpenPose. 보류 중이고 보드 실험 순서 E2~E5에 Qwen-Edit은 없다.

**그 뒤 실제 결정**
- hassakuXLIllustrious_v30(Illustrious)로 전환: t4 방향 생성을 klein 512²(캐릭터 32px 잠금)에서 hassaku 1024²로 교체(12-12 Case 72 HD 방향 시트). 리깅 A-포즈도 같은 체크포인트 — 프롬프트만 37.5%(3/8), 포즈 조건 6/6(Case 83). 걷기 HD도 hassaku + xinsir ControlNet 16/16(Case 88).
- charsheet 계열 LoRA는 2026-12-12 저녁 시점 `models/loras`에 없다(Case 78) — 지시서의 '있으면 함께' 조건이 불성립돼 리깅 A-포즈는 프롬프트-only로 진행. 상위 3안 전부 다운로드·A/B 실증이 없다.
- 사용자 지정 charsheet LoRA 파일이 놓인 뒤의 템플릿 추가 계획은 raw에 기록 없음(미검증).

## Related
- [[candidate-license-vram-matrix]] — 후보 12종의 크기·VRAM·라이선스·해상도·토큰 비교표
- [[character-sheet-quality]] — 판정 축(HD 청키)의 근거가 된 품질 기준 조사
- [[lora-4walk]] — 기준선 모델의 설계 사양과 한계
- [[local-only-constraint]] — 후보는 전부 로컬 16GB 실행이 전제
- [[identity-drift]] — 일관성 1~3위 경로의 배경
- [[t4-direction-hd]] — hassaku 1024² 방향 생성
- [[pixel-unfake]] — 상위 3안 뒤에 붙는 픽셀화 후처리 규칙

## Grounding (References)
- [[2026-12-12]] — Case 51, 53, 58, 72(HD 방향 시트 매트)
- [[2026-12-13]] — Case 78, 79, 80, 83, 88 · hash:a8d09e2
