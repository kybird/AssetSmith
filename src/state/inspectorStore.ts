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

/// 큰 보기 — 뷰포트가 후보를 크게 보여 주는 동안 '무엇을 크게 보는지' 화면이
/// 말하게 하는 상태('크게 보기에 피드백' 카드). **하나의 상태로 통일**이다 —
/// 칸마다 별도 큰보기 상태를 두면 표시가 중구난방으로 돌아온다(카드 지시서).
/// - label: 배지 문언('앞 뷰'·'기준 자세'·'걷기'…).
/// - slot:  이 후보가 속한 만들기 슬롯(base·directions·walk…) — 트리 칸 강조.
/// - cell:  시트 칸 주소(해당하면) — 시트 칸 강조(기준 자세 칸·해당 뷰 칸).
export type BigView = { label: string; slot: string | null; cell: SheetCell | null };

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
  /// 큰 보기 — 후보를 크게 보는 동안에만 있다. 후보는 세션 물건이라 저장하지
  /// 않는다(다시 켜면 크게 보던 후보가 없는데 배지가 남으면 거짓말이 된다) —
  /// partialize 에서 뺐고, 병합(mergePersistedInspector)이 null 로 되돌린다.
  bigView: BigView | null;
  setTarget: (target: InspectorTarget) => void;
  setBigView: (bigView: BigView | null) => void;
};

/// 병합 몸통 — persist merge 옵션이 위임하는 순수 함수('zustand persist merge
/// 승격 경로' 무소속 시험 패턴과 같은 분리). 계약:
/// - target 은 닦아서 받는다(옛·깨진 값은 정의 대상).
/// - bigView 는 **항상 null 로 되돌린다** — 큰 보기는 세션 상태(후보가 살아 있을
///   때만 참인 표시)라 저장에서 되살리지 않는다.
export function mergePersistedInspector(
  persisted: unknown,
): Pick<InspectorState, "target" | "bigView"> {
  const p = (persisted ?? {}) as { target?: unknown };
  return {
    target: coerceInspectorTarget(p.target),
    bigView: null,
  };
}

/// 화면 위치(uiStore)와 같은 지속 방식 — 앱을 다시 켜도 마지막 대상이 유지된다.
export const useInspectorStore = create<InspectorState>()(
  persist(
    (set) => ({
      target: DEFAULT_INSPECTOR_TARGET,
      bigView: null,
      setTarget: (target) => set({ target }),
      setBigView: (bigView) => set({ bigView }),
    }),
    {
      name: "ui.inspector",
      partialize: (st) => ({ target: st.target }),
      // 저장된 대상을 그대로 믿지 않는다 — 옛·깨진 값은 정의 대상으로 되돌린다.
      merge: (persisted, current) => ({
        ...current,
        ...mergePersistedInspector(persisted),
      }),
    },
  ),
);

/// 큰 보기 중인 슬롯인지 — 트리 칸 강조('확정·동작·내보내기' 이후 UI 가 쓰는
/// 순수 판정). bigView 가 없으면 어느 칸도 큰 보기 중이 아니다.
export function isBigViewSlot(bigView: BigView | null, slotId: string): boolean {
  return bigView !== null && bigView.slot === slotId;
}
