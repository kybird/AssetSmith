---
status: active
description: "Unity 납품물 3종의 저장 계약과 스튜디오 내보내기가 지켜야 할 경로·형식 규칙"
tags: [concept, m2, unity, deliverable]
aliases: [Unity 납품물, 납품 3종, save_unity_deliverable]
created: 2026-12-13
confidence: 3
---
# unity-deliverable
Unity 납품물은 3종(sheet.png·sheet.png.meta·manifest.json)이며 게이트 G7과 생성기가 같은 SheetLayout 타입을 공유한다. 스튜디오 내보내기는 첫 반환 값만 저장해 .meta·manifest.json을 버린 결함을 거쳐 `save_unity_deliverable`(출력 폴더 입력 포함, 절대 경로만)로 바로잡혔다.
## First Principles
- 납품 3종은 한 번에 저장한다 — 반환 값 일부만 저장하고 나머지를 로그로 흘리면 납품이 깨진다(Case 66).
- 검사 대상이 생성 결과와 정확히 일치하도록 게이트(G7)와 생성기는 같은 레이아웃 타입을 쓴다(Case 24).
- 파생 캐시는 납품물이 아니다 — write_deliverable은 curated/로만 쓰고 cache/ 밑 쓰기는 거부한다(편집 전 이미지 조용히 납품 방지, Case 24).
- 필드명이 곧 계약이다 — 이름이 png면 내용물도 png여야 한다(Case 48).
## Details
**저장 계약(Case 24 — unity_meta.rs 5 tests)**
- 캔버스는 각 축 2^n 강제(NPOT 슬라이스 무시 방지). 생성기는 자기 레이아웃을 스스로 단언(assert 2^n).
- 좌하단 원점 변환: unity_y = sheetH − (genY + h) — top-left 생성 좌표와 Unity 좌표계의 유일한 접점. 테스트가 변환식 자체를 단언.
- 셀 재사용: CellKey(소스 인덱스·변형·픽셀편집·위상 비트) dedup — 유니크 칸만 구워지고 frame_layout의 rect 배열은 인스턴스 순서 그대로(재사용 시 같은 rect 반복, Aseprite JSON 동형).
- durations_ms = round(1000/fps) 균등(half-up 정수 나눗셈) — 프레임별 지속시간 변화는 복제(rect 공유라 비용 0)가 담당, 이중 진실 금지.
- G7 게이트 확장: NPOT·internalID 유니크/비영·rect 캔버스 내·칸-rect 일대일.
- 실측: 1024 소스(32px 격자) → 32×32 캔버스, 5칸(셀 재사용으로 4 인스턴스+2 상태), durations 100ms, bottom-left 변환 전수 일치.
- 정정: 손작성 .meta 생성 설계(Case 24)는 Unity 6 실증(Case 25)으로 신뢰 불가 — importer API 경로가 남는다.
**스튜디오 내보내기 결함 2건(Case 66·69)**
- 증상: [Unity로 내보내기] 뒤 `그 폴더에는 PNG 3장만 있다` — .meta·manifest.json은 디스크에 없다. `unity_generate_deliverable`은 sheet_png_base64·sheet_meta_yaml·manifest_json·g7·layout을 돌려주는데 exportUnity는 첫 값만 `save_result`로 저장하고 manifest_json은 콘솔 상세 기록에만 넣었다.
- 원인: 납품 3종을 디스크에 쓰는 경로는 output_dir을 받는 일괄·t4·t5 실행에만 있었다. 스튜디오는 생성을 `outputDir: null` 로 부르고 승인 뒤 조립 결과를 받아 쓸 명령이 없었다. 설계의 백엔드 변경 0 가정은 실행 없이 세운 것이었다.
- 수정: 새 명령 `save_unity_deliverable`(기존 `unity_meta::write_deliverable` 재사용 → `<base>/curated/sheet.png`·`sheet.png.meta`·`manifest.json`), 인스펙터 내보내기 섹션에 출력 폴더 입력(`BrowseField`), 내보내기 탭은 묶음 폴더를 보인다.
- 증상: 상대 경로 거절 시험을 빨강 확인하려고 돌렸더니 시험 실패 전에 함수가 성공해 `src-tauri/assets/out/x/curated/{manifest.json,sheet.png,sheet.png.meta}`가 소스 트리에 실제로 생겼다.
- 수정: 출력 폴더는 절대 경로만 — 뒷단 loud reject 거절 + 시험 `unity_deliverable_rejects_relative_target_dir`(커밋 8e151a6), 결과는 단추 옆 한 줄(`exportFailedNote`/`exportSavedNote`, 커밋 f69d006). 경로 입력이 자유 텍스트(폴더 대화상자 + 직접 입력)인데 뒷단에 검증이 없었다.
- 교훈: 성공하면 안 되는 입력의 빨강 확인은 부작용을 남길 수 있다 — 돌린 뒤 `git status`로 바깥 파일이 생겼는지 본다.
**딜리버러블 필드 결함(Case 48 — T7)**
- 증상: `T7 texture: PNG 디코딩 실패 The image format could not be determined` — `T7Report.texture_png_base64`가 raw RGBA 버퍼를 base64로 실어 보냈다. 필드명과 계약은 PNG인데 내용물은 아니었다.
- 소비자 2곳이 조용히 깨졌다 — App.tsx의 `<img src="data:image/png;base64,...">` 미리보기, lib.rs t7 명령의 `t7-texture-{size}.png` 파일 기록. 유닛 테스트만 raw RGBA를 가정해 통과 — 계약 위반이 테스트에도 스며 있었다.
- 통합 스위트의 소비자 관점 단언(PNG 디코딩 가능)만이 잡았다. 수정 후 189 passed.
- raw의 unity-deliverable 링크 23건(12-11 15·12-12 8) 대부분은 큐·Kenney·복구 등 납품과 무관한 본문에 붙은 일반 태그다 — 이 페이지는 실제 납품 Case만 근거로 한다.
## Related
- [[unity-importer-api]] — Unity 6에서 신뢰되는 임포트 경로
- [[sheet-spec]] — 시트 규격
- [[studio-integration]] — 내보내기 화면·명령 연결
- [[quality-gates]] — G7 Unity .meta 유효성
- [[curation-sidecar]] — 굽기가 읽어 적용하는 선택·순서
- [[hand-written-unity-meta]] — 이 납품 설계가 빠졌던 함정
## Grounding (References)
- [[2026-12-10]] — Case 24, 25 · hash:074424e, hash:3c3aa35
- [[2026-12-12]] — Case 48, 66, 69 · hash:34c6ebd, hash:f69d006, hash:8e151a6
