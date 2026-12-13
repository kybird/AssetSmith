// 착상·시트 흐름 로직 — 순수 함수 전용 ('착상·시트 흐름' 카드, 설계 §1 ①②).
//
// 착상(설명·참고 그림·고르는 항목·이름) → 후보 비교 → 기준 자세 확정 → 방향 뷰
// 생성까지의 상태 전이·게이트만 계산한다. 생성 invoke(t3·t4)은 결합 컨테이너가
// 소유 — 이 파일은 템플릿·파라미터를 모르고, 이미 있는 전이 함수(applyApprove —
// 정의 슬롯 기록)를 흐름 어휘로 포장한다:
//   기준 자세 확정 = 정의 basePosePath 기록
//   방향 시트 승인 = 뷰 4칸에 시트 경로 채움(1번 카드 승격 규약 그대로)
// DOM 을 만지지 않는다 — 렌더는 Inspector.test.tsx, 실압(AC #1·#2)은 오케스트레이터.

import { applyApprove, DEFAULT_CLIP_FPS, DEFAULT_LOOP, type Character, type ViewName } from "../state/projectStore";
import { DIRECTIONS_SHEET } from "../state/projectStore";
import type { SheetCell } from "../state/inspectorStore";

/// 시트 칸 → 만들기 슬롯 주소 — 칸의 조작은 결합 컨테이너의 기존 만들기 흐름을
/// 그 슬롯으로 재사용한다(같은 invoke·같은 후보 띠·같은 승인 경로).
/// 기준 자세 칸 = 기본(base) 슬롯, 방향 뷰 칸 = 방향(directions) 슬롯 — 네 뷰 칸은
/// 모두 같은 방향 시트로 채워진다(과도기 규약).
export function sheetCellSlot(cell: SheetCell): "base" | "directions" {
  return cell === "basePose" ? "base" : "directions";
}

/// 방향 뷰 생성 게이트 — 기준 자세가 확정돼야 방향 시트를 만든다(설계 §1 ②:
/// "고른 후보를 기준으로 방향 뷰 생성"). 뒷단 t4 는 마스터 스틸 한 장을 받는
/// 구조라 프론트도 같은 조건으로 막는다(canRunSteps 와 같은 역할, 시트 어휘).
export function directionsReady(basePosePath: string | null): {
  ok: boolean;
  reason: string;
} {
  if ((basePosePath ?? "").trim() === "") {
    return { ok: false, reason: "먼저 기준 자세를 확정한다 — 방향 뷰는 그 한 장을 기준으로 만든다." };
  }
  return { ok: true, reason: "" };
}

/// 기준 자세 확정 전이 — 착상 후보 중 고른 한 장을 정의의 기준 자세로 기록한다.
/// 정의 슬롯은 가드가 없다(카드 '캐릭터 데이터 재정의'): 확정→확정 교체가 바로
/// 된다 — 원본 승인본 파일은 작업 폴더에 남는다(정의의 경로만 바뀐다).
export function confirmBasePoseTransition(character: Character, approvedPath: string): Character {
  return applyApprove(character, "base", approvedPath, null, DEFAULT_CLIP_FPS, DEFAULT_LOOP);
}

/// 방향 시트 승인 전이 — 시트 한 장을 뷰 4칸에 채운다(1번 카드 승격 규약 그대로:
/// 시트 경로를 네 칸에 임시 기록, 칸별 크롭은 SheetView 가 자른다).
export function confirmDirectionsTransition(character: Character, approvedPath: string): Character {
  return applyApprove(character, "directions", approvedPath, DIRECTIONS_SHEET, DEFAULT_CLIP_FPS, DEFAULT_LOOP);
}

/// 뷰 칸이 방향 시트 승인으로 채워졌는지 — 흐름 시험이 쓰는 판정(칸 배치 확인).
export function viewFilled(character: Character, view: ViewName): boolean {
  return character.definition.views.find((v) => v.view === view)?.imagePath != null;
}
