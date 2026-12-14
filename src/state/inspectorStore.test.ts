// 큰 보기 상태 계약 테스트 ('크게 보기에 피드백' 카드).
//
// 후보를 눌러 크게 보면 뷰포트가 배지('큰 보기 — <칸 이름>')를 띄우고 트리·시트
// 칸이 강조된다. 이 파일은 그 상태의 단일 통일 계약(bigView 하나)과 병합 복원을
// 단언한다 — 배지·강조 렌더는 Inspector.test.tsx·SheetView.test.tsx가 본다.

import { beforeEach, describe, expect, it } from "vitest";
import {
  isBigViewSlot,
  mergePersistedInspector,
  useInspectorStore,
  type BigView,
} from "./inspectorStore";

const front: BigView = { label: "앞 뷰", slot: "directions", cell: "front" };

beforeEach(() => {
  useInspectorStore.setState({ bigView: null });
});

describe("bigView — 하나의 상태로 통일한다 (카드 지시서: 칸마다 별도 금지)", () => {
  it("setBigView 로 라벨·슬롯·칸이 함께 설정된다", () => {
    useInspectorStore.getState().setBigView(front);
    expect(useInspectorStore.getState().bigView).toEqual(front);
  });

  it("null 로 내리면 배지·강조가 모두 내려간다 — 후보 선택 해제·버리기 경로", () => {
    useInspectorStore.getState().setBigView(front);
    useInspectorStore.getState().setBigView(null);
    expect(useInspectorStore.getState().bigView).toBeNull();
  });
});

describe("isBigViewSlot — 트리 칸 강조 판정 (AC #3)", () => {
  it("큰 보기 슬롯과 같은 칸만 강조다", () => {
    expect(isBigViewSlot(front, "directions")).toBe(true);
    expect(isBigViewSlot(front, "base")).toBe(false);
    expect(isBigViewSlot(front, "walk")).toBe(false);
  });

  it("큰 보기가 없으면 어느 칸도 강조하지 않는다", () => {
    expect(isBigViewSlot(null, "directions")).toBe(false);
  });

  it("기준 자세 큰 보기는 base 슬롯을 강조한다", () => {
    const basePose: BigView = { label: "기준 자세", slot: "base", cell: "basePose" };
    expect(isBigViewSlot(basePose, "base")).toBe(true);
    expect(isBigViewSlot(basePose, "directions")).toBe(false);
  });
});

describe("병합 — bigView 는 세션 전용(저장에서 되살리지 않는다)", () => {
  it("저장에 bigView 흔적이 있어도 병합은 null 로 되돌린다 — 다시 켜면 크게 보던 후보가 없다", () => {
    const merged = mergePersistedInspector({
      target: { kind: "clip" },
      bigView: front, // 옛 저장에 남아 있어도
    });
    expect(merged.bigView).toBeNull(); // 배지는 거짓말을 하지 않는다
    expect(merged.target).toEqual({ kind: "clip" }); // 대상은 살린다
  });

  it("target 은 옛·깨진 값이면 정의 대상으로 닦는다(기존 계약 유지)", () => {
    expect(mergePersistedInspector({ target: { kind: "weird" } }).target).toEqual({
      kind: "definition",
    });
    expect(mergePersistedInspector(undefined).target).toEqual({ kind: "definition" });
  });
});
