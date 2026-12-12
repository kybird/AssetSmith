// playback 계약 테스트 — 재생 상태 계산(반복·한 번·왕복·fps·프레임 이동)과
// 프레임 자르기 수학(행·열·셀 크기·범위 밖), 가짜 context 로 그리기 분기를
// 증명한다 (재생 부품 카드 AC#1·AC#4). node 환경 — 컴포넌트는 mount 하지 않는다.
import { describe, expect, it } from "vitest";
import {
  advance,
  drawFrame,
  fitZoom,
  frameCount,
  frameRect,
  initialPlayback,
  setFrame,
  setFps,
  setLoop,
  setRow,
  toggle,
  type Playback,
  type SheetImage,
  type SheetSpec,
  type ViewOptions,
} from "./playback";

const WALK: SheetSpec = { rows: 4, cols: 4, cell: 32 }; // 걷기(T5) — 4방향×4프레임, 128×128
const DIRECTIONS: SheetSpec = { rows: 4, cols: 1, cell: 32 }; // 방향(T4) — 4행×1열, 32×128

/** 기록용 가짜 context — node 환경이라 실제 캔버스가 없다. 호출을 전부 모은다. */
type Rec = { op: string; args: unknown[] };
function fakeCtx() {
  const rec: Rec[] = [];
  let smoothing = true;
  let alpha = 1;
  const ctx = {
    get imageSmoothingEnabled() {
      return smoothing;
    },
    set imageSmoothingEnabled(v: boolean) {
      smoothing = v;
      rec.push({ op: "smoothing", args: [v] });
    },
    set fillStyle(v: string) {
      rec.push({ op: "fillStyle", args: [v] });
    },
    set strokeStyle(v: string) {
      rec.push({ op: "strokeStyle", args: [v] });
    },
    set globalAlpha(v: number) {
      alpha = v;
      rec.push({ op: "alpha", args: [v] });
    },
    get globalAlpha() {
      return alpha;
    },
    drawImage(...args: unknown[]) {
      rec.push({ op: "drawImage", args });
    },
    fillRect(...args: unknown[]) {
      rec.push({ op: "fillRect", args });
    },
    beginPath() {
      rec.push({ op: "beginPath", args: [] });
    },
    moveTo(...args: unknown[]) {
      rec.push({ op: "moveTo", args });
    },
    lineTo(...args: unknown[]) {
      rec.push({ op: "lineTo", args });
    },
    stroke() {
      rec.push({ op: "stroke", args: [] });
    },
    save() {
      rec.push({ op: "save", args: [] });
    },
    restore() {
      rec.push({ op: "restore", args: [] });
    },
  };
  return { ctx: ctx as unknown as CanvasRenderingContext2D, rec };
}
const ops = (rec: Rec[], op: string) => rec.filter((x) => x.op === op);

const IMG: SheetImage = {
  source: {} as CanvasImageSource,
  width: 128,
  height: 128,
};

const VIEW: ViewOptions = { zoom: 2, background: "solid", grid: null, onion: false };

/** 걷기 한 스텝(1/8초)씩 진행 — 왕복 시퀀스 관찰용 */
function step(p: Playback, count: number): Playback {
  return advance(p, 1 / 8, count);
}

describe("frameCount — 현재 행의 프레임 수", () => {
  it("null 규격(단일 이미지)은 1프레임", () => {
    expect(frameCount(null)).toBe(1);
  });
  it("걷기 4행×4열 — 행당 4프레임", () => {
    expect(frameCount(WALK)).toBe(4);
  });
  it("방향 4행×1열 — 행당 1프레임", () => {
    expect(frameCount(DIRECTIONS)).toBe(1);
  });
});

describe("frameRect — 시트 자르기 수학", () => {
  it("걷기 첫 셀 (0,0)", () => {
    expect(frameRect(WALK, 0, 0)).toEqual({ sx: 0, sy: 0, sw: 32, sh: 32 });
  });
  it("걷기 2행 3열 — sx=96, sy=64", () => {
    expect(frameRect(WALK, 3, 2)).toEqual({ sx: 96, sy: 64, sw: 32, sh: 32 });
  });
  it("걷기 마지막 셀 (3,3) — 시트 128×128 을 정확히 덮는다", () => {
    expect(frameRect(WALK, 3, 3)).toEqual({ sx: 96, sy: 96, sw: 32, sh: 32 });
  });
  it("방향 시트 4행째 — 세로 32×128 시트의 sy=96", () => {
    expect(frameRect(DIRECTIONS, 0, 3)).toEqual({ sx: 0, sy: 96, sw: 32, sh: 32 });
  });
  it("프레임 범위 밖 — null", () => {
    expect(frameRect(WALK, 4, 0)).toBeNull();
    expect(frameRect(WALK, -1, 0)).toBeNull();
    expect(frameRect(DIRECTIONS, 1, 0)).toBeNull(); // 열이 1뿐
  });
  it("행 범위 밖 — null", () => {
    expect(frameRect(WALK, 0, 4)).toBeNull();
    expect(frameRect(WALK, 0, -1)).toBeNull();
  });
  it("null 규격 — 잘라낼 사각이 없다", () => {
    expect(frameRect(null, 0, 0)).toBeNull();
  });
});

describe("advance — 반복(loop)", () => {
  it("1/8초 → 한 프레임 진행", () => {
    const p = { ...initialPlayback(), playing: true };
    const n = advance(p, 1 / 8, 4);
    expect(n.frame).toBe(1);
    expect(n.playing).toBe(true);
  });
  it("스텝 미만(1/25초)은 제자리 — 나머지는 호출자가 누적한다", () => {
    const p = { ...initialPlayback(), playing: true };
    expect(advance(p, 1 / 25, 4)).toBe(p);
  });
  it("끝에서 처음으로 감는다", () => {
    const p = { ...initialPlayback(), playing: true, frame: 3 };
    expect(advance(p, 1 / 8, 4).frame).toBe(0);
  });
  it("큰 dt — 스텝 수만큼 감아서 진행", () => {
    const p = { ...initialPlayback(), playing: true, frame: 0 };
    expect(advance(p, 1, 4).frame).toBe(0); // 8스텝 = 8%4
    expect(advance({ ...p, frame: 1 }, 1, 4).frame).toBe(1); // (1+8)%4
  });
});

describe("advance — 한 번(once)", () => {
  it("끝 프레임에서 멈추고 playing=false", () => {
    const p = { ...initialPlayback(), playing: true, loop: "once" as const };
    const n = advance(p, 2, 4); // 16스텝 — 끝을 지나친다
    expect(n.frame).toBe(3);
    expect(n.playing).toBe(false);
  });
  it("끝까지 가기 전에는 재생 유지", () => {
    const p = { ...initialPlayback(), playing: true, loop: "once" as const, frame: 1 };
    const n = advance(p, 1 / 8, 4);
    expect(n.frame).toBe(2);
    expect(n.playing).toBe(true);
  });
  it("이미 끝에 선 정지 상태는 그대로", () => {
    const p = { ...initialPlayback(), playing: false, loop: "once" as const, frame: 3 };
    expect(advance(p, 1, 4)).toBe(p);
  });
});

describe("advance — 왕복(pingpong)", () => {
  it("끝에서 방향을 바꾸고 끝 프레임을 두 번 밟지 않는다", () => {
    let p: Playback = { ...initialPlayback(), playing: true, loop: "pingpong" };
    const seq: number[] = [];
    for (let i = 0; i < 7; i++) {
      p = step(p, 4);
      seq.push(p.frame);
    }
    // 0→1→2→3(반사)→2→1→0(반사)→1 — 3·0 이 연속으로 나오면 안 된다
    expect(seq).toEqual([1, 2, 3, 2, 1, 0, 1]);
    expect(p.dir).toBe(1);
  });
  it("반사 직후 방향이 뒤집힌다", () => {
    const atEnd = { ...initialPlayback(), playing: true, loop: "pingpong" as const, frame: 3, dir: 1 as const };
    const n = step(atEnd, 4);
    expect(n.frame).toBe(2);
    expect(n.dir).toBe(-1);
  });
  it("dir 없이 시작해도 앞으로 간다(기본값)", () => {
    const p: Playback = { frame: 0, playing: true, fps: 8, loop: "pingpong", row: 0 };
    expect(step(p, 4).frame).toBe(1);
  });
  it("2프레임 왕복 — 0↔1", () => {
    let p: Playback = { ...initialPlayback(), playing: true, loop: "pingpong" };
    const seq: number[] = [];
    for (let i = 0; i < 5; i++) {
      p = step(p, 2);
      seq.push(p.frame);
    }
    expect(seq).toEqual([1, 0, 1, 0, 1]);
  });
  it("1프레임은 왕복할 곳이 없다", () => {
    const p = { ...initialPlayback(), playing: true, loop: "pingpong" as const };
    expect(advance(p, 1, 1).frame).toBe(0);
  });
  it("큰 dt 한 번에도 반사가 옳다 — 8스텝: 0→…→0(반사)→1→2", () => {
    const p = { ...initialPlayback(), playing: true, loop: "pingpong" as const };
    const n = advance(p, 1, 4);
    expect(n.frame).toBe(2);
    expect(n.dir).toBe(1);
  });
  it("왕복도 fps 를 따른다 — 4fps 는 1/8초에 반 스텝(제자리)", () => {
    const p = { ...initialPlayback(), playing: true, loop: "pingpong" as const, fps: 4 };
    expect(advance(p, 1 / 8, 4)).toBe(p);
  });
});

describe("setFrame·setFps·setLoop·setRow·toggle", () => {
  it("setFrame — 범위 밖은 잘라낸다", () => {
    const p = initialPlayback();
    expect(setFrame(p, -1, 4).frame).toBe(0);
    expect(setFrame(p, 99, 4).frame).toBe(3);
    expect(setFrame(p, 2, 4).frame).toBe(2);
  });
  it("setFrame — 끝 프레임으로 옮기면 왕복 방향이 뒤집힌다", () => {
    const p = initialPlayback();
    expect(setFrame(p, 3, 4).dir).toBe(-1);
    expect(setFrame({ ...p, frame: 3, dir: -1 }, 0, 4).dir).toBe(1);
  });
  it("setFrame — 같은 프레임이면 같은 객체", () => {
    const p = initialPlayback();
    expect(setFrame(p, 0, 4)).toBe(p);
  });
  it("setFps — 최소 1, 반올림, 숫자 아님은 무시", () => {
    const p = initialPlayback();
    expect(setFps(p, 0).fps).toBe(1);
    expect(setFps(p, -5).fps).toBe(1);
    expect(setFps(p, 12.4).fps).toBe(12);
    expect(setFps(p, Number.NaN)).toBe(p);
  });
  it("setLoop — 왕복 방향을 앞으로 되돌린다", () => {
    const p: Playback = { ...initialPlayback(), loop: "pingpong", dir: -1 };
    const n = setLoop(p, "loop");
    expect(n.loop).toBe("loop");
    expect(n.dir).toBe(1);
    expect(setLoop(p, "pingpong")).toBe(p);
  });
  it("setRow — 범위 밖 행 잘라내기 + 프레임 0", () => {
    const p: Playback = { ...initialPlayback(), frame: 3 };
    const n = setRow(p, 99, WALK);
    expect(n.row).toBe(3);
    expect(n.frame).toBe(0);
    expect(setRow(p, 2, null).row).toBe(0); // 단일 이미지는 행 0 뿐
  });
  it("setRow — 같은 행이면 프레임을 건드리지 않는다", () => {
    const p: Playback = { ...initialPlayback(), frame: 2, row: 1 };
    expect(setRow(p, 1, WALK)).toBe(p);
  });
  it("toggle — 재생/정지 전환", () => {
    const p = initialPlayback();
    expect(toggle(p).playing).toBe(true);
    expect(toggle({ ...p, playing: true }).playing).toBe(false);
  });
  it("toggle — '한 번'이 끝에 멈춰 있으면 0 부터 다시 재생", () => {
    const p: Playback = { ...initialPlayback(), playing: false, loop: "once", frame: 3 };
    const n = toggle(p, 4);
    expect(n.playing).toBe(true);
    expect(n.frame).toBe(0);
  });
  it("toggle — '한 번'이라도 끝이 아니면 제자리 재생", () => {
    const p: Playback = { ...initialPlayback(), playing: false, loop: "once", frame: 1 };
    const n = toggle(p, 4);
    expect(n.playing).toBe(true);
    expect(n.frame).toBe(1);
  });
});

describe("fitZoom — 정수배 우선", () => {
  it("남는 공간이 있으면 내림해 정수 배율", () => {
    expect(fitZoom(400, 400, 32, 32)).toBe(12); // 12.5 → 12
    expect(fitZoom(100, 100, 32, 32)).toBe(3); // 3.125 → 3
  });
  it("정수에 딱 맞으면 그대로", () => {
    expect(fitZoom(128, 128, 32, 32)).toBe(4);
  });
  it("내용물이 더 크면 축소 소수 배율", () => {
    expect(fitZoom(100, 100, 200, 200)).toBe(0.5);
  });
  it("두 축 중 작은 쪽에 맞춘다", () => {
    expect(fitZoom(640, 400, 128, 128)).toBe(3); // min(5, 3.125) → 3
  });
  it("크기 0 방어 — 1 배율", () => {
    expect(fitZoom(0, 100, 32, 32)).toBe(1);
    expect(fitZoom(100, 100, 0, 32)).toBe(1);
  });
});

describe("drawFrame — 가짜 context 로 그리기 분기", () => {
  it("imageSmoothingEnabled=false 를 항상 설정한다 (AC#4)", () => {
    const { ctx, rec } = fakeCtx();
    drawFrame(ctx, IMG, WALK, 0, 0, VIEW, 2, 200, 200);
    expect(rec[0]).toEqual({ op: "smoothing", args: [false] });
    expect(ops(rec, "smoothing")).toHaveLength(1);
  });
  it("drawImage 인자가 frameRect 와 일치 — 걷기 f2·r1, 배율 2, 캔버스 중앙", () => {
    const { ctx, rec } = fakeCtx();
    drawFrame(ctx, IMG, WALK, 2, 1, VIEW, 2, 200, 200);
    const calls = ops(rec, "drawImage");
    expect(calls).toHaveLength(1);
    // 소스 (64,32,32,32) → 화면 64×64, 중앙 (68,68)
    expect(calls[0].args).toEqual([IMG.source, 64, 32, 32, 32, 68, 68, 64, 64]);
  });
  it("null 규격 — 이미지 통째로, 9인자 drawImage", () => {
    const { ctx, rec } = fakeCtx();
    drawFrame(ctx, IMG, null, 0, 0, VIEW, 1, 128, 128);
    const calls = ops(rec, "drawImage");
    expect(calls).toHaveLength(1);
    expect(calls[0].args).toEqual([IMG.source, 0, 0, 128, 128, 0, 0, 128, 128]);
  });
  it("단색 배경 — fillRect 한 번", () => {
    const { ctx, rec } = fakeCtx();
    drawFrame(ctx, IMG, WALK, 0, 0, { ...VIEW, background: "solid" }, 2, 200, 200);
    const rects = ops(rec, "fillRect");
    expect(rects).toHaveLength(1);
    expect(rects[0].args).toEqual([0, 0, 200, 200]);
  });
  it("어두운 바닥 배경", () => {
    const { ctx, rec } = fakeCtx();
    drawFrame(ctx, IMG, WALK, 0, 0, { ...VIEW, background: "dark" }, 2, 200, 200);
    expect(ops(rec, "fillStyle")[0].args).toEqual(["#0f1115"]);
  });
  it("바둑판 배경 — 두 색이 번갈아 깔린다", () => {
    const { ctx, rec } = fakeCtx();
    drawFrame(ctx, IMG, WALK, 0, 0, { ...VIEW, background: "checker" }, 2, 32, 16);
    const fills = ops(rec, "fillStyle").map((r) => r.args[0]);
    expect(fills).toEqual(["#1c1f26", "#262b35"]); // 32×16 = 2칸 — 첫 칸 A, 다음 B
    expect(ops(rec, "fillRect").every((r) => r.args[2] === 16 && r.args[3] === 16)).toBe(true);
  });
  it("격자 — 간격(소스 px)×배율로 선을 긋고, null 이면 끈다", () => {
    const { ctx, rec } = fakeCtx();
    drawFrame(ctx, IMG, WALK, 0, 0, { ...VIEW, grid: 32 }, 2, 200, 200);
    expect(ops(rec, "beginPath")).toHaveLength(1);
    expect(ops(rec, "stroke")).toHaveLength(1);
    expect(ops(rec, "strokeStyle")[0].args).toEqual(["rgba(143, 163, 192, 0.35)"]);

    const off = fakeCtx();
    drawFrame(off.ctx, IMG, WALK, 0, 0, { ...VIEW, grid: null }, 2, 200, 200);
    expect(ops(off.rec, "beginPath")).toHaveLength(0);
  });
  it("오니언 스킨 — 이전(0.3)·다음(0.2)·현재 순서로 3장, 범위 밖은 생략", () => {
    const { ctx, rec } = fakeCtx();
    drawFrame(ctx, IMG, WALK, 1, 0, { ...VIEW, onion: true }, 2, 200, 200);
    const draws = ops(rec, "drawImage");
    expect(draws).toHaveLength(3);
    expect(ops(rec, "alpha").map((r) => r.args[0])).toEqual([0.3, 0.2]);
    // 이전 프레임(0,0) → 다음 프레임(2,0) → 현재(1,0)
    expect(draws[0].args[1]).toBe(0);
    expect(draws[1].args[1]).toBe(64);
    expect(draws[2].args[1]).toBe(32);

    const first = fakeCtx();
    drawFrame(first.ctx, IMG, WALK, 0, 0, { ...VIEW, onion: true }, 2, 200, 200);
    expect(ops(first.rec, "drawImage")).toHaveLength(2); // 이전 없음 — 다음·현재만

    const last = fakeCtx();
    drawFrame(last.ctx, IMG, WALK, 3, 0, { ...VIEW, onion: true }, 2, 200, 200);
    expect(ops(last.rec, "drawImage")).toHaveLength(2); // 다음 없음 — 이전·현재만
  });
  it("오니언 끔 — 현재 프레임 1장", () => {
    const { ctx, rec } = fakeCtx();
    drawFrame(ctx, IMG, WALK, 1, 0, VIEW, 2, 200, 200);
    expect(ops(rec, "drawImage")).toHaveLength(1);
    expect(ops(rec, "alpha")).toHaveLength(0);
  });
  it("단일 이미지에는 오니언·격자가 없다 — 프레임이 1뿐이므로", () => {
    const { ctx, rec } = fakeCtx();
    drawFrame(ctx, IMG, null, 0, 0, { ...VIEW, onion: true, grid: 32 }, 1, 128, 128);
    expect(ops(rec, "drawImage")).toHaveLength(1);
    expect(ops(rec, "alpha")).toHaveLength(0);
    expect(ops(rec, "beginPath")).toHaveLength(0);
  });
});

describe("시트 규격 — 코드에서 확인한 수치 고정", () => {
  it("걷기(T5): 4방향×4프레임, 셀 32 → 시트 128×128 (t5.rs:1043)", () => {
    const last = frameRect(WALK, 3, 3);
    expect(last).toEqual({ sx: 96, sy: 96, sw: 32, sh: 32 });
    expect(last && last.sx + last.sw).toBe(128);
    expect(last && last.sy + last.sh).toBe(128);
  });
  it("방향(T4): 4행×1열, 셀 32 → 시트 32×128 세로 4행 (t4.rs:610)", () => {
    const bottom = frameRect(DIRECTIONS, 0, 3);
    expect(bottom).toEqual({ sx: 0, sy: 96, sw: 32, sh: 32 });
    expect(bottom && bottom.sx + bottom.sw).toBe(32);
    expect(bottom && bottom.sy + bottom.sh).toBe(128);
  });
});
