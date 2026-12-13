// 인스펙터 전환 로직 — 순수 함수 전용 ('선택 기반 인스펙터 껍데기' 카드).
//
// 선택(target)이 바뀌면 인스펙터 내용이 통째로 바뀐다(설계 §3 — 고정 섹션 없음).
// 이 파일은 '어떤 선택이 어떤 패널이 되는가'와 필요 동작 목록 체크 토글이라는
// 전환 계약만 계산한다. DOM 을 만지지 않는다 — 실제 렌더 전환은
// Inspector.test.tsx 가 renderToStaticMarkup 으로 증명하고, 화면 흐름은
// 오케스트레이터 캡처가 본다(studioLogic 과 같은 분업).

import {
  CLIP_IDS,
  type AssetKindId,
  type Character,
  type ClipId,
  type ClipSlotId,
} from "../state/projectStore";
import type { InspectorTarget, SheetCell } from "../state/inspectorStore";

/// 인스펙터가 그릴 패널 — target 을 사람이 보는 내용 종류로 풀어 쓴 것.
export type InspectorPanel =
  /// 캐릭터가 없다 — 추가를 안내한다(어떤 대상이든 이긴다).
  | { panel: "empty" }
  /// 캐릭터·설정(v1) 노드 — 정의 조작.
  | { panel: "definition" }
  /// 동작 칸 — 그 칸의 생성·내보내기.
  | { panel: "clip"; clipId: ClipSlotId }
  /// 설정 시트 칸 — 기준 자세·방향 뷰 한 칸의 조작 ('뷰포트 = 설정 시트' 카드).
  | { panel: "sheetCell"; cell: SheetCell }
  /// 종류 노드 — 자리만(이식은 나중 — 기존 종류 화면 안내).
  | { panel: "kinds"; assetKind: AssetKindId };

/// 선택 → 패널. 규칙:
/// - 캐릭터가 없으면 정의·동작·시트 칸 대상은 모두 '비었다' 안내가 이긴다(내용을
///   그릴 대상 자체가 없다). 종류 대상만 캐릭터와 무관하다.
/// - 동작 대상의 칸 id 는 projectStore.selectedClipId(진실 하나 — 이중 선택 금지).
/// - 시트 칸 대상은 cell 그대로 — SheetView 의 칸 클릭이 이 대상을 남긴다.
export function inspectorPanelFor(
  target: InspectorTarget,
  character: Character | null,
  selectedClipId: ClipSlotId,
): InspectorPanel {
  if (target.kind === "kinds") return { panel: "kinds", assetKind: target.assetKind };
  if (character === null) return { panel: "empty" };
  if (target.kind === "definition") return { panel: "definition" };
  if (target.kind === "sheetCell") return { panel: "sheetCell", cell: target.cell };
  return { panel: "clip", clipId: selectedClipId };
}

/// 필요 동작 목록 체크 토글 — 이미 있으면 빼고, 없으면 넣는다. 결과 순서는
/// CLIP_IDS(카탈로그 순)로 정규화한다(projectStore.applySetRequiredClips 계약과 같음).
export function toggleRequiredClip(clips: readonly ClipId[], id: ClipId): ClipId[] {
  const has = clips.includes(id);
  const next = has ? clips.filter((c) => c !== id) : [...clips, id];
  const wanted = new Set(next);
  return CLIP_IDS.filter((c) => wanted.has(c));
}
