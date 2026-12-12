// mask 계약 테스트 — 화면↔이미지 좌표 변환(맞춤 정수배·소수 배율·1배 미만),
// 스트로크 래스터화(브러시·지우개·사각형·부위), 되돌리기(다시 그리기) 불변식,
// 가장자리 블러(σ 확산), 넓이(%), PNG 변환, 부위→마스크 (마스크 도구 카드 AC#2·AC#3).
// node 환경 — 컴포넌트는 mount 하지 않는다(문서 객체가 없어도 도는 순수 함수만).
import { describe, expect, it } from "vitest";
import {
  applyStroke,
  featherMask,
  imageToScreen,
  maskAreaPercent,
  maskFromParts,
  maskToGrayRgba,
  maskToPngDataUrl,
  renderMask,
  screenToImage,
  visiblePartList,
  type MaskPart,
  type MaskStroke,
} from "./mask";
import { drawFrame, fitZoom, framePlacement, type SheetImage, type ViewOptions } from "./playback";

/** 화면 한 변 200px, 내용물 32px, 4배 — drawFrame 이 그리는 위치와 같은 배치. */
const PLACEMENT_INT = { dx: 36, dy: 36, dw: 128, dh: 128 };
const CONTENT_INT = { w: 32, h: 32 };

describe("framePlacement (playback 추가 함수)", () => {
  it("맞춤 정수배 — 내용물을 캔버스 가운데에 반올림 좌표로 놓는다", () => {
    const p = framePlacementOf(200, 200, 32, 32, 4);
    expect(p).toEqual({ dx: 36, dy: 36, dw: 128, dh: 128 });
  });

  it("소수 배율·1배 미만·홀수 캔버스 — drawFrame 의 drawImage 좌표와 항상 같다", () => {
    const cases: [number, number, number, number, number][] = [
      [200, 160, 100, 80, 1.5], // 소수 배율
      [80, 80, 200, 200, 0.5], // 1배 미만 — 원점이 캔버스 밖
      [101, 103, 32, 32, 4], // 홀수 캔버스 — 반올림이 어긋나기 쉽다
    ];
    for (const [cw, ch, iw, ih, zoom] of cases) {
      const img: SheetImage = { source: "img" as unknown as CanvasImageSource, width: iw, height: ih };
      const rec = drawWithFakeCtx(img, null, zoom, cw, ch);
      const p = framePlacementOf(cw, ch, iw, ih, zoom);
      expect(rec.drawn[0]).toEqual([p.dx, p.dy, p.dw, p.dh]); // drawImage(src,sx,sy,sw,sh, dx,dy,dw,dh)
    }
  });
});

describe("screenToImage / imageToScreen — 좌표 변환 (AC#2)", () => {
  it("맞춤 정수배 — 화면 원점이 이미지 (0,0), 4px 당 1px", () => {
    expect(screenToImage(36, 36, PLACEMENT_INT, CONTENT_INT.w, CONTENT_INT.h)).toEqual({ x: 0, y: 0 });
    expect(screenToImage(100, 100, PLACEMENT_INT, CONTENT_INT.w, CONTENT_INT.h)).toEqual({ x: 16, y: 16 });
    const far = screenToImage(163.9, 36.1, PLACEMENT_INT, CONTENT_INT.w, CONTENT_INT.h);
    expect(far.x).toBeCloseTo(31.975, 9);
    expect(far.y).toBeCloseTo(0.025, 9);
    expect(imageToScreen(16, 16, PLACEMENT_INT, CONTENT_INT.w, CONTENT_INT.h)).toEqual({ x: 100, y: 100 });
  });

  it("소수 배율(1.5배) — 배율이 아닌 실제 폭 비율로 되돌려야 어긋나지 않는다", () => {
    // 200×160 캔버스, 내용물 100×80, 1.5배 → 배치 (25,20) 150×120
    const p = framePlacementOf(200, 160, 100, 80, 1.5);
    expect(screenToImage(100, 80, p, 100, 80)).toEqual({ x: 50, y: 40 });
    expect(imageToScreen(50, 40, p, 100, 80)).toEqual({ x: 100, y: 80 });
  });

  it("1배 미만(0.5배) — 이미지 원점이 화면 밖(음수)에 있어도 정확하다", () => {
    const p = framePlacementOf(80, 80, 200, 200, 0.5);
    expect(p).toEqual({ dx: -10, dy: -10, dw: 100, dh: 100 });
    expect(screenToImage(40, 40, p, 200, 200)).toEqual({ x: 100, y: 100 });
    expect(imageToScreen(0, 0, p, 200, 200)).toEqual({ x: -10, y: -10 });
  });

  it("반올림 배율(dw ≠ 내용물×배율) — 배율 1.23 은 12px 로 반올림되지만 좌표는 정확하다", () => {
    // 10px 내용물 × 1.23 = 12.3 → dw 12. 배율로 역산하면 4.878 로 어긋난다 —
    // 폭 비율(12/10)로 역산해야 5.0 이 나온다.
    const p = framePlacementOf(100, 100, 10, 10, 1.23);
    expect(p.dw).toBe(12);
    expect(imageToScreen(5, 5, p, 10, 10)).toEqual({ x: 50, y: 50 });
    expect(screenToImage(50, 50, p, 10, 10)).toEqual({ x: 5, y: 5 });
    expect(screenToImage(56, 50, p, 10, 10)).toEqual({ x: 10, y: 5 }); // 프레임 오른 끝 = 이미지 오른 끝
  });

  it("왕복 변환 — 어느 배율에서든 image→screen→image 는 원점으로 돌아온다", () => {
    const zooms = [0.37, 1, 2, 3.07, 8];
    for (const zoom of zooms) {
      const p = framePlacementOf(200, 160, 100, 80, zoom);
      const img = screenToImage(123.4, 77.7, p, 100, 80);
      const back = imageToScreen(img.x, img.y, p, 100, 80);
      expect(back.x).toBeCloseTo(123.4, 9);
      expect(back.y).toBeCloseTo(77.7, 9);
    }
  });

  it("'맞춤' 배율 계산(fitZoom)과 배치가 한 세트로 맞는다 — 뷰포트가 쓰는 값 그대로", () => {
    const zoom = fitZoom(200, 160, 100, 80);
    expect(zoom).toBe(2); // min(2, 2) → 정수배 우선
    expect(framePlacementOf(200, 160, 100, 80, zoom)).toEqual({ dx: 0, dy: 0, dw: 200, dh: 160 });
  });
});

describe("스트로크 래스터화 — 브러시·지우개·사각형 (AC#1)", () => {
  it("브러시 점 — 반지름 안은 1, 밖은 0 (픽셀 중심 판정)", () => {
    const m = renderMask(11, 11, [{ kind: "brush", radius: 2.5, points: [{ x: 5, y: 5 }] }]);
    expect(m[5 * 11 + 5]).toBe(1); // 중심 (5.5,5.5) — 거리 0.71
    expect(m[5 * 11 + 6]).toBe(1); // 픽셀 중심 (6.5,5.5) — 거리 1.80 ≤ 2.5
    expect(m[5 * 11 + 7]).toBe(0); // 중심 (7.5,5.5) — 거리 2.55 > 2.5 (바로 밖)
    expect(m[10 * 11 + 10]).toBe(0);
  });

  it("브러시 선 — 점 사이가 멀어도 이어진다(선 끊김 없음)", () => {
    const m = renderMask(12, 12, [{ kind: "brush", radius: 1.5, points: [{ x: 2, y: 6 }, { x: 9, y: 6 }] }]);
    expect(m[6 * 12 + 5]).toBe(1); // 중간 지점 — 보간으로 채워진다
    expect(m[6 * 12 + 2]).toBe(1);
    expect(m[6 * 12 + 9]).toBe(1);
  });

  it("지우개 — 칠한 곳을 다시 0 으로", () => {
    const m = renderMask(11, 11, [
      { kind: "brush", radius: 2.5, points: [{ x: 5, y: 5 }] },
      { kind: "erase", radius: 1, points: [{ x: 5, y: 5 }] },
    ]);
    expect(m[5 * 11 + 5]).toBe(0); // 지워졌다
    expect(m[5 * 11 + 6]).toBe(1); // 지우개 밖은 남는다 (브러시 거리 1.80 · 지우개 거리 1.80 > 1)
  });

  it("사각형 — 드래그 방향과 무관하게 같은 영역(반열림 [시작,끝))", () => {
    const a = renderMask(8, 8, [{ kind: "rect", x0: 2, y0: 2, x1: 5, y1: 4 }]);
    const b = renderMask(8, 8, [{ kind: "rect", x0: 5, y0: 4, x1: 2, y1: 2 }]); // 반대 방향 드래그
    expect(Array.from(a)).toEqual(Array.from(b));
    expect(a[2 * 8 + 2]).toBe(1);
    expect(a[3 * 8 + 4]).toBe(1);
    expect(a[3 * 8 + 5]).toBe(0); // 끝 좌표는 제외(반열림)
    expect(a[4 * 8 + 3]).toBe(0);
  });

  it("캔버스 밖 — 잘라내고 넘어가지 않는다(음수·초과 좌표 안전)", () => {
    const m = renderMask(6, 6, [{ kind: "brush", radius: 2.2, points: [{ x: -1, y: -1 }] }]);
    expect(m[0]).toBe(1); // 모서리에 걸친 원 — 중심 (0.5,0.5) 거리 2.12 ≤ 2.2
    const r = renderMask(6, 6, [{ kind: "rect", x0: -5, y0: -5, x1: 1.5, y1: 1.5 }]);
    expect(r[0]).toBe(1); // 중심 (0.5,0.5) ∈ [-5,1.5)
    expect(r[1 * 6 + 1]).toBe(0); // 중심 (1.5,1.5) — 반열림 끝 좌표는 제외
    expect(r[2 * 6 + 2]).toBe(0);
  });

  it("되돌리기 불변식 — 하나씩 찍은 것과 목록 전체를 다시 그린 것이 같다", () => {
    const strokes: MaskStroke[] = [
      { kind: "brush", radius: 2, points: [{ x: 3, y: 3 }] },
      { kind: "rect", x0: 6, y0: 2, x1: 9, y1: 5 },
      { kind: "erase", radius: 1.5, points: [{ x: 3, y: 3 }, { x: 4, y: 4 }] },
    ];
    const incremental = new Float32Array(12 * 12);
    for (const s of strokes) applyStroke(incremental, 12, 12, s);
    expect(Array.from(incremental)).toEqual(Array.from(renderMask(12, 12, strokes)));
    // 되돌리기 = 마지막 스트로크를 빼고 다시 그린 것 — 지우개가 지운 자리(3,3)가 되살아난다
    const undone = renderMask(12, 12, strokes.slice(0, 2));
    expect(undone[3 * 12 + 3]).toBe(1);
    expect(undone[3 * 12 + 4]).toBe(1); // 지우개 선의 보간 지점도 복원
  });
});

describe("부위 → 마스크 maskFromParts (AC#3)", () => {
  const parts: MaskPart[] = [
    { id: "head", name: "머리", shapes: [{ kind: "rect", x: 0, y: 0, w: 4, h: 4 }] },
    { id: "torso", name: "몸", shapes: [{ kind: "poly", points: [{ x: 1, y: 1 }, { x: 7, y: 1 }, { x: 1, y: 7 }] }] },
  ];

  it("고른 부위의 도형만 순서대로 돌려준다", () => {
    expect(maskFromParts(parts, ["head"])).toEqual([{ kind: "rect", x: 0, y: 0, w: 4, h: 4 }]);
    expect(maskFromParts(parts, ["torso", "head"])).toEqual([
      { kind: "poly", points: [{ x: 1, y: 1 }, { x: 7, y: 1 }, { x: 1, y: 7 }] },
      { kind: "rect", x: 0, y: 0, w: 4, h: 4 },
    ]);
  });

  it("없는 부위·빈 선택·빈 부위 목록 — 빈 도형(마스크 없음)", () => {
    expect(maskFromParts(parts, ["wing"])).toEqual([]);
    expect(maskFromParts(parts, [])).toEqual([]);
    expect(maskFromParts([], ["head"])).toEqual([]);
  });

  it("부위 스트로크를 래스터화하면 사각형 부위가 마스크가 된다", () => {
    const m = renderMask(10, 10, [{ kind: "parts", shapes: maskFromParts(parts, ["head"]) }]);
    expect(m[2 * 10 + 2]).toBe(1);
    expect(m[6 * 10 + 6]).toBe(0);
  });

  it("다각형(삼각형) — 픽셀 중심이 안쪽인 픽셀만", () => {
    const m = renderMask(10, 10, [{ kind: "parts", shapes: maskFromParts(parts, ["torso"]) }]);
    expect(m[2 * 10 + 2]).toBe(1); // 중심 (2.5,2.5) — 빗변 x+y=8 안쪽
    expect(m[5 * 10 + 5]).toBe(0); // 중심 (5.5,5.5) — 빗변 밖
    expect(m[0]).toBe(0);
  });

  it("부위 목록 화면 표시 — 부위 데이터가 없으면 아무것도 보이지 않는다(없을 때)", () => {
    expect(visiblePartList(null)).toEqual([]);
    expect(visiblePartList(undefined)).toEqual([]);
    expect(visiblePartList([])).toEqual([]);
    expect(visiblePartList(parts)).toEqual(parts); // 있으면 그대로 (목록이 보인다)
  });
});

describe("가장자리 블러 featherMask — 실증 σ8 대응", () => {
  /** x ≤ 9 가 1인 반평면 (21×5) — 오른쪽 가장자리 하나. */
  function halfPlane(): Float32Array {
    const m = new Float32Array(21 * 5);
    for (let y = 0; y < 5; y++) for (let x = 0; x <= 9; x++) m[y * 21 + x] = 1;
    return m;
  }

  it("σ=0 — 그대로 복사(입력을 바꾸지 않는다)", () => {
    const src = halfPlane();
    const out = featherMask(src, 21, 5, 0);
    expect(Array.from(out)).toEqual(Array.from(src));
    out[0] = 0.5;
    expect(src[0]).toBe(1); // 원본 무손상 — 순수 함수
  });

  it("가장자리가 시그마 폭으로 퍼진다 — 안쪽 1·밖 0·경계는 절반 둥근 낙차", () => {
    const out = featherMask(halfPlane(), 21, 5, 2);
    const row = 2;
    expect(out[row * 21 + 0]).toBe(1); // 가장자리에서 먼 안쪽 — 불변
    expect(out[row * 21 + 6]).toBeGreaterThan(out[row * 21 + 8]); // 가장자리에 가까울수록 낮다
    expect(out[row * 21 + 8]).toBeLessThan(1);
    expect(out[row * 21 + 9]).toBeGreaterThan(0.5); // 경계 안쪽 픽셀
    expect(out[row * 21 + 10]).toBeLessThan(0.5); // 경계 바깥 픽셀
    expect(out[row * 21 + 9] + out[row * 21 + 10]).toBeCloseTo(1, 6); // 대칭 낙차
    expect(out[row * 21 + 15]).toBeGreaterThan(0); // σ=2 · 커널 반경 3σ=6 — 6px 까지 퍼진다
    expect(out[row * 21 + 15]).toBeLessThan(0.01);
    expect(out[row * 21 + 16]).toBe(0); // 커널 반경 밖 — 0
  });

  it("낙차는 경계를 기준으로 대칭이고 안쪽에서 바깥쪽으로 내려간다", () => {
    // 픽셀 중심 샘플이므로 상수 Φ 값 대신 대칭성으로 검증한다:
    // 경계(9.5)에서 같은 거리 떨어진 두 픽셀의 합은 항상 1 (커널이 대칭이라는 뜻)
    const out = featherMask(halfPlane(), 21, 5, 2);
    const row = 2;
    for (let d = 0; d <= 5; d++) {
      expect(out[row * 21 + (9 - d)] + out[row * 21 + (10 + d)]).toBeCloseTo(1, 6);
    }
    // 0.5 기준 낙하가 단조 — 안쪽에서 바깥쪽으로 한 번만 내려간다
    for (let x = 6; x < 15; x++) {
      expect(out[row * 21 + x]).toBeGreaterThanOrEqual(out[row * 21 + x + 1]);
    }
    expect(out[row * 21 + 7]).toBeGreaterThan(0.5); // 경계에서 σ 거리(2px) 안쪽 — 아직 절반 위
    expect(out[row * 21 + 12]).toBeLessThan(0.5); // 같은 거리 바깥 — 절반 아래
  });

  it("세로 방향도 같다 — 분리 커널이므로 축마다 확산", () => {
    const src = new Float32Array(5 * 21);
    for (let y = 0; y <= 9; y++) for (let x = 0; x < 5; x++) src[y * 5 + x] = 1;
    const out = featherMask(src, 5, 21, 2);
    expect(out[0]).toBe(1);
    expect(out[9 * 5 + 2]).toBeGreaterThan(0.5);
    expect(out[10 * 5 + 2]).toBeLessThan(0.5);
    expect(out[14 * 5 + 2]).toBeGreaterThan(0);
  });
});

describe("넓이(%)와 PNG — 결과 적재 (AC#2)", () => {
  it("maskAreaPercent — 알파 0.5 이상 픽셀 비율", () => {
    const m = new Float32Array(10 * 10);
    m[0] = 1;
    m[11] = 0.5; // 경계값 포함
    m[22] = 0.49; // 미만 — 제외
    expect(maskAreaPercent(m)).toBeCloseTo(2, 9);
    expect(maskAreaPercent(new Float32Array(4))).toBe(0);
    const full = new Float32Array(4).fill(1);
    expect(maskAreaPercent(full)).toBe(100);
  });

  it("maskToGrayRgba — 흰색=다시 그릴 곳(불투명 회색조)", () => {
    const rgba = maskToGrayRgba(Float32Array.of(0, 1, 0.5, 0.25));
    expect(Array.from(rgba)).toEqual([
      0, 0, 0, 255, // 안 칠함 — 검정
      255, 255, 255, 255, // 다시 그릴 곳 — 흰색
      128, 128, 128, 255, // 중간(페더)
      64, 64, 64, 255,
    ]);
  });

  it("maskToPngDataUrl — 문서가 없는 시험 환경에서는 null(브라우저에서만 만든다)", () => {
    expect(maskToPngDataUrl(new Float32Array(4), 2, 2)).toBeNull();
  });
});

// --- drawFrame 배치 고정용 최소 가짜 context ---------------------------------

type Drawn = [number, number, number, number]; // dx, dy, dw, dh

function drawWithFakeCtx(
  image: SheetImage,
  spec: Parameters<typeof drawFrame>[2],
  zoom: number,
  canvasW: number,
  canvasH: number,
): { drawn: Drawn[] } {
  const drawn: Drawn[] = [];
  const ctx = {
    imageSmoothingEnabled: false,
    fillStyle: "",
    drawImage(...args: unknown[]) {
      const a = args as [CanvasImageSource, number, number, number, number, number, number, number, number];
      drawn.push([a[5], a[6], a[7], a[8]]);
    },
    fillRect() {},
    beginPath() {},
    moveTo() {},
    lineTo() {},
    stroke() {},
    save() {},
    restore() {},
  };
  const view: ViewOptions = { zoom, background: "solid", grid: null, onion: false };
  drawFrame(ctx as unknown as CanvasRenderingContext2D, image, spec, 0, 0, view, zoom, canvasW, canvasH);
  return { drawn };
}

function framePlacementOf(
  canvasW: number,
  canvasH: number,
  contentW: number,
  contentH: number,
  zoom: number,
): { dx: number; dy: number; dw: number; dh: number } {
  return framePlacement(canvasW, canvasH, contentW, contentH, zoom);
}
