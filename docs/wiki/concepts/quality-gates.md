---
status: active
description: "AssetSmith 품질 게이트 G1~G8의 판정·조치 계약과 자동 검사가 못 보는 사각"
tags: [concept, m2, gates, qa]
aliases: [품질 게이트, G1~G8, GateOutcome]
created: 2026-12-13
confidence: 3
---
# quality-gates
품질 게이트(src-tauri/src/gates.rs)는 sprite-gen QA를 포팅한 M2 판정 코어다 — 측정(INSPECT)과 판정(SCORE)을 분리하고, 우리 G1~G8은 pass/warn/named/fail 판정과 조치 enum으로 낸다. 기본 strict=false라 실패는 Warn으로 낮아지고 조치는 기록만 된다.
## First Principles
- 게이트 실패는 조용히 폴백하지 않는다 — 모든 fail은 이름 붙은 조치를 가진다(No Silent Fallback).
- strict=false는 VERDICT만 낮추고 기록은 그대로 둔다 — 측정이 분리력을 증명한 뒤에만 기본화한다(jolt 게이트가 30테이크 중 16개를 잘못 재촬영시킨 사례).
- 판별 불가 결함은 판정하지 말고 이름붙여 보존한다(named, not judged).
- 두 G 체계를 섞어 쓰지 않는다 — sprite-gen G번호와의 매핑은 sprite-gen-gates에 있다.
## Details
**게이트 표(gates.rs GateId·함수 주석)**

| 게이트 | 판정 조건 | 실패 조치 |
|---|---|---|
| G1 시트·그리드 정합 | 프레임 크기가 전부 동일 | Reslice |
| G2 pixel_size GCD | 동일 런 길이 GCD ≥ 논리 pitch. pitch 힌트 <2 또는 단색 프레임이면 Named | SnapRetry |
| G3 알파 위생 | 고립 불투명 픽셀·binarize 후 반투명 잔존이 0 | Cleanup |
| G4 프레임 bbox 정합 | solid-alpha bbox가 frame 0과 ≤1px + 바닥행 차 ≤1px. 프레임 <2이면 Named | Regenerate |
| G5 프레임 수 | found == expected | Regenerate |
| G6 팔레트 준수 | 고정 프리셋이면 밖 색 0, 자동이면 ≤32색 | Repalette |
| G7 Unity .meta 유효성 | 캔버스 2^n·internalID 유니크/비영·rect 커버리지 | Regenerate(meta 재생성) |
| G8 타일 이음새 | 이음새 연속성(seamless). strict=false 기본 Warn | Regenerate(seamless 재합성) |

- 판정: Pass / Warn / Named{reason} / Fail. 조치의 실행(재생성 호출 등)은 파이프라인 통합 카드 소관 — 게이트는 결정까지만.
**감점표(sprite-gen qa/score.py 그대로, SCORE 층)**
- 프레임수 불일치 −35 − 10×|found−expected|, error 1개 −13(경고보다 4.3배 — 즉시 불합격 요인), warning 1개 −3, 무동작(expected>1) −12, dHash 드리프트(<0.55) −10, 히스토그램(<min, 켜졌을 때만) −10, clamp [0,100].
- 합격 = 모든 row ≥90 AND error 0(평균 아님). 히스토그램 교집합은 기본 꺼짐 — 측정은 항상 수집, 켜는 것은 호출자 판단.
**버그·보정·사각**
- G2 바이트 창 버그: identical_run_gcd의 a·b는 픽셀 인덱스인데 비교 창을 바이트 인덱스로 잡았다 — 모든 인접 창이 달라 런이 1~2px로 기록됐다. 수정 전 `rgba[a..a + 4]` → 수정 후 `rgba[a * 4..a * 4 + 4]`.
- 증상: `16px 블록 격자 픽스처에서 identical_run_gcd가 1을 반환 — 런이 1~2px로 기록됨`
- gait 임계 보정(Case 46): GAIT_DIFF_WARN 40 → 15. 걷기로 육안 확인된 9장의 최소행 gait 분포 16~35가 전부 40 미만이었다(오경보 9/9). 15는 걷기 최저 16 아래 마진 — 정지 표본 1장뿐이라 분리력은 본 표본 안에서만 증명.
- 증상: `걷기로 육안 확인됐는데 전 행 gait_warn(40% 미만)`
- 사각 1 — 클로즈업은 자동 지표 밖(Case 46): 시드 2·12의 1행 머리 클로즈업(전신 아님, 다리 없음)이 gait·presence 정상 범위(8~9%)로 나왔다. 육안만 잡았다.
- 사각 2 — 칸 불투명도 pass(Case 70): 보행·정렬 검사는 프레임이 서로 다르기만 하면 통과한다 — 배경이 남아 있어도 검은 실루엣은 움직이므로. 4행 전부 `"verdict": "pass"`, 투명 픽셀 33.8%(칸 바깥 여백만).
- 사각 3 — 방향 디텍터 inconclusive(Case 30): 중앙 정렬 스프라이트는 알파 무게중심 쏠림이 없어 좌우 판독 불가 — 라이브 2회 연속 4/4 inconclusive.
- HD 프레임(Case 88): t5 gait 판정 judge_row는 알파 마스크(α≥128) 기반이라 불투명 HD 프레임에서 마스크가 프레임 간 동일했다.
- 증상: `presence 0·max_pair 0·experimental`(프레임이 분명히 다른데도) — 1차 실측 4행 전부.
- 처방: `walk_cnet::judge_row_hd` — 네 코너 평균색과의 색 거리 >48로 주제 마스크, 같은 판정식(3종 어휘·15% 경보·1% presence). 비네트 강한 시트에서 48 문턱 재검증은 미검증.
- raw 링크 주의: quality-gates 링크는 raw에 2건(Case 26·70)이고 그중 Case 26(빌드 재검증 누락)은 일반 태그다 — 본문은 커밋 추가마다 빌드 3종(check/test/tsc) 재실행 계약이지 G1~G8 판정이 아니다.
## Related
- [[sprite-gen-gates]] — 참조 구현의 게이트와 매핑표
- [[inspect-score-separation]] — 측정과 판정의 분리
- [[named-not-judged]] — Named 판정의 원칙
- [[gate-before-optimize]] — 게이트 먼저, 최적화 나중
- [[chroma-key-unmix]] — 칸 불투명 사각의 원인 후보
- [[k-centroid]] — G1·G2·G6의 입력이 되는 스냅·팔레트
## Grounding (References)
- [[2026-12-10]] — Case 16, 23 · hash:05525d8, hash:92a8b04
- [[2026-12-11]] — Case 26, 30 · hash:42d02c5, hash:9b71fa4
- [[2026-12-12]] — Case 46, 70 · hash:f69d006, hash:8e151a6
- [[2026-12-13]] — Case 88 · hash:a8d09e2
