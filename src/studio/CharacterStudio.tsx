// 캐릭터 스튜디오 결합 컨테이너 (결합 카드).
//
// 재생·보기 상태, 후보 띠, 내보낸 파일 목록, 생성·승인·내보내기
// 흐름을 이 컨테이너 하나가 갖는다(설계 §4 — "재생 상태는 하나"). 콘솔 기록은
// 예외 — 앱 수준 스토어(consoleStore)가 갖고 종류 화면과 같은 목록을 쓴다.
// Viewport·
// Timeline·ViewportControls·Inspector·ProjectTree·BottomPanel 은 여기서
// 내려온 값을 보여주는 제어 컴포넌트다. 문자열 상태·invoke 인자·명령 이름은
// 지워진 src/screens/Character.tsx 에서 인자 그대로 옮겼다 — 두 벌로 두지
// 않는다(옮긴 것은 그 파일에서 지웠다).
//
// 우측 인스펙터와 좌측 '방법' 탭은 같은 동작 선택을 공유한다(METHOD_CLIP).
// 생성은 ComfyUI 가 꺼져 있으면 막고 한 줄로 안내한다(설계 §8).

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
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { revealItemInDir } from "@tauri-apps/plugin-opener";
import { Viewport } from "./Viewport";
import { ViewportControls } from "./ViewportControls";
import { MaskTool } from "./MaskTool";
import type { MaskResult } from "./mask";
import {
  frameCount,
  initialPlayback,
  type Playback,
  type SheetSpec,
  type ViewOptions,
} from "./playback";
import {
  CLIP_SLOT_IDS,
  DEFAULT_CLIP_FPS,
  DEFAULT_LOOP,
  DIRECTIONS_SHEET,
  WALK_SHEET,
  clipLabel,
  clipSlot,
  emptyClip,
  useProjectStore,
  type ClipId,
  type ClipSlotId,
  type ViewName,
} from "../state/projectStore";
import {
  approvalTransition,
  defaultExportCell,
  effectiveSeed,
  type BatchInputs,
  exportFailedNote,
  exportPlan,
  exportSavedNote,
  firstLine,
  gateVerdictText,
  initialPlaybackFor,
  isBatchCount,
  kindForClip,
  maskIsFresh,
  PROMPT_REQUIRED_MESSAGE,
  promptReady,
  referenceFillMessage,
  regenDenoise,
  regenPrompt,
  seedBadge,
  t4ProgressText,
  validExportCellSizes,
  walkHdProgressText,
  type ExportCell,
  type RegenStrength,
  type WalkHdProgress,
} from "./studioLogic";
import { useConsoleStore } from "../state/consoleStore";
import { useInspectorStore, type BigView, type SheetCell } from "../state/inspectorStore";
import { cellTarget, SHEET_VIEW_LABEL } from "./sheetLogic";
import { sheetCellSlot } from "./ideationFlow";
import { maskApplied, maskAfterApprove, maskOnSelectionChange, maskVisible } from "./maskFlow";
import { SheetView } from "./SheetView";
import type { GridCell } from "./CandidateGrid";
import { canRunSteps } from "../state/workStore";
import { dimsFor, useGenerationSettings } from "../components/GenerationSettings";
import { MethodsRow } from "../components/MethodCard";
import { ProgressBar } from "../components/ProgressBar";
import { BASE_DIMS, CLIP_METHOD, METHOD_CLIP } from "./studioLogic";
import type { ComfyProgress, GenResult, RegenReportWire, T4SingleResult } from "../wire";
import type { ScreenId } from "../state/uiStore";

// --- 와이어 타입 — 지워진 캐릭터 화면에서 인자 그대로 이식 -------------------

type T4GateWire = { direction: string; detected: string; verdict: string };
type T4CutResultWire = {
  direction: string;
  status: "success" | "failed";
  reference?: string | null;
  seed?: number | null;
  attempts: number;
  reason?: string | null;
};
type T4ReportWire = {
  results: T4CutResultWire[];
  gates: T4GateWire[];
  shared_palette_size: number;
  success_count: number;
  /// 성공 컷의 실제 생성 시드 — 방향 순서 ('시트 후보 시드 노출' 카드).
  seeds: number[];
  cell_size: number;
  sheet_png_base64?: string | null;
};
type T4Progress = { stage: number; direction: string; phase: string };
/** 걷기 HD(walk_generate_hd_sheet) — 카드 '걷기 프레임 고해상도'. 프레임별
 *  상태·뼈대 잉크(‰)가 전부 남는다(조용한 누락 금지 — 실패도 기록). 구 t5
 *  4walk 경로의 와이어는 폴백 존치(백엔드 t5_generate_walksheet)와 함께
 *  백엔드가 소유한다 — 프론트는 걷기 HD 본대만 안다. */
type WalkHdFrameWire = {
  direction: string;
  index: number;
  status: "success" | "failed";
  ink_permille: number;
  seed?: number | null;
  attempts: number;
  reason?: string | null;
};
type WalkHdWire = {
  rows: {
    direction: string;
    verdict: string;
    max_pair_diff: number;
    motion_presence: number;
    gait_warn: boolean;
    still_warn: boolean;
  }[];
  registration: { direction: string; max_upper_drift_px: number }[];
  frames: WalkHdFrameWire[];
  skeleton_source: string;
  shared_palette_size: number;
  frames_success: number;
  /// 성공 프레임의 실제 생성 시드 — 프레임 순서 ('시트 후보 시드 노출' 카드).
  seeds: number[];
  cell_size: number;
  generation_ms?: number | null;
  sheet_png_base64?: string | null;
};
// 내보내기 축소(export_scaled_deliverable) — 셀별 매트 보고 + 게이트 스위트.
type ExportCellWire = {
  matte: {
    removed_pct: number;
    over_removal_fallback: boolean;
    low_removal_warning: boolean;
    native_alpha: boolean;
    key_selection: string | null;
  };
  pruned_blobs: number;
  preview_png_base64: string;
  fallback_kept_original: boolean;
};
type GateOutcomeWire = {
  gate: string;
  verdict: unknown;
  action: string | null;
  detail: string;
};
type ExportScaledWire = {
  source_cell: number;
  cell_size: number;
  cells: ExportCellWire[];
  warnings: string[];
  palette_size: number;
  sheet_png_base64: string;
  sheet_meta_yaml: string;
  manifest_json: string;
  gate_outcomes: GateOutcomeWire[];
};
/** 매트 미리보기 — 게이트 전 육안 확인 지점(보강 2). HD 해상도 상태를 보인다. */
type MattePreview = { cells: ExportCellWire[]; warnings: string[] };

// --- 화면 상태 타입 -----------------------------------------------------------

/** 콘솔 한 줄 — 앱 수준 스토어(consoleStore)가 소유한다. 종류 화면과 같은 목록. */
export type ConsoleEntry = import("../state/consoleStore").ConsoleEntry;
export type Candidate = { id: string; dataUrl: string; label: string; seed: number | null };
/** 내보내기 목록 한 줄 — path 는 납품 묶음 폴더(<출력>/<라벨>/curated), bytes 는
 *  3파일 합계, target 에 대상·파일 수를 사람 말로 실어 BottomPanel 이 그대로 보인다. */
export type ExportEntry = { id: number; path: string; bytes: number; at: number; target: string };
type Verdict = { human: string; detail: string };

// --- 컨테이너가 갖는 상태와 내려보내는 API -----------------------------------

export type StudioApi = {
  reachable: boolean;
  // 재생·보기 — 하나의 상태(Viewport·Timeline·Controls 가 공유한다)
  playback: Playback;
  onPlayback: (p: Playback) => void;
  view: ViewOptions;
  onView: (v: ViewOptions) => void;
  // 뷰포트 시트 — 승인본(없으면 마지막 후보), 규격은 동작 칸의 것
  image: string | null;
  spec: SheetSpec;
  statusLine: string;
  // 마스크 도구 — '기본' 승인본 위에서 다시 그릴 부분을 고른다(설계 §13.2).
  // 결과(maskPng·넓이 %)는 '다시 그리기' 섹션이 쓴다. maskForPath 는 마스크를
  // 올린 승인본 경로 — 승인본이 바뀌면 마스크가 오래된 것으로 안내한다(Case 55).
  maskOpen: boolean;
  openMaskTool: () => void;
  closeMaskTool: () => void;
  maskResult: MaskResult | null;
  setMaskResult: (r: MaskResult | null) => void;
  maskForPath: string | null;
  setMaskForPath: (p: string | null) => void;
  // 다시 그리기(부분 재생성) — 마스크 칠한 부분만 후보로 만들고, 고른 후보를
  // 새 승인본으로 승인한다(원본 승인본은 파일로 남는다).
  regeneratePart: (args: { partPrompt: string; strength: RegenStrength; count: number; seedText: string; lockSeed?: boolean }) => void;
  approveRegen: () => void;
  discardRegenCandidate: () => void;
  // 후보 띠 — 이번 작업에서 나온 결과(클릭하면 크게 본다)
  candidates: Candidate[];
  selectedCandidateId: string | null;
  selectCandidate: (id: string | null) => void;
  // 프로젝트 데이터(projectStore 위임)
  character: ReturnType<typeof useProjectStore.getState>["characters"][number] | null;
  /// (과도기) 8-칸 주소 — base·directions 는 정의 슬롯이다(clipSlot 보기).
  clipId: ClipSlotId;
  /// 동작 선택 — 동작 패널(inspector 대상 'clip')도 함께 연다.
  selectClip: (id: ClipSlotId) => void;
  /// 시트 칸의 만들기 슬롯 동기 — 인스펙터 대상(시트 칸)은 그대로 두고
  /// projectStore 의 선택(후보 띠·기준 경로·승인의 키)만 그 칸의 슬롯으로
  /// 맞춘다 ('착상·시트 흐름' 카드 — 칸에서 만들기가 열린다).
  syncSheetCellSlot: (cell: SheetCell) => void;
  /// 시트 칸 열기 — 머리글 탭 클릭이 뷰포트 칸 클릭과 같은 전환으로 가게 하는
  /// 통로('시트 칸 머리글을 탭으로' 카드): setTarget(cellTarget(cell)).
  openSheetCell: (cell: SheetCell) => void;
  /// 큰 보기 — 후보를 크게 보는 동안 '무엇을 크게 보는지'('크게 보기에 피드백'
  /// 카드). 후보 띠·패널 후보 클릭이 설정하고, 뷰포트 배지·칸 강조가 읽는다.
  bigView: BigView | null;
  setBigView: (bigView: BigView | null) => void;
  /// 시트 칸 하나만 다시 그리기 ('앞 뷰 칸에서 이 뷰만 다시 그리기' 카드) —
  /// t4_direction_single(기준 한 장 + Direction 1개 → 1024² 1장)을 invoke 하고
  /// 결과를 후보 띠에 넣어 선택·큰 보기까지 남긴다. 반환: 후보 id·실제 생성 시드.
  generateSingleView: (args: {
    view: ViewName;
    referencePath: string;
    characterPrompt: string;
  }) => Promise<{ candidateId: string; seed: number }>;
  /// 단일 방향 생성 중 — 뷰 패널 단추가 컨테이너 만들기 상태와 별도로 잠긴다.
  singleBusy: boolean;
  /// 단일 방향 승인 — save_result 로 기록한 뒤 뷰 1칸만 교체한다(방향 시트 4칸
  /// 채움과 갈라 놓는다). 승인 단추의 바쁨 상태도 컨테이너가 갖는다.
  approveSingleView: (args: { characterId: string; view: ViewName; dataUrl: string }) => Promise<void>;
  /// 배치 그리드의 자리표시 칸 ('후보 그리드' 카드) — 현재 칸(clipKey)의 진행
  /// 상태만 담는다(단일 통일 — 칸마다 별도 금지와 같은 원칙).
  batchCells: { clipKey: string; cells: GridCell[] } | null;
  /// 배치 만들기 — 후보 수(1·2·4·6·8)만큼 comfy_generate 를 병렬 호출한다
  /// (invoke 계약 불변 — 1회 1장). 완료 순서는 섞일 수 있다: 칸 식별은 후보 id.
  generateBatch: (args: {
    negative: string;
    seedText: string;
    lockSeed?: boolean;
    batch: BatchInputs;
    referencePath: string;
    count: number;
  }) => void;
  /// 후보 하나만 세션 목록에서 제외한다(파일 개념 아님 — 보존 정책). 승인 경로는
  /// 불변: 선택 중이던 후보면 선택·큰 보기도 함께 내린다.
  discardCandidate: (candidateId: string) => void;
  setViewImage: (characterId: string, view: ViewName, imagePath: string) => void;
  selectCharacter: (id: string) => void;
  updatePrompt: (text: string) => void;
  /// 필요 동작 목록 기록 — 정의(definition.requiredClips)에 쓴다(정의 패널).
  setRequiredClips: (characterId: string, clips: ClipId[]) => void;
  /// 설정 확정 ('확정·동작·내보내기' 카드) — 버전 승격(v1→v2)·팔레트 고정.
  confirmDefinition: (characterId: string) => void;
  addCharacter: (name: string) => void;
  verified: Record<string, boolean>;
  /** 트리 '파일 없음' 판정 — isApprovedFileMissing 에 연결하는 파일 존재 술어. */
  verifiedExists: (path: string) => boolean;
  // 만들기
  methodId: string;
  setMethodId: (id: string) => void;
  referencePath: string;
  setReferencePath: (v: string) => void;
  genBusy: boolean;
  approveBusy: boolean;
  progress: ComfyProgress | null;
  stageText: string | null;
  verdict: Verdict | null;
  lastResult: Candidate | null;
  generate: (args: {
    negative: string;
    seedText: string;
    lockSeed?: boolean;
    /// 착상 폼 배치 지문 — 성공 시 lastBatch 로 남겨 무의미 배치 경고가 비교한다
    /// ('변형 2단계' 카드). 시트 칸의 4방향 생성은 배치 비교가 없어 생략한다.
    batch?: BatchInputs;
  }) => void;
  /// 마지막 생성의 배치 지문 — 착상 폼의 무의미 배치 경고가 비교한다(세션 상태).
  lastBatch: BatchInputs | null;
  approve: () => void;
  discard: () => void;
  // 내보내기 — 출력 폴더(비우면 앱 데이터 작업 폴더)·동작 속도(동작 칸 기록값)
  exportDir: string;
  setExportDir: (v: string) => void;
  setClipFps: (fps: number) => void;
  exportBusy: boolean;
  exportUnity: () => void;
  /** 마지막 내보내기 결과 한 줄 — 단추 옆에 바로 보인다(콘솔만 보면 조용한 실패가 된다). */
  exportNote: { kind: "ok" | "error"; text: string } | null;
  exportList: ExportEntry[];
  reveal: (path: string) => void;
  // 내보내기 축소(카드 '내보내기 축소 규격') — 셀 크기 선택(기본 32, 기존 계약)
  exportCellSize: number;
  setExportCellSize: (v: number) => void;
  // 매트 미리보기 — 게이트 전 육안 확인 지점(보강 2): HD 상태로 보고 판정한다.
  matteBusy: boolean;
  mattePreview: MattePreview | null;
  runMattePreview: () => void;
  // 콘솔
  consoleList: ConsoleEntry[];
  log: (target: string, result: string, detail?: string) => void;
};

/// 컨텍스트 — 결합 상태 하나. 렌더 전환 테스트(Inspector.test.tsx)가 같은 값을
/// props 로 직접 꽂아 본다(InspectorView) — zustand 없이 순수 렌더를 증명하는 자리.
export const StudioCtx = createContext<StudioApi | null>(null);

export function useStudio(): StudioApi {
  const v = useContext(StudioCtx);
  if (!v) throw new Error("StudioProvider 안에서만 쓸 수 있다");
  return v;
}

// --- 컨테이너 -----------------------------------------------------------------

export function StudioProvider({ reachable, children }: { reachable: boolean; children: ReactNode }) {
  const characters = useProjectStore((s) => s.characters);
  const selectedCharacterId = useProjectStore((s) => s.selectedCharacterId);
  const selectedClipId = useProjectStore((s) => s.selectedClipId);
  // 큰 보기 ('크게 보기에 피드백' 카드) — 후보 클릭(후보 띠·패널)이 남긴 표시 상태.
  const bigView = useInspectorStore((st) => st.bigView);
  // 단일 방향 생성 중 — 뷰 패널 단추가 컨테이너 만들기 상태와 별도로 잠긴다
  // ('앞 뷰 칸에서 이 뷰만 다시 그리기' 카드).
  const [singleBusy, setSingleBusy] = useState(false);
  const character = useMemo(
    () => characters.find((c) => c.id === selectedCharacterId) ?? null,
    [characters, selectedCharacterId],
  );
  const clipId = selectedClipId;
  // (정의/파생 분리 — 과도기) base·directions 는 정의에서 풀어 읽는다(clipSlot 보기).
  // 이 컨테이너의 만들기·승인 흐름 재건은 다음 카드('선택 기반 인스펙터 껍데기') 몫.
  const clip = character ? clipSlot(character, clipId) : null;
  const clipKey = character ? `${character.id}:${clipId}` : "";

  // 재생·보기 상태 — 부모(이 컨테이너)만이 갖는다.
  const [playback, setPlayback] = useState<Playback>(initialPlayback(0));
  const [view, setView] = useState<ViewOptions>({ zoom: "fit", background: "checker", grid: null, onion: false });

  // 마스크 도구 상태 — 일회성 도구라 캐릭터 데이터에 저장하지 않는다(지시서).
  // 편집 결과(maskPng·넓이 %)만 컨텍스트에 남겨 '다시 그리기' 섹션이 쓴다.
  // maskForPath — 마스크를 올린 승인본 경로(신선도 판정).
  const [maskOpen, setMaskOpen] = useState(false);
  const [maskResult, setMaskResult] = useState<MaskResult | null>(null);
  const [maskForPath, setMaskForPath] = useState<string | null>(null);
  // 직전 캐릭터 — 자국 유지 판정(maskFlow.maskOnSelectionChange)이 캐릭터 변경만
  // 소거하고 같은 캐릭터의 칸 왕복은 유지한다(왕복마다 지우면 이 카드 결함 재현).
  const prevCharacterRef = useRef<string | null>(null);

  // 후보 — 이번 세션에서 만든 결과(클릭하면 크게 본다).
  const [candidatesMap, setCandidatesMap] = useState<Record<string, Candidate[]>>({});
  const [selectedCandidateId, setSelectedCandidateId] = useState<string | null>(null);
  const candidates = candidatesMap[clipKey] ?? [];
  const lastResult = candidates.length > 0 ? candidates[candidates.length - 1] : null;
  const selectedCandidate = candidates.find((c) => c.id === selectedCandidateId) ?? null;

  // 승인본 불러오기 — image_preview(path, 2048).
  const [approvedImage, setApprovedImage] = useState<string | null>(null);
  const [loadState, setLoadState] = useState<"empty" | "loading" | "ready" | "missing">("empty");
  const [verified, setVerified] = useState<Record<string, boolean>>({});
  const verifiedRef = useRef<Record<string, boolean>>({});
  const markVerified = useCallback((p: string, ok: boolean) => {
    if (verifiedRef.current[p] === ok) return;
    verifiedRef.current = { ...verifiedRef.current, [p]: ok };
    setVerified(verifiedRef.current);
  }, []);
  const fileExists = useCallback((p: string) => verifiedRef.current[p] === true, []);

  // 기준 한 장 — 동작별 입력(기본은 레퍼런스, 방향·걷기는 기본 한 장 경로).
  const [referenceMap, setReferenceMap] = useState<Record<string, string>>({});
  const referencePath = referenceMap[clipKey] ?? "";

  // 만들기 흐름 상태.
  const [genBusy, setGenBusy] = useState(false);
  const [approveBusy, setApproveBusy] = useState(false);
  const [exportBusy, setExportBusy] = useState(false);
  const [progress, setProgress] = useState<ComfyProgress | null>(null);
  const [stageText, setStageText] = useState<string | null>(null);
  const [verdictMap, setVerdictMap] = useState<Record<string, Verdict>>({});
  const verdict = verdictMap[clipKey] ?? null;
  const [genSettings] = useGenerationSettings();

  // 내보내기·콘솔.
  const [exportList, setExportList] = useState<ExportEntry[]>([]);
  // 마지막 내보내기 결과 한 줄 — 내보내기 단추 옆에 보인다. 콘솔에만 남기면 단추를
  // 눌러도 아무 일이 없어 보인다(실앱 확인: 상대 경로 거절이 콘솔에만 있었다).
  const [exportNote, setExportNote] = useState<{ kind: "ok" | "error"; text: string } | null>(null);
  // 콘솔은 앱 수준 스토어 — 종류 화면과 같은 목록, 화면을 바꿔도 남는다(§4.4).
  const consoleList = useConsoleStore((s) => s.entries);
  const log = useConsoleStore((s) => s.log);
  const beginDirect = useConsoleStore((s) => s.beginDirect);
  const endDirect = useConsoleStore((s) => s.endDirect);
  // 출력 폴더 — 비워 두면 앱 데이터 작업 폴더(save_unity_deliverable 기본 규칙).
  // 값은 앱을 꺼도 살아 있다(localStorage studio.export).
  const [exportDir, setExportDirState] = useState<string>(() => {
    try {
      return localStorage.getItem("studio.export") ?? "";
    } catch {
      return "";
    }
  });
  const setExportDir = useCallback((v: string) => {
    setExportDirState(v);
    try {
      localStorage.setItem("studio.export", v);
    } catch {
      // localStorage 막힘(사생활 모드 등) — 세션 안에서만 유지된다.
    }
  }, []);
  // 내보내기 셀 크기 — 기본 32(기존 계약: PPU 32). 선택은 앱을 꺼도 살아 있다
  // (localStorage studio.exportCell). 고른 값이 지금 규격에서 정수로 나눠
  // 떨어지지 않으면 내보내기·미리보기가 규격 기본값으로 부리한다(속이지 않고
  // 콘솔에 기록).
  const [exportCellSize, setExportCellSizeState] = useState<number>(() => {
    try {
      const v = Number(localStorage.getItem("studio.exportCell"));
      return Number.isFinite(v) && v > 0 ? v : 32;
    } catch {
      return 32;
    }
  });
  const setExportCellSize = useCallback((v: number) => {
    setExportCellSizeState(v);
    try {
      localStorage.setItem("studio.exportCell", String(v));
    } catch {
      // localStorage 막힘 — 세션 안에서만 유지된다.
    }
  }, []);
  // 매트 미리보기 — 승인본 HD 셀의 배경 제거·유령 잘라내기 결과를 게이트 전에
  // 눈으로 확인하는 지점(카드 보강 2: 파편·유령은 썸네일이 아니라 원본 해상도
  // 열람으로 판정한다 — Case 72 교훈).
  const [matteBusy, setMatteBusy] = useState(false);
  const [mattePreview, setMattePreview] = useState<MattePreview | null>(null);
  // 동작 속도 (정정 3건) — 결과물에 기록되는 유일한 속도 출처(동작 칸)를 고친다.
  const setClipFps = useCallback((fps: number) => {
    const st = useProjectStore.getState();
    if (st.selectedCharacterId) st.setClipFps(st.selectedCharacterId, st.selectedClipId, fps);
  }, []);
  const idRef = useRef(0);
  // 배치 집계 — 끝났을 때 한 줄 요약(후보/실패)에 쓴다('후보 그리드' 카드).
  const okCountRef = useRef(0);
  const failCountRef = useRef(0);

  // 선택이 바뀌면 — 후보 선택 해제, 재생 초기화(동작 칸의 속도·반복), 기준 한 장 기본 채움.
  useEffect(() => {
    setSelectedCandidateId(null);
    setProgress(null);
    setStageText(null);
    // 큰 보기도 선택과 함께 끝난다 — 후보가 바뀌었는데 옛 배지가 남으면 거짓말이다
    // ('크게 보기에 피드백' 카드).
    useInspectorStore.getState().setBigView(null);
    setMaskOpen(false); // 편집 창은 닫는다 — 칠한 자국(상태)은 유지 판정에 따른다
    // 자국 유지 ('눈자리 마스크' 카드 — Case 96): 캐릭터가 바뀌면 지우고, 같은
    // 캐릭터의 칸 왕복(동작 칸·정의 패널)은 그대로 둔다. 표시는 maskVisible 이
    // 현재 승인본과 그림 경로가 같을 때만 얹는다.
    const kept = maskOnSelectionChange(
      { result: maskResult, forPath: maskForPath },
      prevCharacterRef.current,
      selectedCharacterId,
    );
    prevCharacterRef.current = selectedCharacterId;
    setMaskResult(kept.result);
    setMaskForPath(kept.forPath);
    const ch = characters.find((c) => c.id === selectedCharacterId) ?? null;
    if (!ch) {
      setPlayback(initialPlayback(0));
      return;
    }
    setPlayback(initialPlaybackFor(clipSlot(ch, clipId) ?? emptyClip()));
    if (clipId === "directions" || clipId === "walk") {
      const def = ch.definition.basePosePath ?? "";
      const key = `${ch.id}:${clipId}`;
      setReferenceMap((m) => ((m[key] ?? "").trim() === "" && def !== "" ? { ...m, [key]: def } : m));
    }
    // characters·마스크 상태 의존은 뺀다 — 선택이 바뀔 때만 초기화한다(자국은
    // 마운트 후 최신값을 ref 로 읽는다 — deps 에 넣으면 왕복마다 지워진다).
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [selectedCharacterId, clipId]);

  // 승인본 그림 불러오기 — 실패는 '파일 없음'(isApprovedFileMissing 캐시에 연결).
  const approvedPath = clip?.approvedPath ?? null;
  useEffect(() => {
    if (!approvedPath) {
      setApprovedImage(null);
      setLoadState("empty");
      return;
    }
    let live = true;
    setLoadState("loading");
    // 승인본은 뷰포트 재생·Unity 내보내기의 **자르기 소스**라 시트 전체가
    // 1:1로 로드돼야 한다 — 축소되면 frameRect 좌표가 어긋난다. maxEdge 하한은
    // 시트 긴 변(방향 1024×4096 → 4096; preview.rs 상한과 같은 수)으로 민다.
    invoke<{ data_url: string }>("image_preview", {
      path: approvedPath,
      maxEdge: Math.max(2048, (clip?.sheet?.cols ?? 1) * (clip?.sheet?.cell ?? 1), (clip?.sheet?.rows ?? 1) * (clip?.sheet?.cell ?? 1)),
    })
      .then((w) => {
        if (!live) return;
        setApprovedImage(w.data_url);
        setLoadState("ready");
        markVerified(approvedPath, true);
      })
      .catch((e) => {
        if (!live) return;
        setApprovedImage(null);
        setLoadState("missing");
        markVerified(approvedPath, false);
        log(clipLabel(clipId), `승인본 파일을 읽을 수 없다 — 트리에 '파일 없음'으로 표시한다`, String(e));
      });
    return () => {
      live = false;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [approvedPath]);

  // 트리 '파일 없음' 표시용 승인본 존재 확인 — 승인 경로를 순서대로 읽어 본다.
  useEffect(() => {
    let live = true;
    (async () => {
      for (const ch of characters) {
        for (const id of CLIP_SLOT_IDS) {
          const p = clipSlot(ch, id)?.approvedPath;
          if (!p || verifiedRef.current[p] !== undefined) continue;
          try {
            await invoke("image_preview", { path: p, maxEdge: 16 });
            if (live) markVerified(p, true);
          } catch {
            if (live) markVerified(p, false);
          }
        }
      }
    })();
    return () => {
      live = false;
    };
  }, [characters, markVerified]);

  // 생성 진행 이벤트 — 기존 화면과 같은 이벤트를 그대로 듣는다.
  useEffect(() => {
    let un: UnlistenFn | undefined;
    listen<ComfyProgress>("comfy-progress", (e) => setProgress(e.payload)).then((u) => (un = u));
    return () => un?.();
  }, []);
  useEffect(() => {
    let un: UnlistenFn | undefined;
    listen<T4Progress>("t4-progress", (e) => setStageText(t4ProgressText(e.payload))).then(
      (u) => (un = u),
    );
    return () => un?.();
  }, []);
  useEffect(() => {
    let un: UnlistenFn | undefined;
    listen<WalkHdProgress>("walk-hd-progress", (e) => setStageText(walkHdProgressText(e.payload))).then(
      (u) => (un = u),
    );
    return () => un?.();
  }, []);

  const sheetForClip = (id: ClipSlotId): SheetSpec | null =>
    id === "directions" ? DIRECTIONS_SHEET : id === "walk" ? WALK_SHEET : null;

  /// 배치 후보 1장 확보 — 후보 띠(그리드)에 넣고 선택·큰 보기·만듦 기록(경로
  /// null — 보존 정책)까지, 그리고 **자리표시 칸 하나를 정확히 소비한다**.
  /// 병렬 완료 순서는 섞일 수 있으나 칸은 동일 자리표시라 아무 것이든 소비해도
  /// 화면이 틀리지 않다(후보 식별은 id — 카드 지시서).
  function finishGenerateBatch(dataUrl: string, seed: number | null, key: string) {
    const ch = characters.find((c) => c.id === selectedCharacterId) ?? null;
    const cand: Candidate = {
      id: `cand-${++idRef.current}`,
      dataUrl,
      label: clipLabel(selectedClipId),
      seed,
    };
    setCandidatesMap((m) => ({ ...m, [key]: [...(m[key] ?? []), cand] }));
    setSelectedCandidateId(cand.id);
    okCountRef.current += 1;
    if (ch) {
      useProjectStore
        .getState()
        .markGenerated(ch.id, selectedClipId, null, sheetForClip(selectedClipId), fileExists);
    }
    setBatchCells((b) => (b && b.clipKey === key ? { ...b, cells: b.cells.slice(1) } : b));
    log(cand.label, `후보 도착 — 시드 ${seed ?? "?"} (파일 없음 · 확정 시에만 기록)`);
  }

  async function finishGenerate(dataUrl: string, seed: number | null, v: Verdict) {
    if (!character) return;
    const label = clipLabel(clipId);
    const ch = characters.find((c) => c.id === character.id) ?? character;
    const cand: Candidate = { id: `cand-${++idRef.current}`, dataUrl, label, seed };
    setCandidatesMap((m) => ({ ...m, [clipKey]: [...(m[clipKey] ?? []), cand] }));
    setSelectedCandidateId(cand.id);
    setVerdictMap((vm) => ({ ...vm, [clipKey]: v }));
    // 보존 정책 ('생성 후보 저장 중단' 카드, 2026-12-14): 생성 성공 시 파일을
    // 쓰지 않는다 — 후보는 data URL 로 후보 띠(메모리)에만 살고, **파일은
    // 승인(확정) 시에만** 기록된다(save_result — 승인 저장 계약 불변). 만듦
    // 기록은 경로 null(세션 후보)로 남겨 상태 전이(없음→만듦→승인)와 트리 ◐ 를
    // 유지한다. fileExists 술어 전달 — 승인본 파일이 없던 칸('파일 없음')은 다시
    // 만들 수 있다(정정 4건). 살아 있는 승인본은 여전히 잠긴다.
    useProjectStore.getState().markGenerated(ch.id, clipId, null, sheetForClip(clipId), fileExists);
    log(label, "생성 성공 — 후보로 담았다 (파일 없음 · 확정 시에만 기록)");
  }

  const [lastBatch, setLastBatch] = useState<BatchInputs | null>(null);

  async function generate(args: {
    negative: string;
    seedText: string;
    lockSeed?: boolean;
    batch?: BatchInputs;
  }) {
    if (!character) {
      log("만들기", "먼저 트리에서 캐릭터를 고르거나 추가한다");
      return;
    }
    const label = clipLabel(clipId);
    if (!reachable) {
      log(label, "생성을 막았다 — ComfyUI 가 꺼져 있다", "설정 화면에서 기동한 뒤 다시 누른다.");
      return;
    }
    // 빈 프롬프트 차단 (정정 2건) — 기본·방향·걷기 세 동작 모두 같은 판정.
    if (!promptReady(character.definition.description)) {
      log(label, PROMPT_REQUIRED_MESSAGE);
      return;
    }
    if (clipId === "directions" || clipId === "walk") {
      const gate = canRunSteps(referencePath);
      if (!gate.ok) {
        log(label, gate.reason);
        return;
      }
    }
    setGenBusy(true);
    beginDirect(); // 툴바 '만드는 중' — 큐를 거치지 않는 직접 생성도 센다
    setProgress(null);
    setStageText(null);
    log(label, "생성 시작 — 잠시 걸린다 (첫 회는 모델 로드로 수십 초)");
    try {
      if (clipId === "base") {
        const dims = dimsFor(genSettings, "character-still", BASE_DIMS) ?? BASE_DIMS;
        const params: Record<string, unknown> = {
          prompt: character.definition.description,
          negative: args.negative,
          width: dims.width,
          height: dims.height,
        };
        // 시드 실험 ('한 장 생성' 카드) — 고정 체크일 때만 폼 시드를 넘긴다.
        // 안 넘기면 뒷단이 후보마다 무작위(복불복) — invoke 계약 불변(seed 옵션).
        const fixedSeed = effectiveSeed(args.seedText, args.lockSeed === true);
        if (fixedSeed !== null) params.seed = fixedSeed;
        // 배치 지문 기록 — 무의미 배치 경고의 비교 기준('변형 2단계' 카드).
        setLastBatch(args.batch ?? null);
        if (referencePath.trim() !== "") params.reference_image = referencePath.trim();
        const r = await invoke<GenResult>("comfy_generate", { template: "t3_master_still", params });
        await finishGenerate(r.image_data_url, r.seed, {
          human: `생성 성공 — 시드 ${r.seed}`,
          detail: `파일 ${r.filename} · seed ${r.seed}`,
        });
      } else if (clipId === "directions") {
        // 셀 1024 고정 — 기본 한 장과 같은 해상도로 각 방향을 생성한다(카드
        // '방향 4장 고해상도'). 셀 프리셋 선택지(16·32)는 klein 512² 시대의
        // 유물이라 제거 — 축소 규격은 다음 카드('내보내기 축소 규격') 몫이다.
        const r = await invoke<T4ReportWire>("t4_generate_sheet", {
          masterStillPath: referencePath.trim(),
          characterPrompt: character.definition.description.trim(),
          negative: null,
          seed: null,
          cellSize: DIRECTIONS_SHEET.cell,
          assetId: null,
          directions: null,
          detailBias: null,
          outputDir: null,
        });
        if (!r.sheet_png_base64) throw new Error(`시트가 비었다 — 성공 ${r.success_count}/4`);
        // 시트 후보 시드 ('시트 후보 시드 노출' 카드) — 4컷 각각의 실제 시드 중
        // 배지 대표는 앵커(첫 방향) 시드다. 전체 목록은 verdict detail 이 소유.
        await finishGenerate(
          `data:image/png;base64,${r.sheet_png_base64}`,
          r.seeds?.[0] ?? null,
          {
            human:
              r.success_count === 4
                ? "사용 가능 — 4방향 정지 4컷이 모두 성공했다"
                : `일부 실패 — 성공 ${r.success_count}/4`,
          detail: JSON.stringify(
            { seeds: r.seeds, results: r.results, gates: r.gates, shared_palette_size: r.shared_palette_size },
            null,
            2,
          ),
        });
      } else {
        // 걷기 HD — 카드 '걷기 프레임 고해상도': 기존 시트 뼈대 추출 후
        // ControlNet 프레임별 재생성(셀 1024, 16프레임 — 수 분 소요).
        // 신원은 '기본' 승인본(기본 한 장) 하나를 프레임마다 같이 참조한다.
        // 소스 시트는 비워 보낸다 — 백엔드가 t5(4walk 폴백, 존치)를 한 번
        // 구동해 512² 원본을 생산하고 출처를 리포트에 기록한다.
        const masterStill = character.definition.basePosePath?.trim() ?? "";
        if (masterStill === "") {
          log(
            label,
            "걷기 HD는 기본 승인본이 필요하다 — 먼저 '기본' 한 장을 만들고 승인한다",
          );
          setGenBusy(false);
          endDirect();
          return;
        }
        const r = await invoke<WalkHdWire>("walk_generate_hd_sheet", {
          masterStillPath: masterStill,
          characterPrompt: character.definition.description.trim(),
          sourceSheetPath: null,
          negative: null,
          seed: null,
          cellSize: WALK_SHEET.cell,
          assetId: null,
          detailBias: null,
          outputDir: null,
        });
        if (!r.sheet_png_base64) throw new Error("시트가 비었다");
        // 시트 후보 시드 ('시트 후보 시드 노출' 카드) — 16프레임 각각의 실제
        // 시드 중 배지 대표는 첫 성공 프레임 시드다.
        await finishGenerate(
          `data:image/png;base64,${r.sheet_png_base64}`,
          r.seeds?.[0] ?? null,
          {
          human:
            r.frames_success === 16
              ? `사용 가능 — 걷기 HD 16프레임이 모두 성공했다 (뼈대 소스: ${r.skeleton_source.startsWith("t5") ? "4walk 폴백" : "제공 시트"})`
              : `일부 실패 — 성공 ${r.frames_success}/16 · 자동 검사는 참고용 등급까지`,
          detail: JSON.stringify(
            { frames: r.frames, rows: r.rows, registration: r.registration, skeleton_source: r.skeleton_source },
            null,
            2,
          ),
        });
      }
    } catch (err) {
      const e = err as Partial<{ status: string; attempts: number; message: string }> | string;
      if (typeof e === "object" && e !== null && "message" in e) {
        const lab = e.status === "held" ? "보류" : "실패";
        const msg = `${lab} — ${e.attempts}회 시도: ${e.message}`;
        log(label, `생성 ${msg}`, String(err));
      } else {
        log(label, `생성 실패: ${firstLine(String(err))}`, String(err));
      }
    } finally {
      setGenBusy(false);
      endDirect();
    }
  }

  async function approve() {
    const dataUrl = (selectedCandidate ?? lastResult)?.dataUrl;
    if (!character || !dataUrl) {
      log(clipLabel(clipId), "승인할 결과가 없다 — 먼저 만든다");
      return;
    }
    const label = clipLabel(clipId);
    const spec = sheetForClip(clipId);
    setApproveBusy(true);
    try {
      // 승인본 PNG 봉투 ('승인본 PNG 봉투' 카드) — 생성 설정을 iTXt 청크로 기록해
      // 다운로드만으로 역방향 복원이 가능하게 한다. seed 는 선택 후보의 실제 시드.
      const envelope = {
        version: 2,
        app: "assetsmith",
        clip: kindForClip(clipId),
        prompt: character.definition.description,
        negative: "",
        seed: (selectedCandidate ?? lastResult)?.seed ?? null,
        referencePath,
        characterId: character.id,
        name: character.name,
      };
      const r = await invoke<{ path: string }>("save_result", {
        dataUrl,
        kind: kindForClip(clipId),
        label,
        metaJson: JSON.stringify(envelope),
      });
      const ch = characters.find((c) => c.id === character.id) ?? character;
      // 승인 기록 속도·반복은 동작 칸의 값이다 (정정 3건) — 뷰포트 재생 상태
      // (playback)는 미리보기 전용이라 승인에 들어가지 않는다. 칸 값을 두 호출에
      // 그대로 넘긴다(approvalTransition 내부도 칸 값을 쓴다).
      const cur = clipSlot(ch, clipId) ?? emptyClip();
      const t = approvalTransition(ch, clipId, r.path, spec);
      useProjectStore.getState().approveClip(character.id, clipId, r.path, spec, cur.fps, cur.loop);
      // 자국 기준 갱신 ('눈자리 마스크'): 기준 자세 승인(착상 확정·부분 재생성 확정
      // 모두) 뒤에도 자국은 유지한다 — maskForPath 만 새 승인본으로 갱신해 신선도를
      // 이어 간다(방향·걷기 승인은 기준 자세가 안 바뀌니 건드리지 않는다).
      if (clipId === "base") {
        const kept = maskAfterApprove({ result: maskResult, forPath: maskForPath }, r.path);
        setMaskResult(kept.result);
        setMaskForPath(kept.forPath);
      }
      log(label, `승인 — 저장: ${r.path} (원본은 버전으로 남는다)`);
      if (t.next) {
        const st = useProjectStore.getState();
        st.selectCharacter(character.id);
        // 다음 동작 자동 채움 — 동작 칸 패널에서만 이어진다. 시트 칸 흐름(착상·
        // 시트 카드)에서는 시트에 머문다 — 확정·승인이 칸을 갱신하고 다음 칸으로의
        // 이동은 칸 클릭(사람)이 정한다.
        if (useInspectorStore.getState().target.kind !== "sheetCell") {
          selectClip(t.next.clipId);
          setReferenceMap((m) => ({
            ...m,
            [`${character.id}:${t.next!.clipId}`]: t.next!.referencePath ?? "",
          }));
        }
        log(clipLabel(t.next.clipId), referenceFillMessage(t.next));
      } else {
        log(label, "만들 수 있는 세 동작을 모두 승인했다");
      }
    } catch (e) {
      log(label, `승인 실패: ${firstLine(String(e))}`, String(e));
    } finally {
      setApproveBusy(false);
    }
  }

  function discard() {
    if (!character) return;
    const label = clipLabel(clipId);
    useProjectStore.getState().discardClip(character.id, clipId);
    setCandidatesMap((m) => ({ ...m, [clipKey]: [] }));
    setSelectedCandidateId(null);
    useInspectorStore.getState().setBigView(null); // 크게 보던 후보도 함께 사라진다
    setVerdictMap((vm) => {
      const n = { ...vm };
      delete n[clipKey];
      return n;
    });
    log(label, "버렸다 — 기록을 비웠다 (저장된 파일은 버전으로 남는다)");
  }

  // --- 다시 그리기 (부분 재생성) — 마스크 칠한 부분만 후보로 -------------------

  const REGEN_LABEL = "다시 그리기";

  async function regeneratePart(args: {
    partPrompt: string;
    strength: RegenStrength;
    count: number;
    seedText: string;
    lockSeed?: boolean;
  }) {
    if (!character) return;
    const basePath = character.definition.basePosePath;
    if (!reachable) {
      log(REGEN_LABEL, "생성을 막았다 — ComfyUI 가 꺼져 있다", "설정 화면에서 기동한 뒤 다시 누른다.");
      return;
    }
    if (!maskResult) {
      log(REGEN_LABEL, "다시 그릴 부분이 없다 — 뷰포트 위 '다시 그릴 부분 고르기'로 칠한다");
      return;
    }
    if (!maskIsFresh(maskForPath, basePath)) {
      log(REGEN_LABEL, "마스크가 오래됐다 — 승인본이 바뀌었다. 다시 그릴 부분을 다시 고른다");
      return;
    }
    if (!basePath) {
      log(REGEN_LABEL, "승인본이 없다 — 부분 재생성은 항상 승인본 원본 + 마스크에서 시작한다");
      return;
    }
    const fullPrompt = regenPrompt(character.definition.description, args.partPrompt);
    if (fullPrompt === "") {
      log(REGEN_LABEL, "프롬프트가 비어 있다 — 캐릭터 프롬프트 또는 이 부분에 넣을 것을 쓴다");
      return;
    }
    // 시드 실험 ('한 장 생성' 카드) — 고정 체크일 때만 폼 시드로 재현, 풀면 무작위.
    const seedNum = effectiveSeed(args.seedText, args.lockSeed === true);
    setGenBusy(true);
    beginDirect(); // 툴바 '만드는 중'
    setProgress(null);
    setStageText("부분을 다시 그리는 중…");
    log(
      REGEN_LABEL,
      `다시 그리기 시작 — 넓이 ${maskResult.areaPercent.toFixed(1)}% · 후보 ${args.count}장${
        seedNum !== null ? ` · 시드 ${seedNum} 고정` : ""
      } (첫 회는 모델 로드로 수십 초)`,
    );
    try {
      const r = await invoke<RegenReportWire>("partial_regen", {
        originalPath: basePath,
        maskPngBase64: maskResult.maskPng,
        prompt: fullPrompt,
        negative: null,
        denoise: regenDenoise(args.strength),
        seed: seedNum !== null && Number.isFinite(seedNum) ? seedNum : null,
        count: args.count,
      });
      // 성공 후보만 후보 띠에 올린다 — 실패한 장은 이유를 로그에 남긴다(조용한 누락 금지).
      const ok = r.candidates.filter((c) => c.status === "success" && c.data_url);
      for (const c of ok) {
        const cand: Candidate = {
          id: `cand-${++idRef.current}`,
          dataUrl: c.data_url as string,
          label: REGEN_LABEL,
          seed: c.seed ?? null,
        };
        setCandidatesMap((m) => ({ ...m, [clipKey]: [...(m[clipKey] ?? []), cand] }));
        setSelectedCandidateId(cand.id);
      }
      const fails = r.candidates.filter((c) => c.status !== "success");
      if (ok.length > 0) {
        const failNote = fails.length > 0 ? ` · 실패 ${fails.length}장 (${firstLine(fails[0].reason ?? "")})` : "";
        log(REGEN_LABEL, `다시 그리기 성공 — 후보 ${ok.length}/${r.candidates.length}장${failNote}`);
      } else {
        log(REGEN_LABEL, "다시 그리기 실패 — 후보 0장", JSON.stringify(r.candidates, null, 2));
      }
    } catch (err) {
      log(REGEN_LABEL, `다시 그리기 실패: ${firstLine(String(err))}`, String(err));
    } finally {
      setGenBusy(false);
      endDirect();
      setStageText(null);
    }
  }

  async function approveRegen() {
    if (!character) return;
    const dataUrl = (selectedCandidate ?? lastResult)?.dataUrl;
    if (!dataUrl) {
      log(REGEN_LABEL, "승인할 후보가 없다 — 먼저 이 부분만 다시 그린다");
      return;
    }
    setApproveBusy(true);
    try {
      const envelope = {
        version: 2,
        app: "assetsmith",
        clip: kindForClip("base"),
        prompt: character.definition.description,
        negative: "",
        seed: null, // 부분 재생성 후보의 실제 시드는 report 의 후보별 값
        referencePath: character.definition.basePosePath ?? "",
        characterId: character.id,
        name: character.name,
        regen: true,
      };
      const r = await invoke<{ path: string }>("save_result", {
        dataUrl,
        kind: kindForClip("base"),
        label: clipLabel("base"),
        metaJson: JSON.stringify(envelope),
      });
      const ch = characters.find((c) => c.id === character.id) ?? character;
      // (정의/파생 분리 — 과도기) 정의 슬롯은 가드가 없다 — 기준 자세 승인 한 번으로
      // 승인→승인 교체가 된다(옛 regenApproveTransition 세 전이 합성은 clips.base 가
      // 사라져 철수됐다). 속도·반복은 기준 자세 슬롯에 자리가 없어 기본값을 쓴다.
      // 원본 승인본 파일은 그대로 남는다 — 정의의 경로만 새 승인본으로 바뀐다.
      // 이 다시 그리기 섹션 재건은 다음 카드('선택 기반 인스펙터 껍데기') 몫.
      useProjectStore
        .getState()
        .approveClip(ch.id, "base", r.path, null, DEFAULT_CLIP_FPS, DEFAULT_LOOP);
      // 자국 유지 ('눈자리 마스크' 카드 — AC #1): 승인 뒤에도 칠한 자국은 뷰포트에
      // 남는다. 기준(maskForPath)만 새 승인본 경로로 갱신한다 — 신선도 판정이 새
      // 승인본 기준으로 자국을 다시 쓰게 한다(오래된 자국 표시는 남기지 않는다).
      const kept = maskAfterApprove({ result: maskResult, forPath: maskForPath }, r.path);
      setMaskResult(kept.result);
      setMaskForPath(kept.forPath);
      log(REGEN_LABEL, `승인 — 저장: ${r.path} (원본 승인본은 파일로 남는다 · 칠한 자국은 남는다)`);
    } catch (e) {
      log(REGEN_LABEL, `승인 실패: ${firstLine(String(e))}`, String(e));
    } finally {
      setApproveBusy(false);
    }
  }

  function discardRegenCandidate() {
    const target = selectedCandidate ?? lastResult;
    if (!target) {
      log(REGEN_LABEL, "버릴 후보가 없다");
      return;
    }
    setCandidatesMap((m) => ({
      ...m,
      [clipKey]: (m[clipKey] ?? []).filter((c) => c.id !== target.id),
    }));
    setSelectedCandidateId(null);
    log(REGEN_LABEL, "후보를 버렸다 — 세션 후보에서만 빠진다 (저장된 파일은 없다)");
  }

  // 승인본 시트를 칸별 PNG(base64)로 자른다 — 내보내기 명령의 frames 입력.
  async function cropCellsToBase64(src: string, spec: NonNullable<SheetSpec>, cells: ExportCell[]): Promise<string[]> {
    const img = await new Promise<HTMLImageElement>((res, rej) => {
      const el = new Image();
      el.onload = () => res(el);
      el.onerror = () => rej(new Error("승인본 그림을 잘라 올릴 수 없다"));
      el.src = src;
    });
    const canvas = document.createElement("canvas");
    canvas.width = spec.cell;
    canvas.height = spec.cell;
    const ctx = canvas.getContext("2d");
    if (!ctx) throw new Error("캔버스를 쓸 수 없다");
    ctx.imageSmoothingEnabled = false;
    return cells.map((c) => {
      ctx.clearRect(0, 0, spec.cell, spec.cell);
      ctx.drawImage(img, c.sx, c.sy, spec.cell, spec.cell, 0, 0, spec.cell, spec.cell);
      return canvas.toDataURL("image/png").replace(/^data:image\/png;base64,/, "");
    });
  }

  // 내보내기 셀 크기 확정 — 고른 값이 지금 규격에서 정수로 나눠 떨어지지 않으면
  // 규격 기본값으로 부리낸다(조용한 대체 금지 — 부리낸 사실은 콘솔에 기록).
  function resolveCellSize(spec: SheetSpec, label: string): number {
    const opts = validExportCellSizes(spec);
    if (opts.includes(exportCellSize)) return exportCellSize;
    const fallback = defaultExportCell(spec);
    log(label, `셀 크기 ${exportCellSize}은 이 규격에서 정수 축소가 아니라 기본값 ${fallback}으로 내보낸다`);
    return fallback;
  }

  async function cropApprovedCells(spec: NonNullable<SheetSpec>, cells: ExportCell[]): Promise<string[]> {
    const src = approvedImage;
    if (!src) throw new Error("승인본 그림을 아직 읽지 못했다 — 잠시 뒤 다시 누른다");
    return cropCellsToBase64(src, spec, cells);
  }

  // 매트 미리보기 — 게이트 전 육안 확인 지점(카드 '내보내기 축소 규격' 보강 2).
  // 내보내기와 같은 처리 함수(export_matte_preview → matte_and_prune_cell)라
  // 보인 것과 구운 것이 같다. 판정은 사람이: 유령·파편이 보이면 여기서 멈춘다.
  async function runMattePreview() {
    if (!character || !clip) return;
    const label = clipLabel(clipId);
    const spec = clip.sheet as SheetSpec | null;
    if (!spec || !clip.approvedPath) {
      log(label, "매트 미리보기는 승인본 시트가 있을 때만 본다");
      return;
    }
    setMatteBusy(true);
    try {
      const plan = exportPlan(spec);
      const frames = await cropApprovedCells(spec, plan.cells);
      const cells = await invoke<ExportCellWire[]>("export_matte_preview", { frames });
      const warnings = cells.flatMap((c, i) => {
        const bits: string[] = [];
        if (c.matte.over_removal_fallback) bits.push(`셀 ${i}: 과다 제거 — 원본 유지(배경이 남는 게 정상)`);
        else if (c.matte.low_removal_warning) bits.push(`셀 ${i}: 제거율 ${c.matte.removed_pct}% — 배경 잔존 의심`);
        return bits;
      });
      setMattePreview({ cells, warnings });
      const removed = cells.map((c) => `${c.matte.removed_pct}%`).join("·");
      const ghosts = cells.reduce((n, c) => n + c.pruned_blobs, 0);
      log(label, `매트 미리보기 — 제거 ${removed} · 유령 ${ghosts}기 잘림 · HD 해상도로 눈으로 확인하라`);
    } catch (e) {
      setExportNote({ kind: "error", text: exportFailedNote(e) });
      log(label, `매트 미리보기 실패: ${firstLine(String(e))}`, String(e));
    } finally {
      setMatteBusy(false);
    }
  }

  async function exportUnity() {
    if (!character || !clip) return;
    const label = clipLabel(clipId);
    const spec = clip.sheet as SheetSpec | null;
    if (!spec) {
      log(label, "기본 한 장은 시트가 아니어서 내보내지 않는다 — 방향·걷기 동작을 고른다");
      return;
    }
    if (!clip.approvedPath) {
      log(label, "승인본이 없다 — 먼저 만들고 승인한다");
      return;
    }
    setExportBusy(true);
    setExportNote(null);
    const cellSize = resolveCellSize(spec, label);
    log(
      label,
      `Unity 내보내기 시작 — 칸 자르기(${spec.cell}) · 매트·프루닝 · 정수 축소 ${spec.cell}→${cellSize} · 축소 뒤 팔레트`,
    );
    try {
      const plan = exportPlan(spec);
      const frames = await cropApprovedCells(spec, plan.cells);
      const out = await invoke<ExportScaledWire>("export_scaled_deliverable", {
        frames,
        states: plan.states,
        instances: plan.instances,
        cellSize,
        fps: clip.fps,
        assetId: character.id,
        gameInput: "keyboard",
      });
      // 납품 3종 저장 (정정 5건) — 시트만 따로 save_result 하던 일은 없앤다.
      // sheet.png·sheet.png.meta(시트 자르기·PPU·피벗)·manifest.json이 한 묶음으로
      // 기록된다. 출력 폴더가 비면 앱 데이터 작업 폴더가 기본이다.
      const saved = await invoke<{ dir: string; files: string[]; bytes: number }>(
        "save_unity_deliverable",
        {
          targetDir: exportDir.trim() !== "" ? exportDir.trim() : null,
          kind: kindForClip(clipId),
          label: `${character.name}-${label}`,
          sheetPngBase64: out.sheet_png_base64,
          sheetMetaYaml: out.sheet_meta_yaml,
          manifestJson: out.manifest_json,
        },
      );
      setExportList((list) =>
        [
          {
            id: ++idRef.current,
            path: saved.dir,
            bytes: saved.bytes,
            at: Date.now(),
            target: `${character.name} · ${label} · 파일 ${saved.files.length}개`,
          },
          ...list,
        ].slice(0, 100),
      );
      const savedNote = exportSavedNote(saved.dir, saved.files.length, saved.bytes);
      setExportNote({
        kind: out.warnings.length > 0 ? "error" : "ok",
        text: out.warnings.length > 0 ? `경고 ${out.warnings.length}건 — ${savedNote}` : savedNote,
      });
      const gates = out.gate_outcomes
        .map((g) => `${g.gate.split(" ")[0]} ${gateVerdictText(g.verdict)}`)
        .join("·");
      log(
        label,
        `Unity 내보내기 — 셀 ${out.cell_size}(PPU ${out.cell_size}) · 팔레트 ${out.palette_size}색 · 게이트 ${gates} · ${savedNote}`,
        [
          out.warnings.length > 0 ? `경고:\n${out.warnings.join("\n")}` : "경고 없음",
          out.manifest_json,
        ].join("\n\n"),
      );
    } catch (e) {
      setExportNote({ kind: "error", text: exportFailedNote(e) });
      log(label, `Unity 내보내기 실패: ${firstLine(String(e))}`, String(e));
    } finally {
      setExportBusy(false);
    }
  }

  async function reveal(path: string) {
    try {
      await revealItemInDir(path);
    } catch (e) {
      log("내보내기", `폴더를 열지 못했다: ${firstLine(String(e))}`, String(e));
    }
  }

  // 캐릭터·동작을 바꾸면 앞 대상의 내보내기 결과 글·매트 미리보기는 치운다 —
  // 다른 대상의 결과로 오해하지 않게(미리보기는 승인본 상태에 묶인 판정 재료다).
  useEffect(() => {
    setExportNote(null);
    setMattePreview(null);
  }, [character?.id, clipId]);

  const selectClip = useCallback((id: ClipSlotId) => {
    useProjectStore.getState().selectClip(id);
    // 선택 기반 껍데기 — 동작을 고르면 동작 패널이 열린다(대상 상태는 inspectorStore).
    useInspectorStore.getState().setTarget({ kind: "clip" });
  }, []);

  /// 시트 칸 슬롯 동기 — 대상(시트 칸)은 그대로, projectStore 선택만 갱신한다.
  /// 후보 띠 키(clipKey)·기준 경로 자동 채움·승인 경로가 모두 이 선택을 따르므로,
  /// 칸의 만들기가 기존 흐름(invoke·후보·승인)을 그대로 재사용한다.
  const syncSheetCellSlot = useCallback((cell: SheetCell) => {
    useProjectStore.setState({ selectedClipId: sheetCellSlot(cell) });
  }, []);
  /// 시트 칸 열기 — 머리글 탭 클릭 = 뷰포트 칸 클릭과 같은 전환(같은 store, 같은
  /// cellTarget). 슬롯 동기는 SheetCellPanel 의 cell 변경 효과가 한다.
  const openSheetCell = useCallback((cell: SheetCell) => {
    useInspectorStore.getState().setTarget(cellTarget(cell));
  }, []);
  // 배치 그리드 자리표시 ('후보 그리드' 카드) — 현재 칸(clipKey)의 진행 칸만
  // 담는다. 개수는 요청한 후보 수와 정확히 같다(실패·held 도 칸으로 보인다).
  const [batchCells, setBatchCells] = useState<{
    clipKey: string;
    cells: GridCell[];
  } | null>(null);
  /// 후보 하나만 세션 목록에서 제외 — 다른 후보·확정 경로는 불변이다(AC #3).
  const discardCandidate = useCallback(
    (candidateId: string) => {
      const key = `${selectedCharacterId}:${selectedClipId}`;
      setCandidatesMap((m) => {
        const list = m[key] ?? [];
        return { ...m, [key]: list.filter((c) => c.id !== candidateId) };
      });
      if (selectedCandidateId === candidateId) {
        // 크게 보던 후보를 버렸다 — 선택·큰 보기 배지도 함께 내린다.
        setSelectedCandidateId(null);
        useInspectorStore.getState().setBigView(null);
      }
    },
    [selectedCharacterId, selectedClipId, selectedCandidateId],
  );
  /// 배치 만들기 — 후보 수만큼 comfy_generate 를 병렬 호출한다(invoke 계약
  /// 불변 — 1회 1장, 시드는 effectiveSeed 로 고정/무작위 결정). 각 완료가
  /// finishGenerate 로 후보가 되고, 자리표시 칸 하나를 정확히 소비한다.
  const generateBatch = useCallback(
    (args: {
      negative: string;
      seedText: string;
      lockSeed?: boolean;
      batch: BatchInputs;
      referencePath: string;
      count: number;
    }) => {
      const key = `${selectedCharacterId}:${selectedClipId}`;
      if (!selectedCharacterId) return;
      const count = isBatchCount(args.count) ? args.count : 1;
      const cells = Array.from({ length: count }, () => ({
        id: `cell-${++idRef.current}`,
        status: "pending" as const,
      }));
      setBatchCells({ clipKey: key, cells });
      setGenBusy(true);
      beginDirect();
      setProgress(null);
      setLastBatch(args.batch ?? null);
      const fixedSeed = effectiveSeed(args.seedText, args.lockSeed === true);
      const dims = dimsFor(genSettings, "character-still", BASE_DIMS) ?? BASE_DIMS;
      log(
        "배치",
        `후보 ${count}장 만들기 시작${fixedSeed !== null ? ` — 시드 ${fixedSeed} 고정(미세 변형)` : " — 후보마다 무작위(새로 뽑기)"}`,
      );
      const reference = args.referencePath.trim();
      const runOne = async () => {
        try {
          const params: Record<string, unknown> = {
            prompt: args.batch.description.trim(),
            negative: args.negative,
            width: dims.width,
            height: dims.height,
          };
          if (fixedSeed !== null) params.seed = fixedSeed;
          if (reference !== "") params.reference_image = reference;
          const r = await invoke<GenResult>("comfy_generate", {
            template: "t3_master_still",
            params,
          });
          finishGenerateBatch(r.image_data_url, r.seed, key);
        } catch (err) {
          const ge = err as Partial<{ status: string; message: string; attempts: number }>;
          const reason =
            typeof ge === "object" && ge !== null && ge.message
              ? `${ge.status === "held" ? "보류" : "실패"} — ${ge.attempts ?? "?"}회 시도: ${ge.message}`
              : firstLine(String(err));
          // 실패·held 도 칸으로 보인다 — 자리표시가 조용히 사라지지 않게(카드).
          setBatchCells((b) => {
            if (!b || b.clipKey !== key) return b;
            const idx = b.cells.findIndex((c) => c.status === "pending");
            if (idx === -1) return b;
            const next = b.cells.slice();
            next[idx] = { ...next[idx], status: "failed" as const, reason };
            return { ...b, cells: next };
          });
          log("배치", `후보 생성 실패 — ${firstLine(reason)}`, String(err));
        }
      };
      void Promise.all(Array.from({ length: count }, () => runOne())).then(() => {
        log("배치", `배치가 끝났다 — 후보 ${okCountRef.current}·실패 ${failCountRef.current}`);
        okCountRef.current = 0;
        failCountRef.current = 0;
        setGenBusy(false);
        endDirect();
      });
    },
    [selectedCharacterId, selectedClipId, genSettings, log],
  );
  /// 시트 칸 하나만 다시 그리기 — t4_direction_single 1회(기준 한 장 + Direction
  /// 1개 → 1024² 1장). 결과를 후보 띠에 넣고 선택·큰 보기까지 남긴다
  /// ('앞 뷰 칸에서 이 뷰만 다시 그리기' 카드 — 후보·확정 패턴은 방향 시트와 동일,
  /// 승인 시 뷰 1칸만 교체된다: setViewImage).
  const generateSingleView = useCallback(
    async (args: { view: ViewName; referencePath: string; characterPrompt: string }) => {
      setGenBusy(true);
      setSingleBusy(true);
      beginDirect(); // 툴바 '만드는 중'
      setProgress(null);
      setStageText(`${SHEET_VIEW_LABEL[args.view]} 뷰를 다시 그리는 중…`);
      log(`${SHEET_VIEW_LABEL[args.view]} 뷰`, "이 뷰만 다시 그리기 시작 — 기준 한 장 참조(1024² 1장)");
      try {
        const r = await invoke<T4SingleResult>("t4_direction_single", {
          masterStillPath: args.referencePath,
          characterPrompt: args.characterPrompt,
          direction: args.view,
          negative: null,
          seed: null,
          detailBias: true,
        });
        const id = `cand-${++idRef.current}`;
        const key = `${selectedCharacterId}:${selectedClipId}`;
        const cand: Candidate = {
          id,
          dataUrl: r.image_data_url,
          label: `${SHEET_VIEW_LABEL[args.view]} 뷰`,
          seed: r.seed,
        };
        setCandidatesMap((m) => ({ ...m, [key]: [...(m[key] ?? []), cand] }));
        setSelectedCandidateId(id);
        useInspectorStore.getState().setBigView({
          label: `${SHEET_VIEW_LABEL[args.view]} 뷰`,
          slot: "directions",
          cell: args.view,
        });
        log(
          `${SHEET_VIEW_LABEL[args.view]} 뷰`,
          `단일 방향 생성 성공 — 시드 ${r.seed} · 확정하면 이 칸만 교체한다`,
        );
        setStageText(null);
        return { candidateId: id, seed: r.seed };
      } catch (e) {
        const msg = firstLine(String(e));
        log(`${SHEET_VIEW_LABEL[args.view]} 뷰`, `단일 방향 생성 실패: ${msg}`, String(e));
        setStageText(null);
        throw e;
      } finally {
        setGenBusy(false);
        setSingleBusy(false);
        endDirect();
      }
    },
    [selectedCharacterId, selectedClipId, log],
  );
  const selectCharacter = useCallback((id: string) => {
    useProjectStore.getState().selectCharacter(id);
  }, []);
  const updatePrompt = useCallback((text: string) => {
    const id = useProjectStore.getState().selectedCharacterId;
    if (id) useProjectStore.getState().setCharacterPrompt(id, text);
  }, []);
  const addCharacter = useCallback(
    (name: string) => {
      const id = useProjectStore.getState().addCharacter(name, "");
      log("트리", `캐릭터 '${name}'를 추가했다 — 프롬프트는 인스펙터에서 쓴다`);
      void id;
    },
    [log],
  );
  const setMethodId = useCallback((id: string) => {
    const clip = METHOD_CLIP[id];
    // 방법 ↔ 동작은 같은 선택의 두 보기 — selectClip 경로로 열어 대상 전환까지 같게.
    if (clip) selectClip(clip);
  }, [selectClip]);

  const image =
    selectedCandidate?.dataUrl ??
    (clip?.approvedPath ? approvedImage : null) ??
    lastResult?.dataUrl ??
    null;
  const spec = ((clip?.sheet as SheetSpec | null) ?? null);
  const statusLine = selectedCandidate
    ? "후보를 크게 보고 있다 — 승인은 오른쪽 인스펙터에서 한다."
    : loadState === "loading"
      ? "승인본을 불러오는 중…"
      : loadState === "missing"
        ? "승인본 파일을 읽을 수 없다 — 트리에 '파일 없음'으로 표시했다."
        : "";

  const api: StudioApi = {
    reachable,
    playback,
    onPlayback: setPlayback,
    view,
    onView: setView,
    image,
    spec,
    statusLine,
    maskOpen,
    openMaskTool: () => setMaskOpen(true),
    closeMaskTool: () => setMaskOpen(false),
    maskResult,
    setMaskResult,
    maskForPath,
    setMaskForPath,
    regeneratePart: (args) => void regeneratePart(args),
    approveRegen: () => void approveRegen(),
    discardRegenCandidate,
    candidates,
    selectedCandidateId,
    selectCandidate: setSelectedCandidateId,
    character,
    clipId,
    selectClip,
    syncSheetCellSlot,
    openSheetCell,
    batchCells,
    generateBatch,
    discardCandidate,
    generateSingleView,
    singleBusy,
    approveSingleView: (args) =>
      (async () => {
        setApproveBusy(true);
        try {
          const envelope = {
            version: 2,
            app: "assetsmith",
            clip: "character_directions",
            prompt: character?.definition.description ?? "",
            negative: "",
            seed: null, // 단일 방향 결과의 실제 시드는 generateSingleView 반환값
            referencePath: "",
            characterId: args.characterId,
            view: args.view,
          };
          const r = await invoke<{ path: string }>("save_result", {
            dataUrl: args.dataUrl,
            kind: "character_directions",
            label: `단일 방향 승인`,
            metaJson: JSON.stringify(envelope),
          });
          useProjectStore.getState().setViewImage(args.characterId, args.view, r.path);
          log(`${args.view} 뷰`, `단일 방향 승인 — 저장: ${r.path} (이 칸만 교체했다)`);
        } catch (e) {
          log(`${args.view} 뷰`, `단일 방향 승인 실패: ${firstLine(String(e))}`, String(e));
          throw e;
        } finally {
          setApproveBusy(false);
        }
      })(),
    setViewImage: (characterId, view, imagePath) => {
      useProjectStore.getState().setViewImage(characterId, view, imagePath);
    },
    bigView,
    setBigView: (b) => {
      useInspectorStore.getState().setBigView(b);
    },
    selectCharacter,
    updatePrompt,
    setRequiredClips: (characterId, clips) => {
      useProjectStore.getState().setRequiredClips(characterId, clips);
    },
    confirmDefinition: (characterId) => {
      const before = useProjectStore.getState().characters.find((c) => c.id === characterId);
      const beforeVersion = before?.definition.version ?? 0;
      useProjectStore.getState().confirmDefinition(characterId);
      const after = useProjectStore.getState().characters.find((c) => c.id === characterId);
      const afterVersion = after?.definition.version ?? 0;
      // 확정 콘솔 — v 승격 여부를 사람 말로(승격이면 옛 동작에 다시 만들 필요가 생긴다).
      if (afterVersion > beforeVersion) {
        log("정의", `설정을 확정했다 — v${beforeVersion} → v${afterVersion} · 이전 동작 승인본은 다시 만들어야 한다`);
      } else {
        log("정의", `설정을 확정했다 — v${afterVersion} · 팔레트를 고정했다`);
      }
    },
    addCharacter,
    verified,
    verifiedExists: fileExists,
    methodId: CLIP_METHOD[clipId as keyof typeof CLIP_METHOD] ?? "character-still",
    setMethodId,
    referencePath,
    setReferencePath: (v) => setReferenceMap((m) => ({ ...m, [clipKey]: v })),
    genBusy,
    approveBusy,
    progress,
    stageText,
    verdict,
    lastResult,
    generate: (args) => void generate(args),
    lastBatch,
    approve: () => void approve(),
    discard,
    exportDir,
    setExportDir,
    setClipFps,
    exportBusy,
    exportUnity: () => void exportUnity(),
    exportNote,
    exportList,
    reveal,
    exportCellSize,
    setExportCellSize,
    matteBusy,
    mattePreview,
    runMattePreview: () => void runMattePreview(),
    consoleList,
    log,
  };

  return <StudioCtx.Provider value={api}>{children}</StudioCtx.Provider>;
}

// --- 중앙 — 뷰포트 + 컨트롤 + 후보 띠 ----------------------------------------

export function CharacterCenter() {
  const s = useStudio();
  const count = frameCount(s.spec);
  // 인스펙터 대상 — 정의·시트 칸·종류 대상에서는 뷰포트가 설정 시트 그 자체다
  // (설계 §3 — '뷰포트 = 설정 시트'). 동작 칸 대상은 기존 재생·마스크·후보 흐름을
  // 그대로 쓴다(재생 부품·마스크 로직 계약 불변 — 재건 카드들 몫).
  const target = useInspectorStore((st) => st.target);
  const sheetMode =
    target.kind === "definition" || target.kind === "kinds" || target.kind === "sheetCell";
  // 마스크 도구는 '기본' 동작의 승인본이 살아 있을 때만 연다 — 부분 재생성은 항상
  // 기본 한 장 위에서 한다(설계 §13.2·카드 설계 결정). 후보를 크게 보고 있을 때는
  // 승인본이 아니므로 열지 않는다.
  const baseApprovedPath = s.character?.definition.basePosePath ?? null;
  const maskAvailable =
    s.clipId === "base" &&
    baseApprovedPath !== null &&
    s.selectedCandidateId === null &&
    s.verifiedExists(baseApprovedPath);
  return (
    <div className={s.genBusy && !sheetMode ? "viewport-stack viewport-stack--gen" : "viewport-stack"}>
      {s.maskOpen && s.image ? (
        <MaskTool
          image={s.image}
          spec={s.spec}
          playback={s.playback}
          onPlayback={s.onPlayback}
          view={s.view}
          onView={s.onView}
          // 부위 데이터(리그 재료)는 아직 없다 — 리그 편집기 카드가 채운다. 지금은
          // '없을 때'가 정답: 부위 목록·안내가 모두 보이지 않는다(AC#3).
          parts={[]}
          onApply={(r) => {
            // 마스크 확정 — maskFlow 전이: 자국을 올리고 기준(승인본 경로)을 찍는다.
            // 비우고 닫으면(null) 자국이 지워진다(전체 지우기·빈 채 닫기).
            const next = maskApplied(r, baseApprovedPath);
            s.setMaskResult(next.result);
            s.setMaskForPath(next.forPath);
            s.log(
              "마스크",
              r
                ? `다시 그릴 부분을 골랐다 — 넓이 ${r.areaPercent.toFixed(1)}% (확정 뒤에도 자국은 남는다)`
                : "고른 부분을 비우고 닫았다",
            );
          }}
          onClose={s.closeMaskTool}
        />
      ) : sheetMode && s.character !== null ? (
        // 설정 시트 — 칸 클릭이 선택이다(inspectorStore 로 인스펙터에 전달, 설계 §3).
        // 마스크 칠하기는 별개 모드가 아니라 시트 안의 동작이다(이 카드): 기준 자세
        // 칸 위에 '다시 그릴 부분 고르기'가 열리고, 칠한 자국이 확정 뒤에도
        // 기준 자세 칸 그림 위에 남는다(자국 유지 — maskFlow).
        <div className="sheet-with-mask">
          <SheetView
            character={s.character}
            onCellClick={(cell) => {
              useInspectorStore.getState().setTarget(cellTarget(cell));
            }}
            // 큰 보기 중인 시트 칸 강조 (AC #3) — 후보가 그 칸의 슬롯에서 나왔다.
            bigViewCell={s.bigView?.cell ?? null}
            onOpenDefinition={() => {
              useInspectorStore.getState().setTarget({ kind: "definition" });
            }}
            onOpenBaseClip={() => {
              // 착상 안내의 첫 만들기 진입 — 옛 클립 패널(selectClip("base"))이 아니라
              // 새 착상 폼(sheetCell basePose)으로 간다(실압 반송: 착상 전엔 시트 칸이
              // 렌더되지 않아 칸 클릭으로는 이 폼에 도달할 수 없었다). 착상 폼 안에
              // 옛 클립 진입(부분 재생성·마스크 보조 단추)이 이미 남아 있다.
              useInspectorStore.getState().setTarget({ kind: "sheetCell", cell: "basePose" });
            }}
            mask={{
              // 자국 표시 판정(maskFlow.maskVisible) — 자국을 칠했던 바로 그 승인본을
              // 보일 때만 얹는다(다른 그림에 얹으면 크롭 착시).
              overlay: maskVisible(
                { result: s.maskResult, forPath: s.maskForPath },
                baseApprovedPath,
              )
                ? s.maskResult
                : null,
              // 칠하기 진입 — 기준 자세가 살아 있고 후보 크게 보기가 아닐 때.
              canPaint: maskAvailable,
              onPaint: s.openMaskTool,
            }}
          />
        </div>
      ) : (
        <Viewport
          image={s.image}
          sheet={s.spec}
          playback={s.playback}
          onPlayback={s.onPlayback}
          view={s.view}
          onView={s.onView}
          // 자국 오버레이(클립 모드) — 기본 칸(자국을 칠했던 기준 자세)을 보일 때만.
          overlayMask={
            s.clipId === "base" &&
            maskVisible({ result: s.maskResult, forPath: s.maskForPath }, baseApprovedPath)
              ? s.maskResult
              : null
          }
        />
      )}
      {/* 만드는 중 (정정 4건) — 빈 상태 글 대신 단계 글·진행 막대를 뷰포트 안
          위쪽 가운데에 얹는다. 이미 있는 시트는 가리지 않게 위쪽에만. */}
      {s.genBusy && !sheetMode && (
        <div className="vp-gen-overlay" role="status">
          <span className="vp-gen-stage">{s.stageText ?? "만드는 중…"}</span>
          {s.progress && <ProgressBar p={s.progress} />}
        </div>
      )}
      {/* 마스크 열기 단추 — 뷰포트 컨트롤 위 한 줄(설계 §13.2). 편집 중에는 숨긴다.
          시트 모드에서는 마스크 칠하기가 아니라 칸 클릭이 주된 동작이라 숨긴다 —
          마스크를 시트 안으로 들이는 것은 '눈자리 마스크' 카드 몫이다. */}
      {!s.maskOpen && !sheetMode && maskAvailable && (
        <div className="mask-open-row">
          <button type="button" className="mask-btn" onClick={s.openMaskTool}>
            다시 그릴 부분 고르기
          </button>
        </div>
      )}
      {!s.maskOpen && !sheetMode && (
        <ViewportControls
          playback={s.playback}
          onPlayback={s.onPlayback}
          view={s.view}
          onView={s.onView}
          count={count}
        />
      )}
      {!sheetMode && s.statusLine !== "" && <p className="muted vp-status">{s.statusLine}</p>}
      {/* 큰 보기 배지 ('크게 보기에 피드백' 카드) — 후보를 눌러 크게 보는 동안
          무엇을 보는지 화면이 말한다(타임라인 탭만 바뀌고 끝이 아니다). */}
      {s.bigView && (
        <div className="bigview-badge" role="status">
          큰 보기 — {s.bigView.label}
        </div>
      )}
      {!sheetMode && (
        <div className="candidate-strip-wrap">
          <div className="candidate-head">
            <span className="tree-note">후보 {s.candidates.length}</span>
            <span className="muted">
              {s.bigView
                ? `큰 보기 중 — ${s.bigView.label} · 승인은 오른쪽 인스펙터에서`
                : s.candidates.length > 0
                  ? "눌러 크게 본다 · 큰 보기는 뷰포트에, 승인은 오른쪽 인스펙터에서"
                  : "이번에 만든 결과가 여기에 모인다"}
            </span>
          </div>
          {s.candidates.length > 0 && (
            <div className="candidate-strip">
              {s.candidates.map((c) => (
                <button
                  key={c.id}
                  type="button"
                  className={c.id === s.selectedCandidateId ? "candidate-thumb candidate-thumb--on" : "candidate-thumb"}
                  onClick={() => {
                    const next = c.id === s.selectedCandidateId ? null : c.id;
                    s.selectCandidate(next);
                    // 큰 보기 표시 — 슬롯 이름이 곧 배지 문언이다. 해제하면 내린다.
                    s.setBigView(next === null ? null : { label: clipLabel(s.clipId), slot: s.clipId, cell: null });
                  }}
                  title={`${c.label} — 눌러 크게 본다`}
                >
                  <img src={c.dataUrl} alt={c.label} />
                  {/* 시드 배지 ('한 장 생성' 카드 AC #1) — 후보별 실제 생성 시드.
                      시트 배치 후보(t4·t5)는 시드가 안 넘어와 배지가 없다. */}
                  {seedBadge(c.seed) !== null && (
                    <span className="cand-seed">{seedBadge(c.seed)}</span>
                  )}
                </button>
              ))}
            </div>
          )}
        </div>
      )}
    </div>
  );
}

// --- 좌측 '방법' 탭 — 인스펙터 방법 선택과 연결 --------------------------------

export function StudioMethodsTab({ screen }: { screen: ScreenId }) {
  const s = useStudio();
  if (screen !== "character") {
    return <p className="muted">이 화면의 방법 카드는 다음 단계에서 인스펙터와 연결된다.</p>;
  }
  return (
    <>
      <MethodsRow screen="character" selected={s.methodId} onSelect={s.setMethodId} />
      <p className="muted tree-hint">카드를 누르면 인스펙터 '만들기'가 그 방법으로 바뀐다.</p>
    </>
  );
}

// --- 내부 도우미 --------------------------------------------------------------
