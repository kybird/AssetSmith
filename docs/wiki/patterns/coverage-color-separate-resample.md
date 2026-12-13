---
status: active
description: "축소할 때 커버리지(알파)와 색은 따로 재샘플링한다 — 프리멀티플 RGBA 통합 재샘플은 가장자리에 밝은 림과 키 유령을 남긴다"
tags: [pattern, pixel, k-centroid]
aliases: [커버리지 색 분리 리샘플, 프리멀티플 통합 리샘플 금지, premultiplied-rgba-unified-resample]
created: 2026-12-13
confidence: 3
---
# 축소할 때 커버리지(알파)와 색은 따로 재샘플링한다
픽셀 유니페이크 축소에서 알파(커버리지)와 색을 한 버퍼로 프리멀티플 재샘플하면 가장자리 색이 틀어진다. AssetSmith 의 Rust 포팅은 이를 계약으로 지켰다. 근거는 포팅 계약 수준(Case 링크)이고, 상세 근거는 소스다.

## The Rule
- **커버리지와 색을 분리한다.** 블록의 불투명 픽셀만 색 결정에 참여하고, 알파는 따로 계산한다.
- **프리멀티플 RGBA 통합 재샘플(LANCZOS·BICUBIC)은 금지한다.** LANCZOS 직접 축소도 금지다.
- **모듈 안의 재샘플은 정수배 NEAREST 만 쓴다** — 픽셀 혼합이 없다.

## Why it works
- raw 근거(Case 16·21): sprite-gen 2차 조사의 픽셀 스냅 반영 항목에 커버리지/색 분리 리샘플이 있다. 기각된 대안인 프리멀티플 통합 리샘플은 3회 재발견된 밝은 림+키 유령 결함이다. 포팅 모듈(pixel.rs)의 리샘플은 정수배 NEAREST 뿐이라 원칙이 자연 충족된다.
- 문서 조사(Case 52): LANCZOS 직접 축소 금지 — 커버리지/색 분리 매핑(`extract.py:1498-1501`).
- 소스 근거(`src-tauri/src/pixel.rs`): 머리 주석의 재샘플 규칙(카드 노트 F)은 낮은 커버리지 가장자리에 밝은 림과 키 틴트 유령이 생기는 결함을 sprite-gen 이 v2.19→2.21 에 세 번 다시 발견했다고 적는다. `kcentroid_downscale`(663줄부터)은 출력 픽셀마다 정수 산식으로 소스 블록을 정하고 α≥128 인 픽셀만 모아 `dominant_block_color` 로 색을 정한다 — 알파는 그 불투명 픽셀들의 알파 평균(정수 합//개수)을 따로 쓰고, 불투명이 블록의 절반 미만이면 투명을 유지한다.

## Trade-offs
- 계약의 효과는 AssetSmith 에서 따로 실측되지 않았다 — Case 16 의 Confidence 는 코드 사실 5/5, 적용 효과 3/5(구현 전).
- Case 21 의 실측 단정 목록에 가장자리 색 결함의 재현은 없다 — 미검증.

## Anti-Pattern
- 프리멀티플 RGBA 통합 리샘플 — raw 안티패턴 이름은 이 페이지 별칭의 세 번째 항목이고, 마스터 목록에 페이지가 없어 링크하지 않는다.
- LANCZOS 로 직접 축소하기(Case 52).

## Related
[[k-centroid]] · [[pixel-unfake]] · [[assetsmith-m2]]

## Grounding (References)
- [[2026-12-10]] — Case 16, 21 · hash:05525d8, hash:d3d9c6b
- [[2026-12-12]] — Case 52
