// 스튜디오 결합 로직 — 순수 함수 전용 (결합 카드).
//
// 트리 상태 표시·승인 전이(다음 동작 자동 채움)·Unity 내보내기 자르기 계획·
// 규격 요약을 여기서 계산한다. DOM 을 만지지 않는다(vitest node 환경에서
// 전부 단언한다) — 실제 invoke·canvas 는 CharacterStudio.tsx (컨테이너)가 한다.
//
// 승인 전이는 지시서 계약: 승인 = applyApprove → nextClipFor 로 다음 동작과
// 기준 한 장(referencePath)을 얻는다. 두 순수 함수의 합성을 approvalTransition
// 로 묶어 vitest 로 단언한다(카드 AC#2).

import {
  applyApprove,
  clipLabel,
  clipSlot,
  emptyClip,
  isApprovedFileMissing,
  nextClipFor,
  READY_CLIP_ORDER,
  type Character,
  type Clip,
  type ClipId,
  type ClipSlotId,
} from "../state/projectStore";
import type { SavedImageEntry } from "../wire";
import {
  initialPlayback,
  setFps,
  setLoop,
  type Playback,
  type SheetSpec,
} from "./playback";

// --- 트리 칸 목록 — 필요 동작 목록이 정한다 ('확정·동작·내보내기' 카드) -----------

/** 트리에 동작 칸을 그릴지 — 체크한 동작만 칸이 생긴다(설계 §1 ④, 고정 8칸 폐지).
 *  기본·방향은 시트의 칸(정의 슬롯)이므로 목록과 무관하게 항상 나온다. */
export function treeShowsClip(
  id: ClipSlotId,
  requiredClips: readonly ClipId[],
): boolean {
  if (id === "base" || id === "directions") return true;
  return requiredClips.includes(id);
}

// --- 트리 상태 표시 ---------------------------------------------------------

/** 트리 동작 상태 — 없음·만듦(반쯤 찬 원)·승인 ✓·파일 없음 (설계 §4.1). */
export type TreeStatus = "none" | "generated" | "approved" | "missing";

/** 동작 칸의 트리 상태 — 승인인데 파일이 없으면 '파일 없음'이 이긴다.
 *  fileExists 는 결합 컨테이너가 image_preview 성공·실패로 채운 캐시다. */
export function treeClipStatus(
  clip: Pick<Clip, "status" | "approvedPath">,
  fileExists: (path: string) => boolean,
): TreeStatus {
  if (isApprovedFileMissing(clip, fileExists)) return "missing";
  if (clip.status === "approved") return "approved";
  if (clip.status === "generated") return "generated";
  return "none";
}

/** 상태 사람 말 — 행 title 툴팁과 트리 표시에 쓴다. */
export const TREE_STATUS_LABEL: Record<TreeStatus, string> = {
  none: "없음",
  generated: "만듦",
  approved: "승인",
  missing: "파일 없음",
};

/** 캐릭터 줄에 찍는 승인 수 — "승인 2/3". (정의/파생 분리 카드) 기준 자세·방향은
 *  정의(clipSlot 보기)에서, 나머지는 동작 칸에서 센다. */
export function approvedCount(character: Character): number {
  let n = 0;
  for (const id of READY_CLIP_ORDER) {
    if (clipSlot(character, id)?.status === "approved") n++;
  }
  return n;
}

/** 승인한 동작 수 분모 — 실제 만들 수 있는 동작(기본·방향·걷기)은 3. */
export const READY_COUNT = 3;

// --- 승인 전이 (AC#2) -------------------------------------------------------

/** 승인 전이 — applyApprove(승인 기록) + nextClipFor(다음 동작·기준 한 장).
 *  재생 상태(fps·loop)를 인자로 받지 않는다(정정 3건) — 승인 기록 속도·반복은
 *  **동작 칸의 값**이고, 뷰포트 재생 상태는 미리보기 전용이라 여기에 들어오는
 *  길이 구조적으로 없다. next 가 null 이면 준비된 동작을 모두 승인한 것이다.
 *  '준비 중' 동작·전이 가드에 걸리면 character 가 그대로 돌아온다(projectStore
 *  계약 — 단, 정의 슬롯(base·directions)은 가드가 없다: 승인이 곧 정의 기록).
 *  (과도기) clipId 는 8-칸 주소(ClipSlotId) — base·directions 읽기는 clipSlot. */
export function approvalTransition(
  character: Character,
  clipId: ClipSlotId,
  approvedPath: string,
  sheet: SheetSpec | null,
): { character: Character; next: { clipId: ClipSlotId; referencePath: string | null } | null } {
  const clip = clipSlot(character, clipId) ?? emptyClip();
  const updated = applyApprove(
    character,
    clipId,
    approvedPath,
    sheet,
    clip.fps,
    clip.loop,
  );
  return { character: updated, next: nextClipFor(updated) };
}

/** 승인 직후의 기준 한장 채움 문구 — 콘솔·안내가 쓴다. 동작 이름은 사람 말로. */
export function referenceFillMessage(next: { clipId: ClipSlotId; referencePath: string | null }): string {
  const label = clipLabel(next.clipId);
  if (next.referencePath) return `다음 동작(${label})의 기준 한 장을 채웠다`;
  return `다음 동작(${label})을 골랐다 — 기준 한 장은 아직 없다`;
}

// --- 만들기 ↔ 방법 연결 ------------------------------------------------------

/** 빈 프롬프트 판정 (정정 2건) — trim 뒤 비었으면 생성을 막는다. 새 캐릭터의
 *  프롬프트는 빈 문자열이고 인스펙터 회색 글은 예시일 뿐이라, 빈 프롬프트로
 *  그리면 엉뚱한 그림이 나온다(ComfyUI 기록: 긍정 프롬프트가 빈 문자열).
 *  기본·방향·걷기 세 동작 모두 이 판정 하나를 쓴다(캐릭터 프롬프트는 공유). */
export function promptReady(prompt: string): boolean {
  return prompt.trim() !== "";
}

/** 빈 프롬프트일 때 [생성] 아래의 한 줄 안내. */
export const PROMPT_REQUIRED_MESSAGE = "먼저 이 캐릭터를 묘사하는 프롬프트를 쓴다";

/** 기본 한 장(①)의 기본 해상도 — 기존 캐릭터 화면 계약(832×1216)을 이어받는다.
 *  출처: 지워진 src/screens/Character.tsx CHARACTER_STEPS[0].dims, 방법 카탈로그
 *  character-still.defaultDims 와 같다. */
export const BASE_DIMS = { width: 832, height: 1216 };

/** 동작 → 방법 카탈로그 id — 기본·방향·걷기는 방법이 하나씩 대응한다. */
export const CLIP_METHOD: Record<"base" | "directions" | "walk", string> = {
  base: "character-still",
  directions: "character-directions",
  walk: "character-walk",
};

/** 방법 카탈로그 id → 동작 — 좌측 '방법' 탭 카드·인스펙터 방법 드롭다운이 이
 *  선택을 공유한다(같은 상태, 두 보기). (과도기) 값은 8-칸 주소다. */
export const METHOD_CLIP: Record<string, ClipSlotId> = {
  "character-still": "base",
  "character-directions": "directions",
  "character-walk": "walk",
};

/** 승인 저장 종류 — save_result kind 화이트리스트(src-tauri preview.rs:45-47).
 *  동작 id와 이름만 다른 같은 셋이다. '준비 중' 동작은 저장까지 가지 않는다. */
export function kindForClip(clipId: ClipSlotId): "character_master" | "character_directions" | "character_walk" {
  switch (clipId) {
    case "base":
      return "character_master";
    case "directions":
      return "character_directions";
    default:
      return "character_walk";
  }
}

// --- 다시 그리기 (부분 재생성 — 설계 §13.2, 마일스톤 '다시 그리기') -----------

/** 부분 프롬프트 합성 — 빈 칸이면 캐릭터 프롬프트를 유지하고, 쓰면 전신 묘사에
 *  부위 문구를 얹는다(실증에서 잘 맞던 방식: docs/reference/research/
 *  2026-12-12-partial-regen-trial.md §3). 캐릭터 프롬프트가 비면 부분 문구만. */
export function regenPrompt(characterPrompt: string, partPrompt: string): string {
  const base = characterPrompt.trim();
  const part = partPrompt.trim();
  if (part === "") return base;
  if (base === "") return part;
  return `${base}, ${part}`;
}

/** '바꾸는 정도' 3단 — 실증 3단 그대로(살짝 0.5·많이 0.75·완전히 1.0). */
export type RegenStrength = "slight" | "much" | "full";

export const REGEN_STRENGTHS: { id: RegenStrength; label: string; denoise: 0.5 | 0.75 | 1.0 }[] = [
  { id: "slight", label: "살짝", denoise: 0.5 },
  { id: "much", label: "많이", denoise: 0.75 },
  { id: "full", label: "완전히", denoise: 1.0 },
];

/** 단 id → KSampler denoise — 뒤 단 명령(partial_regen)이 받는 3단 값. */
export function regenDenoise(id: RegenStrength): 0.5 | 0.75 | 1.0 {
  return REGEN_STRENGTHS.find((s) => s.id === id)?.denoise ?? 1.0;
}

/** 마스크 신선도 — 마스크를 올릴 때의 승인본 경로와 지금 승인본 경로가 같을 때만
 *  신선하다(Case 55: 늘 승인본 원본 + 마스크에서 시작). 승인본이 바뀌면 마스크를
 *  다시 고르게 안내한다. */
export function maskIsFresh(
  maskForPath: string | null | undefined,
  currentApprovedPath: string | null | undefined,
): boolean {
  if (!maskForPath || !currentApprovedPath) return false;
  return maskForPath === currentApprovedPath;
}

// --- 재생 초기 상태 ----------------------------------------------------------

/** 동작 칸의 재생 시작 상태 — 승인본에 기록한 속도·반복을 되살린다(설계 §5
 *  Clip.fps·loop). 없음이면 기본 8fps 반복. 행은 0(앞)부터. */
export function initialPlaybackFor(clip: Pick<Clip, "fps" | "loop">): Playback {
  return setLoop(setFps(initialPlayback(0), clip.fps), clip.loop);
}

// --- Unity 내보내기 계획 ------------------------------------------------------

/** 방향 행의 상태 이름 — 시트 행 순서 앞·왼·오른·뒤(t5.rs:61-64·t4.rs:39-40)를
 *  Unity 상태 이름으로 옮긴 것. meta 파일의 state 키가 된다. */
export const DIRECTION_STATE_NAMES = ["front", "left", "right", "back"] as const;

export type ExportCell = { sx: number; sy: number; state: string; frame: number };

/** 시트 자르기 계획 — 행 우선(왼→오른, 위→아래)으로 칸 목록을 만들고 상태별
 *  프레임 번호 묶음을 함께 돌려준다. null 규격(기본 한 장)은 내보내지 않는다.
 *  걷기 {rows:4, cols:4} → 4상태×4프레임, 방향 {rows:4, cols:1} → 4상태×1프레임. */
export function exportPlan(spec: SheetSpec): { cells: ExportCell[]; states: string[]; instances: number[][] } {
  if (!spec) return { cells: [], states: [], instances: [] };
  const cells: ExportCell[] = [];
  const instances: number[][] = [];
  const states: string[] = [];
  for (let r = 0; r < spec.rows; r++) {
    const state = DIRECTION_STATE_NAMES[r] ?? `row${r}`;
    states.push(state);
    const idxs: number[] = [];
    for (let c = 0; c < spec.cols; c++) {
      idxs.push(cells.length);
      cells.push({ sx: c * spec.cell, sy: r * spec.cell, state, frame: c });
    }
    instances.push(idxs);
  }
  return { cells, states, instances };
}

/** 시트 전체 크기 — 걷기 128×128, 방향 32×128. null 규격은 null. */
export function sheetSize(spec: SheetSpec): { width: number; height: number } | null {
  if (!spec) return null;
  return { width: spec.cols * spec.cell, height: spec.rows * spec.cell };
}

/** 내보내기 셀 크기 목록 — 1024 HD 원본의 정수 축소 전 구간(카드 '내보내기
 *  축소 규격': 32·64·128·256 — 1024/셀이 32·16·8·4로 전 구간 정수). 기본 32은
 *  기존 계약(PPU 32·durations 회귀 없음)과 동일하다. */
export const EXPORT_CELL_SIZES = [32, 64, 128, 256] as const;

/** 지금 규격에서 정수로 나눠 떨어지는 내보내기 셀 크기 — 임의 리사이즈는
 *  존재하지 않는다(조사 결론 '정수 축소·팔레트'). 1024 HD 원본은 32·64·128·256
 *  전 구간 정수 — 카드 목록 그대로다. 목록 어느 값으로도 나눠 떨어지지 않는
 *  규격(16 등 픽셀 트랙)은 자기 크기 하나(축소 없음)로 빠진다 — 기존 계약 유지.
 *  null 규격(기본 한 장)은 빈 목록(내보내지 않는다). */
export function validExportCellSizes(spec: SheetSpec | null): number[] {
  if (!spec || spec.cell <= 0) return [];
  const opts = EXPORT_CELL_SIZES.filter((size) => size <= spec.cell && spec.cell % size === 0);
  return opts.length > 0 ? [...opts] : [spec.cell];
}

/** 내보내기 셀 크기 기본값 — 32(기존 계약). 32가 안 되는 규격(16 등)은 자기
 *  크기가 기본(축소 없음). */
export function defaultExportCell(spec: SheetSpec | null): number {
  const opts = validExportCellSizes(spec);
  return opts.includes(32) ? 32 : (opts[0] ?? 0);
}

/** 규격 요약 — 사람 말 줄들. fps 는 실제 적용되는 값을 보인다(속이지 않는다):
 *  내보내기 명령(export_scaled_deliverable)은 fps 를 받으므로 동작의 fps 가
 *  그대로 meta·manifest에 기록된다. PPU 는 내보내기 셀 크기와 같고(축소
 *  선택이 있으면 그 크기) 피벗은 시트 좌하단(unity_meta 계약). 방향 묶음은
 *  "상태"가 아니라 사람 말로 세는다
 *  (용어 정리 카드: '프레임 1개 × 상태 4개' → '방향 4장(앞·왼·오른·뒤)'). */
export function exportSummary(spec: SheetSpec, fps: number, exportCell?: number): string[] {
  if (!spec) return ["기본 한 장은 시트가 아니어서 Unity 클립으로 내보내지 않는다."];
  const size = sheetSize(spec);
  const directions = `방향 ${spec.rows}장(앞·왼·오른·뒤)`;
  const layout =
    spec.cols > 1 ? `${directions} × 걷기 ${spec.cols}장` : directions;
  const target = exportCell ?? spec.cell;
  if (target !== spec.cell) {
    return [
      `셀 ${spec.cell}×${spec.cell} · ${layout} (전체 ${size?.width}×${size?.height})`,
      `내보내기 축소 ${spec.cell}→${target} · PPU ${target} · 피벗 좌하단`,
      `재생 속도 fps ${fps} — 이 값이 meta·manifest에 기록된다`,
    ];
  }
  return [
    `셀 ${spec.cell}×${spec.cell} · ${layout} (전체 ${size?.width}×${size?.height})`,
    `PPU ${spec.cell} · 피벗 좌하단`,
    `재생 속도 fps ${fps} — 이 값이 meta·manifest에 기록된다`,
  ];
}

// --- 만드는 중 단계 글 (t4-progress — 용어 정리 카드 19:21 보강) ----------------

/** t4 방향 사람 말 — 진행 이벤트의 direction(front|left|right|back)을 화면 말로.
 *  순서는 뒤단 기본 컷 순서(t4.rs DIRECTIONS_ALL)와 같다 — "n/4"의 n 을 여기서
 *  얻는다. */
const T4_DIRECTION_ORDER = ["front", "left", "right", "back"] as const;
const T4_DIRECTION_HUMAN: Record<string, string> = {
  front: "앞면",
  left: "왼쪽",
  right: "오른쪽",
  back: "뒷면",
};

/** t4 진행 단계(phase) 사람 말 — generating·processing·palette·assembling·done. */
function t4PhaseHuman(phase: string): string {
  switch (phase) {
    case "generating":
      return "그리는 중";
    case "processing":
      return "다듬는 중";
    case "palette":
      return "색을 맞추는 중";
    case "assembling":
      return "한 장으로 모으는 중";
    case "done":
      return "완료";
    default:
      return "진행 중";
  }
}

/** t4-progress 이벤트 → 뷰포트 단계 글. 뒤단 값(스테이지 번호·영문 방향)을 그대로
 *  보여 주지 않는다(용어 규칙 §9): 스테이지1 은 기준(앵커) 한 장, 스테이지2 는
 *  방향별 컷 — "앞면 1/4 — 그리는 중". 방향이 없는 뒷단(팔레트·조립)은 일만 보인다. */
export function t4ProgressText(p: { stage: number; direction: string; phase: string }): string {
  const phase = t4PhaseHuman(p.phase);
  if (p.stage === 1) return "기준 한 장 그리는 중…";
  const dirHuman = T4_DIRECTION_HUMAN[p.direction];
  if (!dirHuman) return `${phase}…`;
  const idx = T4_DIRECTION_ORDER.indexOf(p.direction as (typeof T4_DIRECTION_ORDER)[number]) + 1;
  const n = idx > 0 ? idx : 1;
  return `${dirHuman} ${n}/4 — ${phase}`;
}

// --- 걷기 HD 단계 글 (walk-hd-progress — 카드 '걷기 프레임 고해상도') --------

/** walk-hd-progress 이벤트 모양 — 백엔드 walk_generate_hd_sheet가 흘려 보낸다. */
export type WalkHdProgress = { stage: string; detail: string; phase: string };

/** 걷기 HD 단계(phase) 사람 말 — matting·extracting·generating·gait·sheet. */
function walkHdPhaseHuman(phase: string): string {
  switch (phase) {
    case "matting":
      return "배경 정리 중";
    case "extracting":
      return "뼈대 찾는 중";
    case "upscaling":
      return "키우는 중";
    case "generating":
      return "그리는 중";
    case "gait":
      return "걸음 검사 중";
    case "sheet":
      return "한 장으로 모으는 중";
    case "done":
      return "완료";
    default:
      return "진행 중";
  }
}

/** walk-hd-progress 이벤트 → 뷰포트 단계 글. detail은 "left#5" 꼴 — # 뒤는
 *  16프레임 중 몇 번째 칸(0부터)이다. 뒷단 값(stage·영문)을 그대로 보여 주지
 *  않는다(용어 규칙 §9): "프레임 6/16 — 그리는 중". */
export function walkHdProgressText(p: WalkHdProgress): string {
  const phase = walkHdPhaseHuman(p.phase);
  const hash = p.detail.lastIndexOf("#");
  if (hash < 0 || p.stage === "source") {
    // 소스 생산(t5 폴백)·단계 전체 안내 — 칸 번호가 없는 자리.
    switch (p.stage) {
      case "source":
        return `걷기 원본(4walk 폴백) 만드는 중 — ${phase}`;
      case "skeleton":
        return `뼈대 추출 — ${phase}`;
      case "generate":
        return `프레임 생성 — ${phase}`;
      default:
        return `${phase}…`;
    }
  }
  const n = Number(p.detail.slice(hash + 1));
  const frame = Number.isInteger(n) && n >= 0 ? n + 1 : 1;
  if (p.stage === "skeleton") return `걷기 원본 뼈대 추출 ${frame}/16 — ${phase}`;
  if (p.stage === "generate") return `프레임 ${frame}/16 — ${phase}`;
  return `${phase}…`;
}

// --- 내보내기 목록·콘솔 표시 ---------------------------------------------------

/** 바이트 사람 말 — 내보낸 파일 목록(경로·크기·시각)의 크기 칸. */
export function humanBytes(n: number): string {
  if (!Number.isFinite(n) || n < 0) return "?";
  if (n < 1024) return `${n} B`;
  if (n < 1024 * 1024) return `${(n / 1024).toFixed(1)} KB`;
  return `${(n / (1024 * 1024)).toFixed(1)} MB`;
}

/** base64 문자열 → 디코딩 바이트 수 — 표준 패딩 기준 계산(디스크 재読음 없음). */
export function base64Bytes(b64: string): number {
  const trimmed = b64.trimEnd();
  if (trimmed.length === 0) return 0;
  const pad = trimmed.endsWith("==") ? 2 : trimmed.endsWith("=") ? 1 : 0;
  return Math.max(0, Math.floor((trimmed.length * 3) / 4) - pad);
}

/** 콘솔 시각 칸 — "오후 6:12:03" 같은 사람 말 짧은 시각. */
export function formatClock(at: number): string {
  const d = new Date(at);
  const p = (v: number) => String(v).padStart(2, "0");
  return `${p(d.getHours())}:${p(d.getMinutes())}:${p(d.getSeconds())}`;
}

/** 첫 줄만 — 실패 로그의 첫 줄 설명(자세히는 원문). */
export function firstLine(text: string): string {
  const t = String(text);
  const i = t.indexOf("\n");
  return (i >= 0 ? t.slice(0, i) : t).trim();
}

/** 내보내기 성공 한 줄 — 내보내기 단추 옆에 바로 보이는 글(콘솔과 같은 내용). */
export function exportSavedNote(dir: string, files: number, bytes: number): string {
  return `납품 3종 저장: ${dir} (파일 ${files}개 · ${humanBytes(bytes)})`;
}

/** 내보내기 실패 한 줄 — 오류의 첫 줄만(원문은 콘솔 [자세히]). 콘솔에만 남기면
 *  단추를 눌러도 아무 일도 없어 보인다(실앱 확인 — 상대 경로 거절이 콘솔에만 있었다). */
export function exportFailedNote(err: unknown): string {
  // Error 객체를 문자열로 바꾸면 앞에 "Error: "가 붙는다 — 사람 말에는 필요 없다.
  const line = firstLine(String(err)).replace(/^Error:\s*/, "");
  return `내보내기 실패: ${line}`;
}

// --- 판정 사람 말 (용어 규칙 — 영문 상태는 [자세히] 안에만) --------------------

/** 걷기 종합 판정 — pass→사용 가능, best-effort/experimental→참고용.
 *  출처: 지워진 src/screens/Character.tsx humanOverall(§9 매핑). */
export function verdictHuman(overall: string): string {
  if (overall === "pass") return "사용 가능";
  if (overall === "best-effort") return "참고용";
  return "참고용 (새 방식)";
}

/** Unity 납품 판정(G7) — pass→사용 가능, best-effort/warn→참고용, mismatch→불일치. */
export function g7VerdictHuman(verdict: string | null | undefined): string {
  if (verdict === "pass") return "사용 가능";
  if (verdict === "mismatch") return "불일치";
  if (verdict === null || verdict === undefined || verdict === "") return "기록 없음";
  return "참고용";
}

/** 게이트 판정 사람 말 — 게이트 스위트(export_scaled_deliverable G1~G7)의
 *  GateVerdict 직렬화(단일 변형 "Pass"/"Warn"/"Fail", 구조체 변형 {"Named":{…}})
 *  를 화면 말로. Named는 결함이 아니라 '판별 불가' 기록(named, not judged). */
export function gateVerdictText(verdict: unknown): string {
  if (verdict === "Pass") return "통과";
  if (verdict === "Warn") return "참고";
  if (verdict === "Fail") return "미달";
  return "판별 불가";
}

// --- 시드 실험 ('한 장 생성 — 시드 실험 인터페이스' 카드) -----------------------
// 이미지 생성은 반복(복불복)이 본질 — 앱의 역할은 반복을 싸게 만드는 것이다.
// 후보마다 실제 시드를 보이고, 시드를 고정해 설명문 한 변수만 바꿔 실험하게 한다.
// invoke 계약(comfy_generate params.seed 옵션·partial_regen seed 옵션)은 불변 —
// 프론트가 "넘길까/안 넘길까"만 정한다(안 넘기면 뒷단이 후보마다 무작위).

/** 폼 시드 입력 파싱 — 자연수(0 포준)만 인정, 그 밖은 없음(null = 무작위). */
export function parseSeedInput(text: string): number | null {
  const t = text.trim();
  if (t === "") return null;
  const n = Number(t);
  if (!Number.isSafeInteger(n) || n < 0) return null;
  return n;
}

/** 이번 생성에 실제로 넘길 시드 — **고정(locked)일 때만** 폼 값을 쓴다.
 *  풀려 있으면 무조건 null(안 넘김 = 뒷단이 후보마다 무작위) — 시드 고정 체크가
 *  곧 복불복↔재현 실험의 스위치다(카드 AC #2). */
export function effectiveSeed(text: string, locked: boolean): number | null {
  if (!locked) return null;
  return parseSeedInput(text);
}

/** 후보 썸네일 시드 배지 문언 — 시드를 모르는 후보(시트 배치 등)는 배지가 없다. */
export function seedBadge(seed: number | null | undefined): string | null {
  if (seed === null || seed === undefined) return null;
  return `seed ${seed}`;
}

/** '이 시드로 다시' — 선택 후보의 시드를 폼에 대입하는 값(고정까지 켠다).
 *  시드를 모르는 후보면 null(단추를 내지 않는다). */
export function seedReuseForm(
  selectedSeed: number | null | undefined,
): { seedText: string; locked: true } | null {
  if (selectedSeed === null || selectedSeed === undefined) return null;
  return { seedText: String(selectedSeed), locked: true };
}

// --- 변형 2단계 + 무의미 배치 경고 ('변형 2단계' 카드, 설계 §2.3·§2.5) ----------
// 이미지 생성은 반복이 본질 — 변형은 사람 말 두 갈래로 보인다(설계 §3):
//   미세 변형 = 시드 고정(설명문만 수정) / 새로 뽑기 = 무작위 배치(복불복).
// '시드 고정' 체크박스 문언은 기술 용어라 사람 말 2단계가 정직하다. effectiveSeed
// 계약(고정일 때만 폼 시드, 풀면 무작위)은 불변 — 이 모듈은 그 스위치의 어휘다.

/// 변형 모드 — 사람 말 2단계.
export type VariationMode =
  /// 같은 시드 — 설명문 한 변수만 바꿔 재현·비교한다(effectiveSeed 고정).
  | "fine"
  /// 무작위 배치 — 후보마다 다른 시드(복불복, 기본값).
  | "fresh";

/// 변형 모드 → 시드 고정 여부(effectiveSeed lockSeed 인자로 그대로 넘긴다).
/// 계약 불변: fine = locked, fresh = 무작위.
export function variationLocksSeed(mode: VariationMode): boolean {
  return mode === "fine";
}

/// 착상 폼 배치의 입력 지문 — '입력이 같다' 판정이 비교하는 필드(카드 지시서:
/// 설명문+네거티브+크기+참고 경로(+시드)). **참고 그림 내용까지 비교하지 않는다**
/// — 경로 문자열만 본다(내용 비교는 파일 읽기라 비용이고, 지시서가 금지했다).
export type BatchInputs = {
  description: string;
  negative: string;
  width: string;
  height: string;
  reference: string;
  seedText: string;
  locked: boolean;
};

/// 무의미 배치 경고 문언 — 정직 계약(Case 93): 같은 시드여도 GPU 비결정이라
/// 100% 동일은 아니다 — '거의 같은 그림' 수준이라고 말한다.
export const IDENTICAL_BATCH_WARNING =
  "같은 그림이 나올 배치다 — 설명문을 고치거나 '새로 뽑기'로 바꾼다. 같은 시드여도 GPU 비결정이라 거의 같은 그림이 나온다(100% 동일은 아니다).";

/// 무의미 배치 판정 — 차단이 아니라 **생성 단추 위 한 줄 경고**(설계 §2.5,
/// InvokeAI Identical results 패턴). 규칙:
/// - '새로 뽑기'(풀림)면 항상 null — 후보마다 다르니 배치가 무의미하지 않다.
/// - 고정이어도 폼 시드가 없으면(null = 무작위) null — 마찬가지로 매번 달라진다.
/// - 이전 배치가 없으면(세션 첫 생성) null — 비교 대상이 없다.
/// - 그 밖에는 입력 지문이 같으면 경고 문언, 하나라도 다르면 null(AC #3 — 입력이
///   바뀌면 경고가 사라진다). 문자열은 trim 후 비교한다(공백 차이는 변화가 아니다).
export function identicalBatchWarning(
  current: BatchInputs,
  last: BatchInputs | null,
): string | null {
  if (!current.locked) return null;
  if (parseSeedInput(current.seedText) === null) return null;
  if (last === null) return null;
  if (!last.locked) return null; // 이전 배치가 무작위였다면 '같은 배치'가 아니다
  const same = (a: string, b: string) => a.trim() === b.trim();
  const identical =
    same(current.description, last.description) &&
    same(current.negative, last.negative) &&
    same(current.width, last.width) &&
    same(current.height, last.height) &&
    same(current.reference, last.reference) &&
    same(current.seedText, last.seedText);
  return identical ? IDENTICAL_BATCH_WARNING : null;
}

// --- 후보 그리드 — 배치 단위 ('후보 그리드' 카드, 설계 §3) -----------------------
// 만들기 한 번 = 배치(시도) 1회: 후보 수 옵션(1·2·4·6·8)만큼 칸이 생기고, 완료
// 순서는 병렬로 섞일 수 있다 — **칸 식별은 후보 id 로**(시드·순서로 식별 금지).
// 자리표시 개수는 요청 수와 정확히 같다(뒷단 실패·held 도 칸으로 보인다).

/// 후보 수 옵션 — 배치 칸 수가 따라가는 값(AC #1).
export const BATCH_COUNTS = [1, 2, 4, 6, 8] as const;

export type BatchCount = (typeof BATCH_COUNTS)[number];

/// 후보 수 옵션 판정 — 목록 밖 값은 기본 1 로 되돌린다(loud reject 대신 안전 기본).
export function isBatchCount(value: number): value is BatchCount {
  return (BATCH_COUNTS as readonly number[]).includes(value);
}

// --- 보존함 화면 ('보존함 화면 — 하단 탭·크게 보기·참고 그림 대입' 카드) ---------
// 보존 정책(승인본만 파일) 이후 작업 폴더는 승인 이력이다. list_saved_images
// invoke(dc73fb3) 결과를 종류 필터로 걸러 그리드에 보여 준다(하단 탭).


/// 보존함 종류 칩 — save_result kind 와 1:1(폴더명). 순서는 화면 표기 순서.
export const VAULT_KINDS: { id: string; label: string }[] = [
  { id: "character_master", label: "기준 자세" },
  { id: "character_directions", label: "방향 시트" },
  { id: "character_walk", label: "걷기" },
  { id: "icon", label: "아이콘" },
  { id: "tileset", label: "타일" },
  { id: "texture", label: "텍스처" },
  { id: "vfx", label: "VFX" },
];

/// kind → 사람 말 라벨 — 모르는 kind(옛 데이터)는 원문 그대로.
export function vaultKindLabel(kind: string): string {
  return VAULT_KINDS.find((k) => k.id === kind)?.label ?? kind;
}

/// 종류 필터 — "all" 은 전부, 모르는 kind 는 빈 목록(해당 칩이 없으면 안 보인다).
export function filterVaultByKind(
  entries: SavedImageEntry[],
  kind: string,
): SavedImageEntry[] {
  if (kind === "all") return entries;
  return entries.filter((e) => e.kind === kind);
}
