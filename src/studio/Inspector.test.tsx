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
import type { MaskResult } from "./mask";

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
 *  verifiedExists 는 참 — 승인본이 실제로 있는 흐름(내보내기·승인 문구)을 본다.
 *  overrides 로 흐름 상태(후보·reachable 등)를 덮어 쓴다. */
function fakeStudio(
  character: Character | null,
  clipId: StudioApi["clipId"],
  overrides: Partial<StudioApi> = {},
): StudioApi {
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
    syncSheetCellSlot: () => {},
    confirmDefinition: () => {},
    openSheetCell: () => {},
    lastResult: null,
    verdict: null,
    progress: null,
    stageText: null,
    maskResult: null,
    maskOpen: false,
    maskForPath: null,
    candidates: [],
    selectedCandidateId: null,
    selectCandidate: () => {},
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
    ...overrides,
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

  it("시트 칸(기준 자세) 대상 → 착상 폼이 그 칸에서 열린다 — 설명·참고·시드·크기·생성·확정 ('착상·시트 흐름')", () => {
    // 착상 전 캐릭터 — 기준 자세가 아직 없다(버튼 이름 '후보 만들기').
    const fresh = newCharacter("신규", "a fresh knight");
    const html = renderToStaticMarkup(
      <InspectorView s={fakeStudio(fresh, "base")} target={{ kind: "sheetCell", cell: "basePose" }} />,
    );
    expect(html).toContain("기준 자세");
    // 착상 입력 — 설명문·참고 그림·시드·크기.
    expect(html).toContain("설명문");
    expect(html).toContain("참고 그림");
    expect(html).toContain("시드");
    expect(html).toContain("크기");
    // 만들기·확정이 칸 안에서 끝난다 — 다른 패널로 가지 않는다.
    expect(html).toContain("후보 만들기");
    expect(html).toContain("확정 →");
    expect(html).not.toContain("필요 동작 목록");
    expect(html).not.toContain("Unity로 내보내기");
  });

  it("시트 칸(방향 뷰) 대상 → 그 뷰의 만들기 패널이 열린다 — 방향 시트 만들기·승인 ('착상·시트 흐름')", () => {
    const html = renderToStaticMarkup(
      <InspectorView s={fakeStudio(knight, "directions")} target={{ kind: "sheetCell", cell: "left" }} />,
    );
    expect(html).toContain("왼쪽 뷰");
    // ('앞 뷰 칸에서 이 뷰만 다시 그리기' 카드 AC #2) 4방향 단추는 문언을 정직하게:
    // 이 패널의 단추는 4방향 전부를 그린다.
    expect(html).toContain("4방향 한 번에 만들기");
    expect(html).toContain("각 방향을 따로 그려 4행 시트로 모은다");
    expect(html).toContain("이 뷰만 다시 그리기");
    expect(html).toContain("승인 →");
    expect(html).not.toContain("확정 →");
  });
});

describe("착상·시트 흐름 — 칸에서 만들기·후보·확정이 끝난다 ('착상·시트 흐름' 카드)", () => {
  const fresh = () => newCharacter("신규", "a fresh knight");
  const target = { kind: "sheetCell", cell: "basePose" } as const;

  it("기준 자세 칸 — 착상 입력 바로 아래에 만들기 단추, 그 근처에 후보·확정 (Case 95)", () => {
    const html = renderToStaticMarkup(
      <InspectorView s={fakeStudio(fresh(), "base", { reachable: true })} target={target} />,
    );
    const iDescription = html.indexOf("설명문");
    const iNegative = html.indexOf("네거티브");
    const iSeed = html.indexOf("시드");
    const iSize = html.indexOf("크기");
    const iMake = html.indexOf("후보 만들기");
    const iCandidates = html.indexOf("후보가 여기에 모인다");
    const iConfirm = html.indexOf("확정 →");
    expect(iDescription).toBeGreaterThan(-1);
    expect(iNegative).toBeGreaterThan(iDescription);
    expect(iSeed).toBeGreaterThan(iNegative);
    expect(iSize).toBeGreaterThan(iSeed);
    expect(iMake).toBeGreaterThan(iSize); // 실행 단추는 입력들 바로 아래
    expect(iCandidates).toBeGreaterThan(iMake); // 후보 안내는 그 근처
    expect(iConfirm).toBeGreaterThan(iCandidates); // 확정은 후보 근처
  });

  it("후보가 있으면 같은 배치를 나란히 보여 주고 확정 단추가 열린다 — 후보 없으면 확정은 잠긴다", () => {
    const cand = {
      id: "cand-1",
      dataUrl: "data:image/png;base64,AAAA",
      label: "기본",
      seed: 7,
    };
    const withCand = fakeStudio(fresh(), "base", {
      reachable: true,
      candidates: [cand],
      lastResult: cand,
    });
    const html = renderToStaticMarkup(<InspectorView s={withCand} target={target} />);
    // 후보 썸네일이 패널에 그려진다(뷰포트 후보 띠는 시트 모드에서 숨겨진다).
    expect(html).toContain("AAAA");
    expect(html).toContain("눌러 크게 본다");
    expect(html).not.toContain("disabled"); // reachable + 후보 있음 — 흐름이 풀려 있다

    const empty = renderToStaticMarkup(
      <InspectorView s={fakeStudio(fresh(), "base", { reachable: true })} target={target} />,
    );
    // 확정할 후보가 없으면 확정 단추가 잠긴다(disabled) — 만들기 입력은 살아 있다.
    expect(empty).toContain("disabled");
    expect(empty).toContain("확정 →");
  });

  it("확정된 기준 자세는 상태 표시와 '다시 만들기'로 나타난다 — 교체가 가능하다", () => {
    const html = renderToStaticMarkup(
      <InspectorView s={fakeStudio(knight, "base")} target={target} />,
    );
    expect(html).toContain("✓ 확정");
    expect(html).toContain("다시 만들기");
    expect(html).not.toContain("후보 만들기");
  });

  it("방향 칸 — 기준 자세가 없으면 만들기를 막고 이유를 말한다 (게이트)", () => {
    const html = renderToStaticMarkup(
      <InspectorView
        s={fakeStudio(fresh(), "directions", { reachable: true })}
        target={{ kind: "sheetCell", cell: "front" }}
      />,
    );
    expect(html).toContain("먼저 기준 자세를 확정한다");
    expect(html).toContain("disabled"); // 만들기·기준 경로 입력이 잠긴다
  });

  it("방향 칸 — 기준 자세가 확정돼 있으면(기사) 만들기가 열린다", () => {
    const html = renderToStaticMarkup(
      <InspectorView
        s={fakeStudio(knight, "directions", { reachable: true })}
        target={{ kind: "sheetCell", cell: "front" }}
      />,
    );
    expect(html).not.toContain("먼저 기준 자세를 확정한다");
    // 만들기 단추는 잠기지 않았다 — 게이트 통과(disabled 속성이 태그에 없다).
    expect(html).toContain(">4방향 한 번에 만들기</button>");
    // 승인은 아직 잠겨 있다 — 만들어서 후보가 생기면 열린다.
    expect(html).toContain('class="insp-approve" disabled=""');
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

// ── 마스크 — 자국 유지·한 자리 확정 ('눈자리 마스크' 카드) ──────────────────────

describe("부분 다시 그리기 — 기준 자세 칸에서 한 자리로 끝난다 ('눈자리 마스크' AC #2)", () => {
  const target = { kind: "sheetCell", cell: "basePose" } as const;
  const mask: MaskResult = {
    maskPng: "data:image/png;base64,QUJD",
    areaPercent: 4.2,
    width: 832,
    height: 1216,
  };

  it("확정된 기준 자세 + 칠한 자국 — 안내·실행·후보·확정이 같은 패널에 있다", () => {
    const html = renderToStaticMarkup(
      <InspectorView
        s={fakeStudio(knight, "base", {
          reachable: true,
          maskResult: mask,
          maskForPath: knight.definition.basePosePath, // 신선 — 칠했던 바로 그 승인본
        })}
        target={target}
      />,
    );
    // 자국 상태 안내 — 넓이가 보인다(확정 뒤에도 남는다는 문구와 함께).
    expect(html).toContain("칠한 자국이 뷰포트 기준 자세 칸에 남아 있다");
    expect(html).toContain("4.2%");
    // 실행 단추(이 부분만 다시 그리기) — 입력(이 부분에 넣을 것) 바로 아래.
    const iPartPrompt = html.indexOf("이 부분에 넣을 것");
    const iStrength = html.indexOf("바꾸는 정도");
    const iRun = html.indexOf("이 부분만 다시 그리기");
    const iCandidatesNote = html.indexOf("결과는 위 후보 띠에 모인다");
    expect(iPartPrompt).toBeGreaterThan(-1);
    expect(iStrength).toBeGreaterThan(iPartPrompt);
    expect(iRun).toBeGreaterThan(iStrength);
    expect(iCandidatesNote).toBeGreaterThan(iRun);
    // 후보·확정은 같은 패널의 공용 자리(위 후보 띠·확정 →)를 쓴다 — 다른 패널로 가지 않는다.
    expect(html).toContain("확정 →");
    expect(html).not.toContain("필요 동작 목록");
  });

  it("기준 자세가 바뀌어 자국이 오래됐으면 다시 칠하라고 말한다 — 실행은 그래도 그 자리", () => {
    const html = renderToStaticMarkup(
      <InspectorView
        s={fakeStudio(knight, "base", {
          reachable: true,
          maskResult: mask,
          maskForPath: "D:\작업\옛_승인본.png", // 지금 기준 자세와 다르다 — 오래됨
        })}
        target={target}
      />,
    );
    expect(html).toContain("자국이 오래됐다");
    // 폼·실행 단추는 여전히 같은 자리에 있다.
    expect(html).toContain("이 부분만 다시 그리기");
  });

  it("자국이 없으면 칠하기 안내가 나오고(실행 전 상태), 확정 전 캐릭터엔 블록이 아예 없다", () => {
    const confirmedHtml = renderToStaticMarkup(
      <InspectorView s={fakeStudio(knight, "base", { reachable: true })} target={target} />,
    );
    // 칠하기 안내 — SSR 은 홑따옴표를 &#x27; 로 이스케이프하므로 문장 끝부분으로 잡는다.
    expect(confirmedHtml).toContain("로 칠한다");
    expect(confirmedHtml).toContain("자국은 확정 뒤에도 남는다");

    const fresh = newCharacter("신규", "a fresh knight");
    const incubatingHtml = renderToStaticMarkup(
      <InspectorView s={fakeStudio(fresh, "base")} target={target} />,
    );
    expect(incubatingHtml).not.toContain("이 부분만 다시 그리기");
  });
});

// ── 설정 확정·'다시 만들 필요' 표시 ('확정·동작·내보내기' 카드) ──────────────────

describe("정의 패널 — 확정 단추는 입력들 바로 아래에 있다 (AC #1, Case 95)", () => {
  it("설명문·규격·팔레트·필요 동작 목록 뒤에 확정 단추, 그 아래 승격 안내", () => {
    const html = renderToStaticMarkup(
      <InspectorView s={fakeStudio(knight, "base")} target={targetDefinition} />,
    );
    const iDescription = html.indexOf("설명문");
    const iRequired = html.indexOf("필요 동작 목록");
    const iConfirm = html.indexOf("설정 확정");
    const iGuide = html.indexOf("확정하면 색 표가 고정된다");
    expect(iDescription).toBeGreaterThan(-1);
    expect(iRequired).toBeGreaterThan(iDescription);
    expect(iConfirm).toBeGreaterThan(iRequired); // 실행 단추는 입력들 바로 아래
    expect(iGuide).toBeGreaterThan(iConfirm); // 결과 안내는 그 근처
    // 승격 안내가 다음 버전(v2) 을 말한다.
    expect(html).toContain("v2");
  });

  it("설명문이 비었으면 확정이 잠기 고 이유를 말한다", () => {
    const blank = newCharacter("미완성", "");
    const html = renderToStaticMarkup(
      <InspectorView s={fakeStudio(blank, "base")} target={targetDefinition} />,
    );
    expect(html).toContain("확정하려면 설명문이 있어야 한다");
  });
});

describe("동작 패널 — 옛 버전 승인본에 '다시 만들 필요'가 표시된다 (AC #1)", () => {
  it("madeForVersion ≠ 정의 version 인 승인본 — ↻ 배지와 안내가 머리말에 붙는다", () => {
    const v2Char: Character = {
      ...knight,
      definition: { ...knight.definition, version: 2 },
      clips: {
        ...knight.clips,
        walk: {
          ...knight.clips.walk,
          status: "approved",
          approvedPath: "D:\작업\walk_v1.png",
          sheet: { rows: 4, cols: 4, cell: 1024 },
          madeForVersion: 1, // v1 시절 승인본 — 지금 정의는 v2
        },
      },
    };
    const html = renderToStaticMarkup(
      <InspectorView s={fakeStudio(v2Char, "walk")} target={targetClip} />,
    );
    expect(html).toContain("다시 만들 필요");
    expect(html).toContain("설정 v2 이전에 만든 승인본");
  });

  it("버전이 같으면 배지가 없다 — 최신 승인본", () => {
    const fresh: Character = {
      ...knight,
      clips: {
        ...knight.clips,
        walk: {
          ...knight.clips.walk,
          status: "approved",
          approvedPath: "D:\작업\walk_ok.png",
          sheet: { rows: 4, cols: 4, cell: 1024 },
          madeForVersion: knight.definition.version,
        },
      },
    };
    const html = renderToStaticMarkup(
      <InspectorView s={fakeStudio(fresh, "walk")} target={targetClip} />,
    );
    expect(html).not.toContain("다시 만들 필요");
  });
});

// ── 시트 머리글 탭 ('시트 칸 머리글을 탭으로' 카드) ──────────────────────────────

describe("시트 머리글 탭 — 칸 전환 탭·상태 배지·선택 강조 (AC #2·#3)", () => {
  it("5개 탭(기준 자세·앞·왼·오른·뒷 뷰)이 role=tab 버튼으로 렌더된다", () => {
    const html = renderToStaticMarkup(
      <InspectorView s={fakeStudio(knight, "base")} target={{ kind: "sheetCell", cell: "basePose" }} />,
    );
    expect(html).toContain('role="tablist"');
    // 탭은 버튼이다 — 문언은 유지(기준 자세·앞 뷰·왼쪽 뷰·오른쪽 뷰·뒷면 뷰).
    for (const label of ["기준 자세", "앞 뷰", "왼쪽 뷰", "오른쪽 뷰", "뒷면 뷰"]) {
      expect(html).toContain(`>${label}</button>`);
    }
    expect((html.match(/role="tab"/g) ?? []).length).toBe(5);
  });

  it("지금 열려 있는 칸의 탭만 강조된다 — aria-selected·--on 클래스 (AC #3)", () => {
    const baseOpen = renderToStaticMarkup(
      <InspectorView s={fakeStudio(knight, "base")} target={{ kind: "sheetCell", cell: "basePose" }} />,
    );
    expect(baseOpen).toContain('aria-selected="true"');
    expect(baseOpen).toContain("insp-tab--on");
    expect((baseOpen.match(/aria-selected="true"/g) ?? []).length).toBe(1); // 하나만
    expect(baseOpen).toContain('aria-selected="false"'); // 나머지 4개는 꺼져 있다

    const leftOpen = renderToStaticMarkup(
      <InspectorView s={fakeStudio(knight, "directions")} target={{ kind: "sheetCell", cell: "left" }} />,
    );
    // '왼쪽 뷰' 탭만 켜진다 — 그 버튼 요소 안에 aria-selected="true"·--on 이 함께 있다.
    const leftButton = leftOpen.split("</button>").find((chunk) => chunk.includes("왼쪽 뷰")) ?? "";
    expect(leftButton).toContain('aria-selected="true"');
    expect(leftButton).toContain("insp-tab--on");
  });

  it("상태 배지는 버튼 밖의 표시 전용 span 이다 — 툴팁이 붙고 눌러도 선택이 아니다 (AC #2)", () => {
    const html = renderToStaticMarkup(
      <InspectorView s={fakeStudio(knight, "base")} target={{ kind: "sheetCell", cell: "basePose" }} />,
    );
    // 배지는 span(title 툴팁) — 버튼이 아니다(버튼이면 눌러서 선택이 된다).
    expect(html).toContain('<span class="insp-tab-status" title="확정 = 기준 자세가 기록됐다">✓ 확정</span>');
    expect(html).not.toContain(">✓ 확정</button>");
    // 배지 span 이 버튼 안에 중첩돼 있지 않다 — 배지 뒤에 닫는 </button> 이 먼저 온다.
    const idx = html.indexOf("✓ 확정");
    const before = html.slice(Math.max(0, idx - 120), idx);
    expect(before).toContain("</button>");
    expect(before).not.toContain("<button");
    // 뷰가 비었으면 뷰 배지는 '비었음' — 뜻 툴팁이 붙는다.
    expect(html).toContain("비었음 = 아직 이 칸의 그림이 없다 — 방향 칸에서 만든다");
  });

  it("채워진 뷰의 배지는 '✓ 채움' — 뜻 툴팁이 계약 문언대로 붙는다 (AC #2)", () => {
    const filled: Character = {
      ...knight,
      definition: {
        ...knight.definition,
        views: knight.definition.views.map((v) => ({ ...v, imagePath: "D:\\시트\\dir.png" })),
      },
    };
    const html = renderToStaticMarkup(
      <InspectorView s={fakeStudio(filled, "base")} target={{ kind: "sheetCell", cell: "basePose" }} />,
    );
    expect(html).toContain('title="채움 = 방향 시트 승인으로 이 칸이 채워졌다"');
    expect(html).toContain(">✓ 채움</span>");
  });
});

// ── 크게 보기 피드백 ('크게 보기에 피드백' 카드 AC #2) ───────────────────────────

describe("후보 띠 문언 — 막연한 '곧 이 칸의 기준이 된다'를 폐기한다 (AC #2)", () => {
  it("기준 자세 칸 후보 띠 — 실제 동작을 말한다(큰 보기는 뷰포트에, 확정은 이 패널)", () => {
    // 후보가 있어야 후보 띠(그리고 그 문언)가 그려진다.
    const cand = { id: "cand-1", dataUrl: "data:image/png;base64,AAAA", label: "기본", seed: 7 };
    const html = renderToStaticMarkup(
      <InspectorView
        s={fakeStudio(knight, "base", { candidates: [cand], lastResult: cand })}
        target={{ kind: "sheetCell", cell: "basePose" }}
      />,
    );
    // ('후보 그리드' 카드) 후보가 있으면 그리드가 후보 칸으로 렌더된다 — 막연한
    // '곧 이 칸의 기준이 된다'는 폐기됐다.
    expect(html).toContain("cand-grid");
    expect(html).not.toContain("곧 이 칸의 기준이 된다");
  });
});

// ── 시드 실험 ('한 장 생성 — 시드 실험 인터페이스' 카드) ─────────────────────────

describe("시드 실험 — 시드 배지·고정 체크·이 시드로 다시 (AC #1·#2·#3)", () => {
  const seededCand = { id: "cand-1", dataUrl: "data:image/png;base64,AAAA", label: "기본", seed: 4821 };
  const noSeedCand = { id: "cand-2", dataUrl: "data:image/png;base64,BBBB", label: "기본", seed: null };

  it("후보 썸네일에 실제 생성 시드 배지가 뜬다 (AC #1)", () => {
    const html = renderToStaticMarkup(
      <InspectorView
        s={fakeStudio(knight, "base", {
          candidates: [seededCand, noSeedCand],
          selectedCandidateId: "cand-1",
        })}
        target={{ kind: "sheetCell", cell: "basePose" }}
      />,
    );
    // 시드를 아는 후보에만 배지 — 시트 배치 등 시드 미노출 후보는 배지가 없다.
    expect(html).toContain("cand-seed");
    expect(html).toContain("seed 4821");
    expect(html).not.toContain("seed 0");
  });

  it("변형 2단계 — 미세 변형·새로 뽑기 두 갈래가 보이고 기본은 새로 뽑기다 (AC #1)", () => {
    // ('변형 2단계' 카드) '시드 고정' 체크박스를 사람 말 두 갈래로 표현한다:
    // 미세 변형 = 같은 시드(설명문 한 변수만 수정), 새로 뽑기 = 무작위(기본).
    const html = renderToStaticMarkup(
      <InspectorView s={fakeStudio(knight, "base")} target={{ kind: "sheetCell", cell: "basePose" }} />,
    );
    expect(html).toContain('aria-label="변형 방식"');
    expect(html).toContain("미세 변형 (같은 시드)");
    expect(html).toContain("새로 뽑기 (무작위)");
    // 기본은 새로 뽑기 — 복불복이 기본이다(고정 체크 기본 해제 계약의 후속).
    expect(html).toContain('name="variation" checked=""'); // 새로 뽑기 라디오
    // 착상 폼(변형 선택)에는 옛 '시드 고정' 체크박스가 없다 — regen 블록의
    // 부분 재생성 체크박스만 남는다(이 카드 범위 밖).
    const formPart = html.split("부분 다시 그리기")[0] ?? "";
    expect(formPart).not.toContain("시드 고정");
    expect(formPart).toContain('role="radiogroup"');
  });

  it("선택 후보의 시드로 '이 시드로 다시'가 렌더된다 — 단추에 시드가 보인다 (AC #3)", () => {
    const html = renderToStaticMarkup(
      <InspectorView
        s={fakeStudio(knight, "base", {
          candidates: [seededCand],
          selectedCandidateId: "cand-1", // 후보 선택 상태
        })}
        target={{ kind: "sheetCell", cell: "basePose" }}
      />,
    );
    expect(html).toContain("이 시드로 다시 (4821)");
    expect(html).not.toContain("곧 이 칸의 기준이 된다");
  });

  it("시드를 모르는 후보가 선택돼 있으면 '이 시드로 다시' 단추가 없다 (AC #3 — 시트 배치)", () => {
    const html = renderToStaticMarkup(
      <InspectorView
        s={fakeStudio(knight, "base", {
          candidates: [noSeedCand],
          selectedCandidateId: "cand-2",
        })}
        target={{ kind: "sheetCell", cell: "basePose" }}
      />,
    );
    expect(html).not.toContain("이 시드로 다시");
  });
});

// ── 시트 후보 시드 배지 ('시트 후보 시드 노출' 카드 AC #2) ───────────────────────

describe("시트 후보 시드 배지 — t4·t5 시트 후보에도 시드가 보인다 (AC #2 렌더)", () => {
  it("방향 시트 후보(시드 4821)를 담은 그리드 — seed 배지가 그려진다", () => {
    const sheetCand = {
      id: "cand-sheet",
      dataUrl: "data:image/png;base64,SEVFVA==",
      label: "방향",
      seed: 4821,
    };
    const html = renderToStaticMarkup(
      <InspectorView
        s={fakeStudio(knight, "directions", {
          candidates: [sheetCand],
          selectedCandidateId: "cand-sheet",
        })}
        target={{ kind: "sheetCell", cell: "front" }}
      />,
    );
    expect(html).toContain("seed 4821");
    expect(html).toContain("cand-seed");
  });

  it("시트 후보 그리드가 후보 시드 배지를 실제로 렌더한다 — 구조 증명", () => {
    // CandidateGrid.test.tsx 가 배지 문언('seed N')을 단언하므로, 이 시험은
    // 시트 칸 패널 도달 경로에서 그리드가 실제로 그려지는지(그림 1장)까지 본다.
    const sheetCand = {
      id: "cand-sheet",
      dataUrl: "data:image/png;base64,SEVFVA==",
      label: "방향",
      seed: 4821,
    };
    const html = renderToStaticMarkup(
      <InspectorView
        s={fakeStudio(knight, "directions", {
          candidates: [sheetCand],
          selectedCandidateId: "cand-sheet",
        })}
        target={{ kind: "sheetCell", cell: "front" }}
      />,
    );
    expect(html).toContain("cand-grid"); // 그리드가 렌더됐다
    expect(html).toContain("cand-seed"); // 시드 배지도 그려졌다
    expect(html).toContain("seed 4821");
  });
});
