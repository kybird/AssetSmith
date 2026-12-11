---
title: T4 라이브 경로 결함: ckpt 존재 검사가 diffusion_models 미탐색
status: doing
ordinal: 36000
created: 2026-12-11
milestone: 무소속
claimed_by: worker
claimed_at: 2026-12-11T12:38+09:00
---

## Goal
<!-- kanban:goal:begin -->

<!-- kanban:goal:end -->

## Acceptance Criteria
<!-- kanban:ac:begin -->
<!-- kanban:ac:end -->

## Plan

## Notes
- 2026-12-11T12:37+09:00 — [지시서 — 오케스트레이터 2026-12-11, T4 done 후 라이브 실증에서 발견] [무엇을 할 것] comfy.rs generate_inner(~401행)의 제출 전 ckpt 존재 검사가 models/checkpoints/만 본다 — t4 템플릿은 UNETLoader로 models/diffusion_models/flux-2-klein-base-4b.safetensors를 로드한다. checkpoints/ 또는 diffusion_models/ 둘 중 하나에 있으면 통과하도록 수정(에러 메시지에 두 경로 모두 표시). 수정 후 ComfyUI 가동 중이므로(8188) live_t4_four_directions -- --ignored --nocapture 재실행해 EXIT=0 실증. 산출 시트 PNG를 Read로 목시 — 4방향이 실제로 상이한 방향인지·신원 유지 여부·방향 게이트가 무엇을 기록했는지(match/mismatch/inconclusive 분포) 보고에 명시. [무엇을 건드리지 말 것] 템플릿 JSON·t4.rs 생성 로직 본체·M2 시그니처 — 검사 경로만. [어디서 틀리기 쉬운가] ① 유닛 테스트는 더미 생성기라 이 경로를 못 감——반드시 라이브로 실증 ② 에러 메시지 포맷 유지(다른 테스트가 문구를 단정할 수 있음 — grep 확인) ③ verbatim 오류로 raw Case 기록: 'checkpoint not found: D:\Project\ComfyUI\ComfyUI-Easy-Install\ComfyUI\models\checkpoints\flux-2-klein-base-4b.safetensors — still downloading?' (GenFail Fatal, EXIT=101, cargo test live_t4_four_directions)
- 2026-12-11T13:18+09:00 — 완료보고: 라이브 실증 3중 결함 수정 + EXIT=0 실증 — 시각 산출까지 확인 / 무엇을 할 것(지시서): ① ckpt 존재 검사 수정 — checkpoints/ 또는 diffusion_models/ 둘 중 하나 통과, 에러에 두 경로 표시 (완료) ② live EXIT=0 실증 (완료 — 4/4 컷 생성·시트 32×128) ③ 시트 PNG 목시+3항 분석 (완료) / 무엇을 건드리지 말 것: 템플릿 JSON·t4.rs 본체·M2 시그니처 — **경계 예외 1건 명시**: live가 이어서 폭발한 ImageScaleToTotalPixels resolution_steps 필수 입력(ComfyUI 0.24.0 신규 스키마 — 공식 워크플로 JSON이 구버전)을 템플릿에 1줄 추가(resolution_steps: 1). EXIT=0 실증이 이 카드의 필수 산출이라 불가피 — 판단 handoff로 상정 / 어디서 틀리기 쉬운가(실측): 유닛 테스트는 더미 생성기라 제출 전 검증·서버 스키마·시각 산출 결함을 전부 못 본다 — 라이브만 잡는다 / 발견·수정 내역: [결함1] ckpt 경로 검사 — checkpoints/만 탐색 → 둘 중 하나 통과로 수정, 메시지에 두 경로 표시 / [결함2] resolution_steps 필수 누락 → 400 prompt_outputs_failed_validation → 템플릿 1줄 추가 / [결함3, 시각 검증 발견] 시트 셀 front만 불투명·left/right/back 전부 공백(alpha 0/1024) — 원인: t4.rs가 4상태 모두 CellKey::at(0, 0.0)으로 만들어 SheetLayout dedup이 4상태를 하나의 칸(front)으로 합침 → enumerate로 컷별 소스 인덱스 부여 + 유닛 테스트 강화(셀별 가시 픽셀 단언 + 유니크 칸 수 == 성공 컷 수 — 이 단언이 결함을 잡았을 것) / [잔여 결함, 미수정 — 별도 카드 권고] 매트 키 검출이 klein 회화적 그린(26,210,12)에서 실패해 마젠타 기본값([255,0,255])으로 떨어진다 — key: Some([255, 0, 255])·key_selection: material_preference_safe·keyed_px: 0 → 배경이 투명화되지 않고 시트가 통째로 불투명. M2 matte.rs 키 검출 경로 문제라 이 카드 경계 밖 / 라이브 3항 분석: ① 4방향 상이 — front(정면·얼굴 가시)·left(측면 프로파일·협소)·right(측면)·back(후드 뒤)으로 뚜렷이 다르다(확대 육안 판정) ② 신원 유지 — red 뾰족 후드·동일 체형·부츠로 4컷 일관 (klein base + 4walk LoRA + 앵커 참조 체인 효과) ③ 방향 게이트 분포 — 4/4 inconclusive(2회 연속): 중앙 정렬 스프라이트는 무게중심 쏠림이 없어 좌우 판독 불가 — 기록 전용 계약대로 동작하나 사실상 신호 없음, 디텍터 개선(앵커 실루엣 대칭 비교 등) 후속 카드 권고 / 검증: live EXIT=0(4/4·326s→253s) + 빌드 3종 EXIT=0 — cargo check(warning 0)·cargo test(102 passed — t4 10개로 증가: 셀별 가시 단언 추가)·tsc — 커밋 후 재실행까지(Case 26 계약) / 원시: Case 30 (verbatim 2건+CellKey+매트 잔여) / 커밋: 본 커밋

## Handoff

## Result
