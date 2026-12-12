import { useState } from "react";
import { MethodsRow } from "../components/MethodCard";
import { invoke } from "@tauri-apps/api/core";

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


export default function TexturesScreen({ reachable }: { reachable: boolean }) {
  const [method, setMethod] = useState<string | null>(null);
  return (
    <>
      <MethodsRow screen="textures" selected={method} onSelect={setMethod} />
      <T7Section reachable={reachable} />
    </>
  );
}
