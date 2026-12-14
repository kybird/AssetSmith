# 조사 — 픽셀아트 생성 AI 도구·전문가 픽셀아트 툴의 UI/UX (2026-12-14)

> 발단: 사용자 지시 — "요새 이런 종류 프로그램 많을 거야, 기존에 전문가들이 쓰던 툴을 참조해도 좋을 것 같다."
> 조사 방법: 웹(공식 사이트·공식 문서·API 레퍼런스·커뮤니티). 로컬 실행 실측이 아니다. 제품 페이지 서술은 그 제품이 주장하는 것임을 유의해 읽는다. 읽기 전용 조사 — 코드 수정 없음.
> 대상: Retro Diffusion, PixelLab.ai, Aseprite(+AI 확장), Pixelorama·LibreSprite, 스프라이트 시트 워크플로 관례.
> 하드 제약: 외부 API 금지·로컬 16GB (기존 조사 문서와 동일).

## 0. 한눈 요약 — AssetSmith 채택 후보

| # | 패턴 | 출처 툴 | AssetSmith 적용점 | 우선순위 |
|---|---|---|---|---|
| 1 | **프레임 재생 프리뷰** — 편집 중 실시간 재생(태그/범위 지정, FPS 조절) | Aseprite 프리뷰 창(F7)·LibreSprite "Real-time animation previews" | 생성된 클립(walk 등)을 그 자리에서 재생. 정지 이미지 검토만으로는 타이밍 결함이 안 보인다(§6.3) | P0 |
| 2 | **배치 후보 격자 + 선택** — 한 번에 N장 생성, 후보 격자에서 골라 계속 | RD `num_images`(스타일별 최대 16), PixelLab "Generate a few rotations and pick the easiest to fix" | 지금의 단일 결과 흐름을 후보 N장 → 선택 → 해당 seed/설정 유지로. seed 재현("Same seed + settings ≈ same image") | P0 |
| 3 | **시트 격자 오버레이 + 1:1 확대** — 셀 경계·간격을 그려서 보여줌 | Aseprite 그리드/Export 시트 미리보기, Sprite Sheet Studio의 "preview/tuning grid layout before export" | 시트 배치 전에 셀 경계·프레임 오프셋을 오버레이로 미리 보기. 픽셀 정합성 검증(§6.1) | P0 |
| 4 | **부분 재생성(인페인트) 마스크** — 바꿀 곳만 검게 칠하고 나머지 고정 | PixelLab "The model can only modify the black parts, anything else will be left unchanged", RD "Repaint just one area" | 캐릭터별 실패 프레임 전체 재생성 대신 영역 지정 재생. 기존 '부분 재생성' 조사(2026-12-12-partial-regen-trial.md)와 UX 접합 | P1 |
| 5 | **생성 단계 팔레트 잠금** — 입력 팔레트로 출력 색을 제약 | RD `input_palette`("Constrain output colors to a palette image"), "Lock a palette and your whole set matches" | 내보내기 때 32색으로 줄이는 지금 방식을 '생성부터 공유 팔레트 제약'으로 당김. 캐릭터 정의에 팔레트 저장(2026-12-13 조사의 빈칸) | P1 |
| 6 | **이니셔티브 루프 UX** — 결과를 다시 입력으로, 강도는 점증 | PixelLab 반복 루프: init image → rough fix → init image strength 점증 | 승인된 프레임이 다음 프레임의 init/reference가 되는 명시적 흐름. walk-hd가 master-reference 한 장만 쓰는 것을 프레임 단위로 확장 | P1 |
| 7 | **태그 = 클립 경계** — 한 스프라이트 안에 여러 애니를 이름 붙은 범위로 | Aseprite 태그("Loop" 태그, F2, Forward/Reverse/Ping-pong), Pixelorama frame tags | `clips` 모델과 정합. 내보낼 때 태그별 시트 분리/JSON 메타 | P1 |
| 8 | **회전 시트를 한 번에** — 1장의 정면 레퍼런스에서 8방향을 3×3 시트로 | PixelLab "Create 8 rotations (Pro)"(3×3 시트), RD `rd_advanced_animation__rotate` + `return_spritesheet`(3×3) | directions 클립의 4/8방향 생성 프리셋. RPG Maker식 3프레임×4방향과 궁합 | P2 |
| 9 | **타일링 미리보기** — 캔버스 옆에 2×2 반복 배치로 이음새 확인 | Aseprite Tiled Mode(View > Tiled Mode), RD `tile_x/tile_y`, Pixelorama/LibreSprite tiled drawing mode | 타일셋·바닥 에셋에서 이음새 검증 뷰 | P2 |
| 10 | **엔진 프리셋 내보내기** — RPG Maker 3×4@48, Godot AnimatedSprite2D용 등 | RD "Godot AnimatedSprite2D, Unity sprite slicing, GameMaker or Aseprite" 호환 문구, SpriteSheets.ai의 RPG Maker 템플릿, Aseprite Export Sprite Sheet의 JSON | 시트 배치·파일명($ 접두어 등) 프리셋 + 그리드 메타 JSON 사이드카 | P2 |

---

## 1. 공통 지형 — 생성 AI 픽셀 툴의 진입점 셋

두 AI 툴 모두(RD·PixelLab) 같은 세 갈래로 배포한다. 이것 자체가 패턴이다.

1. **에디터 내장형** — RD는 Aseprite 플러그인(원조 출신), PixelLab은 Aseprite 확장 + Pixelorama 통합. 생성이 캔버스·레이어 안으로 들어와서 "Seamless AI-powered generation inside your Aseprite workflow"가 된다. [S3][S9]
2. **웹 제너레이터형** — 프롬프트+옵션 → 후보 N장 → 선택 → 시트/GIF 내보내기. RD 웹 "Generator"가 대표. [S4]
3. **에이전트형(MCP/API)** — RD "41 hosted MCP tools" (mcp.retrodiffusion.ai, Claude Code/Cursor/Codex/VS Code), PixelLab도 "remote HTTP server ... there is nothing to install" + Godot 전용 툴링. AssetSmith류 도구와 직접 경쟁하는 형태. [S4][S9]

AssetSmith 시사점: 이들 툴은 '편집기 밖 생성기'가 아니라 '편집기 안 생성기'로 수렴했다. AssetSmith가 ComfyUI를 로컬 엔진으로 쓰더라도 UI 계약은 **캔버스/시트 중심**이어야 한다.

---

## 2. Retro Diffusion

### 2.1 표면 구성
웹 Generator + Toolkit(캔버스 옆 편집 도구), 무료 브라우저 도구 모음("Pixel Art Fixer", "Image to Pixel Art", "Color Reducer", "Palette Converter", "Palette Extractor", "K-Centroid Downscale", "Outline Generator", "Pixel Art Rotate", "Sprite Sheet Slicer", "Sprite Sheet Maker", "Sprite Sheet to GIF"), Aseprite 플러그인, Blockbench 통합, REST API v2, MCP 41개. 모델은 RD Pro(최대 256px)/RD Core(최대 512px)/RD Lite/Tilesets/Low-Poly 3D/Retro Craft/Advanced Animations, 스타일 84종 + "My Styles — Train a style on a handful of your own images". 동시 작업 "Queue up to five jobs at once". [S4][S5]

### 2.2 ① 단일 이미지→시트 흐름
애니 프리셋: "Walking, Idle, Attack, Jump, Crouch, Destroy, Rotate, Subtle Motion, Custom Action — 4 to 16 frames, looping, transparent backgrounds and sheet export built in". 애니 페이지의 4단계 흐름: "Pick a character"(생성 또는 업로드) → "Choose the action"(동작+방향) → "Generate frames"(그리드 고정·팔레트·윤곽 일관) → "Export"(GIF 또는 시트). 회전은 업로드 1장에서 나머지 7방향을 만들어 3×3 시트로 돌려준다(`rd_advanced_animation__rotate` + `return_spritesheet: true`). [S4][S5]

### 2.3 ② 배치 후보와 선택
API 기준 `num_images` 필수 — "up to 16 for most styles", 초과값은 거절 대신 스타일 최대치로 클램프. `seed` — "Same seed + settings ≈ same image". 웹 UI에서 후보 격자 → 선택 → 이어서 편집하는 흐름(동시 작업 5개 큐). [S5]

### 2.4 ③ 픽셀 정확성
해상도 12–512(스타일별 상한), "from 16×16 icons up to 384×384 scenes", `upscale_output_factor`로 1×(원본) 또는 nearest-neighbor 정수 배율 다운로드. 애니 페이지 주장: 비디오 AI는 픽셀이 "drift, outlines wobble and the palette shifts" 하지만 RD는 "on the pixel grid itself"에서 애니 — 배지로 "1 px Grid-locked frames". RD Flow 64는 범용 diffusion 파인튜닝이 아니라 픽셀아트 전용 처음부터 모델("rather than fine-tuning generic diffusion models, which 'fight their own design'"). [S4][S5][S6]

### 2.5 ④ 팔레트·색 일관성
API `input_palette` — "Constrain output colors to a palette image" (팔레트 이미지를 색 제약으로 투입). `return_pre_palette` — 양자화 전 이미지도 함께 받기. 마케팅 문구 "Lock a palette and your whole set matches", 캐스트 전체가 한 색 세트를 공유. 무료 도구로 Palette Converter("Recolor art to any palette, Lospec included")·Palette Extractor("export .gpl, .hex, .ase")·Color Reducer·Color Style Transfer("Borrow another image's colors"). `reference_images` 최대 9장(RD Core/Pro)로 캐릭터 일관성 유지. [S4][S5]

### 2.6 ⑤ 애니 프레임 미리보기
출력이 GIF + 스프라이트 시트 쌍. `frames_duration`은 4·6·8·10·12·16 중 선택. 엔진 호환 명시: "Godot AnimatedSprite2D, Unity sprite slicing, GameMaker or Aseprite". 애니 프리뷰 자체는 웹에서 GIF 재생. [S4][S5]

### 2.7 Aseprite 확장의 특이점
itch.io 페이지 기준: "Runs locally in Aseprite", 도구는 "Sprite" 메뉴와 Help > "Retro Diffusion Tools"/"Retro Diffusion Scripts" 아래. "Tiling" 수정자(다른 수정자와 강도 섞기 가능), "Neural Pixelate"(이미지→픽셀아트), "Neural Resize", "Neural Detail", "Palettize"(smart color reduction, text guided palette creation), "Color Style Transfer", "Pixel Art Background Removal", PixFix 필터(고아 픽셀·선 정리). **단, "The extension can't handle any kind of animation"** — 애니·시트는 웹/API(크레딧)만. 로컬 생성에 컨트롤넷·커스텀 LoRA 지원. [S3]

---

## 3. PixelLab.ai

### 3.1 표면 구성
"Simple Web Creator"(브라우저 전체 실행·모바일 지원, PixFlux/BitForge 모델), "Characters (NEW)" — "Instant character creator for 4/8 directional animated sprites", 텍스트 프롬프트로 만들고 원클릭 애니·스프라이트 시트 내보내기, "PixelLab Pixelorama (In-browser Editor)" — 오픈소스 Pixelorama에 AI 도구 통합(데스크톱 브라우저만), Aseprite 확장(v1.3+), API+Python SDK, MCP("Godot-specific tooling for headless game development"). [S9]

### 3.2 캔버스 크기 '계약'
rotate 도구: "128x128, 64x64, 32x32, and 16x16"만 받고, "choose the smallest canvas size that still fits". 스켈레톤 애니는 256/128/64/32/16. 8-rotations는 프레임당 최대 168×168. 범용 크기를 허용하지 않고 **정규 캔버스로 강제**하는 게 픽셀 정확성의 첫 관문. 8-rotations는 3×3 격자(8방향+중앙 레퍼런스)로 한 번에 반환, 방향은 "south, south-east, east, north-east, north, north-west, west, south-west". [S10][S12]

### 3.3 ② 배치 후보→선택→수정의 정석 루프
rotate 문서의 4단계(원문 인용):
1. "Generate a few rotations and pick the easiest to fix."
2. "Do very rough manual fixes."
3. "Generate new frames using the roughly fixed frames as init images. Use inpainting to freeze the parts that you do not want to be changed."
4. "Repeat from step 3 and gradually increase the init image strength as you get closer to what you want."

AI 결과를 '완성품'이 아니라 '고치기 쉬운 후보'로 취급하는 공식 워크플로. getting-started도 같은 루프: "It's usually a good idea to start from an init image", 이니셔티브 이미지는 "a very rough sketch"도 좋다. [S10][S11]

### 3.4 인페인트 마스크 UX
Inpaint 실행 시 "will create a new layer on top of the generated image" — 그 레이어에 바꿀 곳을 검게 칠한다. "The model can only modify the black parts, anything else will be left unchanged." 출력 방식 "Modify current layer" 선택 시 결과가 현재 레이어에 직접 반영. 자유 손 스케치(예: 파이어볼 낙서)에 인페인트 마스크를 얹고 재생성도 가능. [S11]

### 3.5 스켈레톤 애니 (가장 정밀한 제어)
캐릭터 프레임에 "Set reference" 하면 "estimate skeleton"으로 리그 자동 생성. 스켈레톤은 "Pose - PixelLab" 레이어에 저장되어 이미지·Aseprite 파일로 내보내 다른 캐릭터에 재사용. 두 가지 만들기: 템플릿 애니를 크기/위치 맞춰 "Insert template", 또는 기존 애니 프레임(예: 2→5)을 가져와 "Set animation"으로 자동 부착 후 "Edit skeleton"(Ctrl+Space+E) 손보기. 생성 세팅이 프레임 단위 배치다: "Freeze 1 -> Generate 2 frames"(권장 첫 패스), "Freeze 2 -> Generate 1 frame", "Custom"(프레임 1·3·4는 고정, 프레임 2는 팔만 인페인트). 고급 옵션 "fixed head" → "always"로 얼굴 고정. [S13]

### 3.6 레퍼런스 유지 장치
공통 옵션: Reference image + "Guidance weight"(원본 이미지용과 Action description용 따로), "Character description"/"Negative description", "Camera view"/"Direction", "Target Palette", "Init image", "Seed". 애니 도구의 conditioning 3모드: idle 한 장 → 3프레임 생성 / 3프레임 → 다음 1프레임 생성 / 첫·끝 포즈 → 사이 2프레임 보간. 애니 출력은 "4 animation frames" 개별 프레임으로 돌아오고 시트로 묶어주지 않는다 — "you pick, reorder, and manually fix them to assemble the final animation". [S14][S10]

### 3.7 도구 목록 규모
애니(Animate with text New/Pro, animation-to-animation, skeleton, edit-animation-pro, transfer-outfit-pro, re-pose, interpolation, create-animations-automatic), 인페인트 3종, 이미지 생성(style/pose-to-image/image-to-pixel-art/instant-character/multi-image), 편집(rotate, create-8-rotations-pro, resize, unzoom-pixelart, remove-background), 타일(create-map, create-tileset, create-isometric-tile, create-tiles-pro, extend-map), 색(reduce-colors), UI(create-ui-elements). [S12]

---

## 4. Aseprite — 전문가 표준의 UX 자산

### 4.1 타임라인·프레임·태그
"timeline gives you total control over frames, layers, and cels". 기본 흐름: 첫 프레임 작화 → `Alt+N` 프레임 추가 → `,`/`.` 탐색 → Enter 재생 → **태그**로 프레임 범위에 이름. 태그는 "separate different animations of the same sprite" 용도. F2 두 번(첫 번째는 기본 "Loop" 태그 생성). 태그의 "the most interesting property"는 "Animation Direction" — "Forward", "Reverse", "Ping-pong". [S15][S16]

### 4.2 프리뷰 창
F7 또는 View > Preview. "show you the animation preview in realtime while you edit your animation" — 편집하면서 동시에 재생. 재생 대상은 스프라이트 전체 또는 **현재 태그**(Shift+Enter). 전용 플로트 창이라 큰 캔버스 작업 중에도 애니를 항상 눈에 띄게 둔다. [S17][S15]

### 4.3 어니언 스킨
이전/다음 프레임을 반투명으로 겹쳐 보여 프레임 간 정합을 맞춘다. PixelLab의 "show reference"와 같은 계열이지만 Aseprite는 프레임 간 비교에 쓴다. [S15]

### 4.4 컬러바·팔레트
컬러바에 활성 스프라이트 팔레트(0–255 색인). 좌클릭=전경색, 우클릭=배경색, `X` 스왑. 팔레트에 없는 색을 고르면 경고 아이콘이 뜨고 "add the color to the palette if it's not present". 인덱스 모드에서는 팔레트가 곧 사용 가능 색 전부 — "you can't use colors outside it unless you edit via the Edit Palette button or F4". RGB 모드에서는 팔레트가 '고르는 도구'일 뿐 강제가 없다. 즉 **팔레트 강제는 모드(인덱스)로 하고, 잠금은 UI(경고)로 한다**는 이중 구조. [S18][S19]

### 4.5 타일드 모드·타일맵
View > Tiled Mode — "a simple method to draw patterns quickly", 캔버스 내용이 축 방향으로 반복 렌더링돼 이음새를 그리면서 확인. v1.3+ 타일맵 레이어(`Space+N`): "a special kind of layer where each grid cell on the canvas is a reference to a tile in its tileset", 타일셋을 "just like the color palette which is a set of colors"로 비유. 편집 모드 2종(`Space+Tab`): "Draw Pixels"(타일 내용 편집) / "Draw Tiles"(배치만). 타일셋 관리 3모드: "Manual"(Space+1) / "Auto"(Space+2, 기본) / "Stack"(Space+3). [S20][S21]

### 4.6 Export Sprite Sheet
File > Export Sprite Sheet. 레이어는 전체 visible 또는 특정 레이어, 프레임은 **태그 기준 선택**. 시트 배치는 가로/세로/행렬(matrix), "sheet type will affect the order of the sprites taken in", "Padding is available if there are gaps between sprites". JSON 메타로 그리드·태그 정보를 함께 내보내 엔진이 잘라 쓰게 한다. [S22]

### 4.7 AI 확장 생태
전문가 표준 툴에 AI가 '확장'으로 들어온 사례가 이미 두 건(RD 플러그인, PixelLab 확장) — 전문가의 기존 워크플로(타임라인·팔레트·프리뷰)를 건드리지 않고 생성기를 얹는 것이 정착 패턴이다. [S3][S9]

---

## 5. 오픈소스: Pixelorama·LibreSprite

### Pixelorama (Orama Interactive)
사이트 기능 목록: onion skinning, **frame tags**, multiple layers and frames, 3D layers, tilemap layers("rectangular, isometric or hexagonal tiles"), 비파괴 이펙트("outlines, gradient maps, drop shadows"), indexed mode, palettes, "spritesheets, gifs and even videos" 내보내기, Aseprite/Photoshop/Krita에서 애니 임포트, clipping masks, 커스텀 사용자 데이터, CLI 일괄 내보내기. 특히 **PixelLab AI 도구를 통합한 배포본**이 있다 — "Quick Rotate" 도구(단축키 D, 드래그로 회전, 45도 스냅·Shift로 자유). [S23][S10]

### LibreSprite (Aseprite 포크)
README 기능: "Real-time animation previews.", "Onion skinning.", "Multiple sprites can be edited at once.", "Ready to use palettes, or make your own.", "Sprites are composed of both layers & frames.", "Tiled drawing mode, useful to draw patterns and textures.", "Pixel precise tools like filled contour, polygon, shading mode, etc.". [S24]

공통점: 둘 다 Aseprite의 프레임·팔레트·타일드 모드 UX를 그대로 계승 — 이게 '전문가가 기대하는 기본값'의 객관적 증거다.

---

## 6. 스프라이트 시트 워크플로 — 전문가가 기대하는 것

### 6.1 등간격 그리드
- "Alignment is the step that separates a usable sprite sheet from a 'looks great in Photoshop, looks broken in Phaser' sheet." 셀 안에서 캐릭터가 프레임마다 옆으로 표류(drift)하면 시트가 깨진다. [S25]
- 엔진은 등간격을 전제로 자른다: Unity에서 Automatic 대신 "Grid By Cell Size / Grid By Cell Count"로 슬라이싱하고 "Keep Empty Rects"로 프레임 인덱스를 고정하는 게 표준. [S26]
- RPG Maker MV/MZ는 형식 자체가 계약: 144×192 캔버스 = 48×48 셀의 3열(걷기 프레임)×4행(방향 down/left/right/up), 단일 캐릭터 시트는 파일명 `$` 접두어. 플러그인(QSprite 등) 없이는 프레임 수·방향 순서를 바꿀 수 없다. [S27]
- 셀 크기는 프로젝트당 하나로 고정: "32 for retro/jam, 48 for GBA feel, 64–96 for portraits", 섞는 순간 "the single fastest path to a game that looks broken". [S25]

### 6.2 피벗·앵커
앵커가 프레임 간 고정되지 않으면 애니가 "jitter". AI 생성 시트에서 흔한 실패(셀 내 표류)의 표준 처방은 "a manual anchor point set on the character's center of gravity"로 재정렬. [S25]

### 6.3 프레임 재생 미리보기·FPS 관례
- 정지 검토로는 타이밍·모션 결함이 안 보인다 — 재생 확인이 내보내기 전 필수 단계. [S25]
- FPS 관례: "A 4-frame walk cycle plays well at 6-8 FPS; a 6-frame attack at 12 FPS; an idle at 2-3 FPS." 엔진 재생률은 게임 FPS와 분리. [S25]
- GIF보다 PNG 시트+메타가 정답: 엔진이 "slice it programmatically, and play it at any frame rate the game state needs". [S25]

### 6.4 팔레트 일관성
고정 팔레트는 필수 — "palette drift between generations becomes visible the moment two characters share a screen." 처방은 모든 출력을 하나의 공유 팔레트(Game Boy 4색, NES 54색, 커스텀)로 양자화. 투명 배경도 진짜 투명인지 확인 — 가짜 반투명 시트는 "shows visible cell edges when placed against a tiled scene". [S25]

### 6.5 프레임 수 관례
- 걷기: 4프레임(표준 루프) 또는 8(고FPS 게임), idle 2–4, 공격 4–6. "Pick once, stick with it across the project" — 엔진 타이밍을 균일하게 유지. [S25]
- 방향 시트는 행별 온모델: 4방향 걷기 = 4×4 격자에서 각 행이 같은 캐릭터의 다른 방향. [S25]
- RD·PixelLab의 프리셋 프레임 수(RD 4–16, PixelLab 애니 4프레임/회전 8방향)도 이 관례와 일치. [S4][S14]

### 6.6 배포 형식
- "Export a single transparent PNG grid plus a JSON sidecar of grid dimensions." Aseprite의 Export Sprite Sheet + JSON이 이 형태의 원형. [S25][S22]
- 일부 모바일/WebGL 파이프라인은 시트 전체를 power-of-two로 요구 — 필요하면 패딩. [S25]

---

## 7. 도구별 ①~⑤ 커버리지 비교

| 항목 | Retro Diffusion | PixelLab.ai | Aseprite(+확장) | Pixelorama/LibreSprite |
|---|---|---|---|---|
| ① 단일→시트 | 애니 프리셋 4–16프레임, GIF+시트 동시 출력, 회전 3×3 시트 | rotate(8뷰), 8-rotations 3×3 시트, Characters 원클릭 시트 | Export Sprite Sheet(태그 기반·가로/세로/행렬+JSON) | spritesheets/gif/video 내보내기, CLI 일괄 |
| ② 배치 후보·선택 | `num_images` 최대 16, 동시 5 큐, seed 재현 | "Generate a few ... pick the easiest to fix" 공식 루프 | 해당 없음(수동 작화 툴) | 해당 없음 |
| ③ 픽셀 정확성 | "1 px Grid-locked frames", 16×16~512, 정수배 다운스케일 | 캔버스 크기 화이트리스트(16~256), 8-rotations 최대 168 | 인덱스 모드·그리드·줌(표준 편집기) | pixel precise tools, indexed mode |
| ④ 팔레트 | `input_palette` 제약, Lock a palette, Converter/Extractor(.gpl/.hex/.ase), return_pre_palette | Target Palette 옵션, reduce-colors, guidance weight로 레퍼런스 고정 | 컬러바+경고 아이콘, 인덱스 모드 강제, F4 편집 | palettes, indexed mode |
| ⑤ 애니 프리뷰 | 웹에서 GIF 재생(확장은 미지원) | 프레임 개별 반환→재조립(편집기 안 프리뷰는 Pixelorama 계승) | 프리뷰 창(F7, 실시간, 태그 재생), 어니언 | Real-time animation previews, 어니언 |
| 타일링 | `tile_x/tile_y`, 타일셋 모델 | create-tileset·create-isometric-tile·extend-map | Tiled Mode, 타일맵 레이어(Auto/Manual/Stack) | tiled drawing mode, 타일맵 레이어(직각/아이소/헥사) |

---

## 8. AssetSmith 채택 후보 (상세)

### P0 — 없으면 시트 도구로 안 보인다
1. **재생 프리뷰 패널**: 현재 클립의 프레임을 이어 재생, FPS 슬라이더(관례 프리셋: idle 3 / walk 8 / attack 12), 범위 지정 반복. 근거: Aseprite 프리뷰 창 F7·태그 재생, LibreSprite "Real-time animation previews", §6.3.
2. **배치 후보 격자**: 한 번 생성에 후보 N장(기본 4, ComfyUI 배치), 격자에서 선택 → 선택본의 seed·설정 자동 고정. 근거: RD `num_images` 16·seed 재현 문구, PixelLab "pick the easiest to fix".
3. **시트 격자 오버레이**: 프레임 배치 전에 셀 경계·간격·오프셋을 시트 프리뷰 위에 그려 보여주고, 셀 밖으로 삐져나온 픽셀을 경고. 근거: §6.1 "looks great in Photoshop, looks broken in Phaser", Sprite Sheet Studio의 내보내기 전 그리드 튜닝.

### P1 — 전문가가 쓰는 이유가 되는 것
4. **부분 재생성 마스크**: 실패한 프레임에서 고칠 영역만 지정하고 나머지 고정. 마스크 레이어는 별도로 남긴다(PixelLab이 새 레이어로 두는 이유). 근거: "The model can only modify the black parts", RD "Repaint just one area". 기존 부분 재생성 시험과 접합.
5. **생성 단계 팔레트 제약**: 캐릭터 정의에 공유 팔레트(색 스와치 목록)를 두고 생성 프롬프트에 제약으로 투입. 내보내기 양자화는 최후의 보루로만. 근거: RD `input_palette` "Constrain output colors to a palette image", "Lock a palette and your whole set matches", §6.4 팔레트 드리프트 문제. 2026-12-13 조사가 지적한 '캐릭터 정의에 팔레트 없음' 빈칸을 채운다.
6. **프레임→이니셔티브 루프**: 승인된 프레임이 다음 프레임의 init/reference가 되는 명시적 흐름 + init 강도 슬라이더(약하게 시작해 점증). 근거: PixelLab 4단계 루프("gradually increase the init image strength").
7. **태그=클립**: `clips`(base|directions|walk|...)를 Aseprite 태그에 대응해 설계 — 내보내기에서 태그별 범위 선택·재생·시트 분리가 같은 개념으로 먹힌다. 근거: Aseprite 태그 "separate different animations of the same sprite", Export Sprite Sheet의 태그 기반 프레임 선택.

### P2 — 파이프라인 완성도
8. **회전 시트 프리셋**: master-reference 1장 → 4/8방향 시트(3×3 배치), 방향 이름은 south/south-west... 표준어로. 근거: PixelLab create-8-rotations-pro, RD rotate 스타일.
9. **엔진 프리셋 내보내기**: RPG Maker(3×4@48, `$` 파일명), Godot AnimatedSprite2D, Unity Grid By Cell Size + JSON 사이드카(그리드 크기·태그·FPS). 근거: §6.1·§6.6, RD의 엔진 호환 명시.
10. **타일링 미리보기**: 타일 후보 옆에 2×2 반복 렌더. 근거: Aseprite Tiled Mode, RD seamless tiling.
11. **'고치기 쉬운 후보' 사고**: AI 출력을 완성품이 아니라 '가장 고치기 쉬운 것 골라 수습 후 재생성'의 재료로 UI가 전제하게 — 후보마다 '이걸 이어서 다듬기' 액션. 근거: PixelLab 공식 워크플로 전체.

---

## 9. 흔한 실패·함정 (조사에서 나온 것)

- **셀 내 표류**: 프레임마다 캐릭터가 셀 안에서 옆으로 밀린다. AI 생성 시트의 1위 결함 — 앵커(무게중심) 지정 재정렬이 표준 처방. [S25]
- **팔레트 드리프트**: 생성마다 색이 흘러 두 캐릭터가 같이 보이는 순간 드러난다. 공유 팔레트 양자화로 막는다. [S25]
- **가짜 픽셀아트**: 범용 모델 출력은 안티에일리어스·비정렬 그리드의 '위장 픽셀아트' — RD가 자기 존재 이유로 내세우는 지점("pixels to drift, outlines wobble and the palette shifts"). [S4][S6]
- **프레임 크기 혼용**: 프로젝트 안에서 셀 크기를 섞으면 "a game that looks broken". [S25]
- **GIF 납품**: GIF는 프레임률이 박제된다 — 엔진용은 PNG 시트+메타. [S25]
- **범용 캔버스 허용**: PixelLab은 16/32/64/128/256만 받는다 — 크기를 자유로이 두면 픽셀 정렬이 무너진다. [S10][S13]
- **확장판 기능 착시**: RD의 Aseprite 확장은 애니를 못 한다("The extension can't handle any kind of animation") — 툴마다 강한 기능과 없는 기능을 구분해 봐야 한다. [S3]

---

## 출처

- [S1] 프로젝트 기존 조사 — `docs/reference/research/2026-12-13-character-sheet-composition.md` (캐릭터 구조 빈칸: 팔레트·기준 정의 부재)
- [S2] 프로젝트 위키 — `docs/wiki/concepts/walk-hd-pipeline.md` (master-reference 단일 참조)
- [S3] Retro Diffusion Aseprite 확장 (itch.io): https://astropulse.itch.io/retrodiffusion
- [S4] Retro Diffusion 애니메이션 제너레이터: https://retrodiffusion.ai/ai-pixel-art-animation-generator
- [S5] Retro Diffusion 공식 사이트·API 파라미터: https://retrodiffusion.ai , https://github.com/Retro-Diffusion/api-examples
- [S6] RD Flow 64 기술 보고: https://retrodiffusion.ai/blog/rd-flow-64-technical-report
- [S7] RD vs PixelLab 비교(RD 측): https://retrodiffusion.ai/compare/retro-diffusion-vs-pixellab
- [S8] Scenario의 Retro Diffusion 모델 문서: https://help.scenario.com/articles/4202673551-retro-diffusion-models-the-essentials
- [S9] PixelLab 문서 — 진입점: https://www.pixellab.ai/docs , https://www.pixellab.ai/docs/ways-to-use-pixellab
- [S10] PixelLab Rotate: https://www.pixellab.ai/docs/tools/rotate
- [S11] PixelLab Getting started(init/inpaint): https://www.pixellab.ai/docs/getting-started
- [S12] PixelLab 도구 구조(8-rotations 포함): https://www.pixellab.ai/docs/getting-started 사이드바 인덱스, https://www.pixellab.ai/docs/tools/create-8-rotations-pro
- [S13] PixelLab Animate with skeleton: https://www.pixellab.ai/docs/tools/animate-with-skeleton
- [S14] PixelLab Animation with text: https://www.pixellab.ai/docs/tools/animation
- [S15] Aseprite Animation: https://www.aseprite.org/docs/animation/
- [S16] Aseprite Tags: https://www.aseprite.org/docs/tags/
- [S17] Aseprite Preview Window: https://www.aseprite.org/docs/preview-window/
- [S18] Aseprite Color Bar: https://www.aseprite.org/docs/color-bar/
- [S19] Aseprite Color 개요: https://www.aseprite.org/docs/color/
- [S20] Aseprite Tiled Mode: https://www.aseprite.org/docs/tiled-mode/
- [S21] Aseprite Tilemap: https://www.aseprite.org/docs/tilemap/
- [S22] Aseprite Sprite Sheet: https://www.aseprite.org/docs/sprite-sheet/
- [S23] Pixelorama: https://pixelorama.org/
- [S24] LibreSprite: https://github.com/LibreSprite/LibreSprite
- [S25] AI 스프라이트 시트 전문가 관례: https://sorceress.games/blog/ai-sprite-generator-pixel-walk-cycles-idles-and-vfx
- [S26] Unity 시트 슬라이싱 워크플로: https://www.reddit.com/r/Unity2D/comments/y1slwi/general_sprite_sheet_workflow_question
- [S27] RPG Maker 시트 형식: https://forums.rpgmakerweb.com/threads/how-to-sprite-sheets-for-dummies.54614 , 템플릿 도구 https://www.spritesheets.ai/tools/sprite-sheet-template
- [S28] Sprite Sheet Studio(그리드 튜닝 프리뷰): https://spritesheetstudio.app
- [S29] AI 픽셀 제너레이터 비교 모음: https://ludo.ai/compare/best-ai-pixel-art-generators , https://app.cinevva.com/guides/ai-pixel-art-generators
