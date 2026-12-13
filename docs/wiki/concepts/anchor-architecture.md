---
status: active
description: "마스터 스틸 한 장을 신원 앵커 원본으로 두고 방향·걷기 단계가 2단계 앵커를 참조해 그리는 설계. 참조 경로는 2026-12-12 폐기되어 신원 이식이 필요할 때만 참조한다"
tags: [concept, t3, t4, t5, anchor, comfyui]
aliases: [앵커 아키텍처, 2단계 앵커, 신원 앵커, t3_master_still_ref, T3 참조 img2img]
created: 2026-12-13
confidence: 3
---
# 앵커 아키텍처 — 기본 한 장과 2단계 앵커 참조

기본 한 장(마스터 스틸, T3)을 신원 앵커 원본으로 두고 방향(T4)·걷기(T5)는 기본 한 장이나 1단계 앵커를 참조해 그리는 설계다. 2026-12-12 실전 투입에서 참조가 정체성과 화풍을 모두 고정해 사용자 의도와 충돌하자 참조 경로는 폐기됐고, 참조는 신원 이식이 필요할 때만 쓴다.

## First Principles
- 마스터 스틸은 T4/T5의 신원 앵커 원본이고 재생성 가능성이 계약이다 — 결과에 유효 파라미터 전체를 실어 뒤 단계가 소비한다(Case 15).
- 뒤 단계는 2단계로 그린다: 방향 앵커 → 액션 행. 기본 한 장(base)을 액션 행에 다시 붙이지 않는다(Case 9).
- 신원 고정은 레퍼런스 이미지 우선, 시드는 보조다(Case 9).
- 방향 검증은 경고성(기록 전용)이다(Case 9).
- 참조는 신원 이식이 필요할 때만 쓴다 — 정체성과 화풍을 함께 고정한다(Case 51).

## Details
### 참조 입력 — T3 변주 템플릿(Case 15)
- 템플릿 2개: `t3_master_still`(텍스트 전용)과 `t3_master_still_ref`(img2img: LoadImage→VAEEncode→KSampler, denoise 플레이스홀더 기본 0.55). 한 템플릿에 조건부 노드를 넣는 안은 기각.
- 라우팅: `reference_image`(로컬 파일 경로)를 params map에서 빼고 Rust가 `POST /upload/image`(multipart, overwrite)로 올린다. 응답 name을 LoadImage 입력으로 넣고 ref 변주로 자동 전환한다. 엔진은 무변경.
- 계약: 텍스트 변주에 reference_image를 주면 unused 거부, ref 변주에 빠뜨리면 missing 거부.
- 함정: 프론트는 항상 width/height를 보내므로 ref 라우팅 시 제거 필수 — latent 크기는 레퍼런스에서 온다(시험 `t3_ref_rejects_dimensions_it_cannot_use`).
- 실증: `node 3 denoise: 0.55`·status success.
- IP-Adapter는 M3 앵커 아키텍처에서 재검토하기로 했다 — 실측 없음(미검증).

### 2단계 앵커 — T4/T5 지시서(Case 9·16)
- 흐름: 기본 한 장 → 1단계 방향 앵커 → 앵커를 참조한 액션 행.
- 프롬프트 상수는 sprite-gen 원문을 그대로 재사용하지 않는다 — 자체 문구로 재작성하고 불릿 구성·금지선 구조만 참조한다.
- Review 화면 계약에 앵커 상태 2계급(pending/broken)이 있다.
- 상태: 지시서 단계의 설계다. Case 9는 적용 효과 미검증, Case 16은 적용 효과 3/5(구현 전).

### 실전 비교 — 경로 A vs B(Case 50)
ToySurvival 기사(은색 갑옷·빨간 깃털·대검·방패) 걷기 시트. 참조 입력은 knight_0 크롭 859×674.

| 경로 | 흐름 | 시드 | 판정 |
|---|---|---|---|
| A 원본 직접 | knight_0 → T5 | 101~106 | 6/6 pass |
| B 화풍 이동 | knight_0 → T3 참조 img2img(denoise 0.55) → T5 | 201~206 | 6/6 pass |

- 12/12 pass·등록 오차 0~1px·생성 실패 0. 496s(T3Ref 1+T5 12).
- B가 구조적으로 더 안정 — 4방향 구분·몸 변화가 고르다. A는 원본 화풍(어두운 톤·진한 깃털)을 그대로 유지 — 취향 갈림 지점.
- 공통 한계: back(4행)은 몸 변화가 약하다 — 대형 머리 깃털가 후면 실루엣을 지배한다.
- 시드 추천: 1순위 B-204(min 42)·2순위 A-101(min 42)·3순위 A-104. 하위는 A-103(4행 소실)·A-102(4행 f1 빈 프레임).
- walk_status는 전 장 best-effort — pass 승격은 사용자 육안 확인 뒤.

### 참조 경로 폐기(Case 51)
- 사용자 판정: "원본 캐릭터는 그 자체가 픽셀아트 결과물인데 캐릭터 크기가 너무 작게 나온 것 같다." 참조 기반 경로 A·B는 폐기, 텍스트 전용으로 전환. 목표는 프레임당 캐릭터 높이 200px+(원본 knight_0 678px 감안).
- 이유: 참조 이미지가 정체성과 화풍을 모두 고정해 사용자 의도(새 캐릭터·크기)와 충돌한다.
- 정정: 참조는 신원 이식이 필요할 때만 쓴다. 텍스트 전용 결과(칸 크기별 캐릭터 높이)는 [[t4-direction-hd]].

## Related
- [[t4-direction-hd]] — 방향 단계. 앵커 참조를 쓰다 참조 폐기 뒤 텍스트 전용으로 간 경로.
- [[workflow-template-engine]] — T3 ref 변주를 지탱하는 계약(미사용 파라미터 거부).
- [[identity-drift]] — 기본 한 장에서 나머지 프레임을 파생시키는 원리의 근거.
- [[lora-4walk]] — 구 T5 걷기 경로의 4walk(합성 기사 min-gait 16~35, Case 50).
- [[model-selection]] — 참조 폐기 뒤 텍스트 전용 'pixel art warrior' 전환.
- [[comfyui-api]] — `POST /upload/image` 업로드 경로.

## Grounding (References)
- [[2026-12-10]] — Case 9, 15, 16 · hash:a005e7e
- [[2026-12-12]] — Case 50, 51 (인용할 해시 없음)
