// 설정 시트 계약 테스트 ('뷰포트 = 설정 시트' 카드) — 착상 판정·시트 자르기 기하·
// 칸 클릭이 남기는 인스펙터 대상. DOM 없는 node 환경 — 실제 칸 렌더는
// SheetView.test.tsx, 칸 클릭 → 인스펙터 패널 전환은 합성(cellTarget →
// inspectorPanelFor)으로 증명한다.

import { describe, expect, it } from "vitest";
import { newCharacter } from "../state/projectStore";
import { inspectorPanelFor } from "./inspectorLogic";
import {
  cellTarget,
  isIncubating,
  SHEET_VIEW_LABEL,
  sheetCropStyle,
  sheetTabs,
  viewImage,
} from "./sheetLogic";

const onion = newCharacter("오니언", "an onion sprite");

function knightWithSheet() {
  const c = newCharacter("기사", "a knight");
  const withBase = {
    ...c,
    definition: { ...c.definition, basePosePath: "D:\\기사\\base_ok.png" },
  };
  return {
    ...withBase,
    definition: {
      ...withBase.definition,
      views: withBase.definition.views.map((v) => ({ ...v, imagePath: "D:\\기사\\dir_sheet.png" })),
    },
  };
}

describe("착상 판정 — 빈 시트는 placeholder 가 아니라 착상 안내 상태다 (카드 지시서)", () => {
  it("기준 자세·뷰가 모두 없으면 착상 전이다", () => {
    expect(isIncubating(onion)).toBe(true);
  });

  it("기준 자세만 있어도 시트는 시작됐다 — 착상 안내가 아니라 칸을 그린다", () => {
    const c = {
      ...onion,
      definition: { ...onion.definition, basePosePath: "D:\\onion\\base.png" },
    };
    expect(isIncubating(c)).toBe(false);
  });

  it("뷰만 채워져도 시트는 시작됐다", () => {
    const c = {
      ...onion,
      definition: {
        ...onion.definition,
        views: onion.definition.views.map((v) => ({ ...v, imagePath: "d.png" })),
      },
    };
    expect(isIncubating(c)).toBe(false);
  });
});

describe("방향 시트 자르기 — t4 시트(세로 4행×1열)에서 이 칸의 행을 보여 준다", () => {
  it("행 순서는 앞·왼·오른·뒤다 — 세로 4행이므로 세로 25%씩 자른다", () => {
    // % 정렬 공식: 위치 = 칸 index × 100 / (행 - 1). 기대값도 같은 식으로 쓴다
    // (부동소수점 문자열을 손으로 적지 않는다).
    expect(sheetCropStyle("front")).toEqual({
      backgroundSize: "100% 400%",
      backgroundPosition: "0% 0%",
    });
    expect(sheetCropStyle("left")).toEqual({
      backgroundSize: "100% 400%",
      backgroundPosition: `0% ${(100 * 1) / 3}%`,
    });
    expect(sheetCropStyle("right")).toEqual({
      backgroundSize: "100% 400%",
      backgroundPosition: `0% ${(100 * 2) / 3}%`,
    });
    expect(sheetCropStyle("back")).toEqual({
      backgroundSize: "100% 400%",
      backgroundPosition: "0% 100%",
    });
  });

  it("과도기 규약 — 채워진 뷰들이 같은 시트 경로면 크롭이고, 칸별 경로면 전체다", () => {
    const views = knightWithSheet().definition.views;
    // 기사 — 네 칸이 같은 방향 시트 경로: 크롭해서 보여 준다.
    expect(viewImage(views, "left")).toEqual({ path: "D:\\기사\\dir_sheet.png", crop: true });
    // 카드 4가 칸별 이미지를 채우면(경로가 다르면) 전체 그림이 된다.
    const perView = views.map((v) => ({
      ...v,
      imagePath: `D:\\기사\\view_${v.view}.png`,
    }));
    expect(viewImage(perView, "front")).toEqual({
      path: "D:\\기사\\view_front.png",
      crop: false,
    });
    // 비어 있는 칸은 그림이 없다.
    expect(viewImage(onion.definition.views, "back")).toBeNull();
  });

  it("칸 사람 말 — 뒷단 영문(front/left)을 화면에 그대로 노출하지 않는다", () => {
    expect(SHEET_VIEW_LABEL.front).toBe("앞");
    expect(SHEET_VIEW_LABEL.left).toBe("왼쪽");
    expect(SHEET_VIEW_LABEL.right).toBe("오른쪽");
    expect(SHEET_VIEW_LABEL.back).toBe("뒷면");
  });
});

describe("칸 클릭 → 선택 이벤트 → 인스펙터 전환 (AC #2)", () => {
  it("칸 클릭이 남기는 대상은 sheetCell 이다 — 컨테이너가 setTarget 에 그대로 넘긴다", () => {
    expect(cellTarget("basePose")).toEqual({ kind: "sheetCell", cell: "basePose" });
    expect(cellTarget("left")).toEqual({ kind: "sheetCell", cell: "left" });
  });

  it("기준 자세 칸 클릭 → 인스펙터는 기준 자세 패널(기본 칸으로 가는 길)이 된다", () => {
    const target = cellTarget("basePose");
    expect(inspectorPanelFor(target, knightWithSheet(), "walk")).toEqual({
      panel: "sheetCell",
      cell: "basePose",
    });
  });

  it("방향 뷰 칸 클릭 → 인스펙터는 그 뷰의 패널이 된다 — 칸마다 다르다", () => {
    const knight = knightWithSheet();
    const front = inspectorPanelFor(cellTarget("front"), knight, "walk");
    const left = inspectorPanelFor(cellTarget("left"), knight, "walk");
    expect(front).toEqual({ panel: "sheetCell", cell: "front" });
    expect(left).toEqual({ panel: "sheetCell", cell: "left" });
    expect(front).not.toEqual(left);
  });
});

// ── 머리글 탭 ('시트 칸 머리글을 탭으로' 카드) ──────────────────────────────────

describe("시트 머리글 탭 — 칸 전환 탭 + 표시 전용 상태 배지 (AC #1·#2·#3)", () => {
  it("기준 자세 + 뷰 4칸, 고정 순서다 — 라벨은 사람 말(뒷단 영문 없다)", () => {
    const tabs = sheetTabs(knightWithSheet(), "basePose");
    expect(tabs.map((t) => t.cell)).toEqual(["basePose", "front", "left", "right", "back"]);
    expect(tabs.map((t) => t.label)).toEqual([
      "기준 자세",
      "앞 뷰",
      "왼쪽 뷰",
      "오른쪽 뷰",
      "뒷면 뷰",
    ]);
  });

  it("지금 열려 있는 칸만 selected 다 (AC #3 — 머리글 강조)", () => {
    const open = sheetTabs(knightWithSheet(), "left");
    expect(open.filter((t) => t.selected).map((t) => t.cell)).toEqual(["left"]);
    const openBase = sheetTabs(knightWithSheet(), "basePose");
    expect(openBase.filter((t) => t.selected).map((t) => t.cell)).toEqual(["basePose"]);
  });

  it("기준 자세 배지는 확정/없음 — 뜻 툴팁이 계약 문언대로 붙는다 (AC #2)", () => {
    const filled = sheetTabs(knightWithSheet(), "basePose")[0];
    expect(filled.statusMark).toBe("✓ 확정");
    expect(filled.statusTooltip).toContain("확정 = 기준 자세가 기록됐다");
    const empty = sheetTabs(onion, "basePose")[0];
    expect(empty.statusMark).toBe("○ 없음");
    expect(empty.statusTooltip).toContain("아직 기준 자세가 없다");
  });

  it("뷰 배지는 채움/비었음 — '채움 = 방향 시트 승인으로 이 칸이 채워졌다' (AC #2)", () => {
    const tabs = sheetTabs(knightWithSheet(), "front");
    const viewTabs = tabs.filter((t) => t.cell !== "basePose");
    for (const t of viewTabs) {
      expect(t.statusMark).toBe("✓ 채움");
      expect(t.statusTooltip).toBe("채움 = 방향 시트 승인으로 이 칸이 채워졌다");
    }
    const emptyViews = sheetTabs(onion, "front").filter((t) => t.cell !== "basePose");
    for (const t of emptyViews) {
      expect(t.statusMark).toBe("○ 비었음");
    }
  });

  it("탭 클릭이 남기는 대상은 cellTarget 과 같다 — 뷰포트 칸 클릭과 같은 전환 (AC #1)", () => {
    for (const tab of sheetTabs(knightWithSheet(), "basePose")) {
      expect(cellTarget(tab.cell)).toEqual({ kind: "sheetCell", cell: tab.cell });
    }
  });
});
