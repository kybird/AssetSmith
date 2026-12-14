import { create } from "zustand";
import { persist } from "zustand/middleware";

// 프로젝트 데이터 — 캐릭터 정의(설정)·동작(파생) 상태와 저장·복원.
// 데이터 모델 — 'UI 창조적 파괴 설계' §2 (docs/plans/2026-12-13_ui-creative-destruction-design.md,
// 카드 '캐릭터 데이터 재정의 — 설정(정의)과 동작(파생) 분리'):
//   CharacterDefinition = 캐릭터 정의(설정) — 뿌리. 기준 자세 경로·뷰 목록·색 팔레트·
//     설명문·규격·필요 동작 목록·버전.
//   Clip = 동작(파생) — 정의가 아니다. 정의의 뷰 크롭+설명문을 참조해 파생된다.
// 옛 clips 의 base·directions 는 정의로 흡수됐다 — 새 타입의 clips 에는 그 키가 없다.
// 과도기: 화면(트리·인스펙터·생성 흐름)은 아직 8-칸 주소 체계(ClipSlotId)를 쓴다 —
// clipSlot() 이 base·directions 를 정의에서 파생한 읽기 보기로 풀어 준다. 주소 체계
// 교체는 다음 카드('선택 기반 인스펙터 껍데기') 몫이다.
// 저장 매체: zustand persist + localStorage 키 `studio.project` — 방식은
// workStore.ts·uiStore.ts 와 같다. vitest(node, localStorage 없음)는 이 파일의
// 순수 함수(serialize/parse·상태 전이·마이그레이션)로 계약을 검증한다.

/// 동작(파생) id — 정의에서 파생되는 동작 칸. base·directions 는 정의로 흡수됐다
/// (이 카드) — clips 의 키에서 뺐다.
export type ClipId =
  | "walk"
  | "death"
  | "sit"
  | "lie"
  | "sleep"
  | "skill";

/// 동작 칸 주소(과도기) — 화면이 아직 base·directions 를 칸으로 부르는 주소 체계.
/// base·directions 는 clips 가 아니라 정의 슬롯으로 간다(applyApprove·clipSlot).
/// 다음 카드가 선택 모델을 갈아낼 때 이 타입도 정리된다.
export type ClipSlotId = "base" | "directions" | ClipId;

export type ClipStatus = "none" | "generated" | "approved";

export type LoopMode = "loop" | "once" | "pingpong";

/// 시트 규격 — 재생 부품(playback)의 SheetSpec 과 구조가 같다(구조적으로 호환).
/// 그쪽을 import 하지 않는다 — 결합 카드에서 타입이 맞는지만 보면 된다.
export type SheetSpec = { rows: number; cols: number; cell: number };

export type Clip = {
  status: ClipStatus;
  /// 만듦(생성) 처리가 남긴 결과 파일 경로 — save_result 가 돌려준 것.
  generatedPath: string | null;
  /// 승인본 파일 경로 — 트리 ✓·재생·다음 동작의 기준 한 장으로 쓴다.
  approvedPath: string | null;
  /// 시트 규격 — 기본(base) 한 장은 시트가 아니므로 null.
  sheet: SheetSpec | null;
  fps: number;
  loop: LoopMode;
  /// 이 승인본을 만들 때의 설정 버전 — needsRemake 판정('확정·동작·내보내기'
  /// 카드): 정의 version 이 이 값과 달라지면 다시 만들어야 한다.
  madeForVersion?: number;
};

// ---------------------------------------------------------------------------
// 캐릭터 정의(설정) — 뿌리. 동작(clips)은 이 정의에서 파생된다 (설계 §2).
// ---------------------------------------------------------------------------

/// 뷰 이름 — 정의의 방향 뷰 칸. 뒷단 순서(t4.rs DIRECTIONS_ALL·studioLogic
/// DIRECTION_STATE_NAMES)와 같다: 앞·왼·오른·뒤.
export type ViewName = "front" | "left" | "right" | "back";

export const VIEW_ORDER: ViewName[] = ["front", "left", "right", "back"];

/// 정의의 방향 뷰 한 칸 — 그 방향의 그림 경로. 규격의 방향 수가 목록 길이를 정한다.
export type CharacterView = { view: ViewName; imagePath: string | null };

/// 캐릭터 규격 — 셀·방향 수·게임 크기 (설계 §2). 방향 수가 뷰 목록 길이를 정한다.
export type CharacterSpec = {
  /// 시트 셀 한 변(생성 해상도) — 기본 1024(t4.rs·walk_cnet.rs 계약).
  cell: number;
  /// 방향 수 — 4(앞·왼·오른·뒤). 좌우 뒤집기 2는 나중 값이다.
  directionCount: number;
  /// 게임 크기(미리보기·PPU 목표) — ③ 확정 단계에서 정한다. 미정이면 null.
  gameSize: number | null;
};

export const DEFAULT_CHARACTER_SPEC: CharacterSpec = {
  cell: 1024,
  directionCount: 4,
  gameSize: null,
};

/// 규격이 정하는 기본 뷰 슬롯 — imagePath 는 전부 비어 있다(생성 전).
export function defaultViews(spec: CharacterSpec): CharacterView[] {
  const n = Number.isInteger(spec.directionCount) && spec.directionCount > 0
    ? Math.min(spec.directionCount, VIEW_ORDER.length)
    : VIEW_ORDER.length;
  return VIEW_ORDER.slice(0, n).map((view) => ({ view, imagePath: null }));
}

/// 캐릭터 정의(설정) — 뿌리. 설정을 고치면 version 이 올라간다(v1 → v2, …).
export type CharacterDefinition = {
  /// 기준 자세 승인본 경로 — 옛 clips.base 의 승인본을 흡수했다.
  /// 다음 동작(방향·걷기)의 기준 한 장이기도 하다.
  basePosePath: string | null;
  /// 방향 뷰 목록 — 규격의 방향 수가 정한다(기본 앞·왼·오른·뒤).
  views: CharacterView[];
  /// 색 팔레트(확정 시 고정) — HEX 색 문자열 목록. 비었으면 아직 확정 전.
  palette: string[];
  /// 설명문(동결 문장) — 모든 생성에 붙는다. 옛 prompt 를 승격했다.
  description: string;
  /// 규격(셀·방향 수·게임 크기).
  spec: CharacterSpec;
  /// 필요 동작 목록 — ④ 동작 단계에서 여기 체크한 것만 칸을 만든다(설계 §1).
  requiredClips: ClipId[];
  /// 설정 버전 — 생성·승격 시 v1. 설정을 고치면 v2(확정 카드가 올린다).
  version: number;
};

export type Character = {
  id: string;
  name: string;
  /// 정의(설정) — 뿌리. 설명문·팔레트·규격·필요 동작 목록·버전.
  definition: CharacterDefinition;
  /// 동작(파생) — 정의가 아니다. base·directions 키는 없다(정의로 흡수 — 이 카드).
  clips: Record<ClipId, Clip>;
};

// ---------------------------------------------------------------------------
// 종류별 항목 — 아이콘·타일·텍스처·VFX 트리 목록 (종류 패널화 카드).
// 시트 파일은 save_result(kind: icon|tileset|texture|vfx — preview.rs
// RESULT_KINDS 화이트리스트)로 작업 폴더에 남고, 여기엔 경로만 기록한다.
// ---------------------------------------------------------------------------

/// 트리에 목록을 두는 종류 — 소재(Kenney)는 검색이라 목록이 없다.
export type AssetKindId = "icons" | "tiles" | "textures" | "vfx";

/// 시트 규격 — playback 의 SheetSpec 과 구조가 같다(한 행: VFX 프레임·타일 컷,
/// 아이콘 배치 시트). 텍스처·단일 아이콘은 잘라낼 격자가 없어 null.
export type KindSpec = { rows: number; cols: number; cell: number };

/// 아이콘 세트의 하위 항목(배치 결과 한 줄) — 이름과 성공 여부만 트리에 보인다.
export type KindChild = { name: string; ok: boolean };

export type KindItem = {
  id: string;
  kind: AssetKindId;
  name: string;
  at: number;
  /// save_result 가 돌려준 시트 파일 경로 — 재시작 뒤 image_preview 로 다시 본다.
  /// 저장 실패(세션에만 보임)때는 null.
  path: string | null;
  /// 사람 말 요약 한 줄 (예: "성공 2/3 · 셀 32px").
  note: string;
  spec: KindSpec | null;
  children: KindChild[];
};

const ASSET_KINDS: AssetKindId[] = ["icons", "tiles", "textures", "vfx"];

export function isAssetKind(value: unknown): value is AssetKindId {
  return typeof value === "string" && ASSET_KINDS.includes(value as AssetKindId);
}

function makeKindItemId(): string {
  return `kind-${crypto.randomUUID()}`;
}

/// 새 종류 항목 — id·생성 시각은 여기서 찍는다(호출부는 내용만 넘긴다).
export function newKindItem(entry: {
  kind: AssetKindId;
  name: string;
  note: string;
  path: string | null;
  spec: KindSpec | null;
  children: KindChild[];
}): KindItem {
  return { id: makeKindItemId(), at: Date.now(), ...entry };
}

function coerceKindSpec(raw: unknown): KindSpec | null {
  if (typeof raw !== "object" || raw === null) return null;
  const r = raw as Record<string, unknown>;
  if (
    typeof r.rows === "number" &&
    typeof r.cols === "number" &&
    typeof r.cell === "number" &&
    r.rows > 0 &&
    r.cols > 0 &&
    r.cell > 0
  ) {
    return { rows: r.rows, cols: r.cols, cell: r.cell };
  }
  return null;
}

function coerceKindChildren(raw: unknown): KindChild[] {
  if (!Array.isArray(raw)) return [];
  const out: KindChild[] = [];
  for (const item of raw) {
    if (typeof item !== "object" || item === null) continue;
    const r = item as Record<string, unknown>;
    if (typeof r.name !== "string") continue;
    out.push({ name: r.name, ok: r.ok === true });
  }
  return out;
}

function coerceKindItem(raw: unknown): KindItem | null {
  if (typeof raw !== "object" || raw === null) return null;
  const r = raw as Record<string, unknown>;
  if (typeof r.id !== "string" || r.id === "" || !isAssetKind(r.kind)) return null;
  return {
    id: r.id,
    kind: r.kind,
    name: typeof r.name === "string" ? r.name : "",
    at: typeof r.at === "number" && Number.isFinite(r.at) ? r.at : 0,
    path: typeof r.path === "string" ? r.path : null,
    note: typeof r.note === "string" ? r.note : "",
    spec: coerceKindSpec(r.spec),
    children: coerceKindChildren(r.children),
  };
}

function coerceKindItems(raw: unknown): KindItem[] {
  if (!Array.isArray(raw)) return [];
  const out: KindItem[] = [];
  for (const item of raw) {
    const c = coerceKindItem(item);
    if (c) out.push(c);
  }
  return out;
}

/// 동작(칸 주소) 목록 — 순서가 곧 작업 순서다: 기본→방향→걷기. 뒤의 다섯은 '준비 중'
/// (ready: false) — 만듦·승인 기록이 생기지 않게 가드한다 (카드 AC #3).
/// (과도기) id 는 ClipSlotId — 기본·방향은 정의 슬롯 주소다. 트리 목록 구조는
/// 다음 카드('선택 기반 인스펙터 껍데기')가 갈아낸다.
export type ClipInfo = { id: ClipSlotId; label: string; ready: boolean };

export const CLIP_CATALOG: ClipInfo[] = [
  { id: "base", label: "기본", ready: true },
  { id: "directions", label: "방향", ready: true },
  { id: "walk", label: "걷기", ready: true },
  { id: "death", label: "죽기", ready: false },
  { id: "sit", label: "앉기", ready: false },
  { id: "lie", label: "눕기", ready: false },
  { id: "sleep", label: "자기", ready: false },
  { id: "skill", label: "스킬", ready: false },
];

/// 동작 칸 키 — clips 레코드의 실제 키 목록(base·directions 제외 — 정의로 흡수).
export const CLIP_IDS: ClipId[] = [
  "walk",
  "death",
  "sit",
  "lie",
  "sleep",
  "skill",
];

/// 칸 주소 전체 — 트리 표시·승인본 존재 확인 등 화면 순회가 쓴다(과도기).
export const CLIP_SLOT_IDS: ClipSlotId[] = CLIP_CATALOG.map((c) => c.id);

/// 만듦·승인이 실제로 일어나는 칸만 — 순서가 곧 기준 한 장 전달 순서다.
export const READY_CLIP_ORDER: ClipSlotId[] = CLIP_CATALOG
  .filter((c) => c.ready)
  .map((c) => c.id);

export function isClipReady(id: ClipSlotId): boolean {
  return CLIP_CATALOG.find((c) => c.id === id)?.ready ?? false;
}

export function clipLabel(id: ClipSlotId): string {
  return CLIP_CATALOG.find((c) => c.id === id)?.label ?? id;
}

// ---------------------------------------------------------------------------
// 시트 규격 상수 — 수치는 백엔드 Rust 소스에서 확인했다(주석 출처).
// ---------------------------------------------------------------------------

/// 걷기 시트 — 4행(방향) × 4열(프레임), 셀 1024px.
/// 카드 '걷기 프레임 고해상도'(2026-12-12): 4walk LoRA(512²·캐릭터 32px 스펙
/// 잠금)를 걷기 원본에서 은퇴시키고, 기존 시트 뼈대를 ControlNet으로 기본 한
/// 장 급 해상도의 프레임으로 재생성한다 — 걷기도 방향 시트와 같은 1024² 셀이
/// 된다. 출처: src-tauri/src/walk_cnet.rs run_walk_hd(셀 1024·16프레임·시트
/// 4096² — 단위 시험 walk_hd_assembles_16_frame_sheet_at_cell_1024). 구
/// 4walk 32px 경로는 t5 명령(t5_generate_walksheet)과 T4Direction 템플릿에
/// 존치 — 폴백·비교 대상(제거 금지).
export const WALK_SHEET: SheetSpec = { rows: 4, cols: 4, cell: 1024 };

/// 방향 시트 — 4행(방향별 상태) × 1열, 셀 1024px. 설계 문서에는 '방향 1행×4열'로
/// 적혀 있으나 백엔드 실제 배치는 세로 4행×1열이다 — 백엔드가 정답.
/// 출처: src-tauri/src/t4.rs `t4_hd_sheet_is_1024x4096` — assert_eq!((img.width(),
/// img.height()), (1024, 4096))(4방향 × 1셀, 행 우선 배치 → 세로 4행). 셀 1024는
/// 기본 한 장과 같은 생성 해상도다 — 카드 '방향 4장 고해상도'(2026-12-12): 캐릭터가
/// 32px 실제 픽셀로 굳는 구조를 끝내고 1024² 정사각 방향별 생성을 승인 단위로
/// 삼는다. 1024는 32·64·128·256을 정수 나누어떨어지므로 축소 계약(다음 카드
/// '내보내기 축소 규격')에도 정합.
export const DIRECTIONS_SHEET: SheetSpec = { rows: 4, cols: 1, cell: 1024 };

/// 기본(base) 한 장 — 시트가 아니므로 규격 없음.
export const BASE_SHEET: SheetSpec | null = null;

/// 동작별 기본 시트 규격 — 만듦 처리가 규격을 따로 안 적어줄 때의 기본값.
export function defaultSheetFor(id: ClipSlotId): SheetSpec | null {
  if (id === "base") return BASE_SHEET;
  if (id === "directions") return DIRECTIONS_SHEET;
  if (id === "walk") return WALK_SHEET;
  return null; // '준비 중' 동작 — 규격 미정
}

/// 기본 재생 속도 — 설계 §6 규격 프리셋 fps(8), "표시·재생 속도에만 쓴다"
/// (design.md:112-113). 백엔드 manifest 기본은 unity_meta.rs:59 DEFAULT_FPS = 10
/// 이지만 프론트 재생 프리셋은 설계 §6 의 8을 따른다.
export const DEFAULT_CLIP_FPS = 8;

/// 기본 반복 — 걷기·방향 같은 상태 애니메이션은 반복이 자연스럽다.
export const DEFAULT_LOOP: LoopMode = "loop";

// ---------------------------------------------------------------------------
// 순수 함수 — 상태 전이·판정·직렬화 (vitest 로 계약 검증)
// ---------------------------------------------------------------------------

export function emptyClip(): Clip {
  return {
    status: "none",
    generatedPath: null,
    approvedPath: null,
    sheet: null,
    fps: DEFAULT_CLIP_FPS,
    loop: DEFAULT_LOOP,
  };
}

export function emptyClips(): Record<ClipId, Clip> {
  const clips = {} as Record<ClipId, Clip>;
  for (const id of CLIP_IDS) clips[id] = emptyClip();
  return clips;
}

function makeCharacterId(): string {
  // crypto.randomUUID — WebView2(보안 문맥)·node 모두에서 쓸 수 있다.
  return `char-${crypto.randomUUID()}`;
}

/// 새 캐릭터 — 정의(설정 v1: 기본 뷰 슬롯·빈 팔레트·설명문)와 빈 동작 칸.
export function newCharacter(name: string, description: string): Character {
  return {
    id: makeCharacterId(),
    name,
    definition: {
      basePosePath: null,
      views: defaultViews(DEFAULT_CHARACTER_SPEC),
      palette: [],
      description,
      spec: { ...DEFAULT_CHARACTER_SPEC },
      requiredClips: [],
      version: 1,
    },
    clips: emptyClips(),
  };
}

/// 동작 칸 보기(과도기 호환) — base·directions 를 정의에서 파생한 읽기 전용 칸으로
/// 풀어 준다. 화면(트리·뷰포트·인스펙터)이 아직 8-칸 주소로 승인본 경로·시트 규격을
/// 읽는 자리를 채운다. **이 보기가 다음 카드('선택 기반 인스펙터 껍데기'·'뷰포트 =
/// 설정 시트')가 갈아낼 화면 참조부다** — 여기서 구조를 늘리지 않는다.
/// - base: 정의의 기준 자세(승인본) — 승인 상태 하나뿐이다(만듦 중간 상태는 정의에 없다).
/// - directions: 뷰 목록에서 처음 채워진 경로 — 과도기엔 시트 경로가 네 칸에 들어 있다.
export function clipSlot(character: Character, id: ClipSlotId): Clip | null {
  const pseudoApproved = (path: string, sheet: SheetSpec | null): Clip => ({
    status: "approved",
    generatedPath: null,
    approvedPath: path,
    sheet,
    fps: DEFAULT_CLIP_FPS,
    loop: DEFAULT_LOOP,
  });
  if (id === "base") {
    const p = character.definition.basePosePath;
    return p === null ? null : pseudoApproved(p, BASE_SHEET);
  }
  if (id === "directions") {
    const p =
      character.definition.views.find((v) => v.imagePath !== null)?.imagePath ??
      null;
    return p === null ? null : pseudoApproved(p, DIRECTIONS_SHEET);
  }
  return character.clips[id] ?? null;
}

/// 동작 칸을 꺼낸다 — 없는 동작이면 null (가드의 기본 재료).
function clipOf(character: Character, clipId: ClipId): Clip | null {
  return character.clips[clipId] ?? null;
}

function withClip(character: Character, clipId: ClipId, clip: Clip): Character {
  return { ...character, clips: { ...character.clips, [clipId]: clip } };
}

/// 만듦 처리 — 없음→만듦. 시트 규격을 기록하고, 생성 결과 경로가 있으면 함께
/// 기록한다. **보존 정책(2026-12-14, '생성 후보 저장 중단' 카드)**: 생성 시점엔
/// 파일을 쓰지 않는다 — 만듦 기록의 경로는 null(세션 후보는 data URL 로 메모리에
///만 살아 있다)이고, **파일은 승인 시에만** 남는다(save_result — 승인 저장 계약
/// 불변). 승인본 경로가 넘어오는 구호(옛 흐름·감사)도 그대로 받는다(string).
/// 가드: '준비 중' 동작은 기록을 만들지 않는다. 승인된 동작을 만듦으로 되돌리는
/// 것도 금지 — 되돌림은 버리기로만 간다 (카드 지시서).
/// 만듦 상태에서 다시 만들면(재생성) 규격을 덮어쓴다 — 아직 승인 전이라 허용.
/// 예외(정정 4건): 승인 상태여도 승인본 파일이 실제로 없으면('파일 없음') 보호할
/// 승인본이 없으므로 다시 만들 수 있다 — fileExists 술어를 넘긴 호출부만 이
/// 예외를 얻는다(미주입은 보수적으로 잠긴다 — 기존 계약 유지).
/// (과도기) base·directions 는 정의 슬롯이라 만듦(미승인) 기록 자리가 없다 —
/// 승인 시 정의에 바로 기록된다. 만듦 흐름 재건은 다음 카드 몫.
export function applyMarkGenerated(
  character: Character,
  clipId: ClipSlotId,
  generatedPath: string | null,
  sheet: SheetSpec | null,
  fileExists?: (path: string) => boolean,
): Character {
  if (clipId === "base" || clipId === "directions") return character;
  const clip = clipOf(character, clipId);
  if (!clip || !isClipReady(clipId)) return character;
  if (clip.status === "approved") {
    const missing = fileExists ? isApprovedFileMissing(clip, fileExists) : false;
    if (!missing) return character;
    // 옛 승인 경로는 흔적을 남기지 않는다 — 다음 승인이 새 경로로 기록한다.
    return withClip(character, clipId, {
      ...clip,
      status: "generated",
      generatedPath, // null = 세션 후보(파일 없음 — 보존 정책)
      sheet: sheet ?? defaultSheetFor(clipId),
      approvedPath: null,
    });
  }
  return withClip(character, clipId, {
    ...clip,
    status: "generated",
    generatedPath, // null = 세션 후보(파일 없음 — 보존 정책, 승인 시에만 기록)
    sheet: sheet ?? defaultSheetFor(clipId),
  });
}

/// 승인 — 만듦→승인. 승인본 경로·시트 규격·fps·반복을 기록한다.
/// fps·loop 에는 **동작 칸의 값**을 넘긴다(정정 3건) — 뷰포트 재생 상태는
/// 미리보기 전용이라 승인 순간 값으로 기록하면 안 된다.
/// 가드: 없음에서 바로 승인 금지(전이는 없음→만듦→승인), '준비 중' 동작 금지.
/// (과도기) 정의 슬롯은 가드가 없다 — 승인이 곧 정의 기록이고, 승인→승인 교체
/// (다시 그리기 재승인)가 같은 길을 쓴다:
/// - base → definition.basePosePath (기준 자세 경로).
/// - directions → 뷰 목록 전체에 시트 경로를 임시 기록(칸별 크롬은 '뷰포트 =
///   설정 시트' 카드 몫 — 마이그레이션도 같은 규약).
export function applyApprove(
  character: Character,
  clipId: ClipSlotId,
  approvedPath: string,
  sheet: SheetSpec | null,
  fps: number,
  loop: LoopMode,
): Character {
  if (clipId === "base") {
    return {
      ...character,
      definition: { ...character.definition, basePosePath: approvedPath },
    };
  }
  if (clipId === "directions") {
    return {
      ...character,
      definition: {
        ...character.definition,
        views: character.definition.views.map((v) => ({
          ...v,
          imagePath: approvedPath,
        })),
      },
    };
  }
  const clip = clipOf(character, clipId);
  if (!clip || !isClipReady(clipId) || clip.status !== "generated") return character;
  return withClip(character, clipId, {
    ...clip,
    status: "approved",
    approvedPath,
    sheet: sheet ?? defaultSheetFor(clipId),
    fps,
    loop,
    // 승인 시점의 설정 버전 — '다시 만들 필요' 판정(needsRemake)의 근거.
    madeForVersion: character.definition.version,
  });
}

/// 버리기 — 만듦·승인 모두 여기로만 내려온다: 어떤 상태든 없음(빈 칸)으로.
/// 가드: '준비 중' 동작은 버릴 것이 없다. 정의 슬롯(base·directions)은 경로를 지운다.
export function applyDiscard(character: Character, clipId: ClipSlotId): Character {
  if (clipId === "base") {
    return {
      ...character,
      definition: { ...character.definition, basePosePath: null },
    };
  }
  if (clipId === "directions") {
    return {
      ...character,
      definition: {
        ...character.definition,
        views: character.definition.views.map((v) => ({ ...v, imagePath: null })),
      },
    };
  }
  const clip = clipOf(character, clipId);
  if (!clip || !isClipReady(clipId) || clip.status === "none") return character;
  return withClip(character, clipId, emptyClip());
}

/// 동작 속도 기록 (정정 3건) — 결과물(meta·manifest·승인 기록)에 박히는 속도의
/// 유일한 출처는 이 동작 칸이다. 뷰포트·타임라인의 재생 속도는 미리보기 전용이라
/// 승인에 들어가지 않는다. 계약: 정수·최소 1 — 그 밖의 입력(0·음수·소수·NaN)은
/// 클램프하지 않고 무시한다(현재 값 유지, loud reject는 화면 안내가 담당).
/// (과도기) 정의 슬롯(base·directions)에는 속도 자리가 없다 — 무시한다.
export function applySetClipFps(
  character: Character,
  clipId: ClipSlotId,
  fps: number,
): Character {
  if (clipId === "base" || clipId === "directions") return character;
  const clip = clipOf(character, clipId);
  if (!clip || !Number.isFinite(fps) || !Number.isInteger(fps) || fps < 1) {
    return character;
  }
  return withClip(character, clipId, { ...clip, fps });
}

/// 필요 동작 목록 기록 — 정의(definition.requiredClips)를 바꾼다. ④ 동작 단계는
/// 여기 체크한 동작만 칸으로 만든다(설계 §1 — 칸 생성 연결은 '확정·동작·내보내기'
/// 카드). 계약: 모르는 id 는 버리고, 순서는 CLIP_IDS 순으로 정규화하고, 중복은 한
/// 번만 남긴다. 버전 승격(설정을 고치면 v2)은 확정 흐름의 계약 — 여기서 올리지
/// 않는다(체크·해제가 곧 버전이라는 착각을 만들지 않는다).
export function applySetRequiredClips(
  character: Character,
  clips: ClipId[],
): Character {
  const wanted = new Set(clips);
  const cleaned = CLIP_IDS.filter((id) => wanted.has(id));
  return {
    ...character,
    definition: { ...character.definition, requiredClips: cleaned },
  };
}

/// 설정 확정 전이 ('확정·동작·내보내기' 카드, 설계 §1 ③) — 화면 상 확정 단추가
/// 눌릴 때 정의를 굳는다. 계약:
/// - **버전 판정은 버전 번호로 한다**(카드 지시서 — 깊이 비교는 오탐). 수정
///   이벤트(applyEditDefinition — 수정 함수들이 씀)가 version 을 올려 '미확정 수정'
///   상태를 만들고, 확정은 그 번호를 그대로 둔다. 같은 번호를 다시 확정하면(화면
///   재클릭) 아무 변화가 없다 — 승격은 수정이 일으키고 확정이 확정한다.
/// - **팔레트 고정**: 확정 시점에 팔레트가 비었으면 기본 팔레트를 굳는다(확정 후에는
///   색 표가 변하지 않는다는 §1 ③ 계약). 이미 있으면 그대로 둔다.
/// - 필요 동작 목록·설명문 등 나머지 필드는 화면이 고친 대로 간다 — 확정은
///   '지금 상태를 vN 으로 굳는다'지 필드를 되돌리는 게 아니다.
/// 확정된 버전 기록(confirmedVersions — 스토어 상태)이 다음 수정의 승격 판정에
/// 쓰인다: null(확정한 적 없음)이면 수정이 번호를 올리지 않는다(v1 편집 중).
export function applyConfirmDefinition(character: Character): Character {
  return {
    ...character,
    definition: {
      ...character.definition,
      palette:
        character.definition.palette.length > 0
          ? character.definition.palette
          : [...DEFAULT_PALETTE],
    },
  };
}

/// 설정 수정 전이 — 수정(설명문·필요 동작 목록·규격·팔레트)은 version 을 1 올려
/// '미확정 수정' 상태로 만든다(설계 §1: "설정을 고치면 v2"). 확정(confirmDefinition)
/// 이 그 번호를 굳힌다 — 이 둘의 합성이 v1(수정)→v2(확정) 흐름이다. 첫 확정 전
/// 수정(신규 캐릭터, 아직 확정한 적 없음: confirmedVersion null)은 번호를 올리지
/// 않는다 — '설정 v1'이 곧 첫 확정본이라는 규약을 지킨다.
export function applyEditDefinition(
  character: Character,
  confirmedVersion: number | null,
): Character {
  if (confirmedVersion === null) return character; // 아직 확정한 적 없다 — v1 편집 중
  return {
    ...character,
    definition: {
      ...character.definition,
      version: character.definition.version + 1,
    },
  };
}

/// 기본 팔레트 — 확정 시점에 팔레트가 비었을 때 굳는 값(색 표가 비어 있는
/// '설정 v1'은 계약상 성립하지 않는다 — 확정에서 고정한다, 설계 §1 ③).
/// 자산 팔레트 규격과 무관한 화면 기본값이다(색 추출은 뒷단 팔레트 카드 몫).
export const DEFAULT_PALETTE: string[] = [
  "#d94f4f",
  "#d9a44f",
  "#5bbf6a",
  "#3f62d9",
  "#9a5bd9",
];

/// '다시 만들 필요' 판정 (설계 §1 — 설정을 고치면 그 캐릭터의 동작들에 표시).
/// 계약(카드 지시서): **버전 번호로만 판정한다** — 동작의 madeForVersion 이 지금
/// 정의 version 과 다르면 다시 만들어야 한다(깊이 비교 금지 — 오탐). 동작 칸에
/// madeForVersion 이 없으면(이 카드 이전에 만든 칸·마이그레이션 승격분) 아직
/// 확정본이 없다는 뜻으로 본다(=다시 만들 필요 없음, 칸이 비어 있으면 어차피
/// 만들어야 한다).
export function needsRemake(
  clip: Pick<Clip, "status"> & { madeForVersion?: number },
  definitionVersion: number,
): boolean {
  if (clip.status === "none") return false; // 빈 칸 — '다시'가 아니라 '처음'이다
  if (clip.madeForVersion === undefined) return false;
  return clip.madeForVersion !== definitionVersion;
}

/// 승인본 파일 경로 — 승인 전이면 null (workStore.masterPathFor 와 같은 역할).
/// (과도기) base·directions 는 정의에서 풀어 읽는다(clipSlot).
export function approvedFilePath(
  character: Character,
  clipId: ClipSlotId,
): string | null {
  return clipSlot(character, clipId)?.approvedPath ?? null;
}

/// 단일 방향 승인 — 뷰 1칸만 교체한다 ('앞 뷰 칸에서 이 뷰만 다시 그리기' 카드).
/// 방향 시트 승인(applyApprove "directions" — 4칸 채움)과 갈라 놓는다: 이 전이의
/// 계약은 **나머지 칸의 경로가 그대로인 것**이다(뷰 4칸 중 3칸이 옛 시트 경로 →
/// viewImage 의 과도기 규약이 풀려 칸별 경로로 읽힌다 — SheetView 가 전체 그림).
/// 다시 만들 필요(needsRemake)는 뷰 단위에 두지 않는다 — 뷰는 Clip 이 아니라
/// 정의 필드다(설정 v 승격 표시는 동작 칸에만).
export function applySetViewImage(
  character: Character,
  view: ViewName,
  imagePath: string,
): Character {
  return {
    ...character,
    definition: {
      ...character.definition,
      views: character.definition.views.map((v) =>
        v.view === view ? { ...v, imagePath } : v,
      ),
    },
  };
}

/// '파일 없음' 판정 (카드 AC #2) — 승인 상태인데 승인본 파일이 실제로 없을 때
/// 트리에 ✓ 대신 '파일 없음'으로 내라는 표시의 근거. 파일 시스템은 이 스토어의
/// 밖이므로 fileExists 술어를 주입받는다(node 시험에선 스텁).
/// 승인 상태인데 경로 자체가 없는 망가진 칸도 같은 UI 상태('파일 없음')로 본다.
export function isApprovedFileMissing(
  clip: Pick<Clip, "status" | "approvedPath">,
  fileExists: (path: string) => boolean,
): boolean {
  if (clip.status !== "approved") return false;
  if (clip.approvedPath === null) return true;
  return !fileExists(clip.approvedPath);
}

/// 다음 칸 찾기 (카드 지시서) — 아직 승인 안 된 첫 칸을 기본→방향→걷기 순서로
/// 돌려주고, 기준 한 장(referencePath)은 **항상 정의의 기준 자세(옛 '기본' 승인본)
/// 경로**다 (정정 1건 — 설계 §4.3): 방향·걷기 만들기는 둘 다 기본 한 장을 받는 구조라
///(t4·t5 의 마스터 스틸 입력), 바로 앞 칸(방향 시트 등)의 승인본을 넘기면
/// 잘못된 결과가 나온다. 기준 자세가 아직 없으면 기준은 비워 둔다 —
/// canRunSteps 안내가 생성을 막는다. 전부 승인됐으면 null. '준비 중' 칸은
/// 절대 돌려주지 않는다. (과도기) 승인 여부는 clipSlot 보기로 판정한다.
export function nextClipFor(
  character: Character,
): { clipId: ClipSlotId; referencePath: string | null } | null {
  const baseReference = character.definition.basePosePath;
  for (const id of READY_CLIP_ORDER) {
    if (clipSlot(character, id)?.status !== "approved") {
      return { clipId: id, referencePath: baseReference };
    }
  }
  return null;
}

// ---------------------------------------------------------------------------
// 저장·복원 — 버전을 찍고, 실패하면 빈 상태로 시작한다 (앱이 안 켜지는 일 금지).
// ---------------------------------------------------------------------------

/// 저장 버전 — v2: 캐릭터 정의(설정)/동작(파생) 분리(이 카드). v1: base·directions
/// 가 clips 에 함께 있던 통합 Character. v1 저장은 버리지 않고 읽어 승격한다
/// (localStorage 에 살아 있는 캐릭터 5개 — 기사·궁수·마법사·용사·오니언 — 보존).
export const PROJECT_SAVE_VERSION = 2;

/// 저장 스키마 — localStorage 키 `studio.project` 에 들어가는 모양:
/// { version: 2, characters: Character[], selectedCharacterId: string | null,
///   selectedClipId: ClipSlotId, kindItems: KindItem[] }
/// selectedClipId 는 과도기 8-칸 주소(ClipSlotId) — 옛 저장의 "base"도 유효하다.
export type ProjectSave = {
  version: number;
  characters: Character[];
  selectedCharacterId: string | null;
  selectedClipId: ClipSlotId;
  kindItems: KindItem[];
};

export function emptyProjectSave(): ProjectSave {
  return {
    version: PROJECT_SAVE_VERSION,
    characters: [],
    selectedCharacterId: null,
    selectedClipId: "base",
    kindItems: [],
  };
}

export function serializeProject(save: ProjectSave): string {
  return JSON.stringify({ ...save, version: PROJECT_SAVE_VERSION });
}

function coerceSheet(raw: unknown): SheetSpec | null {
  if (typeof raw !== "object" || raw === null) return null;
  const r = raw as Record<string, unknown>;
  if (
    typeof r.rows === "number" &&
    typeof r.cols === "number" &&
    typeof r.cell === "number"
  ) {
    return { rows: r.rows, cols: r.cols, cell: r.cell };
  }
  return null;
}

function coerceClip(raw: unknown): Clip {
  const base = emptyClip();
  if (typeof raw !== "object" || raw === null) return base;
  const r = raw as Record<string, unknown>;
  return {
    status:
      r.status === "generated" || r.status === "approved" ? r.status : "none",
    generatedPath: typeof r.generatedPath === "string" ? r.generatedPath : null,
    approvedPath: typeof r.approvedPath === "string" ? r.approvedPath : null,
    sheet: coerceSheet(r.sheet),
    fps:
      typeof r.fps === "number" && Number.isFinite(r.fps) && r.fps > 0
        ? r.fps
        : base.fps,
    loop: r.loop === "once" || r.loop === "pingpong" ? r.loop : base.loop,
    // 승인 시점 설정 버전 복원 — 옛 저장(이 필드 없음)은 undefined 로 두면
    // needsRemake 가 '옛 확정본'으로 본다(판정 계약대로).
    madeForVersion:
      typeof r.madeForVersion === "number" && Number.isInteger(r.madeForVersion)
        ? r.madeForVersion
        : undefined,
  };
}

// ---------------------------------------------------------------------------
// 마이그레이션 — 옛(v1) 캐릭터를 '기본 승인본 → 설정 v1'으로 승격한다 (카드 지시서).
// localStorage 에 살아 있는 5개 캐릭터(기사·궁수·마법사·용사·오니언)가 대상.
//   clips.base 승인본 → definition.basePosePath (기준 자세)
//   clips.directions 승인본(시트 1장) → 뷰 4칸에 시트 경로를 임시 기록
//     (칸별 크롬은 '뷰포트 = 설정 시트' 카드 몫 — 승인 경로(applyApprove)와 같은 규약)
//   prompt → definition.description (설명문)
//   나머지 정의 필드(팔레트·규격·필요 동작 목록)는 기본값, version 은 1
//   동작 칸(walk..skill)은 그대로 옮긴다 — 파생 상태 보존
// ---------------------------------------------------------------------------

/// 뷰 이름 판정 — 뷰 칸 주소(sheetCell)의 저장 복원·계약 검증이 쓴다.
export function isViewName(value: unknown): value is ViewName {
  return typeof value === "string" && VIEW_ORDER.includes(value as ViewName);
}

function coerceSpec(raw: unknown): CharacterSpec | null {
  if (typeof raw !== "object" || raw === null) return null;
  const r = raw as Record<string, unknown>;
  const cell = typeof r.cell === "number" && r.cell > 0 ? r.cell : null;
  const directionCount =
    typeof r.directionCount === "number" && r.directionCount > 0
      ? r.directionCount
      : null;
  if (cell === null || directionCount === null) return null;
  return {
    cell,
    directionCount,
    gameSize:
      typeof r.gameSize === "number" && r.gameSize > 0 ? r.gameSize : null,
  };
}

function coerceViews(raw: unknown): CharacterView[] | null {
  if (!Array.isArray(raw)) return null;
  const out: CharacterView[] = [];
  for (const item of raw) {
    if (typeof item !== "object" || item === null) continue;
    const r = item as Record<string, unknown>;
    if (!isViewName(r.view)) continue;
    out.push({
      view: r.view,
      imagePath: typeof r.imagePath === "string" ? r.imagePath : null,
    });
  }
  return out.length > 0 ? out : null;
}

function coerceStringList(raw: unknown): string[] {
  if (!Array.isArray(raw)) return [];
  return raw.filter((v): v is string => typeof v === "string");
}

function coerceRequiredClips(raw: unknown): ClipId[] {
  if (!Array.isArray(raw)) return [];
  return raw.filter(isClipId);
}

/// 정의 닦기 — 새(v2) 저장의 definition 은 그대로 닦고, 옛(v1) 캐릭터는 legacy
/// 필드로 승격한다. 어느 쪽이든 같은 모양으로 수렴한다(멱등 — 재복원에도 안전).
function coerceDefinition(
  raw: unknown,
  legacy: {
    prompt: string;
    baseApprovedPath: string | null;
    directionsApprovedPath: string | null;
  },
): CharacterDefinition {
  const r = (typeof raw === "object" && raw !== null ? raw : {}) as Record<string, unknown>;
  const spec = coerceSpec(r.spec) ?? { ...DEFAULT_CHARACTER_SPEC };
  const saved = coerceViews(r.views);
  const views =
    saved ??
    (legacy.directionsApprovedPath !== null
      ? defaultViews(spec).map((v) => ({
          ...v,
          imagePath: legacy.directionsApprovedPath,
        }))
      : defaultViews(spec));
  const version =
    typeof r.version === "number" &&
    Number.isInteger(r.version) &&
    r.version >= 1
      ? r.version
      : 1;
  return {
    basePosePath:
      typeof r.basePosePath === "string"
        ? r.basePosePath
        : legacy.baseApprovedPath,
    views,
    palette: coerceStringList(r.palette),
    description:
      typeof r.description === "string" ? r.description : legacy.prompt,
    spec,
    requiredClips: coerceRequiredClips(r.requiredClips),
    version,
  };
}

function coerceCharacter(raw: unknown): Character | null {
  if (typeof raw !== "object" || raw === null) return null;
  const r = raw as Record<string, unknown>;
  if (typeof r.id !== "string" || r.id === "") return null;
  // 동작 칸 — 옛(v1) 저장의 base·directions 는 아래에서 정의로 흡수되고
  // clips 에는 walk..skill 만 옮긴다(새 타입의 clips 에 그 키는 없다 — 카드 AC #1).
  const savedClips =
    typeof r.clips === "object" && r.clips !== null
      ? (r.clips as Record<string, unknown>)
      : {};
  const clips = emptyClips();
  for (const id of CLIP_IDS) {
    if (id in savedClips) clips[id] = coerceClip(savedClips[id]);
  }
  const legacy = {
    prompt: typeof r.prompt === "string" ? r.prompt : "",
    baseApprovedPath:
      typeof (savedClips.base as Record<string, unknown> | undefined)
        ?.approvedPath === "string"
        ? (savedClips.base as Record<string, unknown>).approvedPath as string
        : null,
    directionsApprovedPath:
      typeof (savedClips.directions as Record<string, unknown> | undefined)
        ?.approvedPath === "string"
        ? (savedClips.directions as Record<string, unknown>).approvedPath as string
        : null,
  };
  return {
    id: r.id,
    name: typeof r.name === "string" ? r.name : "",
    definition: coerceDefinition(r.definition, legacy),
    clips,
  };
}

function coerceCharacters(raw: unknown): Character[] {
  if (!Array.isArray(raw)) return [];
  const out: Character[] = [];
  for (const item of raw) {
    const c = coerceCharacter(item);
    if (c) out.push(c);
  }
  return out;
}

function isClipId(value: unknown): value is ClipId {
  return typeof value === "string" && CLIP_IDS.includes(value as ClipId);
}

function isClipSlotId(value: unknown): value is ClipSlotId {
  return value === "base" || value === "directions" || isClipId(value);
}

/// 복원 — 어디서 깨져도 빈 상태(또는 부분 복원)를 돌려준다. throw 하지 않는다.
/// 저장 버전은 v1(옛 통합 Character — 승격해 읽음)과 v2(현재)를 받고, 모르는
/// 버전은 빈 상태로 시작한다.
export function parseProject(json: string): ProjectSave {
  const empty = emptyProjectSave();
  try {
    const raw = JSON.parse(json) as Record<string, unknown>;
    if (raw === null || typeof raw !== "object") return empty;
    if (raw.version !== PROJECT_SAVE_VERSION && raw.version !== 1) return empty; // 모르는 버전 — 빈 상태
    const characters = coerceCharacters(raw.characters);
    const selectedCharacterId =
      typeof raw.selectedCharacterId === "string" &&
      characters.some((c) => c.id === raw.selectedCharacterId)
        ? raw.selectedCharacterId
        : null;
    const selectedClipId = isClipSlotId(raw.selectedClipId)
      ? raw.selectedClipId
      : empty.selectedClipId;
    const kindItems = coerceKindItems(raw.kindItems);
    return { version: PROJECT_SAVE_VERSION, characters, selectedCharacterId, selectedClipId, kindItems };
  } catch {
    return empty;
  }
}

/// persist merge(재수화 병합) 몸통 — 통합 시험이 직접 때리는 단위(카드
/// 'zustand persist merge 승격 경로 무직접 커버'). zustand merge 계약 그대로:
/// 저장된 지문(persisted — localStorage 값의 state 필드)을 coerce 로 닦아
/// 내보낸다. 옛(v1) 캐릭터의 '기본 승인본 → 설정 v1' 승격도 이 경로에서
/// 일어난다(멱등 — 재복원에도 안전). 스토어의 merge 옵션은 이 함수에 위임한다.
export function mergePersisted(
  persisted: unknown,
  current: Pick<ProjectState, "selectedClipId">,
): Pick<
  ProjectState,
  "characters" | "selectedCharacterId" | "selectedClipId" | "kindItems"
> {
  const p = (persisted ?? {}) as Partial<ProjectSave>;
  const characters = coerceCharacters(p.characters);
  const selectedCharacterId =
    typeof p.selectedCharacterId === "string" &&
    characters.some((c) => c.id === p.selectedCharacterId)
      ? p.selectedCharacterId
      : null;
  const selectedClipId = isClipSlotId(p.selectedClipId)
    ? p.selectedClipId
    : current.selectedClipId;
  return {
    characters,
    selectedCharacterId,
    selectedClipId,
    kindItems: coerceKindItems(p.kindItems),
  };
}

// ---------------------------------------------------------------------------
// 스토어 — 액션은 위의 순수 함수를 씌운 것뿐이다.
// ---------------------------------------------------------------------------

type ProjectState = {
  characters: Character[];
  selectedCharacterId: string | null;
  /// (과도기) 8-칸 주소 — 옛 저장의 "base" 선택도 유효하다. 다음 카드가 선택 모델을
  /// 갈아낼 때 ClipId 로 정리된다.
  selectedClipId: ClipSlotId;
  /// 종류별 항목(아이콘·타일·텍스처·VFX) — 트리 목록. 순서 = 만든 순서.
  kindItems: KindItem[];
  addCharacter: (name: string, prompt: string) => string;
  removeCharacter: (id: string) => void;
  renameCharacter: (id: string, name: string) => void;
  /// 설명문 기록 — 정의(definition.description)에 쓴다(옛 prompt 자리).
  setCharacterPrompt: (id: string, prompt: string) => void;
  markGenerated: (
    characterId: string,
    clipId: ClipSlotId,
    generatedPath: string | null,
    sheet: SheetSpec | null,
    fileExists?: (path: string) => boolean,
  ) => void;
  approveClip: (
    characterId: string,
    clipId: ClipSlotId,
    approvedPath: string,
    sheet: SheetSpec | null,
    fps: number,
    loop: LoopMode,
  ) => void;
  setClipFps: (characterId: string, clipId: ClipSlotId, fps: number) => void;
  discardClip: (characterId: string, clipId: ClipSlotId) => void;
  /// 필요 동작 목록 기록 — 정의(definition.requiredClips)에 쓴다.
  setRequiredClips: (characterId: string, clips: ClipId[]) => void;
  /// 단일 방향 승인 — 뷰 1칸만 교체한다('앞 뷰 칸에서 이 뷰만 다시 그리기' 카드).
  setViewImage: (characterId: string, view: ViewName, imagePath: string) => void;
  /// 설정 확정 ('확정·동작·내보내기' 카드) — 확정 전이(applyConfirmDefinition)를
  /// 캐릭터에 굽고, 확정 버전을 상태에 남겨 다음 확정의 v 승격 판정에 쓴다.
  confirmDefinition: (characterId: string) => void;
  /// 캐릭터별 마지막 확정 버전 — 없으면 한 번도 확정하지 않았다(null).
  confirmedVersions: Record<string, number | null>;
  selectCharacter: (id: string | null) => void;
  selectClip: (clipId: ClipSlotId) => void;
  /// 종류 항목 추가 — 새 항목 id 를 돌려준다.
  addKindItem: (entry: {
    kind: AssetKindId;
    name: string;
    note: string;
    path: string | null;
    spec: KindSpec | null;
    children: KindChild[];
  }) => string;
  /// 종류 항목 지우기 — 목록에서만 뺀다. 승인본·시트 파일은 작업 폴더에 남는다.
  removeKindItem: (id: string) => void;
};

export const useProjectStore = create<ProjectState>()(
  persist(
    (set) => ({
      characters: [],
      selectedCharacterId: null,
      selectedClipId: "base",
      kindItems: [],
      // 캐릭터별 마지막 확정 버전 — 세션 전용(저장 스키마 밖: 확정하지 않은 채
      // 다시 켜면 v 승격 판정이 첫 확정부터 다시 시작된다 — 안전 방향).
      confirmedVersions: {},
      addCharacter: (name, prompt) => {
        const character = newCharacter(name, prompt);
        // 새 캐릭터는 늘 '기본' 동작부터 연다 — 앞 캐릭터의 동작 선택(예: 걷기)을
        // 물려받으면 아직 아무것도 없는 캐릭터가 ③ 단계에서 열린다(실앱 확인).
        set((st) => ({
          characters: [...st.characters, character],
          selectedCharacterId: character.id,
          selectedClipId: "base",
        }));
        return character.id;
      },
      removeCharacter: (id) =>
        set((st) => ({
          characters: st.characters.filter((c) => c.id !== id),
          selectedCharacterId:
            st.selectedCharacterId === id ? null : st.selectedCharacterId,
        })),
      renameCharacter: (id, name) =>
        set((st) => ({
          characters: st.characters.map((c) =>
            c.id === id ? { ...c, name } : c,
          ),
        })),
      setCharacterPrompt: (id, prompt) =>
        set((st) => ({
          characters: st.characters.map((c) => {
            if (c.id !== id) return c;
            // 설정 수정 — 확정한 적 있는 캐릭터면 version 이 올라간다(미확정 수정,
            // '확정·동작·내보내기' 카드). 확정 단추가 그 번호를 굳힌다.
            const edited = applyEditDefinition(c, st.confirmedVersions[id] ?? null);
            return {
              ...edited,
              definition: { ...edited.definition, description: prompt },
            };
          }),
        })),
      markGenerated: (characterId, clipId, generatedPath, sheet, fileExists) =>
        set((st) => ({
          characters: st.characters.map((c) =>
            c.id === characterId
              ? applyMarkGenerated(c, clipId, generatedPath, sheet, fileExists)
              : c,
          ),
        })),
      approveClip: (characterId, clipId, approvedPath, sheet, fps, loop) =>
        set((st) => ({
          characters: st.characters.map((c) =>
            c.id === characterId
              ? applyApprove(c, clipId, approvedPath, sheet, fps, loop)
              : c,
          ),
        })),
      setClipFps: (characterId, clipId, fps) =>
        set((st) => ({
          characters: st.characters.map((c) =>
            c.id === characterId ? applySetClipFps(c, clipId, fps) : c,
          ),
        })),
      discardClip: (characterId, clipId) =>
        set((st) => ({
          characters: st.characters.map((c) =>
            c.id === characterId ? applyDiscard(c, clipId) : c,
          ),
        })),
      setRequiredClips: (characterId, clips) =>
        set((st) => ({
          characters: st.characters.map((c) => {
            if (c.id !== characterId) return c;
            // 필요 동작 목록도 설정 수정 — 확정 뒤 고치면 version 이 올라간다.
            const edited = applyEditDefinition(c, st.confirmedVersions[characterId] ?? null);
            return applySetRequiredClips(edited, clips);
          }),
        })),
      setViewImage: (characterId, view, imagePath) =>
        set((st) => ({
          characters: st.characters.map((c) =>
            c.id === characterId ? applySetViewImage(c, view, imagePath) : c,
          ),
        })),
      confirmDefinition: (characterId) =>
        set((st) => {
          const target = st.characters.find((c) => c.id === characterId);
          if (!target) return {}; // 없는 id — 아무 일도 없다
          const confirmed = applyConfirmDefinition(target);
          return {
            characters: st.characters.map((c) =>
              c.id === characterId ? confirmed : c,
            ),
            // 확정 버전 기록 — 다음 수정의 승격 판정(수정→미확정 v+1)에 쓴다.
            confirmedVersions: {
              ...st.confirmedVersions,
              [characterId]: confirmed.definition.version,
            },
          };
        }),
      selectCharacter: (id) => set({ selectedCharacterId: id }),
      selectClip: (clipId) => set({ selectedClipId: clipId }),
      addKindItem: (entry) => {
        const item = newKindItem(entry);
        set((st) => ({ kindItems: [...st.kindItems, item] }));
        return item.id;
      },
      removeKindItem: (id) =>
        set((st) => ({ kindItems: st.kindItems.filter((k) => k.id !== id) })),
    }),
    {
      name: "studio.project",
      version: PROJECT_SAVE_VERSION,
      partialize: (st) => ({
        characters: st.characters,
        selectedCharacterId: st.selectedCharacterId,
        selectedClipId: st.selectedClipId,
        kindItems: st.kindItems,
      }),
      // 저장 버전이 달라도 버리지 않는다 — 옛 저장(v1, base·directions 가 clips 에
      // 있던 통합 Character)도 통과시킨다. 실제 승격('기본 승인본 → 설정 v1')은
      // 아래 merge 의 coerceCharacters 가 한다 (카드 지시서 — 캐릭터 5개 보존).
      migrate: (persisted) => persisted as ProjectSave,
      // 저장된 모양을 그대로 믿지 않고 coerce로 닦는다 — 반쯤 깨진 옛 저장도
      // 빈 칸으로 채워 복원하고, 완전히 깨졌으면 빈 상태로 시작한다. 옛(v1)
      // 캐릭터는 같은 경로에서 새 모양으로 승격된다(멱등 — 재복원에도 안전).
      merge: (persisted, current) => ({
        ...current,
        ...mergePersisted(persisted, current),
      }),
    },
  ),
);
