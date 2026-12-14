---
title: 승인본 PNG 봉투 — parameters 청크 기록
status: doing
ordinal: 118000
created: 2026-12-14
milestone: 한 장 생성 UX — 배치와 선택
claimed_by: 재건-작업자1
claimed_at: 2026-12-15T00:04+09:00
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

## Handoff

## Result
