import { create } from "zustand";
import { persist } from "zustand/middleware";

export type ApprovalKind =
  | "character_master"
  | "character_directions"
  | "character_walk";

export type Approval = {
  kind: ApprovalKind;
  label: string;
  path: string;
  approvedAt: number;
};

export type Approvals = Record<ApprovalKind, Approval | null>;

export const EMPTY_APPROVALS: Approvals = {
  character_master: null,
  character_directions: null,
  character_walk: null,
};

/// 다음 단계가 쓸 승인 경로 — kind별 최신 승인의 파일 경로.
export function masterPathFor(
  approvals: Approvals,
  kind: ApprovalKind,
): string | null {
  return approvals[kind]?.path ?? null;
}

/// 실행 전 입력 확인 — 기본 한 장 없이 ②·③을 누르면 이유를 말한다 (설계 §10).
export function canRunSteps(
  masterPath: string | null | undefined,
): { ok: boolean; reason: string } {
  const p = (masterPath ?? "").trim();
  if (p === "") {
    return {
      ok: false,
      reason: "먼저 ①에서 기본 한 장을 승인하거나 파일을 고르세요.",
    };
  }
  return { ok: true, reason: "" };
}

/// persist 저장 형식 직렬화·복원 — 앱을 꺼도 승인 경로가 남는다는 계약 검증용.
export function serializeApprovals(approvals: Approvals): string {
  return JSON.stringify(approvals);
}

export function parseApprovals(json: string): Approvals {
  const parsed = JSON.parse(json) as Partial<Approvals>;
  return { ...EMPTY_APPROVALS, ...parsed };
}

type WorkState = {
  approvals: Approvals;
  history: Approval[];
  approve: (a: Approval) => void;
};

/// 캐릭터 작업 승인 상태 — 승인 경로·기록은 앱을 꺼도 남는다 (설계 §7·§11).
export const useWorkStore = create<WorkState>()(
  persist(
    (set) => ({
      approvals: { ...EMPTY_APPROVALS },
      history: [],
      approve: (a) =>
        set((st) => ({
          approvals: { ...st.approvals, [a.kind]: a },
          history: [a, ...st.history].slice(0, 50),
        })),
    }),
    {
      name: "work.character",
      partialize: (st) => ({ approvals: st.approvals, history: st.history }),
    },
  ),
);
