---
title: Kenney 채택→출력 복사+manifest (§4.5 미구현 갭)
status: doing
ordinal: 42000
created: 2026-12-12
milestone: 무소속
claimed_by: worker
claimed_at: 2026-12-12T10:15+09:00
---

## Goal
<!-- kanban:goal:begin -->

<!-- kanban:goal:end -->

## Acceptance Criteria
<!-- kanban:ac:begin -->
<!-- kanban:ac:end -->

## Plan

## Notes
- 2026-12-12T01:13+09:00 — [지시서 — 오케스트레이터 2026-12-12, M4 완료기준 갭] [배경] M4 완료기준 'Kenney 검색→채택→Unity 복사 플로우'에서 **복사 단계 미구현** — kenney_adopt가 경로 반환만 함(lib.rs 주석 '복사는 이후 파이프라인 소관'). 계획 §4.5: '채택 시 파일+참조 에셋(gltf 버퍼 등)을 output 루트로 복사 + manifest 기록'. [할 것] ① adopt 시 파일을 출력 루트로 복사(충돌 시 loud — 조용한 덮어쓰기 금지) ② 참조 에셋 추적: gltf/glb의 buffer·이미지 의존 파일까지 같이 복사(규칙으로 구현) ③ manifest 기록 — 파일·출처(kenney.nl)·라이선스(CC0)·원본 경로(kenney_meta 재사용) ④ 복사 검증: 바이트 수 일치 단언 ⑤ App 채택 버튼→복사 결과 피드백. [건드리지 말 것] 인덱서 규칙·검색·컨택트시트(재사용만), 생성 파이프라인. [틀리기 쉬운 곳] ① 같은 파일 재채택 시 충돌 정책(덮어쓰기 vs 거부 — 명시적 결정 기록) ② 경로 순회 방지(채택 경로가 인덱스 밖 파일을 가리키면 거절) ③ Windows 경로 구분자.
- 2026-12-12T10:30+09:00 — 완료보고: 채택→복사(참조 추적)→검증→manifest 전체가 동작한다 ✓ — §4.5 갭 해소 / 무엇을 했나: ① **충돌 정책(명시 기록)** — 동일 내용(sha256 일치) → 멱등 스킵(disposition: unchanged, 재실행 안전), 다른 내용 → loud reject 배치 전체 사전 거절. 덮어쓰기·접미사 변경 없음 — 접미사 변경은 obj→mtllib·mtl→map_Kd 상대참조를 깨뜨리므로 ② **참조 에셋 규칙(실구조 기반)** — 실측: kenney_packs/extracted 219팩 확장자 분포 png 58022·glb 4782·obj 4768·mtl 4768·**gltf 0·bin 0** — glTF는 전부 self-contained .glb("GLTF format" 디렉터리 내용물도 .glb). 실제 사이드카 쌍은 obj→mtl(1:1)→텍스처. 규칙: obj→mtllib 파싱(없으면 동일 스텝 .mtl), mtl→map_*/bump/disp/refl(마지막 토큰=파일명 — 옵션 토큰 처리), gltf→JSON buffers[].uri+images[].uri(data: 스킵), glb→무참조. 체인 2단 재귀+순환 방지 ③ **manifest** — <out_root>/kenney_manifest.jsonl JSONL 어펜드: file·source(원본 절대)·pack·origin(kenney.nl)·license(CC0)·bytes·sha256·role(primary|reference)·disposition·adopted_at. 전 파일 복사 검증 후에만 기록 ④ **복사 검증** — dest 재독해 바이트 수+sha256 일치 단언(recovery::sha256_hex 재사용) ⑤ **경로 순회 방지** — 사용자 원문에서 '..' 조기 거절+canonicalize+starts_with(pack_root)(심링크·절대경로 탈출 잡음)+깨진 참조 loud 거절 ⑥ App 채택 버튼 → 복사 N건(바이트)+동일내용 스킵 N건+참조에셋 N건+manifest 경로 피드백, 출력 루트 입력란 추가(비우면 <앱 데이터>/output). dest = out/kenney/<팩루트 상대경로> — 참조 상대경로 유지 / 무엇을 건드리지 말 것 지켰나: 인덱서 파생 규칙·검색·컨택트시트 0변경(재사용만 — kenney_indexer는 구 adopt_assets 제거 외 0변경, 그 함수는 "경로 반환만" 하던 §4.5 이전 흔적). 생성 파이프라인·큐 0변경 / 어디서 틀리기 쉬운가: ① **Windows verbatim 함정 2건** — (a) canonicalize가 돌려주는 \?\ 경로를 베이스로 join하면 '..'가 join 단계에서 정규화되어 흔적이 없어진다(실측: blaster-kit\../outside.png → outside.png) — '..' 검사는 사용자 원문 문자열에서 join 전에 (b) verbatim 문자열을 그대로 components() 파싱하면 접두가 Prefix/Normal("?")로 깨진다 — strip_prefix 후 재파싱 ② 라이브 실기 파일 경로 테스트는 임시 디렉터리에서만 수행(사용자 실게임 프로젝트 무관 확인) / 검증: 빌드 3종 EXIT=0 — cargo check(warning 0)·cargo test **174 passed**(adopt 11: 참조체인·glb무참조·gltf-uri·mtl옵션·복사+manifest·재채택멱등·충돌loud·..거절·루트밖거절·깨진참조·빈선택)·tsc / 원시: Case 45

## Handoff

## Result
