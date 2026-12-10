---
title: Review 큐레이션 화면
status: todo
ordinal: 33000
created: 2026-12-10
milestone: M2 후처리·게이트·Unity 출력
---

## Goal
<!-- kanban:goal:begin -->
채택/기각·비교·루프 미리보기 큐레이션 화면을 갖춘다
<!-- kanban:goal:end -->

## Acceptance Criteria
<!-- kanban:ac:begin -->
- [ ] #1 비교 뷰(수평/수직/오니언스킨)에서 채택·기각이 큐레이션 사이드카에 비파괴 저장된다
- [ ] #2 재추출 후에도 선택이 유지된다(리비전 낙차 방지)
<!-- kanban:ac:end -->

## Plan

## Notes
- 2026-12-10T23:00+09:00 — 범위 변경: 마일스톤 'M2 후처리·게이트·Unity 출력' 소속 추가 — sprite-gen 조사 반영(사용자 지시 2026-12-10): 계획 §4.6 Review 화면이 보드에 누락. 큐레이션 웹뷰(비교·사이드카·409 리비전 계약)가 검증된 설계 근거
- 2026-12-10T23:59+09:00 — 설계 계약(2차 조사 D 2026-12-10 — sprite-gen 큐레이터 이식 목록): [API] ① 저장 POST에 로드 시 받은 세대 지문 에코 → 불일치 시 **409 + reload 안내**(조용한 덮어쓰기 금지) ② 세대 지문은 2층 — 런 전체 fast-path + **행별 접두 일치 구제**(한 행 재생성돼도 다른 행 선택 생존) ③ busy 응답 표준형 {error,busy,progress} — 긴 재계산 중 빈화면 대신 진행률 ④ 락 보유=in-flight은 503('재추출 진행 중'), corrupt와 구분 ⑤ 소유 필드 이월 — 엔진 소유(frozen 등)는 클라가 몰라도 이월, 뷰 authoring 필드는 '생략=건드리지 않음'(생략을 삭제로 오독 금지). [상태] ⑥ 비파괴 사이드카 transforms 7키(rotate 도·CCW+/scale/dx,dy 셀픽셀/shx,shy/flipX) — **행렬 정의 단일 소스를 굽기와 프리뷰가 공유** ⑦ selected(재생 멤버십)와 order(표시 배열) 분리 — compose는 selected만 읽음 ⑧ 거부=보관함(deleted, 굽기 제외)·복제=clones(원본 rect 공유, 텍스처 0추가)·unlinked(독립 편집) ⑨ 표시 렌즈와 굽기 변종 분리 — 표시 전용 상태는 저장 금지 ⑩ 지문은 **입력 기반**(variant·요소 지문, FNV-1a 동기 해시) — 결과 픽셀 해시는 리샘플러 차이로 영구 불일치 ⑪ 검출은 서버 1회·워프만 클라 미러 — 미러 없는 기능은 원본+경고, **파일 내보내기는 중단**. [UX] ⑫ 2존(시퀀스/후보풀) — 카드 위치가 곧 선택, 순수 클릭 무동작 ⑬ stale 배지 3종(미굽음/저장실패 배너/세대 드롭 행 배너 — 조용한 소실 금지) ⑭ 앵커 핀: 기본=재생 첫 인스턴스(0 아님), stale 재클릭=명시 repin만 풀림 경로 ⑮ 범위 밖 값은 클램프 대신 loud reject + 화면 통지. 참조: serve\serve_curation.py, curate\curation.py, serve\curator\*.js
- 2026-12-11T00:01+09:00 — 보강(2차 조사 A 2026-12-11): ① **표시 계약 4요소** — 베이스 참조 행·생성재료 칩·픽셀 격자 토글·원본화질 토글. '데이터가 있는데 누뷰에 없으면 깨진 뷰다' — 뷰 기동 시 4요소 충족 여부 self-report ② 앵커 오류 2계급 — pending(추출 미완료, 정상 진행) vs broken(재지정 필요) — 뷰는 pending을 실패로 색칠 금지 ③ 대화 상자 3종만 — 누락 선택 질문(라벨)/불가 질문(고정 문구+선택지)/'기본값 저장?'(승인 후 저장, 프롬프트·경로·창작물은 절대 기본값 아님) — 나머지는 파이프라인이 자체 해결. 참조: docs\run-contract.md §3, user-workflow.md

## Handoff

## Result
