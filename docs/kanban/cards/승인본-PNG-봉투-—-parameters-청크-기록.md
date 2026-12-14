---
title: 승인본 PNG 봉투 — parameters 청크 기록
status: review
ordinal: 118000
created: 2026-12-14
milestone: 한 장 생성 UX — 배치와 선택
---

## Goal
<!-- kanban:goal:begin -->
승인본 PNG에 생성 설정(A1111 호환 parameters + 내부 JSON)을 기록해 어디서든 역방향으로 읽게 한다
<!-- kanban:goal:end -->

## Acceptance Criteria
<!-- kanban:ac:begin -->
- [ ] #1 승인 저장 PNG에 parameters tEXt 청크(prompt·seed·size)가 기록된다 — 시험
- [ ] #2 내부 JSON 봉큝체크(참조 경로·방법)도 포함된다 — 시험
- [ ] #3 기존 납품 계약(unity_meta·manifest) 불변 — 시험
<!-- kanban:ac:end -->

## Plan

## Notes
- 2026-12-14T23:26+09:00 — 무엇을 할 것: 승인 저장 경로(save_result character_* 기록 지점 — rust)에서 PNG에 tEXt 청크 2개 기록: 'parameters'(A1111 호환 infotext 한 줄 — prompt·negative·seed·size) + 'assetsmith'(내부 JSON 봉투 — version·prompt·negative·seed·size·referencePath·clip). 읽기 함수+단위 시험(라운드트립). | 무엇을 건드리지 말 것: unity_meta·manifest.json 납품 계약·파일명 규칙·이전 승인본 유지·보존함 목록 invoke(별도 카드). | 어디서 틀리기 쉬운가: tEXt 청크는 latin-1 — 한글 설명문은 UTF-8을 tEXt에 못 넣는다(iTXt 사용하거나 JSON 봉투는 iTXt로). image crate 인코딩 옵션 확인 후 결정 — 시험으로 라운드트립 증명. 기존 승인본 파일은 건드리지 않는다(신규 저장분만).
- 2026-12-15T00:32+09:00 — 검토자 격리 판정(2026-12-14 밤): 통과 권고 — AC#1·#2·#3 전부 시험 판정(한글 프롬프트 iTXt 라운드트립·Seed: 4821·Size 실측·'assetsmith' 봉투에 referencePath·clip·unity_meta·manifest 0변경), 뮤테이션 2건 저격(iTXt 제거 → 청크 시험 2건 실패 / seed 추출 누락 → infotext 시험 실패 — 시험 갭 없음). cargo 274 passed. 비차단 관찰 2건: ①approveRegen·approveSingleView는 seed null — infotext Seed 빈 값(주 승인 경로는 실제 시드 기록) ②청크 2단계 기록(create_new→fs::write) 사이 크래시 시 청크 없는 PNG 남음(코드 주석 명시 설계). **실압(확정본 PNG 키워드 확인)은 아침 사용자 확인 후 done.** unity_meta 플레이크는 이미 카드화(9b6e030).

## Handoff
- 2026-12-15T00:19+09:00 — QUESTION: 완료보고: 승인 3경로(approve·approveRegen·approveSingleView)의 save_result 에 meta_json(생성 설정 봉투)을 추가하고, 러스트 save_result_with_meta_into 가 승인본 PNG 에 iTXt 청크 2개를 기록한다 — 'parameters'(A1111 호환 infotext: prompt·Negative prompt·Seed·Size(w·h 러스트 실측)·Clip·Reference) + 'assetsmith'(내부 JSON 봉투: version·clip·prompt·seed·referencePath·name). 저장 계약(경로·파일명·create_new 원자 기록)·unity_meta·manifest 0변경 — 청크 추가만. meta 없는 호출부는 기존 계약 그대로(호환). 한글 인코딩 함정 처리: tEXt latin-1 한계라 두 청크 모두 **iTXt(UTF-8)** 로 결정 — png 0.18 add_itxt_chunk API 확인·시험으로 한글 프롬프트 라운드트립 증명(AC#1·#2 시험, AC#3 unity_meta 계약 불변 시험은 기존 스위트 통과). 프론트는 승인 3경로에서 봉투 JSON 조립(CharacterStudio.tsx). 러스트 카드 경계: comfy.rs·regen.rs·export.rs 등 0변경 — lib.rs(save_result·신규 헬퍼)·preview.rs 만(커밋 1c7debe). 검증: cargo test --lib 274 passed / npx tsc --noEmit 0 오류 / npx vitest run → Tests 377 passed (377). 실압 대기 — 확정 후 저장 PNG 를 텍스트 편집기로 열어 'parameters'·'assetsmith' 키워드 확인.

## Result
