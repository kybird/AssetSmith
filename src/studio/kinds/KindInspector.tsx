// 우측 인스펙터 — 종류별 섹션 (종류 패널화 카드, 설계 §7 표).
//
// 아이콘: 단일 · 목록 배치 · 큐에 추가 (+결과) / 타일: 프롬프트·크기·시드 (+결과)
// / 텍스처: 프롬프트·크기·시드 (+결과) / VFX: 종류·강도·시드 (+결과)
// / 소재: 선택한 것 큰 미리보기·채택(KindLibrary 참조).
//
// 폼과 invoke 명령·인자는 지워진 src/screens/{Icons,Textures,Vfx}.tsx 와
// components/TilesetForm.tsx 에서 인자 그대로 옮겼다 — 두 벌로 두지 않는다.
// 결과 그림은 중앙 뷰포트로, 판정 요약은 결과 섹션(VerdictSummary)으로 간다.
// Icons.tsx 247행의 죽은 안내('캐릭터 화면의 기본 한 장…')는 옮기지 않았다 —
// 그 선택기는 없었고, 대신 '단일' 흐름 UI 를 여기에 만들었다(기존 명령 그대로).

import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { BrowseField } from "../../components/BrowseField";
import { QueueEnqueueForm } from "../../components/QueueEnqueueForm";
import { VerdictSummary } from "../../components/VerdictSummary";
import { useQueueAutoDrain } from "../../hooks/useQueueAutoDrain";
import type { QueueEnqueueArgs } from "../../queueForm";
import type { AssetKindId } from "../../state/projectStore";
import type { GenResult } from "../../wire";
import { saveKindFor, seamVerdictHuman, t6ProgressHuman, vfxSheetSpec } from "./kindsLogic";
import { useKindStudio } from "./KindStudio";
import { KenneyAdoptPanel } from "./KindLibrary";
import { useConsoleStore } from "../../state/consoleStore";
import { firstLine } from "../studioLogic";

// --- 와이어 타입 — 지워진 화면들에서 인자 그대로 이식 -------------------------

type BatchItemInput = { name: string; prompt: string };
type BatchItemResultWire = {
  name: string;
  status: "success" | "failed";
  seed?: number | null;
  attempts: number;
  reason?: string | null;
};
type BatchReportWire = {
  results: BatchItemResultWire[];
  asset_id: string;
  cell_size: number;
  success_count: number;
  sheet_png_base64?: string | null;
  written_dir?: string | null;
};
type BatchProgress = { index: number; total: number; item: string; phase: string };

type T6Progress = { stage: string; detail: string };
// 앱 수준 콘솔·직접 생성 카운터 — 종류 섹션도 같은 목록·같은 '만드는 중'에 쓴다.
const useActivity = () => {
  const log = useConsoleStore((s) => s.log);
  const beginDirect = useConsoleStore((s) => s.beginDirect);
  const endDirect = useConsoleStore((s) => s.endDirect);
  return { log, beginDirect, endDirect };
};
type G8Wire = {
  wrapMismatchPx: number;
  seamMeanDist: number;
  interiorBaseline: number;
  continuous: boolean;
  verdict: string;
};
type T6ResultWire = {
  tileSize: number;
  seed: number;
  g8Before: G8Wire;
  g8After: G8Wire;
  cuts: number;
  sheetPngBase64: string;
  manifestJson: string;
};

type T7Wire = {
  size: number;
  seed: number;
  before: { wrap_mismatch_px: number; seam_mean_dist: number; interior_baseline: number; continuous: boolean; verdict: string };
  after: { wrap_mismatch_px: number; seam_mean_dist: number; interior_baseline: number; continuous: boolean; verdict: string };
  texture_png_base64: string;
};

type T8Wire = {
  kind: string;
  seed: number;
  intensity: number;
  frames: number;
  cellSize: number;
  loop: {
    kind: string;
    period: number;
    periodicity: number;
    required: number;
    seam_ratio: number;
    notes: string[];
  };
  sheetPngBase64: string;
};

/** 프롬프트에서 사람 말 이름 — 트리 항목 이름(파일 label)으로도 쓴다. */
function nameFromPrompt(prompt: string, fallback: string): string {
  const t = prompt.trim().replace(/\s+/g, " ");
  if (t === "") return fallback;
  return t.length > 40 ? `${t.slice(0, 40)}…` : t;
}

/** 시트를 작업 폴더에 남긴다 — 경로를 트리 항목에 기록해 재시작 뒤에도 본다.
 *  kind 는 preview.rs RESULT_KINDS 화이트리스트 값(icon·tileset·texture·vfx).
 *  저장 실패는 조용히 넘긴다 — 세션 동안엔 화면에서 계속 볼 수 있다. */
async function saveSheet(kind: AssetKindId, dataUrl: string, label: string): Promise<string | null> {
  try {
    const r = await invoke<{ path: string }>("save_result", {
      dataUrl,
      kind: saveKindFor(kind),
      label,
    });
    return r.path;
  } catch {
    return null;
  }
}

// --- 아이콘 — 단일 -------------------------------------------------------------

function IconsSingleSection() {
  const k = useKindStudio();
  const { log, beginDirect, endDirect } = useActivity();
  const [prompt, setPrompt] = useState("");
  const [negative, setNegative] = useState("");
  const [seedText, setSeedText] = useState("");
  const [size, setSize] = useState(1024);
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState<string | null>(null);
  const promptOk = prompt.trim() !== "";

  async function onRun() {
    setBusy(true);
    beginDirect();
    setMessage(null);
    const name = nameFromPrompt(prompt, "아이콘");
    log("아이콘", `만들기 시작 — ${name} (${size}², 첫 회는 모델 로드로 수십 초)`);
    try {
      // comfy_generate(t1_icon) — 캐릭터 '기본 한 장' 흐름과 같은 명령·인자 모양
      // (t1 틀의 자리: prompt·negative·width·height·seed — 참조 자리는 없다).
      const params: Record<string, unknown> = {
        prompt: prompt.trim(),
        negative: negative.trim(),
        width: size,
        height: size,
      };
      if (seedText.trim() !== "") params.seed = Number(seedText);
      const r = await invoke<GenResult>("comfy_generate", { template: "t1_icon", params });
      const dataUrl = r.image_data_url;
      const path = await saveSheet("icons", dataUrl, name);
      k.registerResult({
        kind: "icons",
        name,
        note: `단일 아이콘 · ${size}²`,
        path,
        spec: null,
        children: [{ name, ok: true }],
        dataUrl,
        verdict: { human: `생성 성공 — 시드 ${r.seed}`, detail: `파일 ${r.filename} · seed ${r.seed}` },
      });
      setMessage("아이콘 생성 완료 — 가운데에서 확인한다.");
      log("아이콘", `생성 성공 — 시드 ${r.seed}${path ? ` · 저장: ${path}` : ""}`);
    } catch (e) {
      setMessage(`아이콘 생성 실패: ${firstLine(String(e))}`);
      log("아이콘", `생성 실패: ${firstLine(String(e))}`, String(e));
    } finally {
      setBusy(false);
      endDirect();
    }
  }

  return (
    <section className="insp-section">
      <div className="insp-title">단일 — 아이콘 한 장</div>
      <label className="field">
        <span>프롬프트</span>
        <textarea
          rows={2}
          value={prompt}
          onChange={(e) => setPrompt(e.currentTarget.value)}
          placeholder="a red potion bottle, game item icon, crisp pixel art"
          disabled={!k.reachable || busy}
        />
      </label>
      <label className="field">
        <span>네거티브</span>
        <input
          value={negative}
          onChange={(e) => setNegative(e.currentTarget.value)}
          disabled={!k.reachable || busy}
        />
      </label>
      <div className="field-row">
        <label className="field small">
          <span>시드 (비우면 무작위)</span>
          <input
            value={seedText}
            onChange={(e) => setSeedText(e.currentTarget.value)}
            placeholder="123"
            disabled={!k.reachable || busy}
          />
        </label>
        <label className="field small">
          <span>크기</span>
          <select value={size} onChange={(e) => setSize(Number(e.currentTarget.value))} disabled={!k.reachable || busy}>
            <option value={512}>512²</option>
            <option value={1024}>1024²</option>
          </select>
        </label>
      </div>
      <button type="button" onClick={() => void onRun()} disabled={!k.reachable || busy || !promptOk}>
        {busy ? "생성 중…" : "아이콘 생성"}
      </button>
      {!promptOk && <p className="message">먼저 이 아이콘을 묘사하는 프롬프트를 쓴다</p>}
      {!k.reachable && <p className="muted">ComfyUI 기동 후 생성 가능 — 설정에서 기동한다.</p>}
      {message && <p className="message">{message}</p>}
    </section>
  );
}

// --- 아이콘 — 목록 배치 (지워진 Icons.tsx BatchSection 에서 인자 그대로) ---------

function phaseLabel(p: string) {
  return p === "generating" ? "생성" : p === "processing" ? "후처리" : p === "assembling" ? "시트 조립" : "완료";
}

function IconsBatchSection() {
  const k = useKindStudio();
  const { log, beginDirect, endDirect } = useActivity();
  const [listText, setListText] = useState(
    "red potion|a red potion bottle, game item icon, crisp pixel art\nblue potion|a blue potion bottle, game item icon, crisp pixel art\nsmall sword|a small sword, game item icon, crisp pixel art",
  );
  const [cellSize, setCellSize] = useState(32);
  const [outputDir, setOutputDir] = useState("");
  const [busy, setBusy] = useState(false);
  const [progress, setProgress] = useState<BatchProgress | null>(null);
  const [report, setReport] = useState<BatchReportWire | null>(null);
  const [message, setMessage] = useState<string | null>(null);

  const items: BatchItemInput[] = [];
  const invalid: string[] = [];
  for (const line of listText.split("\n")) {
    const t = line.trim();
    if (t === "") continue;
    const sep = t.indexOf("|");
    if (sep <= 0) {
      invalid.push(t);
      continue;
    }
    items.push({ name: t.slice(0, sep).trim(), prompt: t.slice(sep + 1).trim() });
  }

  useEffect(() => {
    let unlisten: UnlistenFn | undefined;
    listen<BatchProgress>("batch-progress", (e) => setProgress(e.payload)).then((u) => {
      unlisten = u;
    });
    return () => unlisten?.();
  }, []);

  async function onRun() {
    setBusy(true);
    beginDirect();
    setMessage(null);
    setReport(null);
    setProgress(null);
    log("아이콘", `목록 배치 시작 — ${items.length}건 (첫 회는 모델 로드로 수십 초)`);
    try {
      const r = await invoke<BatchReportWire>("batch_generate_icons", {
        items,
        cellSize,
        // 배치 시트·런 기록의 이름 — 첫 항목 이름(없으면 "아이콘 배치"). 백엔드가 살균한다.
        assetId: items[0]?.name || "아이콘 배치",
        negative: null,
        detailBias: null,
        outputDir: outputDir.trim() || null,
      });
      setReport(r);
      setMessage(`배치 완료 — 성공 ${r.success_count}/${items.length} · 셀 ${r.cell_size}px`);
      log("아이콘", `목록 배치 완료 — 성공 ${r.success_count}/${items.length} · 셀 ${r.cell_size}px`);
      if (r.sheet_png_base64) {
        const dataUrl = `data:image/png;base64,${r.sheet_png_base64}`;
        const firstName = r.results.find((x) => x.status === "success")?.name;
        const path = await saveSheet("icons", dataUrl, firstName ?? "아이콘 세트");
        // 배치 시트도 한 행 배치(batch.rs SheetLayout — 성공 항목 수 = 칸 수)다.
        k.registerResult({
          kind: "icons",
          name: firstName ? `${firstName} 세트` : "아이콘 세트",
          note: `성공 ${r.success_count}/${items.length} · 셀 ${r.cell_size}px`,
          path,
          spec: { rows: 1, cols: Math.max(1, r.success_count), cell: cellSize },
          children: r.results.map((x) => ({ name: x.name, ok: x.status === "success" })),
          dataUrl,
          verdict: null,
        });
      }
    } catch (e) {
      setMessage(`배치 실패: ${firstLine(String(e))}`);
      log("아이콘", `목록 배치 실패: ${firstLine(String(e))}`, String(e));
    } finally {
      setBusy(false);
      endDirect();
    }
  }

  return (
    <section className="insp-section">
      <div className="insp-title">목록 배치 — 여러 아이콘을 한 시트로</div>
      <label className="field">
        <span>목록 — 한 줄에 하나: 이름|프롬프트</span>
        <textarea
          rows={6}
          value={listText}
          onChange={(e) => setListText(e.currentTarget.value)}
          disabled={!k.reachable || busy}
        />
      </label>
      {invalid.length > 0 && (
        <p className="message">
          {invalid.length}줄이 "이름|프롬프트" 형태가 아니다 — 조용히 건너뛰지 않는다
        </p>
      )}
      <div className="field-row">
        <label className="field small">
          <span>아이콘 크기</span>
          <select
            value={cellSize}
            onChange={(e) => setCellSize(Number(e.currentTarget.value))}
            disabled={!k.reachable || busy}
          >
            <option value={16}>16</option>
            <option value={32}>32</option>
          </select>
        </label>
      </div>
      <BrowseField
        small
        label="저장 폴더 (선택)"
        value={outputDir}
        onChange={setOutputDir}
        placeholder="D:\game\Assets\Art\icons"
        directory
        disabled={!k.reachable || busy}
      />
      <button
        type="button"
        onClick={() => void onRun()}
        disabled={!k.reachable || busy || items.length === 0 || invalid.length > 0}
      >
        {busy ? "배치 실행 중…" : `배치 실행 (${items.length}건)`}
      </button>
      {!k.reachable && <p className="muted">ComfyUI 기동 후 배치 가능</p>}
      {progress && busy && (
        <p className="message">
          [{progress.index + 1}/{progress.total}] {progress.item} — {phaseLabel(progress.phase)}
        </p>
      )}
      {report && (
        <ul className="batch-results">
          {report.results.map((r) => (
            <li key={r.name} className={r.status === "success" ? "ok" : "err"}>
              {r.status === "success"
                ? `${r.name} — 성공 (시드 ${r.seed}, ${r.attempts}회)`
                : `${r.name} — 실패: ${r.reason}`}
            </li>
          ))}
        </ul>
      )}
      {message && <p className="message">{message}</p>}
    </section>
  );
}

// --- 아이콘 — 큐에 추가 (지워진 Icons.tsx QueueSection 에서 그대로) --------------

function IconsQueueSection() {
  const k = useKindStudio();
  const { log } = useActivity();
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState<string | null>(null);
  const { enabled: autoDrain, setEnabled: setAutoDrain, drain } = useQueueAutoDrain();

  async function onEnqueue(args: QueueEnqueueArgs) {
    setBusy(true);
    try {
      await invoke("queue_enqueue", args);
      if (autoDrain) {
        try {
          const r = await drain();
          const text = `큐 등록+실행 — 완료 ${r.done} · 실패 ${r.failed}`;
          setMessage(text);
          log("큐", text);
        } catch (e) {
          const text = `등록 완료 · 자동 실행 실패: ${firstLine(String(e))}`;
          setMessage(text);
          log("큐", text, String(e));
        }
      } else {
        setMessage("등록 완료 — 실행은 상단 '큐' 패널의 직접 실행으로.");
        log("큐", "등록 완료 — 자동 실행 꺼짐(상단 큐 패널에서 직접 실행)");
      }
    } catch (e) {
      const text = `제출 실패: ${firstLine(String(e))}`;
      setMessage(text);
      log("큐", text, String(e));
    } finally {
      setBusy(false);
    }
  }

  return (
    <section className="insp-section">
      <div className="insp-title">큐에 추가</div>
      <QueueEnqueueForm disabled={!k.reachable || busy} onSubmit={onEnqueue} />
      <label className="field small">
        <span>
          <input
            type="checkbox"
            checked={autoDrain}
            onChange={(e) => setAutoDrain(e.currentTarget.checked)}
          />{" "}
          제출 뒤 자동 실행
        </span>
      </label>
      {message && <p className="message">{message}</p>}
      <p className="muted">대기·실행 목록은 상단 '큐' 요약을 누르면 열리는 패널에서 본다.</p>
    </section>
  );
}

// --- 아이콘 — 결과 -------------------------------------------------------------

function IconsResultSection() {
  const k = useKindStudio();
  const item = k.selectedItem;
  const verdict = k.verdictFor(item);
  return (
    <section className="insp-section">
      <div className="insp-title">결과</div>
      {item ? (
        <>
          <p className="message">{item.name} — {item.note}</p>
          {item.children.length > 1 && (
            <ul className="batch-results">
              {item.children.map((c) => (
                <li key={c.name} className={c.ok ? "ok" : "err"}>
                  {c.ok ? `${c.name} — 성공` : `${c.name} — 실패`}
                </li>
              ))}
            </ul>
          )}
          {item.path ? (
            <p className="muted">시트 파일: {item.path}</p>
          ) : (
            <p className="muted">저장 파일이 없다 — 이 세션에만 보인다.</p>
          )}
        </>
      ) : verdict ? (
        <VerdictSummary human={verdict.human} detail={verdict.detail} />
      ) : (
        <p className="muted">만들면 결과가 가운데에 보인다 — 트리에서 고르면 여기에 요약이 온다.</p>
      )}
    </section>
  );
}

// --- 타일 (지워진 TilesetForm 에서 인자 그대로) ----------------------------------

function TilesInspector() {
  const k = useKindStudio();
  const { log, beginDirect, endDirect } = useActivity();
  const [prompt, setPrompt] = useState("");
  const [negative, setNegative] = useState("");
  const [seed, setSeed] = useState("");
  const [tileSize, setTileSize] = useState<number>(32);
  const [assetId, setAssetId] = useState("");
  const [outputDir, setOutputDir] = useState("");
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState<string | null>(null);
  const [progress, setProgress] = useState<T6Progress | null>(null);
  const verdict = k.verdictFor(k.selectedItem);

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    listen<T6Progress>("t6-progress", (e) => setProgress(e.payload)).then((u) => {
      unlisten = u;
    });
    return () => unlisten?.();
  }, []);

  async function onRun() {
    if (tileSize !== 16 && tileSize !== 32) {
      setMessage("타일 크기는 16 또는 32 중 하나다");
      return;
    }
    setBusy(true);
    beginDirect();
    setMessage(null);
    const name = assetId.trim() || nameFromPrompt(prompt, "타일셋");
    log("타일", `만들기 시작 — ${name} (첫 회는 모델 로드로 수십 초)`);
    try {
      const r = await invoke<T6ResultWire>("t6_generate_tileset", {
        prompt: prompt.trim(),
        negative: negative.trim() || null,
        seed: seed.trim() || null,
        tileSize,
        assetId: assetId.trim() || null,
        outputDir: outputDir.trim() || null,
      });
      const doneNote = `타일셋 완료 — ${r.cuts}컷 · 이음새 ${seamVerdictHuman(r.g8Before.verdict)}→${seamVerdictHuman(r.g8After.verdict)} · 시드 ${r.seed}`;
      setMessage(doneNote);
      log("타일", doneNote);
      const dataUrl = `data:image/png;base64,${r.sheetPngBase64}`;
      const path = await saveSheet("tiles", dataUrl, name);
      k.registerResult({
        kind: "tiles",
        name,
        note: `컷 ${r.cuts} · 타일 ${r.tileSize}px · 시드 ${r.seed}`,
        path,
        spec: { rows: 1, cols: Math.max(1, r.cuts), cell: r.tileSize },
        children: [],
        dataUrl,
        verdict: {
          human:
            r.g8After.verdict === "pass"
              ? "이음새 사용 가능 — 반복 타일로 쓸 수 있다"
              : "이음새 참고용 — 고주파 질감은 알려진 한계 (자세히에 수치)",
          detail: JSON.stringify(
            { 이음새_이전: r.g8Before, 이음새_이후: r.g8After, cuts: r.cuts, tileSize: r.tileSize, seed: r.seed },
            null,
            2,
          ),
        },
      });
    } catch (e) {
      setMessage(`타일셋 생성 실패: ${firstLine(String(e))}`);
      log("타일", `생성 실패: ${firstLine(String(e))}`, String(e));
    } finally {
      setBusy(false);
      endDirect();
    }
  }

  return (
    <>
      <section className="insp-section">
        <div className="insp-title">만들기 — 이어지는 타일셋 (오프셋 블렌드 시밀러 · 47종 파생)</div>
        <label className="field">
          <span>타일 프롬프트</span>
          <textarea
            rows={2}
            value={prompt}
            onChange={(e) => setPrompt(e.currentTarget.value)}
            placeholder="seamless grass texture for a 2d game, dense uniform pixel art grass, top-down view, no objects"
            disabled={!k.reachable || busy}
          />
        </label>
        <label className="field">
          <span>네거티브</span>
          <input
            value={negative}
            onChange={(e) => setNegative(e.currentTarget.value)}
            placeholder="borders, frame, objects, characters, text"
            disabled={!k.reachable || busy}
          />
        </label>
        {/* 공용 2단 구조 — 좁으면 1단으로 접힌다(field-row — studio-kinds.css) */}
        <div className="field-row kind-form-row">
          <label className="field small">
            <span>타일 크기 (16|32)</span>
            <select value={tileSize} onChange={(e) => setTileSize(Number(e.currentTarget.value))} disabled={!k.reachable || busy}>
              <option value={16}>16</option>
              <option value={32}>32</option>
            </select>
          </label>
          <label className="field small">
            <span>시드 (비우면 무작위)</span>
            <input value={seed} onChange={(e) => setSeed(e.currentTarget.value)} placeholder="123" disabled={!k.reachable || busy} />
          </label>
        </div>
        <div className="field-row kind-form-row">
          <label className="field small">
            <span>에셋 ID (선택)</span>
            <input value={assetId} onChange={(e) => setAssetId(e.currentTarget.value)} placeholder="t6-tileset" disabled={!k.reachable || busy} />
          </label>
        </div>
        <BrowseField
          small
          label="출력 폴더 (선택 — curated/ 납품)"
          value={outputDir}
          onChange={setOutputDir}
          placeholder="D:\game\Assets\Art\tiles"
          directory
          disabled={!k.reachable || busy}
        />
        <button type="button" onClick={() => void onRun()} disabled={!k.reachable || busy}>
          {busy ? "타일셋 생성 중…" : "타일셋 생성"}
        </button>
        {progress && busy && (
          <p className="muted">{t6ProgressHuman(progress.stage, progress.detail)}</p>
        )}
        {!k.reachable && <p className="muted">ComfyUI 기동 후 생성 가능 — 설정에서 기동한다.</p>}
        {message && <p className="message">{message}</p>}
      </section>
      <section className="insp-section">
        <div className="insp-title">결과</div>
        {verdict ? (
          <VerdictSummary human={verdict.human} detail={verdict.detail} />
        ) : busy ? (
          <p className="message">만드는 중…</p>
        ) : (
          <p className="muted">만들면 시트가 가운데에, 이음새 판정이 여기에 보인다.</p>
        )}
        {k.selectedItem && <p className="muted">선택: {k.selectedItem.name} — {k.selectedItem.note}</p>}
      </section>
    </>
  );
}

// --- 텍스처 (지워진 Textures.tsx T7Section 에서 인자 그대로) ---------------------

function TexturesInspector() {
  const k = useKindStudio();
  const { log, beginDirect, endDirect } = useActivity();
  const [prompt, setPrompt] = useState("weathered stone brick wall texture, top-down, uniform rough masonry");
  const [size, setSize] = useState(512);
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState<string | null>(null);
  const verdict = k.verdictFor(k.selectedItem);

  async function onRun() {
    setBusy(true);
    beginDirect();
    setMessage(null);
    const name = nameFromPrompt(prompt, "텍스처");
    log("텍스처", `만들기 시작 — ${name} (첫 회는 모델 로드로 수십 초)`);
    try {
      const r = await invoke<T7Wire>("t7_generate_texture", {
        prompt: prompt.trim(),
        negative: null,
        seed: null,
        size,
        outputDir: null,
      });
      const doneNote = `시밀러 텍스처 완료 — ${r.size}² 시드 ${r.seed} · 이음새 ${seamVerdictHuman(r.before.verdict)}→${seamVerdictHuman(r.after.verdict)}`;
      setMessage(doneNote);
      log("텍스처", doneNote);
      const dataUrl = `data:image/png;base64,${r.texture_png_base64}`;
      const path = await saveSheet("textures", dataUrl, name);
      k.registerResult({
        kind: "textures",
        name,
        note: `${r.size}² · 시드 ${r.seed}`,
        path,
        spec: null,
        children: [],
        dataUrl,
        verdict: {
          human:
            r.after.verdict === "pass"
              ? "이음새 사용 가능 — 반복 질감으로 쓸 수 있다"
              : "이음새 참고용 — 고주파 질감은 알려진 한계 (자세히에 수치)",
          detail: JSON.stringify(
            { 이음새_이전: r.before, 이음새_이후: r.after, 크기: r.size, seed: r.seed },
            null,
            2,
          ),
        },
      });
    } catch (e) {
      setMessage(`텍스처 생성 실패: ${firstLine(String(e))}`);
      log("텍스처", `생성 실패: ${firstLine(String(e))}`, String(e));
    } finally {
      setBusy(false);
      endDirect();
    }
  }

  return (
    <>
      <section className="insp-section">
        <div className="insp-title">만들기 — 반복되는 질감 한 장 (512 또는 1024)</div>
        <label className="field">
          <span>텍스처 프롬프트 (배경이 곧 콘텐츠 — 크로마 배경 금지)</span>
          <input value={prompt} onChange={(e) => setPrompt(e.currentTarget.value)} disabled={!k.reachable || busy} />
        </label>
        <div className="field-row kind-form-row">
          <label className="field small">
            <span>출력 크기 (512 또는 1024)</span>
            <select value={size} onChange={(e) => setSize(Number(e.currentTarget.value))} disabled={!k.reachable || busy}>
              <option value={512}>512</option>
              <option value={1024}>1024</option>
            </select>
          </label>
          <span className="kind-run-cell">
            <button type="button" onClick={() => void onRun()} disabled={!k.reachable || busy}>
              {busy ? "시밀러 텍스처 생성 중…" : "시밀러 텍스처 생성"}
            </button>
          </span>
        </div>
        {!k.reachable && <p className="muted">ComfyUI 기동 후 생성 가능 — 설정에서 기동한다.</p>}
        {message && <p className="message">{message}</p>}
      </section>
      <section className="insp-section">
        <div className="insp-title">결과</div>
        {verdict ? (
          <VerdictSummary human={verdict.human} detail={verdict.detail} />
        ) : busy ? (
          <p className="message">만드는 중…</p>
        ) : (
          <p className="muted">만들면 텍스처가 가운데에, 이음새 검사 결과가 여기에 보인다.</p>
        )}
        {k.selectedItem && <p className="muted">선택: {k.selectedItem.name} — {k.selectedItem.note}</p>}
      </section>
    </>
  );
}

// --- VFX (지워진 Vfx.tsx T8Section 에서 인자 그대로) -----------------------------

/** VFX 종류 사람 말 — select 옵션과 트리 이름이 쓴다. */
const VFX_KIND_NAMES: Record<string, string> = { fire: "불", smoke: "연기", water: "물" };

function VfxInspector() {
  const k = useKindStudio();
  const { log, beginDirect, endDirect } = useActivity();
  const [kind, setKind] = useState("fire");
  const [intensity, setIntensity] = useState(1.0);
  const [seed, setSeed] = useState("");
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState<string | null>(null);
  const verdict = k.verdictFor(k.selectedItem);

  async function onRun() {
    setBusy(true);
    beginDirect();
    setMessage(null);
    const name = VFX_KIND_NAMES[kind] ?? kind;
    log("VFX", `만들기 시작 — ${name} (계산 방식 — ComfyUI 없이도 만든다)`);
    try {
      const r = await invoke<T8Wire>("t8_generate_vfx", {
        kind,
        seed: seed.trim() ? Number(seed) : null,
        frames: null,
        intensity,
        cellSize: 32,
        assetId: null,
        outputDir: null,
      });
      const loopHuman =
        r.loop.kind === "loop"
          ? "연속 반복 루프 — 반복 애니메이션으로 사용할 수 있다"
          : r.loop.kind === "partial"
            ? "부분 반복 — 일부 구간만 반복된다 (자세히에 수치)"
            : "한 번 재생형 — 반복 구간이 없다";
      const doneNote = `VFX 완료 — ${r.frames}프레임 · 루프 판정 ${loopHuman.split(" — ")[0]}`;
      setMessage(doneNote);
      log("VFX", doneNote);
      const dataUrl = `data:image/png;base64,${r.sheetPngBase64}`;
      const path = await saveSheet("vfx", dataUrl, name);
      k.registerResult({
        kind: "vfx",
        name,
        note: `${r.frames}프레임 · 셀 ${r.cellSize}px · 시드 ${r.seed}`,
        path,
        spec: vfxSheetSpec(r.frames, r.cellSize),
        children: [],
        dataUrl,
        verdict: {
          human: loopHuman,
          detail: JSON.stringify(
            { 루프_판정: r.loop, 프레임: r.frames, 셀_크기: r.cellSize, seed: r.seed },
            null,
            2,
          ),
        },
      });
    } catch (e) {
      setMessage(`VFX 생성 실패: ${firstLine(String(e))}`);
      log("VFX", `생성 실패: ${firstLine(String(e))}`, String(e));
    } finally {
      setBusy(false);
      endDirect();
    }
  }

  return (
    <>
      <section className="insp-section">
        <div className="insp-title">만들기 — 불 · 연기 · 물 (생성 모델 없이 만든다)</div>
        <div className="field-row kind-form-row">
          <label className="field small">
            <span>종류</span>
            <select value={kind} onChange={(e) => setKind(e.currentTarget.value)} disabled={busy}>
              <option value="fire">불</option>
              <option value="smoke">연기</option>
              <option value="water">물</option>
            </select>
          </label>
          <label className="field small">
            <span>강도 (0.0~2.0)</span>
            <input
              value={intensity}
              onChange={(e) => {
                const v = Number(e.currentTarget.value);
                if (!Number.isNaN(v) && v >= 0 && v <= 2) setIntensity(v);
              }}
              disabled={busy}
            />
          </label>
        </div>
        <div className="field-row kind-form-row">
          <label className="field small">
            <span>시드 (비우면 결정론 기본)</span>
            <input value={seed} onChange={(e) => setSeed(e.currentTarget.value)} placeholder="123" disabled={busy} />
          </label>
          <span className="kind-run-cell">
            <button type="button" onClick={() => void onRun()} disabled={busy}>
              {busy ? "VFX 렌더 중…" : "VFX 시트 생성"}
            </button>
          </span>
        </div>
        <p className="muted">효과는 생성 모델 없이 계산으로 만든다 — ComfyUI 연결과 무관하다.</p>
        {message && <p className="message">{message}</p>}
      </section>
      <section className="insp-section">
        <div className="insp-title">결과</div>
        {verdict ? (
          <VerdictSummary human={verdict.human} detail={verdict.detail} />
        ) : busy ? (
          <p className="message">만드는 중…</p>
        ) : (
          <p className="muted">만들면 가운데에서 프레임이 재생되고 루프 판정이 여기에 보인다.</p>
        )}
        {k.selectedItem && <p className="muted">선택: {k.selectedItem.name} — {k.selectedItem.note}</p>}
      </section>
    </>
  );
}

// --- 전환 -----------------------------------------------------------------------

export function KindInspector() {
  const k = useKindStudio();
  if (k.kindScreen === "library") return <KenneyAdoptPanel />;
  if (k.kindScreen === "icons") {
    return (
      <div className="inspector">
        <IconsSingleSection />
        <IconsBatchSection />
        <IconsQueueSection />
        <IconsResultSection />
      </div>
    );
  }
  return (
    <div className="inspector">
      {k.kindScreen === "tiles" && <TilesInspector />}
      {k.kindScreen === "textures" && <TexturesInspector />}
      {k.kindScreen === "vfx" && <VfxInspector />}
    </div>
  );
}
