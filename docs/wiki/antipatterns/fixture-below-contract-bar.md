---
status: active
description: "계약 수치나 실측 분포를 따르지 않는 합성 픽스처로 시험을 통과시키면 실제 생성물의 결함은 시험이 통과한 채 남는다"
tags: [anti-pattern, testing, fixture, chroma-key]
aliases: [픽스처가 계약 바 미달, 합성 시험 실측 분포 미반영]
created: 2026-12-13
confidence: 4
---
# 계약 수치를 따르지 않는 합성 픽스처로 시험을 통과시킨다
픽스처가 계약 바와 실측 분포를 따르지 않으면 시험은 통과하고 실물 결함만 남는다.

## Failure Mode
- **픽스처 1종 통과, 실물은 6회 중 1회만 분기표 통과**(12-10 Case 20): src-tauri/src/matte.rs 13 tests passed — 실물 픽스처는 `tests/fixtures/t1_green_fixture.png`(경계 모드색 (8,88,8), 분기표 통과) 1종. Confidence는 코드·테스트 5/5, 실물 다양성 4/5.
- 참조 규칙이 절반 초과 lean을 의도적 기각하는 것이 맞는지는 실물로 재확인해야 한다 — 픽스처 선별은 이 검증 루프를 거쳐야 한다.
- **픽스처가 계약 바를 못 맞춘 것을 코드 오류로 읽을 뻔했다**(12-10 Case 21): detail_bias 픽스처를 어두운 25%로 만들면 계약 바(40%) 미달로 다수결이 이긴다 — 44%로 고쳐 통과. 계약 수치는 픽스처가 따라야 한다.
- **단언이 계약을 못 맞춘 사례**(12-10 Case 21): 32px 블록 320px 소스의 논리 크기는 10×10이 맞다(24..=32를 단정했다). 프리셋 게이트는 "논리 크기 ≤ 프리셋"이고 축소 경로(preset 8 → kcentroid)는 별도 단언.
- **처방 수치가 추정치였다**(12-13 Case 73): "Δ²≤100급"은 실측 샘플링 전에는 배경 그라데이션이 셀 안에서 얼마나 완만한지 근거가 없었다. 3차 실측(Δ²≤400이 갑옷을 먹음)의 결함 경로는 실측 샘플링 뒤에야 회귀 방어 단언으로 시험에 들어갔다.

## Prevention Checklist
- 픽스처는 라이브 생성 실물로 검증 루프를 거쳐 선별하고, Confidence에 실물 다양성을 따로 적는다(12-10 Case 20).
- 계약 수치(detail_bias 40%)는 픽스처가 따라가게 만든다 — 픽스처가 계약 바를 넘도록 고친다(12-10 Case 21).
- 합성 시험은 실측 분포로 만든다 — 실측 앵커 5색 선형 보간 분포, `tuned_flood_removes_real_sage_gradient_and_keeps_cold_gray_armor`(냉회색 갑옷 보존 단언이 3차 실측의 회귀 방어선).
- 실측 근거 — 세이지 그라데이션 인접 단계 Δ²≤5(인접 행 d²=1~5), 냉회색 갑옷은 greenish 불통 + 세이지와의 경계 Δ²>2900.

## Related
- [[k-centroid]] · [[matte-flood-limits]] · [[tune-from-measured-distribution]] · [[verification-layers]] · [[chroma-key-unmix]]

## Grounding (References)
- [[2026-12-10]] — Case 20, 21 · hash:e58307c, hash:d3d9c6b
- [[2026-12-13]] — Case 73 · hash:4229f26
