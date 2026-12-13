---
status: active
description: "Unity 6 batchmode에서 슬라이스 설정은 손작성 meta가 아니라 importer API로만 신뢰된다"
tags: [concept, unity, m2]
aliases: [Unity 임포트 API, SetSpriteRects, 에디터 스크립트 batchmode]
created: 2026-12-13
confidence: 5
---
# unity-importer-api
Unity 6000.3 batchmode에서 손작성 .meta 파일로는 슬라이스 설정이 신뢰되지 않고, importer API를 호출하는 에디터 스크립트가 유일한 신뢰 경로다. 납품물 설계(unity-deliverable)가 세운 손작성 .meta 생성은 이 실증으로 폐기됐다.
## First Principles
- Unity meta는 YAML이라 텍스트 편집이 가능해 보이지만, asset pipeline이 임포트 시 meta를 덮어쓴다(Case 25).
- 신뢰 경로는 공식 importer API다 — internal 구현체는 리플렉션으로만 접근한다(Case 25).
## Details
**손작성 .meta가 신뢰되지 않는 이유(Case 25 — Unity 6000.3 batchmode)**
- meta를 미리 배치해도 Unity가 시작 시 기본값으로 덮어쓰거나 무시한다 — 구 필드 포함 시 파싱 실패, 신규 필드만 있으면 부분 적용 후 덮어씀.
- `SpriteSheet`/`SpriteMetaData` 구 API는 Unity 6에서 제거됨(컴파일 에러).
- `ISpriteEditorDataProvider`의 TextureImporter 구현체(TextureImporterDataProvider)는 internal — public factory도 internal.
**유일한 신뢰 경로(Case 25)**
- importer API로 textureType/spriteMode/filterMode 등을 설정한다.
- 리플렉션으로 internal data provider에 접근해 `SetSpriteRects` + `Apply` + `SaveAndReimport`.
- 공식 importer API를 사용하는 에디터 스크립트를 배치하고 executeMethod로 구동한다.
- 검증 결과(unity-verify/proj/Assets/verification-result.json): ok:true, sprites:3. sprites 3개 로드, importer settings(Multiple 2 · Sprite 8 · Point 0 · mipmap off · compression none · PPU 32), AnimationClip .anim 에셋 생성.
- AssetSmithVerifier.cs는 scripts/reference에 보존 — 후속 파이프라인 통합 카드가 이 패턴을 재사용한다.
## Related
- [[unity-deliverable]] — 납품 3종 중 .meta의 생성 설계(손작성은 폐기)
- [[hand-written-unity-meta]] — 이 실증이 남긴 반패턴
- [[verification-layers]] — 실기 검증 층
## Grounding (References)
- [[2026-12-10]] — Case 25 · hash:3c3aa35
