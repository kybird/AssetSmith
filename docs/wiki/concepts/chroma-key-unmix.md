---
status: active
description: "크로마키 3패스 배경 제거의 정수 산술 계약과 생성 배경이 분기표를 벗어날 때 드러나는 한계"
tags: [concept, m2, matte, chroma]
aliases: [크로마키 3패스, chroma 3-pass, 매트 크로마 엔진]
created: 2026-12-13
confidence: 3
---
# chroma-key-unmix
sprite-gen의 RGB 크로마 엔진을 Rust(src-tauri/src/matte.rs)로 포팅한 배경 제거 — 하드컷 → 분류·깊이 → unmix 후 재채점의 3패스다. 정수 산술과 분기 순서가 계약이고, 생성 배경은 분기표를 자주 벗어나 프롬프트 강화가 아닌 매트 폴백으로 보완됐다.
## First Principles
- 크로마키는 생성 프롬프트 협조(순수 배경)가 전제다 — 정합성 대비 결정론을 얻는 교환(Case 9).
- 거리는 제곱거리 대 threshold² — 96²=9216(Case 20).
- 분기 순서 = np.select condlist 순서(keyed → subject → in-band → out-of-band). 순서를 바꾸면 출력이 변하고 tie는 first-win(최저 슬롯)(Case 20).
- spill은 unmix한 뒤 데이터를 재채점한다(Case 16·20).
## Details
**3패스·게이트 2종·키 선택(Case 20 — matte.rs 13 tests passed)**
- 하드컷: 선언키+페인트키 볼 — 페인트 볼은 경계 서명 픽셀만 시드로 8-연결 성장(내부 우연 유사색 보호).
- 분류·깊이: Chebyshev 링, in-band 언믹 깊이 ≤2, out-of-band reach 4. 소프트 언믹 프린지 4px/in-band ≤2(Case 9).
- trapped-spill: unmix 후 데이터 재채점, 클러스터 ≤max(32, 주체의 0.5%), 최강 tint > 40, alpha 유지. 내부 스플 ≤0.5% 디필(Case 9).
- 게이트 2종: 네이티브 알파(알파0 ≥5% && 경계 1px ≥50% → 크로마 생략), painted_checkerboard(에지 8라인 회색 런 패턴 — 6px 정사각 픽스처에서 검증) → 키잉 전 거부.
- 키 선택 2단계: 소재 색조 분기표(적/분홍/보라→green, 녹색/청록→magenta, 청색→cyan/blue 회피)가 우선순위, 안전 점수(min 주체거리 > 96)가 검증 — 어느 후보도 안전하지 않으면 1퍼센타일 랭킹+경고 플래그.
- 정수 산술 범위: tint는 교차곱 정수, 경계 후보 비율(35%/50%/80%)은 백분율 교차곱. float은 언믹/디필 블렌드 해(k=tint/key_tint) 하나.
**발견 1 — 제너레이터 배경은 분기표를 자주 벗어난다(Case 20)**
- green 지시 프롬프트 6회 생성 중 경계 분기표(G≥64·min(R,B)<64·min≤0.35G·max<0.5G) 통과 1회 — (8,88,8) 어두운 그린, 픽스처 t1_green_fixture.png의 경계 모드색.
- 나머지: (50,174,91) cyan 쪽 절반 초과, (111,203,21) yellow 쪽 절반 초과, (190,190,192) 회색, (208,128,136)·(200,192,200) 비가족.
**발견 2 — 헤이즈는 correctable과 overkey로 분리(Case 20)**
- 언믹 해는 정확히 tint 0(k=tint/key_tint 대입 시 잔여 tint는 분수정리로 0).
- 남는 tint (a) in-band 깊이>2 가드레일·reach 4 초과 물질 → correctable 헤이즈로 0 단정. (b) tint ≥ 페인트 키 자체 tint인 픽셀(coverage ≤ 0, spill 판정 not spill) → overkey로 별도 보고.
- 단위 분리 없이는 AC#2 단정이 허수가 된다.
**실험 — 프롬프트 강화 (a) vs 매트 폴백 확장 (b)(Case 31, 변주별 6회)**

| 경로 | 변주 | 이탈률 | 투명화 성공 | overkey |
|---|---|---|---|---|
| T1 (a) | v0 기준선 | 5/6 | 0/6 | 0 |
| T1 (a) | v1 헥스 명시(#00FF00) | 2/6 | 1/6 | 1/6 발생 — 32,702px(주체 침식) |
| T1 (a) | v2 chroma key+네거티브 강화 | 6/6 | 0/6 | 0 |
| T4 (b) | BEFORE — 마젠타 폴백 상태 | 6/6 | 0/6 | 0 |
| T4 (b) | AFTER — 경계 연결 패밀리 홍수 | 0/6 | 6/6 | 1px(t4-3) |

- usable chroma(투명화 + overkey 0): v0 0/6 · v1 0/6 · v2 0/6 = 0/18 → (a) 기각. 강화구는 녹색 혼입만 늘리고(v2 keyed 최대 10배) 플랫 크로마는 만들지 못했다.
- (b) 채택 권고: T4 6/6, keyed_px 209,093~235,363(84~90%), coverage 43~51%. 매트 회귀 13건 전부 통과.
- keyed_px 단독 판정 금지 — overkey(haze_audit)를 같이 봐야 주체 침식이 보인다(v1-1이 그 사례).
- 정정: magenta 폴백의 직접 원인은 painted-key 검출 실패(Case 30)가 아니라 choose_chroma_key의 subject 샘플 오염 — 회화적 그린이 모드 반경 96을 벗어나 변주되어 subject 샘플로 새고, 녹색 후보의 safe 판정(min_d>96²)이 깨진다(magenta min_d=149,644로 압승). 홍수는 border_mode_colour와 무관하게 경계 링 패밀리 점유 ≥25%로 자체 발동한다(Case 31).
- Case 30 당시 관측: `key: Some([255, 0, 255]), key_selection: "material_preference_safe", keyed_px: 0` — 배경이 투명하지 않고 통째로 불투명.
**한계와 사각**
- 녹색 소재가 경계 녹색과 이어지면 하드컷이 소재를 잡는다(t1-v1-1) — 녹색 소재 아이콘은 녹색 스크린을 피해야 한다. 홍수는 경계에서 시작해 같은 패밀리 안으로만 번지므로 소재 내부 크로마는 외곽선에 막혀 도달하지 못한다(Case 31).
- T1(SDXL+pixel-art-xl)은 플랫 크로마를 아예 그리지 않는다(0/18) — (a)(b) 어느 쪽으로도 못 잡는 별도 이슈(네이티브 알파 생성·배경 없는 생성 모드·자동 크롭), 후속 카드 권고(Case 31).
- 증상: 칸이 불투명인데 판정은 통과 — 16칸 전부 불투명한 초록 배경 + 검은 실루엣(투명 픽셀 33.8%, 칸 바깥 여백만), 인스펙터는 `사용 가능 — 걷기시트 · 자동 검사는 참고용 등급까지`, 4행 전부 `"verdict": "pass"`. 자동 검사에 칸 배경이 지워졌는가 항목이 없고 원인(생성 이미지 상태·크로마 홍수·윤곽 중 어느 단계)은 미확인 — 무소속 카드 '시트 배경 미제거 검출'(Case 70).
- 참고 실측(Case 32): T5 걷기 raw 시트 512² 경계 녹색 점유 100% → 최종 시트 128×128, 셀당 가시 192~270/1024(19~26%).
- raw 링크 주의: Case 22(아웃라인)·23(G2 비교 창 버그)의 chroma-key-unmix 링크는 후처리 단계 연결 태그다 — 두 본문에 매트 알고리즘 서술은 없다. Case 22는 matte 카드의 "판정과 처치가 같은 막대" 원칙만 이어받았다.
## Related
- [[matte-flood-limits]] — HD 시트의 색 유사성 홍수 매트가 무너지는 지점
- [[k-centroid]] — 매트 다음 단계(스냅·팔레트·아웃라인)
- [[quality-gates]] — 칸 불투명을 잡지 못하는 자동 검사의 사각
- [[pure-key-constant-compare]] — 이 포팅이 피한 비교 방식
- [[tune-from-measured-distribution]] — 임계는 실측 분포에서
- [[assetsmith-m2]] — 전체 파이프라인 순서
## Grounding (References)
- [[2026-12-10]] — Case 9, 16, 20, 22, 23 · hash:05525d8, hash:e58307c, hash:93f89b5, hash:92a8b04
- [[2026-12-11]] — Case 30, 31, 32 · hash:9b71fa4, hash:ae25d7d, hash:bdb73d7
- [[2026-12-12]] — Case 70 · hash:f69d006, hash:8e151a6
