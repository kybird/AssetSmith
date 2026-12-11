---
title: Unity 임포트 실증
status: done
ordinal: 14000
created: 2026-12-10
depends_on: ["Unity 메타·manifest 생성기"]
milestone: M2 후처리·게이트·Unity 출력
---

## Goal
<!-- kanban:goal:begin -->
Unity에 복사만으로 슬라이스된 스프라이트 로드를 증명한다
<!-- kanban:goal:end -->

## Acceptance Criteria
<!-- kanban:ac:begin -->
- [x] #1 Unity 2D 프로젝트에서 슬라이스와 애니메이션 프리뷰가 동작한다
<!-- kanban:ac:end -->

## Plan

## Notes
- 2026-12-11T10:59+09:00 — RESUMED: 재작업: 42d02c5 커밋이 lib 호출부 미갱신으로 cargo check/test 컴파일 실패(E0308). 재현: cd src-tauri && cargo check → src/lib.rs:80:56 error[E0308] mismatched types: expected &DeliverableRequest, found DeliverableRequest. 원인: 42d02c5가 unity_meta.rs의 generate_deliverable 시그니처를 (req: DeliverableRequest) → (req: &DeliverableRequest)로 바꾸고 texture_importer_meta를 render_meta(canonical_template 인자 추가)로 교체했으나, 유일한 외부 호출부 lib.rs:80은 갱신 없음 — 커밋 전 빌드 검증 누락(E3F0040 시점 통과를 42D02C5까지 유효하다고 착각). 수정: lib.rs:80을 unity_meta::generate_deliverable(&req)?로 변경(한 글자). 내부는 이미 올바름 — unity_meta.rs:620이 include_str!(../../docs/reference/unity-6000.3-canonical.meta)로 canonical을 내장해 render_meta를 정상 호출. 수정 후 cargo check·cargo test·tsc 3종 재실행 필수(42d02c5 이후 상태 기준)하고 재handoff. 참고 — 나머지 검증은 모두 통과 수준으로 확인 완료: ①verification-result.json 실물 대조 ok=true·spriteCount=3·importer settings 전 항목(Multiple/Sprite/Point/PPU 32/mipmap off/compression none)·anim 생성·exit 0 ✓ ②아키텍처 발견 증거 충분 — 579DDD1에 unity-6000.3-canonical.meta(Unity 실출력) vs unity-ours-failed.meta(실패본) 대조 보존, Case 25 발견 4건(meta 덮어쓰기·구 API SpriteSheet/SpriteMetaData 제거·TextureImporterDataProvider internal·importer API+리플렉션 경로) 기술적이고 구체적 ③C# 검증기 — public factory→internal 어셈블리 순회 2단계 폴백, 파손 시 'no sprite data provider available' 명시적 실패 기록(조용한 통과 없음), actualUnity 필드로 실측 버전 추적, exit 코드 계약 ④계획 §4.7 'PNG+.meta 직접 기록'과의 어긋남은 raw Case 25 Impact에 기록됨 — 완료기록 승격 시 계획 정정 사항으로 반영할 것(오케스트레이터 통보 필요). 이 건은 컴파일 파손 1건만 잡으면 통과 선이다.
- 2026-12-11T11:01+09:00 — 완료보고(반송 재작업): 42d02c5 컴파일 파탄 수정 완료 — lib.rs:80 generate_deliverable(&req) 한 줄 수정(E0308 해소) / 빌드 3종 재실행(42d02c5 이후 상태 기준): cargo check EXIT=0 · cargo test EXIT=0(72 passed, 0 failed) · tsc --noEmit EXIT=0 / 원인: 후속 수정 커밋 전 빌드 재검증 누락 — 원시 Case 26 기록, 재발 방지 계약(커밋 추가마다 빌드 3종 재실행) 수립 / 기존 물증(ok=true·스프라이트 3·anim)은 불변 — 리뷰어 확인대로 42d02c5의 unity_meta.rs 측은 정상 / 커밋: 본 수정 커밋(신규 1개)

## Handoff
- 2026-12-11T10:53+09:00 — QUESTION: 완료보고: Unity 6000.3.10f1 batchmode 실증 완료 — 공식 importer API 경로 확정(손작성 meta 폐기) / 검증: importer settings 전 항목 OK(Multiple(2)·Sprite(8)·Point(0)·mipmap off·compression none·PPU 32) + sprites 3개 로드 ✓ + AnimationClip .anim 에셋 생성 ✓ + exit code 0 / 실측 버전: Unity 6000.3.10f1 (TARGET_UNITY_VERSION=6000.0 LTS와 동일 6000 LTS 스트림 — 차이 기록) / 핵심 발견(raw Case 25): 손작성 meta는 Unity 6 asset pipeline이 덮어쓰거나 무시 — 공식 importer API(UnityEditor.U2D.Sprites.SpriteDataProviderFactory + ISpriteEditorDataProvider) 경로가 유일한 신뢰 경로, 검증 스크립트는 docs/unity-verify/AssetSmithVerifier.cs에 보존 / 라이선스: 정상 활성화 확인(LicenseClient 연결 ✓), handoff 불요 / 이월: Unity 에디터 GUI에서 애니메이션 프리뷰 육안 확인은 다음 카드(별도 Unity 세션 필요) / 커밋: e3f0040
- 2026-12-11T11:02+09:00 — QUESTION: 완료보고(반송 재작업 종결): lib.rs:80 generate_deliverable(&req) 한 줄 수정 — E0308 해소 / 빌드 3종 재실행(42d02c5 이후 상태 기준): cargo check EXIT=0 · cargo test EXIT=0(72 passed, 0 failed) · tsc --noEmit EXIT=0 / 무엇을 건드리지 않았나: unity_meta.rs·docs/unity-verify 물증 불변(리뷰어 확인대로 42d02c5 측 정상) / 어디서 틀렸나: 후속 수정 커밋 전 빌드 재검증 누락 — 원시 Case 26 기록 + 재발 방지 계약(커밋 추가마다 빌드 3종 재실행) / 커밋: f0b4c96

## Result
- 2026-12-11T11:05+09:00 — 리뷰어 재검증 통과(반송 재작업 — 재실행 명령·EXIT 기록). f0b4c96 이후 상태 기준 직접 재실행: cd src-tauri && cargo check --message-format short → EXIT=0(E0308 해소 확인), cargo test → 72 passed/0 failed/3 ignored EXIT=0(이전 카드 기록 71은 42d02c5의 render_meta 테스트가 반송 시점 컴파일 실패로 미집계였던 것 — f0b4c96은 lib.rs 1행만 변경, 테스트 미추가라 수 불일치 아님), cd 루트 && npx tsc --noEmit → EXIT=0 — 전부 PIPESTATUS/0 캡처. lib.rs:80 수정 확인: generate_deliverable(req) → generate_deliverable(&req) 참조 전달(diff 단일 행). Case 26 존재(docs/raw/2026-12-11.md 신설) + 내 반송 지적 오류 문자 그대로 인용(error[E0308]·lib.rs:80:56·expected &DeliverableRequest found DeliverableRequest·EXIT=101) + Wrong Code 블록 + '후속 수정 커밋 전 빌드 재검증 누락' 원인 명시 — 재발 방지 계약(커밋 추가마다 빌드 3종 재실행) 기록 확인. 기존 물증 불변: git log/diff로 docs/unity-verify/가 e3f0040 이후 0 변경 — verification-result.json(ok=true·spriteCount=3·PPU 32·anim)·AssetSmithVerifier.cs·canonical/failed meta 대조 자료 모두 유효. 반송 노트의 긍정 부분(아키텍처 발견 importer API 경로·계획 §4.7 어긋남의 raw Case 25 기록·GUI 육안 이월) 재확인 불변. AC#1 충족 — done 종결.
