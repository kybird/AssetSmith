---
status: active
description: "손작성 .meta YAML로 Unity 슬라이스를 설정하면 batchmode가 시작 시 기본값으로 덮어쓰거나 무시한다 — 신뢰 경로는 importer API뿐이다"
tags: [anti-pattern, unity, deliverable]
aliases: [meta 직접 쓰기, 손작성 meta]
created: 2026-12-13
confidence: 5
---
# .meta YAML을 손으로(또는 생성기로) 써서 납품한다
Unity 6000.3 batchmode는 손작성 .meta를 시작 시 기본값으로 덮어쓰거나 무시한다.

## Failure Mode
- **생성기의 검증은 재파싱까지**(12-10 Case 24): src-tauri/src/unity_meta.rs(5 tests)가 납품물 3종(sheet.png·sheet.png.meta·manifest.json)을 내고, `meta_yaml_reparses_with_unity_contract`가 serde_yaml 재파싱으로 textureType 8·Point(0)·PPU·bottom-left 변환·spriteID 32hex 유니크를 단정한다.
- Unity meta 전체 필드 재현은 기각(필드 100여 개) — 파싱 가능 YAML + 필수 필드가 계약, 재파싱 검증으로 보완.
- **실기 검증 결과**(12-10 Case 25) — Unity 6000.3 batchmode에서 손작성 .meta 파일을 통한 슬라이스 설정은 신뢰할 수 없다:
  1. meta를 미리 배치해도 Unity가 시작 시 기본값으로 덮어쓰거나 무시한다 — 구 필드 포함 시 파싱 실패, 신규 필드만 있으면 부분 적용 후 덮어씀.
  2. `SpriteSheet`/`SpriteMetaData` 구 API는 Unity 6에서 제거됨(컴파일 에러).
  3. `ISpriteEditorDataProvider`의 TextureImporter 구현체(TextureImporterDataProvider)는 internal — public factory도 internal.
- Unity meta는 YAML이라 텍스트 편집이 가능해 보이지만 Unity의 asset pipeline이 임포트 시 meta를 덮어쓴다.
- 정정: Case 24는 Unity 임포트 실증 카드에서 실기 검증 실패 시 필드 보정은 템플릿 수정만으로 충분하다고 봤으나, Case 25가 meta 직접 쓰기를 폐기하고 공식 API 경로를 확정했다.

## Prevention Checklist
- importer API로 textureType/spriteMode/filterMode 등을 설정한 뒤 리플렉션으로 internal data provider에 접근해 `SetSpriteRects` + `Apply` + `SaveAndReimport` — 이것이 유일한 신뢰 경로다.
- 에디터 스크립트를 executeMethod로 구동해 실제 임포트를 검증한다 — 실측은 `sprites 3개 로드 ✓, importer settings (Multiple 2 · Sprite 8 · Point 0 · mipmap off · compression none · PPU 32) ✓`, AnimationClip .anim 에셋 생성 ✓.
- 납품 .meta는 참고용으로 간주한다 — 앱에서 Unity .meta를 직접 생성하는 대신 공식 importer API를 사용하는 에디터 스크립트를 배치하고 executeMethod로 구동한다.

## Related
- [[unity-importer-api]] · [[unity-deliverable]] · [[verification-layers]]

## Grounding (References)
- [[2026-12-10]] — Case 24, 25 · hash:074424e, hash:3c3aa35
