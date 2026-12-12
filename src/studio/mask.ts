// 마스크 순수 함수 — 화면↔이미지 좌표 변환·스트로크 래스터화·되돌리기(다시 그리기)·
// 넓이(%)·가장자리 블러·부위→마스크 (마스크 도구 카드 AC#2·AC#3).
//
// DOM 을 만지지 않는다(vitest node 환경에서 전부 단언한다) — 캔버스에 겹쳐 그리는
// 일은 MaskTool.tsx (컴포넌트)가 하고, 여기는 계산만 품는다.
//
// 좌표계 계약: 마스크는 **원본 이미지 픽셀 좌표**의 알파 배열(폭×높이, 값 0..1)이다 —
// 화면 배율·'맞춤'·1배 미만과 무관하다. 화면 좌표와의 변환은 뷰포트의 실제 배치
// (playback.framePlacement — 가운데 정렬·정수 반올림)를 받아 폭 비율로 되돌린다:
// 배율로 역산하면 dw=round(내용물×배율) 의 반올림 때문에 어긋난다(시험 참고).
//
// 실증 계약(docs/reference/research/2026-12-12-partial-regen-trial.md):
// - 가장자리는 가우시안 블러 σ8(원본 px)을 알파에 직접 구워 넣는다 — 뒤 단
//   FeatherMask 는 마스크 사각 테두리 기준이라 얼룩형 마스크에 안 맞는다(실증이 확인).
// - 흰색=다시 그릴 곳. 마스크 밖은 뒤 단이 원본 픽셀로 복원한다(실증: 차이 0) —
//   도구는 영역만 정확히 넘기면 된다. 실증 범위는 면적 5~7%.
// - 마스크는 대상보다 20~30% 작게 잡는 게 안전하다 — 여유 확장(grow 6px)은 뒤 단이 한다.

// --- 좌표 변환 ---------------------------------------------------------------

/** 화면(캔버스 논리 px) ↔ 이미지(원본 px) 변환에 쓰는 배치 — playback.framePlacement 결과. */
export type FramePlacementBox = { dx: number; dy: number; dw: number; dh: number };

/** 화면 한 점 → 이미지 픽셀 좌표(실수). 확대·축소와 무관하게 같은 이미지 점을 가리킨다.
 *  배율이 아니라 실제 폭 비율(contentW/dw)로 되돌려야 반올림 배치에서도 어긋나지 않는다. */
export function screenToImage(
  px: number,
  py: number,
  placement: FramePlacementBox,
  contentW: number,
  contentH: number,
): { x: number; y: number } {
  const dw = placement.dw > 0 ? placement.dw : 1;
  const dh = placement.dh > 0 ? placement.dh : 1;
  return {
    x: ((px - placement.dx) * contentW) / dw,
    y: ((py - placement.dy) * contentH) / dh,
  };
}

/** 이미지 픽셀 좌표 → 화면 좌표(실수). screenToImage 의 정확한 역변환. */
export function imageToScreen(
  ix: number,
  iy: number,
  placement: FramePlacementBox,
  contentW: number,
  contentH: number,
): { x: number; y: number } {
  const cw = contentW > 0 ? contentW : 1;
  const ch = contentH > 0 ? contentH : 1;
  return {
    x: placement.dx + (ix * placement.dw) / cw,
    y: placement.dy + (iy * placement.dh) / ch,
  };
}

// --- 마스크 표현 -------------------------------------------------------------

export type MaskPoint = { x: number; y: number };

/** 부위 도형 — 원본 이미지 좌표. rect 는 반열림 [x, x+w)×[y, y+h), poly 는 짝수 홀짝 규칙. */
export type MaskShape =
  | { kind: "rect"; x: number; y: number; w: number; h: number }
  | { kind: "poly"; points: MaskPoint[] };

/** 부위 — 리그 재료가 주는 이름 붙은 영역(머리·몸·상완…). 리그 편집기는 아직 없다 —
 *  인터페이스만 먼저 두고 '없을 때'는 목록 자체를 보이지 않게 한다. */
export type MaskPart = { id: string; name: string; shapes: MaskShape[] };

/** 스트로크 한 획 — 되돌리기의 단위. 마지막 획을 빼고 다시 그리는 게 되돌리기다. */
export type MaskStroke =
  | { kind: "brush"; radius: number; points: MaskPoint[] } // 칠하기 — 반지름 원을 잇는다
  | { kind: "erase"; radius: number; points: MaskPoint[] } // 지우개 — 같은 궤적을 0 으로
  | { kind: "rect"; x0: number; y0: number; x1: number; y1: number } // 드래그 사각형(모서리 두 점)
  | { kind: "parts"; shapes: MaskShape[] }; // 부위 선택 — 한 번에 한 묶음(되돌리기도 한 단위)

/** 스튜디오 상태에 올리는 결과 — 다음 카드('뒤 단 명령·인스펙터 섹션')가 쓴다.
 *  maskPng 는 원본 해상도 PNG data URL(흰색=다시 그릴 곳, 가장자리 블러 포함). */
export type MaskResult = { maskPng: string; areaPercent: number; width: number; height: number };

// --- 래스터화 ----------------------------------------------------------------

/** 스트로크 하나를 알파 배열에 바로 찍는다(제자리 갱신 — 그리는 동안의 점진 칠하기용).
 *  목록 전체를 그린 renderMask 결과와 같다는 것을 시험으로 묶어 둔다(되돌리기 불변식). */
export function applyStroke(
  alpha: Float32Array,
  width: number,
  height: number,
  stroke: MaskStroke,
): void {
  if (width <= 0 || height <= 0) return;
  switch (stroke.kind) {
    case "brush":
      stampPath(alpha, width, height, stroke.points, stroke.radius, 1);
      return;
    case "erase":
      stampPath(alpha, width, height, stroke.points, stroke.radius, 0);
      return;
    case "rect":
      stampRectArea(alpha, width, height, Math.min(stroke.x0, stroke.x1), Math.min(stroke.y0, stroke.y1), Math.max(stroke.x0, stroke.x1), Math.max(stroke.y0, stroke.y1), 1);
      return;
    case "parts":
      for (const shape of stroke.shapes) applyShape(alpha, width, height, shape, 1);
      return;
  }
}

/** 스트로크 목록 전체를 새 알파 배열에 그린다 — 되돌리기는 마지막 획을 빼고 이것을 다시 부른다. */
export function renderMask(width: number, height: number, strokes: MaskStroke[]): Float32Array {
  const alpha = new Float32Array(Math.max(0, width) * Math.max(0, height));
  if (width <= 0 || height <= 0) return alpha;
  for (const stroke of strokes) applyStroke(alpha, width, height, stroke);
  return alpha;
}

function applyShape(alpha: Float32Array, width: number, height: number, shape: MaskShape, value: 0 | 1): void {
  if (shape.kind === "rect") {
    stampRectArea(alpha, width, height, shape.x, shape.y, shape.x + shape.w, shape.y + shape.h, value);
  } else {
    fillPolygon(alpha, width, height, shape.points, value);
  }
}

/** 원(디스크)을 찍는다 — 픽셀 중심이 원 안(중심까지의 거리 ≤ 반지름)이면 값으로. */
function stampDisk(
  alpha: Float32Array,
  width: number,
  height: number,
  cx: number,
  cy: number,
  radius: number,
  value: 0 | 1,
): void {
  const r = Math.max(0, radius);
  const x0 = Math.max(0, Math.floor(cx - r));
  const x1 = Math.min(width - 1, Math.ceil(cx + r));
  const y0 = Math.max(0, Math.floor(cy - r));
  const y1 = Math.min(height - 1, Math.ceil(cy + r));
  const r2 = r * r;
  for (let py = y0; py <= y1; py++) {
    for (let px = x0; px <= x1; px++) {
      const dx = px + 0.5 - cx;
      const dy = py + 0.5 - cy;
      if (dx * dx + dy * dy <= r2) alpha[py * width + px] = value;
    }
  }
}

/** 궤적(점 목록)을 따라 원을 이어 찍는다 — 점 사이가 멀어도 선이 끊기지 않게
 *  반지름의 4할 간격으로 보간한다. 캔버스 밖 좌표는 stampDisk 가 잘라낸다. */
function stampPath(
  alpha: Float32Array,
  width: number,
  height: number,
  points: MaskPoint[],
  radius: number,
  value: 0 | 1,
): void {
  if (points.length === 0) return;
  stampDisk(alpha, width, height, points[0].x, points[0].y, radius, value);
  for (let i = 1; i < points.length; i++) {
    const a = points[i - 1];
    const b = points[i];
    const dist = Math.hypot(b.x - a.x, b.y - a.y);
    const steps = Math.max(1, Math.ceil(dist / Math.max(0.5, radius * 0.4)));
    for (let s = 1; s <= steps; s++) {
      const t = s / steps;
      stampDisk(alpha, width, height, a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t, radius, value);
    }
  }
}

/** 반열림 사각형 [x0,x1)×[y0,y1) — 픽셀 중심이 영역 안이면 값으로. 범위 밖은 잘라낸다. */
function stampRectArea(
  alpha: Float32Array,
  width: number,
  height: number,
  rx0: number,
  ry0: number,
  rx1: number,
  ry1: number,
  value: 0 | 1,
): void {
  const px0 = Math.max(0, Math.ceil(rx0 - 0.5));
  const px1 = Math.min(width - 1, Math.ceil(rx1 - 0.5) - 1);
  const py0 = Math.max(0, Math.ceil(ry0 - 0.5));
  const py1 = Math.min(height - 1, Math.ceil(ry1 - 0.5) - 1);
  for (let py = py0; py <= py1; py++) {
    for (let px = px0; px <= px1; px++) alpha[py * width + px] = value;
  }
}

/** 다각형 채우기 — 훑는선(스캔라인) 짝수 홀짝 규칙. 픽셀 중심(y+0.5)에서 변을 세어
 *  교차 x 두 개씩을 묶어 채운다. 세 점 미만은 아무것도 하지 않는다. */
function fillPolygon(
  alpha: Float32Array,
  width: number,
  height: number,
  points: MaskPoint[],
  value: 0 | 1,
): void {
  if (points.length < 3) return;
  let minY = Infinity;
  let maxY = -Infinity;
  for (const p of points) {
    if (p.y < minY) minY = p.y;
    if (p.y > maxY) maxY = p.y;
  }
  const py0 = Math.max(0, Math.floor(minY));
  const py1 = Math.min(height - 1, Math.ceil(maxY) - 1);
  for (let py = py0; py <= py1; py++) {
    const c = py + 0.5;
    const xs: number[] = [];
    for (let i = 0; i < points.length; i++) {
      const a = points[i];
      const b = points[(i + 1) % points.length];
      if ((a.y <= c && b.y > c) || (b.y <= c && a.y > c)) {
        xs.push(a.x + ((c - a.y) / (b.y - a.y)) * (b.x - a.x));
      }
    }
    xs.sort((p, q) => p - q);
    for (let i = 0; i + 1 < xs.length; i += 2) {
      const px0 = Math.max(0, Math.ceil(xs[i] - 0.5));
      const px1 = Math.min(width - 1, Math.ceil(xs[i + 1] - 0.5) - 1);
      for (let px = px0; px <= px1; px++) alpha[py * width + px] = value;
    }
  }
}

// --- 가장자리 블러 ------------------------------------------------------------

/** 가장자리 블러 — 분리 가능한 가우시안(가로 한 번·세로 한 번). 실증 σ8(원본 px) 계약.
 *  실증의 FeatherMask 와 달리 마스크 모양을 따라 부드럽게 퍼진다. 테두리 처리는
 *  가장자리 복제(클램프) — 밖이 0 이면 가장자리가 검게 달라붙는다. 순수 함수:
 *  입력 배열을 바꾸지 않고 새 배열을 돌려준다. */
export function featherMask(alpha: Float32Array, width: number, height: number, sigma: number): Float32Array {
  if (!(sigma > 0) || width <= 0 || height <= 0) return alpha.slice();
  const radius = Math.max(1, Math.ceil(sigma * 3));
  const kernel = new Float64Array(radius * 2 + 1);
  let sum = 0;
  for (let i = -radius; i <= radius; i++) {
    const v = Math.exp(-(i * i) / (2 * sigma * sigma));
    kernel[i + radius] = v;
    sum += v;
  }
  for (let i = 0; i < kernel.length; i++) kernel[i] /= sum;

  const tmp = new Float32Array(width * height);
  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width; x++) {
      let acc = 0;
      for (let i = -radius; i <= radius; i++) {
        const xx = Math.min(width - 1, Math.max(0, x + i));
        acc += alpha[y * width + xx] * kernel[i + radius];
      }
      tmp[y * width + x] = acc;
    }
  }
  const out = new Float32Array(width * height);
  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width; x++) {
      let acc = 0;
      for (let i = -radius; i <= radius; i++) {
        const yy = Math.min(height - 1, Math.max(0, y + i));
        acc += tmp[yy * width + x] * kernel[i + radius];
      }
      out[y * width + x] = acc;
    }
  }
  return out;
}

// --- 넓이·PNG ----------------------------------------------------------------

const AREA_THRESHOLD = 0.5;

/** 넓이(%) — 알파 0.5 이상 픽셀 비율. 페더는 대칭이므로 블러 전후의 0.5 경계는
 *  거의 같다 — 편집 중 실시간 표시와 닫을 때 결과가 어긋나지 않는다. */
export function maskAreaPercent(alpha: Float32Array): number {
  let n = 0;
  for (let i = 0; i < alpha.length; i++) if (alpha[i] >= AREA_THRESHOLD) n++;
  return (n / alpha.length) * 100;
}

/** 알파 → 회색조 RGBA. 흰색=다시 그릴 곳, 검정=원본 유지. 뒤 단이 ImageToMask
 *  (channel red)로 읽으니 RGB 세 채널에 같은 값을 심는다(실증 마스크와 같은 형태). */
export function maskToGrayRgba(alpha: Float32Array): Uint8ClampedArray<ArrayBuffer> {
  const out = new Uint8ClampedArray(alpha.length * 4);
  for (let i = 0; i < alpha.length; i++) {
    const v = Math.round(Math.min(1, Math.max(0, alpha[i])) * 255);
    out[i * 4] = v;
    out[i * 4 + 1] = v;
    out[i * 4 + 2] = v;
    out[i * 4 + 3] = 255;
  }
  return out;
}

/** 원본 해상도 PNG data URL. 브라우저(문서 객체)가 있을 때만 만들 수 있다 —
 *  시험 환경(node)에서는 null. 실패를 숨기지 않게 null 로 알린다. */
export function maskToPngDataUrl(alpha: Float32Array, width: number, height: number): string | null {
  if (typeof document === "undefined" || width <= 0 || height <= 0) return null;
  try {
    const canvas = document.createElement("canvas");
    canvas.width = width;
    canvas.height = height;
    const ctx = canvas.getContext("2d");
    if (!ctx) return null;
    ctx.putImageData(new ImageData(maskToGrayRgba(alpha), width, height), 0, 0);
    return canvas.toDataURL("image/png");
  } catch {
    return null;
  }
}

// --- 부위 선택 ----------------------------------------------------------------

/** 부위 → 도형 목록. 고른 id 순서를 지키고, 모르는 id 는 조용히 무시한다(없는 부위는
 *  마스크가 아니라 '선택하지 않았다'). */
export function maskFromParts(parts: MaskPart[], ids: string[]): MaskShape[] {
  const byId = new Map(parts.map((p) => [p.id, p]));
  const out: MaskShape[] = [];
  for (const id of ids) {
    const part = byId.get(id);
    if (part) out.push(...part.shapes);
  }
  return out;
}

/** 부위 목록 화면 표시 판정 — 부위 데이터가 없으면(없음·빈 목록) 목록·안내가
 *  모두 보이지 않아야 한다(카드 AC#3 '없을 때'). 있으면 그대로 돌려준다. */
export function visiblePartList(parts: MaskPart[] | null | undefined): MaskPart[] {
  return Array.isArray(parts) && parts.length > 0 ? parts : [];
}
