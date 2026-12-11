// 변형 행렬 — src-tauri/src/curation.rs `transform_matrix`의 TS 미러.
// **이 공식이 프리뷰(canvas)의 단일 소스고, 굽기(Rust)가 같은 공식을 쓴다** —
// 양쪽의 골든 벡터 테스트(`transform_matrix_golden_vectors_match_ts_mirror`)가
// 같은 상수를 본다. 화면 좌표(y-down), 양의 rotate는 반시계(도).
//
// 카드 노트 ⑥: 행렬 정의 단일 소스를 굽기와 프리뷰가 공유한다 — 이 파일과
// curation.rs가 그 한 쌍이다. 여기서 공식을 바꾸면 Rust 테스트가 깨진다.

export type Transform = {
  rotate: number;
  scale: number;
  dx: number;
  dy: number;
  shx: number;
  shy: number;
  flipX: 0 | 1;
};

export const IDENTITY: Transform = {
  rotate: 0,
  scale: 1,
  dx: 0,
  dy: 0,
  shx: 0,
  shy: 0,
  flipX: 0,
};

export function isIdentityTransform(t: Transform): boolean {
  return (
    Math.abs(t.rotate) < 1e-6 &&
    Math.abs(t.scale - 1) < 1e-6 &&
    Math.abs(t.dx) < 1e-6 &&
    Math.abs(t.dy) < 1e-6 &&
    Math.abs(t.shx) < 1e-6 &&
    Math.abs(t.shy) < 1e-6 &&
    t.flipX === 0
  );
}

/** 전방 2x2 행렬 (M00, M01, M10, M11) = Rotate · Shear · Scale · FlipX.
 * Rust 미러와 ε=1e-9로 같은 수치(골든 벡터 공유). */
export function transformMatrix(t: Transform): [number, number, number, number] {
  const rr = (t.rotate * Math.PI) / 180;
  const c = Math.cos(rr);
  const sn = Math.sin(rr);
  const s = t.scale;
  const shx = t.shx;
  const shy = t.shy;
  let m00 = s * (c + sn * shy);
  const m01 = s * (c * shx + sn);
  let m10 = s * (-sn + c * shy);
  const m11 = s * (c - sn * shx);
  if (t.flipX !== 0) {
    // flipX는 가장 오른쪽에 diag(-1,1)을 곱한다 — 0열 부호 반전.
    m00 = -m00;
    m10 = -m10;
  }
  return [m00, m01, m10, m11];
}

/** canvas setTransform용 6원소 (a, b, c, d, e, f) — 셀 중심 기준 적용. */
export function cellCanvasTransform(
  t: Transform,
  cellW: number,
  cellH: number,
): [number, number, number, number, number, number] {
  const [m00, m01, m10, m11] = transformMatrix(t);
  const cx = cellW / 2 + t.dx;
  const cy = cellH / 2 + t.dy;
  // 중심 고정: T(중심) · M · T(-중심)
  const a = m00;
  const b = m10;
  const c = m01;
  const d = m11;
  const e = cx - (a * cx + c * cy);
  const f = cy - (b * cx + d * cy);
  return [a, b, c, d, e, f];
}

/** 골든 벡터 — curation.rs 테스트와 같은 상수(ε=1e-9). 공식 변경 시 양쪽이
 * 함께 깨진다: 프리뷰와 굽기가 갈리는 것을 한 테스트에서 잡는다. */
export const GOLDEN_VECTORS: { t: Transform; want: [number, number, number, number] }[] = [
  { t: IDENTITY, want: [1, 0, 0, 1] },
  { t: { ...IDENTITY, rotate: 90 }, want: [0, 1, -1, 0] },
  { t: { ...IDENTITY, scale: 2 }, want: [2, 0, 0, 2] },
  { t: { ...IDENTITY, scale: 2, shx: 0.5 }, want: [2, 1, 0, 2] },
  { t: { ...IDENTITY, scale: 2, flipX: 1 }, want: [-2, 0, 0, 2] },
];

export function goldenVectorsHold(): boolean {
  const eps = 1e-9;
  return GOLDEN_VECTORS.every(({ t, want }) => {
    const got = transformMatrix(t);
    return got.every((v, i) => Math.abs(v - want[i]) < eps);
  });
}
