import type { ComfyProgress } from "../wire";
import { progressLabel } from "../wire";

export function ProgressBar({ p }: { p: ComfyProgress }) {
  const pct =
    p.kind === "progress" && p.value != null && p.max
      ? Math.min(100, Math.round((p.value / p.max) * 100))
      : p.kind === "execution_success"
        ? 100
        : null;
  const indeterminate = pct == null && (p.kind === "executing" || p.kind === "execution_start");
  const cls = p.kind === "execution_error" ? "err" : p.kind === "execution_success" ? "ok" : "";
  return (
    <div className="progress">
      <div className="progress-track">
        <div
          className={`progress-fill ${cls}${indeterminate ? " indet" : ""}`}
          style={{ width: pct != null ? `${pct}%` : undefined }}
        />
      </div>
      <span className="progress-label">{progressLabel(p)}</span>
    </div>
  );
}
