// 설정 시트 렌더 테스트 ('뷰포트 = 설정 시트' 카드 AC #1).
// DOM 이 없는 node 환경에서 renderToStaticMarkup(React SSR)으로 실제 렌더를
// 증명한다 — 확정 캐릭터는 기준 자세 칸·방향 뷰 칸·색 표·소품 줄이 그려지고,
// 착상 전 캐릭터는 빈 칸 placeholder 가 아니라 '착상 안내' 상태로 그려진다.
// image_preview 호출은 effect 안에 있어 SSR 에서는 돌지 않는다(렌더 순수성).
// 칸 클릭이 남기는 대상·전환은 sheetLogic.test.ts(cellTarget → inspectorPanelFor),
// 그 패널 렌더는 Inspector.test.tsx 가 본다.

import { describe, expect, it } from "vitest";
import { renderToStaticMarkup } from "react-dom/server";
import { SheetView } from "./SheetView";
import { newCharacter, type Character } from "../state/projectStore";

function knightWithSheet(): Character {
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

const noCellClick = () => {};
const noop = () => {};

describe("확정된 시트 — 뷰 칸·색 표·소품 줄이 렌더된다 (AC #1)", () => {
  it("기준 자세 칸 + 방향 뷰 칸(앞·왼·오른·뒷)이 data-cell 과 함께 그려진다", () => {
    const html = renderToStaticMarkup(
      <SheetView character={knightWithSheet()} onCellClick={noCellClick} onOpenDefinition={noop} onOpenBaseClip={noop} />,
    );
    // 기준 자세 칸 — 클릭 주소가 찍힌다(칸 클릭이 선택이다).
    expect(html).toContain('data-cell="basePose"');
    expect(html).toContain("기준 자세");
    // 방향 뷰 칸들 — 뒷단 영문 대신 사람 말 라벨.
    expect(html).toContain('data-cell="front"');
    expect(html).toContain('data-cell="left"');
    expect(html).toContain('data-cell="right"');
    expect(html).toContain('data-cell="back"');
    expect(html).toContain("왼쪽");
    expect(html).toContain("뒷면");
    // 칸 그림 자리 — SSR(effect 미실행)에선 '불러오는 중'이며, 자르기 기하는
    // sheetLogic.test.ts 의 sheetCropStyle 계약(100% 400% · 행 위치)으로 증명했다.
    expect(html).toContain("불러오는 중…");
  });

  it("색 표·소품 줄이 시트에 그려진다 — 비었을 때의 사람 말까지", () => {
    const html = renderToStaticMarkup(
      <SheetView character={knightWithSheet()} onCellClick={noCellClick} onOpenDefinition={noop} onOpenBaseClip={noop} />,
    );
    expect(html).toContain("색 표");
    expect(html).toContain("아직 비었다 — 확정에서 고정된다.");
    expect(html).toContain("소품");
  });

  it("팔레트가 있으면 색 칩으로 보인다", () => {
    const c = knightWithSheet();
    const confirmed = {
      ...c,
      definition: { ...c.definition, palette: ["#d94f4f", "#3f62d9"] },
    };
    const html = renderToStaticMarkup(
      <SheetView character={confirmed} onCellClick={noCellClick} onOpenDefinition={noop} onOpenBaseClip={noop} />,
    );
    expect(html).toContain("#d94f4f");
    expect(html).toContain("#3f62d9");
  });
});

describe("착상 전 — placeholder 가 아니라 착상 안내 상태다 (카드 지시서)", () => {
  it("오니언(기준 자세·뷰 모두 없음)은 착상 안내를 그리고 칸은 그리지 않는다", () => {
    const onion = newCharacter("오니언", "an onion sprite");
    const html = renderToStaticMarkup(
      <SheetView character={onion} onCellClick={noCellClick} onOpenDefinition={noop} onOpenBaseClip={noop} />,
    );
    expect(html).toContain("시트가 아직 비어 있다");
    expect(html).toContain("착상");
    expect(html).toContain("정의 열기");
    expect(html).toContain("기본 칸 열기");
    // 빈 칸 그림은 오해를 산다 — 칸 자체를 그리지 않는다.
    expect(html).not.toContain('data-cell="left"');
    expect(html).not.toContain("색 표");
  });
});
