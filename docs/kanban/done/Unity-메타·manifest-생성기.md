---
title: Unity 메타·manifest 생성기
status: done
ordinal: 13000
created: 2026-12-10
milestone: M2 후처리·게이트·Unity 출력
---

## Goal
<!-- kanban:goal:begin -->
sheet.png.meta와 manifest.json을 규격대로 생성한다
<!-- kanban:goal:end -->

## Acceptance Criteria
<!-- kanban:ac:begin -->
- [x] #1 meta가 Multiple·grid rect·spriteID를 포함한다
- [x] #2 manifest에 frame_layout이 기록된다
<!-- kanban:ac:end -->

## Plan

## Notes
- 2026-12-10T23:00+09:00 — 지시서(sprite-gen 조사 2026-12-10): [할 것] manifest에 ① frame_layout을 상태별 rect 배열(x,y,w,h)로 ② durations_ms 배열 계약(fps 등간격보다 우선) ③ 셀 재사용 허용(동일 프레임 인스턴스는 rect 공유 — 아틀라스 절약) ④ degraded_static_fallback 불리언(폴백 남발 방지 명시 필드). [건드리지 말 것] 런타임은 rect만 소비 — 알파에서 격자 추론 금지 원칙. [틀리기 쉬운 곳] rect와 Unity meta sprite rect의 좌표계(좌하 원점) 차이. 참조: sprite_gen\compose\compose_atlas.py 241-255행
- 2026-12-10T23:59+09:00 — 보강(2차 조사 D 2026-12-10): durations_ms는 균등 round(1000/fps) 원칙 — **프레임별 지속시간 변화는 프레임 복제가 담당**(복제는 셀 rect 공유라 비용 0, per-frame duration 이중 진실 금지). 셀 재사용 키=(소스인덱스, 변형, 픽셀편집, 위상). plain 변종 파일 부재는 조용한 pixel 폴백 금지 — 에러로 굽기 중단. 참조: compose\compose_atlas.py:84-208
- 2026-12-11T00:01+09:00 — 보강(2차 조사 A 2026-12-11 — 납품물 계층): **파생 캐시와 납품물 분리** — 중간 프레임은 파생 캐시(재유도 가능), 외부 소비자(Unity)는 확정 납품물(curated/상당)에서만 설치. 파생 캐시에서 직접 복사 금지 — 편집 전 이미지가 조용히 납품되는 실패 모드. 매니페스트 필수 필드: game_input·degraded_static_fallback:false·절대 rect·frame_variant·curation_applied. 참조: docs\run-contract.md §2-c, architecture.md

## Handoff
- 2026-12-11T02:22+09:00 — QUESTION: 완료보고: Unity 납품물 3종 생성기 완성 — 신규 src-tauri/src/unity_meta.rs + 커맨드 unity_generate_deliverable + serde_yaml 의존 / 구현: ①SheetLayout 단일 진실 — 게이트(G7)와 생성기가 같은 레이아웃 타입 공유(지시 요지 충족), 캔버스 각 축 2^n 강제(NPOT 슬라이스 무시 방지 — 조사문서 §4.7), 열=상태별 유니크 칸 최대·행=상태 수(sprite-gen compose_atlas 동형) ②sheet.png — 유니크 칸만 구움(셀 재사용: CellKey=소스인덱스|변형|픽셀편집|위상비트 dedup), 소스→셀 맞춤은 축소 kcentroid·확대 정수배 NEAREST(커버리지/색 분리 원칙 — 프리멀티플라이드 혼합 없음) ③sheet.png.meta — TextureImporter Multiple(2)·textureType Sprite(8)·filterMode Point(0)·mipmap 0·compression none(platformSettings textureCompression 0)·nPOT none·PPU=프리셋 타일 크기·rect 좌하단 변환 unity_y = sheetH − (genY + h)·name {base}_{state}_{k}·spriteID 32hex 유니크·internalID int64 유니크 비영 — 전부 결정론 해시 유도(재생성 시 참조 안정), R3 계약으로 TARGET_UNITY_VERSION 6000.0 LTS + GENERATOR_VERSION 상수 고정, YAML은 serde_yaml 재파싱 검증 ④manifest.json — 스키마 1.0.0·필수 5필수(game_input·degraded_static_fallback:false·절대 rect 배열·frame_variant·curation_applied)+generation(params 에코)·rects=유니크 칸 절대 rect·frame_layout=상태별 인스턴스 순서 rect 배열(재사용 시 같은 rect 반복 — Aseprite JSON 동형)·durations_ms=round(1000/fps)(half-up 정수 — 변화는 복제 담당, 이중진실 금지) ⑤납품물 계층 — write_deliverable은 curated/로만 쓰고 cache/ 밑 쓰기 거부(편집 전 이미지 조용히 납품 방지) ⑥G7 게이트 확장 — gates.rs GateId::G7Meta 신설, g7_unity_meta(layout·ids): NPOT·ID 유니크/비영/수 일치·rect 캔버스 내·칸-rect 일대일 검사(실패 조치 Regenerate), g7 stub 교체. 생성기 스스로 2^n 단언 / 검증: cargo test 71 passed(unity_meta 5 — 레이아웃 2^n+셀 재사용(4 인스턴스→3칸)·meta YAML 재파싱(Multiple/Sprite/Point/압축0/PPU/좌하단 변환 전수/spriteID 32hex 유니크/internalID)·manifest 왕복(필수 5필드+generation echo+재사용 rect 반복 단정)·G7 정상/NPOT/ID중복/ID0·curated 쓰기+cache 거부), cargo check EXIT=0(warning 0), tsc EXIT=0, 라이브 불필요(Unity 실기는 다음 임포트 실증 카드) / 이월·계약: Unity 실기 검증(AssetDatabase.LoadAllAssetsAtPath 수 일치)은 다음 카드, GET /view 상태 검사는 파이프라인 통합 카드(카드 노트 이월 완료) / 커밋: 3c3aa35

## Result
- 2026-12-11T02:25+09:00 — 리뷰어 재검증 통과. 재실행: cargo check EXIT=0(warning 0), cargo test 71 passed/0 failed/3 ignored(unity_meta 5건 전부), npx tsc EXIT=0 — PIPESTATUS 캡처. 계약 대조: ① 좌하단 변환 — unity_y = sheetH.saturating_sub(rect.y+rect.h)로 조사문서 §4.7 공식(unityY = texH − (genY + frameH))과 정확히 동일, 독립 검산: genY=0 행 → unity_y=sheetH−h(생성 좌표 첫 행=Unity 바닥행)·마지막 행 → unity_y=0, layout이 next_pow2로 시트를 키우므로 rect.y+h ≤ sheetH 항상 성립(saturating_sub는 방어선), meta_yaml_reparses 테스트가 스프라이트 전수 단정 ② TextureImporter — 조사문서와 전 필드 일치: spriteMode 2(Multiple)·textureType 8(Sprite)·filterMode 0(Point)·textureCompression 0(None)·enableMipMap 0·nPOTScale 0·PPU=프리셋 타일·pivot 0.5/0.5·alignment 0 — Unity 직렬화 enum 표준값과 일치, 필드 구조(spriteSheet.sprites[].rect/spriteID/internalID·internalIDToNameTable)도 Unity 6000.x 포맷 동형 ③ ID 결정론·비영 — FNV-1a 64 결정론 해시로 참조 안정, internalID = −(h & 0x7FFF_FFFF_FFFF_FFFF), 0 → −1 폴백으로 비영 구조 보장; 유니크는 해시 충돌 시 깨질 수 있으나 G7이 ID 중복을 검사하는 구조(질문 답: 맞음) + 테스트 유니크 단정, spriteID는 같은 입력 키의 2해시 파생이라 internalID와 동기 ④ CellKey dedup — key_string(소스|변형|픽셀편집|위상비트)로 4 인스턴스→3칸 재사용 단정 ⑤ manifest 필수 5종(game_input·degraded_static_fallback:false·절대 rect·frame_variant·curation_applied)+generation echo+frame_layout 상태별 rect 배열(재사용 반복 단정 frames[0]==frames[2])+durations_ms=(1000+fps/2)/fps half-up — 새 구현이라 사유 주석으로 충분(노트 D '변화는 복제 담당, 이중진실 금지' 일치) ⑥ G7 검사 6종 완결(NPOT·ID 유니크·비영·수 일치·rect 캔버스 내·rect 일대일)+GateId::G7Meta 신설(지난 관찰 '이월 시 GateId 확장' 이행)+SheetLayout 단일 진실 공유 ⑦ curated 쓰기 — write_deliverable이 cache/ 밑 거부+curated 착지(3파일) 테스트. YAML 재파싱 질문: 존재 단정을 넘어 값 단정(enum 숫자·PPU·compression)+좌하단 전수+유니크/비영까지 커버, Unity 고유 필드 집합 완전성은 다음 실기 카드(LoadAllAssetsAtPath 수 일치)가 예약 — 작업자 명시대로 수용. 관찰(차단 아님): g7 테스트에 ID 중복/ID0 블록이 2회 복붙 반복(무해), spriteID 독립 유니크 검사는 G7에 없음(internalID와 동기라 실질 커버).
