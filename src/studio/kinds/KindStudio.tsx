// 종류 스튜디오 컨테이너 (종류 패널화 카드) — 아이콘·타일·텍스처·VFX·소재.
//
// 캐릭터 결합물(CharacterStudio)과 같은 패턴: 이 컨테이너 하나가 선택 항목·
// 시트 그림 캐시·Kenney 검색 상태·VFX 재생 상태를 갖고, 트리(좌)·뷰포트(중앙)·
// 인스펙터(우)·하단 타임라인이 내려온 값을 보여주는 제어 컴포넌트다.
//
// 생성 폼의 invoke 명령·인자는 지워진 src/screens/{Icons,Tiles,Textures,Vfx}.tsx
// 에서 인자 그대로 옮겼다 — 두 벌로 두지 않는다(옮긴 것은 그 파일에서 지웠다).
// 생성 결과 시트는 save_result(kind: icon|tileset|texture|vfx — preview.rs
// RESULT_KINDS 화이트리스트)로 작업 폴더에 남기고 경로를 projectStore 종류
// 항목에 기록해, 앱을 다시 켜도 image_preview 로 다시 본다.
//
// 검토는 중앙 영역의 탭, 설정은 대화상자 — 두 화면의 내부는 그대로다(설계 §7).

import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useRef,
  useState,
  type ReactNode,
} from "react";
import { invoke } from "@tauri-apps/api/core";
import { initialPlayback, type Playback, type ViewOptions } from "../playback";
import {
  useProjectStore,
  type AssetKindId,
  type KindChild,
  type KindItem,
  type KindSpec,
} from "../../state/projectStore";
import { useStudio } from "../CharacterStudio";
import { logToConsole } from "../../state/consoleStore";
import type { ComfyStatus, GpuInfo, RuntimeInfo } from "../../wire";
import type { ScreenId } from "../../state/uiStore";
import { humanBytes } from "../studioLogic";

// --- 와이어 타입 — 지워진 화면들에서 인자 그대로 이식 -------------------------

/// Kenney 컨택트시트 — kenney_contact_sheet 반환 (지워진 Library.tsx 미러).
export type ContactCellWire = { index: number; path: string; name: string; x: number; y: number };
export type ContactSheetWire = {
  pngBase64: string;
  cells: ContactCellWire[];
  cols: number;
  cellSize: number;
};
/// 채택 → 복사 결과 (adopt.rs AdoptReport 미러 — 지워진 Library.tsx 미러).
export type KenneyAdoptFileWire = {
  file: string;
  source: string;
  pack: string;
  role: "primary" | "reference";
  disposition: "copied" | "unchanged";
  bytes: number;
  sha256: string;
};
export type KenneyAdoptReport = {
  files: KenneyAdoptFileWire[];
  manifestPath: string;
  copiedBytes: number;
  outRoot: string;
};

// --- 화면 상태 타입 -----------------------------------------------------------

export type KindMode = "normal" | "review" | "settings";

/** 판정 요약 — VerdictSummary 로 보인다(사람 말 + [자세히] 원문). */
export type KindVerdict = { human: string; detail: string };

/** 생성 섹션이 성공 때 컨테이너에 알리는 결과 한 건. */
export type RegisterResult = {
  kind: AssetKindId;
  name: string;
  note: string;
  path: string | null;
  spec: KindSpec | null;
  children: KindChild[];
  dataUrl: string | null;
  verdict: KindVerdict | null;
};

/** Kenney 검색 상태 묶음 — 좌(검색 폼)·중앙(격자)·우(미리보기·채택)가 공유한다. */
export type KenneyApi = {
  query: string;
  setQuery: (v: string) => void;
  roleFilter: string;
  setRoleFilter: (v: string) => void;
  styleFilter: string;
  setStyleFilter: (v: string) => void;
  packRoot: string;
  setPackRoot: (v: string) => void;
  adoptOutRoot: string;
  setAdoptOutRoot: (v: string) => void;
  sheet: ContactSheetWire | null;
  selected: Set<number>;
  mainCell: number | null;
  busy: boolean;
  message: string | null;
  onSearch: () => void;
  onCellClick: (index: number) => void;
  onAdopt: () => void;
};

type KindApi = {
  screen: ScreenId;
  onScreen: (s: ScreenId) => void;
  /** 실제로 그리는 종류 화면 — 검토·설정 중에는 마지막 종류를 유지한다. */
  kindScreen: ScreenId;
  mode: KindMode;
  closeOverlay: () => void;
  reachable: boolean;
  // 설정 대화상자 재료 — 앱(App.tsx)이 내려온 ComfyUI 상태.
  status: ComfyStatus | null;
  gpus: GpuInfo[];
  runtime: RuntimeInfo | null;
  refresh: () => Promise<void>;
  // 선택 항목·그림
  selectedItem: KindItem | null;
  selectItem: (id: string) => void;
  itemImage: string | null;
  itemLoad: "empty" | "loading" | "ready" | "missing";
  // 생성 결과 등록 — 항목을 트리에 추가하고 선택한다.
  registerResult: (r: RegisterResult) => void;
  verdictFor: (item: KindItem | null) => KindVerdict | null;
  // VFX 재생 — 중앙 뷰포트·하단 타임라인이 공유(재생 부품 재사용).
  vfxPlayback: Playback;
  onVfxPlayback: (p: Playback) => void;
  vfxView: ViewOptions;
  onVfxView: (v: ViewOptions) => void;
  kenney: KenneyApi;
};

const KindCtx = createContext<KindApi | null>(null);

export function useKindStudio(): KindApi {
  const v = useContext(KindCtx);
  if (!v) throw new Error("KindStudioProvider 안에서만 쓸 수 있다");
  return v;
}

/** 종류 화면 판정 — 검토·설정은 종류가 아니다. */
const KIND_SCREENS: ScreenId[] = ["icons", "tiles", "textures", "vfx", "library"];
export function isKindScreen(s: ScreenId): boolean {
  return KIND_SCREENS.includes(s);
}

// --- Kenney 검색 훅 — 지워진 Library.tsx KenneySection 의 상태·invoke 그대로 ---

/** DB 오류 사람 말 — 색인 부재("no such table: kenney_assets")는 환경 준비 안내로
 *  바꾼다(용어 정리 카드 20:27: 내부 오류를 사람 말로). 원문은 콘솔 [자세히]에. */
function kenneyErrorHuman(e: unknown): string {
  const raw = String(e);
  if (raw.includes("no such table")) {
    return "소재 색인이 없다 — 먼저 색인을 만들어야 한다";
  }
  if (raw.includes("unable to open database file")) {
    return "소재 색인 파일을 열 수 없다 — 앱 데이터 폴더를 확인한다";
  }
  return "문제가 생겼다 — 잠시 뒤 다시 시도한다";
}

function useKenney(): KenneyApi {
  const [query, setQuery] = useState("");
  const [roleFilter, setRoleFilter] = useState("");
  const [styleFilter, setStyleFilter] = useState("");
  const [packRoot, setPackRoot] = useState("");
  const [adoptOutRoot, setAdoptOutRoot] = useState("");
  const [sheet, setSheet] = useState<ContactSheetWire | null>(null);
  const [selected, setSelected] = useState<Set<number>>(new Set());
  const [mainCell, setMainCell] = useState<number | null>(null);
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState<string | null>(null);

  const onSearch = async () => {
    setBusy(true);
    setMessage(null);
    setSheet(null);
    setSelected(new Set());
    setMainCell(null);
    logToConsole("소재", `검색 — "${query.trim() || "전체"}"`);
    try {
      const r = await invoke<ContactSheetWire>("kenney_contact_sheet", {
        query: query.trim() || null,
        role: roleFilter.trim() || null,
        style: styleFilter.trim() || null,
        size: null,
        tileable: null,
        packRoot: packRoot.trim(),
        thumbSize: 64,
        cols: 6,
        maxCells: 24,
      });
      setSheet(r);
      logToConsole("소재", `검색 완료 — 격자에 ${r.cells.length}건`);
    } catch (e) {
      setMessage(kenneyErrorHuman(e));
      logToConsole("소재", kenneyErrorHuman(e), String(e));
    } finally {
      setBusy(false);
    }
  };

  const onCellClick = (index: number) => {
    setMainCell(index);
    setSelected((prev) => {
      const next = new Set(prev);
      if (next.has(index)) next.delete(index);
      else next.add(index);
      return next;
    });
  };

  const onAdopt = async () => {
    if (!sheet || selected.size === 0) return;
    const paths = sheet.cells.filter((c) => selected.has(c.index)).map((c) => c.path);
    try {
      const r = await invoke<KenneyAdoptReport>("kenney_adopt", {
        paths,
        packRoot: packRoot.trim(),
        outRoot: adoptOutRoot.trim() || null,
      });
      const copied = r.files.filter((f) => f.disposition === "copied").length;
      const unchanged = r.files.filter((f) => f.disposition === "unchanged").length;
      const refs = r.files.filter((f) => f.role === "reference").length;
      const text =
        `채택 완료 — 복사 ${copied}건(${humanBytes(r.copiedBytes)})` +
        (unchanged > 0 ? ` · 동일내용 스킵 ${unchanged}건` : "") +
        ` · 참조에셋 ${refs}건 · 목록: ${r.manifestPath}`;
      setMessage(text);
      logToConsole("소재", text);
    } catch (e) {
      const text = kenneyErrorHuman(e);
      setMessage(`채택 실패 — ${text}`);
      logToConsole("소재", `채택 실패 — ${text}`, String(e));
    }
  };

  return {
    query, setQuery, roleFilter, setRoleFilter, styleFilter, setStyleFilter,
    packRoot, setPackRoot, adoptOutRoot, setAdoptOutRoot,
    sheet, selected, mainCell, busy, message,
    onSearch: () => void onSearch(),
    onCellClick,
    onAdopt: () => void onAdopt(),
  };
}

// --- 컨테이너 -----------------------------------------------------------------

export function KindStudioProvider({
  screen,
  onScreen,
  status,
  gpus,
  runtime,
  refresh,
  children,
}: {
  screen: ScreenId;
  onScreen: (s: ScreenId) => void;
  status: ComfyStatus | null;
  gpus: GpuInfo[];
  runtime: RuntimeInfo | null;
  refresh: () => Promise<void>;
  children: ReactNode;
}) {
  const reachable = useStudio().reachable;
  const kindItems = useProjectStore((s) => s.kindItems);

  // 검토·설정 중에는 마지막 종류 화면을 유지한다 — 트리·인스펙터가 비지 않게.
  const [lastKind, setLastKind] = useState<ScreenId>("icons");
  useEffect(() => {
    if (isKindScreen(screen)) setLastKind(screen);
  }, [screen]);
  const kindScreen = isKindScreen(screen) ? screen : lastKind;
  const mode: KindMode = screen === "review" ? "review" : screen === "settings" ? "settings" : "normal";
  const closeOverlay = useCallback(() => onScreen(lastKind), [onScreen, lastKind]);

  // 선택 항목 — 세션 상태(다시 켜면 트리에서 다시 고른다).
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const selectedItem = useMemo(
    () => kindItems.find((i) => i.id === selectedId) ?? null,
    [kindItems, selectedId],
  );
  const selectItem = useCallback((id: string) => setSelectedId(id), []);

  // 시트 그림 캐시 — 항목 id → data URL. 생성 직후 결과를 재활용하고, 저장 파일은
  // image_preview(path, 2048)로 다시 읽는다(캐릭터 컨테이너와 같은 규칙).
  const [imageCache, setImageCache] = useState<Record<string, string>>({});
  const [itemLoad, setItemLoad] = useState<"empty" | "loading" | "ready" | "missing">("empty");
  const cacheRef = useRef(imageCache);
  cacheRef.current = imageCache;

  useEffect(() => {
    if (!selectedItem) {
      setItemLoad("empty");
      return;
    }
    const cached = cacheRef.current[selectedItem.id];
    if (cached !== undefined) {
      setItemLoad("ready");
      return;
    }
    if (!selectedItem.path) {
      setItemLoad("missing");
      return;
    }
    let live = true;
    setItemLoad("loading");
    invoke<{ data_url: string }>("image_preview", { path: selectedItem.path, maxEdge: 2048 })
      .then((w) => {
        if (!live) return;
        setImageCache((m) => ({ ...m, [selectedItem.id]: w.data_url }));
        setItemLoad("ready");
      })
      .catch(() => {
        if (live) setItemLoad("missing");
      });
    return () => {
      live = false;
    };
  }, [selectedItem?.id, selectedItem?.path]);

  // 판정 기록 — 이번 세션에서 만든 결과의 요약(항목별).
  const [verdictMap, setVerdictMap] = useState<Record<string, KindVerdict>>({});

  const registerResult = useCallback((r: RegisterResult) => {
    const item = useProjectStore
      .getState()
      .addKindItem({
        kind: r.kind,
        name: r.name,
        note: r.note,
        path: r.path,
        spec: r.spec,
        children: r.children,
      });
    setSelectedId(item);
    if (r.dataUrl) setImageCache((m) => ({ ...m, [item]: r.dataUrl as string }));
    if (r.verdict) setVerdictMap((vm) => ({ ...vm, [item]: r.verdict as KindVerdict }));
  }, []);

  const verdictFor = useCallback(
    (item: KindItem | null) => (item ? verdictMap[item.id] ?? null : null),
    [verdictMap],
  );

  // VFX 재생 — 재생 부품(Viewport·Controls·Timeline)이 공유하는 상태 하나.
  const [vfxPlayback, setVfxPlayback] = useState<Playback>(initialPlayback(0));
  const [vfxView, setVfxView] = useState<ViewOptions>({
    zoom: "fit",
    background: "checker",
    grid: null,
    onion: false,
  });
  // 항목을 바꾸면 재생을 처음부터 — 프레임 위치가 앞 항목에 남지 않게.
  useEffect(() => {
    setVfxPlayback(initialPlayback(0));
  }, [selectedItem?.id]);

  const kenney = useKenney();

  const api: KindApi = {
    screen,
    onScreen,
    kindScreen,
    mode,
    closeOverlay,
    reachable,
    status,
    gpus,
    runtime,
    refresh,
    selectedItem,
    selectItem,
    itemImage: selectedItem ? imageCache[selectedItem.id] ?? null : null,
    itemLoad,
    registerResult,
    verdictFor,
    vfxPlayback,
    onVfxPlayback: setVfxPlayback,
    vfxView,
    onVfxView: setVfxView,
    kenney,
  };

  return <KindCtx.Provider value={api}>{children}</KindCtx.Provider>;
}
