---
title: 걷기 프레임 고해상도 — 기존 시트 뼈대 추출 후 ControlNet 프레임별 재생성
status: done
ordinal: 88000
created: 2026-12-12
milestone: 원본 크게 — 고해상도 생성과 결정론 축소
---

## Goal
<!-- kanban:goal:begin -->
4walk LoRA(512²·캐릭터 32px 스펙 잠금)를 걷기 원본에서 은퇴시키고, 기존 시트 프레임에서 뼈대를 추출해 ControlNet으로 기본 한 장 급 해상도의 프레임을 만든다
<!-- kanban:goal:end -->

## Acceptance Criteria
<!-- kanban:ac:begin -->
- [x] #1 기존 4walk 시트 프레임에서 뼈대 추출이 동작한다 — 관절 검출 실측 기록
- [x] #2 ControlNet 포즈 조건으로 프레임별 1024² 걷기 프레임이 생성된다 — 기본 승인본 참조·디자인 일관
- [x] #3 16프레임 시트가 셀 1024로 조립되고 studio에서 재생·승인된다 — 실앱
- [x] #4 npx tsc --noEmit·npx vitest run·cargo test --lib 관련 모듈 통과
<!-- kanban:ac:end -->

## Plan

## Notes
- 2026-12-12T22:05+09:00 — 무엇을 할 것 — 걷기 원본을 4walk LoRA(512²·캐릭터 32px 스펙 잠금)에서 ControlNet 경로로 갈아탄다. ①기존 4walk 시트(M5 실측 자산·런 산출물 512² 원본)에서 프레임별 뼈대 추출 — DWPreprocessor(bbox_detector "None" 필수 — 사람 검출기가 스타일화 캐릭터를 못 알아봄, pose_estimator "dw-ll_ucoco_384.onnx" 명시 필수 — 기본 torchscript 아님). ②뼈대 그림을 1024²로 확대(NEAREST). ③기본 한 장 승인본을 참조로 ControlNetApplyAdvanced(strength 1.0·vae 연결·DiffControlNetLoader xinsir-openpose-sdxl-1.0 — 배치·sha256 검증 완료, A-포즈 비교 §9 워크플로 재사용) 프레임별 생성. ④16프레임(4방향×4) 시트를 셀 1024로 조립 — 승인 단위는 시트 한 장(방향 카드와 동일).
무엇을 건드리지 말 것 — t5 4walk 경로 존치(폴백·비교 대상). 리그 편집기(미구현)에 의존하지 않는다 — 뼈대 출처는 기존 시트 프레임. '포즈 조건 재그림' 카드(스튜디오 안 재그림 기능)와 별개 — 이 카드는 걷기 시트 생성 파이프라인 교체다.
어디서 틀리기 쉬운 곳 — ①4walk 프레임 캐릭터가 32px라 뼈대 추출 신뢰도 미검증 — 512² 런 원본에서 먼저 시험하고, 관절 검출이 안 되면 같은 시트의 행을 크롭해 시험(연기 테스트에서 일러스트 18/18·픽셀은 11/18 실측). ②뼈대 확대 시 선 굵기 계단 — xinsir 스케일 강건이지만 scale_stick_for_xinsr 옵션 확인. ③프레임 간 일관성은 ControlNet 편차 0(§9 실측)에 의존 — 참조 이미지는 프레임마다 같은 기본 승인본 하나. ④16장 생성 소요(§9 기준 ~10-13s/장·첫 회 로드 포함 수 분) — 진행 표시 필수.
- 2026-12-12T22:05+09:00 — supersede 사유 — 조사 결론(프레임별 고해상도 생성→정수 축소, docs/reference/research/)이 사용자 지적('원본이 너무 작다 — 나중에 축소해도 어느 정도 크기의 원본이 있어야 한다', 2026-12-12)으로 실행 카드로 승격. 마일스톤 '원본 크게 — 고해상도 생성과 결정론 축소' 소속.

## Handoff
- 2026-12-13T01:33+09:00 — QUESTION: 완료보고 — [바꾼 것 파일:줄] 신규 src-tauri/src/walk_cnet.rs(파이프라인 본체: matte_to_white:156·build_extraction_workflow:372·build_generation_workflow:394·run_walk_hd:491·judge_row_hd:291·라이브 실측 live_walk_hd_full_sheet_16_frames), lib.rs walk_generate_hd_sheet:671(명령·t5 폴백 소스 생산 포함·invoke_handler 등록), t5.rs(judge_row·measure_registration·pair_diff_ratio pub(crate) 가시성만 + T5Report.raw_sheet_png_base64 추가 — 4walk 생성 경로 로직 무변경), regen.rs(post_and_wait pub(crate) 가시성만), 프론트 projectStore.ts WALK_SHEET cell 32→1024:197·CharacterStudio.tsx 걷기 분기를 walk_generate_hd_sheet로 교체:591·walk-hd-progress 리스너:473·studioLogic.ts walkHdProgressText:334. [뼈대 추출 실측 AC#1] 크로마 그린 배경이 dw-ll 검출을 막음 — 그린 원본 front 행 3/4 프레임 전흑(0%), 흰 배경 합성으로 회복(front f0 7.2%·left f0 12.4% 스파이크). res 1024·NEAREST 사전확대·행 크롭·투명 알파 전부 무효. 흰 매트 경로로 라이브 16/16 프레임 검출 성공(잉크 4‰~145‰ — back 행 최저 4~71‰, 전흑 0프레임, 2회 실행 동일 표 — 결정론). [ControlNet 생성 실측 AC#2] DiffControlNetLoader(xinsir)+ControlNetApplyAdvanced(strength 1.0·vae)·마스터 승인본 img2img 참조(denoise 0.85)·셀 1024 — 라이브 2회 모두 16/16 성공, 시트 4096², 255s/272s(웜 ~10-14s/프레임 — rigpose §9와 일치). 신원(은백 갑옷·붉은 깃털) 16프레임 유지. [검증] cargo test --lib 262 passed(라이브 21 ignored)·npx tsc --noEmit clean·npx vitest 209 passed·wiki lint clean. 커밋 a9b402e(경로 한정 17파일). [QA 정정] t5 gait 판정(알파 마스크)은 불투명 HD 프레임에서 전부 presence 0(1차 실측 맹점 확인) — judge_row_hd(코너 배경색 거리>48 마스크)로 정정, 2차 실측 QA 4행 전부 pass(front max_pair 57%·presence 32% — left 60/18·right 46/13·back 72/34, 보행 모션 실측 확인). [남긴 판단] ①좌우 측면(카드 부가 검증): 포즈 뼈대는 자세·보행·front/back 유지를 강제하나 좌/우 facing 정밀 조준은 불충분(left/right 행 측면·3/4·뒷면 혼합 — 스파이크 gen-44002/44003과 동일 결론). t4 프롬프트 한계를 부분 해결했지만 어휘 조정이 후속 — walking_direction_suffix 분리해 둠. ②소품 누출 2-3프레임(검·망토) — 음수 무기 금지어 재검토(rigpose §3.2는 A-포즈용으로 뺐던 것). ③AC#3 studio 재생·승인 실액 확인은 사람 몫(앱 실행 금지 지시) — 프론트 배선·검증만 완료, 물증 %TEMP%/asm-walk-hd-live/sheet-live.png(4096²). ④스튜디오 걷기 버튼이 HD 경로로 교체됨 — t5 4walk 폴백은 백엔드 존치하나 UI 도달 단추 없음(복귀 단추 필요 여부 판단). ⑤judge_row_hd 문턱 48은 배경 비네트 강한 생성 미검증. 실증 문서 docs/reference/research/2026-12-13-walk-hd-trial.md·원시 docs/raw/2026-12-13.md Case 74·75.

## Result
- 2026-12-13T01:49+09:00 — 걷기 원본을 4walk(32px 잠금)에서 ControlNet 포즈 조건 경로로 교체 — walk_cnet.rs 신설(크로마 매트→흰 합성→DW 뼈대 추출(bbox None·dw-ll onnx)→1024² 확대→xinsir ControlNet(img2img·denoise 0.85)→16프레임 4096² 시트→judge_row_hd QA). 스파이크 발견: 크로마 그린이 dw-ll 검출을 전흑시킴 — 흰 배경 합성이 유일 회복 경로(첫 단계 고정). 검증 2층: (1) 격리 worktree — tsc·vitest 209·cargo 262(뮤테이션 a 흰매트·b strength·c WALK_SHEET cell·d-기록 폴백 진행 포착·d-백엔드 폴백 분기는 커버리지 갭 기록)·t5 4walk 경로 존치 diff 입증. (2) 오케스트레이터 실압 — 용사 걷기 실생성(폴백 소스→뼈대 16/16→프레임 13/16·4096² 실측)→승인(트리 ✓ 3/3)→재생(프레임 진행·렌더 온전 — 13/16 압축 불일치 미발생·실패 칸은 검정 구멍). 남음: 프레임 간 신원 이동(튜닝 후보)·유령 2곳(내보내기 매트 대상)·좌우 facing 혼합·실패 프레임 재생 시 검정 화면 — 카드 노트 기록. 실증 문서: docs/reference/research/2026-12-13-walk-hd-trial.md.
