---
status: active
description: "참조 구현 sprite-gen의 게이트와 QA 지표 중 무엇을 어떻게 옮겼고 무엇을 옮기지 않았는가"
tags: [concept, gates, qa, sprite-gen]
aliases: [sprite-gen 게이트 조사, sprite-gen QA, 걷기 QA 임계값]
created: 2026-12-13
confidence: 3
---
# sprite-gen-gates
sprite-gen v4.4.0(Apache-2.0, 참조 전용)의 게이트·QA를 조사해 칸반에 반영한 기록이다. 배경 제거는 alpha matting에서 크로마키 3패스로 바꿨고 G1~G7은 매핑표를 먼저 그렸다 — sprite-gen G번호와 우리 G번호는 다른 체계다.
## First Principles
- 두 G 체계를 섞지 않는다 — sprite-gen G2~G8과 이름이 충돌해 매핑표를 선작성했다(Case 9).
- 생성 백엔드는 이식 대상이 아니다 — sprite-gen은 외부 API 전용(로컬 Diffusion 지원 없음), 옮기는 것은 프롬프트 문법·후처리·QA 지표뿐이다. 이 프로젝트는 외부 API 금지·전부 로컬이 확정 규칙이다(Case 52·84).
- 원본 해상도의 임계를 다운스케일 결과에 그대로 쓰지 않는다 — 40은 512px 관측에서 왔고 32px 스냅에서는 걷기 전부가 40 미만이었다(Case 46).
- 프롬프트 상수는 원문 그대로 재사용 금지 — 자체 문구로 재작성하되 구조(불릿 구성·금지선)는 참조(Case 16).
## Details
**1차 조사 → 칸반 8건(Case 9 — card edit 7건 + card new 1건)**
- 품질 게이트 G1~G7: 매핑표 선작성 지시. inspect/score 분리(측정·판정 분리, 100점 감점제 pass ≥90), dHash 실루엣 min 0.55·RGB 히스토그램 교집합·바닥행 일치 ≤1px·고립 픽셀 검사 후보.
- 배경 제거: alpha matting → 크로마키 3패스(하드컷 거리 96 + painted-key 경계 실측, 소프트 언믹 프린지 4px/in-band ≤2, 내부 스플 ≤0.5% 디필).
- 생성 재시도 정책: bounded 보정 루프(max-passes 3 참고, best-candidate 보존). 보정 힌트는 프롬프트 문장으로 생성.
- T4/T5 지시서: contact↔passing 차이 ≥40%·motion presence ≥0.01 검사 — contact 0.4는 뒤에 기각됐다(아래 정정).
**2차 심층 조사(Case 16)**
- 감점 공식(-35-10n/-13/-3/-12/-10), 합격 = row별 AND ≥90 + error 0. 측정 정의(dHash 흰배경 합성·64bin·motion 0.01).
- 측정 후 기본화·named, not judged·시간 일관 정량(centroid jitter·인접 dHash).
**우리 G와 sprite-gen의 매핑(gates.rs 머리 주석)**
| 우리 것(계획 §4.3) | sprite-gen |
|---|---|
| G1 시트·그리드 정합 | pixel-draw G1(grid parsed whole) + qa rows |
| G2 pixel_size GCD ≥ pitch | 대응 없음 — extract 그리드 crosscheck 경고와 같은 신호군 |
| G3 알파 위생(haze·고립) | pixel-draw G5(stray pixels) + pixel-draw G3(alpha verdict) 부분 |
| G4 프레임 bbox 정합 ≤1px +바닥행 | pixel-draw G6(same bottom row, height spread ≤1, no duplicates) |
| G5 프레임 수 expected==found | qa inspect rows(expected vs found) |
| G6 팔레트 ≤32/프리셋 | pixel-draw G2(palette limit + off-palette) |
| G7 Unity .meta | 대응 없음 — meta 생성기 카드로 이월 |
| G8 타일 이음새(T6) | pixel-draw G4(tile seam, warning) — T6에서 구현 완료, T7은 같은 함수 재사용 |

**걷기 QA 임계값(Case 84 — 소스 file:line 근거, 실행 실측이 아님)**
- 스탠스 검증: 고유 포즈 ≥3, 발 baseline 수직이동 ≤1px, 면적 변화 ≤1.25배, 순이동 ≥1px, RMSE ≤ max(0.5, ptp×0.1). 스팬 간 속도 불일치 >25% → needs-review. `NEAR_SILHOUETTE_IOU = 0.98`, `STEP_RATIO_MAX 0.85`.
- 권고 ⑦의 게이트값(contact 비율 0.4·dHash 0.55·motion_presence 0.01·min_used_pixels ⌈√(w·h)⌉)은 sprite-gen G번호다.
- 옮기지 않은 값: 공유 팔레트 기본 48은 sprite-gen 값 — 프로젝트 포팅은 행 공유 팔레트 ≤32.
- 정정: contact 비율 0.4(Case 9 지시)는 32px 스냅 걷기 9장 전부를 오경보해 GAIT_DIFF_WARN 40→15로 보정됐다(Case 46).
- 정정: 배경을 단일 키색으로 강제(권고 ⑧)는 T1 프롬프트 강화가 0/18 usable으로 기각 — 매트 폴백(T4 6/6)이 채택 권고(Case 84 비고).
**크게 생성 → 결정론 축소(Case 52)**
- 여백 9.4%는 칸 크기마다 같은 비율(256 → 24px, 128 → 12px), `CELL_SIZE_DEFAULT = 256`. crown 19%/floor 81% 레이아웃 가이드 → 캐릭터 세로 점유 ~62%.
- 프레임 수: 단순 동작 4, 6이 상한, 9·12 금지. 축소 비율은 행당 하나. LANCZOS 직접 축소 금지.
- register_row_frames 상체 65% 알파 겹침 최대화 정수 시프트: 지터 σ 27.2px → 0.2px.
- raw 링크 주의: sprite-gen-gates 링크는 raw에 16건이고 Case 28(런타임 핸들)·29(LoRA 확보)·30(T4 라이브)처럼 본문과 무관한 태그가 섞여 있다.
## Related
- [[quality-gates]] — 우리 G1~G8의 판정·조치
- [[pixel-unfake]] — 포팅한 후처리 파이프라인
- [[inspect-score-separation]] — 측정과 판정의 분리
- [[chroma-key-unmix]] — alpha matting을 대체한 배경 제거
- [[assetsmith-m2]] — 포팅이 들어간 마일스톤
## Grounding (References)
- [[2026-12-10]] — Case 9, 16 · hash:05525d8
- [[2026-12-12]] — Case 46, 52
- [[2026-12-13]] — Case 84 · hash:a8d09e2
