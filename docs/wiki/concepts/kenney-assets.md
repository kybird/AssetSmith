---
status: active
description: "Kenney All-in-1 소재 색인(FTS5·role/style/size 결정론 파생)의 실측 분포와 채택 복사 계약"
tags: [concept, kenney, sqlite, fts5]
aliases: [kenney-index, Kenney 인덱서, kenney_indexer, Kenney 채택, Kenney 소재 검색]
created: 2026-12-13
confidence: 5
---
# Kenney 소재 색인·검색·채택 (kenney-assets)

Kenney All-in-1 219팩의 PNG 를 role·style·size·tileable 로 결정론 파생해 SQLite FTS5 로 색인한다. 합성 픽스처로 세운 예상(60k 파일 ~0.5분)은 실측(700.27s·82 files/s)이 대체했다.

## First Principles
- role·style·size·tileable 은 경로·파일명에서 결정론으로 파생한다 — 같은 팩을 재스캔하면 같은 통계·같은 검색 결과.
- 파생 규칙은 추측으로 설계하지 않는다. 실제 팩 경로를 실측하고 규칙을 보강한 뒤 다시 측정한다.
- 규칙 기반 분류의 잔여(other)는 FTS5 텍스트 검색으로 커버한다 — 이름에 키워드가 남아 있다.
- 채택은 경로 반환으로 끝나지 않는다. 복사 뒤 바이트 수·sha256 재독으로 검증하고 manifest 에 남긴다.

## Details

### 인덱서 (Case 38)
- kenney_indexer.rs(스캔+FTS5+파생+검색 ~250줄), 테스트 6개(합성 픽스처 10파일 — All-in-1 구조 모방), 명령 kenney_scan/kenney_search/kenney_stats. 실제 529MB 팩은 브라우저 다운로드가 필요하다(CSRF 토큰 — curl 403).
- role = 경로 세그먼트 매칭(첫 우승: character→character, tile→tile, ui→ui, items→pickup 등 16 규칙). style = 경로 세그먼트(pixel/vector/topdown/platformer 등 12 규칙). size = 파일명 `NNxNN` 패턴. tileable = 경로에 "tile" 포함.
- FTS5 정규화: underscore/hyphen → space, 소문자화. FTS5+content rowid(kenney_fts content 테이블 kenney_assets — 트리거 자동 색인). 재개 안전(INSERT OR IGNORE).
- 합성 검증: 10파일 → 10건 인덱싱 0.03s. 필터 role=character 2건, role=tile+style=pixel+tileable=true 2건, size=16x16 2건, FTS5 "character" 2건.
- 라이선스: CC0 — kenney_meta 테이블에 source·license 기록(구현 완료).
- 인덱스 파일 위치: kenney_assets.sqlite 는 현재 CWD 에 생성된다 — 앱 데이터 디렉터리로의 이동은 후속.

### 실측 — role 규칙 16 → 29 (Case 39)

| role | 16규칙·58022건 | 16규칙 % | 29규칙·57582건 | 29규칙 % |
|---|---|---|---|---|
| other | 26,256 | 45.3% | 17,392 | 30.2% |
| tile | 20,245 | 34.9% | 20,436 | 35.5% |
| ui | 3,241 | 5.6% | 11,396 | 19.8% |
| character | 2,379 | 4.1% | 2,364 | 4.1% |
| platform | 2,044 | 3.5% | 2,000 | 3.5% |
| sprite | 1,712 | 3.0% | 1,710 | 3.0% |

- 16규칙 집계는 Preview 포함(58022건). 29규칙 집계는 Preview/Sample 제외(58022 → 57582, 440건 마케팅 이미지).
- 보강 규칙 13개 추가로 other 45.3% → 30.2%(−15.1%p). ui 3,241 → 11,396(3.5배, +14.2%p — cursor/icon/crosshair/rank/emote/input 재분류). object 278 → 346(vehicle/terrain/building), weapon 34 → 114(laser/projectile/muzzle).
- 스캔 성능: 700.27s · 82 files/s(57582 files).
- 정정: 예상(합성 10파일 → 10건 인덱싱 0.03s → 60k 파일 ~0.5분 예상)은 실측 700.27s 로 대체됐다.
- 잔여 other 30.2% 원인: character animation 프레임 파일(generic 파일명 — `adventurer_00.png`)과 개별 아트 팩의 특수 파일 구조. ML 분류·팩별 매핑 테이블은 별도 카드.
- FTS5 검색 실측: "character" 2,364 hits · "tile" 20,497 hits · "grass" 682 hits · "laser" 12 hits · "cursor" 971 hits.

### 채택(adopt) — 복사·검증·manifest (Case 45)
- 갭: M4 완료기준 "Kenney 검색→채택→Unity 복사 플로우"에서 복사 단계가 미구현이었다. kenney_adopt(lib.rs)는 `adopt_assets` 로 경로 반환만 했다("복사는 이후 파이프라인 소관"). 계획 §4.5는 채택 시 파일+참조 에셋 복사 + manifest 기록을 요구한다.
- 충돌 정책: 같은 파일 재채택 = 내용 동일 → 멱등 "unchanged"(재실행 안전). 같은 이름 다른 내용 = loud reject 사전 거절 — 접미사 변경은 obj→mtllib·mtl→map_Kd 상대참조를 깨므로 하지 않는다. 복사 전 전수 충돌 검사로 배치 전체를 사거절한다(반쪽짜리 배치 방지).
- 복사 검증: 바이트 수+sha256 재독 단언. manifest `<out_root>/kenney_manifest.jsonl` JSONL 어펜드(origin kenney.nl·license CC0·원본 경로·disposition).
- dest = `<out_root>/kenney/<팩루트 상대경로>` — packRoot 가 팩 1개면 팩명 없음, extracted 전체면 rel 에 팩명 포함. 양쪽 다 참조 상대경로 유지.
- 실구조(kenney_packs/extracted, 219팩): png 58022 · svg 5994 · fbx 4790 · glb 4782 · obj 4768 · mtl 4768 · gltf 0 · bin 0 — glTF 는 전부 self-contained .glb. 실제 사이드카 쌍은 obj→mtl(1:1)→Textures/*.png(`mtllib blaster-a.mtl`, `map_Kd Textures/colormap.png`).
- adopt.rs 테스트 11: 참조 체인(obj→mtl→텍스처)·glb 무참조·gltf uri(data: 스킵)·mtl 옵션 토큰·복사+manifest·재채택 멱등(unchanged 3건·copied_bytes 0)·충돌 loud(기존 파일 불변)·`..` 거절·루트 밖 거절·깨진 참조 거절·빈 선택 거절. 전체 174 passed(0 failed), cargo check warning 0, tsc EXIT=0.

## Related
- [[style-anchor]] — 색인된 애셋을 생성 참조로 주입
- [[windows-msys-path-quirks]] — 채택 경로 게이트의 verbatim·`..` 함정
- [[recovery-policy]]
- [[tune-from-measured-distribution]] — 예상을 실측 분포로 대체
- [[what-is-implemented]] — 구현 범위

## Grounding (References)
- [[2026-12-11]] — Case 38, 39 · hash:e5e604c, hash:02b01f0, hash:56f8b8c
- [[2026-12-12]] — Case 45
