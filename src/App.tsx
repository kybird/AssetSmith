import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import Review from "./screens/Review";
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
          <label className="field">
            <span>레퍼런스 이미지 경로 (선택 — T3에서 img2img로 반영)</span>
            <input
              value={reference}
              onChange={(e) => setReference(e.currentTarget.value)}
              placeholder="D:\path\to\reference.png"
              disabled={!reachable || genBusy}
            />
          </label>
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
