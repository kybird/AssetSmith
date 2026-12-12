// 백엔드 직렬화 타입·표시 헬퍼 — 화면·부품이 공유한다 (snake_case 그대로).
// 이전: App.tsx 상단 타입 블록 (화면 재구성 1단계).
export type GpuInfo = { index: number; name: string; vram_mb: number };

export type ComfyStatus = {
  reachable: boolean;
  port: number;
  spawned_by_app: boolean;
  system_stats: {
    system?: { comfyui_version?: string; python_version?: string };
    devices?: { name: string; vram_total: number }[];
  } | null;
  error: string | null;
};

export type RuntimeInfo = {
  root: string;
  python: string;
  python_exists: boolean;
  main_py_exists: boolean;
  port: number;
  use_sage_attention: boolean;
};

export type GenResult = { image_data_url: string; filename: string; seed: number };

export type GenError = {
  status: "held" | "failed";
  kind: string; // retryable_exhausted | pre_submission_rejected
  attempts: number;
  last_error: string;
  seeds: number[];
  message: string;
};

export type TemplateInfo = { id: string; label: string; required_params: string[] };

// 부분 재생성(partial_regen) — 후보 한 장·보고. 저장은 프론트의 승인 흐름이
// save_result 로 하므로 후보는 base64 data URL 로만 온다.
export type RegenCandidateWire = {
  status: "success" | "failed";
  data_url?: string | null;
  filename?: string | null;
  seed?: number | null;
  attempts: number;
  reason?: string | null;
};

export type RegenReportWire = {
  candidates: RegenCandidateWire[];
  success_count: number;
};

export type ComfyProgress = {
  kind: string; // execution_start | executing | progress | execution_success | execution_error | ws_closed
  node: string | null;
  value: number | null;
  max: number | null;
  prompt_id: string | null;
  message: string | null;
};

export function progressLabel(p: ComfyProgress): string {
  switch (p.kind) {
    case "execution_start":
      return "실행 시작";
    case "executing":
      return p.node ? `노드 ${p.node} 실행 중` : "실행 종료 대기";
    case "progress": {
      const pct =
        p.value != null && p.max ? Math.round((p.value / p.max) * 100) : null;
      return `샘플링 ${p.value ?? "?"}/${p.max ?? "?"}${pct != null ? ` (${pct}%)` : ""}`;
    }
    case "execution_success":
      return "완료 (execution_success)";
    case "execution_error":
      return `실패 (execution_error)${p.message ? `: ${p.message}` : ""}`;
    case "ws_closed":
      return `스트림 종료${p.message ? ` — ${p.message}` : ""}`;
    default:
      return p.kind;
  }
}

export type QueueItemWire = {
  id: number;
  name: string;
  status: string;
  priority: number;
  kind: string;
  error?: string | null;
  assigned_port?: number | null;
};
