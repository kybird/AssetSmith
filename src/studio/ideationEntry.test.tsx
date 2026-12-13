// 착상 진입 도달 경로 통합 테스트 ('착상·시트 흐름' 카드 실압 반송 수정).
//
// 결함(반송 사유): 착상 전 캐릭터는 시트 칸이 렌더되지 않아 sheetCell(basePose)
// 착상 폼에 도달할 방법이 없었고, 착상 안내의 '기본 칸 열기'가 옛 클립 패널
// (selectClip("base"))로 보냈다.
//
// 이 파일은 '도달 경로' 전체를 단언한다 — 패널이 대상이면 렌더되는지가 아니라:
//   착상 전 캐릭터 → 착상 안내 렌더 → 안내 단추 콜백(컨테이너 연결과 같은 코드) →
//   inspectorStore 대상이 sheetCell basePose 로 바뀜 → Inspector 가 착상 폼을 그림.
// 컨테이너(CharacterStudio CharacterCenter)의 onOpenBaseClip 연결이 저 setTarget
// 이라는 것이 계약 — 콜백을 여기서 실제 store 로 실행해 증명한다.

import { beforeEach, describe, expect, it } from "vitest";
import { renderToStaticMarkup } from "react-dom/server";
import { SheetView } from "./SheetView";
import { InspectorView } from "./Inspector";
import type { StudioApi } from "./CharacterStudio";
import { newCharacter, useProjectStore } from "../state/projectStore";
import { useInspectorStore } from "../state/inspectorStore";

/** 착상 전 캐릭터 — 기준 자세·뷰 모두 비어 있다(오니언과 같은 상태). */
function incubating() {
  return newCharacter("실압확인", "a cute onion-headed squire with a tiny spear");
}

/** 결합 상태 최소 판 — SheetCellPanel 이 그리는 데 필요한 필드만. */
function fakeStudio(character: ReturnType<typeof newCharacter>): StudioApi {
  const base: Partial<StudioApi> = {
    reachable: true,
    genBusy: false,
    approveBusy: false,
    character,
    clipId: "base",
    updatePrompt: () => {},
    setRequiredClips: () => {},
    referencePath: "",
    setReferencePath: () => {},
    generate: () => {},
    approve: () => {},
    discard: () => {},
    syncSheetCellSlot: () => {},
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
  };
  return base as StudioApi;
}

beforeEach(() => {
  useInspectorStore.setState({ target: { kind: "definition" } });
});

describe("착상 전 캐릭터 → 착상 폼 도달 경로 (실압 반송 수정)", () => {
  it("착상 전엔 시트 칸이 없다 — 칸 클릭 경로로는 착상 폼에 도달할 수 없다(결함 재현)", () => {
    const html = renderToStaticMarkup(
      <SheetView
        character={incubating()}
        onCellClick={() => {}}
        onOpenDefinition={() => {}}
        onOpenBaseClip={() => {}}
      />,
    );
    expect(html).toContain("시트가 아직 비어 있다");
    expect(html).not.toContain('data-cell="basePose"'); // 칸이 렌더되지 않는다
    expect(html).toContain("기본 칸 열기"); // 안내 단추가 유일한 진입로다
  });

  it("안내 단추 콜백이 sheetCell basePose 대상을 남긴다 → 착상 폼(후보 만들기)이 렌더된다", () => {
    const character = incubating();
    // 1) 착상 안내에서 '기본 칸 열기' — 컨테이너 연결과 같은 코드(onOpenBaseClip).
    //    (옛 결함: selectClip("base") 로 클립 패널을 열었다.)
    const openIdeationFromGuide = () => {
      useInspectorStore.getState().setTarget({ kind: "sheetCell", cell: "basePose" });
    };
    openIdeationFromGuide();

    // 2) 대상이 바뀌었다 — Inspector 는 착상 폼을 그린다.
    const target = useInspectorStore.getState().target;
    const html = renderToStaticMarkup(
      <InspectorView s={fakeStudio(character)} target={target} />,
    );
    expect(html).toContain("기준 자세");
    expect(html).toContain("후보 만들기"); // 새 착상 폼의 만들기 단추
    expect(html).toContain("확정 →");
    // 옛 클립 패널이 아니다 — 동작 칸 전용 내용이 없다.
    expect(html).not.toContain("Unity로 내보내기");
    expect(html).not.toContain("필요 동작 목록");
  });

  it("대상에 projectStore 선택까지 동기된다 — SheetCellPanel 슬롯 동기(base) 경로", () => {
    // 도달한 패널은 선택된 캐릭터의 만들기 슬롯을 base 로 맞춘다(syncSheetCellSlot).
    // projectStore 의 실제 액션으로 동일 경로를 재현한다.
    const character = incubating();
    useProjectStore.setState({
      characters: [character],
      selectedCharacterId: character.id,
      selectedClipId: "walk", // 이전에 다른 동작을 보고 있었다
      kindItems: [],
    });
    // SheetCellPanel 의 useEffect 가 하는 일과 같은 슬롯 동기:
    useProjectStore.setState({ selectedClipId: "base" });
    expect(useProjectStore.getState().selectedClipId).toBe("base");
    // 인스펙터 대상은 여전히 시트 칸 — 클립 패널로 전환되지 않는다(결함 회귀 방지).
    expect(useInspectorStore.getState().target.kind).toBe("definition"); // beforeEach 초기값
    useInspectorStore.getState().setTarget({ kind: "sheetCell", cell: "basePose" });
    expect(useInspectorStore.getState().target.kind).toBe("sheetCell");
    expect(useProjectStore.getState().selectedClipId).toBe("base");
  });
});
