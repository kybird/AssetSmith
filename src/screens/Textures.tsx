import { useState } from "react";
import { MethodsRow } from "../components/MethodCard";
import { invoke } from "@tauri-apps/api/core";
import { VerdictSummary } from "../components/VerdictSummary";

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
    <div className="two-col">
      <section className="card input-panel">
        <div className="card-title">텍스처 — 반복되는 질감 한 장 (512 또는 1024)</div>
        <label className="field">
          <span>텍스처 프롬프트 (배경이 곧 콘텐츠 — 크로마 배경 금지)</span>
          <input
            value={prompt}
            onChange={(e) => setPrompt(e.currentTarget.value)}
            disabled={!reachable || busy}
          />
        </label>
        <div className="field-row">
          <label className="field small">
            <span>출력 크기 (512 또는 1024)</span>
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
        {!reachable && <p className="muted">ComfyUI 기동 후 생성 가능</p>}
      </section>
      <section className="card result-panel">
        <div className="card-title">결과</div>
        {message && <p className="message">{message}</p>}
        {report && (
          <>
            <VerdictSummary
              human={
                report.after.verdict === "pass"
                  ? "이음새 사용 가능 — 반복 질감으로 쓸 수 있다"
                  : "이음새 참고용 — 고주파 질감은 알려진 한계 (자세히에 수치)"
              }
              detail={JSON.stringify(
                {
                  이음새_이전: report.before,
                  이음새_이후: report.after,
                  크기: report.size,
                  seed: report.seed,
                },
                null,
                2,
              )}
            />
            <div className="result">
              <img
                src={`data:image/png;base64,${report.texture_png_base64}`}
                alt="시밀러 텍스처"
                className="sheet-preview"
              />
              <div className="result-meta">
                {report.size}² 시밀러 PNG · seed {report.seed}
              </div>
            </div>
          </>
        )}
        {!report && !busy && (
          <p className="muted">왼쪽에서 생성하면 텍스처와 이음새 검사 결과가 여기에 보인다.</p>
        )}
        {!reachable && <p className="muted">ComfyUI 기동 후 생성 가능</p>}
      </section>
    </div>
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
