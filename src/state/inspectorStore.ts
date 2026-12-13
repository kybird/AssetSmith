import { create } from "zustand";
import { persist } from "zustand/middleware";
import { isAssetKind, isViewName, type AssetKindId, type ViewName } from "./projectStore";

// 인스펙터 대상 — 선택 기반 껍데기('선택 기반 인스펙터 껍데기' 카드)가 무엇을
// 보여줄지 정하는 화면 상태다. **projectStore(캐릭터·동작 선택 = 데이터 선택)과
// 분리**가 계약(카드 지시서) — 이 스토어는 uiStore 계열(화면 껍데기 전용)이다.
// 동작 칸의 id 는 projectStore.selectedClipId 가 진실이라 여기에 복사하지 않는다
// (이중 선택 금지) — target.kind === "clip" 인 동안 인스펙터는 그 선택을 따른다.

/// 설정 시트 칸 — 기준 자세 + 방향 뷰들('뷰포트 = 설정 시트' 카드). 칸 클릭이
/// 이 대상으로 인스펙터에 전달된다(설계 §3 — 칸 클릭이 선택이다).
export type SheetCell = "basePose" | ViewName;

/// 인스펙터가 보여줄 패널 종류 (설계 §3 — 선택이 바뀌면 내용이 통째로 바뀐다).
export type InspectorTarget =
  /// 캐릭터·설정(v1) 노드 — 정의 조작(설명문·규격·필요 동작 목록·팔레트).
  | { kind: "definition" }
  /// 동작 칸 — 그 칸의 생성·내보내기(칸은 projectStore.selectedClipId).
  | { kind: "clip" }
  /// 설정 시트 칸 — 그 칸(기준 자세·방향 뷰)의 조작.
  | { kind: "sheetCell"; cell: SheetCell }
  /// 종류 노드 — 자리만 확보(생성 폼 이식은 나중 — 기존 종류 화면으로 안내).
  | { kind: "kinds"; assetKind: AssetKindId };

export const DEFAULT_INSPECTOR_TARGET: InspectorTarget = { kind: "definition" };

/// 저장된 모양을 믿지 않고 닦는다 — 모르는 값은 정의 대상으로 되돌린다.
export function coerceInspectorTarget(raw: unknown): InspectorTarget {
  if (typeof raw !== "object" || raw === null) return DEFAULT_INSPECTOR_TARGET;
  const r = raw as Record<string, unknown>;
  if (r.kind === "clip") return { kind: "clip" };
  if (r.kind === "sheetCell" && (r.cell === "basePose" || isViewName(r.cell))) {
    return { kind: "sheetCell", cell: r.cell as SheetCell };
  }
  if (r.kind === "kinds" && isAssetKind(r.assetKind)) {
    return { kind: "kinds", assetKind: r.assetKind };
  }
  return DEFAULT_INSPECTOR_TARGET;
}

type InspectorState = {
  target: InspectorTarget;
  setTarget: (target: InspectorTarget) => void;
};

/// 화면 위치(uiStore)와 같은 지속 방식 — 앱을 다시 켜도 마지막 대상이 유지된다.
export const useInspectorStore = create<InspectorState>()(
  persist(
    (set) => ({
      target: DEFAULT_INSPECTOR_TARGET,
      setTarget: (target) => set({ target }),
    }),
    {
      name: "ui.inspector",
      partialize: (st) => ({ target: st.target }),
      // 저장된 대상을 그대로 믹지 않는다 — 옛·깨진 값은 정의 대상으로 되돌린다.
      merge: (persisted, current) => {
        const p = (persisted ?? {}) as { target?: unknown };
        return { ...current, target: coerceInspectorTarget(p.target) };
      },
    },
  ),
);
