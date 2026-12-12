import { create } from "zustand";
import { persist } from "zustand/middleware";

// 프로젝트 데이터 — 캐릭터·동작(클립) 상태와 저장·복원 (설계 §5·§9).
// 데이터 모델: 설계 §5 의 Character·ClipId·ClipStatus. 설계 스케치의 `base` 필드는
// clips.base 와 같은 것 — 이중 필드는 두지 않는다. 액션 계약(카드 지시서)에 따라
// 만듦 처리의 '생성 결과 경로'를 기록할 자리 generatedPath 를 하나 더 둔다.
// 저장 매체: zustand persist + localStorage 키 `studio.project` — 방식은
// workStore.ts·uiStore.ts 와 같다. vitest(node, localStorage 없음)는 이 파일의
// 순수 함수(serialize/parse·상태 전이)로 계약을 검증한다.

export type ClipId =
  | "base"
  | "directions"
  | "walk"
  | "death"
  | "sit"
  | "lie"
  | "sleep"
  | "skill";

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
};

export type Character = {
  id: string;
  name: string;
  prompt: string;
  clips: Record<ClipId, Clip>;
};

/// 동작 목록 — 순서가 곧 작업 순서다: 기본→방향→걷기. 뒤의 다섯은 '준비 중'
/// (ready: false) — 만듦·승인 기록이 생기지 않게 가드한다 (카드 AC #3).
export type ClipInfo = { id: ClipId; label: string; ready: boolean };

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

export const CLIP_IDS: ClipId[] = CLIP_CATALOG.map((c) => c.id);

/// 만듦·승인이 실제로 일어나는 동작만 — 순서가 곧 기준 한 장 전달 순서다.
export const READY_CLIP_ORDER: ClipId[] = CLIP_CATALOG
  .filter((c) => c.ready)
  .map((c) => c.id);

export function isClipReady(id: ClipId): boolean {
  return CLIP_CATALOG.find((c) => c.id === id)?.ready ?? false;
}

export function clipLabel(id: ClipId): string {
  return CLIP_CATALOG.find((c) => c.id === id)?.label ?? id;
}

// ---------------------------------------------------------------------------
// 시트 규격 상수 — 수치는 백엔드 Rust 소스에서 확인했다(주석 출처).
// ---------------------------------------------------------------------------

/// 걷기 시트 — 4행(방향) × 4열(프레임), 셀 32px.
/// 출처: src-tauri/src/t5.rs:1 "4walk LoRA의 네이티브 4×4 그리드";
/// t5.rs:595-599 frames_per_row 는 4만 허용("행당 프레임 4 기본 — 9·12 금지");
/// t5.rs:673-675 rows_n = directions.len()(= 4 — t4.rs:39 DIRECTIONS_ALL),
/// cols = frames_per_row; 셀 프리셋 16|32(t5.rs:590-592) 중 표준 32 — 설계 §6
/// 규격 프리셋 "셀 크기(32)"(docs/plans/2026-12-12_character-studio-design.md:112).
export const WALK_SHEET: SheetSpec = { rows: 4, cols: 4, cell: 32 };

/// 방향 시트 — 4행(방향별 상태) × 1열, 셀 32px. 설계 문서에는 '방향 1행×4열'로
/// 적혀 있으나 백엔드 실제 배치는 세로 4행×1열이다 — 백엔드가 정답.
/// 출처: src-tauri/src/t4.rs:605-606 "4방향 × 1셀, 행 우선 배치 → 세로 4행
/// (32px 셀 → 32×128)" + assert_eq!((sw, sh), (32, 128))(t4_sheet_is_four_state_grid,
/// 32px 셀은 t4.rs:589 run_t4 인자); 셀 프리셋 16|32(t4.rs:211-213) 중 32.
export const DIRECTIONS_SHEET: SheetSpec = { rows: 4, cols: 1, cell: 32 };

/// 기본(base) 한 장 — 시트가 아니므로 규격 없음.
export const BASE_SHEET: SheetSpec | null = null;

/// 동작별 기본 시트 규격 — 만듦 처리가 규격을 따로 안 적어줄 때의 기본값.
export function defaultSheetFor(id: ClipId): SheetSpec | null {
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

export function newCharacter(name: string, prompt: string): Character {
  return { id: makeCharacterId(), name, prompt, clips: emptyClips() };
}

/// 동작 칸을 꺼낸다 — 없는 동작이면 null (가드의 기본 재료).
function clipOf(character: Character, clipId: ClipId): Clip | null {
  return character.clips[clipId] ?? null;
}

function withClip(character: Character, clipId: ClipId, clip: Clip): Character {
  return { ...character, clips: { ...character.clips, [clipId]: clip } };
}

/// 만듦 처리 — 없음→만듦. 생성 결과 경로·시트 규격을 기록한다.
/// 가드: '준비 중' 동작은 기록을 만들지 않는다. 승인된 동작을 만듦으로 되돌리는
/// 것도 금지 — 되돌림은 버리기로만 간다 (카드 지시서).
/// 만듦 상태에서 다시 만들면(재생성) 경로·규격을 덮어쓴다 — 아직 승인 전이라 허용.
export function applyMarkGenerated(
  character: Character,
  clipId: ClipId,
  generatedPath: string,
  sheet: SheetSpec | null,
): Character {
  const clip = clipOf(character, clipId);
  if (!clip || !isClipReady(clipId) || clip.status === "approved") return character;
  return withClip(character, clipId, {
    ...clip,
    status: "generated",
    generatedPath,
    sheet: sheet ?? defaultSheetFor(clipId),
  });
}

/// 승인 — 만듦→승인. 승인본 경로·시트 규격·fps·반복을 기록한다.
/// 가드: 없음에서 바로 승인 금지(전이는 없음→만듦→승인), '준비 중' 동작 금지.
export function applyApprove(
  character: Character,
  clipId: ClipId,
  approvedPath: string,
  sheet: SheetSpec | null,
  fps: number,
  loop: LoopMode,
): Character {
  const clip = clipOf(character, clipId);
  if (!clip || !isClipReady(clipId) || clip.status !== "generated") return character;
  return withClip(character, clipId, {
    ...clip,
    status: "approved",
    approvedPath,
    sheet: sheet ?? defaultSheetFor(clipId),
    fps,
    loop,
  });
}

/// 버리기 — 만듦·승인 모두 여기로만 내려온다: 어떤 상태든 없음(빈 칸)으로.
/// 가드: '준비 중' 동작은 버릴 것이 없다.
export function applyDiscard(character: Character, clipId: ClipId): Character {
  const clip = clipOf(character, clipId);
  if (!clip || !isClipReady(clipId) || clip.status === "none") return character;
  return withClip(character, clipId, emptyClip());
}

/// 승인본 파일 경로 — 승인 전이면 null (workStore.masterPathFor 와 같은 역할).
export function approvedFilePath(
  character: Character,
  clipId: ClipId,
): string | null {
  return character.clips[clipId]?.approvedPath ?? null;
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

/// 다음 동작 찾기 (카드 지시서) — 승인한 동작의 승인본을 다음 동작의 기준 한 장으로.
/// 기본→방향→걷기 순서에서 아직 승인 안 된 첫 동작을 돌리고, 바로 앞 동작의
/// 승인본 경로를 referencePath 로 실어준다(기본 한 장). 전부 승인됐으면 null.
/// '준비 중' 동작은 절대 돌려주지 않는다.
export function nextClipFor(
  character: Character,
): { clipId: ClipId; referencePath: string | null } | null {
  for (let i = 0; i < READY_CLIP_ORDER.length; i++) {
    const id = READY_CLIP_ORDER[i];
    if (character.clips[id].status !== "approved") {
      const prev = i > 0 ? character.clips[READY_CLIP_ORDER[i - 1]] : null;
      const referencePath =
        prev && prev.status === "approved" ? prev.approvedPath : null;
      return { clipId: id, referencePath };
    }
  }
  return null;
}

// ---------------------------------------------------------------------------
// 저장·복원 — 버전을 찍고, 실패하면 빈 상태로 시작한다 (앱이 안 켜지는 일 금지).
// ---------------------------------------------------------------------------

export const PROJECT_SAVE_VERSION = 1;

/// 저장 스키마 — localStorage 키 `studio.project` 에 들어가는 모양:
/// { version: 1, characters: Character[], selectedCharacterId: string | null,
///   selectedClipId: ClipId }
export type ProjectSave = {
  version: number;
  characters: Character[];
  selectedCharacterId: string | null;
  selectedClipId: ClipId;
};

export function emptyProjectSave(): ProjectSave {
  return {
    version: PROJECT_SAVE_VERSION,
    characters: [],
    selectedCharacterId: null,
    selectedClipId: "base",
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
  };
}

function coerceCharacter(raw: unknown): Character | null {
  if (typeof raw !== "object" || raw === null) return null;
  const r = raw as Record<string, unknown>;
  if (typeof r.id !== "string" || r.id === "") return null;
  const clips = emptyClips();
  if (typeof r.clips === "object" && r.clips !== null) {
    const saved = r.clips as Record<string, unknown>;
    for (const id of CLIP_IDS) {
      if (id in saved) clips[id] = coerceClip(saved[id]);
    }
  }
  return {
    id: r.id,
    name: typeof r.name === "string" ? r.name : "",
    prompt: typeof r.prompt === "string" ? r.prompt : "",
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

/// 복원 — 어디서 깨져도 빈 상태(또는 부분 복원)를 돌려준다. throw 하지 않는다.
export function parseProject(json: string): ProjectSave {
  const empty = emptyProjectSave();
  try {
    const raw = JSON.parse(json) as Record<string, unknown>;
    if (raw === null || typeof raw !== "object") return empty;
    if (raw.version !== PROJECT_SAVE_VERSION) return empty; // 모르는 버전 — 빈 상태
    const characters = coerceCharacters(raw.characters);
    const selectedCharacterId =
      typeof raw.selectedCharacterId === "string" &&
      characters.some((c) => c.id === raw.selectedCharacterId)
        ? raw.selectedCharacterId
        : null;
    const selectedClipId = isClipId(raw.selectedClipId)
      ? raw.selectedClipId
      : empty.selectedClipId;
    return { version: PROJECT_SAVE_VERSION, characters, selectedCharacterId, selectedClipId };
  } catch {
    return empty;
  }
}

// ---------------------------------------------------------------------------
// 스토어 — 액션은 위의 순수 함수를 씌운 것뿐이다.
// ---------------------------------------------------------------------------

type ProjectState = {
  characters: Character[];
  selectedCharacterId: string | null;
  selectedClipId: ClipId;
  addCharacter: (name: string, prompt: string) => string;
  removeCharacter: (id: string) => void;
  renameCharacter: (id: string, name: string) => void;
  setCharacterPrompt: (id: string, prompt: string) => void;
  markGenerated: (
    characterId: string,
    clipId: ClipId,
    generatedPath: string,
    sheet: SheetSpec | null,
  ) => void;
  approveClip: (
    characterId: string,
    clipId: ClipId,
    approvedPath: string,
    sheet: SheetSpec | null,
    fps: number,
    loop: LoopMode,
  ) => void;
  discardClip: (characterId: string, clipId: ClipId) => void;
  selectCharacter: (id: string | null) => void;
  selectClip: (clipId: ClipId) => void;
};

export const useProjectStore = create<ProjectState>()(
  persist(
    (set) => ({
      characters: [],
      selectedCharacterId: null,
      selectedClipId: "base",
      addCharacter: (name, prompt) => {
        const character = newCharacter(name, prompt);
        set((st) => ({
          characters: [...st.characters, character],
          selectedCharacterId: character.id,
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
          characters: st.characters.map((c) =>
            c.id === id ? { ...c, prompt } : c,
          ),
        })),
      markGenerated: (characterId, clipId, generatedPath, sheet) =>
        set((st) => ({
          characters: st.characters.map((c) =>
            c.id === characterId
              ? applyMarkGenerated(c, clipId, generatedPath, sheet)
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
      discardClip: (characterId, clipId) =>
        set((st) => ({
          characters: st.characters.map((c) =>
            c.id === characterId ? applyDiscard(c, clipId) : c,
          ),
        })),
      selectCharacter: (id) => set({ selectedCharacterId: id }),
      selectClip: (clipId) => set({ selectedClipId: clipId }),
    }),
    {
      name: "studio.project",
      version: PROJECT_SAVE_VERSION,
      partialize: (st) => ({
        characters: st.characters,
        selectedCharacterId: st.selectedCharacterId,
        selectedClipId: st.selectedClipId,
      }),
      // 저장된 모양을 그대로 믿지 않고 coerce로 닦는다 — 반쯤 깨진 옛 저장도
      // 빈 칸으로 채워 복원하고, 완전히 깨졌으면 빈 상태로 시작한다.
      merge: (persisted, current) => {
        const p = (persisted ?? {}) as Partial<ProjectSave>;
        const characters = coerceCharacters(p.characters);
        const selectedCharacterId =
          typeof p.selectedCharacterId === "string" &&
          characters.some((c) => c.id === p.selectedCharacterId)
            ? p.selectedCharacterId
            : null;
        const selectedClipId = isClipId(p.selectedClipId)
          ? p.selectedClipId
          : current.selectedClipId;
        return {
          ...current,
          characters,
          selectedCharacterId,
          selectedClipId,
        };
      },
    },
  ),
);
