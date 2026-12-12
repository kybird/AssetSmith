import { useState } from "react";
import { MethodsRow } from "../components/MethodCard";
import { invoke } from "@tauri-apps/api/core";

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


export default function VfxScreen({ reachable }: { reachable: boolean }) {
  const [method, setMethod] = useState<string | null>(null);
  return (
    <>
      <MethodsRow screen="vfx" selected={method} onSelect={setMethod} />
      <T8Section reachable={reachable} />
    </>
  );
}
