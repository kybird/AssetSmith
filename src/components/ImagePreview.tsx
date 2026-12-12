import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";

type Props = {
  path: string;
  /** 미리보기 긴 변 상한(px) — 없으면 512. 1~2048 밖은 백엔드 loud reject와 같은 규칙으로 거절. */
  maxEdge?: number;
  alt?: string;
};

/// image_preview 명령의 반환 와이어 (src-tauri preview.rs — snake_case 유지).
type PreviewWire = { data_url: string; width: number; height: number };

type PreviewState =
  | { phase: "loading" }
  | { phase: "error"; message: string }
  | { phase: "ready"; wire: PreviewWire };

export const PREVIEW_DEFAULT_EDGE = 512;
export const PREVIEW_MAX_EDGE = 2048;

/// 미리보기 인자 조립 — image_preview 명령 시그니처(path, max_edge)의 프론트
/// 미러. 렌더 밖 순수 함수로 분리해 vitest가 백엔드 계약과의 일치를 증명한다
/// (queueForm.test.ts의 계약 미러 방식과 동일). 빈 경로·범위 밖 maxEdge는
/// 호출 전에 거절한다 — 조용한 클램프 금지(백엔드와 같은 loud 규칙).
export function buildPreviewArgs(
  path: string,
  maxEdge?: number,
): { ok: true; args: { path: string; maxEdge?: number } } | { ok: false; error: string } {
  const p = path.trim();
  if (!p) {
    return { ok: false, error: "파일이 없다 — 먼저 파일을 고르시오." };
  }
  if (maxEdge !== undefined) {
    if (!Number.isInteger(maxEdge) || maxEdge < 1 || maxEdge > PREVIEW_MAX_EDGE) {
      return {
        ok: false,
        error: `미리보기 크기(maxEdge)는 1~${PREVIEW_MAX_EDGE} 사이의 정수여야 한다 — 받은 값: ${maxEdge}`,
      };
    }
  }
  return { ok: true, args: { path: p, maxEdge } };
}

/// 경로만 보이던 곳에 실제 그림을 보여주는 부품 (설계 §6). Props 기반 —
/// 숨은 전역 상태 없이 path가 바뀌면 다시 읽는다. 로딩·파일 없음·오류를
/// 사람 말로 보인다.
export function ImagePreview({ path, maxEdge, alt }: Props) {
  const [state, setState] = useState<PreviewState>({ phase: "loading" });

  useEffect(() => {
    // path가 비어 있으면 호출 전에 '파일 없음' — 사람 말 안내 (loud, 조용한 빈칸 금지).
    const built = buildPreviewArgs(path, maxEdge);
    if (!built.ok) {
      setState({ phase: "error", message: built.error });
      return;
    }
    // maxEdge가 undefined면 키 자체를 빼 보낸다 — Option<u32> None과 정확히 일치.
    const args = built.args.maxEdge === undefined ? { path: built.args.path } : built.args;
    let live = true;
    setState({ phase: "loading" });
    invoke<PreviewWire>("image_preview", args)
      .then((wire) => {
        if (live) setState({ phase: "ready", wire });
      })
      .catch((e) => {
        if (live) setState({ phase: "error", message: String(e) });
      });
    return () => {
      live = false;
    };
  }, [path, maxEdge]);

  if (state.phase === "loading") {
    return (
      <div className="preview" role="status">
        <span>불러오는 중…</span>
      </div>
    );
  }
  if (state.phase === "error") {
    return (
      <div className="preview preview-error" role="alert">
        <span>{state.message}</span>
      </div>
    );
  }
  const { data_url, width, height } = state.wire;
  return (
    <img
      className="preview-img"
      src={data_url}
      alt={alt ?? `${width}×${height}`}
      title={`${width}×${height}`}
      style={{ maxWidth: "100%", maxHeight: 256, imageRendering: "pixelated" }}
    />
  );
}
