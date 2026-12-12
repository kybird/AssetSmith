// 캐릭터 화면 — 3단계(기본 한 장 → 방향 → 걷기)와 승인 흐름 (설계 §7).
// 승인 = 결과를 작업 폴더에 저장(save_result)하고 그 경로를 다음 단계 입력
// 기본값으로 쓰는 것. 화면 문구는 용어 규칙(§9)을 따른다 — T번호·모델 내부
// 이름·영문 상태는 [자세히] 안에만.

import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { ComfyProgress, GenError, GenResult } from "../wire";
import { useGenerationSettings, dimsFor } from "../components/GenerationSettings";
import { BrowseField } from "../components/BrowseField";
import { ProgressBar } from "../components/ProgressBar";
import { ImagePreview } from "../components/ImagePreview";
import { MethodsRow } from "../components/MethodCard";
import { VerdictSummary } from "../components/VerdictSummary";
import {
  canRunSteps,
  masterPathFor,
  useWorkStore,
  type Approval,
  type ApprovalKind,
} from "../state/workStore";

/// 단계 표시·설명·기본 해상도 — 화면 구조와 기본 해상도 계약을 한 곳에 모은다.
/// (vitest: ① UI 존재 + 기본 해상도 832×1216 단언 대상)
export const CHARACTER_STEPS = [
  {
    step: "① 기본 한 장",
    kind: "character_master" as ApprovalKind,
    desc: "뒤의 두 단계는 모두 이 한 장을 보고 그립니다. 마음에 들 때까지 다시 만드세요.",
    dims: { width: 832, height: 1216 },
  },
  {
    step: "② 방향",
    kind: "character_directions" as ApprovalKind,
    desc: "앞·왼·오·뒤 4방향 정지 컷을 만듭니다.",
    dims: null,
  },
  {
    step: "③ 걷기 — 참고용",
    kind: "character_walk" as ApprovalKind,
    desc: "걷기 시트를 만듭니다. 자동 검사가 참고용 판정을 남깁니다.",
    dims: null,
  },
];

/// 승인 — 결과 data_url을 작업 폴더에 저장하고 승인 기록에 넣는다.
async function approveResult(
  dataUrl: string,
  kind: ApprovalKind,
  label: string,
  approve: (a: Approval) => void,
): Promise<string> {
  const r = await invoke<{ path: string }>("save_result", {
    dataUrl,
    kind,
    label,
  });
  const path = r.path;
  approve({ kind, label, path, approvedAt: Date.now() });
  return path;
}

function GenerateSection({
  reachable,
  characterPrompt,
  onPromptChange,
}: {
  reachable: boolean;
  characterPrompt: string;
  onPromptChange: (v: string) => void;
}) {
  const [genSettings] = useGenerationSettings();
  // 템플릿 선택은 방법 카드가 대신한다 — ① 단계의 방법은 '기본 한 장' 하나고
  // 템플릿은 t3_master_still 고정(참조를 넣으면 백엔드가 참조 방식으로 자동 전환).
  const prompt = characterPrompt;
  const [negative, setNegative] = useState(genSettings.negative);
  const [seed, setSeed] = useState("");
  const [reference, setReference] = useState("");
  const [genBusy, setGenBusy] = useState(false);
  const [genMessage, setGenMessage] = useState<string | null>(null);
  const [result, setResult] = useState<GenResult | null>(null);
  const [progress, setProgress] = useState<ComfyProgress | null>(null);
  const [approvedMsg, setApprovedMsg] = useState<string | null>(null);
  const { approve } = useWorkStore();

  useEffect(() => {
    let unlisten: UnlistenFn | undefined;
    listen<ComfyProgress>("comfy-progress", (e) => setProgress(e.payload)).then(
      (u) => {
        unlisten = u;
      },
    );
    return () => unlisten?.();
  }, []);

  async function onGenerate(e: React.FormEvent) {
    e.preventDefault();
    // 기본 해상도는 카탈로그 defaultDims(832×1216) — 전역 설정과 섞지 않는다.
    const dims =
      dimsFor(genSettings, "character-still", { width: 832, height: 1216 }) ?? {
        width: 832,
        height: 1216,
      };
    const params: Record<string, unknown> = {
      prompt,
      negative,
      width: dims.width,
      height: dims.height,
    };
    if (seed.trim() !== "") params.seed = Number(seed); // omitted = random
    if (reference.trim() !== "") params.reference_image = reference.trim(); // 참조 → 자동으로 참조 방식
    setGenBusy(true);
    setGenMessage("생성 중… (첫 회는 모델 로드로 수십 초)");
    setResult(null);
    setProgress(null);
    try {
      const r = await invoke<GenResult>("comfy_generate", {
        template: "t3_master_still",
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

  async function onApprove() {
    if (!result) return;
    try {
      const path = await approveResult(
        result.image_data_url,
        "character_master",
        "기본 한 장",
        approve,
      );
      setApprovedMsg(`승인 — 저장: ${path} · ② 방향 단계의 입력으로 채워졌다`);
    } catch (e) {
      setApprovedMsg(`승인 실패: ${e}`);
    }
  }

  return (
    <div className="two-col">
    <section className="card input-panel">
      <div className="card-title">① 기본 한 장 — 텍스트와 참조로 한 장을 만든다</div>
      <p className="muted">{CHARACTER_STEPS[0].desc}</p>
      <form onSubmit={onGenerate} className="gen-form">
        <label className="field">
          <span>프롬프트</span>
          <textarea
            rows={2}
            value={prompt}
            onChange={(e) => onPromptChange(e.currentTarget.value)}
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
          label="레퍼런스 이미지 경로 (선택 — 넣으면 생김새를 고정하는 참조 방식)"
          value={reference}
          onChange={setReference}
          placeholder="D:\path\to\reference.png"
          filters={[{ name: "이미지", extensions: ["png", "jpg", "jpeg", "webp"] }]}
          disabled={!reachable || genBusy}
        />
        {reference.trim() !== "" && (
          <ImagePreview path={reference.trim()} alt="참조 이미지 미리보기" />
        )}
      </form>
      {genMessage && <p className="message">{genMessage}</p>}
      {progress && genBusy && <ProgressBar p={progress} />}
      {result && (
        <>
          <div className="result">
            <img src={result.image_data_url} alt="generated" />
            <div className="result-meta">
              {result.filename} · seed {result.seed}
            </div>
          </div>
          <button type="button" onClick={onApprove} disabled={!reachable}>
            승인 → ② 방향 단계 입력으로
          </button>
          {approvedMsg && <p className="message">{approvedMsg}</p>}
        </>
      )}
      {!reachable && <p className="muted">ComfyUI 기동 후 생성 가능</p>}
    </section>
    <section className="card result-panel">
      <div className="card-title">결과</div>
      {genMessage && <p className="message">{genMessage}</p>}
      {progress && genBusy && <ProgressBar p={progress} />}
      {result && (
        <>
          <div className="result">
            <img src={result.image_data_url} alt="generated" />
            <div className="result-meta">
              {result.filename} · seed {result.seed}
            </div>
          </div>
          <button type="button" onClick={onApprove} disabled={!reachable}>
            승인 → ② 방향 단계 입력으로
          </button>
          {approvedMsg && <p className="message">{approvedMsg}</p>}
        </>
      )}
      {!result && !genBusy && (
        <p className="muted">왼쪽에서 생성하면 결과가 여기에 보인다. 마음에 들면 승인한다.</p>
      )}
      {!reachable && <p className="muted">ComfyUI 기동 후 생성 가능</p>}
    </section>
    </div>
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

function DirectionSection({
  reachable,
  characterPrompt,
}: {
  reachable: boolean;
  characterPrompt: string;
}) {
  const approvals = useWorkStore((st) => st.approvals);
  const { approve } = useWorkStore();
  const fallback = masterPathFor(approvals, "character_master") ?? "";
  const [masterPath, setMasterPath] = useState(fallback);
  // ① 승인이 새로 생기면 입력 기본값을 채운다 (다른 파일을 고르면 그 값 유지).
  useEffect(() => {
    if (fallback !== "") setMasterPath((cur) => (cur.trim() === "" ? fallback : cur));
  }, [fallback]);
  const [cellSize, setCellSize] = useState(32);
  const [busy, setBusy] = useState(false);
  const [progress, setProgress] = useState<T4Progress | null>(null);
  const [report, setReport] = useState<T4ReportWire | null>(null);
  const [message, setMessage] = useState<string | null>(null);
  const [approvedMsg, setApprovedMsg] = useState<string | null>(null);

  const gate = canRunSteps(masterPath);

  useEffect(() => {
    let unlisten: UnlistenFn | undefined;
    listen<T4Progress>("t4-progress", (e) => setProgress(e.payload)).then((u) => {
      unlisten = u;
    });
    return () => unlisten?.();
  }, []);

  async function onRun() {
    const check = canRunSteps(masterPath);
    if (!check.ok) {
      setMessage(check.reason);
      return;
    }
    setBusy(true);
    setMessage(null);
    setReport(null);
    setProgress(null);
    try {
      const r = await invoke<T4ReportWire>("t4_generate_sheet", {
        masterStillPath: masterPath.trim(),
        characterPrompt: characterPrompt.trim(),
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
      setMessage(`4방향 생성 실패: ${e}`);
    } finally {
      setBusy(false);
    }
  }

  async function onApprove() {
    if (!report?.sheet_png_base64) return;
    try {
      const dataUrl = `data:image/png;base64,${report.sheet_png_base64}`;
      const path = await approveResult(
        dataUrl,
        "character_directions",
        "4방향 정지",
        approve,
      );
      setApprovedMsg(`승인 — 저장: ${path} · ③ 걷기 단계의 입력으로 채워졌다`);
    } catch (e) {
      setApprovedMsg(`승인 실패: ${e}`);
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
  const detail = report
    ? JSON.stringify(
        {
          results: report.results,
          gates: report.gates,
          shared_palette_size: report.shared_palette_size,
        },
        null,
        2,
      )
    : "";

  return (
    <div className="two-col">
    <section className="card input-panel">
      <div className="card-title">② 방향 — 4컷 정지</div>
      <p className="muted">{CHARACTER_STEPS[1].desc}</p>
      <div className="field-row">
        <BrowseField
          label="기본 한 장 경로 (① 승인본이 자동으로 채워진다)"
          value={masterPath}
          onChange={setMasterPath}
          placeholder="D:\game\curated\master-still.png"
          filters={[{ name: "이미지", extensions: ["png"] }]}
          disabled={!reachable || busy}
        />
        {masterPath.trim() !== "" && (
          <ImagePreview path={masterPath.trim()} alt="기본 한 장 미리보기" />
        )}
      </div>
      {!gate.ok && (
        <p className="message">
          4방향 생성을 실행하려면 기본 한 장이 필요하다 — {gate.reason}
        </p>
      )}
      <label className="field">
        <span>캐릭터 프롬프트 (세 단계 공유)</span>
        <input value={characterPrompt} disabled={!reachable || busy} readOnly />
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
          disabled={!reachable || busy || !gate.ok}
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
          <VerdictSummary
            human={
              report.success_count === 4
                ? "사용 가능 — 4방향 정지 4컷이 모두 성공했다"
                : `일부 실패 — 성공 ${report.success_count}/4`
            }
            detail={detail}
          />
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
                alt="4방향 시트"
                className="sheet-preview"
              />
              <div className="result-meta">
                4방향 시트 · 셀 {report.cell_size}px · shared 팔레트{" "}
                {report.shared_palette_size}색
              </div>
            </div>
          )}
          {report.success_count > 0 && report.sheet_png_base64 && (
            <>
              <button type="button" onClick={onApprove} disabled={!reachable}>
                승인 → ③ 걷기 단계 입력으로
              </button>
              {approvedMsg && <p className="message">{approvedMsg}</p>}
            </>
          )}
        </>
      )}
      {message && <p className="message">{message}</p>}
      {!reachable && <p className="muted">ComfyUI 기동 후 생성 가능</p>}
    </section>
    <section className="card result-panel">
      <div className="card-title">결과</div>
      {progress && busy && (
        <p className="message">
          [스테이지 {progress.stage}] {progress.direction} — {phaseLabel(progress.phase)}
        </p>
      )}
      {report && (
        <>
          <VerdictSummary
            human={
              report.success_count === 4
                ? "사용 가능 — 4방향 정지 4컷이 모두 성공했다"
                : `일부 실패 — 성공 ${report.success_count}/4`
            }
            detail={detail}
          />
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
                alt="4방향 시트"
                className="sheet-preview"
              />
              <div className="result-meta">
                4방향 시트 · 셀 {report.cell_size}px · shared 팔레트{" "}
                {report.shared_palette_size}색
              </div>
            </div>
          )}
          {report.success_count > 0 && report.sheet_png_base64 && (
            <>
              <button type="button" onClick={onApprove} disabled={!reachable}>
                승인 → ③ 걷기 단계 입력으로
              </button>
              {approvedMsg && <p className="message">{approvedMsg}</p>}
            </>
          )}
        </>
      )}
      {!report && !busy && (
        <p className="muted">왼쪽에서 4방향을 만들면 결과가 여기에 보인다.</p>
      )}
      {!reachable && <p className="muted">ComfyUI 기동 후 생성 가능</p>}
    </section>
    </div>
  );
}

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

/// 판정 사람 말 — pass→사용 가능, best-effort/experimental→참고용 (§9).
function humanOverall(overall: string): string {
  if (overall === "pass") return "사용 가능";
  if (overall === "best-effort") return "참고용";
  return "참고용 (새 방식)";
}

function WalkSection({
  reachable,
  characterPrompt,
}: {
  reachable: boolean;
  characterPrompt: string;
}) {
  const approvals = useWorkStore((st) => st.approvals);
  const { approve } = useWorkStore();
  const fallback = masterPathFor(approvals, "character_master") ?? "";
  const [masterPath, setMasterPath] = useState(fallback);
  useEffect(() => {
    if (fallback !== "") setMasterPath((cur) => (cur.trim() === "" ? fallback : cur));
  }, [fallback]);
  const [busy, setBusy] = useState(false);
  const [report, setReport] = useState<T5Wire | null>(null);
  const [message, setMessage] = useState<string | null>(null);
  const [approvedMsg, setApprovedMsg] = useState<string | null>(null);

  const gate = canRunSteps(masterPath);

  async function onRun() {
    const check = canRunSteps(masterPath);
    if (!check.ok) {
      setMessage(check.reason);
      return;
    }
    setBusy(true);
    setMessage(null);
    setReport(null);
    try {
      const r = await invoke<T5Wire>("t5_generate_walksheet", {
        masterStillPath: masterPath.trim(),
        characterPrompt: characterPrompt.trim(),
        negative: null,
        seed: null,
        cellSize: 32,
        assetId: null,
        detailBias: null,
        outputDir: null,
      });
      setReport(r);
      setMessage(
        `걷기시트 완료 — shared 팔레트 ${r.shared_palette_size}색 · ${(r.generation_ms ?? 0) / 1000}s`,
      );
    } catch (e) {
      setMessage(`걷기시트 생성 실패: ${e}`);
    } finally {
      setBusy(false);
    }
  }

  async function onApprove() {
    if (!report?.sheet_png_base64) return;
    try {
      const dataUrl = `data:image/png;base64,${report.sheet_png_base64}`;
      const path = await approveResult(
        dataUrl,
        "character_walk",
        "걷기시트",
        approve,
      );
      setApprovedMsg(`승인 — 저장: ${path} · 완성`);
    } catch (e) {
      setApprovedMsg(`승인 실패: ${e}`);
    }
  }

  const detail = report
    ? JSON.stringify(
        {
          rows: report.rows,
          registration: report.registration,
          walk_status: report.walk_status,
          overall: report.overall,
        },
        null,
        2,
      )
    : "";

  return (
    <div className="two-col">
    <section className="card input-panel">
      <div className="card-title">③ 걷기 — 참고용</div>
      <p className="muted">{CHARACTER_STEPS[2].desc}</p>
      <div className="field-row">
        <BrowseField
          label="기본 한 장 경로 (① 승인본이 자동으로 채워진다)"
          value={masterPath}
          onChange={setMasterPath}
          placeholder="D:\game\curated\master-still.png"
          filters={[{ name: "이미지", extensions: ["png"] }]}
          disabled={!reachable || busy}
        />
        {masterPath.trim() !== "" && (
          <ImagePreview path={masterPath.trim()} alt="기본 한 장 미리보기" />
        )}
      </div>
      {!gate.ok && (
        <p className="message">
          걷기시트를 실행하려면 기본 한 장이 필요하다 — {gate.reason}
        </p>
      )}
      <label className="field">
        <span>캐릭터 프롬프트 (세 단계 공유)</span>
        <input value={characterPrompt} disabled={!reachable || busy} readOnly />
      </label>
      <button
        type="button"
        onClick={onRun}
        disabled={!reachable || busy || !gate.ok}
      >
        {busy ? "걷기시트 생성 중…" : "걷기시트 생성 (참고용)"}
      </button>
      {report && (
        <>
          <VerdictSummary
            human={`${humanOverall(report.overall)} — 걷기시트 · 자동 검사는 참고용 등급까지`}
            detail={detail}
          />
          <ul className="batch-results">
            {report.rows.map((r) => (
              <li
                key={r.direction}
                className={r.verdict === "pass" ? "ok" : r.verdict === "best-effort" ? "" : "err"}
              >
                {r.direction} —{" "}
                {r.verdict === "pass"
                  ? "사용 가능"
                  : r.verdict === "best-effort"
                    ? "참고용"
                    : "참고용 (새 방식)"}{" "}
                — 걷기 변화{" "}
                {r.gait_warn || r.still_warn ? "약함" : "있음"} (자세한 수치는 자세히)
              </li>
            ))}
          </ul>
          {report.sheet_png_base64 && (
            <div className="result">
              <img
                src={`data:image/png;base64,${report.sheet_png_base64}`}
                alt="걷기시트"
                className="sheet-preview"
              />
              <div className="result-meta">
                4×4 걷기시트 · 셀 {report.cell_size}px · {report.frames_registered}프레임
              </div>
            </div>
          )}
          {report.sheet_png_base64 && (
            <>
              <button type="button" onClick={onApprove} disabled={!reachable}>
                승인 → 완성
              </button>
              {approvedMsg && <p className="message">{approvedMsg}</p>}
            </>
          )}
        </>
      )}
      {message && <p className="message">{message}</p>}
      {!reachable && <p className="muted">ComfyUI 기동 후 생성 가능</p>}
    </section>
    <section className="card result-panel">
      <div className="card-title">결과</div>
      {report && (
        <>
          <VerdictSummary
            human={`${humanOverall(report.overall)} — 걷기시트 · 자동 검사는 참고용 등급까지`}
            detail={detail}
          />
          <ul className="batch-results">
            {report.rows.map((r) => (
              <li
                key={r.direction}
                className={r.verdict === "pass" ? "ok" : r.verdict === "best-effort" ? "" : "err"}
              >
                {r.direction} —{" "}
                {r.verdict === "pass"
                  ? "사용 가능"
                  : r.verdict === "best-effort"
                    ? "참고용"
                    : "참고용 (새 방식)"}{" "}
                — 걷기 변화{" "}
                {r.gait_warn || r.still_warn ? "약함" : "있음"} (자세한 수치는 자세히)
              </li>
            ))}
          </ul>
          {report.sheet_png_base64 && (
            <div className="result">
              <img
                src={`data:image/png;base64,${report.sheet_png_base64}`}
                alt="걷기시트"
                className="sheet-preview"
              />
              <div className="result-meta">
                4×4 걷기시트 · 셀 {report.cell_size}px · {report.frames_registered}프레임
              </div>
            </div>
          )}
          {report.sheet_png_base64 && (
            <>
              <button type="button" onClick={onApprove} disabled={!reachable}>
                승인 → 완성
              </button>
              {approvedMsg && <p className="message">{approvedMsg}</p>}
            </>
          )}
        </>
      )}
      {!report && !busy && (
        <p className="muted">왼쪽에서 걷기시트를 만들면 결과가 여기에 보인다.</p>
      )}
      {!reachable && <p className="muted">ComfyUI 기동 후 생성 가능</p>}
    </section>
    </div>
  );
}

/// 승인 목록 — 최근 승인 기록의 썸네일. 파일이 사라졌으면 '파일 없음'.
function ApprovalList() {
  const history = useWorkStore((st) => st.history);
  if (history.length === 0) {
    return <p className="muted">아직 승인한 결과가 없다.</p>;
  }
  return (
    <div style={{ display: "flex", gap: 8, flexWrap: "wrap" }}>
      {history.slice(0, 12).map((a) => (
        <div key={`${a.kind}-${a.approvedAt}`} style={{ width: 128 }}>
          <ImagePreview path={a.path} maxEdge={128} alt={`승인: ${a.label}`} />
          <div className="muted" style={{ fontSize: 12 }}>
            {a.label}
          </div>
        </div>
      ))}
    </div>
  );
}

export default function CharacterScreen({ reachable }: { reachable: boolean }) {
  const [method, setMethod] = useState<string | null>(null);
  const [characterPrompt, setCharacterPrompt] = useState(
    "a chibi knight in silver armor with a red plume on the helmet, holding a greatsword and a shield",
  );

  return (
    <>
      <div className="card">
        <div className="card-title">캐릭터 — 세 단계로 만든다</div>
        <div className="chips">
          {CHARACTER_STEPS.map((s, i) => (
            <span key={s.kind} className={`chip chip-ok`}>
              {s.step}
              {i < CHARACTER_STEPS.length - 1 ? " →" : ""}
            </span>
          ))}
        </div>
        <label className="field">
          <span>캐릭터 프롬프트 (세 단계 공유)</span>
          <input
            value={characterPrompt}
            onChange={(e) => setCharacterPrompt(e.currentTarget.value)}
            placeholder="a chibi knight in silver armor…"
            disabled={!reachable}
          />
        </label>
        <ApprovalList />
      </div>
      <MethodsRow screen="character" selected={method} onSelect={setMethod} />
      <GenerateSection
        reachable={reachable}
        characterPrompt={characterPrompt}
        onPromptChange={setCharacterPrompt}
      />
      <DirectionSection reachable={reachable} characterPrompt={characterPrompt} />
      <WalkSection reachable={reachable} characterPrompt={characterPrompt} />
    </>
  );
}
