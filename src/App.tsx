import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import Review from "./screens/Review";
import { buildEnqueueArgs, QUEUE_KINDS, QUEUE_WIDTHS } from "./queueForm";
import { BrowseField } from "./components/BrowseField";
import "./App.css";

type Screen = "create" | "review";

type GpuInfo = { index: number; name: string; vram_mb: number };

type ComfyStatus = {
  reachable: boolean;
  port: number;
  spawned_by_app: boolean;
  system_stats: {
    system?: { comfyui_version?: string; python_version?: string };
    devices?: { name: string; vram_total: number }[];
  } | null;
  error: string | null;
};

type RuntimeInfo = {
  root: string;
  python: string;
  python_exists: boolean;
  main_py_exists: boolean;
  port: number;
  use_sage_attention: boolean;
};

type GenResult = { image_data_url: string; filename: string; seed: number };

type GenError = {
  status: "held" | "failed";
  kind: string; // retryable_exhausted | pre_submission_rejected
  attempts: number;
  last_error: string;
  seeds: number[];
  message: string;
};

type TemplateInfo = { id: string; label: string; required_params: string[] };

type ComfyProgress = {
  kind: string; // execution_start | executing | progress | execution_success | execution_error | ws_closed
  node: string | null;
  value: number | null;
  max: number | null;
  prompt_id: string | null;
  message: string | null;
};

function progressLabel(p: ComfyProgress): string {
  switch (p.kind) {
    case "execution_start":
      return "실행 시작";
    case "executing":
      return p.node ? `노드 ${p.node} 실행 중` : "실행 종료 대기";
    case "progress": {
      const pct =
        p.value != null && p.max ? Math.round((p.value / p.max) * 100) : null;
      return `샘플링 ${p.value ?? "?"}/${p.max ?? "?"}${pct != null ? ` (${pct}%)` : ""}`;
    }
    case "execution_success":
      return "완료 (execution_success)";
    case "execution_error":
      return `실패 (execution_error)${p.message ? `: ${p.message}` : ""}`;
    case "ws_closed":
      return `스트림 종료${p.message ? ` — ${p.message}` : ""}`;
    default:
      return p.kind;
  }
}

// Sensible per-template dimensions; the engine only requires width/height
// to be supplied, so the UI owns the defaults until a settings screen exists.
const TEMPLATE_DIMS: Record<string, { width: number; height: number }> = {
  t1_icon: { width: 1024, height: 1024 },
  t3_master_still: { width: 832, height: 1216 },
};

const DEFAULT_PROMPT = "a red potion bottle, game item icon, crisp pixel art";
const DEFAULT_NEGATIVE = "blurry, low quality";

function App() {
  const [screen, setScreen] = useState<Screen>("create");
  const [status, setStatus] = useState<ComfyStatus | null>(null);
  const [gpus, setGpus] = useState<GpuInfo[]>([]);
  const [runtime, setRuntime] = useState<RuntimeInfo | null>(null);
  const [templates, setTemplates] = useState<TemplateInfo[]>([]);
  const [templateId, setTemplateId] = useState("");
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState<string | null>(null);

  const [prompt, setPrompt] = useState(DEFAULT_PROMPT);
  const [negative, setNegative] = useState(DEFAULT_NEGATIVE);
  const [seed, setSeed] = useState("");
  const [reference, setReference] = useState(""); // 로컬 파일 경로 (선택 — T3 img2img)
  const [genBusy, setGenBusy] = useState(false);
  const [genMessage, setGenMessage] = useState<string | null>(null);
  const [result, setResult] = useState<GenResult | null>(null);
  const [progress, setProgress] = useState<ComfyProgress | null>(null);

  // ComfyUI WS 이벤트는 Rust가 emit하는 "comfy-progress"로 도착한다.
  // 항상 구독해 둔다 — 이벤트는 세션 uuid로 필터링되어 온다.
  useEffect(() => {
    let unlisten: UnlistenFn | undefined;
    listen<ComfyProgress>("comfy-progress", (e) => setProgress(e.payload)).then(
      (u) => {
        unlisten = u;
      },
    );
    return () => unlisten?.();
  }, []);

  const refresh = useCallback(async () => {
    try {
      setStatus(await invoke<ComfyStatus>("comfy_status"));
    } catch (e) {
      setMessage(String(e));
    }
  }, []);

  useEffect(() => {
    refresh();
    const t = setInterval(refresh, 3000);
    return () => clearInterval(t);
  }, [refresh]);

  useEffect(() => {
    invoke<GpuInfo[]>("comfy_gpus").then(setGpus).catch(() => setGpus([]));
    invoke<RuntimeInfo>("comfy_runtime_info").then(setRuntime).catch(() => setRuntime(null));
    invoke<TemplateInfo[]>("templates_list")
      .then((list) => {
        setTemplates(list);
        if (list.length > 0) setTemplateId((cur) => cur || list[0].id);
      })
      .catch(() => setTemplates([]));
  }, []);

  async function onStart() {
    setBusy(true);
    setMessage(null);
    try {
      const s = await invoke<ComfyStatus>("comfy_start");
      setStatus(s);
      setMessage(s.spawned_by_app ? "ComfyUI 기동 완료" : "이미 실행 중인 인스턴스에 연결됨");
    } catch (e) {
      setMessage(`기동 실패: ${e}`);
    } finally {
      setBusy(false);
    }
  }

  async function onStop() {
    setBusy(true);
    setMessage(null);
    try {
      setMessage(await invoke<string>("comfy_stop"));
    } catch (e) {
      setMessage(`정지 실패: ${e}`);
    } finally {
      setBusy(false);
      refresh();
    }
  }

  async function onGenerate(e: React.FormEvent) {
    e.preventDefault();
    const dims = TEMPLATE_DIMS[templateId] ?? { width: 1024, height: 1024 };
    const params: Record<string, unknown> = {
      prompt,
      negative,
      width: dims.width,
      height: dims.height,
    };
    if (seed.trim() !== "") params.seed = Number(seed); // omitted = random
    if (reference.trim() !== "") params.reference_image = reference.trim(); // T3 → img2img
    setGenBusy(true);
    setGenMessage("생성 중… (첫 회는 모델 로드로 수십 초)");
    setResult(null);
    setProgress(null);
    try {
      const r = await invoke<GenResult>("comfy_generate", {
        template: templateId,
        params,
      });
      setResult(r);
      setGenMessage(null);
    } catch (err) {
      // Rust가 구조화한 GenerationError(status: held|failed) — 무음 폴밑 금지.
      const e = err as Partial<GenError> | string;
      if (typeof e === "object" && e !== null && "message" in e) {
        const label = e.status === "held" ? "보류" : "실패";
        setGenMessage(`[${label}] ${e.attempts}회 시도 — ${e.message}`);
      } else {
        setGenMessage(`생성 실패: ${err}`);
      }
    } finally {
      setGenBusy(false);
    }
  }

  const reachable = status?.reachable ?? false;
  const badge = !status ? "badge unknown" : reachable ? "badge ok" : "badge down";
  const badgeText = !status
    ? "확인 중"
    : reachable
      ? `준비 완료 :${status.port}${status.spawned_by_app ? "" : " (attach)"}`
      : "정지";
  const device = status?.system_stats?.devices?.[0];
  const vramGb = device ? (device.vram_total / 1024 ** 3).toFixed(1) : null;

  return (
    <main className="container">
      <header className="topbar">
        <h1>AssetSmith</h1>
        <nav className="screen-tabs">
          <button
            className={`tab${screen === "create" ? " tab-active" : ""}`}
            onClick={() => setScreen("create")}
          >
            생성
          </button>
          <button
            className={`tab${screen === "review" ? " tab-active" : ""}`}
            onClick={() => setScreen("review")}
          >
            Review
          </button>
        </nav>
        <span className={badge}>{badgeText}</span>
      </header>

      {screen === "review" && <Review />}
      {screen === "create" && (
        <>
      <section className="card">
        <div className="card-title">ComfyUI 런타임</div>
        <div className="actions">
          <button onClick={onStart} disabled={busy || reachable}>
            기동
          </button>
          <button onClick={onStop} disabled={busy || !status?.spawned_by_app}>
            정지
          </button>
        </div>
        {runtime && (
          <dl className="kv">
            <dt>런타임 루트</dt>
            <dd className={runtime.python_exists && runtime.main_py_exists ? "" : "bad"}>
              {runtime.root}
              {runtime.python_exists && runtime.main_py_exists
                ? ""
                : " — 실행 파일/main.py 없음"}
            </dd>
            <dt>SageAttention</dt>
            <dd>{runtime.use_sage_attention ? "켜짐" : "꺼짐"}</dd>
            {status?.system_stats?.system?.comfyui_version && (
              <>
                <dt>ComfyUI 버전</dt>
                <dd>{status.system_stats.system.comfyui_version}</dd>
              </>
            )}
            {device && (
              <>
                <dt>연산 장치</dt>
                <dd>
                  {device.name} · {vramGb}GB
                </dd>
              </>
            )}
          </dl>
        )}
        {message && <p className="message">{message}</p>}
      </section>

      <section className="card">
        <div className="card-title">테스트 생성 (SDXL)</div>
        <form onSubmit={onGenerate} className="gen-form">
          <label className="field">
            <span>템플릿</span>
            <select
              value={templateId}
              onChange={(e) => setTemplateId(e.currentTarget.value)}
              disabled={!reachable || genBusy || templates.length === 0}
            >
              {templates.length === 0 && <option value="">템플릿 없음</option>}
              {templates.map((t) => (
                <option key={t.id} value={t.id}>
                  {t.label}
                </option>
              ))}
            </select>
          </label>
          <label className="field">
            <span>프롬프트</span>
            <textarea
              rows={2}
              value={prompt}
              onChange={(e) => setPrompt(e.currentTarget.value)}
              disabled={!reachable || genBusy}
            />
          </label>
          <label className="field">
            <span>네거티브</span>
            <input
              value={negative}
              onChange={(e) => setNegative(e.currentTarget.value)}
              disabled={!reachable || genBusy}
            />
          </label>
          <div className="field-row">
            <label className="field small">
              <span>시드 (비우면 무작위)</span>
              <input
                value={seed}
                onChange={(e) => setSeed(e.currentTarget.value)}
                placeholder="123"
                disabled={!reachable || genBusy}
              />
            </label>
            <button type="submit" disabled={!reachable || genBusy}>
              {genBusy ? "생성 중…" : "생성"}
            </button>
          </div>
          <BrowseField
            label="레퍼런스 이미지 경로 (선택 — T3에서 img2img로 반영)"
            value={reference}
            onChange={setReference}
            placeholder="D:\path\to\reference.png"
            filters={[{ name: "이미지", extensions: ["png", "jpg", "jpeg", "webp"] }]}
            disabled={!reachable || genBusy}
          />
        </form>
        {genMessage && <p className="message">{genMessage}</p>}
        {progress && <ProgressBar p={progress} />}
        {result && (
          <div className="result">
            <img src={result.image_data_url} alt="generated" />
            <div className="result-meta">
              {result.filename} · seed {result.seed}
            </div>
          </div>
        )}
        {!reachable && <p className="muted">ComfyUI 기동 후 생성 가능</p>}
      </section>

      <BatchSection reachable={reachable} />

      <T4Section reachable={reachable} />

      <T5Section reachable={reachable} />
      <T6Section reachable={reachable} />

      <T7Section reachable={reachable} />

      <T8Section reachable={reachable} />

      <QueueSection reachable={reachable} />

      <KenneySection reachable={reachable} />

      <section className="card">
        <div className="card-title">GPU</div>
        <div className="chips">
          {gpus.length === 0 && <span className="muted">nvidia-smi 감지 결과 없음</span>}
          {gpus.map((g) => (
            <span key={g.index} className="chip">
              GPU{g.index} · {g.name} · {(g.vram_mb / 1024).toFixed(1)}GB
            </span>
          ))}
        </div>
      </section>
        </>
      )}
    </main>
  );
}

// T2 아이콘 배치 — 목록(이름|프롬프트 한 줄씩) → 순차 생성 → 시트.
// 항목별 진행은 batch-progress 이벤트, 결과 상태는 전 항목이 보인다(조용한
// 누락 금지 — 실패 아이콘은 시트에서 제외되고 이유가 목록에 남는다).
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

type BatchProgress = {
  index: number;
  total: number;
  item: string;
  phase: string;
};

function BatchSection({ reachable }: { reachable: boolean }) {
  const [listText, setListText] = useState(
    "red potion|a red potion bottle, game item icon, crisp pixel art\nblue potion|a blue potion bottle, game item icon, crisp pixel art\nsmall sword|a small sword, game item icon, crisp pixel art",
  );
  const [cellSize, setCellSize] = useState(32);
  const [outputDir, setOutputDir] = useState("");
  const [busy, setBusy] = useState(false);
  const [progress, setProgress] = useState<BatchProgress | null>(null);
  const [report, setReport] = useState<BatchReportWire | null>(null);
  const [message, setMessage] = useState<string | null>(null);

  useEffect(() => {
    let unlisten: UnlistenFn | undefined;
    listen<BatchProgress>("batch-progress", (e) => setProgress(e.payload)).then((u) => {
      unlisten = u;
    });
    return () => unlisten?.();
  }, []);

  const items: BatchItemInput[] = listText
    .split("\n")
    .map((l) => l.trim())
    .filter((l) => l.length > 0)
    .map((l) => {
      const [name, ...rest] = l.split("|");
      return { name: (name ?? "").trim(), prompt: rest.join("|").trim() };
    });
  const invalid = items.filter((i) => !i.name || !i.prompt);

  async function onRun() {
    setBusy(true);
    setMessage(null);
    setReport(null);
    setProgress(null);
    try {
      const r = await invoke<BatchReportWire>("batch_generate_icons", {
        items,
        cellSize,
        assetId: `batch-${new Date().toISOString().slice(0, 10)}`,
        negative: null,
        detailBias: null,
        outputDir: outputDir.trim() || null,
      });
      setReport(r);
      setMessage(`배치 완료 — 성공 ${r.success_count}/${r.results.length}`);
    } catch (e) {
      setMessage(`배치 실패: ${e}`);
    } finally {
      setBusy(false);
    }
  }

  const phaseLabel = (p: string) =>
    p === "generating" ? "생성" : p === "processing" ? "후처리" : p === "assembling" ? "조립" : "완료";

  return (
    <section className="card">
      <div className="card-title">T2 아이콘 배치 (목록 → 순차 생성 → 시트)</div>
      <label className="field">
        <span>목록 — 한 줄에 하나: 이름|프롬프트</span>
        <textarea
          rows={4}
          value={listText}
          onChange={(e) => setListText(e.currentTarget.value)}
          disabled={!reachable || busy}
        />
      </label>
      {invalid.length > 0 && (
        <p className="message">
          {invalid.length}줄이 "이름|프롬프트" 형태가 아니다 — 조용히 건너뛰지 않는다
        </p>
      )}
      <div className="field-row">
        <label className="field small">
          <span>셀 프리셋</span>
          <select
            value={cellSize}
            onChange={(e) => setCellSize(Number(e.currentTarget.value))}
            disabled={!reachable || busy}
          >
            <option value={16}>16</option>
            <option value={32}>32</option>
          </select>
        </label>
        <BrowseField
          small
          label="출력 폴더 (선택 — curated/ 납품)"
          value={outputDir}
          onChange={setOutputDir}
          placeholder="D:\game\Assets\Art\icons"
          directory
          disabled={!reachable || busy}
        />
        <button type="button" onClick={onRun} disabled={!reachable || busy || items.length === 0 || invalid.length > 0}>
          {busy ? "배치 실행 중…" : `배치 실행 (${items.length}건)`}
        </button>
      </div>
      {progress && busy && (
        <p className="message">
          [{progress.index + 1}/{progress.total}] {progress.item} — {phaseLabel(progress.phase)}
        </p>
      )}
      {report && (
        <>
          <ul className="batch-results">
            {report.results.map((r) => (
              <li key={r.name} className={r.status === "success" ? "ok" : "err"}>
                {r.status === "success"
                  ? `${r.name} — 성공 (seed ${r.seed}, ${r.attempts}회)`
                  : `${r.name} — 실패: ${r.reason}`}
              </li>
            ))}
          </ul>
          {report.sheet_png_base64 && (
            <div className="result">
              <img
                src={`data:image/png;base64,${report.sheet_png_base64}`}
                alt="batch sheet"
                className="sheet-preview"
              />
              <div className="result-meta">
                시트 {report.success_count}아이콘 · 셀 {report.cell_size}px · 2^n 캔버스
              </div>
            </div>
          )}
        </>
      )}
      {message && <p className="message">{message}</p>}
      {!reachable && <p className="muted">ComfyUI 기동 후 배치 가능</p>}
    </section>
  );
}

// T4 4방향 정지 — 승인된 마스터 스틸 → 2단계 앵커(front=마스터 참조 →
// left/right/back=앵커 참조, base 재부착 금지) → shared 팔레트 → 4방향 시트.
// 방향 게이트는 기록 전용 — 판정이 어긋나도 실패로 만들지 않는다.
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
  cell_size: number;
  sheet_png_base64?: string | null;
};

type T4Progress = { stage: number; direction: string; phase: string };

function T4Section({ reachable }: { reachable: boolean }) {
  const [masterPath, setMasterPath] = useState("");
  const [prompt, setPrompt] = useState("a knight in armor with a red plume");
  const [cellSize, setCellSize] = useState(32);
  const [busy, setBusy] = useState(false);
  const [progress, setProgress] = useState<T4Progress | null>(null);
  const [report, setReport] = useState<T4ReportWire | null>(null);
  const [message, setMessage] = useState<string | null>(null);

  useEffect(() => {
    let unlisten: UnlistenFn | undefined;
    listen<T4Progress>("t4-progress", (e) => setProgress(e.payload)).then((u) => {
      unlisten = u;
    });
    return () => unlisten?.();
  }, []);

  async function onRun() {
    setBusy(true);
    setMessage(null);
    setReport(null);
    setProgress(null);
    try {
      const r = await invoke<T4ReportWire>("t4_generate_sheet", {
        masterStillPath: masterPath.trim(),
        characterPrompt: prompt.trim(),
        negative: null,
        seed: null,
        cellSize,
        assetId: null,
        directions: null,
        detailBias: null,
        outputDir: null,
      });
      setReport(r);
      setMessage(
        `4방향 시트 완료 — 성공 ${r.success_count}/4 · shared 팔레트 ${r.shared_palette_size}색`,
      );
    } catch (e) {
      setMessage(`T4 실패: ${e}`);
    } finally {
      setBusy(false);
    }
  }

  const phaseLabel = (p: string) =>
    p === "generating"
      ? "생성"
      : p === "processing"
        ? "후처리"
        : p === "palette"
          ? "shared 팔레트"
          : p === "assembling"
            ? "조립"
            : "완료";
  const verdictLabel = (v: string) =>
    v === "match" ? "일치" : v === "mismatch" ? "불일치" : "판단보류";

  return (
    <section className="card">
      <div className="card-title">
        T4 · 4방향 정지 (klein base 4B + 4walk LoRA — 2단계 앵커·shared 팔레트)
      </div>
      <div className="field-row">
        <BrowseField
          label="승인된 마스터 스틸 경로 (큐레이션 curated/ 또는 샘플)"
          value={masterPath}
          onChange={setMasterPath}
          placeholder="D:\game\curated\master-still.png"
          filters={[{ name: "이미지", extensions: ["png"] }]}
          disabled={!reachable || busy}
        />
      </div>
      <label className="field">
        <span>캐릭터 프롬프트</span>
        <input
          value={prompt}
          onChange={(e) => setPrompt(e.currentTarget.value)}
          disabled={!reachable || busy}
        />
      </label>
      <div className="field-row">
        <label className="field small">
          <span>셀 프리셋</span>
          <select
            value={cellSize}
            onChange={(e) => setCellSize(Number(e.currentTarget.value))}
            disabled={!reachable || busy}
          >
            <option value={16}>16</option>
            <option value={32}>32</option>
          </select>
        </label>
        <button
          type="button"
          onClick={onRun}
          disabled={!reachable || busy || !masterPath.trim()}
        >
          {busy ? "4컷 생성 중…" : "4방향 시트 생성"}
        </button>
      </div>
      {progress && busy && (
        <p className="message">
          [스테이지 {progress.stage}] {progress.direction} — {phaseLabel(progress.phase)}
        </p>
      )}
      {report && (
        <>
          <ul className="batch-results">
            {report.results.map((r) => (
              <li key={r.direction} className={r.status === "success" ? "ok" : "err"}>
                {r.direction} ({r.reference ?? "?"} 참조) —{" "}
                {r.status === "success" ? `성공 (seed ${r.seed})` : `실패: ${r.reason}`}
              </li>
            ))}
          </ul>
          <div className="chips">
            {report.gates.map((g) => (
              <span
                key={g.direction}
                className={`chip ${g.verdict === "match" ? "chip-ok" : g.verdict === "mismatch" ? "chip-warn" : "chip-pending"}`}
                title="방향 게이트 — 기록 전용 (디텍터는 틀릴 수 있다)"
              >
                {g.direction}: 판독 {g.detected} · {verdictLabel(g.verdict)}
              </span>
            ))}
          </div>
          {report.sheet_png_base64 && (
            <div className="result">
              <img
                src={`data:image/png;base64,${report.sheet_png_base64}`}
                alt="t4 sheet"
                className="sheet-preview"
              />
              <div className="result-meta">
                4방향 시트 · 셀 {report.cell_size}px · shared 팔레트{" "}
                {report.shared_palette_size}색
              </div>
            </div>
          )}
        </>
      )}
      {message && <p className="message">{message}</p>}
      {!reachable && <p className="muted">ComfyUI 기동 후 생성 가능</p>}
    </section>
  );
}

// T5 4방향 걷기시트 — 4walk LoRA 네이티브 4×4 통생성 → 행 분할·정렬 →
// shared 팔레트. walk 상태는 M5 모션 QA 확인 전까지 experimental로 보고.
type T5Wire = {
  rows: {
    direction: string;
    verdict: string;
    max_pair_diff: number;
    motion_presence: number;
    gait_warn: boolean;
    still_warn: boolean;
  }[];
  registration: { direction: string; max_upper_drift_px: number }[];
  walk_status: string;
  overall: string;
  shared_palette_size: number;
  frames_registered: number;
  cell_size: number;
  generation_ms?: number | null;
  sheet_png_base64?: string | null;
};

// T6 · 시밀러 타일셋 — t6_generate_tileset 연결 (UI 연결 카드 2026-12-12).
// 명령 반환은 serde_json::Value 그대로: tileSize·seed·g8Before/After·cuts·
// sheetPngBase64·manifestJson. tile-seamless/tile-32 개별 미리보기는 명령이
// 반환하지 않는다(라이브 테스트 디버그 산출에만 존재 — 명령 본체 0변경).
type T6Progress = { stage: string; detail: string };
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

function T6Section({ reachable }: { reachable: boolean }) {
  const [prompt, setPrompt] = useState("");
  const [negative, setNegative] = useState("");
  const [seed, setSeed] = useState("");
  const [tileSize, setTileSize] = useState<number>(32);
  const [assetId, setAssetId] = useState("");
  const [outputDir, setOutputDir] = useState("");
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState<string | null>(null);
  const [progress, setProgress] = useState<T6Progress | null>(null);
  const [result, setResult] = useState<T6ResultWire | null>(null);

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    listen<T6Progress>("t6-progress", (e) => setProgress(e.payload)).then((u) => {
      unlisten = u;
    });
    return () => unlisten?.();
  }, []);

  async function onRun() {
    if (tileSize !== 16 && tileSize !== 32) {
      setMessage("tile_size는 16|32 중 하나다");
      return;
    }
    setBusy(true);
    setMessage(null);
    setResult(null);
    try {
      const r = await invoke<T6ResultWire>("t6_generate_tileset", {
        prompt: prompt.trim(),
        negative: negative.trim() || null,
        seed: seed.trim() || null,
        tileSize,
        assetId: assetId.trim() || null,
        outputDir: outputDir.trim() || null,
      });
      setResult(r);
      setMessage(
        `타일셋 완료 — ${r.cuts}컷 · G8 ${r.g8Before.verdict}→${r.g8After.verdict} · seed ${r.seed}`,
      );
    } catch (e) {
      setMessage(`T6 실패: ${e}`);
    } finally {
      setBusy(false);
    }
  }

  return (
    <section className="card">
      <div className="card-title">
        T6 · 시밀러 타일셋 (SDXL+pixel-art-xl — 오프셋 블렌드 시밀러·blob47 파생)
        {progress && (
          <span className="chip">
            {progress.stage} — {progress.detail}
          </span>
        )}
      </div>
      <form
        onSubmit={(e) => {
          e.preventDefault();
          void onRun();
        }}
      >
        <label className="field">
          <span>타일 프롬프트</span>
          <textarea
            rows={2}
            value={prompt}
            onChange={(e) => setPrompt(e.currentTarget.value)}
            placeholder="seamless grass texture for a 2d game, dense uniform pixel art grass, top-down view, no objects"
            disabled={!reachable || busy}
          />
        </label>
        <label className="field">
          <span>네거티브</span>
          <input
            value={negative}
            onChange={(e) => setNegative(e.currentTarget.value)}
            placeholder="borders, frame, objects, characters, text"
            disabled={!reachable || busy}
          />
        </label>
        <div className="field-row">
          <label className="field small">
            <span>타일 크기 (16|32)</span>
            <select
              value={tileSize}
              onChange={(e) => setTileSize(Number(e.currentTarget.value))}
              disabled={!reachable || busy}
            >
              <option value={16}>16</option>
              <option value={32}>32</option>
            </select>
          </label>
          <label className="field small">
            <span>시드 (비우면 무작위)</span>
            <input
              value={seed}
              onChange={(e) => setSeed(e.currentTarget.value)}
              placeholder="123"
              disabled={!reachable || busy}
            />
          </label>
          <label className="field small">
            <span>에셋 ID (선택)</span>
            <input
              value={assetId}
              onChange={(e) => setAssetId(e.currentTarget.value)}
              placeholder="t6-tileset"
              disabled={!reachable || busy}
            />
          </label>
          <BrowseField
            small
            label="출력 폴더 (선택 — curated/ 납품)"
            value={outputDir}
            onChange={setOutputDir}
            placeholder="D:\game\Assets\Art	iles"
            directory
            disabled={!reachable || busy}
          />
          <button type="submit" onClick={onRun} disabled={!reachable || busy}>
            {busy ? "타일셋 생성 중…" : "타일셋 생성"}
          </button>
        </div>
      </form>
      {message && <p className="message">{message}</p>}
      {progress && busy && (
        <p className="muted">
          진행: {progress.stage} — {progress.detail}
        </p>
      )}
      {result && (
        <>
          <p className="message">
            cuts {result.cuts} · tileSize {result.tileSize} · seed {result.seed} · G8{" "}
            {result.g8Before.verdict}→{result.g8After.verdict} (
            {result.g8Before.wrapMismatchPx}→{result.g8After.wrapMismatchPx}px)
          </p>
          <img
            src={`data:image/png;base64,${result.sheetPngBase64}`}
            alt="tileset sheet"
            style={{ imageRendering: "pixelated", maxWidth: "100%" }}
          />
        </>
      )}
      {!reachable && <p className="muted">타일셋 생성은 앱 런타임에서 가능</p>}
    </section>
  );
}

function T5Section({ reachable }: { reachable: boolean }) {
  const [masterPath, setMasterPath] = useState("");
  const [prompt, setPrompt] = useState("a knight in armor with a red plume");
  const [busy, setBusy] = useState(false);
  const [report, setReport] = useState<T5Wire | null>(null);
  const [message, setMessage] = useState<string | null>(null);

  async function onRun() {
    setBusy(true);
    setMessage(null);
    setReport(null);
    try {
      const r = await invoke<T5Wire>("t5_generate_walksheet", {
        masterStillPath: masterPath.trim(),
        characterPrompt: prompt.trim(),
        negative: null,
        seed: null,
        cellSize: 32,
        assetId: null,
        detailBias: null,
        outputDir: null,
      });
      setReport(r);
      setMessage(
        `걷기시트 완료 — overall ${r.overall} · walk_status ${r.walk_status} · shared 팔레트 ${r.shared_palette_size}색 · ${(r.generation_ms ?? 0) / 1000}s`,
      );
    } catch (e) {
      setMessage(`T5 실패: ${e}`);
    } finally {
      setBusy(false);
    }
  }

  return (
    <section className="card">
      <div className="card-title">
        T5 · 4방향 걷기시트 (klein base + 4walk — 4×4 통생성·experimental)
      </div>
      <div className="field-row">
        <BrowseField
          label="승인된 마스터 스틸 경로 (녹색 의상 회피 — 크로마 한계)"
          value={masterPath}
          onChange={setMasterPath}
          placeholder="D:\game\curated\master-still.png"
          filters={[{ name: "이미지", extensions: ["png"] }]}
          disabled={!reachable || busy}
        />
      </div>
      <label className="field">
        <span>캐릭터 프롬프트</span>
        <input
          value={prompt}
          onChange={(e) => setPrompt(e.currentTarget.value)}
          disabled={!reachable || busy}
        />
      </label>
      <button
        type="button"
        onClick={onRun}
        disabled={!reachable || busy || !masterPath.trim()}
      >
        {busy ? "4×4 시트 생성 중…" : "걷기시트 생성"}
      </button>
      {report && (
        <>
          <ul className="batch-results">
            {report.rows.map((r) => (
              <li
                key={r.direction}
                className={r.verdict === "pass" ? "ok" : r.verdict === "best-effort" ? "" : "err"}
              >
                {r.direction} — {r.verdict} (pair {r.max_pair_diff}% · presence{" "}
                {r.motion_presence}%
                {r.gait_warn ? " · gait 경고" : ""}
                {r.still_warn ? " · 정지 시트" : ""})
              </li>
            ))}
            {report.registration.map((r) => (
              <li key={r.direction + "-reg"}>
                {r.direction} 등록 오차 {r.max_upper_drift_px}px (≤1px 계약)
              </li>
            ))}
          </ul>
          {report.sheet_png_base64 && (
            <div className="result">
              <img
                src={`data:image/png;base64,${report.sheet_png_base64}`}
                alt="t5 sheet"
                className="sheet-preview"
              />
              <div className="result-meta">
                4×4 걷기시트 · 셀 {report.cell_size}px · {report.frames_registered}프레임
              </div>
            </div>
          )}
        </>
      )}
      {message && <p className="message">{message}</p>}
      {!reachable && <p className="muted">ComfyUI 기동 후 생성 가능</p>}
    </section>
  );
}

// T7 시밀러 텍스처 — 512/1024 단건 PNG (T6 인프라 재사용 — 매트 없음·원본 유지).
type T7Wire = {
  size: number;
  seed: number;
  before: { wrap_mismatch_px: number; seam_mean_dist: number; interior_baseline: number; continuous: boolean; verdict: string };
  after: { wrap_mismatch_px: number; seam_mean_dist: number; interior_baseline: number; continuous: boolean; verdict: string };
  texture_png_base64: string;
};

function T7Section({ reachable }: { reachable: boolean }) {
  const [prompt, setPrompt] = useState("weathered stone brick wall texture, top-down, uniform rough masonry");
  const [size, setSize] = useState(512);
  const [busy, setBusy] = useState(false);
  const [report, setReport] = useState<T7Wire | null>(null);
  const [message, setMessage] = useState<string | null>(null);

  async function onRun() {
    setBusy(true);
    setMessage(null);
    setReport(null);
    try {
      const r = await invoke<T7Wire>("t7_generate_texture", {
        prompt: prompt.trim(),
        negative: null,
        seed: null,
        size,
        outputDir: null,
      });
      setReport(r);
      setMessage(
        `시밀러 텍스처 완료 — ${r.size}² seed ${r.seed} · G8 before(어긋남 ${r.before.wrap_mismatch_px}px) → after(${r.after.verdict})`,
      );
    } catch (e) {
      setMessage(`T7 실패: ${e}`);
    } finally {
      setBusy(false);
    }
  }

  return (
    <section className="card">
      <div className="card-title">
        T7 · 시밀러 텍스처 (SDXL+pixel-art-xl — 2^n 강제·매트 없음·원본 유지)
      </div>
      <label className="field">
        <span>텍스처 프롬프트 (크로마 배경 리터럴 금지 — 배경이 곧 콘텐츠)</span>
        <input
          value={prompt}
          onChange={(e) => setPrompt(e.currentTarget.value)}
          disabled={!reachable || busy}
        />
      </label>
      <div className="field-row">
        <label className="field small">
          <span>출력 (2^n 강제)</span>
          <select
            value={size}
            onChange={(e) => setSize(Number(e.currentTarget.value))}
            disabled={!reachable || busy}
          >
            <option value={512}>512</option>
            <option value={1024}>1024</option>
          </select>
        </label>
        <button type="button" onClick={onRun} disabled={!reachable || busy}>
          {busy ? "시밀러 텍스처 생성 중…" : "시밀러 텍스처 생성"}
        </button>
      </div>
      {report && (
        <>
          <ul className="batch-results">
            <li className={report.before.continuous ? "ok" : "err"}>
              before — 어긋남 {report.before.wrap_mismatch_px}px · seam {report.before.seam_mean_dist} / 내부 {report.before.interior_baseline} ({report.before.verdict})
            </li>
            <li className={report.after.verdict === "pass" ? "ok" : ""}>
              after — 어긋남 {report.after.wrap_mismatch_px}px · seam {report.after.seam_mean_dist} / 내부 {report.after.interior_baseline} ({report.after.verdict} — AC 물증)
            </li>
          </ul>
          <div className="result">
            <img
              src={`data:image/png;base64,${report.texture_png_base64}`}
              alt="t7 texture"
              className="sheet-preview"
            />
            <div className="result-meta">
              {report.size}² 시밀러 PNG · seed {report.seed}
            </div>
          </div>
        </>
      )}
      {message && <p className="message">{message}</p>}
      {!reachable && <p className="muted">ComfyUI 기동 후 생성 가능</p>}
    </section>
  );
}

// T8 절차 VFX — 파라미터(색·강도) → 불·연기·물 시트/APNG. CPU 결정론
// (ComfyUI 불필요), loopcheck 수학으로 루프 판정(loop·partial·one-shot).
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

function T8Section({ reachable }: { reachable: boolean }) {
  const [kind, setKind] = useState("fire");
  const [intensity, setIntensity] = useState(1.0);
  const [seed, setSeed] = useState("");
  const [busy, setBusy] = useState(false);
  const [report, setReport] = useState<T8Wire | null>(null);
  const [message, setMessage] = useState<string | null>(null);

  async function onRun() {
    setBusy(true);
    setMessage(null);
    setReport(null);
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
      setReport(r);
      setMessage(
        `VFX 완료 — ${r.frames}프레임 · 루프 판정 ${r.loop.kind} (periodicity ${(r.loop.periodicity * 100).toFixed(0)}%)`,
      );
    } catch (e) {
      setMessage(`T8 실패: ${e}`);
    } finally {
      setBusy(false);
    }
  }

  return (
    <section className="card">
      <div className="card-title">
        T8 · 절차 VFX (CPU 결정론 시뮬 — ComfyUI 불필요·loop·partial·one-shot 판정)
      </div>
      <div className="field-row">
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
        <label className="field small">
          <span>시드 (비우면 결정론 기본)</span>
          <input
            value={seed}
            onChange={(e) => setSeed(e.currentTarget.value)}
            placeholder="123"
            disabled={busy}
          />
        </label>
        <button type="button" onClick={onRun} disabled={busy}>
          {busy ? "VFX 렌더 중…" : "VFX 시트 생성"}
        </button>
      </div>
      {report && (
        <>
          <ul className="batch-results">
            <li className={report.loop.kind === "loop" ? "ok" : ""}>
              루프 판정 — {report.loop.kind} · period {report.loop.period}프레임 ·
              periodicity {(report.loop.periodicity * 100).toFixed(0)}% (요구{" "}
              {(report.loop.required * 100).toFixed(0)}%) · seam 비율{" "}
              {report.loop.seam_ratio.toFixed(2)}
            </li>
            {report.loop.notes.map((n) => (
              <li key={n} className="err">
                {n}
              </li>
            ))}
          </ul>
          <div className="result">
            <img
              src={`data:image/png;base64,${report.sheetPngBase64}`}
              alt="t8 sheet"
              className="sheet-preview"
            />
            <div className="result-meta">
              {report.frames}프레임 · 셀 {report.cellSize}px · seed {report.seed}
            </div>
          </div>
        </>
      )}
      {message && <p className="message">{message}</p>}
      {!reachable && (
        <p className="muted">VFX는 CPU 결정론 — ComfyUI 없이도 렌더된다 (버튼은 앱 런타임 필요)</p>
      )}
    </section>
  );
}

// 생성 큐 — GPU 열거 배분·우선순위 큐(대기 항목만 변경·실행 중 소급 불가).
type QueueItemWire = {
  id: number;
  name: string;
  status: string;
  priority: number;
  kind: string;
  error?: string | null;
  assigned_port?: number | null;
};

type GpuPlanWire = { instances: number; ports: number[]; reason: string };

function QueueSection({ reachable }: { reachable: boolean }) {
  const [name, setName] = useState("");
  const [queueKind, setQueueKind] = useState<string>("icon");
  const [queuePrompt, setQueuePrompt] = useState("");
  const [queueWidth, setQueueWidth] = useState<number>(512);
  const [items, setItems] = useState<QueueItemWire[] | null>(null);
  const [plan, setPlan] = useState<GpuPlanWire | null>(null);
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState<string | null>(null);

  const refresh = useCallback(async () => {
    setItems(await invoke<QueueItemWire[]>("queue_list").catch(() => null));
    setPlan(await invoke<GpuPlanWire>("queue_gpu_plan").catch(() => null));
  }, []);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  async function onEnqueue() {
    // 등록 인자는 queue_item_plan 계약(queueForm.ts)으로만 조립한다 — 빈
    // 프롬프트·빈 이름·프리셋 밖은 등록 전에 거절(조용한 빈 문자열 등록 금지).
    const validation = buildEnqueueArgs({
      name,
      kind: queueKind,
      prompt: queuePrompt,
      width: queueWidth,
    });
    if (!validation.ok) {
      setMessage(`제출 거절: ${validation.error}`);
      return;
    }
    setBusy(true);
    try {
      await invoke("queue_enqueue", validation.args);
      setName("");
      if (queueKind === "icon") setQueuePrompt("");
      await refresh();
    } catch (e) {
      setMessage(`제출 실패: ${e}`);
    } finally {
      setBusy(false);
    }
  }

  async function onPrioritize(id: number, priority: number) {
    try {
      const changed = await invoke<boolean>("queue_reprioritize", { id, priority });
      if (!changed) {
        setMessage("실행 중 항목은 우선순위를 변경할 수 없다 — 대기 항목만 대상");
      }
      await refresh();
    } catch (e) {
      setMessage(`우선순위 변경 실패: ${e}`);
    }
  }

  async function onDrain() {
    setBusy(true);
    try {
      const r = await invoke<{ done: number; failed: number }>("queue_drain", {
        gpuCount: null,
      });
      setMessage(`큐 드레인 — done ${r.done} · failed ${r.failed}`);
      await refresh();
    } catch (e) {
      setMessage(`드레인 실패: ${e}`);
    } finally {
      setBusy(false);
    }
  }

  return (
    <section className="card">
      <div className="card-title">
        생성 큐
        {plan && (
          <span className="chip chip-ok">
            GPU {plan.instances} · {plan.reason} · {plan.ports.join(",")}
          </span>
        )}
      </div>
      <div className="field-row">
        <label className="field">
          <span>항목 이름</span>
          <input
            value={name}
            onChange={(e) => setName(e.currentTarget.value)}
            placeholder="icon-01"
            disabled={!reachable || busy}
          />
        </label>
        <label className="field small">
          <span>종류</span>
          <select
            value={queueKind}
            onChange={(e) => setQueueKind(e.currentTarget.value)}
            disabled={!reachable || busy}
          >
            {QUEUE_KINDS.map((k) => (
              <option key={k} value={k}>
                {k === "icon" ? "icon (실생성)" : "noop (빈 작업)"}
              </option>
            ))}
          </select>
        </label>
        {queueKind === "icon" && (
          <>
            <label className="field">
              <span>프롬프트</span>
              <input
                value={queuePrompt}
                onChange={(e) => setQueuePrompt(e.currentTarget.value)}
                placeholder="a red potion bottle, game item icon"
                disabled={!reachable || busy}
              />
            </label>
            <label className="field small">
              <span>크기</span>
              <select
                value={queueWidth}
                onChange={(e) => setQueueWidth(Number(e.currentTarget.value))}
                disabled={!reachable || busy}
              >
                {QUEUE_WIDTHS.map((w) => (
                  <option key={w} value={w}>
                    {w}²
                  </option>
                ))}
              </select>
            </label>
          </>
        )}
        <button
          type="button"
          onClick={onEnqueue}
          disabled={!reachable || busy || !name.trim()}
        >
          큐 제출
        </button>
        <button type="button" onClick={onDrain} disabled={!reachable || busy}>
          {busy ? "드레인 중…" : "큐 드레인"}
        </button>
      </div>
      {items && items.length > 0 && (
        <ul className="batch-results">
          {items.map((it) => (
            <li
              key={it.id}
              className={it.status === "done" ? "ok" : it.status === "failed" ? "err" : ""}
            >
              [{it.status}] {it.name} (우선순위 {it.priority}
              {it.assigned_port ? ` · 포트 ${it.assigned_port}` : ""}
              {it.error ? ` — ${it.error}` : ""})
              {it.status === "queued" && (
                <>
                  {" "}
                  <button onClick={() => void onPrioritize(it.id, 10)}>[긴급]</button>
                  <button onClick={() => void onPrioritize(it.id, 500)}>[후순]</button>
                </>
              )}
            </li>
          ))}
        </ul>
      )}
      {message && <p className="message">{message}</p>}
      {!reachable && <p className="muted">큐 제출·드레인은 앱 런타임에서 가능</p>}
    </section>
  );
}

// Kenney 검색·컨택트시트 — FTS5 검색 → NEAREST 그리드 → 셀 클릭 선택 → 채택.
type ContactCellWire = {
  index: number;
  path: string;
  name: string;
  x: number;
  y: number;
};

type ContactSheetWire = {
  pngBase64: string;
  cells: ContactCellWire[];
  cols: number;
  cellSize: number;
};

// 채택 → 복사 결과 (adopt.rs AdoptReport 미러).
type KenneyAdoptFileWire = {
  file: string;
  source: string;
  pack: string;
  role: "primary" | "reference";
  disposition: "copied" | "unchanged";
  bytes: number;
  sha256: string;
};

type KenneyAdoptReport = {
  files: KenneyAdoptFileWire[];
  manifestPath: string;
  copiedBytes: number;
  outRoot: string;
};

function fmtBytes(n: number): string {
  if (n < 1024) return `${n}B`;
  if (n < 1024 * 1024) return `${(n / 1024).toFixed(1)}KB`;
  return `${(n / (1024 * 1024)).toFixed(1)}MB`;
}

function KenneySection({ reachable }: { reachable: boolean }) {
  const [query, setQuery] = useState("");
  const [roleFilter, setRoleFilter] = useState("");
  const [styleFilter, setStyleFilter] = useState("");
  const [packRoot, setPackRoot] = useState("");
  const [adoptOutRoot, setAdoptOutRoot] = useState("");
  const [sheet, setSheet] = useState<ContactSheetWire | null>(null);
  const [selected, setSelected] = useState<Set<number>>(new Set());
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState<string | null>(null);

  async function onSearch() {
    setBusy(true);
    setMessage(null);
    setSheet(null);
    setSelected(new Set());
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
    } catch (e) {
      setMessage(`검색 실패: ${e}`);
    } finally {
      setBusy(false);
    }
  }

  function onCellClick(index: number) {
    setSelected((prev) => {
      const next = new Set(prev);
      if (next.has(index)) next.delete(index);
      else next.add(index);
      return next;
    });
  }

  async function onAdopt() {
    if (!sheet || selected.size === 0) return;
    const paths = sheet.cells
      .filter((c) => selected.has(c.index))
      .map((c) => c.path);
    try {
      const r = await invoke<KenneyAdoptReport>("kenney_adopt", {
        paths,
        packRoot: packRoot.trim(),
        outRoot: adoptOutRoot.trim() || null,
      });
      const copied = r.files.filter((f) => f.disposition === "copied").length;
      const unchanged = r.files.filter((f) => f.disposition === "unchanged").length;
      const refs = r.files.filter((f) => f.role === "reference").length;
      setMessage(
        `채택 완료 — 복사 ${copied}건(${fmtBytes(r.copiedBytes)})` +
          (unchanged > 0 ? ` · 동일내용 스킵 ${unchanged}건` : "") +
          ` · 참조에셋 ${refs}건 · manifest: ${r.manifestPath}`,
      );
    } catch (e) {
      setMessage(`채택 실패: ${e}`);
    }
  }

  return (
    <section className="card">
      <div className="card-title">
        Kenney 검색·컨택트시트 (FTS5 + role/style/size 필터 — NEAREST 그리드)
      </div>
      <div className="field-row">
        <label className="field">
          <span>검색 쿼리</span>
          <input
            value={query}
            onChange={(e) => setQuery(e.currentTarget.value)}
            placeholder="character, tile, grass…"
            disabled={busy}
          />
        </label>
        <label className="field small">
          <span>역할</span>
          <select
            value={roleFilter}
            onChange={(e) => setRoleFilter(e.currentTarget.value)}
            disabled={busy}
          >
            <option value="">전체</option>
            {["character", "tile", "ui", "pickup", "background", "particle", "object"].map((r) => (
              <option key={r} value={r}>
                {r}
              </option>
            ))}
          </select>
        </label>
        <label className="field small">
          <span>스타일</span>
          <select
            value={styleFilter}
            onChange={(e) => setStyleFilter(e.currentTarget.value)}
            disabled={busy}
          >
            <option value="">전체</option>
            {["pixel", "vector", "platformer", "topdown", "roguelike", "racing", "board-game", "puzzle", "tower-defense", "shooter", "sports"].map((st) => (
              <option key={st} value={st}>
                {st}
              </option>
            ))}
          </select>
        </label>
        <BrowseField
          small
          label="팩 루트"
          value={packRoot}
          onChange={setPackRoot}
          placeholder="D:\AssetSmith\kenney_packs\extracted"
          directory
          disabled={busy}
        />
        <button type="button" onClick={onSearch} disabled={busy || !packRoot.trim()}>
          {busy ? "검색 중…" : "검색"}
        </button>
      </div>
      {sheet && (
        <>
          <div className="contact-grid" style={{ display: "grid", gridTemplateColumns: `repeat(${sheet.cols}, 1fr)`, gap: 4 }}>
            {sheet.cells.map((c) => (
              <div
                key={c.index}
                onClick={() => onCellClick(c.index)}
                className={selected.has(c.index) ? "contact-cell selected" : "contact-cell"}
                title={c.path}
              >
                {c.name}
              </div>
            ))}
          </div>
          <button type="button" onClick={onAdopt} disabled={selected.size === 0}>
            채택 ({selected.size}건)
          </button>
          <BrowseField
            small
            label="채택 출력 루트"
            value={adoptOutRoot}
            onChange={setAdoptOutRoot}
            placeholder="비우면 <앱 데이터>/output — 참조 에셋(obj→mtl→텍스처)까지 같이 복사됨"
            directory
            disabled={busy}
          />
        </>
      )}
      {message && <p className="message">{message}</p>}
      {!reachable && <p className="muted">Kenney 검색은 앱 런타임에서 가능</p>}
    </section>
  );
}

function ProgressBar({ p }: { p: ComfyProgress }) {
  const pct =
    p.kind === "progress" && p.value != null && p.max
      ? Math.min(100, Math.round((p.value / p.max) * 100))
      : p.kind === "execution_success"
        ? 100
        : null;
  const indeterminate = pct == null && (p.kind === "executing" || p.kind === "execution_start");
  const cls = p.kind === "execution_error" ? "err" : p.kind === "execution_success" ? "ok" : "";
  return (
    <div className="progress">
      <div className="progress-track">
        <div
          className={`progress-fill ${cls}${indeterminate ? " indet" : ""}`}
          style={{ width: pct != null ? `${pct}%` : undefined }}
        />
      </div>
      <span className="progress-label">{progressLabel(p)}</span>
    </div>
  );
}

export default App;
