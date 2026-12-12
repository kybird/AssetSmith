// 큐 등록 폼 — queue_enqueue 명령 인자 조립 (queue_item_plan 계약 미러).
//
// Rust 쪽 계약(lib.rs queue_item_plan):
// - kind "icon": payload.prompt 필수(빈 값 loud reject), payload.width는
//   512|1024 프리셋(기본 512), payload.seed_base 선택(기본 0+서버 난수).
// - kind "noop": payload 없음(null).
// - 미지정 kind: loud reject.
// 이 모듈이 그 계약을 TS 타입으로 고정하고, 화면은 여기로만 등록 인자를 만든다.

export type QueueKind = "icon" | "noop";

/// queue_item_plan이 지원하는 종류만 — 가짜 선택지 금지 (카드 ②).
export const QUEUE_KINDS: readonly QueueKind[] = ["icon", "noop"] as const;

/// payload.width 프리셋 — queue_item_plan과 동일.
export const QUEUE_WIDTHS: readonly number[] = [512, 1024] as const;

export type QueueEnqueueArgs = {
  name: string;
  kind: QueueKind;
  priority: number;
  payload: { prompt: string; width: number; seed_base?: number } | null;
};

export type EnqueueInput = {
  name: string;
  kind: string;
  prompt: string;
  width: number;
  /** 문자열 그대로 받는다 — 빈칸=서버 기본값(미전송), "0"도 유효 시드. */
  seedBase?: string;
};

export type EnqueueValidation =
  | { ok: true; args: QueueEnqueueArgs }
  | { ok: false; error: string };

/// 등록 인자 조립+검증 — 빈 프롬프트·빈 이름·프리셋 밖은 등록 전에 거절한다
/// (조용한 빈 문자열 등록 금지 — 카드 ①).
export function buildEnqueueArgs(input: EnqueueInput): EnqueueValidation {
  const name = input.name.trim();
  if (!name) {
    return { ok: false, error: "이름이 비어 있다 — 큐 항목 식별 필요" };
  }
  const kind = input.kind as QueueKind;
  if (!QUEUE_KINDS.includes(kind)) {
    return {
      ok: false,
      error: `지원하지 않는 종류 '${input.kind}' — icon|noop만 등록 가능`,
    };
  }
  if (kind === "icon") {
    const prompt = input.prompt.trim();
    if (!prompt) {
      return { ok: false, error: "프롬프트가 비어 있다 — icon 등록에는 필수" };
    }
    if (!QUEUE_WIDTHS.includes(input.width)) {
      return {
        ok: false,
        error: `width ${input.width}는 프리셋 밖이다 — 512|1024`,
      };
    }
    // seed_base — 빈칸은 키 자체를 생략(서버 기본값), "0"은 유효 시드로 전송.
    // 빈칸과 0의 구분이 재현성 계약의 핵심이다.
    let seedBase: number | undefined;
    if (input.seedBase !== undefined && input.seedBase.trim() !== "") {
      const parsed = Number(input.seedBase.trim());
      if (!Number.isFinite(parsed) || parsed < 0 || !Number.isInteger(parsed)) {
        return {
          ok: false,
          error: `seed_base '${input.seedBase}'는 0 이상의 정수여야 한다`,
        };
      }
      seedBase = parsed;
    }
    return {
      ok: true,
      args: {
        name,
        kind,
        priority: 100,
        payload:
          seedBase === undefined
            ? { prompt, width: input.width }
            : { prompt, width: input.width, seed_base: seedBase },
      },
    };
  }
  return { ok: true, args: { name, kind, priority: 100, payload: null } };
}
