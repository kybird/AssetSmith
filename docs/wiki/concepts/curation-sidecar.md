---
status: active
description: "큐레이션 사이드카의 소유권 계약과 입력 기반 2층 세대 지문"
tags: [concept, m2, review, curation]
aliases: [큐레이션 사이드카, curation.json, 세대 지문 2층]
created: 2026-12-13
confidence: 3
---
# curation-sidecar
Review 큐레이션은 추출된 프레임 PNG를 건드리지 않는 선택적 비파괴 사이드카(curation.json)다. 선택·순서·보관·복제·변형은 사이드카가 소유하고 굽기(Unity 납품물)가 읽어 적용하며, 낡음 판정은 결과 픽셀이 아니라 입력 기반 지문 2층으로 한다.
## First Principles
- 프레임 PNG는 절대 재작성하지 않는다 — 큐레이션 결정은 사이드카를 고쳐 언제든 되돌린다(src-tauri/src/curation.rs 모듈 계약, Case 9).
- 지문은 입력 기반이다 — 결과 픽셀 해시는 리샘플러 차이로 영구 불일치를 만들어 금지된다(Case 27).
- 세대 지문은 프레임 세대의 정체성이지 원료 세대가 아니다(Case 27).
- 저장은 조용한 덮어쓰기가 아니라 409 계약으로 세대를 확인한다(curation.rs 모듈 계약, Case 16).
## Details
**소유권과 API 계약(curation.rs 모듈 주석 1~19행, Case 16)**
- 사이드카 소유: 채택(selected)/표시 배열(order)/보관함(deleted)/복제(clones)/변형(transforms 7키). Case 16의 상태 6계약은 transforms 7키 단일 행렬·selected/order·보관함/복제/unlinked·표시 vs 굽기·입력 기반 지문 FNV-1a·검출 서버/워프 미러.
- API 5계약(Case 16): 409 세대 에코·행별 접두 구제·busy 표준형·락 500/503·소유 필드 이월. 저장 POST는 로드 시 받은 run_revision을 에코해야 하고 불일치하면 Revision 오류(409 계약) + reload 안내다.
**지문 입력(Case 27)**
- run_revision = run.json + frames/manifest.json 바이트 + 캐노니컬 프레임의 경로·크기·mtime(FNV-1a 64). inputs/ 원료 파일은 여기에 없다.
- 행 접두 구제: state_revision 세그먼트 = 원료 내용·프레임 수·셀 기하의 함수. 리롤 후 재추출된 행만 state_revision이 바뀌고 못 건드린 행은 접두가 살아 선택이 유지된다.
- 함정: 행 원료(inputs/<state>.png)를 리롤만 하면(프레임 재추출 없이) fast-path가 그대로 통과해 아무 행도 드롭되지 않는다. 원료 변경은 재추출이 프레임을 다시 쓸 때 비로소 세대 변화로 관측된다.
- 초판 실패: `curation::tests::rerolled_input_drops_only_that_row` (dropped=[] 기대 ["walk"]).
- 시험은 실제 파이프라인 순서(리롤 → 재추출 → 로드)로 써야 한다. 수정 후 17 curation 테스트 전부 통과.
**범위(Case 9)**
- Review 큐레이션 화면 카드는 신규 생성 뒤 M2 편입(scope-amend): 비교 뷰(수평/수직/오니언스킨)·비파괴 사이드카·재추출 후 선택 유지(리비전 409 계약). 계획 §4.6 Review 화면이 보드에 누락돼 있었다.
## Related
- [[inspect-score-separation]] — Case 27이 함께 가리킨 원칙(측정과 판정 분리)
- [[named-not-judged]] — 판정 대신 이름 붙여 보존하는 원칙
- [[studio-integration]] — Review 화면
- [[unity-deliverable]] — 사이드카를 읽어 굽는 납품물
## Grounding (References)
- [[2026-12-10]] — Case 9, 16 · hash:05525d8
- [[2026-12-11]] — Case 27 · hash:a09d479
