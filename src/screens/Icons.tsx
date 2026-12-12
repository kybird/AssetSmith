// 아이콘 화면 — 방법 카드(단일·배치) + 목록 배치 + 큐에 추가 (설계 §4·§8).
// 왼쪽 입력 · 오른쪽 결과 2단 배치.

import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { MethodsRow } from "../components/MethodCard";
import { QueueEnqueueForm } from "../components/QueueEnqueueForm";
import { BrowseField } from "../components/BrowseField";
import { useQueueAutoDrain } from "../hooks/useQueueAutoDrain";
import type { QueueEnqueueArgs } from "../queueForm";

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

function phaseLabel(p: string) {
  return p === "generating"
    ? "생성"
    : p === "processing"
      ? "후처리"
      : p === "assembling"
        ? "시트 조립"
        : "완료";
}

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

  const items: BatchItemInput[] = [];
  const invalid: string[] = [];
  for (const line of listText.split("\n")) {
    const t = line.trim();
    if (t === "") continue;
    const sep = t.indexOf("|");
    if (sep <= 0) {
      invalid.push(t);
      continue;
    }
    items.push({ name: t.slice(0, sep).trim(), prompt: t.slice(sep + 1).trim() });
  }

  useEffect(() => {
    let unlisten: UnlistenFn | undefined;
    listen<BatchProgress>("batch-progress", (e) => setProgress(e.payload)).then((u) => {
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
      const r = await invoke<BatchReportWire>("batch_generate_icons", {
        items,
        cellSize,
        assetId: null,
        negative: null,
        detailBias: null,
        outputDir: outputDir.trim() || null,
      });
      setReport(r);
      setMessage(
        `배치 완료 — 성공 ${r.success_count}/${items.length} · 셀 ${r.cell_size}px`,
      );
    } catch (e) {
      setMessage(`배치 실패: ${e}`);
    } finally {
      setBusy(false);
    }
  }

  return (
    <div className="two-col">
      <section className="card input-panel">
        <div className="card-title">목록 배치 — 여러 아이콘을 한 시트로</div>
        <label className="field">
          <span>목록 — 한 줄에 하나: 이름|프롬프트</span>
          <textarea
            rows={6}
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
            <span>아이콘 크기</span>
            <select
              value={cellSize}
              onChange={(e) => setCellSize(Number(e.currentTarget.value))}
              disabled={!reachable || busy}
            >
              <option value={16}>16</option>
              <option value={32}>32</option>
            </select>
          </label>
        </div>
        <BrowseField
          small
          label="저장 폴더 (선택)"
          value={outputDir}
          onChange={setOutputDir}
          placeholder="D:\game\Assets\Art\icons"
          directory
          disabled={!reachable || busy}
        />
        <button
          type="button"
          onClick={onRun}
          disabled={!reachable || busy || items.length === 0 || invalid.length > 0}
        >
          {busy ? "배치 실행 중…" : `배치 실행 (${items.length}건)`}
        </button>
        {!reachable && <p className="muted">ComfyUI 기동 후 배치 가능</p>}
      </section>
      <section className="card result-panel">
        <div className="card-title">결과</div>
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
                  alt="아이콘 시트"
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
        {!report && !busy && (
          <p className="muted">왼쪽에서 배치를 실행하면 결과가 여기에 보인다.</p>
        )}
      </section>
    </div>
  );
}

function QueueSection({ reachable }: { reachable: boolean }) {
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState<string | null>(null);
  const { enabled: autoDrain, setEnabled: setAutoDrain, drain } = useQueueAutoDrain();

  async function onEnqueue(args: QueueEnqueueArgs) {
    setBusy(true);
    try {
      await invoke("queue_enqueue", args);
      if (autoDrain) {
        try {
          const r = await drain();
          setMessage(`등록+실행 — 완료 ${r.done} · 실패 ${r.failed}`);
        } catch (e) {
          setMessage(`등록 완료 · 자동 실행 실패: ${e}`);
        }
      } else {
        setMessage("등록 완료 — 실행은 상단 '큐' 패널의 직접 실행으로.");
      }
    } catch (e) {
      setMessage(`제출 실패: ${e}`);
    } finally {
      setBusy(false);
    }
  }

  return (
    <section className="card">
      <div className="card-title">큐에 추가</div>
      <QueueEnqueueForm disabled={!reachable || busy} onSubmit={onEnqueue} />
      <label className="field small">
        <span>
          <input
            type="checkbox"
            checked={autoDrain}
            onChange={(e) => setAutoDrain(e.currentTarget.checked)}
          />{" "}
          제출 뒤 자동 실행
        </span>
      </label>
      {message && <p className="message">{message}</p>}
      <p className="muted">대기·실행 목록은 상단 '큐' 요약을 누르면 열리는 패널에서 본다.</p>
    </section>
  );
}

export default function IconsScreen({ reachable }: { reachable: boolean }) {
  const [method, setMethod] = useState<string | null>("icon-batch");
  return (
    <>
      <MethodsRow screen="icons" selected={method} onSelect={setMethod} />
      {method === "icon-single" && (
        <p className="message">
          아이콘 한 장 만들기는 캐릭터 화면과 같은 방식이다 — 캐릭터 화면의 '기본 한 장'에서
          아이콘 템플릿을 고르면 된다.
        </p>
      )}
      <BatchSection reachable={reachable} />
      <QueueSection reachable={reachable} />
    </>
  );
}
