---
status: active
description: "방향 4장을 hassaku 1024²로 생성해 셀 1024·4행 시트(1024×4096)를 만드는 경로 — 좌우 측면은 미해결, ControlNet이 부분 해결"
tags: [concept, t4, hd, hassaku, matte, comfyui]
aliases: [T4 방향 HD, 방향 4장 고해상도, t4_direction_sdxl, 방향 시트 고해상도]
created: 2026-12-13
confidence: 4
---
# T4 방향 HD — hassaku 1024² 방향 시트와 그 한계

방향 4장 생성을 klein 512²(캐릭터 32px 잠금)에서 hassaku 1024²로 바꿔 셀 1024·4행 시트(1024×4096)를 만든다. HD 단계는 매트·팔레트·prune 없이 원본을 보존하고 정리는 내보내기 한 단계가 맡는다. 좌우 측면은 프롬프트 한계로 남았고 ControlNet 포즈 경로는 부분 해결이다.

## First Principles
- HD 생성 결과가 원본이다 — 배경·유령은 HD 단계에 남는 것이 정상이고 정리는 내보내기에서 한 번만 한다(Case 72).
- 색 유사성 홍수 매트는 세이지 배경과 냉회색 피사체가 가까운 도메인에서 신뢰 불가다(Case 72).
- 좌우 측면은 프롬프트 한계다 — 포즈 뼈대는 자세는 강제하지만 방향까지는 강제하지 못한다(Case 72·88).
- 캐릭터 절대 크기는 칸 크기가 정한다 — 칸 128→256px이면 캐릭터도 100→200px(Case 51).

## Details
### 전환 경위(Case 51·72·88)
- 발단: 사용자 지적 "너무작다!! 원본이 있어야 축소해도 쓴다" — 마일스톤 '원본 크게'의 첫 카드가 t4 방향 생성을 hassaku 1024²로 교체했다.
- 그 앞 단계(참조 폐기 뒤 칸 크기 실험): 칸 128px(512² 4×4 4방향) 캐릭터 높이 max 100px(점유 78%) → 칸 256px(1024² 4×4 4방향) 188~204px(73~80%) → 칸 256px(512² 2×2 front 단일 방향) 228~232px(88~91%). klein base 1024²은 4세대 전부 성공 34.7s/장(512² 21~22s 대비 1.6×).
- HD 그래프는 t4_direction_sdxl 식 img2img 참조 체인(ImageScale 1024²→VAEEncode)이다. 행 순서·규격 정본은 [[sheet-spec]].

### HD 시트 3회 실측(Case 72)
| 차수 | 처치 | 결과 |
|---|---|---|
| 1차 | — | 시트 1024×4096 조립 성공·비율 왜곡 없음. 결함 3종: 셀 구석 유령 스프라이트(프롬프트 "game character sprite"를 장식으로 해석)·좌우 행이 정면 3/4·32색 팔레트가 HD 배경에 띠짐 |
| 2차 | 팔레트 제거 | 띠짐 해소. 프롬프트 금지 조항+prune(면적 5%)로도 유령 잔존 — 배경이 불투명이라 유령이 배경 성분과 연결, 알파 분리 prune이 무력 |
| 3차 | 매트를 가장자리 홍수로 교체(`remove_background_flood` — `greenish` 술어 `2g ≥ r+b+20`·국소 Δ²≤400) | 배경은 제거됐지만 캐릭터 파괴 — 각 행 상체 파편만 잔존(하체·다리 소실). 은색 갑옷의 냉회색 음영이 술어에 걸려 갑옷 내부까지 번짐 |

- 판정: HD 단계의 매트·prune을 제거하고 원본은 생성 결과 그대로(배경·유령 포함) 보존한다. 계약 전체는 [[original-preservation]].
- 시각 품질 판정은 원본 해상도 이미지를 직접 열어서 한다 — 썸네일로는 파편·유령이 안 보인다.

### 내보내기 수치(Case 73)
- 세이지 그라데이션의 인접 픽셀 단계는 Δ²≤5 — 처방 상한 Δ²≤100은 실측의 20배 여유. 세이지 앵커 5색 모두 greenish를 통과한다.
- 은색 갑옷 냉회색은 greenish 불통 + 세이지와의 경계 Δ²>2900 — 시드 전용+Δ²≤100이면 홍수가 갑옷에 진입 자체를 못 한다. 배경이 greenish가 아닌 시트도 있어 시드 부재는 기록(`key_unsafe_warning`)이다.
- 구현: `matte::remove_background_flood_tuned`(Δ²≤100·술어 시드 전용)·`export::matte_and_prune_cell`(과다 제거 0.80 안전장치·원본 유지).

### 좌우 측면 한계(Case 72·88)
- 좌우 측면 미해결은 프롬프트 한계로 확정됐다. Case 72는 ControlNet 포즈 경로를 방향의 "정식 해법"으로 적었다.
- 정정: Case 88 — 포즈 뼈대는 자세·보행을 강제하지만 방향까지는 못 한다. 정면·뒷면 고착은 확실, 좌우 정밀 조준은 불충분. t4 방향 한계의 "부분 해결"이다. 판정 근거는 걷기 시트 실측이고 방향 시트에 적용한 실측은 없다. 후속(미검증): 측면 참조 병용 또는 뼈대 좌표 플립.

### 전환 전 klein T4의 결함(Case 30)·낡은 안내(Case 76)
- 라이브 3중 결함: ckpt 존재 검사가 checkpoints/만 탐색(t4는 UNETLoader로 diffusion_models를 봄)·ImageScaleToTotalPixels `resolution_steps` 필수 입력·CellKey source_index 전부 0 — 4상태가 한 칸(front)으로 합쳐지고 3행이 빈 채로 구워졌다.
- 잔여: 매트 키 검출이 회화적 그린(26,210,12)에서 실패해 마젠타 기본값으로 떨어졌다. 방향 게이트는 라이브 2회 연속 4/4 inconclusive — 중앙 정렬 스프라이트는 알파 무게중심 쏠림이 없어 좌우 판독 불가.
- 낡은 안내: 화면의 걷기 방법 카드는 `t5_generate_walksheet`(512², 참고용)를 안내하고 화면은 실제로 `walk_generate_hd_sheet`를 부른다. 갱신은 무소속 카드로 분리(코드 대조로만 확인).

## Related
- [[original-preservation]] — HD 단계 무매트 보존 계약.
- [[matte-flood-limits]] — 3차 실측: 홍수 매트가 냉회색 갑옷을 먹었다.
- [[anchor-architecture]] — 전환 전 T4의 2단계 앵커 구조.
- [[controlnet-sdxl-graph]] — 좌우 한계의 부분 해결 경로.
- [[sheet-spec]] — 방향 시트 규격(세로 4행×1열).
- [[walk-hd-pipeline]] — 부분 해결 판정이 나온 걷기 실측.
- [[lora-4walk]] — 전환 전 klein 512² 경로.

## Grounding (References)
- [[2026-12-11]] — Case 30 · hash:9b71fa4
- [[2026-12-12]] — Case 51, 72 (인용할 해시 없음)
- [[2026-12-13]] — Case 73, 75, 76, 88 · hash:4229f26, hash:890795b, hash:a8d09e2
