---
title: 다른 종류 패널화 — 아이콘·타일·텍스처·VFX·소재
status: done
ordinal: 69000
created: 2026-12-12
depends_on: ["캐릭터 스튜디오 결합 — 트리·뷰포트·인스펙터·하단 패널"]
milestone: 캐릭터 스튜디오 구성
---

## Goal
<!-- kanban:goal:begin -->
아이콘·타일·텍스처·VFX·소재를 같은 스튜디오 뼈대(트리·뷰포트·인스펙터)에 맞춘다
<!-- kanban:goal:end -->

## Acceptance Criteria
<!-- kanban:ac:begin -->
- [x] #1 각 종류마다 트리·뷰포트·인스펙터가 종류에 맞게 바뀌고 기존 생성·배치·큐 등록·채택이 동작한다
- [x] #2 타일·텍스처 뷰포트에 반복(3×3) 미리보기가 있고 VFX 는 프레임 재생이 된다
- [x] #3 소재는 중앙에 썸네일 격자, 클릭 선택, 인스펙터에 큰 미리보기·채택이 있다
<!-- kanban:ac:end -->

## Plan

## Notes
- 2026-12-12T17:14+09:00 — 지시서(2026-12-12). 설계 §7 을 먼저 읽는다. '캐릭터 스튜디오 결합' 산출물의 패턴(트리·뷰포트·인스펙터·하단 연결 방식)을 그대로 따른다.

**무엇을 할 것**
- 종류별 트리·뷰포트·인스펙터(§7 표): 아이콘(세트→항목, 시트 2^n 격자, 단일/목록 배치/큐에 추가), 타일(목록, 타일셋+3×3 반복 미리보기, 프롬프트·크기·시드), 텍스처(목록, 반복 미리보기), VFX(목록, 프레임 재생 — 재생 부품 재사용), 소재(검색, Kenney 썸네일 격자가 **중앙**, 선택한 것 큰 미리보기·채택).
- 기존 `src/screens/{Icons,Tiles,Textures,Vfx,Library}.tsx` 의 폼과 결과 표시를 인스펙터 섹션·뷰포트로 옮긴다(`invoke` 인자 그대로). 옮겨 쓴 로직을 두 벌로 두지 않는다. 검토는 중앙 영역의 탭, 설정은 대화상자 — 내부는 그대로.
- 리뷰에서 나온 것: `Icons.tsx`(247행 부근)의 죽은 안내("캐릭터 화면의 '기본 한 장'에서 아이콘 템플릿을 고르면 된다" — 그 선택기는 없다) 지우기. 아이콘 '단일' 흐름 UI 를 인스펙터에 만든다(기존 명령 그대로 호출 — 배경 제거 문제는 'T1 크로마 근원 결함' 카드의 몫, 여기서 손대지 않는다). 타일 폼의 2단을 공용 구조로 통일하고 좁을 때 1단으로 접힌다.

**무엇을 건드리지 말 것**
- 백엔드 변경 0, `invoke` 인자 변경 금지. 캐릭터 결합물(트리의 캐릭터 부분·인스펙터 세 섹션 구조)의 계약을 깨지 않는다. 새 의존성은 `lucide-react` 만.

**어디서 틀리기 쉬운가**
- ComfyUI 정지 안내(`reachable`)를 잃지 않는다. 반복 미리보기는 캔버스·pixelated 로 가장자리 이어짐이 보이게. Kenney 격자를 인스펙터(340px)에 넣지 않는다.
- 화면을 바꾼 커밋: tsc·vitest, 경로 한정 커밋, handoff 에 '캡처 필요'(설계 §10 ⑤⑥⑦).
- 2026-12-12T19:40+09:00 — 보강(2026-12-12, 결합 카드를 앱에서 돌린 뒤).
- 트리 항목 관리: 캐릭터를 **트리에서 지우는 화면이 없다**(스토어 액션 removeCharacter·renameCharacter 는 있다). 캐릭터 줄에서 이름 바꾸기·지우기를 할 수 있게 한다 — 지우기는 확인 한 번("되돌릴 수 없다 — 승인본 파일은 작업 폴더에 남는다"). 다른 종류(아이콘·타일·텍스처·VFX) 항목도 같은 방식으로 지울 수 있어야 한다.
- 병행 작업 경계: 이 카드는 '뷰포트 마스크 도구' 카드와 동시에 진행될 수 있다. 이 카드는 `src/studio/CharacterStudio.tsx`·`Inspector.tsx`·`Viewport.tsx`·`ViewportControls.tsx`·`playback.ts` 를 건드리지 않는다(마스크 도구 카드의 영역). 캐릭터 트리의 이름 바꾸기·지우기는 `ProjectTree.tsx` 안에서만 구현하고, 그 액션은 이미 `projectStore` 에 있다.

## Handoff
- 2026-12-12T20:06+09:00 — QUESTION: 완료보고: 커밋 aaea83e — 18 files, 2782 insertions/923 deletions. [종류별] 새 src/studio/kinds/** — KindStudio.tsx(컨테이너: 선택 항목·시트 캐시·Kenney 상태·VFX 재생 상태 소유), KindCenter.tsx(중앙: 결과/검토 탭 + 종류별 뷰포트 + 설정 대화상자), KindInspector.tsx(우측 섹션들), KindLibrary.tsx(소재 좌 검색·중앙 격자·우 미리보기·채택), kindsLogic.ts(순수), studio-kinds.css. invoke 인자 대조: comfy_generate(t1_icon)·batch_generate_icons·queue_enqueue·t6_generate_tileset·t7_generate_texture·t8_generate_vfx·kenney_contact_sheet·kenney_adopt 모두 지워진 screens/{Icons,Textures,Vfx,Library}.tsx·components/TilesetForm.tsx 에서 인자 그대로(KindInspector.tsx:138·254·366·471·604·702, KindStudio.tsx:171·204) — 백엔드 변경 0. 아이콘 '단일' 흐름 UI 신설(죽은 안내는 옮기지 않음 — t1 틀 자리 prompt·negative·width·height·seed만, 참조 자리는 t1에 없어 미포함: template.rs 미사용 인자 loud reject 확인). 시트 저장은 save_result(kind icon|tileset|texture|vfx — preview.rs RESULT_KINDS 화이트리스트 확인)로 작업 폴더에 남기고 경로를 트리 항목에 기록 → 재시작 뒤 image_preview(path,2048)로 복원(KindStudio.tsx:294). 타일·텍스처 뷰포트 반복 미리보기: canvas drawTiled 3×3 pixelated(타일은 컷 스텝퍼 ◀▶로 컷 선택, 시트는 unity_meta SheetLayout 한 행 실측 반영), VFX 뷰포트·하단 타임라인은 재생 부품 Viewport·ViewportControls·Timeline 재사용(spec={rows:1,cols:frames,cell}) — BottomPanel.tsx에서 screen==='vfx'일 때 같은 Timeline 부품에 종류 컨테이너 재생 상태 연결. 소재는 Kenney 격자가 중암(THUMB 64px 셀 클릭), 인스펙터에 큰 미리보기(CSS 배경 잘라내기)·채택 출력 루트·[채택]. 검토는 중앙 탭, 설정은 대화상자 — Review.tsx·Settings.tsx 내부 무변경. [트리 항목 관리] ProjectTree.tsx: 캐릭터 줄에 이름 바꾸기(✎ 인라인 편집, Enter 저장·Esc 취소 — store renameCharacter)·지우기(✕ → 확인 한 번 인라인 "되돌릴 수 없다 — 승인본 파일은 작업 폴더에 남는다. 지울까?" → removeCharacter)를 추가(55~115행). 종류 항목(아이콘·타일·텍스처·VFX)도 같은 확인 문구로 지우기(removeKindItem) — 프로젝트스토어 액션 신설 addKindItem·removeKindItem(projectStore.ts:620·625, 순수 newKindItem·coerce 포함, 저장 버전 1 유지 — 옛 저장은 kindItems 빈 목록으로 복원, 시험 6건). 종류 트리는 세트→항목(아이콘 세트의 하위 항목 성공·실패 표시)·목록으로 펼침. [시험] kindsLogic.test.ts(11단언): vfxSheetSpec(한 행 규격·가드), tileCutRect·clampCutIndex(컷 사각형·범위 밖 절단), drawTiled(9칸 좌표·픽셀 보정 끔·2×2), gridOverlayStyle(백분율 칸·가드), kindLabel, seamVerdictHuman(pass→사용 가능 — 완료 문구에서 영문 판정값 제거), REMOVE_CONFIRM_MESSAGE(되돌릴 수 없다·작업 폴더 포함). projectStore.test.ts 종류 항목 6건: 추가 기록(kind·경로·규격), 세트 하위 항목, 해당 항목만 삭제, serialize→parse 왕복, 옛 저장(v1) 빈 목록 복원, 깨진 kindItems 버림. [검증] npx tsc --noEmit → TSC_EXIT=0(오류 0). npx vitest run → "Tests  189 passed  (189)" (11 files — 기존 145+신규). App.tsx 116줄(150 이하). 경로 한정 커밋(git add -A 미사용), docs/kanban 미커밋, push·done 금지 준수, 캐릭터 결합물 파일(CharacterStudio·Inspector·Viewport·ViewportControls·Timeline·playback·studio.css·mask*) 무변경. [앱에서 봐야 하는 것 — 캡처 필요, 설계 §10 ⑤⑥⑦] ⑤ 타일: 생성 → 중암 타일셋 시트 + 컷 스텝퍼로 3×3 반복 미리보기 가장자리 이어짐 확인 ⑥ VFX: 생성 → 중암 프레임 재생(재생·속도·반복) + 하단 타임라인 스크러빙 연동 ⑦ 소재: 팩 루트 지정 검색 → 중암 격자 클릭 선택 → 인스펙터 큰 미리보기·채택. 각 종류 흐름: 아이콘 단일 생성·목록 배치(진행 표시)·큐 등록+자동 실행, 텍스처 생성+3×3 반복, 트리에서 항목 선택→뷰포트 복원(재시작 뒤에도), 항목·캐릭터 이름 바꾸기·지우기(확인 한 번), 검토 탭·설정 대화상자 열고 닫기. [못 한 것·판단 요청] ① 실렌더·실생성·실채택 미실행(앱 직접 구동 금지) — 위 항목 전부 오케스트레이터 캡처 확인 필요. ② src/components/TilesetForm.tsx가 옮긴 뒤 미참조로 남는다 — components/**는 재사용만이라 지우지 않았다(뒷정리 카드 또는 다음 작업자 몫으로 보고). ③ 아이콘 세트 시트·타일셋·VFX 시트의 save_result 저장 실패 시(디스크 오류 등) 항목은 세션에만 그림이 보이고 재시작 뒤 "저장 파일이 없다" 안내 — 조용한 실패 대신 이 표시로 대체했다(저장 실패를 막진 않는다). 판단 필요하면 지시를. ④ icons 배치 spec은 성공 항목 수를 칸 수로 기록(batch.rs SheetLayout 한 행 실측 근거) — 실제 시트와 어긋나면 캡처로 보고 바란다.

## Result
- 2026-12-12T20:27+09:00 — [리뷰어 격리 검증 2026-12-12 — aaea83e 전 항목 통과] invoke 전수 대조(구 screens 신규 kinds 7종, 지워진 호출 0·인자 변경 0·신설 2종 모두 기존 명령 정합), 재생 부품·캐릭터 결합물·마스크·백엔드 무변경(diff EXIT=0), 시험 tsc 0·vitest 189, 뮤테이션 drawTiled 3×2→3실패·removeKindItem 전체삭제→1실패. App.tsx 116줄. 저장 버전 1 유지(옛 데이터 파기 없음). 사실 2건: kindsLogic 시험 실측 12(handoff 표기 11), TilesetForm.tsx 고아 잔존(handoff 인정 — 정리 카드로).
[오케스트레이터 실앱 확인 2026-12-12] 타일 t6 실생성 48컷 + 3×3 반복 미리보기 실렌더(원본 해상도 캡처)·판정 사람 말. VFX t8 실생성 8프레임·재생 실측 프레임 4→6→7→8 정지('한 번'). 소재 검색 폼 렌더·오류 가시성 확인(색인 DB 부재는 환경 — 예정: 재구축+사람 말 안내는 정리 카드). 트리 이름 바꾸기/지우기 단추 표시·앱 4회 재시작에 상태 복원. 이관(정리 카드 캡처 목록): 아이콘 단일 실생성·목록 배치·큐 등록·확인 대화상자·정지 배너·검토/설정.
[고아 정리] src/components/TilesetForm.tsx 미참조 — '스튜디오 용어 정리' 카드에서 삭제.
