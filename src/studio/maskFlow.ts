// 마스크 자국 유지 전이 — 순수 함수 전용 ('눈자리 마스크' 카드).
//
// Case 96 결함: 확정('이 부분으로 확정')과 동시에 자국이 사라졌다 — 칠한 자국은
// 확정 뒤에도 뷰포트에 남아야 한다(AC #1). 이 파일은 '어떤 이벤트가 자국을
// 지우고(버리기), 어떤 이벤트가 유지하는가'의 계약만 계산한다. 컨테이너가 이
// 판정을 따라 maskResult/maskForPath 상태를 다룬다.
//
// 유지/소거 계약(설계 §3 — 칠한 자국이 확정 뒤에도 남고, 확정·후보·승인도 그 자리):
//   유지 — 마스크 확정(MaskTool close→onApply), 부분 재생성 후보 도착·선택·버리기,
//          재생성 후보 승인(승인 뒤에도 자국은 남는다 — 그 자국으로 또 다시 그릴 수
//          있다), 같은 캐릭터 안의 칸 왕복(동작 칸·정의 패널 왕복).
//   소거 — 캐릭터 선택이 바뀌면(다른 캐릭터의 기준 자세 위에 둘 수 없다),
//          전체 지우기, 마스크를 비우고 닫기(MaskTool close 의 onApply(null)).
// 칸이 바뀌어도 자국 상태가 살아 있으면 표시가 어긋나지 않는다 — maskVisible 이
// 현재 보는 승인본이 자국을 칠했던 바로 그 그림일 때만 오버레이를 얹는다.
// 승인본 경로가 바뀌면(maskForPath ≠ 현재 기준 자세) maskIsFresh 가 재생성을
// 막는다 — 표시 자체는 승인본이 바뀌면 maskVisible 이 내려서 사진·자국 착시가 없다.

import type { MaskResult } from "./mask";

/// 마스크 상태 묶음 — 컨테이너가 쓰는 두 상태(maskResult·maskForPath)의 쌍.
export type MaskState = { result: MaskResult | null; forPath: string | null };

export const EMPTY_MASK: MaskState = { result: null, forPath: null };

/// 마스크 확정(MaskTool onApply) — 자국을 올리고, 기준(승인본 경로)을 찍는다.
/// 닫기에서 비운 결과(null)면 자국을 지운다(전체 지우기·빈 채 닫기).
export function maskApplied(result: MaskResult | null, approvedPath: string | null): MaskState {
  if (result === null || approvedPath === null) return EMPTY_MASK;
  return { result, forPath: approvedPath };
}

/// 선택 변경 — 캐릭터가 바뀌면 자국을 치운다(다른 캐릭터의 그림 위에 둘 수 없다).
/// 같은 캐릭터의 칸 왕복(동작 칸·정의 패널)은 유지한다 — 왕복마다 자국이 사라지면
/// 이 카드의 결함을 다시 만든다. 표시는 maskVisible 이 그림 경로로 걸러 준다.
export function maskOnSelectionChange(
  state: MaskState,
  characterId: string | null,
  nextCharacterId: string | null,
): MaskState {
  if (characterId === nextCharacterId) return state;
  return EMPTY_MASK;
}

/// 재생성 후보 승인(approveRegen) — **자국은 유지한다**(AC #1: 확정 뒤에도 남는다).
/// 승인본 경로가 바뀌므로 기준(maskForPath)만 새 경로로 갱신한다 — 신선도 판정이
/// 새 승인본을 기준으로 자국을 다시 쓰게 한다(오래된 자국 표시는 남기지 않는다).
export function maskAfterApprove(state: MaskState, newApprovedPath: string | null): MaskState {
  if (state.result === null) return state; // 자국이 없으면 갱신할 것도 없다
  if (newApprovedPath === null) return state;
  return { result: state.result, forPath: newApprovedPath };
}

/// 자국 표시 판정 — 뷰포트 오버레이가 그릴 조건. 마스크가 있고, 현재 보는 승인본이
/// 자국을 칠했던 바로 그 그림일 때만 얹는다(다른 그림에 자국을 얹으면 크롭 착시).
export function maskVisible(state: MaskState, currentApprovedPath: string | null): boolean {
  return state.result !== null && state.forPath !== null && state.forPath === currentApprovedPath;
}
