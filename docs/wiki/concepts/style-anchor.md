---
status: active
description: "Kenney 애셋을 생성 참조로 주입하는 스타일 앵커 — dHash·팔레트 거리 지표와 참조만 바꾼 대조군 실측"
tags: [concept, style-anchor, comfyui, kenney]
aliases: [스타일 앵커, style_anchor, 스타일 참조 주입]
created: 2026-12-13
confidence: 4
---
# 스타일 앵커 주입과 A/B 대조군 (style-anchor)

Kenney 선별 애셋을 T3 레퍼런스로 주입하면(denoise 0.5) 팔레트 거리가 줄어든다 — 참조 이미지만 바꾼 대조군에서 grass 앵커 84.9 대 다른 참조 평균 152.7(−44.4%). 지표는 dHash 64비트와 팔레트 거리 두 개이고, 앱 연결은 열린 카드다.

## First Principles
- 색조 스타일은 팔레트 거리로 잰다. dHash 는 구조(루미넌스 그라디언트) 비슷함과 콘텐츠 오염 감시에 쓴다.
- 스타일만 따라야지 객체 복제는 실패다 — dHash 유사도 ≥75% 면 앵커 콘텐츠 복제를 의심한다.
- A/B 는 참조 이미지만 변수로 한다. 템플릿·프롬프트·시드·denoise 가 다르면 인과를 분리할 수 없다.
- 단색 이미지의 dHash 는 전부 0 이라 유사도 100% 로 나온다 — 그라디언트·텍스처 픽스처가 필수다.

## Details

### 지표와 판정 (Case 41)
- dHash: 9×8 그레이스케일 → 인접 수평 비교 → 64비트. 동일 그라디언트 100%·반전 0%·단색은 전부 0.
- 팔레트 거리: 4비트 양자화 히스토그램 상위 N색의 양방향 최근접 유클리드 평균.
- A/B 판정: 앵커 유사도 > 기준선 && 팔레트 거리 < 60 → "스타일 일관성 향상".
- 검증 범위: style_anchor.rs 4테스트는 합성 픽스처. 라이브 A/B 는 `cargo test live_style_anchor_ab -- --ignored --nocapture`.
- 동반: queue.rs sqlite 를 kenney_indexer::app_data_dir 경유로 통합(2곳 CWD 의존 일관화).

### 1차 A/B — 템플릿이 달랐다 (Case 42)
- without = t1_icon(텍스트 전용) / with = t3_master_still_ref(denoise 0.5) + 32² grass 참조. 단일 시드·단일 앵커.

| 지표 | without | with | 변화 |
|---|---|---|---|
| 팔레트 거리(앵커↔생성물) | 102.8 | 84.9 | −17.4% |
| dHash 유사도(앵커↔생성물) | 57.8% | 45.3% | −12.5%p |
| shared 팔레트 크기 | 8 | 8 | 동일 |

- 팔레트 거리 감소로 색조 전이는 보였으나, without 와 with 의 템플릿이 달라 img2img 경로 자체의 효과와 분리되지 않았다.
- 정정: 1차 A/B 의 −17.4% 는 인과 근거로 쓸 수 없다(리뷰어 판정 — 혼입 변수 4종). 인과 근거는 Case 43 대조군이다.
- 부수 실측: 총 생성 시간 ~93s(2회 생성 + 처리). 32² 참조라 t3_ref 가 32² 출력을 낳는다 — 출력 크기는 참조를 따른다.

### 대조군 — 참조 이미지만 변수 (Case 43)
- live_style_anchor_controlled: 동일 t3_ref·동일 프롬프트·시드 42000·denoise 0.5, 참조 3종, grass 앵커 기준 팔레트 거리.

| 참조 | grass 팔레트 거리 | dHash 유사도 | 오염 |
|---|---|---|---|
| B-grass 앵커 | 84.9 | 45.3% | false |
| A1-noise (무작위) | 132.2 | 51.6% | false |
| A2-shooter (파랑/은색) | 173.2 | 40.6% | false |

- B'(84.9) < A' 평균(152.7) → 앵커 인과 확인(−44.4% 거리 감소). overkey 는 전 참조 false — 스타일만 전이됐다.
- 노이즈보다 shooter 가 grass 에서 더 멀다(173 > 132) — shooter 의 색조가 grass 와 더 대비된다.
- dHash 유사도가 낮아지는 것(57.8% → 45.3%)은 실패가 아니다 — denoise 가 구조를 바꾸면 dHash 도 바뀐다.

### 템플릿 라우팅 (Case 42)
- 앵커 있음 = t3_master_still_ref(img2img)·없음 = t1_icon(텍스트 전용). 템플릿이 다르면 placeholder 세트도 다르다(t1 은 lora·width·height 필요, t3_ref 는 denoise·reference_image 필요). 라이브 테스트에서 라우팅을 잘못하면 1.58s 만에 pre-submission rejection (실측 3회).

### 앱 연결과 열린 카드 (근거: 칸반 카드 — 배정 Case 밖)
- 앱 연결은 아직 안 됐다. 열린 카드 스타일 앵커 앱 연결 (계획 §4.5 미구현 갭)(무소속 todo)의 노트: 구현은 style_anchor.rs 의 지표와 라이브 테스트에만 있고 그 모듈을 부르는 곳이 없으며 Tauri 명령도 없다. 계획 §4.5는 선택한 Kenney 이미지(1~5장)를 T3 레퍼런스로 주입하는 것.
- 열린 카드 dHash 임계 실측 보정(무소속 todo)의 범위는 gates.rs 의 DHASH_MIN 0.55 재보정이다 — 스타일 앵커 오염 문턱 75% 의 재보정은 이 카드에 적혀 있지 않다(미검증).

## Related
- [[single-variable-ab-control]] — 참조만 변수로 한 대조군
- [[kenney-assets]] — 앵커 후보 소재
- [[identity-drift]] — 스타일 일관성
- [[tune-from-measured-distribution]] — 임계는 실측으로
- [[character-sheet-quality]] — 시트 품질 지표

## Grounding (References)
- [[2026-12-11]] — Case 41, 42, 43 · hash:92f8f5d, hash:4b5382e, hash:0068886
