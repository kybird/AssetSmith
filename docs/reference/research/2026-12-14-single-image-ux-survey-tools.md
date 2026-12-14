# 조사 — 한 장 생성 + 배치 후보 선택: 이미지 생성 도구 UI/UX 패턴 (2026-12-14)

> 발단: 사용자(2026-12-14) — "이미지 하나 생성에 집중. 한번에 배치 생성하고 그중 하나 고르는 인터페이스를 고려."
> 조사 방법: 웹 검색 + 공식 문서·릴리스 노트·GitHub 코드 직접 확인(기본값 등). 스크린샷 실측이 아니라 공개 자료 기반이며, 직접 열어 확인한 것과 검색 요약만 한 것을 §8 출처에서 구분한다.
> 관련 정본: `docs/plans/2026-12-14-product-spec.md` — 후보 띠(세션 안에서만 존재)·보존 정책(승인본만 파일 기록)·Case 95(실행 단추는 입력 바로 아래, 결과 후보는 그 근처) 확정. §7 채택 후보는 이 확정들과 충돌하지 않는지 함께 봤다.
> 읽는 법: 각 도구 절마다 ①배치 결과 나열 ②크게 보기·비교 ③채택·폐기 ④재생성 진입점 ⑤재사용 경로 순서.

## 0. 한눈 요약

### 도구별 핵심 한 줄

| 도구 | ①배치 나열 | ②크게·비교 | ③채택·폐기 | ④재생성 | ⑤재사용 |
|---|---|---|---|---|---|
| A1111/Forge | 결과 캔버스+아래 썸네일 띠, 배치 전체 그리드 합성본 1장 추가 | 썸네일 클릭 확대, X/Y/Z plot 파라미터 비교 그리드 | 폐기 개념 없음 — Save/Zip으로 골라 내보냄 | 시드 재활용 버튼, Extra 변형(변형 시드+강도), Send to img2img/inpaint | PNG 메타데이터(PNG Info)로 파라미터 복원, "마지막 파라미터 읽기" |
| Fooocus | 기본 2장(코드 확인), Gradio 갤러리 | 갤러리 클릭 확대 | 폐기 개념 없음 | 이미지별 Midjourney식 Vary(Subtle/Strong)·Upscale 툴바 | History Log 클릭→파라미터 붙여넣기, 이미지 메타데이터 |
| InvokeAI | 보드 갤러리 그리드, Iterations 필드가 Invoke 바로 옆 | Preview 크게 보기, Alt+클릭 두 장 비교, Canvas staging 비교 | 별(스타, `.` 키), 선택 바(삭제·이동·되돌리기) | 우클릭 Remix/Reuse from image, 시드 모드 4종 | Recall all / Use prompt·seed·size·CLIP skip |
| ComfyUI | 배치=한 텐서; Job History 행에 상태·썸네일 | "Inspect asset", 캔버스 인라인 미리보기 | 없음(파일·에셋 지향) | 워크플로 재실행(결과→워크플로 열기) | "출력을 현재 워크플로에 로더 노드로 추가" |
| Midjourney | 2×2 그리드 한 장으로 도착, 칸 번호로 선택 | upscale=그리드에서 분리·크게 보기 | 없음 — 고른 것만 남는 소비 모델 | V1~V4, Vary(Subtle/Strong), Remix | 프롬프트·파라미터(--seed 등) 재사용 |
| Leonardo | 피드 카드 + 호버 액션 | 호버에서 Upscale/Video 진입 | Save to Library(선택적 저장) | More Like This(Flow State), seed 복사 | Copy seed, Image Reference로 생성물 재사용 |
| Lightroom | 그리드 라이브러리 | Survey(N) 여러 장 나란히 / Compare(C) 2장 확대 | Pick(P)/Reject(X) 플래그 + 별점 + 필터바 | 가상 복사본·재편집(개념 참고) | 승인본에서 파생, 컬렉션 |

### AssetSmith 채택 후보 10개 (상세·근거는 §7)

1. 배치 하나는 후보 띠의 '한 덩어리'로 도착한다 — 시도 단위 묶음
2. 결과는 실행 단추 곁에서 부분적으로 자라난다 — 전부 끝날 때까지 빈 화면 금지
3. 4칸 격자 + 칸 선택 — Midjourney 기본 4장 심리학
4. 썸네일 호버 액션 — 확정·변형·재생성 원클릭
5. 변형은 두 단계: 미세/강한 (Vary Subtle/Strong + 변형 시드 블렌딩)
6. 저비용 드래프트 배치 → 승인 시 풀 품질 재생성
7. 키보드 큐레이션: 한 글자 플래그(P/X) + 방향키
8. Compare(2장, 후보 교대)/Survey(나란히) 2모드
9. 승인 시점에만 파일 기록 — Canvas staging "새 레이어로 수락" 흐름이 선례
10. 역방향 메타데이터: 후보→설정 복원 + 무의미한 배치 방지(시드 모드 라인)

## 1. Stable Diffusion WebUI (A1111 / Forge)

### ① 배치 결과 나열
- **Batch count × Batch size**: count=파이프라인 실행 횟수(직렬), size=한 번에 생성하는 수(병렬). 총 이미지 = count × size. size는 VRAM을 올리고 count는 시간을 늘린다.
- 결과는 **큰 캔버스 하나 + 그 아래 썸네일 띠**로 나타난다. 기본으로 "배치 전체를 합축한 그리드 합성본(composite thumbnails) 이미지 1장"을 추가로 내준다 — 배치를 한눈에 훑는 축소판. 썸네일 우클릭으로 저장·클립보드 복사. 시드는 캔버스 아래 로그에 표시.
- **X/Y/Z plot** 스크립트: "파라미터를 바꿔 가며 여러 그리드를 만든다. X·Y는 행·열, Z는 배치 차원" — 시드·스텝·CFG·샘플러·체크포인트·프롬프트(S/R)를 축에 놓고 한 장의 그리드에서 비교. 공정 비교를 위해 시드를 고정한다("Keep -1 for seeds" 끔). 범위 문법 `10-30,5`·`1-5 (+2)`.
- **Prompt matrix** 스크립트: `|`로 구분한 프롬프트 조합마다 한 장씩, 같은 시드로.
- Forge는 "Stable Diffusion WebUI 위에 얹은 플랫폼"(based on SD-WebUI 1.10.1)이라 UI 흐름은 A1111 계보.

### ② 크게 보기·비교
- 썸네일 클릭 → 라이트박스 확대(Gradio 기본 동작). 크로스 도구 비교는 X/Y plot 그리드 1장이 대행 — "확대 비교"보다 "한 장에 나란히 각인"이 철학.

### ③ 채택·폐기
- 폐기 개념이 UI에 없다. 채택 = **Save 버튼(파라미터 CSV에 추가)·Zip·Open folder로 골라 내보내기**. 나머지는 출력 폴더에 그대로 쌓인다 — 즉 큐레이션 비용이 사용자 몫.

### ④ 재생성 진입점
- 시드 재활용 버튼(로그의 시드를 필드로 복사), "Extra" 체크박스 안 **Variation seed + Variation strength 슬라이더**(원 시드와 새 시드 사이 블렌딩 — "이건 아닌데 아깝다"용 미세 변형), Seed resize(다른 해상도에서 같은 시드).
- **Send to img2img / Send to inpainting / Send to extras** — 선택한 이미지가 그대로 다른 탭의 입력이 된다.
- Generate 버튼 아래 **"Read the last parameters"(마지막 파라미터 읽기)** — 방금 한 실행을 그대로 되감기.

### ⑤ 재사용 경로
- **PNG 메타데이터**: 생성 파라미터를 PNG 청크에 기록 → PNG Info 탭에서 이미지를 던지면 필드 복원, Send to 버튼으로 탭 이동. 프롬프트 유추는 CLIP interrogator(정확 재현은 아니고 "좋은 출발점").

## 2. Fooocus

### ① 배치 결과 나열
- **기본 이미지 수 = 2장** — `modules/config.py`의 `default_image_number` 기본값 2(코드 직접 확인). Gradio 갤러리로 결과 표시.
- 철학(README): **"Focus on prompting and generating"** — Midjourney처럼 "프롬프트와 이미지에만 집중", 기술 파라미터는 뒤로 숨긴다. 자동 품질(GPT-2 기반 프롬프트 확장 등)로 짧은 프롬프트도 괜찮게.
- **점진적 공개**: 기본 화면은 프롬프트+Generate뿐, "Advanced" 체크박스가 스타일·이미지 수·네거티브·종횡비를 열어준다(Advanced → Style / Image Number / Negative Prompt / Aspect Ratios …).

### ② 크게 보기·비교
- Gradio 갤러리 클릭 확대. 별도 비교 도구 없음 — 배치가 작으니(2장) 비교 부담을 낮추는 설계.

### ③ 채택·폐기
- 폐기 개념 없음. 결과는 파일로 남고 사용자가 골라 씀. 간결함이 배치 크기를 2장으로 묶어 큐레이션 문제 자체를 축소.

### ④ 재생성 진입점
- **이미지별 Midjourney식 툴바** — update_log 2.1.823: "Variation/Upscale (Midjourney Toolbar) implemented". **Vary (Subtle) / Vary (Strong)**, **Upscale (1.5x) / Upscale (2x)** 버튼이 각 결과 이미지에 붙고, "Input Image" 체크 후 "Upscale or Variation" 탭에서도 같은 선택. Inpaint/Outpaint는 Inpaint·Up·Down·Left·Right 방향 버튼.
- 이 버튼들은 **선택한 이미지를 입력 삼아 다음 배치로** — 선택→변형→선택의 루프가 한 화면에서 끊기지 않는다.

### ⑤ 재사용 경로
- **History Log**: 생성마다 파라미터를 기록, 로그 항목 클릭 → 파라미터 붙여넣고 재실행. 2.2.0: "이미지에 선택적 메타데이터를 넣어 나중에 같은 파라미터로 재생성·수정" — 이미지 자체가 재현 티켓.

## 3. InvokeAI

### ① 배치 결과 나열
- **보드(boards) 갤러리**: 프로젝트마다 Inbox(받은 편지함) + 사용자 보드. 새 결과는 헤더의 **"Saving to"** 보드로 떨어진다(기본 Inbox). Invoke 시점에 목적지가 고정되어 큐 돌던 중 바꿔도 실행 중 작업은 안 바뀜.
- **Iterations 필드가 상단 바, Invoke 버튼 바로 옆** — 배치 수를 실행 버튼에 붙여둔 배치(Case 95와 같은 방향).
- 시드 모드 4종(Random/Fixed/Increment/Decrement) + **필드 아래 한 줄에 "다음 배치가 쓸 시드"를 미리 보여줌**. Fixed로 복수 반복을 돌리면 결과가 전부 같으므로 제목에 "Identical results" 경고 + **Use Increment** 버튼을 제안 — 무의미한 배치를 UI가 사전에 막는다.

### ② 크게 보기·비교
- 클릭 선택 → 더블클릭/Enter로 **Preview**(크게 보기). **Alt/Option+클릭 = 두 장 비교**. 갤러리 선택 바에서 Shift-클릭 범위, Ctrl/Cmd 클릭 토글, Ctrl+A 전체.
- **Canvas 라우팅**: Invoke 카드에서 목적지를 Canvas로 고르면 결과가 **Canvas의 staging area에 쌓여 후보 비교 후 한 장을 "새 레이어로 수락"**하는 흐름 — 배치 후보 비교를 편집 캔버스에 통합한 선례.

### ③ 채택·폐기
- **별(star)**: 썸네일 호버 별 또는 `.` 키. 별표 항목은 보드 상단 "Starred" 섹션에 모이고 **보드 커버는 가장 최근 별표 항목**.
- 선택 바(하단): 개수 + 지우기·별·이동·다운로드·삭제 + **Undo**. 삭제 전에 해당 매체가 쓰이는 곳(캔버스 레이어·참조 이미지·워크플로 입력·대기 작업)을 목록으로 보여주는 안전장치(릴리스 노트).

### ④ 재생성 진입점
- 큐 행에서 **Recall settings**: **Recall all**(전체 설정 복원), **Remix image**, **Use prompt**, **Use seed**, **Use size**, **Use CLIP skip** — 선택적 복원이 메뉴로 나뉘어 있다.
- 갤러리·Preview에서 이미지 우클릭 → "Reuse from image / Remix image / Use prompt / Use seed / Use size".
- 탐색 권장 흐름(공식 파라미터 가이드): 탐색 중엔 시드 Random, 마음에 드는 게 생기면 **Recent seeds 썸네일 클릭으로 Fixed 전환** 후 미세 조정.

### ⑤ 재사용 경로
- 위 Recall 메뉴가 곧 재사용 경로. 추가로 실패·취소 작업도 세션에서 재시도 가능(원 목적지로 결과 회송).

## 4. ComfyUI

### ① 배치 결과 나열
- 노드 기반에서 배치는 **한 텐서 한 덩어리** — Extra Options의 batch_count로 프롬프트를 N번 큐잉하거나 배치 노드로 뭉친다. 개별 이미지를 다루려면 별도 노드로 분리하는 게 기본 패턴("Isolating An Image From a Batch").
- **Job History 사이드바**(도크형 큐 패널 설정 시): 작업 행마다 상태 배지·진행 상황·**"출력이 있으면 미리보기 썸네일"**. 상단 탭 All/Completed/Failed(실패가 있을 때만 등장), 검색·필터(전체/현재 워크플로)·정렬. 실행·대기 중 작업 행: 워크플로로 열기·작업 취소·ID 복사.

### ② 크게 보기·비교
- 완료 행의 **"Inspect asset"**(프리뷰가 있을 때) — 미리보기 자산 열람·다운로드. 캔버스 안 미리보기 노드가 실행 중 출력을 인라인으로 보여준다. 배치 내 탐색 전용 UI는 문서에서 확인 못함(§9).
- 클라우드에선 여러 워크플로 동시 실행 + **focused job**(강조 링) 개념 — 보는 대상만 바꾸고 큐 순서는 안 바뀜.

### ③ 채택·폐기
- 없음 — 에셋 지향. 결과물은 파일·에셋으로 남고 선별은 외부(파일 탐색기·에셋 탭) 몫.

### ④ 재생성 진입점
- 큐·히스토리의 핵심 재생성 단위는 **워크플로 자체**: 완료 행에서 "워크플로를 새 탭으로 열기"·"Export workflow" — 실행 기록이 곧 재현 가능한 프로그램.

### ⑤ 재사용 경로
- 완료 행 **"Add the output to the current workflow as a loader node"** — 결과 이미지를 현재 그래프에 입력 노드로 꽂아준다. 출력이 Assets 시스템으로도 들어감.

## 5. Midjourney / Leonardo.ai (웹 서비스지만 선택 UX가 원형)

### Midjourney
- **2×2 그리드 한 장으로 도착** — 배치 4장이 하나의 이미지처럼 보이고, 칸마다 번호가 붙는다. **U1~U4=해당 칸을 그리드에서 분리·고해상화(Upscale)**, **V1~V4=해당 칸 기반 새 2×2 그리드(Variations)**. "고르고→크게→다시 변형"의 원형.
- 변형 두 단계(공식): **Variations (Subtle)** "작고 세밀한 변경" — 전체는 좋고 디테일만 손보고 싶을 때, **Variations (Strong)** "주제는 유지하되 훨씬 크게 변경" — 같은 컨셉의 대담한 탐색. 그리드의 V 버튼은 설정의 Strong/Subtle 변형 모드를 따르고, upscale(분리) 후엔 **Vary (Strong)/(Subtle)** 버튼이 개별 이미지에 나타난다.
- **Remix Mode**: 변형 버튼을 누를 때 프롬프트를 고쳐 넣는 창이 뜬다 — "방향만 바꿔 변형".
- 웹 UI에서는 U/V 버튼 대신 **"Creation Actions"** 호버/선택 액션으로 같은 기능이 노출된다.
- 반복 루프(공식 서술): 그리드 생성 → 4장 중 하나 선택 → Subtle/Strong 변형 → 반복.

### Leonardo.ai
- 프롬프트 바가 최상단 한 줄, **Generate 버튼은 바의 맨 오른쪽**. 이미지 **호버** 시 왼쪽 아래 "Upscale Image", 오른쪽 아래 "Generate Video" 등 액션이 나타난다(호버 액션 패턴).
- **Flow State**(무한 생성 피드)에서는 호버에 **"More Like This"** + **"Save to Library"** — "이것과 비슷한 걸 더"가 1클릭 재생성 진입점.
- **Copy seed** 버튼으로 시드 고정 → 같은 인물·구도 변형(커뮤니티 튜토리얼 기준). Image Reference 팝업의 **"Your Uploads / Your Generations"** 탭 — **자기가 만든 이미지가 바로 참조 이미지 후보**가 된다.
- 배치(4장)가 피드의 한 카드로 들어오고 카드 안에서 넘겨보는 표기는 커뮤니티 수준이라 미확인(§9).

## 6. Lightroom Classic — "여러 장 중 하나 고르기"의 원조

- **Survey view(N)**: 여러 장을 나란히 크게 — 선택 유지하며 더하고 빼면서 훑는 절제 모드. **Compare view(C)**: select(기준) vs candidate(후보) 2장 비교, 방향키로 후보만 교대, 후보가 기준보다 나으면 후보가 기준이 된다. 커뮤니티 워크플로는 4단계: 리젝트(X) → 픽(P) → 애매한 것만 Compare로 마무리.
- **한 글자 플래그**: **P=Pick, X=Reject, U=해제**, 1~5 별점 — 마우스 없이 관다·정한다·버린다. 라이브러리 **필터 바**로 플래그·별점 조건 필터 → 고른 것만 모아 다음 단계.
- 핵심 발상: **평가(플래그)와 선택(필터)과 삭제를 분리** — 버린다고 지우지 않고, 지우지 않고도 필터로 사라진 것처럼 보게 한다.

## 7. AssetSmith 채택 후보 패턴 10

> 판정 기준: 기획서 확정(후보 띠·보존 정책·Case 95)과 충돌하지 않는가 / 로컬 단일 사용자·16GB·후처리 파이프라인(느린 품질)에 맞는가 / 구현 비용 대비 체감.

1. **배치 하나 = 후보 띠의 '한 덩어리'** — 시도(프롬프트+설정+배치 결과 묶음)를 한 카드로 기록해 띠에 쌓는다. 근거: A1111이 배치마다 그리드 합성본 1장을 곁들이는 것, InvokeAI·ComfyUI가 실행 1회를 행 1개(썸네일 포함)로 보여주는 것. AssetSmith 적용: 후보 띠의 기본 단위를 '이미지'가 아니라 '시도'로 — 묶음 접기·펼치기, 묶음 단위 재생성·폐기.
2. **결과는 실행 단추 곁에서 부분적으로 자라난다** — 배치가 다 끝나길 기다리지 않고 첫 장 도착 즉시 후보 띠에 채운다. 근거: InvokeAI가 완료 이미지를 즉시 Preview·갤러리에 올리고(모델 로딩 뒤 첫 결과가 바로 보인다고 명시), ComfyUI Job History가 실행 중에도 진행·썸네일을 갱신하는 것. AssetSmith 적용: Case 95 확정("실행 단추는 입력 바로 아래, 결과 후보는 그 근처")의 자연 확장 — 진행률은 띠의 해당 묶음 자리에 인라인으로.
3. **4칸 격자 + 칸 선택** — 배치 기본 4장을 2×2 한 덩어리로 표시하고 칸 번호로 고른다. 근거: Midjourney U/V가 이 형태로 업계 표준어가 된 것, A1111 합성본 그리드. AssetSmith 적용: 후보 띠의 축약 표현을 2×2 미니 그리드로 — 펼치면 개별 썸네일. 기본 배치 수는 4(부담 없는 상한)에서 시작.
4. **썸네일 호버 액션** — 후보 위 호버에 "확정 / 이거 기준으로 변형 / 다시 만들기"를 노출한다. 근거: Leonardo 호버 액션(Upscale Image·More Like This), Midjourney 웹 Creation Actions. AssetSmith 적용: 후보 띠 썸네일 3액션 고정 — 확정(승인본 기록)·Vary(→5)·Reroll(같은 설정 새 배치).
5. **변형은 두 단계: 미세/강한** — "아깝다"는 Vary Subtle, "방향이 틀렸다"는 Vary Strong. 근거: Midjourney Subtle/Strong 공식 구분, A1111 Variation strength 슬라이더(원 시드↔새 시드 블렌딩), Fooocus Vary (Subtle)/(Strong). AssetSmith 적용: 후보 1장을 시드 뿌리로 미세(변형 시드 근처)·강한(새 시드) 2버튼 — 결과는 같은 묶음(시도)에 자식으로 붙인다.
6. **저비용 드래프트 배치 → 승인 시 풀 품질** — 후보 탐색은 저스텝·저해상도로 크게, 확정한 장만 풀 스텝·후처리 풀 파이프라인. 근거: InvokeAI 공식 팁 — "탐색은 더 적은 스텝으로 배치를 뽑고, 마음에 드는 것은 시드를 불러와 풀 스텝으로 재생성". AssetSmith 적용: 후처리가 무거운 이 앱의 구조와 정확히 맞물린다 — 후보는 크롭 미리보기 수준, 확정 시에만 k-centroid·아웃라인·게이트를 돌린다.
7. **키보드 큐레이션(한 글자 플래그)** — 좌우 방향키 이동 + P(채택)/X(폐기) + 별점, 필터로 채택만 보기. 근거: Lightroom P/X/U·숫자 별점·필터 바(큐레이션 UI의 원조), InvokeAI `.` 스타 + 화살표 유지. AssetSmith 적용: 후보 띠 포커스에서 한 손 큐레이션 — 평가는 띠 상태에만 남기고 파일은 건드리지 않는다(보존 정책과 일치).
8. **Compare(2장)/Survey(나란히) 2모드** — 뷰포트에서 두 후보를 나란히(또는 겹쳐) 크게, 방향키로 후보 교대. 근거: Lightroom Compare select/candidate 교대·Survey, InvokeAI Alt+클릭 두 장 비교. AssetSmith 적용: 이미지 원본 크게 4/4(완료 이정표) 위에 후보 2장 비교 얹기 — 픽셀아트는 1px 차이가 판정축이라 줌 동기화가 실질적.
9. **승인 시점에만 파일 기록 + 승인 흐름은 '수락' 한 동작** — 후보는 세션 메모리에만, 확정 버튼이 파일·메타 기록의 유일한 문. 근거: InvokeAI Canvas staging area가 후보를 임시 쌓아두고 **한 장을 새 레이어로 수락**하는 흐름, "Saving to" 목적지 고정. AssetSmith 적용: 기존 확정(보존 정책: 승인본만 파일)과 동일 방향 — 채택 후보에 "어느 정도 확정이었는지" 이력(별표·플래그)이 남으면 보존함 브라우저가 자연히 성립.
10. **역방향 메타데이터 + 무의미한 배치 방지** — 모든 후보가 자기 설정(시드·프롬프트·방법)을 되돌려주고, 시드 모드를 고르면 "다음 배치가 쓸 시드"를 미리 보여주며, 같은 결과가 나올 배치는 경고한다. 근거: InvokeAI Recall all/Use seed·Use size + 시드 라인 미리보기 + "Identical results" 경고·Use Increment 제안, A1111 PNG Info·"Read the last parameters", Fooocus History Log·이미지 메타데이터 재생성. AssetSmith 적용: 후보 우클릭(또는 인스펙터)에 "이 설정으로 다시" 원클릭 — GPU 비결정으로 같은 시드 재실행이 달라지는 실측(기획서 §6)과 A/B는 같은 배치 비교 확정에 맞춰, **시드 고정 모드에서 반복 배치를 걸면 앱이 먼저 경고**하는 게 최소 구현.

### 보너스 (방법 A/B 비교용)
- **X/Y plot 축 비교**: 파라미터·모델·LoRA를 그리드의 축으로 넣어 한 장에서 비교하는 A1111 X/Y/Z plot은 "방법(모델+LoRA)이 화풍을 정한다"(기획서 §6)와 A/B 대기 중인 시트 LoRA 비교에 그대로 쓸 수 있다 — A/B는 같은 배치 비교라는 확정의 구현형.

## 8. 출처

**직접 열어 확인**
- A1111: [Features wiki(X/Y/Z plot·PNG info·Seed resize·Variations·Styles·Interrupt)](https://github.com/AUTOMATIC1111/stable-diffusion-webui/wiki/features) · [stable-diffusion-art.com 초보 가이드(캔버스+썸네일 띠·합성본·Save/Zip/Send to·마지막 파라미터 읽기·batch count/size 정의)](https://stable-diffusion-art.com/automatic1111/) · [batch size VRAM 이슈 #1147](https://github.com/AUTOMATIC1111/stable-diffusion-webui/issues/1147) · [X/Y/Z plot DeepWiki(축·범위 문법)](https://deepwiki.com/AUTOMATIC1111/stable-diffusion-webui/9.1-xyz-plot)
- Fooocus: [GitHub README(철학·Advanced 메뉴·Vary/Upscale 버튼명)](https://github.com/lllyasviel/Fooocus) · [update_log("Variation/Upscale (Midjourney Toolbar) implemented"·2.2.0 메타데이터)](https://github.com/lllyasviel/Fooocus/blob/main/update_log.md) · [modules/config.py(default_image_number=2)](https://github.com/lllyasviel/Fooocus/blob/main/modules/config.py) · [stable-diffusion-art.com/fooocus(Upscale or Variation 탭 흐름)](https://stable-diffusion-art.com/fooocus/)
- InvokeAI: [갤러리 소개(보드·Saving to·별·`.`키·Alt클릭 비교·선택 바·Undo)](https://invoke.ai/users-guide/gallery/introduction) · [생성 소개(Iterations=Invoke 옆·Canvas staging 수락·Recall settings 메뉴·Shift+X)](https://invoke.ai/users-guide/image-generation/introduction) · [Generate 패널(시드 모드 4종·시드 미리보기 라인·Identical results 경고·Recent seeds)](https://invoke.ai/users-guide/image-generation/generate-panel) · [파라미터 가이드(저스텝 배치→풀스텝 재생성 팁)](https://invoke.ai/users-guide/image-generation/parameters)
- ComfyUI: [Job History 문서(상태 배지·썸네일·Inspect asset·로더 노드 추가·Export workflow)](https://docs.comfy.org/interface/job-history)
- Midjourney: [Variations 문서(Subtle/Strong 정의·V1~V4·Remix·Creation Actions)](https://docs.midjourney.com/hc/en-us/articles/32692978437005-Variations) · [Upscalers 문서](https://docs.midjourney.com/hc/en-us/articles/32804058614669-Upscalers)
- Leonardo: [공식 How-to(호버 액션·Flow State More Like This·Image Reference 탭)](https://leonardo.ai/news/how-to-use-leonardo-ai/)
- Forge: [README("platform on top of Stable Diffusion WebUI"·1.10.1 기반)](https://github.com/lllyasviel/stable-diffusion-webui-forge)
- Lightroom: [공식 단축키(Compare Shift+C·Survey Shift+N)](https://helpx.adobe.com/lightroom-classic/desktop/introduction-to-lightroom-classic/keyboard-shortcuts.html)

**검색 요약만 (원문 미열람)**
- [Lightroom Survey 큐레이션 실무(P/X·별점)](https://www.michaelrungphotography.com/post/using-survey-view-in-lightroom-classic) · [4단계 컬링 워크플로(Compare 마무리)](https://phlearn.com/tutorial/refine-cull-images-lightroom) · [Compare 뷰 해설](https://www.creative-photographer.com/lightroom-compare-view) · [Leonardo Copy seed 튜토리얼](https://medium.com/@faithframedthoughts/5-minute-guide-to-consistent-characters-in-leonardo-ai-95f99d39607f) · [ComfyUI 배치 이미지 분리](https://medium.com/@yushantripleseven/comfyui-isolating-an-image-from-a-batch-7062f275c113) · [Fooocus History Log 해설(Full Circle #206)](https://dl.fullcirclemagazine.org/issue206_en.pdf) · [Fooocus History Log 이슈 #3415](https://github.com/lllyasviel/Fooocus/issues/3415) · [Midjourney 웹 Creation Actions 해설](https://stackailearn.com/en/tutorials/midjourney-variaciones-upscale) · [ComfyUI Run 버튼 옆 큐 카운트](https://note.com/gentle_murre488/n/n5fcdd004a4a6)

## 9. 미확인 사항

- Leonardo 배치(4장)가 피드의 한 카드 안에서 페이지네이션으로 넘겨지는 표기 — 공식 문서에서 확인 못함(커뮤니티·튜토리얼 수준). 카드 내부 넘김 UI 채택 시 별도 확인 필요.
- Fooocus "생성 중 우클릭 이미지 선택" — 검색 요약에만 존재하고 update_log 원문에서 확인 못함. 미채택.
- ComfyUI 배치(한 텐서) 내 개별 이미지 탐색 전용 UI — 공식 문서에 배치 프리뷰 탐색 서술 없음. 후보 띠가 직접 해줘야 할 부분으로 판단.
- A1111과 Forge의 UI 동일성 — Forge README는 "기반"만 밝히고 UI 동일성은 명시하지 않음.
- Lightroom Compare의 줌 동기화 상세 동작(자동 여부) — 원문 미열람, §7-8에서 "줌 동기화"는 일반 지식으로 서술.
- InvokeAI 배치(batch) vs 반복(iterations)의 내부 구분 — v7 문서는 iterations 용어만 확인됨. 구현 참조 시 최신 문서 재확인.
