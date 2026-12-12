import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { QueueItemWire } from "../wire";

type Props = {
  open: boolean;
  onClose: () => void;
};

/// 큐 패널 — 상단 요약을 누르면 오른쪽에서 슬라이드 인 (설계 §8).
/// 대기·실행·완료 목록, 긴급·후순위, 직접 실행. 등록은 아이콘 화면의
/// '큐에 추가' 폼(QueueEnqueueForm)이 담당한다.

/** 큐 항목 상태 사람 말 — 영문 상태(queued·running·…)는 화면에 노출하지
 *  않는다(용어 규칙 §9 — 상태 값은 코드 식별자로만 비교한다). */
const QUEUE_STATUS_LABEL: Record<string, string> = {
  queued: "대기",
  running: "실행 중",
  done: "완료",
  failed: "실패",
};

function queueStatusLabel(status: string): string {
  return QUEUE_STATUS_LABEL[status] ?? "진행 중";
}

export function QueueDrawer({ open, onClose }: Props) {
  const [items, setItems] = useState<QueueItemWire[] | null>(null);
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState<string | null>(null);

  const refresh = useCallback(async () => {
    setItems(await invoke<QueueItemWire[]>("queue_list").catch(() => null));
  }, []);

  useEffect(() => {
    if (!open) return;
    void refresh();
    const t = setInterval(refresh, 5000);
    return () => clearInterval(t);
  }, [open, refresh]);

  async function reprioritize(id: number, priority: number) {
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

  async function drain() {
    setBusy(true);
    try {
      const r = await invoke<{ done: number; failed: number }>("queue_drain", {
        gpuCount: null,
      });
      setMessage(`실행 완료 — 완료 ${r.done} · 실패 ${r.failed}`);
      await refresh();
    } catch (e) {
      setMessage(`실행 실패: ${e}`);
    } finally {
      setBusy(false);
    }
  }

  if (!open) return null;

  return (
    <div
      style={{
        position: "fixed",
        top: 0,
        right: 0,
        bottom: 0,
        width: 360,
        background: "#1d1d22",
        borderLeft: "1px solid #444",
        padding: 14,
        overflowY: "auto",
        zIndex: 50,
      }}
    >
      <div style={{ display: "flex", justifyContent: "space-between" }}>
        <h2 style={{ margin: 0, fontSize: 18 }}>큐</h2>
        <button type="button" onClick={onClose}>
          닫기
        </button>
      </div>
      <button type="button" onClick={drain} disabled={busy} style={{ margin: "10px 0" }}>
        {busy ? "실행 중…" : "직접 실행"}
      </button>
      {items === null && <p className="muted">큐를 읽는 중…</p>}
      {items !== null && items.length === 0 && (
        <p className="muted">큐가 비어 있다 — 아이콘 화면의 '큐에 추가'로 등록한다.</p>
      )}
      <ul className="batch-results">
        {(items ?? []).map((it) => (
          <li
            key={it.id}
            className={it.status === "done" ? "ok" : it.status === "failed" ? "err" : ""}
          >
            [{queueStatusLabel(it.status)}] {it.name}{" "}
            {it.kind === "noop" && <span className="muted">(빈 작업)</span>} (우선순위{" "}
            {it.priority}
            {it.assigned_port ? ` · 포트 ${it.assigned_port}` : ""}
            {it.error ? ` — ${it.error}` : ""})
            {it.status === "queued" && (
              <>
                {" "}
                <button onClick={() => void reprioritize(it.id, 10)}>[긴급]</button>
                <button onClick={() => void reprioritize(it.id, 500)}>[후순]</button>
              </>
            )}
          </li>
        ))}
      </ul>
      {message && <p className="message">{message}</p>}
    </div>
  );
}
