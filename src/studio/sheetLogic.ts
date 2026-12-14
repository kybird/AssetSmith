// 설정 시트 로직 — 순수 함수 전용 ('뷰포트 = 설정 시트' 카드).
//
// 뷰포트가 설정 시트 그 자체다(설계 §3): 기준 자세·방향 뷰 칸·색 표·소품 줄이
// 그려지고 칸 클릭이 선택이다. 이 파일은 착상 판정·시트 자르기 기하·칸 클릭이
// 남기는 인스펙터 대상만 계산한다. DOM 을 만지지 않는다 — 실제 칸 렌더는
// SheetView.test.tsx(renderToStaticMarkup), 칸 클릭 → 인스펙터 전환은
// cellTarget → inspectorPanelFor 합성으로 증명한다.
//
// 과도기 규약(카드 '캐릭터 데이터 재정의'): 정의의 뷰 imagePath 는 방향 시트
// 경로가 네 칸에 같이 들어 있다 — 칸별 크롭은 이 카드가 처음으로 쓴다. 칸별
// 경로가 따로 생기는 것(착상·시트 흐름 카드)도 같은 함수가 처리한다.

import {
  DIRECTIONS_SHEET,
  VIEW_ORDER,
  type Character,
  type CharacterView,
  type ViewName,
} from "../state/projectStore";
import type { SheetCell } from "../state/inspectorStore";

/// 시트 칸 사람 말 — 칸 라벨·인스펙터 머리말이 쓴다. 순서는 VIEW_ORDER(뒷단
/// t4.rs DIRECTIONS_ALL)와 같다.
export const SHEET_VIEW_LABEL: Record<ViewName, string> = {
  front: "앞",
  left: "왼쪽",
  right: "오른쪽",
  back: "뒷면",
};

/// 착상 판정 — 기준 자세도, 채워진 뷰도 없으면 시트는 아직 비어 있다.
/// 이 캐릭터의 시트는 빈 칸 placeholder 가 아니라 '착상 안내'로 그린다(카드 지시서
/// — 빈 칸 그림을 보여 주면 만들어진 것으로 오해한다).
export function isIncubating(character: Character): boolean {
  return (
    character.definition.basePosePath === null &&
    character.definition.views.every((v) => v.imagePath === null)
  );
}

/// 방향 시트에서 뷰 칸 자르기 — t4 방향 시트(세로 4행×1열, 셀 정사각)의 행 순서는
/// 앞·왼·오른·뒤(VIEW_ORDER = t4.rs DIRECTIONS_ALL)다. 시트 원본을 1회 로드하고
/// CSS background-size/position 으로 이 칸의 행만 보여 주는 스타일을 백분율로
/// 돌려준다(세로 정렬 공식 — 앞=0%, 왼=1/3, 오른=2/3, 뒷=100%; 열은 하나라 x=0%).
export function sheetCropStyle(view: ViewName): {
  backgroundSize: string;
  backgroundPosition: string;
} {
  const index = Math.max(0, VIEW_ORDER.indexOf(view));
  const rows = DIRECTIONS_SHEET.rows;
  const cols = DIRECTIONS_SHEET.cols;
  return {
    backgroundSize: `${100 * cols}% ${100 * rows}%`,
    backgroundPosition: `0% ${(100 * index) / Math.max(1, rows - 1)}%`,
  };
}

/// 뷰 칸에 보여줄 그림 — 채워진 뷰들이 같은 시트 경로를 가리키면(과도기 규약)
/// 이 칸의 행을 잘라 보여 주고(crop: true), 칸별 경로가 따로면 전체를 보여 준다
/// (crop: false — 착상·시트 흐름 카드가 칸별 이미지를 채운다). 비었으면 null.
export function viewImage(
  views: readonly CharacterView[],
  view: ViewName,
): { path: string; crop: boolean } | null {
  const entry = views.find((v) => v.view === view);
  if (!entry || entry.imagePath === null) return null;
  const filled = views.filter((v) => v.imagePath !== null);
  const sharedSheet = filled.every((v) => v.imagePath === entry.imagePath);
  return { path: entry.imagePath, crop: sharedSheet };
}

/// 칸 클릭이 남기는 인스펙터 대상 — 설계 §3(뷰포트에서 뷰 칸 → 그 뷰의 조작).
/// 이 한 줄이 '칸 클릭 → 선택 이벤트'의 전부다: SheetView 의 onCellClick 이
/// setTarget(cellTarget(cell)) 로 연결된다(정의 패널·동작 칸 패널과 같은 store).
export function cellTarget(cell: SheetCell): { kind: "sheetCell"; cell: SheetCell } {
  return { kind: "sheetCell", cell };
}

// --- 머리글 탭 ('시트 칸 머리글을 탭으로' 카드) --------------------------------

/// 시트 머리글 탭 한 항목 — 칸 전환 버튼(이름)과 표시 전용 상태 배지의 짝.
export type SheetTab = {
  /// 이 탭이 여는 칸 — 클릭이 setTarget(cellTarget(cell)) 로 간다(뷰포트 칸 클릭과
  /// 같은 전환, AC #1).
  cell: SheetCell;
  /// 탭 문언 — 기준 자세 · 앞 뷰 · 왼쪽 뷰 · 오른쪽 뷰 · 뒷면 뷰.
  label: string;
  /// 지금 열려 있는 칸인지 — 머리글 강조(AC #3).
  selected: boolean;
  /// 상태 배지 문언 — 표시 전용(눌러도 선택이 아니다, AC #2).
  statusMark: string;
  /// 배지 뜻 툴팁 — 마우스를 올리면 나온다(AC #2).
  statusTooltip: string;
};

/// 시트 머리글 탭 목록 — 기준 자세 + 뷰 4칸, 고정 순서. 상태는 칸 종류별로 다르다:
/// 기준 자세는 확정(정의 basePosePath), 뷰는 채움(방향 시트 승인으로 imagePath).
export function sheetTabs(character: Character, currentCell: SheetCell): SheetTab[] {
  const baseFilled = character.definition.basePosePath !== null;
  const tabs: SheetTab[] = [
    {
      cell: "basePose",
      label: "기준 자세",
      selected: currentCell === "basePose",
      statusMark: baseFilled ? "✓ 확정" : "○ 없음",
      statusTooltip: baseFilled
        ? "확정 = 기준 자세가 기록됐다"
        : "없음 = 아직 기준 자세가 없다 — 착상 폼에서 만든다",
    },
  ];
  for (const view of VIEW_ORDER) {
    const filled = character.definition.views.find((v) => v.view === view)?.imagePath != null;
    tabs.push({
      cell: view,
      label: `${SHEET_VIEW_LABEL[view]} 뷰`,
      selected: currentCell === view,
      statusMark: filled ? "✓ 채움" : "○ 비었음",
      statusTooltip: filled
        ? "채움 = 방향 시트 승인으로 이 칸이 채워졌다"
        : "비었음 = 아직 이 칸의 그림이 없다 — 방향 칸에서 만든다",
    });
  }
  return tabs;
}
