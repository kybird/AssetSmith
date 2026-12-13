---
status: active
description: "픽셀 스냅·k-centroid 축소·행 공유 팔레트·1px 아웃라인의 Rust 포팅 결정론 계약"
tags: [concept, m2, pixel-snap, palette]
aliases: [픽셀 스냅, 팔레트 락, 1px 아웃라인, pixel_snap_report]
created: 2026-12-13
confidence: 3
---
# k-centroid
pixel-unfake 파이프라인을 src-tauri/src/pixel.rs로 포팅한 계약 — 격자검출 → 균일도 위상 → 질량 스냅 → 2-means → 공유 팔레트 → binarize(+프리셋 kcentroid 축소) → 1px 아웃라인. 스냅·팔레트는 품질 게이트 G1·G2·G6의 입력이고(M2의 심장) 아웃라인은 G4의 전제다.
## First Principles
- 정수 산술 원칙으로 포팅한다 — k-centroid는 정확 수학, float은 언믹/디필 해 하나(Case 9·16·20).
- round_half_even 필수 — python round 호환. Rust round는 half-away라 계약 트랩(Case 21).
- int 절단·거리 제곱합 i64·first-win tie(tie는 최저 슬롯)·정렬 벡터로 삽입순서 제거(Case 20·21).
- 계약 수치는 픽스처가 따른다 — 픽스처가 계약 바에 못 미치면 고칠 것은 픽스처다(Case 21).
## Details
**스냅 내부 순서(Case 21 — pixel.rs 52 tests passed)**: 격자검출 → 균일도 위상 → 질량 스냅 → 2-means → 공유 팔레트(≤32) → binarize (+프리셋 kcentroid 축소). 커맨드 `pixel_snap_frame`.
- ① 정수 pitch 검출: 에지 4채널 |Δ|>96·stride 2·점수=격자선 집합 비율−|잉여집합|/p·문턱 0.2 미만 1 폴백. 실측 8/16/32 전부 검출(런방식 2px 사고 재발 없음).
- ② 위상: _best_phase 64위상 셀 균일도 실측 — 셀 편차를 정수 항등식 n·Σ|v−m| = 2·(s·C_lo − n·S_lo)로 계산, float은 셀당 나눗셈 하나. 히스토그램 위상(_grid_phase)은 기각.
- ③ 질량 스냅 ±pitch/3·슬리버 가드 0.6×pitch·단조 위반 시 등간격 복귀.
- ④ kcentroid: 루마 299/587/114 min/max first-win·반복 3회·tie d0<=d1→0·정수합//개수·detail_bias 40%/70000/50000. _dominant_block_color의 detail_bias 다크 점유 ≥0.40(Case 9).
- ⑤ median-cut 행 공유 팔레트 ≤32 + 최근접 재매핑 — 디더링 부재 자체가 결정적 1:1. 실측 팔레트 ≤32·무디더(모든 출력 픽셀 ∈ 팔레트).
- ⑥ binarize 128. ⑦ register_row_frames(상체 65% int 절단·dx±8/dy±3·strict > first-win = 최소 dy·dx·frame0 시프트 0).
- 리샘플은 정수배 NEAREST 뿐(픽셀 혼합 없음). premultiplied 통합 리샘플은 밝은 림+키 유령 결함이 3회 재발견돼 기각.
- 픽스처 진실 1: detail_bias 픽스처를 어두운 25%로 만들면 계약 바(40%) 미달로 다수결이 이긴다 — 44%로 고쳐 통과.
- 픽스처 진실 2: 32px 블록 320px 소스의 논리 크기는 10×10. 프리셋 게이트는 논리 크기 ≤ 프리셋이고 축소 경로(preset 8 → kcentroid)는 별도 단정.
**1px 아웃라인(Case 22) — 팔레트 락·binarize 이후 최종 단계**
- 경계 픽셀(불투명 + 4-이웃에 투명/프레임 밖)의 목표 루마 = 인접 불투명 이웃의 평균 루마 × (1−0.62), 하한 3000 클램프(flat black 금지). 자기 RGB 방향은 유지, factor 1.0 캡으로 어둡게만 한다.
- 사전 스냅샷 2단계: 인접 평균 계산과 절단 처치가 같은 원본 스냅샷을 읽는다 — 1단계 구현에서는 경계 순회 순서가 결과를 바꿨다(이미 어두워진 이웃을 이웃 평균이 다시 읽음).
- 잠긴 팔레트(≤32)는 이 패스가 만지지 않는다 — 경계 픽셀은 팔레트색의 채널별 절단 축소 유도색(부모 추적 가능). 비경계 픽셀은 팔레트색 불변.
- 아웃라인색을 팔레트 생성 입력에 넣으면 median-cut이 어두운 변형에 중심을 소모하고 재매핑이 경계를 다시 밝혀 상쇄된다 — 기각.
- 실측: 12×12 주체(210,90,60)의 경계 링 44px 전부 (79,34,22) = trunc(210×0.38)·trunc(90×0.38)·trunc(60×0.38), flat black 0, 내부 무변경. 참조의 자기 색 × keep은 부분 채택(절단 방식 유지, 루마 앵커만 인접 기반).
**G2 버그 — 픽셀 인덱스를 바이트 창으로 비교(Case 23)**
- 증상: `16px 블록 격자 픽스처에서 identical_run_gcd가 1을 반환 — 런이 1~2px로 기록됨`(기대 16).
- 원인: identical_run_gcd의 a·b는 픽셀 인덱스인데 비교 창을 바이트 인덱스로 잡음 — rgba[1..5]가 픽셀0의 RGB(20,20)·알파(255)·픽셀1의 R(20)을 가로질러 [20,20,255,20].
- 수정 전 `rgba[a..a + 4]` → 수정 후 `rgba[a * 4..a * 4 + 4]` + 함수 상단 인덱스 단위 계약 주석. 회귀는 16px 격자 픽스처 GCD 16 단정.
## Related
- [[pixel-unfake]] — 포팅 원본 파이프라인
- [[quality-gates]] — 스냅 결과를 받는 G1·G2·G4·G6
- [[chroma-key-unmix]] — 앞 단계(매트)의 정수 산술 계약
- [[assetsmith-m2]] — 전체 파이프라인 순서
- [[coverage-color-separate-resample]] — 정수배 NEAREST만 쓰는 이유
- [[fixture-below-contract-bar]] — 픽스처 진실 1의 교훈
## Grounding (References)
- [[2026-12-10]] — Case 9, 16, 20, 21, 22, 23 · hash:05525d8, hash:e58307c, hash:d3d9c6b, hash:93f89b5, hash:92a8b04
