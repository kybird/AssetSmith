import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { MethodsRow } from "../components/MethodCard";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { ComfyProgress, GenError, GenResult, TemplateInfo } from "../wire";
import {
  dimsFor,
  useGenerationSettings,
} from "../components/GenerationSettings";
import { BrowseField } from "../components/BrowseField";
import { ProgressBar } from "../components/ProgressBar";


function GenerateSection({ reachable }: { reachable: boolean }) {
  const [genSettings] = useGenerationSettings();
  // 기본 한 장(캐릭터)의 기본 해상도 832×1216 복원 — 전역 1024² 통합 이전 상태.
  // 리뷰어 발견(방법별 기본 해상도 상실) — dimsFor(카탈로그 defaultDims+덮어쓰기).
  const dims =
    dimsFor(genSettings, "character-still", { width: 832, height: 1216 }) ?? {
      width: 1024,
      height: 1024,
    };
  const [templates, setTemplates] = useState<TemplateInfo[]>([]);
  const [templateId, setTemplateId] = useState("");
  const [prompt, setPrompt] = useState(genSettings.prompt);
  const [negative, setNegative] = useState(genSettings.negative);
  const [seed, setSeed] = useState("");
  const [reference, setReference] = useState("");
  const [genBusy, setGenBusy] = useState(false);
  const [genMessage, setGenMessage] = useState<string | null>(null);
  const [result, setResult] = useState<GenResult | null>(null);
  const [progress, setProgress] = useState<ComfyProgress | null>(null);

  useEffect(() => {
    let unlisten: UnlistenFn | undefined;
    listen<ComfyProgress>("comfy-progress", (e) => setProgress(e.payload)).then(
      (u) => {
        unlisten = u;
      },
    );
    return () => unlisten?.();
  }, []);

  useEffect(() => {
    invoke<TemplateInfo[]>("templates_list")
      .then((list) => {
        setTemplates(list);
        if (list.length > 0) setTemplateId((cur) => cur || list[0].id);
      })
      .catch(() => setTemplates([]));
  }, []);

  async function onGenerate(e: React.FormEvent) {
    e.preventDefault();
    const params_dims = dims;
    const params: Record<string, unknown> = {
      prompt,
      negative,
      width: params_dims.width,
      height: params_dims.height,
    };
    if (seed.trim() !== "") params.seed = Number(seed); // omitted = random
    if (reference.trim() !== "") params.reference_image = reference.trim(); // 참조 → 자동으로 참조 방식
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

  return (
    <section className="card">
      <div className="card-title">기본 한 장 (텍스트와 참조로 한 장을 만든다)</div>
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
          label="레퍼런스 이미지 경로 (선택 — 참조를 넣으면 자동으로 참조 방식이 된다)"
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
  );
}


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


export default function CharacterScreen({ reachable }: { reachable: boolean }) {
  const [method, setMethod] = useState<string | null>(null);

    return (
    <>
      <MethodsRow screen="character" selected={method} onSelect={setMethod} />
      <GenerateSection reachable={reachable} />
      <T4Section reachable={reachable} />
      <T5Section reachable={reachable} />
    </>
  );
}
