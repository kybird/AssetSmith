import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { MethodsRow } from "../components/MethodCard";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { QueueEnqueueForm } from "../components/QueueEnqueueForm";
import { BrowseField } from "../components/BrowseField";
import { useQueueAutoDrain } from "../hooks/useQueueAutoDrain";
import type { QueueEnqueueArgs } from "../queueForm";
import type { QueueItemWire } from "../wire";

type BatchItemInput = { name: string; prompt: string };

type BatchItemResultWire = {
  name: string;
  status: "success" | "failed";
  seed?: number | null;
  attempts: number;
  reason?: string | null;
};

type BatchReportWire = {
  results: BatchItemResultWire[];
  asset_id: string;
  cell_size: number;
  success_count: number;
  sheet_png_base64?: string | null;
  written_dir?: string | null;
};

type BatchProgress = {
  index: number;
  total: number;
  item: string;
  phase: string;
};

function BatchSection({ reachable }: { reachable: boolean }) {
  const [listText, setListText] = useState(
    "red potion|a red potion bottle, game item icon, crisp pixel art\nblue potion|a blue potion bottle, game item icon, crisp pixel art\nsmall sword|a small sword, game item icon, crisp pixel art",
  );
  const [cellSize, setCellSize] = useState(32);
  const [outputDir, setOutputDir] = useState("");
  const [busy, setBusy] = useState(false);
  const [progress, setProgress] = useState<BatchProgress | null>(null);
  const [report, setReport] = useState<BatchReportWire | null>(null);
  const [message, setMessage] = useState<string | null>(null);

  useEffect(() => {
    let unlisten: UnlistenFn | undefined;
    listen<BatchProgress>("batch-progress", (e) => setProgress(e.payload)).then((u) => {
      unlisten = u;
    });
    return () => unlisten?.();
  }, []);

  const items: BatchItemInput[] = listText
    .split("\n")
    .map((l) => l.trim())
    .filter((l) => l.length > 0)
    .map((l) => {
      const [name, ...rest] = l.split("|");
      return { name: (name ?? "").trim(), prompt: rest.join("|").trim() };
    });
  const invalid = items.filter((i) => !i.name || !i.prompt);

  async function onRun() {
    setBusy(true);
    setMessage(null);
    setReport(null);
    setProgress(null);
    try {
      const r = await invoke<BatchReportWire>("batch_generate_icons", {
        items,
        cellSize,
        assetId: `batch-${new Date().toISOString().slice(0, 10)}`,
        negative: null,
        detailBias: null,
        outputDir: outputDir.trim() || null,
      });
      setReport(r);
      setMessage(`배치 완료 — 성공 ${r.success_count}/${r.results.length}`);
    } catch (e) {
      setMessage(`배치 실패: ${e}`);
    } finally {
      setBusy(false);
    }
  }

  const phaseLabel = (p: string) =>
    p === "generating" ? "생성" : p === "processing" ? "후처리" : p === "assembling" ? "조립" : "완료";

  return (
    <section className="card">
      <div className="card-title">T2 아이콘 배치 (목록 → 순차 생성 → 시트)</div>
      <label className="field">
        <span>목록 — 한 줄에 하나: 이름|프롬프트</span>
        <textarea
          rows={4}
          value={listText}
          onChange={(e) => setListText(e.currentTarget.value)}
          disabled={!reachable || busy}
        />
      </label>
      {invalid.length > 0 && (
        <p className="message">
          {invalid.length}줄이 "이름|프롬프트" 형태가 아니다 — 조용히 건너뛰지 않는다
        </p>
      )}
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
        <BrowseField
          small
          label="출력 폴더 (선택 — curated/ 납품)"
          value={outputDir}
          onChange={setOutputDir}
          placeholder="D:\game\Assets\Art\icons"
          directory
          disabled={!reachable || busy}
        />
        <button type="button" onClick={onRun} disabled={!reachable || busy || items.length === 0 || invalid.length > 0}>
          {busy ? "배치 실행 중…" : `배치 실행 (${items.length}건)`}
        </button>
      </div>
      {progress && busy && (
        <p className="message">
          [{progress.index + 1}/{progress.total}] {progress.item} — {phaseLabel(progress.phase)}
        </p>
      )}
      {report && (
        <>
          <ul className="batch-results">
            {report.results.map((r) => (
              <li key={r.name} className={r.status === "success" ? "ok" : "err"}>
                {r.status === "success"
                  ? `${r.name} — 성공 (seed ${r.seed}, ${r.attempts}회)`
                  : `${r.name} — 실패: ${r.reason}`}
              </li>
            ))}
          </ul>
          {report.sheet_png_base64 && (
            <div className="result">
              <img
                src={`data:image/png;base64,${report.sheet_png_base64}`}
                alt="batch sheet"
                className="sheet-preview"
              />
              <div className="result-meta">
                시트 {report.success_count}아이콘 · 셀 {report.cell_size}px · 2^n 캔버스
              </div>
            </div>
          )}
        </>
      )}
      {message && <p className="message">{message}</p>}
      {!reachable && <p className="muted">ComfyUI 기동 후 배치 가능</p>}
    </section>
  );
}

// T4 4방향 정지 — 승인된 마스터 스틸 → 2단계 앵커(front=마스터 참조 →
// left/right/back=앵커 참조, base 재부착 금지) → shared 팔레트 → 4방향 시트.
// 방향 게이트는 기록 전용 — 판정이 어긋나도 실패로 만들지 않는다.


type GpuPlanWire = { instances: number; ports: number[]; reason: string };

function QueueSection({ reachable }: { reachable: boolean }) {
  const [items, setItems] = useState<QueueItemWire[] | null>(null);
  const [plan, setPlan] = useState<GpuPlanWire | null>(null);
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState<string | null>(null);

  const { enabled: autoDrain, setEnabled: setAutoDrain, drain } = useQueueAutoDrain();

  const refresh = useCallback(async () => {
    setItems(await invoke<QueueItemWire[]>("queue_list").catch(() => null));
    setPlan(await invoke<GpuPlanWire>("queue_gpu_plan").catch(() => null));
  }, []);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  async function onEnqueue(args: QueueEnqueueArgs) {
    setBusy(true);
    try {
      await invoke("queue_enqueue", args);
      await refresh();
      // 자동 드레인(카드 4) — 제출 성공 뒤 기본 켜짐. 실패해도 등록은 유지.
      if (autoDrain) {
        try {
          const r = await drain();
          setMessage(`등록+드레인 — done ${r.done} · failed ${r.failed}`);
          await refresh();
        } catch (e) {
          setMessage(`등록 완료 · 자동 드레인 실패: ${e}`);
        }
      }
    } catch (e) {
      setMessage(`제출 실패: ${e}`);
    } finally {
      setBusy(false);
    }
  }

  async function onPrioritize(id: number, priority: number) {
    try {
      const changed = await invoke<boolean>("queue_reprioritize", { id, priority });
      if (!changed) {
        setMessage("실행 중 항목은 우선순위를 변경할 수 없다 — 대기 항목만 대상");
      }
      await refresh();
    } catch (e) {
      setMessage(`우선순위 변경 실패: ${e}`);
    }
  }

  async function onDrain() {
    setBusy(true);
    try {
      const r = await invoke<{ done: number; failed: number }>("queue_drain", {
        gpuCount: null,
      });
      setMessage(`큐 드레인 — done ${r.done} · failed ${r.failed}`);
      await refresh();
    } catch (e) {
      setMessage(`드레인 실패: ${e}`);
    } finally {
      setBusy(false);
    }
  }

  return (
    <section className="card">
      <div className="card-title">
        생성 큐
        {plan && (
          <span className="chip chip-ok">
            GPU {plan.instances} · {plan.reason} · {plan.ports.join(",")}
          </span>
        )}
      </div>
      <QueueEnqueueForm disabled={!reachable || busy} onSubmit={onEnqueue} />
      <div className="field-row">
        <label className="field small">
          <span>
            <input
              type="checkbox"
              checked={autoDrain}
              onChange={(e) => setAutoDrain(e.currentTarget.checked)}
            />{" "}
            제출 뒤 자동 드레인
          </span>
        </label>
        <button type="button" onClick={onDrain} disabled={!reachable || busy}>
          {busy ? "드레인 중…" : "큐 드레인"}
        </button>
      </div>
      {items && items.length > 0 && (
        <ul className="batch-results">
          {items.map((it) => (
            <li
              key={it.id}
              className={it.status === "done" ? "ok" : it.status === "failed" ? "err" : ""}
            >
              [{it.status}] {it.name} (우선순위 {it.priority}
              {it.assigned_port ? ` · 포트 ${it.assigned_port}` : ""}
              {it.error ? ` — ${it.error}` : ""})
              {it.status === "queued" && (
                <>
                  {" "}
                  <button onClick={() => void onPrioritize(it.id, 10)}>[긴급]</button>
                  <button onClick={() => void onPrioritize(it.id, 500)}>[후순]</button>
                </>
              )}
            </li>
          ))}
        </ul>
      )}
      {message && <p className="message">{message}</p>}
      {!reachable && <p className="muted">큐 제출·드레인은 앱 런타임에서 가능</p>}
    </section>
  );
}

// Kenney 검색·컨택트시트 — FTS5 검색 → NEAREST 그리드 → 셀 클릭 선택 → 채택.


export default function IconsScreen({ reachable }: { reachable: boolean }) {
  const [method, setMethod] = useState<string | null>(null);

    return (
    <>
      <MethodsRow screen="icons" selected={method} onSelect={setMethod} />
      <BatchSection reachable={reachable} />
      <QueueSection reachable={reachable} />
    </>
  );
}
