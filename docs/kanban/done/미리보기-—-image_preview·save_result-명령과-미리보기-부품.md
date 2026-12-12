---
title: 미리보기 — image_preview·save_result 명령과 미리보기 부품
status: done
ordinal: 58000
created: 2026-12-12
milestone: 화면 재구성 — 만들 것별 메뉴
---

## Goal
<!-- kanban:goal:begin -->
경로 문자열만 보이던 곳에 실제 그림이 보이게 한다 — 파일 경로를 받아 축소한 이미지를 돌려주는 명령과, 결과 이미지를 파일로 저장해 경로를 돌려주는 명령을 만들고 화면 부품으로 쓴다
<!-- kanban:goal:end -->

## Acceptance Criteria
<!-- kanban:ac:begin -->
- [x] #1 image_preview 가 png·jpg·webp 파일을 긴 변 512px 이하로 줄인 data_url 과 가로세로를 돌려준다
- [x] #2 없는 파일·이미지가 아닌 파일은 사람 말 오류를 돌려준다
- [x] #3 save_result 가 앱 작업 폴더에 이미지를 저장하고 경로를 돌려주며 같은 이름을 덮어쓰지 않는다
- [x] #4 세 동작 모두 cargo test 단언이 있고 파일 자산 프로토콜이나 fs 플러그인 권한은 추가하지 않았다
<!-- kanban:ac:end -->

## Plan

## Notes
- 2026-12-12T15:13+09:00 — **무엇을 할 것**: src-tauri/src/preview.rs 를 신설하고 lib.rs 에 명령 2개를 등록한다. image_preview(path, max_edge 옵션) → {data_url, width, height} — png·jpg·webp 만, 긴 변 기본 512px 상한으로 축소. save_result(data_url, kind, label) → {path} — 앱 데이터 폴더의 작업/<kind>/<label>-<시각>.png, 같은 이름 덮어쓰기 금지, kind·label 은 허용 문자만. 단위 테스트(축소·오류·덮어쓰지 않음). 프론트 부품: ImagePreview(path, maxEdge) 와 BrowseField 의 미리보기 옵션. **무엇을 건드리지 말 것**: 생성 파이프라인·게이트·기존 명령 시그니처. capabilities·tauri.conf 의 권한 추가 금지(파일 자산 프로토콜·fs 플러그인 쓰지 않는다 — 설계 §6). App.tsx·screens(다른 작업자가 작업 중) — 프론트는 src/components/ 부품만. **어디서 틀리기 쉬운가**: data_url 의 접두사(data:image/png;base64,)를 빼고 디코드할 것. 큰 이미지 메모리 — image 로딩에 상한(limit)을 건다. kind 로 경로를 조립할 때 목록 화이트리스트로 제한(경로 탈출 방지). app_data_dir 함수를 재사용해 위치를 하나로.

## Handoff
- 2026-12-12T15:25+09:00 — QUESTION: 구현·테스트 완료 커밋 eed1607 — 리뷰어 판정 대기. [바뀐 파일] 신설: src-tauri/src/preview.rs, src/components/ImagePreview.tsx, src/components/ImagePreview.test.ts / 수정: src-tauri/src/lib.rs(mod preview+명령 2개 등록), src-tauri/Cargo.toml(image 크레이트 jpeg·webp 피처 추가 — 권한 아님), src-tauri/Cargo.lock(신규 디코더 의존 반영). [명령 시그니처] image_preview(path: String, max_edge: Option<u32>) -> Result<Value, String> → {data_url, width, height} / save_result(data_url: String, kind: String, label: String) -> Result<Value, String> → {path}. [테스트] cargo test --lib 208 passed 0 failed(18 ignored 라이브 미실행, 이 중 preview 12건: 축소·확대금지·기본512·jpeg·webp·없는파일·텍스트파일·gif화이트리스트밖·max_edge범위·저장·미덮어쓰기·kind거절·label살균), vitest 19 passed(이 중 ImagePreview 2건). [트레이드오프] ①형식 화이트리스트를 확장자가 아니라 내용(guess_format)으로 판정 — .png 위장 jpeg도 열고 정상 gif는 거절 ②시각은 밀리초 epoch(의존 추가 없이 충돌 최소화 — 사람 판독형 시각이 필요하면 후속) ③label 살균에서 점은 허용(버전 라벨 v1.2 보호) — '..' 조립은 항상 -<밀리초>.png 접미라 단일 파일명일 뿐 탈출 불가, 부모 폴더 단언으로 증명 ④덮어쓰기 방지는 exists+write가 아니라 OpenOptions create_new(true) 원자 기록 — 경쟁에서도 구조적으로 못 덮음 ⑤InputGuard 미적용 근거를 모듈 문서에 명시: image_preview는 읽기 전용, save_result 입력은 메모리 data URL+출력이 앱 데이터 폴더 강제라 입력 파일과 겹칠 경로가 없음(파일 입력이 생기는 변형이 오면 그때 InputGuard). [리뷰어 확인 곳] preview.rs 모듈 문서의 계약·경계 주석, save_result_into의 원자 기록 루프, sanitize_label의 허용 문자 집합(한글 U+AC00-D7A3 포함이 맞는지 판정), ImagePreview.tsx의 args 조립(maxEdge undefined 시 키 제거 — Option None 일치). capabilities·tauri.conf 권한 추가 0, 기존 명령 시그니처·파이프라인 0변경.

## Result
- 2026-12-12T15:31+09:00 — 리뷰어 재검증 통과(재실행 명령·EXIT 기록 — cargo test는 동시 작업 사정으로 부분 보고). 빌드: cd src-tauri && cargo check → EXIT=0(warning 1건 — lib.rs:647 unused base64::Engine, **동시 작업자의 미커밋 regression.rs 확장(lib_method_samples_tests) 출처** — preview 파일 아님·사실만 보고), npx tsc → EXIT=0, npm test(vitest) → **19 passed EXIT=0**(작업자 주장과 일치). cargo test 전체는 **다른 작업자의 커밋 전 테스트 추가+라이브 생성 중이라 실행하지 않았다**(오케스트레이터 지시) — 참고로 이전 시점 관측: TEST_EXIT=101(E0308 regression.rs:539)도 동일 미커밋 확장 출처 — preview 카드 결함 아님. image_preview(질문 2): 내용 판정(with_guessed_format — png·jpg·webp만 허용, .png 위장 jpeg도 열고 정상 gif는 감지 형식 표시 거절)·긴 변 기본 512·상한 2048·0·초과 loud reject(클램프 금지)·**축소 전용**(원본이 더 작으면 그대로 — 확대 금지)·디코드 Limits(16384px·128MB alloc — 압축 폭탄 방어)·없는 파일·텍스트·gif 모두 사람 말 오류('이 파일을 열 수 없다: … png·jpg·webp만 미리보기를 지원한다 (감지된 형식: …)') — 코드 실재. save_result(질문 3): data:image/png;base64 접두 검증+제거·**본문 PNG 시그니처 확인**(접두 위장 차단)·작업/<kind>/<label>-<밀리초>.png·kind 화이트리스트 7종(character_master·character_directions·character_walk·icon·tileset·texture·vfx)·label 살균(영숫자·한글 AC00-D7A3·-_., 64자·트레일링 점/공백 제거·빈 값 result 폴백)·**create_new(true) 원자 기록**(존재 검사→기록 경쟁에서도 덮어쓰기 구조적 불가)·겹치면 연번 -seq(SEQ_MAX 999 상한). **경로 탈출 직접 재현(질문 3 후반)**: python 동일 규칙 재현 — label '../../evil'·'..\..\evil'·'/etc/passwd'·'C:\Windows\evil' 전부 kind 폴더 안 '.._.._evil-<밀리초>.png' 등으로 _ 치환 착지(탈출 없음)·'....'→result 폴백·'.../'→'..._-' / **kind 구분자·미지정**('vfx/../icon'·'vfx\icon'·'') 전부 화이트리스트 통과 False → loud reject — 질문 3 완전 충족. 계약 위반(질문 4): capabilities·tauri.conf.json diff **비어 있음(권한 추가 0)**·lib.rs diff는 mod preview+명령 2개 등록·Cargo.lock은 webp/jpeg 디코더 피처에 따른 신규 의존(image-webp 0.2.5 등)만 — **피처 추가 범위 안**. ImagePreview 부품성(질문 5): Props(path·maxEdge?·alt)·전역 상태 없음·**maxEdge undefined 시 args에서 키 제거 → Tauri Option None 정확 일치**·로딩(role=status '불러오는 중…')·파일 없음·오류(role=alert 사람 말)·imageRendering pixelated. InputGuard 미첨부 근거(질문 6): 모듈 문서 명시(image_preview는 **읽기 전용**·save_result 입력은 메모리 data URL·출력이 app_data_dir 강제 — 겹칠 경로 없음) — **반례 검토 완료: 반례 없음**(image_preview path가 작업/<kind> 저장 파일을 가리켜도 읽기 전용·save_result label 살균+create_new 원자로 충돌 구조적 불가). App 사용성(질문 7): buildPreviewArgs가 path·max_edge 시그니처 미러(빈 경로·범위 밖 0·2049·12.5 호출 전 거절 — 백엔드 loud 규칙 미러)+invoke('image_preview', args)·**maxEdge undefined 시 키 제거 → Option None 정확 일치**(Tauri camelCase↔snake_case) — vitest 2건이 계약 고정. 통합 테스트 추가(질문 7 후반)는 vitest 미러로 충분하다 판단 — done 종결.
