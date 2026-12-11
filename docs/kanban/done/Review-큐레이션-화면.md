---
title: Review 큐레이션 화면
status: done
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
- [x] #1 비교 뷰(수평/수직/오니언스킨)에서 채택·기각이 큐레이션 사이드카에 비파괴 저장된다
- [x] #2 재추출 후에도 선택이 유지된다(리비전 낙차 방지)
<!-- kanban:ac:end -->

## Plan

## Notes
- 2026-12-10T23:00+09:00 — 범위 변경: 마일스톤 'M2 후처리·게이트·Unity 출력' 소속 추가 — sprite-gen 조사 반영(사용자 지시 2026-12-10): 계획 §4.6 Review 화면이 보드에 누락. 큐레이션 웹뷰(비교·사이드카·409 리비전 계약)가 검증된 설계 근거
- 2026-12-10T23:59+09:00 — 설계 계약(2차 조사 D 2026-12-10 — sprite-gen 큐레이터 이식 목록): [API] ① 저장 POST에 로드 시 받은 세대 지문 에코 → 불일치 시 **409 + reload 안내**(조용한 덮어쓰기 금지) ② 세대 지문은 2층 — 런 전체 fast-path + **행별 접두 일치 구제**(한 행 재생성돼도 다른 행 선택 생존) ③ busy 응답 표준형 {error,busy,progress} — 긴 재계산 중 빈화면 대신 진행률 ④ 락 보유=in-flight은 503('재추출 진행 중'), corrupt와 구분 ⑤ 소유 필드 이월 — 엔진 소유(frozen 등)는 클라가 몰라도 이월, 뷰 authoring 필드는 '생략=건드리지 않음'(생략을 삭제로 오독 금지). [상태] ⑥ 비파괴 사이드카 transforms 7키(rotate 도·CCW+/scale/dx,dy 셀픽셀/shx,shy/flipX) — **행렬 정의 단일 소스를 굽기와 프리뷰가 공유** ⑦ selected(재생 멤버십)와 order(표시 배열) 분리 — compose는 selected만 읽음 ⑧ 거부=보관함(deleted, 굽기 제외)·복제=clones(원본 rect 공유, 텍스처 0추가)·unlinked(독립 편집) ⑨ 표시 렌즈와 굽기 변종 분리 — 표시 전용 상태는 저장 금지 ⑩ 지문은 **입력 기반**(variant·요소 지문, FNV-1a 동기 해시) — 결과 픽셀 해시는 리샘플러 차이로 영구 불일치 ⑪ 검출은 서버 1회·워프만 클라 미러 — 미러 없는 기능은 원본+경고, **파일 내보내기는 중단**. [UX] ⑫ 2존(시퀀스/후보풀) — 카드 위치가 곧 선택, 순수 클릭 무동작 ⑬ stale 배지 3종(미굽음/저장실패 배너/세대 드롭 행 배너 — 조용한 소실 금지) ⑭ 앵커 핀: 기본=재생 첫 인스턴스(0 아님), stale 재클릭=명시 repin만 풀림 경로 ⑮ 범위 밖 값은 클램프 대신 loud reject + 화면 통지. 참조: serve\serve_curation.py, curate\curation.py, serve\curator\*.js
- 2026-12-11T00:01+09:00 — 보강(2차 조사 A 2026-12-11): ① **표시 계약 4요소** — 베이스 참조 행·생성재료 칩·픽셀 격자 토글·원본화질 토글. '데이터가 있는데 누뷰에 없으면 깨진 뷰다' — 뷰 기동 시 4요소 충족 여부 self-report ② 앵커 오류 2계급 — pending(추출 미완료, 정상 진행) vs broken(재지정 필요) — 뷰는 pending을 실패로 색칠 금지 ③ 대화 상자 3종만 — 누락 선택 질문(라벨)/불가 질문(고정 문구+선택지)/'기본값 저장?'(승인 후 저장, 프롬프트·경로·창작물은 절대 기본값 아님) — 나머지는 파이프라인이 자체 해결. 참조: docs\run-contract.md §3, user-workflow.md
- 2026-12-11T11:34+09:00 — 완료보고: 큐레이션 사이드카·지문·화면 구현 완료 — AC#1: 비교 뷰 3모드(수평/수직/오니언스킨) + 채택/기각 2존(카드 위치=선택, 순수 클릭 무동작) + 비파괴 사이드카(save_is_non_destructive_to_frames 등 17 Rust 테스트, selected/order 분리·deleted 보관함·clones rect 공유·frozen 이월) + transforms 7키 행렬 SSOT(curation.rs transform_matrix ↔ geometry.ts 미러, 골든 벡터 ε=1e-9 양측 테스트) / AC#2: 입력 기반 지문 FNV-1a 2층(run_revision fast-path + 행별 revision 접두 구제) — 재추출 후 선택 유지 테스트(reextract_same_inputs_keeps_selections)·원료 리롤은 그 행만 드롭(rerolled_input_drops_only_that_row)·409 계약(stale_echo_rejected_not_overwritten — 낡은/없는 에코 거부, 디스크 바이트 불변)·busy(503 표준형)와 corrupt 구분 / 표시 계약 4요소 self-report(기동 1회: 베이스 참조행·재료칩·픽셀격자·원본화질) + stale 배지 3종(미굽음=재시작 유지 bake-stamp, 저장실패 배너, 세대 드롭 행 배너) + 앵커 핀(기본=재생 첫 인스턴스 — anchor_default_is_play_head_not_zero, stale 재클릭=명시 repin만) + pending(unverifiable)/broken(regenerated) 2계급 색 구분 + 대화상자 3종(누락선택/불가-409/기본값 저장) + 범위 밖 loud reject(클램프 금지) / 데이터 소스: 런 디렉터(run.json + frames/manifest.json) — sample_run_create 명령으로 ComfyUI 없이 화면 검증 가능 / 굽기: selected만 unity_generate_deliverable로 → 성공 시 curation_stamp_bake / 상태: Zustand 신규 도입(curationStore.ts — 앱 상태 패턴 기준점) / 검증: cargo check EXIT=0(warning 0) · cargo test EXIT=0(89 passed, 0 failed) · tsc EXIT=0 / 원시 로그: Case 27(입력 리롤만으론 fast-path 통과 — 재추출 후 행 접두 구제가 갈린다) / 참조: sprite-gen serve_curation.py·curation.py·curator/*.js (Apache-2.0)

## Handoff
- 2026-12-11T11:36+09:00 — QUESTION: 완료보고: AC#1 비파괴 사이드카 + AC#2 2층 지문·409 계약 구현 완료 / 무엇을 했나: curation.rs(사이드카 스키마·입력 기반 FNV-1a 지문 2층·로드 게이트 접두 구제·저장 409/busy/corrupt 구분·stale 백업 writer 전용·굽기 플랜·transform_matrix SSOT) 17테스트 + Tauri 명령 5종(open/save/frame/stamp_bake/sample_run_create) + Zustand 스토어(신규 도입 — autosave 250ms·409 reload 안내·배지 3종·loud reject·대화상자 3종) + Review.tsx(2존·비교 뷰 3모드·앵커 핀·표시계약 4요소 self-report) + geometry.ts 행렬 미러(골든 벡터 ε=1e-9 양측) / 무엇을 건드리지 않았나: unity_meta·gates·pixel·matte·comfy 기존 로직 불변(fnv1a64만 pub(crate) 공유), 사용자 게임 프로젝트 미접촉 / 어디서 틀리기 쉬운가: 입력 리롤만으론 fast-path 통과(재추출이 세대를 바꾼다 — Case 27), 표시 렌즈(격자·원본화질)는 저장 금지(계약 ⑨), 앵커 stale 표식은 파일에 안 쓰고 게이트가 재판정 / 검증: 빌드 3종 EXIT=0 — cargo check(warning 0)·cargo test(89 passed, 0 failed)·tsc — 커밋 후 재실행까지(Case 26 계약) / 커밋: 8e2e78d / 라이선스: sprite-gen 참조는 Apache-2.0 — 계약 이식이지 코드 복사 아님(직접 구현, 출처 주석)

## Result
- 2026-12-11T11:43+09:00 — 리뷰어 재검증 통과(M2 최종 멤버 — 재실행 명령·EXIT 기록). f0b4c96..8e2e78d 이후 상태 기준 직접 재실행: cd src-tauri && cargo check --message-format short → EXIT=0(warning 0), cargo test → 89 passed/0 failed/3 ignored EXIT=0, npx tsc --noEmit → EXIT=0 — 전부 PIPESTATUS/0 캡처. 테스트 품질 검증(숫자 세기가 아니라 몸통을 읽음): ① 409 계약(stale_echo_rejected_not_overwritten) — 낡은 에코와 에코 누락 둘 다 code=revision 거부+'reload' 안내 문구 단정, 그리고 거부 후 curation.json **디스크 바이트 실비교**(on_disk_before==on_disk_after)로 조용한 덮어쓰기 부재 입증 ② 비파괴(save_is_non_destructive_to_frames) — 저장 전후 프레임 PNG 8개를 hex64로 **디스크 실비교**+정상 저장 시 백업 부재 단정 ③ 행 접두 구제(rerolled_input_drops_only_that_row) — 실제 파이프라인 순서(walk 원료 리롤→그 행만 재추출→로드)로 dropped==['walk'] 정확 한 행·idle 선택 생존·'드롭 판정은 파일 삭제가 아니다'(curation.json에 walk 잔존)까지 단정 — 질문 3항목 모두 실질 검증으로 확인. 행렬 미러: curation.rs transform_matrix 골든 5개(identity·rot90·scale2·scale2+shx·flipX)와 geometry.ts GOLDEN_VECTORS 5개가 동일 상수, ε=1e-9 양측(cos90° 1e-16급 오차 vs 화면 무의미 자릿수 — 근거 주석), '공식 변경 시 양측 동시 파손' 구조 — 유효. Case 27 존재·서식 완비(Evidence·Discovery·Analysis·Action — '입력 리롤만으론 fast-path 통과, 재추출이 세대를 바꾼다' 발견+테스트 실제 파이프라인 순서 수정 사유). 추가 계약 테스트 확인: busy(락 계약)·corrupt 별도 코드, stale 백업(curation.stale-<hash>.json에 잃어버린 행 포함), selected/order 분리+굽기는 selected만, deleted 보관함 굽기 제외, clones rect 공유(source_frame_index), frozen 이월, anchors None/빈맵 구분, run manifest kind 검증. UI: Review.tsx 수평/수직/오니언스킨 3모드 코드+2존, curationStore code enum(revision/busy/corrupt/rejected/io)+409 reload 안내+stale 배지 3종 주석, lib.rs 5명령(unity_generate_deliverable·curation_stamp_bake·sample_run_create 등) 등록 — GUI 육안은 사용자 세션 이월(오케스트레이터 합의대로 코드+테스트 기준 판정). AC#1·#2 충족 — done 종결.
