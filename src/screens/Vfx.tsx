import { useState } from "react";
import { MethodsRow } from "../components/MethodCard";
import { invoke } from "@tauri-apps/api/core";
import { VerdictSummary } from "../components/VerdictSummary";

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

function T8Section() {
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
    <div className="two-col">
      <section className="card input-panel">
        <div className="card-title">VFX — 불·연기·물 효과 (생성 모델 없이 만든다)</div>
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
        <p className="muted">효과는 생성 모델 없이 계산으로 만든다 — ComfyUI 연결과 무관하다.</p>
      </section>
      <section className="card result-panel">
        <div className="card-title">결과</div>
        {report && (
          <>
            <VerdictSummary
              human={
                report.loop.kind === "loop"
                  ? "연속 반복 루프 — 반복 애니메이션으로 사용할 수 있다"
                  : report.loop.kind === "partial"
                    ? "부분 반복 — 일부 구간만 반복된다 (자세히에 수치)"
                    : "한 번 재생형 — 반복 구간이 없다"
              }
              detail={JSON.stringify(
                {
                  루프_판정: report.loop,
                  프레임: report.frames,
                  셀_크기: report.cellSize,
                  seed: report.seed,
                },
                null,
                2,
              )}
            />
            <div className="result">
              <img
                src={`data:image/png;base64,${report.sheetPngBase64}`}
                alt="VFX 시트"
                className="sheet-preview"
              />
              <div className="result-meta">
                {report.frames}프레임 · 셀 {report.cellSize}px · seed {report.seed}
              </div>
            </div>
          </>
        )}
        {message && <p className="message">{message}</p>}
        {!report && !busy && (
          <p className="muted">왼쪽에서 생성하면 시트와 루프 판정이 여기에 보인다.</p>
        )}
      </section>
    </div>
  );
}

// 생성 큐 — GPU 열거 배분·우선순위 큐(대기 항목만 변경·실행 중 소급 불가).


export default function VfxScreen() {
  const [method, setMethod] = useState<string | null>(null);
  return (
    <>
      <MethodsRow screen="vfx" selected={method} onSelect={setMethod} />
      <T8Section />
    </>
  );
}
