// Review 큐레이션 상태 — Zustand 스토어 (앱 상태 패턴의 기준점).
//
// sprite-gen 큐레이터(store.js·persistence.js) 계약의 React 이식:
// - 2존(시퀀스/후보풀) — 카드 위치가 곧 선택, 순수 클릭은 무동작(조작은 존 이동).
// - selected(재생 멤버십)와 order(표시 배열) 분리 — 굽기는 selected만 읽는다.
// - 저장 POST는 로드 시 받은 run_revision을 에코 → 409(revision)면 reload 안내.
// - 표시 렌즈(격자·원본화질)는 저장 금지 — 표시 전용 상태다(계약 ⑨).
// - stale 배지 3종: 미굽음 / 저장실패 배너 / 세대 드롭 행 배너.
// - 범위 밖 입력은 클램프 없이 loud reject + 화면 통지(계약 ⑮).

import { create } from "zustand";
import { invoke } from "@tauri-apps/api/core";
import { IDENTITY, isIdentityTransform, type Transform } from "./geometry";

// ── 와이어 타입 (Rust curation.rs 스냅샷·사이드카 스키마) ─────────────

export type CellSpec = { width: number; height: number };

export type Material = { role: string; label: string; source?: string | null };

export type FrameInfo = { index: number; present: boolean; hasOrig: boolean };

export type SnapshotState = {
  name: string;
  direction: string | null;
  fps: number | null;
  materials: Material[];
  total: number;
  pixelScale: number;
  frames: FrameInfo[];
};

export type AnchorResolution = {
  direction: string;
  state: string;
  index: number;
  source: "picked" | "default";
  stale?: string;
};

export type StaleAnchor = { direction: string; reason: string };

export type ContractReport = {
  base: boolean;
  refsMissing: string[];
  grid: boolean;
  sourceless: string[];
};

export type Snapshot = {
  runDir: string;
  runRevision: string;
  cell: CellSpec;
  base: string | null;
  states: SnapshotState[];
  curation: SidecarDoc | null;
  curationDropped: string[];
  anchorsStale: StaleAnchor[];
  anchors: AnchorResolution[];
  bakeStamp: BakeStamp | null;
  contract: ContractReport;
};

// 사이드카 스키마 키는 snake_case다 — Rust CurationDoc 직렬화와 같은 이름.
export type AnchorPickWire = {
  state: string;
  index: number;
  repin?: boolean;
};

export type StateEntryWire = {
  selected: number[];
  order: number[];
  deleted?: number[];
  clones?: Record<string, number>;
  unlinked?: number[];
  transforms?: Record<string, Transform>;
};

export type SidecarDoc = {
  version: number;
  kind: string;
  run_revision?: string;
  anchors?: Record<string, AnchorPickWire> | null;
  states: Record<string, StateEntryWire>;
};

export type SaveOutcome = { ok: boolean; backup: string | null };

export type SaveErrorWire = {
  code: "revision" | "busy" | "corrupt" | "rejected" | "io";
  error: string;
  busy?: boolean;
  progress?: unknown;
};

export type BakeStamp = { run_revision: string; baked_at: string };

// ── 인메모리 행 모델 ─────────────────────────────────────────────────

export type RowEntry = {
  order: number[]; // 표시 배열 (시퀀스 → 후보풀)
  sel: Set<number>; // 재생 멤버십
  transforms: Record<number, Transform>;
  archived: number[]; // 보관함 (deleted)
  clones: Record<number, number>; // 복제 idx → 원본 idx (링크)
  unlinked: Set<number>;
};

export type DialogKind =
  | { kind: "missingSelection"; rows: string[] }
  | { kind: "impossible"; message: string }
  | { kind: "confirmDefaultSave" };

export type CompareMode = "h" | "v" | "onion";

type CurationState = {
  runDir: string | null;
  snapshot: Snapshot | null;
  runRevision: string | null;
  entries: Record<string, RowEntry>;
  anchors: Record<string, { state: string; index: number; repin?: boolean }>;
  // 표시 전용 렌즈 — 사이드카에 저장하지 않는다 (계약 ⑨).
  gridOn: Record<string, boolean>;
  origOn: Record<string, boolean>;
  compareMode: CompareMode;
  activeState: string | null;
  images: Record<string, string>; // rel → data URL
  dirty: boolean;
  saving: boolean;
  saveLost: string | null; // 배지 2종 — 저장실패 배너
  revisionConflict: string | null; // 409 — reload 안내
  busyNotice: string | null;
  bakeStamp: BakeStamp | null;
  dropped: string[]; // 배지 3종 — 세대 드롭 행
  anchorsStale: StaleAnchor[];
  contract: ContractReport | null;
  dialog: DialogKind | null;
  rejects: string[]; // loud reject 화면 통지
  notice: string | null;
  selfReport: string[] | null; // 표시 계약 4요소 기동 self-report
};

type CurationActions = {
  open: (runDir: string) => Promise<void>;
  createSample: (baseDir: string) => Promise<void>;
  setActiveState: (name: string) => void;
  setCompareMode: (m: CompareMode) => void;
  toggleGrid: (name: string) => void;
  toggleOrig: (name: string) => void;
  moveToZone: (name: string, idx: number, to: "sequence" | "pool") => void;
  setTransform: (name: string, idx: number, patch: Partial<Transform>) => void;
  clearTransform: (name: string, idx: number) => void;
  pinAnchor: (direction: string, state: string, index: number) => void;
  unpinAnchor: (direction: string) => void;
  scheduleSave: () => void;
  save: () => Promise<void>;
  reloadView: () => Promise<void>;
  requestBake: () => void;
  confirmDialog: () => Promise<void>;
  dismissDialog: () => void;
  dismissRejects: () => void;
  frameUrl: (state: string, idx: number, orig: boolean) => Promise<string | null>;
};

type Store = CurationState & CurationActions;

let saveTimer: ReturnType<typeof setTimeout> | null = null;
const imageCache = new Map<string, Promise<string | null>>();

const CURATION_KIND = "assetsmith-curation";
const SCHEMA_VERSION = 1;

function coerceIndices(raw: unknown, valid: Set<number>): number[] {
  const seen = new Set<number>();
  const out: number[] = [];
  if (!Array.isArray(raw)) return out;
  for (const v of raw) {
    const i = Number(v);
    if (Number.isInteger(i) && valid.has(i) && !seen.has(i)) {
      seen.add(i);
      out.push(i);
    }
  }
  return out;
}

function seedEntries(snap: Snapshot): Record<string, RowEntry> {
  const entries: Record<string, RowEntry> = {};
  const curated = snap.curation?.states ?? {};
  for (const st of snap.states) {
    const all = st.frames.map((f) => f.index);
    const allSet = new Set(all);
    const c = curated[st.name];
    const clones: Record<number, number> = {};
    if (c?.clones) {
      for (const [k, v] of Object.entries(c.clones)) {
        const ci = Number(k);
        const src = Number(v);
        if (Number.isInteger(ci) && Number.isInteger(src) && !allSet.has(ci) && allSet.has(src)) {
          clones[ci] = src;
        }
      }
    }
    const present = new Set(st.frames.filter((f) => f.present).map((f) => f.index));
    for (const [ci, src] of Object.entries(clones)) {
      if (present.has(clones[Number(src)])) present.add(Number(ci));
    }
    const archived = coerceIndices(c?.deleted, allSet);
    const archivedSet = new Set(archived);
    const savedSel = coerceIndices(c?.selected, present).filter((i) => !archivedSet.has(i));
    const savedOrder = coerceIndices(c?.order, allSet).filter((i) => !archivedSet.has(i));
    let order: number[];
    if (savedOrder.length) {
      const seen = new Set([...savedOrder, ...archived]);
      order = [...savedOrder, ...all.filter((i) => !seen.has(i))];
    } else if (savedSel.length) {
      const inSel = new Set(savedSel);
      order = [...savedSel, ...all.filter((i) => !inSel.has(i) && !archivedSet.has(i))];
    } else {
      order = all.filter((i) => !archivedSet.has(i));
    }
    const sel = new Set(savedSel.length ? savedSel : [...present].filter((i) => !archivedSet.has(i)));
    const transforms: Record<number, Transform> = {};
    if (c?.transforms) {
      for (const [k, t] of Object.entries(c.transforms)) {
        const i = Number(k);
        if (Number.isInteger(i)) transforms[i] = { ...IDENTITY, ...t };
      }
    }
    const unlinked = new Set(
      (c?.unlinked ?? []).map(Number).filter((ci) => clones[ci] !== undefined),
    );
    entries[st.name] = { order, sel, transforms, archived, clones, unlinked };
  }
  return entries;
}

function buildPayload(s: Store): SidecarDoc {
  const states: Record<string, StateEntryWire> = {};
  for (const [name, e] of Object.entries(s.entries)) {
    const transforms: Record<string, Transform> = {};
    for (const [idx, t] of Object.entries(e.transforms)) {
      if (!isIdentityTransform(t)) transforms[idx] = t;
    }
    const entry: StateEntryWire = {
      // selected는 재생 순서(굽기 진실), order는 표시 배열 전체 — 분리 계약.
      selected: e.order.filter((i) => e.sel.has(i)),
      order: [...e.order],
    };
    if (e.archived.length) entry.deleted = [...e.archived];
    const liveClones: Record<string, number> = {};
    for (const [ci, src] of Object.entries(e.clones)) {
      if (e.order.includes(Number(ci))) liveClones[ci] = src;
    }
    if (Object.keys(liveClones).length) entry.clones = liveClones;
    const liveUnlinked = [...e.unlinked].filter((ci) => liveClones[ci] !== undefined);
    if (liveUnlinked.length) entry.unlinked = liveUnlinked;
    if (Object.keys(transforms).length) entry.transforms = transforms;
    states[name] = entry;
  }
  // anchors는 **항상 Some을 싣는다** — 해제(빈 객체)도 의도다. 낡은 핀을 그
  // 프레임에서 다시 누른 경우 repin: true가 실려 명시 재지정이 된다.
  const anchors: Record<string, AnchorPickWire> = {};
  for (const [d, p] of Object.entries(s.anchors)) {
    anchors[d] = p.repin ? { state: p.state, index: p.index, repin: true } : { state: p.state, index: p.index };
  }
  return {
    version: SCHEMA_VERSION,
    kind: CURATION_KIND,
    states,
    anchors,
    // 에코 — 로드 시 받은 세대. 낡으면 서버가 revision(409)으로 거부한다.
    run_revision: s.runRevision ?? undefined,
  };
}

function hasAnyDecision(s: Store): boolean {
  for (const e of Object.values(s.entries)) {
    if (e.archived.length || e.clones && Object.keys(e.clones).length) return true;
    const defaultAll = e.order.length === e.sel.size;
    if (!defaultAll) return true;
    for (const t of Object.values(e.transforms)) if (!isIdentityTransform(t)) return true;
  }
  return Object.keys(s.anchors).length > 0;
}

/** 변형 입력의 허용 범위 — UI가 만드는 값의 상한. 범위 밖은 클램프 없이
 * loud reject(계약 ⑮) — 값 고쳐쓰기는 굽기와 프리뷰의 갈림을 숨긴다. */
const TRANSFORM_LIMITS = {
  rotate: [-360, 360],
  scale: [0.1, 8],
  shift: [-512, 512], // dx/dy 셀 픽셀
  shear: [-1, 1],
};

function loudReject(patch: Partial<Transform>, cell: CellSpec): string | null {
  const cap = Math.max(cell.width, cell.height) * 4;
  const limits = {
    rotate: TRANSFORM_LIMITS.rotate,
    scale: TRANSFORM_LIMITS.scale,
    dx: [-cap, cap],
    dy: [-cap, cap],
    shx: TRANSFORM_LIMITS.shear,
    shy: TRANSFORM_LIMITS.shear,
  } as const;
  for (const [k, v] of Object.entries(patch)) {
    if (typeof v !== "number" || !Number.isFinite(v)) {
      return `${k}: 수가 아닌 값은 거부 — 조용히 고치지 않는다`;
    }
    const [lo, hi] = limits[k as keyof typeof limits] ?? [-Infinity, Infinity];
    if (v < lo || v > hi) {
      return `${k}=${v}: 허용 범위 [${lo}, ${hi}] 밖 — 클램프하지 않고 거부한다`;
    }
  }
  // dx/dy는 정수만 — 2.5px 이동은 프리뷰(NODE rounding)와 굽기가 갈린다.
  if (patch.dx !== undefined && !Number.isInteger(patch.dx)) return `dx=${patch.dx}: 셀 픽셀은 정수다`;
  if (patch.dy !== undefined && !Number.isInteger(patch.dy)) return `dy=${patch.dy}: 셀 픽셀은 정수다`;
  return null;
}

export const useCuration = create<Store>((set, get) => ({
  runDir: null,
  snapshot: null,
  runRevision: null,
  entries: {},
  anchors: {},
  gridOn: {},
  origOn: {},
  compareMode: "h",
  activeState: null,
  images: {},
  dirty: false,
  saving: false,
  saveLost: null,
  revisionConflict: null,
  busyNotice: null,
  bakeStamp: null,
  dropped: [],
  anchorsStale: [],
  contract: null,
  dialog: null,
  rejects: [],
  notice: null,
  selfReport: null,

  async open(runDir) {
    const snap = await invoke<Snapshot>("curation_open", { runDir });
    const entries = seedEntries(snap);
    const gridOn: Record<string, boolean> = {};
    const origOn: Record<string, boolean> = {};
    for (const st of snap.states) {
      gridOn[st.name] = false; // 표시 렌즈 기본 OFF — 저장 안 된다
      origOn[st.name] = false;
    }
    const anchors: Record<string, { state: string; index: number; repin?: boolean }> = {};
    if (snap.curation?.anchors) {
      for (const [d, p] of Object.entries(snap.curation.anchors)) {
        anchors[d] = { state: p.state, index: p.index };
      }
    }
    // 표시 계약 4요소 self-report (기동 1회) — '데이터가 있는데 누뷰에 없으면
    // 깨진 뷰다': 베이스 참조 행·생성재료 칩·픽셀 격자·원본화질.
    const c = snap.contract;
    const report = [
      `베이스 참조 행: ${c.base ? "충족" : "미충족(베이스 없음)"}`,
      `생성재료 칩: ${c.refsMissing.length === 0 ? "충족" : `미충족(${c.refsMissing.join(", ")})`}`,
      `픽셀 격자: ${c.grid ? "충족" : "미충족(격자 측정 실패)"}`,
      `원본화질: ${c.sourceless.length === 0 ? "충족" : `부분(원본 쌍둥이 없음: ${c.sourceless.join(", ")})`}`,
    ];
    set({
      runDir,
      snapshot: snap,
      runRevision: snap.runRevision,
      entries,
      anchors,
      gridOn,
      origOn,
      activeState: snap.states[0]?.name ?? null,
      dropped: snap.curationDropped,
      anchorsStale: snap.anchorsStale,
      contract: c,
      dirty: false,
      revisionConflict: null,
      saveLost: null,
      bakeStamp: snap.bakeStamp, // 재시작 후에도 미굽음 배지의 진실이 유지된다
      dialog: null,
      rejects: [],
      notice: null,
      selfReport: report,
      images: {},
    });
  },

  async createSample(baseDir) {
    const runDir = await invoke<string>("sample_run_create", { baseDir });
    await get().open(runDir);
  },

  setActiveState(name) {
    set({ activeState: name });
  },

  setCompareMode(m) {
    set({ compareMode: m });
  },

  toggleGrid(name) {
    set((s) => ({ gridOn: { ...s.gridOn, [name]: !s.gridOn[name] } }));
  },

  toggleOrig(name) {
    const snap = get().snapshot;
    if (!snap) return;
    const st = snap.states.find((x) => x.name === name);
    if (!st?.frames.some((f) => f.hasOrig)) {
      // 원본 쌍둥이가 없는 행 — 미러 없는 기능은 원본+경고다(계약 ⑪).
      set({ notice: `${name}: 원본 화질 쌍둥이(.orig)가 없다 — 스냅 화질로 표시한다` });
      return;
    }
    set((s) => ({ origOn: { ...s.origOn, [name]: !s.origOn[name] } }));
  },

  /** 존 이동 = 선택 변경. 순수 클릭은 무동작(2존 계약 ⑫) — 이동은 명시 버튼. */
  moveToZone(name, idx, to) {
    set((s) => {
      const e = s.entries[name];
      if (!e) return {};
      const sel = new Set(e.sel);
      if (to === "sequence") sel.add(idx);
      else sel.delete(idx);
      return {
        entries: { ...s.entries, [name]: { ...e, sel } },
        dirty: true,
        notice: null,
      };
    });
    get().scheduleSave();
  },

  setTransform(name, idx, patch) {
    const s = get();
    const cell = s.snapshot?.cell ?? { width: 64, height: 64 };
    const problem = loudReject(patch, cell);
    if (problem) {
      // 범위 밖 — 클램프 아닌 loud reject + 화면 통지 (계약 ⑮).
      set({ rejects: [...s.rejects.slice(-4), problem] });
      return;
    }
    set((cur) => {
      const e = cur.entries[name];
      if (!e) return {};
      const t = { ...IDENTITY, ...e.transforms[idx], ...patch };
      return {
        entries: { ...cur.entries, [name]: { ...e, transforms: { ...e.transforms, [idx]: t } } },
        dirty: true,
      };
    });
    get().scheduleSave();
  },

  clearTransform(name, idx) {
    set((cur) => {
      const e = cur.entries[name];
      if (!e) return {};
      const transforms = { ...e.transforms };
      delete transforms[idx];
      return {
        entries: { ...cur.entries, [name]: { ...e, transforms } },
        dirty: true,
      };
    });
    get().scheduleSave();
  },

  /** 앵커 핀 — 기본값은 재생 첫 인스턴스(뷰가 resolve한다). stale 핀을 그
   * 프레임에서 다시 누르면 **명시 repin**만이 푸는 길이다(계약 ⑭). */
  pinAnchor(direction, state, index) {
    set((s) => {
      const pick = s.anchors[direction];
      const stale = s.anchorsStale.some((a) => a.direction === direction);
      if (pick && pick.state === state && pick.index === index) {
        if (stale) {
          // 낡은 핀 재클릭 = 명시 재지정 — 새 지문을 받는 유일한 경로.
          return {
            anchors: { ...s.anchors, [direction]: { state, index, repin: true } },
            dirty: true,
          };
        }
        const next = { ...s.anchors };
        delete next[direction];
        return { anchors: next, dirty: true };
      }
      return { anchors: { ...s.anchors, [direction]: { state, index } }, dirty: true };
    });
    get().scheduleSave();
  },

  unpinAnchor(direction) {
    set((s) => {
      const next = { ...s.anchors };
      delete next[direction];
      return { anchors: next, dirty: true };
    });
    get().scheduleSave();
  },

  scheduleSave() {
    if (saveTimer) clearTimeout(saveTimer);
    set({ notice: "편집 중…" });
    saveTimer = setTimeout(() => void get().save(), 250);
  },

  async save() {
    const s = get();
    if (!s.runDir || s.saving) return;
    // 기본값 저장 계약 — 아무 결정도 없는 사이드카는 승인 후 저장한다
    // (대화 상자 3종 중 '기본값 저장?').
    if (!hasAnyDecision(s) && !s.dialog) {
      set({ dialog: { kind: "confirmDefaultSave" } });
      return;
    }
    set({ saving: true });
    try {
      const payload = buildPayload(get());
      await invoke<SaveOutcome>("curation_save", { runDir: s.runDir, payload });
      set({
        saving: false,
        dirty: false,
        notice: "저장됨",
        saveLost: null,
      });
    } catch (err) {
      const e = err as SaveErrorWire;
      if (e?.code === "revision") {
        // 409 계약 — 조용한 덮어쓰기 금지, reload 안내 (대화 상자: 불가 질문).
        set({
          saving: false,
          revisionConflict: e.error,
          dialog: { kind: "impossible", message: e.error },
        });
      } else if (e?.code === "busy") {
        set({ saving: false, busyNotice: e.error, notice: `저장 보류 — ${e.error}` });
      } else {
        // 배지 2종 — 저장실패 배너 (작은 상태줄만으론 못 본다).
        set({
          saving: false,
          saveLost: `${e?.error ?? String(err)}`,
        });
      }
    }
  },

  async reloadView() {
    const dir = get().runDir;
    if (!dir) return;
    await get().open(dir);
    set({ notice: "뷰를 다시 불러왔다 — 현재 세대 기준" });
  },

  /** 굽기 요청 — 누락 선택 질문(대화 상자 1종)을 거쳐 실제 굽기는 호출부가
   * 수행한다(unity_generate_deliverable — selected만 읽는 소비자). */
  requestBake() {
    const s = get();
    const empty = Object.entries(s.entries)
      .filter(([, e]) => e.sel.size === 0)
      .map(([name]) => name);
    if (empty.length) {
      set({ dialog: { kind: "missingSelection", rows: empty } });
      return;
    }
    void s.save();
  },

  async confirmDialog() {
    const d = get().dialog;
    set({ dialog: null });
    if (!d) return;
    if (d.kind === "confirmDefaultSave") {
      // 승인됐다 — 이번엔 검증 없이 저장한다.
      const s = get();
      if (!s.runDir) return;
      set({ saving: true });
      try {
        const payload = buildPayload(get());
        await invoke<SaveOutcome>("curation_save", { runDir: s.runDir, payload });
        set({ saving: false, dirty: false, notice: "저장됨 (기본값)", saveLost: null });
      } catch (err) {
        set({ saving: false, saveLost: String(err) });
      }
      return;
    }
    if (d.kind === "missingSelection") {
      // 빈 행을 빈 행으로 굽는 것을 승인 — 저장을 민다.
      await get().save();
      return;
    }
    if (d.kind === "impossible") {
      await get().reloadView();
    }
  },

  dismissDialog() {
    set({ dialog: null });
  },

  dismissRejects() {
    set({ rejects: [] });
  },

  async frameUrl(state, idx, orig) {
    const rel = orig
      ? `frames/${state}/orig/frame-${idx}.png`
      : `frames/${state}/frame-${idx}.png`;
    const cached = get().images[rel];
    if (cached) return cached;
    if (!imageCache.has(rel)) {
      imageCache.set(
        rel,
        invoke<string>("curation_frame", { runDir: get().runDir, rel }).catch(() => null),
      );
    }
    const url = await imageCache.get(rel)!;
    if (url) set((s) => ({ images: { ...s.images, [rel]: url } }));
    return url;
  },
}));
