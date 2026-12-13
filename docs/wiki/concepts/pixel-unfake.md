---
status: active
description: "sprite-gen 품질 기법 — 크게 생성(칸당 256px) 뒤 결정론 축소, 여백·crown/floor 규칙, 후처리 사슬, 되돌린 결정, 걷기 QA 임계값과 프로젝트 대조"
tags: [concept, pixel-art, post-processing, sprite-gen]
aliases: [크게 생성 결정론 축소, sprite-gen 품질 기법, 픽셀 언페이크]
confidence: 4
created: 2026-12-13
---
# pixel-unfake
sprite-gen(D:\Project\sprite-gen v4.4.0, Apache-2.0) 읽기 전용 분석에서 나온 규칙 — 셀을 줄이지 말고 크게 생성(칸당 ≥256px 권장)한 뒤 결정론 축소로 내려앉힌다. 생성 백엔드는 외부 API 전용(로컬 Diffusion 지원 없음)이라 이식 대상은 프롬프트 문법·후처리·QA 지표뿐이다 — 실행 실측이 아니라 소스 file:line 근거다.

## First Principles
- '작다·뭉개진다'의 처방은 셀 축소가 아니라 크게 생성 + 결정론 축소다 — 128px 칸 문제의 해법(Case 52).
- 생성은 룩에만, 정합성(격자·팔레트·스케일)은 결정론 후처리에 맡긴다(Case 84).
- 스타일 SSOT는 레퍼런스 이미지다 — 프롬프트로 체형·아웃라인을 재기술하면 레퍼런스와 싸우고, 포즈마다 축소하면 프레임마다 몸 크기가 달라진다(Case 84).

## Details
**여백·점유율·프레임 수**(Case 52 — 소스 file:line)
- 여백 "9.4% keeps the same relative reserve at every cell size (256 -> 24px, 128 -> 12px)"(`prepare.py:37-40`), `CELL_SIZE_DEFAULT = 256`.
- "image_gen 은 출력 크기가 ~1024px 급 고정이라 '작게 생성'은 불가능하고… 모델이 실제로 따라가는 것은 첨부된 스타일 레퍼런스의 픽셀 블록 굵기다"(`pixel-unfake.md:109`)
- crown 19%/floor 81% 레이아웃 가이드 → 캐릭터 세로 점유 ~62%(`__init__.py:140-197`). 프레임 수는 단순 동작 4, 6이 상한, 9·12 금지(`states-and-frames.md:86`).
- 축소 비율은 행당 하나 — 포즈마다 축소하면 대검을 뻗은 프레임만 몸이 작아짐(`CHANGELOG.md:1388`). LANCZOS 직접 축소 금지 — 커버리지/색 분리 매핑(`extract.py:1498-1501`, [[coverage-color-separate-resample]]).
- register_row_frames: 상체 65% 알파 겹침 최대화 정수 시프트 — 지터 σ 27.2px → 0.2px.

**행 프롬프트 문법**(Case 84 §2): "Spread the {frames} poses evenly across the whole image width" · "Prefer a subtler animation over any change that mutates the character identity". 단 프롬프트 상수는 원문 그대로 재사용 금지(12-10 Case 16) — 자체 문구로 재작성.

**후처리 사슬**(Case 84 §3)
- 피치 검출(소수 pitch, 위상은 `_best_phase` 실측) → 격자 스냅 → kcentroid(소스 블록 2-means 지배 클러스터 무게중심 — 1px 아웃라인 생존) → 행 전체 공유 팔레트(`palette_size` 기본 48) → alpha 이진화 → 정수 NEAREST.
- `detail_bias` 기본 on(share ≥ 0.40, luma < 70/255), `--fit-outline` 강도 0.62. 배치 기본 `align_x foot-centroid`(하위 20% 알파=다리)+`align_y bottom`(2026-07-04 승격).

**되돌린 결정 4건**(Case 84 §4)
- ① 스타일 재기술 금지(2026-07-05) — 기본 프롬프트의 "compact chibi/chunky/thick outline" 조항이 슬림 베이스를 뭉툭하게 되돌려 `STYLE_DEFAULT`는 레퍼런스 정확 추종+금지선만.
- ② conform(논리 높이 강제 축소) 제거 — 칸을 병합해 눈·아웃라인을 갈라먹는다.
- ③ 모션 실패 행은 로컬 리페어 금지·행 재생성.
- ④ 무기가 옆으로 뻗은 행은 셀 확대 — "A weapon held far to one side costs size in a square cell: give such a row a wider cell"(대검 39px/256칸).
- 오차 민감도: 위상이 pitch/2 밀면 "캐릭터 눈 4행이 3행으로 병합" — own 피치가 합의 패밀리(비율 1.1) 밖이면 행 전체가 콩알로 붕괴한 회귀(2026-07-22).

**걷기 QA 임계값**(Case 84 §5): 스탠스 검증 — 고유 포즈 ≥3, 발 baseline 수직이동 ≤1px, 면적 변화 ≤1.25배, 순이동 ≥1px, RMSE ≤ max(0.5, ptp×0.1). 스팬 간 속도 불일치 >25% → needs-review. `NEAR_SILHOUETTE_IOU = 0.98`. gait floor — walk 0.6s/run 0.35s 미만 컷 = 1스텝, `STEP_RATIO_MAX 0.85`, size-hold 1%/3%.

**적용 권고 10건**(Case 84 §6) — ①crown/floor 레이아웃 가이드 삽입(128px 칸이면 margin 12·crown 19%/floor 81%) ②16프레임 한 시트 → 4~8프레임 행 분할 ③스타일 SSOT=레퍼런스 이미지 ④kcentroid 축소+행 전체 fit_scale 하나 ⑤LANCZOS 직접 축소 금지 ⑥register_row_frames+foot-centroid/bottom 정렬 ⑦G6+dHash QA 게이트(contact 비율 0.4·dHash 0.55·motion_presence 0.01·min_used_pixels ⌈√(w·h)⌉ — sprite-gen G번호) ⑧크로마키 전제 생성+unmix/despill ⑨소품이 뻗은 행은 셀 확대 ⑩장기: 소수 피치 검출 이식. 난이도는 ①④⑧ 중, ⑩ 상, 나머지 하.
- 리스크·미검증: ① 모델이 가이드 자체를 그려넣을 수 있음("Do not reproduce the layout guide" 문장 필수) ③ LoRA만 쓰고 레퍼런스를 붙이지 않으면 효과 반감(추론) ④ k-means 근사 시 결정론 깨질 수 있음 — 고정 시드 필요 ⑥ 상체 65%는 인간형 전제(추론) ⑦ 인간형 외 실측 부재 ⑧ pixel-art-xl이 배경을 체커보드로 그리면 전멸 ⑨ 게임 측 레이아웃 제약(추론).

**프로젝트 대조**(Case 84)
- ④⑤⑥⑦은 12-10 포팅 항목과 겹친다(⑥의 foot-centroid/bottom 정렬은 raw에 기록 없음). 정수 피치+균일도 위상은 포팅, 소수 피치 정밀화(⑩)는 보류. 문서는 권고만 — 채택·기각 결정 없음.
- 정정: contact 비율 0.4(`WALK_CONTACT_RATIO_MIN`, 권고 ⑦)는 32px 스냅 걷기 9장 전부를 오경보해 `GAIT_DIFF_WARN` 40→15로 보정됐다(12-12 Case 46).
- 정정: '배경을 단일 키색으로 강제'(권고 ⑧)는 기각 — T1(SDXL+pixel-art-xl) 프롬프트 강화가 0/18 usable, 매트 폴백(T4 6/6)이 채택 권고(12-11 Case 31).
- 공유 팔레트: sprite-gen 기본 48, 프로젝트 포팅은 행 공유 팔레트 ≤32(12-10 Case 21), 내보내기 납품은 32색(12-13 Case 73).

## Related
- [[k-centroid]] — 결정론 축소의 핵심 알고리즘
- [[original-preservation]] — 원본은 그대로 두고 가공은 전부 내보내기 단계로
- [[sprite-gen-gates]] — 이식된 QA 게이트
- [[character-sheet-quality]] — 프레임 수 기준의 상충(4·6 상한 vs 8 최적)
- [[model-selection]] — 칸 크기가 캐릭터 절대 크기를 정하는 실험
- [[quality-gates]] — 걷기 QA 임계값의 착지점

## Grounding (References)
- [[2026-12-12]] — Case 52
- [[2026-12-13]] — Case 84 · hash:a8d09e2
