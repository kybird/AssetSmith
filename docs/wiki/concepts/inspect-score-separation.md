---
status: active
description: "게이트의 측정(Inspect)과 판정(Score)을 분리하는 계약 — 판정을 낮춰도 측정 기록은 남는다"
tags: [concept, gates, qa]
aliases: [inspect/score 분리, 측정 판정 분리, INSPECT SCORE]
created: 2026-12-13
confidence: 3
---
# inspect-score-separation
품질 게이트는 측정(INSPECT)과 판정(SCORE)을 나눈다 — 측정은 순수 함수가 지표와 경고만 내고, 판정은 100점 감점표와 pass/warn/named/fail로 이름을 붙인다(src-tauri/src/gates.rs 계약 주석). 근거가 얇은 주제라 소스 계약 주석과 Case 본문에 있는 것만 적었다.
## First Principles
- INSPECT(측정)은 판정하지 않는다 — pure functions, metrics + warnings only, no judgment(gates.rs).
- SCORE(판정)은 측정값에 감점표를 적용해 등급을 매긴다 — 100점 감점제, pass ≥90(Case 9).
- strict=false는 VERDICT만 낮추고 기록(record)은 건드리지 않는다(gates.rs). 측정은 항상 수집되고 켜는 것은 호출자 판단이다.
- 판별 불가 결함은 판정하지 말고 이름붙여 보존한다 — named, not judged(Case 16).
## Details
**두 층의 내용(gates.rs 1~110행)**
- INSPECT 지표: dHash 실루엣 유사도(흰 배경 합성·그레이스케일·9×8 박스 축소, hamming/64), RGB 히스토그램 교집합(64 bins, 기본 꺼짐), motion presence(64×64, bar 0.01), centroid sigma(보고 전용, 감점 아님), 고립 불투명 픽셀, 반투명 잔존(0 < alpha < 128), identical-run GCD, 팔레트(고유 불투명 색/프리셋 밖 수).
- SCORE 감점표: 프레임수 불일치 −35 − 10×|found−expected|, error −13, warning −3, 무동작 −12, dHash 드리프트(<0.55) −10, 히스토그램 −10, clamp [0,100]. PASS = every row ≥90 AND zero errors.
- VERDICTS(우리 G1..G6 typed layer): pass/warn/named/fail + 조치 enum. Named는 판별 불가일 때, strict=false(기본)는 Fail을 Warn으로 강등한다.
**같은 원칙의 다른 적용**
- 측정 후 기본화(Case 16): 게이트는 측정이 분리력을 증명한 뒤에만 기본화한다 — jolt 게이트가 30테이크 중 16개를 잘못 재촬영시킨 사례.
- 큐레이션 지문(Case 27): 지문은 결과 픽셀이 아닌 입력 기반(FNV-1a 64)이다 — 결과 픽셀 해시 지문은 리샘플러 차이로 영구 불일치한다.
- 임계 보정(Case 46): gait 40은 512px 관측값이라 32px 스냅 걷기 9장 전부를 오경보했다 — GAIT_DIFF_WARN 40→15(걷기 최소행 분포 16~35 vs 정지 0).
**주의**
- 미검증: 측정과 판정을 한 함수에 섞으면 사람이 측정값만 보고 다른 결론을 낼 수 없다는 서술 — raw와 gates.rs 어디에도 근거가 없어 계약으로 적지 않는다.
- 참고(Case 82): 관절 검출 신뢰도 c=1.000인 18/18에서도 양고반은 어긋났다 — 신뢰도 점수와 위치 정확도는 별개다.
## Related
- [[quality-gates]] — 이 분리가 들어 있는 게이트 표
- [[named-not-judged]] — Named 판정의 원칙
- [[curation-sidecar]] — 입력 기반 지문
- [[sprite-gen-gates]] — 원본 inspect/score의 임계값
## Grounding (References)
- [[2026-12-10]] — Case 9, 16 · hash:05525d8
- [[2026-12-11]] — Case 27 · hash:a09d479
- [[2026-12-12]] — Case 46
- [[2026-12-13]] — Case 82 · hash:8197a6f
