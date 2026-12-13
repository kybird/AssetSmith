# 조사 — 캐릭터 설정 시트의 구성과 뿌리로 쓰는 방법 (2026-12-13)

> 발단: 사용자 지적 — "캐릭터 생성하면 바로 앱에 사용할 캐릭터가 아니라 캐릭터의 설정에 대해 생성하지 않나. 이후의 모든 과정의 뿌리가 되는. 지금 캐릭터에는 애니메이션 같은 다른 기능들이 들어 있는 것 같다. 캐릭터 시트의 구성에 대해 조사해보자."
> 조사 방법: 웹(Civitai·HF·제작자 문서·커뮤니티) — 읽기 전용 조사 조수 3갈래(전문 설정 시트 / 픽셀아트 정의 / AI 생성에서 뿌리로 쓰기). 전부 웹 조사라 로컬 실행 실측이 아니다. 각 절은 조수 보고를 거의 그대로 옮겼다.
> 하드 제약: 외부 API 금지·로컬 16GB.

## 0. 지금 앱의 캐릭터 구조 (오케스트레이터가 코드에서 확인)

- `src/state/projectStore.ts:42` — `Character = { id, name, prompt, clips }`. `prompt` 한 줄이 '설정'의 전부이고, `clips` 에 `base | directions | walk | death | sit | lie | sleep | skill` 여덟 칸이 들어 있다.
- 기본(base)과 방향(directions)은 캐릭터의 **정의**인데 동작 칸에 들어 있다. 팔레트 정의·소품 지정·비율 기준은 없다(팔레트는 내보낼 때 그때 32색으로 줄인다).
- 걷기 HD 는 16프레임이 모두 승인본 정면 한 장(`master-reference.png`)만 참조한다(`docs/wiki/concepts/walk-hd-pipeline.md`).

## 1. 전문 캐릭터 설정 시트의 구성 (조사 A)

### 결정 요약
- 출처들을 겹쳐 보면 공통 바닥은 셋이다(조사 조수의 종합): 삼면도(정면·측면·후면), 기준 자세에 맞춘 정렬·비율 가이드, 색 팔레트. 표정·소품·포즈는 그 위에 얹는 층이다. [S4][S5][S6][S7][S8]
- 방향 수는 뒤 단계가 정한다. 3D 인계·팀 작업은 3~6각도, 픽셀 탑뷰 2D는 실제로 그리는 3방향(상·하·측)에 측면 좌우 반사다. [S3][S5]
- 필수와 선택의 기준은 하나다: 뒤 단계에서 누가 이것을 보고 다시 그리거나 다시 만드는가.
- '설정 시트(설계도)'와 '스프라이트 시트(엔진이 읽는 프레임 배열)'는 다른 문서고, 전자가 후자의 입력이다. 단 RPG Maker는 프레임 배열 파일을 'Character Sheet'라고 부른다. [S11]
- AssetSmith 적용점(조수 추론): 현재 흐름은 프레임 중심이며, 뿌리에 해당하는 '기준 자세 + 비율 + 팔레트 + 필요 모션 목록' 정의 단계가 비어 있다.

### 구성 요소 표
| 요소 | 목적 | 필수/선택과 근거 | 뒤 단계에서 쓰는 법 | 출처 |
|---|---|---|---|---|
| 삼면도·턴어라운드 | 입체 구조 전달, 각도별 재현 일치 | 필수. 발주 관행 "絶対に三面全部描け", 애니 실무 "가장 기본적인 설정". 각도 수: 일본식 3면, 3D 인계 3~6각도(정면·측면·후면·3/4), 모델링 최소는 정면+측면 | 작화는 사선 포즈를 그릴 때 측면·후면 참조. 3D 모델러는 블록아웃 참조 평면으로 가져감 | S4 S5 S6 S7 S8 |
| 정렬선·동일 축척 | 각도끼리 부위 위치가 어긋나지 않게 | 필수로 서술(3D 인계 기준) | 머리 꼭대기·눈선·턱·어깨·엉덩이·무릎·바닥 기준선을 공유하고 뷰별 크기 조정 금지 | S4 S5 |
| 기준 자세·베이스 바디 | 연기용 포즈가 아닌 '측정 위치' | 필수. 모든 파생의 원점 | 픽셀: 단색 부품 더미로 3방향 아이들, 걷기·달리기 순. 3D: 좌우 대칭 선화 T-포즈 | S3 S4 S5 S10 |
| 신체 비율·신장표 | 머리:몸 비율, 타일 대비 크기, 체형 차이 고정 | 필수(비슷한 체형을 재사용할 때). 캐릭터 간 신장 대비표는 선택 | 머리가 스프라이트의 3분의 1~2분의 1, 크기는 '타일 1×2'. 남/여/아이/노인 신장 가이드. Dead Cells는 게임 내 높이 50px | S1 S3 S9 |
| 색 팔레트·색 지정 | 여러 사람·프레임에서 같은 색 | 필수(팀·3D·2차 활용) | 형식: 색 견본 키 + 적용 예, 이름 있는 견본 또는 승인값, 기획 단계 메인/서브/액센트 3색. 애니는 별개 공정 '色指定'("キャラクターなどの色を決めます")를 두고 彩色이 그 색으로 칠함 | S2 S4 S5 S6 S7 |
| 표정 시트 | 감정 표현 방식 고정 | 필수(근접 컷·초상화·얼굴 리그가 있을 때). 소형 탑뷰 스프라이트만 있으면 선택(조수 추론) | 애니메이터의 감정 연기 기준(극과 미세 표정 혼합). 3D는 눈썹·눈꺼풀·볼·입 모양으로 페이셜 리그 계획 | S4 S5 S7 S8 |
| 포즈·동작 시트 | 성격대로 움직이는 방식 전달 | 선택. 애니에서는 표정·의상·포즈를 삼면도와 별도 시트로 작성 | 애니메이터의 동작 참고 | S5 S8 |
| 필요 모션 목록 | 게임에서 쓰일 동작을 먼저 확정 | 필수(2D 파이프라인 글에서 개념 설계 다음 단계) | 프레임 수와 스프라이트 크기 결정 | S10 |
| 소품·의상 분해도 | 작은 부분의 확대도로 디테일 보존 | 필수(일본 교재가 삼면도·표정집과 함께 3요소로 제시) | 무기·액세서리·옷무늬 재현. 3D는 부착/탈착/독립 애니 여부 표기 | S4 S7 |
| 비대칭·관절·재질 메모 | 리깅·모델링 질문에 미리 답 | 필수(3D·복잡 소품), 2D는 선택 | 의도된 비대칭 표시, 관절 위치·가동 범위, 털/천/가죽/금속 구분, 원근 치팅 표시 | S4 S6 |
| 실루엣 검사 | 작은 크기·게임 거리에서 읽히는지 확인 | 필수(픽셀). 명암 검사는 미확인 | 작업 순서가 실루엣 먼저, 디테일과 색은 그 뒤. 형태 언어 규칙은 아트 바이블에 둠 | S9 S12 |
| 기술 제약·결정본 관리 | 라인 두께, 파일 형식, 버전 | 필수(팀·외주), 개인은 경량화 | 선 두께 1px 일관. 원본은 비가역 JPG 금지. 최종본은 날짜 없는 파일명으로 덮어쓰기 방지 | S8 S9 S12 |

### 뿌리→파생
| 뿌리(설정 시트 요소) | 파생 산출물 | 근거 |
|---|---|---|
| 기준 자세 + 비율 | 단색 더미의 3방향 아이들, 걷기·달리기 프레임, 같은 체형 캐릭터 전체의 밑판 | S3 |
| 2D 픽셀 모델 시트 | 3D 모델과 스켈레톤, 저해상도 렌더 프레임과 노멀맵(Dead Cells) | S1 |
| 삼면도 | 각도가 바뀌는 컷·포즈 | S6 |
| 색 지정 | 彩色(채색) 결과물 | S2 |
| 표정 시트 | 감정 연기, 페이셜 리그 계획 | S4 S5 |
| 필요 모션 목록 | 스프라이트 프레임 수, 아틀라스 배치 | S10 |
| 소품 분해도 | 무기·액세서리·옷무늬의 정확한 재현 | S7 |
| 완성된 설정 시트 | 잡지·홈페이지용 2차 자료 | S8 |

### 용어 구분
- 설정 시트: 팀이 같은 캐릭터를 같은 비율·옷·선으로 그리게 하는 문서다. Motion Twin도 "very basic 2D pixelart model sheet"를 3D 뼈대의 밑판으로 썼다. [S1][S5]
- 스프라이트 시트: 엔진이 자르는 프레임 격자다. RPG Maker MV는 캐릭터당 가로 3칸(프레임) × 세로 4칸(방향)이고 방향 순서는 바꿀 수 없다. MZ는 같은 형식이라는 검색 요약만 확인. [S11]
- 혼용: RPG Maker가 이 격자를 'Character Sheet'라 부른다 [S11]. 이미지 생성 AI 프롬프트의 'character sheet'는 턴어라운드와 표정 시트를 가리키고, 턴어라운드가 모델 시트와 거의 같은 뜻으로도 쓰이는데, 둘 다 검색 요약만 확인.

### 흔한 실패·함정
- 측면도 누락: 사선 포즈를 못 그리고 구도가 단조로워진다. [S6]
- 정면·측면·후면 불일치: 벨트가 뒤에서 이어지지 않거나 실제로 못 입는 구조가 된다. [S6]
- 채색 실수와 의도한 비대칭을 구분하지 못한다. [S4][S6]
- 결정자 의향과 다른 설정은 리테이크로 돌아온다. 발주 회의와 감독 OK 후 스캔으로 예방한다. [S8]
- 혼자 2D 작업하면서 풀 턴어라운드에 과잉 투자한다. 커뮤니티 답변은 도움이 될 때만 만들라는 쪽이었고, 3/4 한 장이면 충분하다는 답변도 있었다. [S10]
- 문서를 한 번 쓰고 갱신·검토하지 않으면 결정본과 실제가 조용히 갈라진다. [S9]
- 원본 손실, 비가역 저장, 날짜 있는 파일명 덮어쓰기가 난다. [S8]
- 타일 배율을 2배로 올리면 스프라이트당 작업량이 4배가 된다. [S12] 3D에서 픽셀로 내리는 방식은 픽셀 떨림과 디테일 한계가 미해결이다. [S1]

### 출처
직접 열어 확인(12건)
- S1 Game Developer, Motion Twin의 Thomas Vasseur: https://www.gamedeveloper.com/production/art-design-deep-dive-using-a-3d-pipeline-for-2d-animation-in-i-dead-cells-i- (스튜디오 자작 글)
- S2 도에이 애니메이션 제작 공정: https://corp.toei-anim.co.jp/ja/company/animation_production.html (스튜디오 공식)
- S3 Slynyrd Pixelblog 22, Raymond Schlitter: https://www.slynyrd.com/blog/2019/10/21/pixelblog-22-top-down-character-sprites (픽셀 아티스트)
- S4 Mimic Cartoon, 3D 인계용 턴어라운드: https://www.mimiccartoon.com/post/character-turnaround-sheet-3d-cartoon-model-guide (스튜디오 블로그)
- S5 21 Draw, Rhea: https://www.21-draw.com/how-to-make-a-character-design-sheet (개념아티스트)
- S6 note.com, 발주자 출신 필자: https://note.com/ripe_coyote6857/n/n51bcf7ac48c2
- S7 atam-academy: https://atam-academy.com/blog/9335 (교육 블로그)
- S8 도쿄 애니 스튜디오 신입 사원의 설정 제작 글: https://hchan-anime.tistory.com/23
- S9 Nasty Rodent, 아트 외주 스튜디오 대표: https://nastyrodent.com/game-art-bible
- S10 r/gamedev 2건(커뮤니티): https://www.reddit.com/r/gamedev/comments/10bhh4a/should_i_draw_full_turn_around_ref_sheets_for_my , https://www.reddit.com/r/gamedev/comments/1v02asr/art_pipeline_2d_character_production_pipeline
- S11 OMORI Modding Wiki, RPG Maker 시트 형식: https://omori-modding.gitbook.io/wiki/rpgmaker/common-notetags-and-filename/rpg-maker-sprite-sheet-formats
- S12 GameMaker 블로그, Samuel Wain: https://gamemaker.io/en/blog/make-pixel-art-2d-games (도구 벤더)

검색 요약만(미열람)
- CG Spectrum 글은 열람 시도에서 404. Tyriq Plummer의 GDC Summer 2020 강연은 요약 페이지에 설명만 있었다.
- 그 밖에 Binus·SCAD 교육자료, r/gamedesign 4방향/8방향 토론(차단), Slynyrd Pixelblog 55(8방향), AI 'character sheet' 프롬프트 글, Divoom의 "16×16에 4~8색".

### 미확인 사항
- 게임사 아트북·GDC 강연·아트 디렉터 글 본문은 직접 확인하지 못했다. 스튜디오 자작 글은 S1, S2뿐이다.
- 4방향과 8방향의 비용 트레이드오프는 개발자 토론이 차단돼 미확인. 확인된 견해는 S3 하나: 4방향 스프라이트로 8방향 이동이 "acceptable"이고, 크고 정교한 스프라이트에서만 어긋난다. 후속 단서: https://www.slynyrd.com/blog/2025/3/24/pixelblog-55-top-down-character-animation
- 팔레트 권장 색 수는 전문가 출처를 못 찾았다. S12는 색 수가 "ultimately up to you"라고만 한다.
- RPG Maker의 방향 순서(하·좌·우·상)와 48×48 셀은 검색 요약만. 확인한 건 3프레임 × 4방향뿐.
- 애니 色指定 서식(색 번호 체계), 입모양 표, 명암 검사는 미확인. S8은 색지정을 설정 시트 항목으로 나열하지 않았고, S2는 별도 공정으로 적는다.
- 표정 시트의 탑뷰 소형 스프라이트 필수 여부와 캐릭터 간 신장 대비표의 표준성은 근거가 부족(표의 판정은 조수 추론).
- 한국 게임사 설정 실무 자료는 직접 확인한 출처가 없다.
- 검색 요약과 본문이 어긋난 1건: S10의 파이프라인 글에 '모델 시트로 디자인 고정' 단계는 없고, 실제 순서는 개념 설계, 모션 설계, 기준 자세와 스프라이트, 아틀라스다.
- 파일 생성·수정 없음. 웹 검색과 열람만 했다.

## 2. 픽셀아트 게임의 캐릭터 정의 (조사 B)

### 결정 요약
1. 직접 열어 본 제작자 글은 모두 프레임보다 먼저 세 가지를 고정한다: 기준 캔버스 한 개, 팔레트 한 개, 기본 자세(모델 시트) 한 장. 프레임은 이 셋에서 파생된다.
2. 가장 문서화가 명확한 사례는 Dead Cells다. "a very basic 2D pixelart model sheet"에서 시작해 인게임 키 50px, 30fps, 키 프레임 우선으로 프레임을 뽑았다.
3. HD 청키 픽셀도 "더 큰 원본 캔버스"일 뿐이다. Owlboy는 640x360 기준에 정수 배율, HD-2D는 저해상 픽셀 캐릭터를 3D 배경 위에 올린다. 2000px를 기준 캔버스로 쓰려면 블록 크기를 먼저 정해야 청키가 된다(추론).
4. "크게 그린 뒤 줄이는" 방식의 제작자 실례는 찾지 못했다. Saint11은 "never reduce"라고 쓴다. AssetSmith의 축소 단계는 정수 배율과 격자 정렬을 전제로 다시 정의해야 한다.
5. 제안: 지금의 '기본 한 장'을 정의서로 승격하고(캔버스·셀·피벗·비율·팔레트·기본 자세·방향 수·fps·시트 계약), 방향·걷기·축소·내보내기는 그 값을 읽는 파생 단계로 둔다.

### 정의서가 고정할 것 표
| 항목 | 고정하는 이유 | 관례·수치와 출처 | 뒤 단계(프레임 제작)에서 쓰는 법 | 출처 |
|---|---|---|---|---|
| 기준 캔버스(원본 해상도) | 픽셀 크기가 하나여야 화풍이 유지됨 | "choose a resolution and stick to it"; Celeste 320x180; Owlboy 640x360에 2배·3배 | 모든 프레임을 이 캔버스에 1:1로 만들고 확대는 엔진에 맡김 | 1, 7 |
| 셀 크기와 발 기준점(피벗) | 셀과 기준점이 프레임마다 같아야 떨리지 않음 | Unity는 셀 픽셀 크기 또는 열·행 수로 자르고 피벗은 "one of nine preset locations"; RPG Maker 셀 48x48 | 방향·걷기 프레임 전부 같은 셀, 같은 발 위치 | 8, 10 |
| 캐릭터 키와 두부 비율 | 읽히는 크기와 '픽셀아트답게' 보이는 정도가 결정됨 | Dead Cells 인게임 키 50px; Octopath II는 "a smaller head-to-body ratio" | 방향 4장과 걷기 프레임의 비율 기준, 축소 배율의 근거 | 3, 6 |
| 팔레트(전체 색 수) | 색 일관성을 구조로 보장 | "Sticking to a low color count is the most common way"; SLYNYRD 자기 게임 160색; Resurrect 64(64색), DB32(32색) | 모든 프레임을 같은 팔레트 파일로 그림 | 1, 4, 5 |
| 램프 구조 | 음영 단계 규칙이 프레임마다 같아야 함 | SLYNYRD: 램프당 9단, 단계당 20도 hue shift, 8램프; Resurrect 64는 작가 댓글 기준 5단 램프 | 음영 단계를 같은 램프에서만 고름 | 4, 5 |
| 기본 자세(idle 한 장) | 모든 애니메이션의 출발점 | Dead Cells: 모델 시트 먼저; RPG Maker: 가운데 열이 기본 자세 | 걷기 키프레임을 기본 자세 위에서 만들고 시작·끝 자세로 재사용 | 3, 10 |
| 방향 수와 순서 | 행 수와 뒤집기 가능 여부가 정해짐 | RPG Maker 4행, "down, left, right, up order is fixed" | 방향 4장의 순서를 시트 행 순서와 1:1로 | 10 |
| 프레임 수·fps·키 프레임 | 열 수와 재생 속도가 정해짐 | Dead Cells: 30fps, 보간은 키 "before or after… Never in-between"; RPG Maker 3열 핑퐁 | 걷기 프레임 수와 Unity 클립 속도 | 3, 10 |
| 시트 배치 계약 | 엔진이 그리드로 잘라 쓰는 기계 계약 | Unity Grid by Cell Size / Cell Count, Offset·Padding; Aseprite `--sheet-type` horizontal·vertical·rows·columns·packed, `--format` json-hash 기본 | 행=방향, 열=프레임, 셀 고정, JSON 메타데이터 동반 | 8, 9 |
| 내보내기 규칙 | 축소·보간이 픽셀을 깨므로 | "Always rescale in whole numbers, never in fractions, never reduce."; 엔진용은 "never ever scale"; PNG | 축소는 정수 배율만, 최종 확대는 엔진이 | 2 |
| 화풍 경계(HD 효과·3D 보조 허용 여부) | HD 청키 픽셀에서 캐릭터와 배경의 해상도 차이를 허용할지가 갈림 | Octopath II: 캐릭터는 2D 픽셀, 배경은 3D; Blasphemous: 셰이더·3D 없이 "purist" | 배경·이펙트 생성 단계에 같은 경계 적용 | 6, 11 |
| 소품·의상(부품 분리) | 부품 단위로 나야 교체·재조합 가능 | Eastward는 에셋을 "natural structure"로 분리해 재조립(배경 기준) | 의상·무기를 별도 레이어로 | 12 |
| 아웃라인 방식 | 직접 확인한 출처 없음 | 미확인 | — | — |

### 뿌리→파생
- **기본 한 장**: 정의서의 대표 이미지이자 idle 0번 프레임. 캔버스, 셀, 피벗, 두부 비율, 팔레트가 여기서 확정된다.
- **방향 4장**: 두부 비율, 팔레트, 방향 순서를 적용한다. 좌우를 뒤집기로 처리하면 3장으로 줄고 시트에서는 4행으로 내보낸다(추론).
- **걷기 프레임**: 기본 자세, 프레임 수, fps, 셀·피벗을 적용한다. 키프레임을 먼저 뽑고 보간을 앞뒤에 붙인다(Dead Cells).
- **축소**: 기준 캔버스와 정수 배율을 적용한다. 출력이 기준 캔버스의 정수 배가 아니면 격자가 어긋난다(2번 규칙에서 유추).
- **배경 제거**: Unity의 Automatic slicing은 투명도 경계로 자르므로("surrounding transparency"), 가장자리에 반투명 픽셀이 남으면 셀 경계가 틀어진다. 배경 키 색을 팔레트 밖으로 두는 방식이 유효한지는 미확인(추론).
- **내보내기**: 시트 계약을 적용한다. 행은 down·left·right·up 순, 열은 프레임 순, 셀 크기 고정.

### 흔한 실패·함정
- **밀도 섞기**: Saint11은 "combining sprites of different resolutions can result in an amateurish and confusing appearance"라고 쓴다. 생성 이미지마다 블록 크기가 다르면 같은 문제가 생긴다(추론).
- **분수 배율·축소**: "never reduce"가 확인된 규칙이다. 커뮤니티 답변도 축소는 지저분해지기 쉬우니 목표 해상도에서 다시 그리라고 본다(검색 요약만).
- **비율이 사실적으로 미끄러짐**: Triangle Strategy 제작자는 비율이 사실적일수록 픽셀이 작아져 픽셀아트가 아니게 된다고 설명한다.
- **팔레트 이탈**: Saint11은 제한 없는 게임의 가장 흔한 색 불일치로 "some sprites don't use colors that they could be using"을 꼽는다.
- **피벗·셀 불일치**: Unity는 슬라이스마다 피벗을 두므로 셀이 다르면 흔들린다(추론).
- **보간 위치**: 키 프레임 사이에 넣으면 타이밍이 흐려진다(Dead Cells).
- **손실 압축**: JPG는 "random color changes and weird image artifacts"를 낳는다(Saint11).
- **히트박스와 스프라이트 혼동**: Celeste 히트박스 8x11은 검색 요약만 확인됨.

### 출처
인용문은 모두 fetch 도구가 추출한 문구다.

**직접 열어 확인 (12건)**
1. Saint11, Consistency — https://saint11.art/blog/consistency
2. Saint11, Saving and Exporting Pixel Art #8 — https://medium.com/pixel-grimoire/how-to-start-making-pixel-art-8-eb218a4637dd
3. Game Developer, Dead Cells 3D pipeline deep dive — https://www.gamedeveloper.com/production/art-design-deep-dive-using-a-3d-pipeline-for-2d-animation-in-i-dead-cells-i-
4. SLYNYRD, Pixelblog 1 Color Palettes — https://www.slynyrd.com/blog/2018/1/10/pixelblog-1-color-palettes
5. Lospec Resurrect 64 / DB32 — https://lospec.com/palette-list/resurrect-64 , https://lospec.com/palette-list/dawnbringer-32
6. HD-2D 제작자 인터뷰 — https://www.unrealengine.com/developer-interviews/octopath-traveler-ii-builds-a-bigger-bolder-world-in-its-stunning-hd-2d-style , https://nintendoeverything.com/triangle-strategy-devs-on-how-the-game-uses-accurate-hd-2d
7. D-Pad Studio, Entering the Hi-Bit era — https://www.dpadstudio.com/Blog/postHibit.html
8. Unity Manual, Automatic slicing — https://docs.unity3d.com/6000.2/Documentation/Manual/sprite/sprite-editor/automatic-slicing.html
9. Aseprite CLI — https://www.aseprite.org/docs/cli/
10. Sprixen, RPG Maker MZ character sheet format(3자 블로그) — https://sprixen.com/blog/rpg-maker-mz-character-sheet-format
11. Hollywood Reporter, Blasphemous(Enrique Colinet) — https://www.hollywoodreporter.com/movies/movie-news/blasphemous-designer-purist-approach-games-pixel-art-style-1238370
12. 열었으나 캐릭터 수치 없음 — EXOK https://exok.com/posts/2019-12-10-celeste-pixel-art/ ; Eastward https://www.gamedeveloper.com/art/eastward-s-creators-share-insights-on-making-pixel-art-adventures ; LPC README https://github.com/liberatedpixelcup/Universal-LPC-Spritesheet-Character-Generator ("a standard 64x64 format"만 확인); Sea of Stars https://www.megavisions.net/the-art-of-sea-of-stars-a-sea-of-pixels

**검색 요약만 (미검증)**
- Celeste 히트박스 8x11, 타일 8x8 — https://www.reddit.com/r/celestegame/comments/1f16wpk/what_size_is_madelines_hitbox
- Hyper Light Drifter 480x270 — https://www.neogaf.com/threads/hyper-light-drifter-dev-alex-preston-our-game-is-480p-and-very-intentionally-so.933838
- 4방향 대 8방향 비교 — https://spritesheets.ai/blog (정확한 글 경로는 검색 결과에 없었음)
- Brandon James Greer 캐릭터 워크플로 — https://www.youtube.com/watch?v=2kqOUWjYbHg
- AdamCYounis 8방향 걷기 — https://www.youtube.com/watch?v=aios4kDJZsc

### 미확인 사항
- **아웃라인 관례**: 직접 확인한 출처가 없다. Saint11의 Outlines 글(https://www.patreon.com/saint11/posts/outlines-14106192)은 열지 못했다.
- **"크게 그린 뒤 정수배 축소" 실례**: 이름 있는 스튜디오 사례를 찾지 못했다. 확인된 방식은 원본 해상도로 그려 정수 배율로 키우기(1, 7), 저해상 렌더 후 프레임 내보내기(3), 저해상 캐릭터와 3D 배경 혼합(6)이다.
- **수치 미공개**: Octopath·Triangle Strategy·Sea of Stars·Eastward·Blasphemous의 캐릭터 픽셀 크기와 팔레트 색 수. Octopath II 캐릭터가 손그림인지 3D 변환인지도 인터뷰에 없다.
- **Owlboy 캐릭터 키(Otus 39px)**, **HLD 드리프터 32x32**, **Loop Hero 해상도**, **CrossCode 타일 32x32**: 커뮤니티 정보만 확인됨.
- **LPC 행·열 규칙**(방향 순서, idle 열, 걷기 프레임 범위): 검색 요약끼리 서로 어긋난다(열 1이 idle이고 2~9가 걷기라는 설명과 1~6이 걷기라는 설명).
- **DB32 내부 구조**(행·열 배열): 페이지에 설명이 없다. Aseprite 기본 프리셋이라는 사실은 댓글 기반이다.
- **Dead Cells 글쓴이 이름**: 검색 요약은 Motion Twin 애니메이터 Thomas Vasseur로 적지만, 본문 추출에서는 확인하지 못했다.
- **영상 자료**: Saint11 Celeste 강연, Brandon James Greer, AdamCYounis, MortMort의 구체적 작법은 시청하지 못했다.
- **Unity**: 슬라이스 이름 규칙과 애니메이션 클립의 프레임 순서는 열람한 페이지에 없다. Aseprite GUI 내보내기 대화상자 옵션명도 문서상 확인하지 못했다.

## 3. AI 생성에서 시트를 뿌리로 쓰는 방법 (조사 C)

### 결정 요약
- zukemax 시트 LoRA는 배치 판형을 맡는 LoRA다. 정체성은 프롬프트나 캐릭터 LoRA에서 오고, 제작자도 "캐릭터 LoRA 트리거 + charsheet" 조합을 권장한다 [1].
- 직접 열어본 출처 중 AI 시트를 뿌리로 삼아 프레임을 파생한 사례는 없다. 뿌리는 승인한 이미지 1장 [10][11][12] 또는 선별 이미지로 학습한 모델 [9][13] 둘 중 하나다.
- 시트는 사람이 읽는 명세서로는 유효하다. note.com 사례에서 사람이 그린 3면도가 그 역할을 했다 [13]. 다만 AI 시트의 글자는 무의미라 [1] 기계가 다시 읽지는 못한다.
- 정체성 이동에는 (나) 시트 크롭 → 캐릭터 LoRA가 가장 직접적이다. 단 시트 1장(3~5뷰)으로는 부족해 파생 이미지를 더해야 한다 [4][9].
- 16GB: BFL 문서는 klein 4B 학습을 VRAM 12GB + RAM 32GB로 쓰고 RTX 4060 Ti 16GB를 지원 카드로 든다 [4]. HF 블로그는 24GB라고 써 충돌한다 [5].
- 제안(조수의 추론): '캐릭터 설정' = 승인한 정면 1장 + 고정 설명문 + 방향별 크롭 + (선택) LoRA. 시트는 표시용 산출물로 두고 뿌리로 삼지 않는다.

### 패턴 비교 표

| 패턴 | 절차 | 필요 도구 | 뿌리가 되는 산출물 | 장점 | 단점·실패 양상 | 출처 |
|---|---|---|---|---|---|---|
| (가) 시트 크롭 → 방향별 참조 | 시트 생성 → 칸 분할 → 이탈 뷰 제거 → 뼈대와 함께 참조로 입력 | FLUX.2 klein edit(단일·다중 참조), Qwen-Image-Edit-2509(입력 1~3장) | 방향별 크롭(시트 자체는 아님) | 학습 없음. 원본 1장+뼈대인 현 계획을 4방향으로 확장한 꼴 | 시트 뷰끼리 일관 보장이 없다. Qwen은 20B라 16GB에서 양자화 필요 | [1][6][8] |
| (나) 시트 크롭 → 캐릭터 LoRA | 시트 → 뷰별 크롭 → 선별 → 트리거+방향 태그 캡션 → 학습 → LoRA+뼈대로 프레임 | ai-toolkit(klein-base-4B 지원), kohya(Illustrious) | LoRA 파일 + 트리거어 + 캡션 규약 | 정체성이 자세·방향과 분리된다 | 시트만으로는 장수 부족. 단일 모델 산출물만 쓰면 화풍이 묶여 학습된다 | [1][4][5][9][13] |
| (다) 시트 + 고정 설명문으로 재생성 | 시트를 보고 특징을 고정 텍스트로 옮김 → 같은 문장+시드로 생성 | 추가 없음 | 텍스트 블록(+시드) | 비용 0 | 시트 글자는 못 읽는다. 프롬프트만으로는 안 된다는 보고는 검색 요약만. 현 흐름이 이미 이 꼴 | [1][S] |
| (라) 상용 도구 | Scenario: 선별 세트로 학습. Leonardo/PixelLab/Retro Diffusion: 이미지 1장에서 출발 | 해당 없음 | 학습한 캐릭터 모델 또는 이미지 1장 | 어느 쪽이든 '시트 그림'이 뿌리가 아니다 | 로컬 전용 제약이라 쓰지 못함 | [9][10][11][12] |

- (라) 상세: Scenario는 5~15장 선별 세트로 학습(최소 5장, 최단변 700px 이상) [9]. Leonardo는 Character Reference 강도 0~2에서 유연성과 닮음을 맞바꾸고 SDXL/Phoenix 전용이다 [10].
- PixelLab은 기준 프레임 1장에서 뼈대를 추정하고 보기·방향별 템플릿을 쓰며 "Freeze 1 -> Generate 2 frames"로 늘려간다 [11]. Retro Diffusion은 이미지 1장에서 8방향을 낸다 [12].
- (나) 데이터셋 수치: Scenario 최소 5장, 권장 5~15장, 5~8장이면 각도 3종 이상 [9]. BFL 예제는 20장 미만이면 변화 부족이라고 쓰지만 스타일 LoRA 기준이다 [4].
- (나) 학습 수치: 캐릭터 LoRA 1,500~3,000스텝, LR 8e-5~1e-4, 1~3시간 [4]. 4B 1,800스텝이 4090에서 1시간 미만 [5]. Scenario는 30분~2시간 [9].

### 시트의 실제 구성 (AI 턴어라운드 LoRA가 내는 것)

구성은 제작자 설명 텍스트 기준이며, 예시 이미지는 눈으로 검수하지 않았다.

**zukemax — Character Sheet / Turnaround Generator [Illustrious] [1]**
- 구성: front/side/back 턴어라운드, 옷 분해도(detail callouts), 표정 스터디, 색 팔레트, 흰 배경. 뷰 개수의 고정값은 없다.
- 트리거: `charsheet`를 선두 태그로, 뒤에 multiple views, turnaround, front view, back view, side view, reference sheet, concept art, detail callouts, outfit breakdown, color palette, white background.
- 가중치가 밀도를 정한다. 0.5~0.6은 최소 시트, 0.8~1.0은 꽉 찬 시트, 다른 LoRA 중첩 시 0.7 출발.
- 해상도는 832×1216 또는 1024×1024. Clip Skip 1. 넓은 캔버스는 머리 스터디가 반복되어 negative에 "face focus, close-up"을 넣는다.
- 스텝·CFG·샘플러·네거티브는 제시 없음. 학습은 2,560스텝 8에포크(데이터셋 장수는 페이지에 없음).

**Chamber — IL Anime Model Turn [2]**
- Illustrious, 2024-12 공개. 트리거·설정·학습 정보가 페이지에 없다.
- 제작자는 자기 워크플로용이라고 쓰고, 태그·프롬프트 구조·3D 전환 안내는 Patreon에 두었다.

**Game Character Turnaround Base [3]**
- Illustrious, 3D 스타일. front, back, side, 3/4 뷰를 표방한다.
- 프롬프트·트리거·한계는 없다. 학습은 115스텝 10에포크로 표기되어 있다.

### 함정 목록
- 시트 주석 글자는 장식용 헛글자다(SDXL이 글자를 못 쓴다) — [1] 직접.
- 데이터셋이 1girl에 치우쳐 남성·크리처는 재생성이 더 필요하다 — [1] 직접.
- 시트 LoRA 세 개 모두 뷰 간 정체성 일관을 보증하지 않는다. zukemax는 정체성을 캐릭터 LoRA에서 가져오게 설계돼 있다 — [1][2][3] 직접(조수의 읽기).
- 한 모델 산출물만으로 학습하면 화풍이 캐릭터와 묶여 학습된다. LoRA 강도를 0.9→0.4로 낮춰도 안 풀렸다 — [13] 직접. 34장에 다른 화풍 30장을 더해(64장) 개선됐으나 완전하지 않았다.
- 같은 자세·각도 반복, 배경 스며듦, 다중 캐릭터 포함, 캡션에서 트리거 누락이 캐릭터 학습을 망친다 — [9] 직접.
- 과적합은 샘플로 판단한다. "더 이른 에포크가 더 유연한 캐릭터" [9], "Watch the samples, not the loss" [5] — 직접.
- Qwen-Image-Edit-2509는 입력 1~3장에서 최적이고 20B다. VRAM 기재 없음(양자화 변형 32종 존재) — [8] 직접.
- Leonardo Character Reference는 "face swap이 아니며 완벽한 복제를 보장하지 않는다" — [10] 직접.
- AI 턴어라운드 5장으로 LoRA를 학습한 사례의 최소 장수 답변, 프롬프트만으로 정체성 유지 실패 보고 — [S] 검색 요약만.

### 출처

직접 열어 확인은 WebFetch 요약 경유라 인용문이 짧고 일부는 간접화법이다.

**직접 열어 확인**
1. zukemax 시트 LoRA (페이지와 API): https://civitai.com/models/2925755
2. IL Anime Model Turn: https://civitai.com/models/1055288
3. Game Character Turnaround Base: https://civitai.com/models/1867374
4. BFL klein 학습 문서(개요와 예제): https://docs.bfl.ml/flux_2/flux2_klein_training
5. BFL klein LoRA 블로그: https://huggingface.co/blog/black-forest-labs/flux-2-klein-lora
6. ComfyUI klein 4B 블로그: https://blog.comfy.org/p/flux2-klein-4b-fast-local-image-editing
7. Civitai 개발자 레시피(klein edit LoRA): https://developer.civitai.com/orchestration/recipes/training-flux2-klein
8. Qwen-Image-Edit-2509: https://huggingface.co/Qwen/Qwen-Image-Edit-2509
9. Scenario 캐릭터 모델 학습: https://help.scenario.com/articles/4280773511-train-a-consistent-character-model
10. Leonardo Image Guidance: https://docs.leonardo.ai/docs/generate-images-using-image-to-image-guidance
11. PixelLab Animate with skeleton: https://www.pixellab.ai/docs/tools/animate-with-skeleton
12. Retro Diffusion: https://retrodiffusion.ai/styles
13. note.com 스타일 복사 사고: https://note.com/ojisan_ai_lab/n/ne343ed87573c
14. rainisto 계보 LoRA 튜토리얼: https://weirdwonderfulai.art/tutorial/training-my-first-sd-lora — 30장 중 14장, SD1.5, RTX 4080 16GB에서 6~7GB.

**검색 요약만**
- S. Reddit r/StableDiffusion 최소 장수 스레드: https://www.reddit.com/r/StableDiffusion/comments/1ix9r5z/whats_the_minimum_number_of_images_to_train_a
- S. Reddit r/civitai 일관 캐릭터 스레드: https://www.reddit.com/r/civitai/comments/1otcig2/how_does_this_person_create_such_consistent
- S. RunComfy klein 16GB 학습 가이드: https://www.runcomfy.com/trainer/ai-toolkit/flux-2-klein-16gb-vram-training
- S. Illustrious LoRA 학습 토론 글: https://civitai.com/articles/9148/illustrious-lora-training-discussion-29052025

### 미확인 사항
- Reddit은 세 경로 모두 차단됐고 Civitai 댓글도 열리지 않는다. "뷰마다 생김새가 다르다"는 실사용 보고와 "턴어라운드 LoRA + 16장 내외 캐릭터 LoRA" 관행은 직접 확인하지 못했다.
- [S]에 있는 수치는 요약만 봤다: Illustrious 학습 40장 × 5~10 리핏, 10에포크, 배치 4.
- Illustrious/SDXL 캐릭터 LoRA의 kohya·ai-toolkit 학습 VRAM과 시간은 직접 출처를 못 찾았다. [14]는 SD1.5라 그대로 옮길 수 없다.
- ai-toolkit README(https://github.com/ostris/ai-toolkit)에는 VRAM 표가 없고 klein은 Image 모델로만 분류된다. 참조 이미지를 받는 klein edit LoRA의 로컬 학습 지원은 미확인이다. [7]은 control_1~3 세 장까지 지원하지만 클라우드 학습이다.
- klein 4B가 실제로 받는 참조 이미지 상한은 미확인이다. [6]은 '단일·다중 지원'까지만 쓴다(추론 VRAM은 distilled 8.4GB, base 9.2GB).
- IP-Adapter, FLUX Redux는 이번에 출처를 확인하지 않았다. 16GB에서 Qwen-Image-Edit 양자화 구동 가능 여부도 미확인이다.
- Layer.ai 문서는 열었으나 Character 정의가 없었다. Recraft와 Rosebud는 조사하지 않았다.
- zukemax 시트에서 나온 크롭을 klein 4B나 Illustrious에 먹였을 때의 결과는 누구도 문서화하지 않았다. 로컬 실측만이 답이다.

## 종합

세 갈래가 같은 그림을 가리킨다(오케스트라터 종합 — 대괄호 없는 문단은 추론):

1. **뿌리는 그림 몇 장과 규칙이다.** 전문 제작(조사 A): 삼면도·기준 자세·팔레트·비율·필요 모션 목록을 프레임보다 먼저 고정한다. 픽셀 실무(조사 B): 기준 캔버스·팔레트·기본 자세 한 장이 먼저고 프레임은 파생이다(Dead Cells "very basic 2D pixelart model sheet" → 키 50px·30fps·키프레임 우선). AI 실무(조사 C): 뿌리는 승인한 이미지와 고정 설명문(+선택 학습)이지 시트 그림 한 장이 아니다.
2. **필수/선택의 기준은 하나** — 뒤 단계에서 누가 이것을 보고 다시 그리거나 다시 만드는가(조사 A). 정렬선·같은 축척·팔레트·기준 자세는 어느 갈래에서도 필수. 표정 시트는 얼굴 리그·근접 컷이 있을 때만.
3. **시트는 사람이 읽는 명세서, 기계의 뿌리는 크롭과 문장**(조사 C). 시트에서 방향별 크롭을 잘라 참조로 쓰고(패턴 가 — 현행 '원본 1장+뼈대'의 4방향 확장), 고정 설명문을 모든 생성에 붙인다. 시트의 글자·주석은 헛글자라 못 믿는다. 캐릭터 LoRA 학습(패턴 나)은 정체성 문제에 가장 직접적이지만 학습 시간·승인이 필요 — 첫판 비목표.
4. **우리 규격과의 접점.** 방향 수(4방향/뒤집기) 미결 → 설정의 뷰 칸 수로 흡수(게임 규격에서 고르면 시트가 따라감 — 조사 A "방향 수는 뒤 단계가 정한다"와 같은 논리). 정수 축소·축소 뒤 팔레트(현행 계약)는 조사 B의 "정수 배율만, never reduce"와 맞다. 단 '크게 그린 뒤 줄이는' 유명 스튜디오 실례는 없다(조사 B 미확인) — 우리 실측이 근거.
5. **앱 구조 제안.** 캐릭터 = 설정(뿌리) + 동작(파생). 설정 산출: 기준 자세·방향 뷰·색 표·소품·설명문·비율(게임 크기)·필요 동작 목록·게임 크기 미리보기(버전). 동작은 설정의 해당 방향 뷰 크롭+설명문을 참조. 지금 clips 8칸의 base·directions는 설정으로 흡수되고, 동작 칸은 필요 동작 목록이 정한다(고정 8종 대체).
