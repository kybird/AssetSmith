// 인스펙터 전환 렌더 테스트 ('선택 기반 인스펙터 껍데기' 카드 AC #1·#2·#3).
// DOM 이 없는 node 환경에서 renderToStaticMarkup(React SSR)으로 실제 렌더를
// 증명한다 — 선택(target)이 바뀌면 인스펙터 내용이 통째로 바뀌고, 고정 4섹션
// 스택의 흔적이 없으며, 실행 단추가 입력 바로 아래·결과가 그 근처에 나온다.
//
// zustand v5 는 SSR 에서 getInitialState 를 읽어 store 변경이 렌더에 반영되지
// 않는다 — 그래서 결합 상태를 StudioApi(props)로 직접 꽂는 InspectorView 를
// 테스트한다. target 값은 트리 핸들러가 남기는 값과 같다:
//   캐릭터·설정 노드 클릭(ProjectTree.onCharacterClick) → { kind: "definition" }
//   동작 행 클릭(ProjectTree.onClipClick → selectClip)      → { kind: "clip" }

import { beforeEach, describe, expect, it } from "vitest";
import { renderToStaticMarkup } from "react-dom/server";
import { InspectorView } from "./Inspector";
import type { StudioApi } from "./CharacterStudio";
import { newCharacter, type Character } from "../state/projectStore";
import type { InspectorTarget } from "../state/inspectorStore";

function knightCharacter(): Character {
  const c = newCharacter("기사", "a knight in silver armor");
  // 기준 자세(정의 승인본)·걷기 승인본 — 승인 상태의 화면 흐름을 본다.
  c.definition.basePosePath = "D:\\작업\\base_ok.png";
  c.clips.walk = {
    ...c.clips.walk,
    status: "approved",
    approvedPath: "D:\\작업\\walk_ok.png",
    sheet: { rows: 4, cols: 4, cell: 1024 },
  };
  return c;
}

/** 결합 상태 최소 판 — InspectorView 가 그리는 데 필요한 필드만 (나머지는 안 쓴다).
 *  verifiedExists 는 참 — 승인본이 실제로 있는 흐름(내보내기·승인 문구)을 본다. */
function fakeStudio(character: Character | null, clipId: StudioApi["clipId"]): StudioApi {
  const base: Partial<StudioApi> = {
    reachable: false,
    genBusy: false,
    approveBusy: false,
    character,
    clipId,
    updatePrompt: () => {},
    setRequiredClips: () => {},
    referencePath: "",
    setReferencePath: () => {},
    generate: () => {},
    approve: () => {},
    discard: () => {},
    lastResult: null,
    verdict: null,
    progress: null,
    stageText: null,
    maskResult: null,
    maskOpen: false,
    maskForPath: null,
    candidates: [],
    regeneratePart: () => {},
    approveRegen: () => {},
    discardRegenCandidate: () => {},
    exportDir: "",
    setExportDir: () => {},
    setClipFps: () => {},
    exportCellSize: 32,
    setExportCellSize: () => {},
    matteBusy: false,
    mattePreview: null,
    runMattePreview: () => {},
    exportNote: null,
    verifiedExists: () => true,
  };
  return base as StudioApi;
}

const targetDefinition: InspectorTarget = { kind: "definition" };
const targetClip: InspectorTarget = { kind: "clip" };

let knight: Character;

beforeEach(() => {
  knight = knightCharacter();
});

describe("선택 전환 — 인스펙터 내용이 통째로 바뀐다 (AC #2)", () => {
  it("캐릭터·설정 노드 선택(트리 onCharacterClick 의 대상) → 정의 패널", () => {
    const html = renderToStaticMarkup(
      <InspectorView s={fakeStudio(knight, "base")} target={targetDefinition} />,
    );
    expect(html).toContain("캐릭터 정의");
    expect(html).toContain("설정 v1");
    expect(html).toContain("a knight in silver armor");
    expect(html).toContain("필요 동작 목록");
    // 정의 패널에는 생성 폼 조각이 없다 — 내용이 통째로 바뀐다.
    expect(html).not.toContain("네거티브");
    expect(html).not.toContain(">생성<");
  });

  it("동작(기본) 선택(트리 onClipClick 의 대상) → 그 칸의 생성 흐름", () => {
    const html = renderToStaticMarkup(
      <InspectorView s={fakeStudio(knight, "base")} target={targetClip} />,
    );
    expect(html).toContain("동작");
    expect(html).toContain("기본");
    expect(html).toContain("네거티브");
    expect(html).toContain(">생성<");
    expect(html).toContain("승인 →");
    // 동작 패널에는 정의 패널 고유 내용이 없다.
    expect(html).not.toContain("필요 동작 목록");
  });

  it("같은 결합 상태에서 target 만 바꿔도 렌더가 통째로 바뀐다", () => {
    const s = fakeStudio(knight, "base");
    const definition = renderToStaticMarkup(<InspectorView s={s} target={targetDefinition} />);
    const clip = renderToStaticMarkup(<InspectorView s={s} target={targetClip} />);
    expect(definition).not.toEqual(clip);
    expect(definition).toContain("필요 동작 목록");
    expect(clip).toContain(">생성<");
  });

  it("동작(걷기) 선택 → 걷기의 기준 한 장 입력과 Unity 내보내기", () => {
    const html = renderToStaticMarkup(
      <InspectorView s={fakeStudio(knight, "walk")} target={targetClip} />,
    );
    expect(html).toContain("기준 한 장 경로");
    expect(html).toContain("Unity로 내보내기");
    // 기준 자세(기본) 전용 입력은 걷기 패널에 없다.
    expect(html).not.toContain("네거티브");
  });

  it("캐릭터가 없으면 어떤 대상이든 '비었다' 안내만 나온다", () => {
    const html = renderToStaticMarkup(
      <InspectorView s={fakeStudio(null, "base")} target={targetClip} />,
    );
    expect(html).toContain("캐릭터를 고르거나");
    expect(html).not.toContain(">생성<");
    expect(html).not.toContain("필요 동작 목록");
  });

  it("종류 노드 대상은 자리만 확보한 안내 패널이다 (이식은 나중)", () => {
    const html = renderToStaticMarkup(
      <InspectorView s={fakeStudio(knight, "base")} target={{ kind: "kinds", assetKind: "tiles" }} />,
    );
    expect(html).toContain("이식");
    expect(html).toContain("타일");
    // 종류 패널은 캐릭터 데이터를 그리지 않는다.
    expect(html).not.toContain("a knight in silver armor");
  });

  it("시트 칸(기준 자세) 클릭 대상 → 그 칸의 조작 패널이 열린다 (AC #2 — '뷰포트 = 설정 시트')", () => {
    const html = renderToStaticMarkup(
      <InspectorView s={fakeStudio(knight, "walk")} target={{ kind: "sheetCell", cell: "basePose" }} />,
    );
    expect(html).toContain("시트");
    expect(html).toContain("기준 자세");
    // 그 칸을 만드는 길 — 기본 칸으로 연다.
    expect(html).toContain("기본 칸 열기");
    // 동작 패널이 아니다 — 내용이 통째로 바뀐다.
    expect(html).not.toContain("네거티브");
  });

  it("시트 칸(방향 뷰) 클릭 대상 → 그 뷰의 조작 패널이 열린다 (AC #2)", () => {
    const html = renderToStaticMarkup(
      <InspectorView s={fakeStudio(knight, "walk")} target={{ kind: "sheetCell", cell: "left" }} />,
    );
    expect(html).toContain("왼쪽 뷰");
    // 그 뷰를 채우는 길 — 방향 칸으로 연다.
    expect(html).toContain("방향 칸 열기");
    expect(html).not.toContain("기본 칸 열기");
  });
});

describe("고정 4섹션 스택의 흔적이 없다 (AC #1)", () => {
  it("모든 패널에 옛 섹션 구조(insp-section·insp-title)와 섹션 제목이 없다", () => {
    const htmls = [
      renderToStaticMarkup(<InspectorView s={fakeStudio(knight, "base")} target={targetDefinition} />),
      renderToStaticMarkup(<InspectorView s={fakeStudio(knight, "base")} target={targetClip} />),
      renderToStaticMarkup(<InspectorView s={fakeStudio(knight, "walk")} target={targetClip} />),
    ];
    for (const html of htmls) {
      expect(html).not.toContain("insp-section");
      expect(html).not.toContain("insp-title");
      // 옛 고정 섹션 제목(만들기·다시 그리기·결과·내보내기)이 제목 요소로 나오지 않는다.
      expect(html).not.toContain(">만들기<");
      expect(html).not.toContain(">다시 그리기<");
      expect(html).not.toContain(">결과<");
      expect(html).not.toContain(">내보내기<");
    }
  });
});

describe("실행 단추는 입력 바로 아래, 결과는 그 근처다 (AC #3, Case 95)", () => {
  it("기본 칸 — 설명문·네거티브·시드·크기 입력 뒤에 생성 단추, 그 근처에 승인", () => {
    // 아직 승인 전인 캐릭터 — '승인하면 트리에 ✓' 안내가 결과 근처에 나온다.
    const fresh = newCharacter("기사", "a knight in silver armor");
    const html = renderToStaticMarkup(
      <InspectorView s={fakeStudio(fresh, "base")} target={targetClip} />,
    );
    const iDescription = html.indexOf("설명문");
    const iNegative = html.indexOf("네거티브");
    const iSeed = html.indexOf("시드");
    const iSize = html.indexOf("크기");
    const iGenerate = html.indexOf(">생성<");
    const iResult = html.indexOf("승인하면 트리에 ✓ 이 붙는다");
    expect(iDescription).toBeGreaterThan(-1);
    expect(iNegative).toBeGreaterThan(iDescription);
    expect(iSeed).toBeGreaterThan(iNegative);
    expect(iSize).toBeGreaterThan(iSeed);
    expect(iGenerate).toBeGreaterThan(iSize); // 실행 단추는 입력들 바로 뒤다
    expect(iResult).toBeGreaterThan(iGenerate); // 결과 안내는 그 근처(뒤)다
  });

  it("걷기 칸 — 기준 한 장 입력 뒤에 생성 단추가 나온다", () => {
    const html = renderToStaticMarkup(
      <InspectorView s={fakeStudio(knight, "walk")} target={targetClip} />,
    );
    const iReference = html.indexOf("기준 한 장 경로");
    const iGenerate = html.indexOf(">생성<");
    expect(iReference).toBeGreaterThan(-1);
    expect(iGenerate).toBeGreaterThan(iReference);
  });
});
