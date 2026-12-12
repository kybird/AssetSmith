// 종류 패널화 순수 로직 시험 — VFX 시트 규격·타일 컷 사각형·반복 그리기·
// 격자 무늬·지우기 확인 문구 (카드 AC#2 — "순수 로직은 순수 함수로 두고
// vitest 로 증명"). DOM·invoke 는 만지지 않는다 — 그리기는 context 주입.
import { describe, expect, it } from "vitest";
import {
  clampCutIndex,
  drawTiled,
  gridOverlayStyle,
  kindLabel,
  REMOVE_CONFIRM_MESSAGE,
  seamVerdictHuman,
  t6ProgressHuman,
  tileCutRect,
  vfxSheetSpec,
} from "./kindsLogic";

/** playback.test.ts 와 같은 가짜 context — drawImage 호출을 기록한다. */
function fakeCtx() {
  const calls: unknown[][] = [];
  return {
    imageSmoothingEnabled: true,
    drawImage(...args: unknown[]) {
      calls.push(args);
    },
    calls,
  } as unknown as CanvasRenderingContext2D & { calls: unknown[][] };
}

describe("vfxSheetSpec — T8 시트는 한 행의 프레임들이다", () => {
  it("프레임 수·셀 크기로 한 행 규격을 만든다", () => {
    expect(vfxSheetSpec(8, 32)).toEqual({ rows: 1, cols: 8, cell: 32 });
    expect(vfxSheetSpec(1, 16)).toEqual({ rows: 1, cols: 1, cell: 16 });
  });

  it("프레임 수가 1 미만이거나 셀이 0 이하면 규격을 만들지 않는다", () => {
    expect(vfxSheetSpec(0, 32)).toBeNull();
    expect(vfxSheetSpec(-3, 32)).toBeNull();
    expect(vfxSheetSpec(8, 0)).toBeNull();
    expect(vfxSheetSpec(Number.NaN, 32)).toBeNull();
  });
});

describe("타일 컷 — 시트는 한 행(unity_meta SheetLayout, blob47 48컷)이다", () => {
  it("컷 번호로 시트 안의 사각형을 정한다 — 한 행이므로 y 는 0", () => {
    expect(tileCutRect(0, 32)).toEqual({ sx: 0, sy: 0, sw: 32, sh: 32 });
    expect(tileCutRect(3, 16)).toEqual({ sx: 48, sy: 0, sw: 16, sh: 16 });
  });

  it("컷 번호가 범위 밖이면 잘라낸다 — 음수는 0, 끝은 마지막 컷", () => {
    expect(clampCutIndex(-1, 48)).toBe(0);
    expect(clampCutIndex(99, 48)).toBe(47);
    expect(clampCutIndex(4, 48)).toBe(4);
    expect(clampCutIndex(Number.NaN, 48)).toBe(0);
    // 컷이 0개면 항상 0 — 그리지 않는다의 판정은 호출부 몫
    expect(clampCutIndex(3, 0)).toBe(0);
  });
});

describe("drawTiled — 반복(3×3) 미리보기 그리기 (카드 AC#2)", () => {
  it("9칸(3×3)을 그리고 픽셀 보정을 끈다", () => {
    const ctx = fakeCtx();
    const img = { width: 32, height: 32 } as CanvasImageSource;
    drawTiled(ctx, img, { sx: 0, sy: 0, sw: 32, sh: 32 }, 96, 3);
    expect(ctx.imageSmoothingEnabled).toBe(false);
    expect(ctx.calls).toHaveLength(9);
    // 첫 칸 — 소스 (0,0,32,32) → 화면 (0,0,96,96)
    expect(ctx.calls[0]).toEqual([img, 0, 0, 32, 32, 0, 0, 96, 96]);
    // 마지막 칸(오른 아래) — 화면 (192,192)
    expect(ctx.calls[8]).toEqual([img, 0, 0, 32, 32, 192, 192, 96, 96]);
  });

  it("소스 사각형을 그대로 반복한다 — 타일셋의 n번째 컷도 가능", () => {
    const ctx = fakeCtx();
    const img = { width: 2048, height: 32 } as CanvasImageSource;
    drawTiled(ctx, img, { sx: 96, sy: 0, sw: 32, sh: 32 }, 64, 3);
    expect(ctx.calls).toHaveLength(9);
    expect(ctx.calls[4]).toEqual([img, 96, 0, 32, 32, 64, 64, 64, 64]);
  });

  it("2×2 같은 다른 칸 수도 그린다", () => {
    const ctx = fakeCtx();
    drawTiled(ctx, {} as CanvasImageSource, { sx: 0, sy: 0, sw: 16, sh: 16 }, 48, 2);
    expect(ctx.calls).toHaveLength(4);
  });
});

describe("gridOverlayStyle — 아이콘 시트(2^n 격자) 위에 얹는 격자 무늬", () => {
  it("규격의 열·행 수로 백분율 칸 크기를 만든다", () => {
    expect(gridOverlayStyle({ rows: 1, cols: 4, cell: 32 })).toEqual({
      backgroundSize: "25% 100%",
    });
    expect(gridOverlayStyle({ rows: 2, cols: 8, cell: 16 })).toEqual({
      backgroundSize: "12.5% 50%",
    });
  });

  it("열·행이 0 이하인 규격은 무늬를 만들지 않는다(null)", () => {
    expect(gridOverlayStyle({ rows: 1, cols: 0, cell: 32 })).toBeNull();
    expect(gridOverlayStyle({ rows: 0, cols: 4, cell: 32 })).toBeNull();
  });
});

describe("종류 이름·지우기 확인 문구", () => {
  it("kindLabel — 트리·안내가 쓰는 사람 말 이름", () => {
    expect(kindLabel("icons")).toBe("아이콘");
    expect(kindLabel("tiles")).toBe("타일");
    expect(kindLabel("textures")).toBe("텍스처");
    expect(kindLabel("vfx")).toBe("VFX");
  });

  it("seamVerdictHuman — 이음새 판정을 사람 말로 (영문 상태는 [자세히]에만)", () => {
    expect(seamVerdictHuman("pass")).toBe("사용 가능");
    expect(seamVerdictHuman("mismatch")).toBe("불일치");
    expect(seamVerdictHuman("warn")).toBe("참고용");
    expect(seamVerdictHuman("")).toBe("참고용");
  });

  it("지우기 확인 문구 — 되돌릴 수 없음과 파일이 남는다는 반드시 들어간다 (보강 지시)", () => {
    expect(REMOVE_CONFIRM_MESSAGE).toContain("되돌릴 수 없다");
    expect(REMOVE_CONFIRM_MESSAGE).toContain("작업 폴더");
  });
});

describe("t6 진행글 — 뒤단 이벤트 값(tile·g8·seamless…)을 사람 말로 (용어 정리 카드 19:21)", () => {
  it("아는 조합은 하는 일을 말한다", () => {
    expect(t6ProgressHuman("tile", "generating")).toBe("타일 그리는 중…");
    expect(t6ProgressHuman("g8", "before")).toBe("이음새 검사 중…");
    expect(t6ProgressHuman("seamless", "offset-blend")).toBe("가장자리 이어 붙이는 중…");
    expect(t6ProgressHuman("snap", "preset")).toBe("크기 맞추는 중…");
    expect(t6ProgressHuman("blob", "derive")).toBe("파생 타일 만드는 중…");
  });

  it("모르는 조합은 내부 값을 노출하지 않고 뭉뚱그린다", () => {
    const out = t6ProgressHuman("quantum", "vfx");
    expect(out).toBe("진행 중…");
  });
});
