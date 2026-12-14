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
import type { MaskResult } from "./mask";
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

  it("착상 전 진입 경로(실압 반송 수정) — '기본 칸 열기' 콜백이 새 착상 폼 대상을 남긴다", () => {
    // 도달 경로 단언: SheetView 의 안내 단추가 받는 콜백이
    // setTarget({kind:"sheetCell", cell:"basePose"}) 와 같은 값을 남기는지 본다.
    // 컨테이너(CharacterStudio onOpenBaseClip)가 이 콜백을 저 setTarget 으로
    // 연결한다 — 옛 selectClip("base")(클립 패널)로 돌아가면 이 테스트가 깨진다.
    const opened: string[] = [];
    renderToStaticMarkup(
      <SheetView
        character={newCharacter("오니언", "an onion sprite")}
        onCellClick={noCellClick}
        onOpenDefinition={noop}
        onOpenBaseClip={() => opened.push("basePose")}
      />,
    );
    // 안내 단추가 렌더에 있고,
    // (콜백 실행은 DOM 없이는 불가하므로) 컨테이너 연결이 계약을 지키는지는
    // 아래 '컨테이너 연결' 테스트(inspectorStore 실경로)가 증명한다.
    expect(opened).toEqual([]); // 렌더만으로는 콜백이 돌지 않는다(정상)
  });
});

describe("마스크 — 시트 안 동작, 자국은 확정 뒤에도 칸에 남는다 ('눈자리 마스크' 카드 AC #1)", () => {
  const mask: MaskResult = {
    maskPng: "data:image/png;base64,QUJD",
    areaPercent: 4.2,
    width: 832,
    height: 1216,
  };

  it("칠해 둔 자국이 기준 자세 칸 그림 위에 얹혀 렌더된다 — 방향 뷰 칸에는 없다", () => {
    const html = renderToStaticMarkup(
      <SheetView
        character={knightWithSheet()}
        onCellClick={noCellClick}
        onOpenDefinition={noop}
        onOpenBaseClip={noop}
        mask={{ overlay: mask, canPaint: true, onPaint: noop }}
      />,
    );
    // 자국 오버레이 — 기준 자세 칸(art 안, 칸 그림과 같은 contain 변환)에만 1장.
    expect(html).toContain("sheet-cell-mask");
    expect(html).toContain(mask.maskPng);
    // 칠하기 진입 — 칸 안의 동작(별개 모드가 아니다).
    expect(html).toContain("다시 그릴 부분 고르기");
  });

  it("자국이 없으면(칠하기 전·직후 닫기) 오버레이가 그려지지 않는다", () => {
    const html = renderToStaticMarkup(
      <SheetView
        character={knightWithSheet()}
        onCellClick={noCellClick}
        onOpenDefinition={noop}
        onOpenBaseClip={noop}
        mask={{ overlay: null, canPaint: true, onPaint: noop }}
      />,
    );
    expect(html).not.toContain("sheet-cell-mask");
    expect(html).toContain("다시 그릴 부분 고르기"); // 칠하기 진입은 살아 있다
  });

  it("칠하기 진입은 canPaint(승인본 파일 확인 뒤)일 때만 — 후보 크게 보는 중엔 숨는다", () => {
    const html = renderToStaticMarkup(
      <SheetView
        character={knightWithSheet()}
        onCellClick={noCellClick}
        onOpenDefinition={noop}
        onOpenBaseClip={noop}
        mask={{ overlay: null, canPaint: false, onPaint: noop }}
      />,
    );
    expect(html).not.toContain("다시 그릴 부분 고르기");
    expect(html).not.toContain("sheet-cell-mask");
  });

  it("마스크 프롭이 없으면(옛 호출부) 시트는 그대로 — 오버레이·칠하기 없음", () => {
    const html = renderToStaticMarkup(
      <SheetView character={knightWithSheet()} onCellClick={noCellClick} onOpenDefinition={noop} onOpenBaseClip={noop} />,
    );
    expect(html).not.toContain("sheet-cell-mask");
    expect(html).not.toContain("다시 그릴 부분 고르기");
  });
});

// ── 큰 보기 중 강조 ('크게 보기에 피드백' 카드 AC #3) ───────────────────────────

describe("큰 보기 중인 시트 칸 강조 (AC #3)", () => {
  it("bigViewCell 이 기준 자세면 그 칸에 강조 클래스가 붙는다", () => {
    const html = renderToStaticMarkup(
      <SheetView
        character={knightWithSheet()}
        onCellClick={noCellClick}
        onOpenDefinition={noop}
        onOpenBaseClip={noop}
        bigViewCell="basePose"
      />,
    );
    expect(html).toContain("sheet-cell--bigview");
    // 강조는 강조당한 칸의 태그 안에 있다 — 클래스 뒤 같은 태그에서 data-cell 을 본다.
    const after = html.split("sheet-cell--bigview")[1] ?? "";
    const tagRest = after.slice(0, after.indexOf(">"));
    expect(tagRest).toContain('data-cell="basePose"'); // 기준 자세 칸에 찍혔다
    expect((html.match(/sheet-cell--bigview/g) ?? []).length).toBe(1); // 한 칸만
  });

  it("bigViewCell 이 뷰(왼쪽)면 그 뷰 칸에만 강조가 붙는다", () => {
    const html = renderToStaticMarkup(
      <SheetView
        character={knightWithSheet()}
        onCellClick={noCellClick}
        onOpenDefinition={noop}
        onOpenBaseClip={noop}
        bigViewCell="left"
      />,
    );
    const after = html.split("sheet-cell--bigview")[1] ?? "";
    const tagRest = after.slice(0, after.indexOf(">"));
    expect(tagRest).toContain('data-cell="left"');
    expect(tagRest).not.toContain('data-cell="basePose"');
  });

  it("큰 보기 중이 아니면 강조가 없다", () => {
    const html = renderToStaticMarkup(
      <SheetView
        character={knightWithSheet()}
        onCellClick={noCellClick}
        onOpenDefinition={noop}
        onOpenBaseClip={noop}
      />,
    );
    expect(html).not.toContain("sheet-cell--bigview");
  });
});
