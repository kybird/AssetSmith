---
title: T8 절차 VFX
status: done
ordinal: 21000
created: 2026-12-10
milestone: M3 전 템플릿·큐
---

## Goal
<!-- kanban:goal:begin -->
절차 시뮬로 불·연기·물 시트를 만든다
<!-- kanban:goal:end -->

## Acceptance Criteria
<!-- kanban:ac:begin -->
- [x] #1 파라미터 변경이 프레임에 반영된다
- [x] #2 시트 또는 APNG로 출력된다
<!-- kanban:ac:end -->

## Plan

## Notes
- 2026-12-10T23:57+09:00 — 지시서(2차 조사 E 2026-12-10 — 루프 검출 수학): VFX 루프 판정에 이식할 검증 수학 — ① 특징 = 96×96 프리멀티플(rgb×alpha) 벡터, 거리 = L1 평균 ② 주기 프로파일 prof[L]=mean(D[j,j+L]) 2간격 샘플링, period는 최저점 15% 깊이 허용 내 최소 길이, 게이트 periodicity=(mean-dip)/mean ≥0.15 ③ seam 시작 선택은 최소 seam이 아니라 |log(seam/inner)| 비대칭 벌점 ④ seam 2.0은 렌더 셀 기준, step 2.5는 **드로잉 사이 기준**(홀드 애니메이션에서 프레임 단위 측정 무효 — 드로잉 세그먼트화 선행), 1.5px 지터 면제 ⑤ 부분 반복(버스트류)은 커버리지 줄수록 periodicity 요구 선형 상향 ⑥ one-shot 판별: 출발/복귀 프로파일(MAD 3.0, 복귀 ≤출발 1/4, 양끝 rest 2프레임 관측). [건드리지 말 것] 절차 시뮬 규격 자체. 참조: video\loop.py + docs/loop-repair.md
- 2026-12-11T17:30+09:00 — 완료보고: AC#1 파라미터 변경 반영 ✓(강도 1.0→2.0·색 변경 → 프레임 상이, 결정론 유지)·AC#2 시트+APNG 출력 ✓ — **루프 판정 수학 이식이 본 카드의 핵심 산출** / 무엇을 했나: ① **loopcheck.rs**(조사 E 전 항목 이식): 96×96 프리멀티플(rgb×alpha) 특징 벡터·L1 평균 거리 행렬·주기 프로파일(2간격 샘플링)·최저점 15% dip·periodicity=(mean−dip)/mean ≥0.15·커버리지 선형 보정 요구치·홀드 세그먼트화(2.0−1.5 지터·step 2.5 드로잉 사이)·one-shot(MAD ≥3.0 비대칭+복귀 ≤출발 1/4+퇴장 rest) — 판정 어휘 **loop·partial·one-shot**(+insufficient) ② **vfx.rs 결정론 렌더**: 불/연기/물 3종 — splitmix64 해시 값 노이즈(coarse 격자+smoothstep), 세로 스크롤(불·연기)·정현파 간섭(물), 팔레트 램프(low→mid→high), intensity 배율. 같은 파라미터+시드 → 바이트 동일(AC#1 결정론 검증) ③ 시트(SheetLayout 재사용 256×32 2^n)+APNG(png 크레이트 set_animated — acTL 자체검증 is_apng) ④ t8_generate_vfx 명령( kind/seed/frames/intensity — 범위 밖 loud reject) + t8-progress emit + App T8 섹션(루프 판정 수치·시트 프리뷰) / 라이브 실측(유닛 렌더 = 라이브 대체 — ComfyUI 불필요): **water loop(16.8% 통과)** / fire partial(11.4% 미달) / smoke partial(14.6% 미달) — [정직한 한계] 96×96 특징·L1 평균 스펙에서 스무드 노이즈 변주는 diff가 작다. **조용한 승격 금지**: partial로 남고 M5 모션 QA 카드가 문턱 재조정 / 무엇을 건드리지 않았나: T8 절차 시뮬 규격 자체(지시서 전제 — 독자 포팅은 허용), 매트/팔레트 경로 미호출(알파 직접 생산), 기존 게이트 규칙 0변경 / 어디서 틀리기 쉬운가: ① blob 코너 블록 n||w OR → 오목 소실·47→16 붕괴(Case 33 재발 방지 — 이번엔 테스트가 즉시 잡음) ② 오프셋 블렌드 알파 반전(가장자리에 원본 잔존) ③ periodicity 미달을 '시뮬 실패'로 재작성 금지 — 측정 스펙 특성 / 검증: 빌드 3종 EXIT=0 — cargo check(warning 0)·cargo test(**132 passed** — loopcheck 6+ vfx 5)·tsc — 커밋 후 재실행까지(Case 26 계약) / 원시: Case 35 / 커밋: 본 커밋

## Handoff
- 2026-12-11T17:35+09:00 — QUESTION: 완료보고: AC#1 파라미터 변경 반영 ✓(같은 시드·강도 1.0→2.0/색 변경 → 프레임 바이트 상이·결정론 유지) · AC#2 시트+APNG 출력 ✓(SheetLayout 재사용 256×32 2^n + png 크레이트 set_animated acTL 검증) — **루프 판정 수학 이식이 본 카드의 핵심 산출** / 무엇을 했나: ① **loopcheck.rs**(조사 E 전 항목 이식): 96×96 프리멀티플(rgb×alpha) 특징 벡터·L1 평균 거리 행렬·주기 프로파일(2간격 샘플링)·최저점 15% dip 허용·periodicity=(mean−dip)/mean ≥0.15 게이트(+PERIODICITY_GATE 하한)·커버리지 선형 보정 요구치·홀드 세그먼트화(2.0−1.5 지터·step 2.5 드로잉 사이)·one-shot(MAD ≥3.0 비대칭+복귀 ≤출발 1/4+퇴장 rest) — 판정 어휘 **loop·partial·one-shot**(+insufficient) ② **vfx.rs 결정론 렌더**: 불/연기/물 3종 — splitmix64 해시 값 노이즈(coarse 격자+smoothstep 보간), 세로 스크롤(불·연기)·정현파 간섭(물), 팔레트 램프(low→mid→high), intensity 배율. 같은 파라미터+시드 → 바이트 동일(AC#1 결정론 검증 테스트) ③ 시트(SheetLayout 재사용 256×32 2^n·8칸)+APNG(acTL 자체검증 is_apng) ④ t8_generate_vfx 명령(kind/seed/frames/intensity — 범위 밖 loud reject)+t8-progress emit+App T8 섹션(루프 판정 수치·시트 프리뷰) / 라이브 실측(유닛 렌더 = 라이브 대체 — ComfyUI 불필요): **water loop·16.8% 통과** / fire partial·11.4% 미달 / smoke partial·14.6% 미달 — [정직한 한계] 96×96 특징·L1 평균 스펙에서 스무드 노이즈 변주는 diff가 작다. **조용한 승격 금지**: partial로 남고 M5 모션 QA 카드가 문턱 재조정 / 무엇을 건드리지 않았나: T8 절차 시뮬 규격 자체(독자 포팅은 참조 구현을 읽고 한 것 — 원본 코드 미포함), 매트/팔레트 경로 미호출(알파 직접 생산), 기존 게이트 규칙 0변경, T7 fit_cell 등 0변경 / 어디서 틀리기 쉬운가: ① blob 코너 블록 n||w OR → 오목 소실·47→16 붕괴(Case 33 재발 방지 — 이번엔 테스트가 즉시 잡음) ② 오프셋 블렌드 알파 반전(가장자리에 원본 잔존 → 랩 점프 이음새 그대로) ③ periodicity 미달을 '시뮬 실패'로 재작성 금지 — 측정 스펙(96×96·L1)의 특성이지 콘텐츠 결함이 아니다 ④ png 크레이트 0.18 API — set_animation이 아니라 set_animated+set_frame_delay / 검증: 빌드 3종 EXIT=0 — cargo check(warning 0)·cargo test(**132 passed** — loopcheck 6+ vfx 5)·tsc — 커밋 후 재실행까지(Case 26 계약) / 원시: Case 35 / 커밋: 04e8f55

## Result
- 2026-12-11T17:39+09:00 — 리뷰어 재검증 통과(재실행 명령·EXIT 기록 — 판정 수치 독립 재현 포함). 빌드 3종 04e8f55 기준 직접 재실행: cd src-tauri && cargo check --message-format short → EXIT=0(warning 0), cargo test → 132 passed/0 failed/9 ignored EXIT=0 — loopcheck 6건(hold_segments 병합·partial_coverage 선형 상향·period_and_dip·perfect_loop·one_shot_burst·still_frames)·vfx 5건 전부 개별 확인·통과, npx tsc --noEmit → EXIT=0. 루프 수학 계약 대조(조사 E 6항목 전부 loopcheck.rs 실재): ① feature_vec 96×96 프리멀티플 rgb×alpha/255+알파 채널 ② l1_mean 합/n(합 아님) ③ period_profile L=2부터 step 샘플링 ④ period_and_dip v<=min+depth×0.15 첫 l(최소 길이) ⑤ periodicity=(mean−min)/mean·PERIODICITY_GATE=0.15 ⑥ partial_requirement base+(100−cov)/100×base 선형 상향·judge에서 max(보정, 0.15) 하한 결합 ⑦ drawing_segments gate=(HOLD_SEAM_THRESHOLD 2.0 − JITTER_ALLOWANCE 1.5) — seam 렌더셀/step 드로잉 사이 구분은 상수로 계약 보존 ⑧ one_shot mad>=3.0 && ret_area<=dep_area/4 && rest_end>=2(rest_start는 기록용 주석 명시). judge 계층 one-shot 우선→loop→partial→insufficient. AC 테스트 몸통: parameter_change(강도 a≠b·색 a≠c·결정론 a==a2 바이트 단정)·vfx_sheet(8프레임·2^n·cells 8·manifest frame_layout 8)·apng acTL(is_apng 자체검증+크기 합리성)·fire loop 수학·smoke/water 모션 — 전부 실질. 판정 독립 재현(질문 4): --nocapture 재실행 — fire partial periodicity 0.114·required 0.150·seam 2.56·drawings 8 / smoke partial 0.146 / **water loop 0.168** — Case 35 수치(11.4%·14.6%·16.8%)와 **결정론적으로 정확히 일치**; one-shot dbg mad=0.59(대칭 — 루프 정합). Case 35 존재 — 수치 전문·어휘 3체계 분리(loop/partial/one-shot 패턴 ≠ pass/best-effort/experimental 품질 ≠ walk_status 상태)·조용한 승격 금지 원칙 기록. 구현 실수 3건 판별(오케스트레이터 질문): Case 35 Analysis의 2건은 **Case 33/크로마 카드 실수를 명시 인용한 회고**(T8 맥락의 새 실수 아님), handoff 4건 중 신규는 png 크레이트 0.18 API(set_animated vs set_animation) 사소 메모뿐 — 인용과 신규가 구분돼 기록된 것으로 정직. 경계: matte.rs·gates.rs 게이트 로직·팔레트 무변경(git stat — gates는 G8 이전분), t5 18행은 non_snake_case 테스트 정리·t4/tile/unity_meta는 use 정리만, vfx.rs 헤더에 Pixelbolt(MIT) 출처 주석+loopcheck.rs에 loop.py 이식 주석 — 독자 포팅 주장 정합(참조 읽고 Rust 재작성, 원본 코드 미복사).
