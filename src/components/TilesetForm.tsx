import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { BrowseField } from "./BrowseField";
import { VerdictSummary } from "./VerdictSummary";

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

export function TilesetForm({ reachable }: { reachable: boolean }) {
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
      setMessage(`타일셋 생성 실패: ${e}`);
    } finally {
      setBusy(false);
    }
  }

  return (
    <div style={{ display: "flex", gap: 14, alignItems: "flex-start" }}>
    <section className="card" style={{ flex: "0 0 46%" }}>
      <div className="card-title">
        타일 — 이어지는 타일셋 한 세트 (오프셋 블렌드 시밀러 · 47종 파생)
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
      </section>
      <section className="card" style={{ flex: 1 }}>
      {message && <p className="message">{message}</p>}
      {progress && busy && (
        <p className="muted">
          진행: {progress.stage} — {progress.detail}
        </p>
      )}
      {result && (
        <>
          <VerdictSummary
            human={
              result.g8After.verdict === "pass"
                ? "이음새 사용 가능 — 반복 타일로 쓸 수 있다"
                : "이음새 참고용 — 고주파 질감은 알려진 한계 (자세히에 수치)"
            }
            detail={JSON.stringify(
              {
                이음새_이전: result.g8Before,
                이음새_이후: result.g8After,
                cuts: result.cuts,
                tileSize: result.tileSize,
                seed: result.seed,
              },
              null,
              2,
            )}
          />
          <p className="message">
            cuts {result.cuts} · tileSize {result.tileSize} · seed {result.seed}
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
    </div>
  );
}
