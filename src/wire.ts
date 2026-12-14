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

/** 진행 한 줄 — 사람 말만 (용어 규칙 §9). 뒤단 식별자(노드 id·이벤트 종류)는
 *  화면에 노출하지 않는다: 원문이 필요하면 콘솔 [자세히]에 남긴다. */
export function progressLabel(p: ComfyProgress): string {
  switch (p.kind) {
    case "execution_start":
      return "준비 중…";
    case "executing":
      return p.node ? "그리는 중…" : "마무리하는 중…";
    case "progress": {
      const pct =
        p.value != null && p.max ? Math.round((p.value / p.max) * 100) : null;
      return `그리는 중 ${p.value ?? "?"}/${p.max ?? "?"}${pct != null ? ` (${pct}%)` : ""}`;
    }
    case "execution_success":
      return "완료";
    case "execution_error":
      // 원문(백엔드 메시지)은 generate() 의 콘솔 기록이 남긴다 — 여기선 상태만.
      return "실패 — 이유는 아래 콘솔 기록에 있다";
    case "ws_closed":
      return "연결이 닫혔다 — 결과를 기다리는 중";
    default:
      return "진행 중…";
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

/// 단일 방향 정지 ('앞 뷰 칸에서 이 뷰만 다시 그리기' 카드) — t4_direction_single:
/// 기준 한 장 + Direction 1개 → 1024² 한 장. 실제 생성 시드를 함께 돌려준다
/// ('한 장 생성' 카드의 시드 배지와 같은 데이터 흐름).
export type T4SingleResult = {
  direction: string;
  seed: number;
  image_data_url: string;
};

/// 보존함 항목 ('보존함 목록 — 저장 그림 열거 invoke' 카드) — list_saved_images:
/// 작업 폴더의 저장 그림(승인본)을 기본 메타와 함께 mtime 최신순으로 열거한다.
export type SavedImageEntry = {
  path: string;
  kind: string;
  label: string;
  mtime_ms: number;
  size: number;
};
