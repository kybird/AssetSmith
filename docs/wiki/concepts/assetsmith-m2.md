---
status: active
description: "M2 후처리 4단계와 품질 게이트, Unity 납품이 확립한 파이프라인 순서의 허브"
tags: [concept, m2, post-processing]
aliases: [M2 후처리 파이프라인, 후처리 4단계]
created: 2026-12-13
confidence: 4
---
# assetsmith-m2
M2는 생성 결과를 납품물로 바꾸는 후처리 4단계(크로마키 → 스냅 → 팔레트 → 아웃라인), 품질 게이트, Unity 납품물 생성을 Rust 모듈로 세운 마일스톤이다. 이 페이지는 순서와 모듈만 잡고 수치 계약은 각 단계 페이지에 있다.
## First Principles
- 픽셀은 후처리에서 만든다 — M2 첫 카드(크로마키)가 이 가치의 첫 실현이다(Case 20).
- 알고리즘은 순수 함수 + 테스트 + 커맨드 노출로 먼저 증명하고, 파이프라인 연결(comfy_generate 뒤 자동 적용)은 후속 카드다(Case 20).
- 포팅은 정수 산술·결정론 계약을 전제로 한다 — 제곱거리 비교·np.select 순서(Case 20), round_half_even·거리 제곱합 i64(Case 21).
- 납품물은 게이트(G7)와 생성기가 같은 레이아웃 타입을 공유해 검사 대상이 생성 결과와 정확히 일치한다(Case 24).
## Details
순서(Case 24의 후처리 4단계 + Case 21·22·24의 게이트·납품 계약):

생성 결과 → ① 크로마 매트 → ② 픽셀 스냅 → ③ 팔레트 락 → ④ 1px 아웃라인 → 게이트 G1~G7 → Unity 납품 3종

| 단계 | 모듈·함수 | 실측 | 게이트 | Case |
|---|---|---|---|---|
| ① 크로마 매트 | matte.rs `remove_background` | 13 tests passed | — | 20 |
| ② 스냅·③ 팔레트 락 | pixel.rs `pixel_snap_report` | 52 tests passed | G1·G2·G6의 입력 | 21 |
| ④ 1px 아웃라인 | pixel.rs `enforce_outline_adjacent` | 경계 링 44px 전부 (79,34,22) | G4의 전제 | 22 |
| 게이트 | gates.rs | 16px 격자 픽스처 GCD 16 단정 | G2 수정 | 23 |
| Unity 납품 | unity_meta.rs `generate_deliverable` | unity_meta.rs 5 tests | G7 확장 | 24 |
| Unity 임포트 실증 | Unity 6000.3 batchmode | ok:true, sprites:3 | — | 25 |

- ② 내부 순서: 격자검출 → 균일도 위상 → 질량 스냅 → 2-means → 공유 팔레트(≤32) → binarize (+프리셋 kcentroid 축소).
- ④ 아웃라인은 팔레트 락·binarize 이후 최종 단계(M2 3/7) — 잠긴 팔레트(≤32)는 이 패스가 만지지 않는다.
- 납품(M2 4/7): 3종(sheet.png·sheet.png.meta·manifest.json). 1024 소스(32px 격자) → 32×32 캔버스 2^n, durations 100ms.
- 게이트 표에는 G8(타일 이음새)도 있다 — T6에서 구현 완료(gates.rs 매핑표).
- 정정: 손작성 .meta 생성 설계(Case 24)는 Unity 6 실증(Case 25)으로 신뢰 불가 — importer API 경로만 남는다.
- 후속(HD 경로): 순서가 다르다 — 매트 → 프루닝 → 정수 축소(kcentroid) → 축소 뒤 32색 팔레트+binarize+아웃라인 → 게이트 → 납품 3종(Case 73).
## Related
- [[chroma-key-unmix]] — ① 크로마키 3패스의 계약과 한계
- [[k-centroid]] — ②③④ 스냅·k-centroid·팔레트 락·아웃라인의 결정론 계약
- [[quality-gates]] — G1~G8 판정과 조치
- [[sprite-gen-gates]] — 참조 구현의 게이트와 매핑표
- [[unity-deliverable]] — 납품 3종의 저장 계약
- [[unity-importer-api]] — Unity 6에서 신뢰되는 임포트 경로
- [[curation-sidecar]] — 굽기가 읽어 적용하는 프레임 선택·순서의 소유자
- [[matte-flood-limits]] — HD 경로의 매트 한계와 내보내기 순서
- [[assetsmith-m1]] — 이전 마일스톤
## Grounding (References)
- [[2026-12-10]] — Case 20, 21, 22, 23, 24, 25 · hash:e58307c, hash:d3d9c6b, hash:93f89b5, hash:92a8b04, hash:074424e, hash:3c3aa35
- [[2026-12-13]] — Case 73 · hash:4229f26
