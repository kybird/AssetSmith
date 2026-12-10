import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import "./App.css";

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

type TemplateInfo = { id: string; label: string; required_params: string[] };

// Sensible per-template dimensions; the engine only requires width/height
// to be supplied, so the UI owns the defaults until a settings screen exists.
const TEMPLATE_DIMS: Record<string, { width: number; height: number }> = {
  t1_icon: { width: 1024, height: 1024 },
  t3_master_still: { width: 832, height: 1216 },
};

const DEFAULT_PROMPT =
  "a cozy fantasy inn exterior, pixel art style, crisp details, vibrant colors";
const DEFAULT_NEGATIVE = "blurry, low quality, watermark, text";

function App() {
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
  const [genBusy, setGenBusy] = useState(false);
  const [genMessage, setGenMessage] = useState<string | null>(null);
  const [result, setResult] = useState<GenResult | null>(null);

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
    setGenBusy(true);
    setGenMessage("생성 중… (첫 회는 모델 로드로 수십 초)");
    setResult(null);
    try {
      const r = await invoke<GenResult>("comfy_generate", {
        template: templateId,
        params,
      });
      setResult(r);
      setGenMessage(null);
    } catch (err) {
      setGenMessage(`생성 실패: ${err}`);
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
        <span className={badge}>{badgeText}</span>
      </header>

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
        </form>
        {genMessage && <p className="message">{genMessage}</p>}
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
    </main>
  );
}

export default App;
