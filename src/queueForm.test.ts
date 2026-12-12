// queueForm 계약 테스트 — 등록 인자가 queue_enqueue 명령 시그니처와
// queue_item_plan 계약(icon=payload.prompt 필수·width 512|1024, noop=payload null,
// 미지정 kind 거절)과 맞는지 증명한다 (큐 UI 카드 ③ — 코드 경로 증명).
import { describe, expect, it } from "vitest";
import { buildEnqueueArgs, QUEUE_KINDS, QUEUE_WIDTHS } from "./queueForm";

describe("buildEnqueueArgs — queue_item_plan 계약 미러", () => {
  it("icon 정상 등록 — payload에 prompt·width를 실어 보낸다", () => {
    const r = buildEnqueueArgs({
      name: "red potion",
      kind: "icon",
      prompt: "a red potion bottle, game item icon",
      width: 512,
    });
    expect(r.ok).toBe(true);
    if (r.ok) {
      expect(r.args.name).toBe("red potion");
      expect(r.args.kind).toBe("icon");
      expect(r.args.priority).toBe(100);
      expect(r.args.payload).toEqual({
        prompt: "a red potion bottle, game item icon",
        width: 512,
      });
    }
  });

  it("icon 빈 프롬프트 — 등록 전 거절 (조용한 빈 문자열 금지)", () => {
    const r = buildEnqueueArgs({
      name: "x",
      kind: "icon",
      prompt: "   ",
      width: 512,
    });
    expect(r.ok).toBe(false);
    if (!r.ok) expect(r.error).toContain("프롬프트");
  });

  it("icon 빈 이름 — 거절", () => {
    const r = buildEnqueueArgs({ name: "  ", kind: "icon", prompt: "p", width: 512 });
    expect(r.ok).toBe(false);
    if (!r.ok) expect(r.error).toContain("이름");
  });

  it("width 프리셋 밖 — 거절 (512|1024만)", () => {
    const r = buildEnqueueArgs({ name: "x", kind: "icon", prompt: "p", width: 256 });
    expect(r.ok).toBe(false);
    if (!r.ok) expect(r.error).toContain("프리셋");
    // 프리셋 양쪽은 통과.
    expect(buildEnqueueArgs({ name: "x", kind: "icon", prompt: "p", width: 1024 }).ok).toBe(true);
    expect(QUEUE_WIDTHS).toEqual([512, 1024]);
  });

  it("noop — payload null (생성 없는 작업)", () => {
    const r = buildEnqueueArgs({ name: "tick", kind: "noop", prompt: "", width: 512 });
    expect(r.ok).toBe(true);
    if (r.ok) expect(r.args.payload).toBeNull();
  });

  it("미지정 kind — 거절 (지원 종류만 선택지에 존재)", () => {
    expect(QUEUE_KINDS).toEqual(["icon", "noop"]);
    const r = buildEnqueueArgs({ name: "x", kind: "mystery", prompt: "p", width: 512 });
    expect(r.ok).toBe(false);
    if (!r.ok) expect(r.error).toContain("icon|noop");
  });
});

describe("seed_base — 재현성 (빈칸과 0의 구분)", () => {
  it("빈칸 — seed_base 키 자체를 생략한다 (서버 기본값)", () => {
    const r = buildEnqueueArgs({
      name: "x",
      kind: "icon",
      prompt: "p",
      width: 512,
      seedBase: "",
    });
    expect(r.ok).toBe(true);
    if (r.ok) expect(r.args.payload).not.toHaveProperty("seed_base");
  });

  it('"0" — 유효한 시드로 전송된다 (빈칸과 구분)', () => {
    const r = buildEnqueueArgs({
      name: "x",
      kind: "icon",
      prompt: "p",
      width: 512,
      seedBase: "0",
    });
    expect(r.ok).toBe(true);
    if (r.ok) expect(r.args.payload).toHaveProperty("seed_base", 0);
  });

  it('"1234" — 정수 그대로 전송', () => {
    const r = buildEnqueueArgs({
      name: "x",
      kind: "icon",
      prompt: "p",
      width: 512,
      seedBase: "1234",
    });
    expect(r.ok).toBe(true);
    if (r.ok) expect(r.args.payload).toHaveProperty("seed_base", 1234);
  });

  it("비정수·음수 — 등록 전 거절", () => {
    for (const bad of ["abc", "-3", "1.5"]) {
      const r = buildEnqueueArgs({
        name: "x",
        kind: "icon",
        prompt: "p",
        width: 512,
        seedBase: bad,
      });
      expect(r.ok).toBe(false);
      if (!r.ok) expect(r.error).toContain("seed_base");
    }
  });
});
