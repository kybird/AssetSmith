import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { BrowseField } from "../components/BrowseField";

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


export default function LibraryScreen({ reachable }: { reachable: boolean }) {
  return <KenneySection reachable={reachable} />;
}
