// 인스펙터 전환 계약 테스트 — 선택(target)이 바뀌면 패널이 바뀐다 ('선택 기반
// 인스펙터 껍데기' 카드 AC #2의 순수 절반). DOM 없는 node 환경 — 실제 렌더 전환은
// Inspector.test.tsx(renderToStaticMarkup)가 증명한다.

import { describe, expect, it } from "vitest";
import { newCharacter } from "../state/projectStore";
import type { InspectorTarget } from "../state/inspectorStore";
import { inspectorPanelFor, toggleRequiredClip } from "./inspectorLogic";

const knight = newCharacter("기사", "a knight");

describe("선택 → 인스펙터 패널 (AC #2 — 전환 계약)", () => {
  it("캐릭터·설정 노드 선택은 정의 패널이다", () => {
    const target: InspectorTarget = { kind: "definition" };
    expect(inspectorPanelFor(target, knight, "walk")).toEqual({ panel: "definition" });
  });

  it("동작 칸 선택은 그 칸의 패널이다 — 칸 id는 projectStore 선택(두 번째 인자)을 따른다", () => {
    const target: InspectorTarget = { kind: "clip" };
    expect(inspectorPanelFor(target, knight, "walk")).toEqual({ panel: "clip", clipId: "walk" });
    expect(inspectorPanelFor(target, knight, "base")).toEqual({ panel: "clip", clipId: "base" });
  });

  it("캐릭터가 없으면 정의·동작 대상은 모두 '비었다'가 이긴다 — 내용을 그릴 대상이 없다", () => {
    expect(inspectorPanelFor({ kind: "definition" }, null, "base")).toEqual({ panel: "empty" });
    expect(inspectorPanelFor({ kind: "clip" }, null, "base")).toEqual({ panel: "empty" });
  });

  it("종류 노드는 캐릭터와 무관하게 자리만 확보한 패널이다 (이식은 나중)", () => {
    const target: InspectorTarget = { kind: "kinds", assetKind: "tiles" };
    expect(inspectorPanelFor(target, knight, "walk")).toEqual({ panel: "kinds", assetKind: "tiles" });
    expect(inspectorPanelFor(target, null, "walk")).toEqual({ panel: "kinds", assetKind: "tiles" });
  });

  it("전환 — 같은 상태에서 target 만 바꾸면 패널이 통째로 바뀐다", () => {
    const selectedClipId = "base" as const;
    const definition = inspectorPanelFor({ kind: "definition" }, knight, selectedClipId);
    const clip = inspectorPanelFor({ kind: "clip" }, knight, selectedClipId);
    expect(definition).not.toEqual(clip);
    expect(definition.panel).toBe("definition");
    expect(clip.panel).toBe("clip");
  });
});

describe("필요 동작 목록 체크 토글", () => {
  it("없으면 넣고, 있으면 뺀다", () => {
    expect(toggleRequiredClip([], "walk")).toEqual(["walk"]);
    expect(toggleRequiredClip(["walk"], "walk")).toEqual([]);
    expect(toggleRequiredClip(["walk"], "death")).toEqual(["walk", "death"]);
  });

  it("결과 순서는 카탈로그 순(CLIP_IDS)으로 정규화하고 중복은 한 번만 남긴다", () => {
    expect(toggleRequiredClip(["skill", "walk"], "death")).toEqual(["walk", "death", "skill"]);
    expect(toggleRequiredClip(["walk", "walk" as never], "walk" as never)).toEqual([]);
  });
});
