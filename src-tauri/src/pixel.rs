// Pixel snap + palette lock (M2 pass 2) — "픽셀은 후처리에서 만든다" core.
//
// Ported from sprite-gen's pixel-unfake pipeline (Apache-2.0,
// sprite_gen/frames/extract.py) to the card's contract — the precision
// contract from the card notes is BINDING:
//
//   ① detect_pixel_pitch — color-transition edge histograms (4-channel |Δ|>96,
//      stride 2), scored per candidate pitch p∈[2,48] as (edges gathered on
//      grid lines ±1 / total) − (chance expectation |residue set|/p); the
//      chance term stops small divisors winning for free; best score under
//      0.2 falls back to 1 (no snap) — observable, never silent.
//   ② _best_phase — 64-phase scan, scored by MEASURED cell uniformity
//      (histogram phase is REJECTED by sprite-gen's own QA). Cell deviation
//      uses the exact integer identity  n·Σ|v−m| = 2·(s·C_lo − n·S_lo)
//      (C_lo/S_lo = count/sum of channel values ≤ ⌊mean⌋); floats appear only
//      in the final per-cell division.
//   ③ refine_edges_to_boundaries — uniform cut lines snap to the max
//      color/alpha boundary mass within ±pitch/3, sliver guard: neighboring
//      cuts never approach closer than 0.6×pitch (the 2px absolute minimum
//      allowed 0.15-cell sliver pairs and double-sampled bands — v8 down_jump
//      regressions), monotonicity violation reverts to the uniform grid.
//   ④ _kcentroid_downscale + _dominant_block_color — exact 2-means: seeds are
//      the luma(299/587/114) min/max pixels (first-win ties), EXACTLY 3
//      iterations, assignment tie d0<=d1→0, centroids = integer sum//count,
//      majority tie count0>=count1→0, detail_bias 3 conditions (darker
//      occupancy ≥0.40 && darker luma <70000 && luma gap >50000) keep eyes and
//      1px outlines alive instead of averaging them away.
//   ⑤ build_shared_palette / apply_palette — median-cut over the row's shared
//      colors (widest channel first-win), max 32 colours (the auto preset
//      contract) → kills inter-frame colour flicker; apply maps each pixel to
//      its nearest palette colour (squared int distance, first-win).
//   ⑥ binarize_alpha — α<128 → (0,0,0,0), 128≤α<255 → α=255.
//   ⑦ register_row_frames — locomotion legs move but the body must not: each
//      frame gets the integer (dx,dy)∈[−8,8]×[−3,3] maximising upper-body
//      (top 65%, int() truncation) alpha overlap with frame 0 (shift 0), on a
//      shared canvas, then the union bbox crop.
//
// Determinism contract (카드 노트 B): round() is HALF-TO-EVEN (python round —
// `round_half_even`); int() truncation vs // floor are named per call site;
// all ties are first-win explicit loops; distance sums accumulate in i64;
// insertion-order-dependent structures are sorted vectors. No float in the
// detection/mask layers; the scoring identity keeps cell math integer until
// one final division.
//
// Resampling rule (카드 노트 F): coverage (alpha) and colour are resampled
// SEPARATELY — premultiplied RGBA resampling (LANCZOS/BICUBIC) paints a light
// rim + key-tint ghost on low-coverage edges (sprite-gen re-found this three
// times, v2.19→2.21). The only resample in this module is the integer-multiple
// NEAREST upscale, which cannot mix pixels.

use serde::Serialize;

type Rgba = [u8; 4];
type Rgb = [u8; 3];

// --- determinism utils ---------------------------------------------------------

/// Python-compatible round: HALF-TO-EVEN (Rust `f64::round` is half-away —
/// the card's precision contract names this exact trap).
pub fn round_half_even(x: f64) -> f64 {
    x.round_ties_even()
}

fn py_round_via_helper(x: f64) -> i64 {
    round_half_even(x) as i64
}

/// Python `int(round(x))` — round half-to-even, then truncate (values are
/// non-negative at every call site; the mixing table: `//` floors, `int()`
/// truncates toward zero — identical for non-negatives, and every ported call
/// site is provably non-negative).
fn py_round(x: f64) -> i64 {
    py_round_via_helper(x)
}

// --- constants — every number carries its story --------------------------------

/// 색 전환 에지 판정: 4채널 |Δ| 합 > 96 (잔여 배경 사고와 같은 막대 — AA 램프도
/// 진짜 블록 경계 근처에서 등록되게 한다).
const EDGE_DELTA_BAR: i64 = 96;
/// pitch 탐색 상한 (48px 논리 픽셀까지 — 프리셋 16/32의 3배수 여유).
const PITCH_MAX: i64 = 48;
/// pitch 확신 문턱: 최고 점수가 0.2 미만이면 격자 없음 → 1 (스냅 안 함) 폴백.
const PITCH_CONFIDENCE: f64 = 0.2;
/// 축 단독 씨앗의 문턱 (0.2보다 낮다 — 합산 점수가 담보 역할). 소수 피치
/// 정밀화(detect_pixel_grid)가 M3에서 이어받을 계약 상수다.
#[allow(dead_code)]
const AXIS_SEED_CONFIDENCE: f64 = 0.1;
/// 불투명 판정: α ≥ 128 (이 모듈 전역 관례 — extract.py 15곳 같은 리터럴).
const OPAQUE_ALPHA: u8 = 128;
/// binarize 임계 (같은 128).
const BINARY_ALPHA: u8 = 128;
/// 슬리버 가드: 인접 절단선 최소 간격 = 0.6×pitch (절대 2px는 0.15셀 슬리버 쌍을
/// 허용해 두 행이 같은 밴드를 이중 샘플링했다 — v8 down_jump 회귀).
const SLIVER_GUARD_NUM: i64 = 60; // 0.6 × 100
/// 절단선 스냅 창: ±pitch/3.
const SNAP_WINDOW_DIV: i64 = 3;
/// 위상 스캔 단계: 축당 8 → 8×8 = 64 위상 (결정론 고정).
const PHASE_STEPS: i64 = 8;
/// detail_bias 3조건: 어두운 클러스터 점유 ≥ 0.40.
const DETAIL_BIAS_SHARE: i64 = 40; // percent
/// detail_bias: 어두운 클러스터 루마 < 70000 (299+587+114=1000 스케일).
const DETAIL_BIAS_DARK_LUMA: i64 = 70000;
/// detail_bias: 밝은−어두운 루마 차 > 50000.
const DETAIL_BIAS_GAP: i64 = 50000;
/// 루마 가중 (integer BT.601-ish: 299/587/114, 스케일 1000).
const LUMA_R: i64 = 299;
const LUMA_G: i64 = 587;
const LUMA_B: i64 = 114;
/// 공유 팔레트 상한 — 자동 팔레트 규격 최대 32색 (AC#2).
pub const PALETTE_MAX: usize = 32;
/// register_row_frames 슬랙: dx ∈ [−8, 8], dy ∈ [−3, 3] (보행 흔들림 관측 진폭).
const REGISTER_SLACK_X: i64 = 8;
const REGISTER_SLACK_Y: i64 = 3;
/// 상체 한계: 프레임 상단 65% (int 절단) — 다리는 원래 움직인다.
const REGISTER_UPPER_RATIO: i64 = 65; // percent
/// 경계 질량 판정: 불투명 경계(α 128 기준 불일치) 또는 인접 불투명 쌍의 색 |Δ|합 > 48.
const BOUNDARY_MASS_BAR: i64 = 48;
/// k-centroid 반복 횟수 — 정확히 3회 (참조 계약: 더 돌려도 수렴이 아니라 발산).
const KCENTROID_ITERATIONS: i64 = 3;
/// 프레임 자체 피치가 합의 피치의 1.1배 밖이면 오검출 (같은 스트립 프레임 간
/// 편차는 실측 0.4~2%, 눈반쪽 회귀도 4% — 10% 이탈은 오검출). 프레임 합의는
/// 걷기시트 행 파이프라인(M3)이 이어받는다.
#[allow(dead_code)]
pub const PITCH_FAMILY_RATIO_NUM: i64 = 110; // 1.1 × 100

// --- ① pitch detection ----------------------------------------------------------

/// 색 전환 에지 히스토그램: col_edges[x] (세로 경계), row_edges[y] (가로 경계).
/// 바깥 루프 stride 2 (참조와 동일 — 속도만, 결과 동일).
fn edge_histograms(rgba: &[u8], w: usize, h: usize) -> (Vec<i64>, Vec<i64>) {
    let mut col_edges = vec![0i64; w];
    let mut row_edges = vec![0i64; h];
    let px = |x: usize, y: usize| -> Rgba {
        let i = (y * w + x) * 4;
        [rgba[i], rgba[i + 1], rgba[i + 2], rgba[i + 3]]
    };
    let mut y = 0usize;
    while y < h {
        for x in 1..w {
            let a = px(x, y);
            let b = px(x - 1, y);
            let d = (a[0] as i64 - b[0] as i64).abs()
                + (a[1] as i64 - b[1] as i64).abs()
                + (a[2] as i64 - b[2] as i64).abs()
                + (a[3] as i64 - b[3] as i64).abs();
            if d > EDGE_DELTA_BAR {
                col_edges[x] += 1;
            }
        }
        y += 2;
    }
    let mut x = 0usize;
    while x < w {
        for yy in 1..h {
            let a = px(x, yy);
            let b = px(x, yy - 1);
            let d = (a[0] as i64 - b[0] as i64).abs()
                + (a[1] as i64 - b[1] as i64).abs()
                + (a[2] as i64 - b[2] as i64).abs()
                + (a[3] as i64 - b[3] as i64).abs();
            if d > EDGE_DELTA_BAR {
                row_edges[yy] += 1;
            }
        }
        x += 2;
    }
    (col_edges, row_edges)
}

/// 한 축의 정수 피치 p 점수 = (그리드선 ±w 에 모인 엣지 비율) − 우연 기대치
/// (그 창이 덮는 잉여류 수 / p — 잉여류는 집합으로 세어 중복 합산 금지).
/// 창 폭 w=1 은 모든 p 에 동일 (참 피치 ≥8 의 우연 기대치가 부풀어 약수가 이기던
/// 회귀 — k=8,10,12,14 에서 정확히 k/2 를 반환하던 원인 — 의 방지책).
fn axis_int_score(edges: &[i64], p: i64, win: i64) -> f64 {
    let total: i64 = edges.iter().sum();
    let total = if total == 0 { 1 } else { total };
    let mut best = 0.0f64;
    for phase in 0..p {
        // residues as a set (dedup — the window must not double-count)
        let mut residues: Vec<i64> = Vec::new();
        for offset in -win..=win {
            let r = (phase + offset).rem_euclid(p);
            if !residues.contains(&r) {
                residues.push(r);
            }
        }
        let hit: i64 = residues.iter().map(|&r| edges[r as usize..].iter().step_by(p as usize).sum::<i64>()).sum();
        let score = hit as f64 / total as f64 - residues.len() as f64 / p as f64;
        if score > best {
            best = score;
        }
    }
    best
}

/// ① 진짜 픽셀 블록 pitch (정수). 확신 없으면 1 — 스냅하지 않는다는 뜻이며
/// 관측 가능한 값이다 (무음 폴밑 금지).
pub fn detect_pixel_pitch(rgba: &[u8], w: usize, h: usize, max_pitch: i64) -> i64 {
    let (col_edges, row_edges) = edge_histograms(rgba, w, h);
    let mut best_pitch = 1i64;
    let mut best_score = PITCH_CONFIDENCE;
    for p in 2..=max_pitch.min(PITCH_MAX) {
        let score = axis_int_score(&col_edges, p, 1) + axis_int_score(&row_edges, p, 1);
        // strict > — first-win (낮은 p 유지)
        if score > best_score {
            best_pitch = p;
            best_score = score;
        }
    }
    best_pitch
}

// --- grid scoring core (② 셀 균일도 실측) ----------------------------------------

/// 행별 불투명 픽셀 색인 — (행별 x 오름차순, 대응 RGB 목록). 위상이 바뀌어도
/// 이 색인은 불변이라 한 번만 만들어 64-위상 스캔 전체가 공유한다.
struct GridRows {
    row_pos: Vec<Vec<usize>>,
    row_rgb: Vec<Vec<Rgb>>,
}

fn grid_rows(rgba: &[u8], w: usize, h: usize) -> GridRows {
    let mut row_pos = Vec::with_capacity(h);
    let mut row_rgb = Vec::with_capacity(h);
    for y in 0..h {
        let mut pos = Vec::new();
        let mut colors = Vec::new();
        for x in 0..w {
            let i = (y * w + x) * 4;
            if rgba[i + 3] >= OPAQUE_ALPHA {
                pos.push(x);
                colors.push([rgba[i], rgba[i + 1], rgba[i + 2]]);
            }
        }
        row_pos.push(pos);
        row_rgb.push(colors);
    }
    GridRows { row_pos, row_rgb }
}

/// 행마다 x 절단선이 압축 색인의 어느 인덱스에 떨어지는지 (bisect, lo 캐리).
fn grid_row_splits(row_pos: &[Vec<usize>], xs: &[usize], w: usize) -> Vec<Vec<usize>> {
    let cuts: Vec<usize> = xs.iter().map(|&e| e.min(w)).collect();
    row_pos
        .iter()
        .map(|pos| {
            let mut lo = 0usize;
            cuts.iter()
                .map(|&cut| {
                    lo += pos[lo..].iter().take_while(|&&x| x < cut).count();
                    lo
                })
                .collect()
        })
        .collect()
}

/// 격자 가설의 셀 내부 색 편차 (낮을수록 진짜 격자). 정수 항등식
/// n·Σ|v−m| = 2·(s·C_lo − n·S_lo) — float은 셀당 나눗셈 한 번과 누적만.
fn grid_score_edges(
    rows: &GridRows,
    w: usize,
    h: usize,
    xs: &[usize],
    ys: &[usize],
    splits: Option<&[Vec<usize>]>,
) -> f64 {
    let splits_owned;
    let splits = match splits {
        Some(s) => s,
        None => {
            splits_owned = grid_row_splits(&rows.row_pos, xs, w);
            &splits_owned
        }
    };
    let mut total_dev = 0f64;
    let mut total_n = 0usize;
    let ncol = xs.len().saturating_sub(1);
    for yi in 0..ys.len().saturating_sub(1) {
        let band = ys[yi]..ys[yi + 1].min(h);
        for xi in 0..ncol {
            // cell pixels: for each row in band, the slice of its opaque
            // colors between the x cuts
            let mut cell: Vec<u8> = Vec::new();
            for y in band.clone() {
                let idx = &splits[y];
                let lo = idx[xi];
                let hi = idx[xi + 1];
                for c in &rows.row_rgb[y][lo..hi] {
                    cell.extend_from_slice(c);
                }
            }
            let n_usize = cell.len() / 3;
            if n_usize < 2 {
                continue;
            }
            let n = n_usize as i64;
            let mut t = 0i64;
            for k in 0..3 {
                let vals: Vec<i64> = cell[k..].iter().step_by(3).map(|&v| v as i64).collect();
                let s: i64 = vals.iter().sum();
                let floor_mean = s / n; // floor (python //) — mean is non-negative
                let mut c_lo = 0i64;
                let mut s_lo = 0i64;
                for &v in &vals {
                    if v <= floor_mean {
                        c_lo += 1;
                        s_lo += v;
                    }
                }
                t += s * c_lo - n * s_lo;
            }
            total_dev += 2.0 * t as f64 / n as f64;
            total_n += n_usize;
        }
    }
    if total_n == 0 {
        1e9
    } else {
        total_dev / total_n as f64
    }
}

/// 소수 피치·위상을 정수 픽셀 경계로 확정 (extract.py `_grid_edges`).
/// 1) body 가 pitch 의 정수배에 가까우면(잔차 ≤ 1/4 셀) 등분 — 측정 미세오차 흡수.
/// 2) 아니면 lead + i·pitch 직접 배치, 남는 자투리는 마지막 셀이 흡수.
/// round 는 전부 half-to-even (계약). 누적 덧셈 없음 — 부동소수 오차 비누적.
fn grid_edges(length: usize, pitch: f64, offset: f64) -> Vec<usize> {
    let length_i = length as i64;
    if pitch <= 1.0 {
        return vec![0, length];
    }
    let raw_lead = offset.rem_euclid(pitch);
    let lead = if raw_lead < pitch * 0.25 || raw_lead > pitch * 0.75 {
        0i64
    } else {
        py_round(raw_lead)
    };
    let body = length_i - lead;
    if body <= 0 {
        return vec![0, length];
    }
    let ratio = body as f64 / pitch;
    let cells = std::cmp::max(1, py_round(ratio));
    let integral = (ratio - cells as f64).abs() <= 0.25;
    let mut edges: Vec<i64> = if lead == 0 {
        vec![0]
    } else {
        vec![0, lead]
    };
    for i in 1..cells {
        let e = if integral {
            lead + py_round(body as f64 * i as f64 / cells as f64)
        } else {
            lead + py_round(i as f64 * pitch)
        };
        let last = *edges.last().unwrap();
        if last < e && e < length_i {
            edges.push(e);
        }
    }
    if *edges.last().unwrap() != length_i {
        edges.push(length_i);
    }
    edges.into_iter().map(|e| e as usize).collect()
}

/// ② 주어진 (정수) 피치에서 셀 균일도가 최선인 위상 — 축당 8단계 × 8단계 =
/// 64 위상 (결정론), (xs, ys) 정수 경계로 메모이즈 (다른 위상이 같은 경계로
/// 자주 붕괴한다). 동점은 strict < 로 첫 위상 승 (참조 동일).
pub fn best_phase(rgba: &[u8], w: usize, h: usize, pitch: (i64, i64)) -> (f64, f64) {
    let rows = grid_rows(rgba, w, h);
    let px = pitch.0 as f64;
    let py = pitch.1 as f64;
    let mut best = (0.0f64, 0.0f64);
    let mut best_score: Option<f64> = None;
    let mut cache: std::collections::HashMap<(Vec<usize>, Vec<usize>), f64> =
        std::collections::HashMap::new();
    let mut split_cache: std::collections::HashMap<Vec<usize>, Vec<Vec<usize>>> =
        std::collections::HashMap::new();
    for i in 0..PHASE_STEPS {
        for j in 0..PHASE_STEPS {
            let phase = (px * i as f64 / PHASE_STEPS as f64, py * j as f64 / PHASE_STEPS as f64);
            let xs = grid_edges(w, px, phase.0);
            let ys = grid_edges(h, py, phase.1);
            let key = (xs.clone(), ys.clone());
            let score = match cache.get(&key) {
                Some(s) => *s,
                None => {
                    let splits = match split_cache.get(&xs) {
                        Some(s) => s.clone(),
                        None => {
                            let s = grid_row_splits(&rows.row_pos, &xs, w);
                            split_cache.insert(xs.clone(), s.clone());
                            s
                        }
                    };
                    let s = grid_score_edges(&rows, w, h, &xs, &ys, Some(&splits));
                    cache.insert(key.clone(), s);
                    s
                }
            };
            if best_score.is_none() || score < best_score.unwrap() {
                best_score = Some(score);
                best = phase;
            }
        }
    }
    best
}

// --- ③ boundary mass snap ---------------------------------------------------------

/// 축별 색/알파 경계 질량 프로파일 — 절단선 스냅의 증거. 불투명 경계 전환
/// (α 128 기준) 또는 인접 불투명 쌍의 색 |Δ|합 > 48.
fn boundary_mass(rgba: &[u8], w: usize, h: usize) -> (Vec<i64>, Vec<i64>) {
    let opaque = |i: usize| rgba[i + 3] >= OPAQUE_ALPHA;
    let mut col = vec![0i64; w.max(1)];
    let mut row = vec![0i64; h.max(1)];
    for y in 0..h {
        for x in 0..w.saturating_sub(1) {
            let ia = (y * w + x) * 4;
            let ib = ia + 4;
            let (a, b) = (opaque(ia), opaque(ib));
            let hit = a != b
                || (a
                    && (rgba[ia] as i64 - rgba[ib] as i64).abs()
                        + (rgba[ia + 1] as i64 - rgba[ib + 1] as i64).abs()
                        + (rgba[ia + 2] as i64 - rgba[ib + 2] as i64).abs()
                        > BOUNDARY_MASS_BAR);
            if hit {
                col[x + 1] += 1;
            }
        }
    }
    for y in 0..h.saturating_sub(1) {
        for x in 0..w {
            let ia = (y * w + x) * 4;
            let ib = ia + w * 4;
            let (a, b) = (opaque(ia), opaque(ib));
            let hit = a != b
                || (a
                    && (rgba[ia] as i64 - rgba[ib] as i64).abs()
                        + (rgba[ia + 1] as i64 - rgba[ib + 1] as i64).abs()
                        + (rgba[ia + 2] as i64 - rgba[ib + 2] as i64).abs()
                        > BOUNDARY_MASS_BAR);
            if hit {
                row[y + 1] += 1;
            }
        }
    }
    (col, row)
}

/// ③ 등간격 절단선을 실제 블록 경계로 스냅: 각 내부 절단선을 ±pitch/3 창 안의
/// 경계 질량 최대 위치로 (질량 0이면 등간격 유지). 슬리버 가드 — 이웃과
/// 0.6×pitch 미만으로는 절대 붙지 않는다. 단조 위반 시 등간격 전체로 복귀
/// (방어적 단정 — 스냅 순서상 발생 불가 경로).
pub fn refine_edges_to_boundaries(
    rgba: &[u8],
    w: usize,
    h: usize,
    x_edges: Vec<usize>,
    y_edges: Vec<usize>,
    pitch_x: f64,
    pitch_y: f64,
) -> (Vec<usize>, Vec<usize>) {
    let (col_mass, row_mass) = boundary_mass(rgba, w, h);
    fn snap(
        edges: Vec<usize>,
        mass: &[i64],
        pitch_axis: f64,
        limit: usize,
    ) -> Vec<usize> {
        if edges.len() < 3 {
            return edges;
        }
        let mut out = edges.clone();
        let window = std::cmp::max(1, py_round(pitch_axis / SNAP_WINDOW_DIV as f64));
        let min_gap = std::cmp::max(2, py_round(pitch_axis * SLIVER_GUARD_NUM as f64 / 100.0));
        for i in 1..out.len() - 1 {
            let e = out[i] as i64;
            let lo = std::cmp::max(out[i - 1] as i64 + min_gap, e - window);
            let hi = std::cmp::min(
                out[i + 1] as i64 - min_gap,
                std::cmp::min(e + window, limit as i64 - 1),
            );
            if hi < lo {
                continue;
            }
            // first-win max: 동점은 가장 작은 pos 유지 (참조 max(range)와 동일)
            let mut best_pos = lo;
            let mut best_mass = if (lo as usize) < mass.len() { mass[lo as usize] } else { 0 };
            for pos in lo + 1..=hi {
                let m = if (pos as usize) < mass.len() { mass[pos as usize] } else { 0 };
                if m > best_mass {
                    best_mass = m;
                    best_pos = pos;
                }
            }
            if best_mass > 0 {
                out[i] = best_pos as usize;
            }
        }
        for i in 1..out.len() {
            if out[i] <= out[i - 1] {
                return edges; // 위반 시 등간격 유지 (관측 불필요 — 발생 불가 경로)
            }
        }
        out
    }
    (
        snap(x_edges, &col_mass, pitch_x, w),
        snap(y_edges, &row_mass, pitch_y, h),
    )
}

// --- ④ 2-means snap ---------------------------------------------------------------

/// 블록 지배색 — 정수 2-means (Astropulse kCentroid 방식): 루마(299/587/114)
/// min/max 픽셀 시드(first-win), 반복 정확히 3회, 할당 tie d0<=d1→0,
/// 중심 = 정수합//개수, 다수결 tie count0>=count1→0. detail_bias: 명도차가 크고
/// 어두운 쪽이 40% 이상 점유하면 어두운 클러스터 선택 — 눈·1px 라인 생존.
fn dominant_block_color(opaque: &[Rgba], detail_bias: bool) -> Rgb {
    if opaque.len() == 1 {
        return [opaque[0][0], opaque[0][1], opaque[0][2]];
    }
    let luma3 = |rgb: &[u8; 3]| rgb[0] as i64 * LUMA_R + rgb[1] as i64 * LUMA_G + rgb[2] as i64 * LUMA_B;
    // first-win min/max (동일 루마 tie는 먼저 온 픽셀)
    let mut lo = &opaque[0];
    let mut hi = &opaque[0];
    for p in opaque {
        if luma3(&[p[0], p[1], p[2]]) < luma3(&[lo[0], lo[1], lo[2]]) {
            lo = p;
        }
        if luma3(&[p[0], p[1], p[2]]) > luma3(&[hi[0], hi[1], hi[2]]) {
            hi = p;
        }
    }
    let mut centroids: [Rgb; 2] = [[lo[0], lo[1], lo[2]], [hi[0], hi[1], hi[2]]];
    let mut assign = vec![0i64; opaque.len()];
    for _ in 0..KCENTROID_ITERATIONS {
        let c0 = centroids[0];
        let c1 = centroids[1];
        for (i, p) in opaque.iter().enumerate() {
            let (pr, pg, pb) = (p[0] as i64, p[1] as i64, p[2] as i64);
            let d0 = {
                let dr = pr - c0[0] as i64;
                let dg = pg - c0[1] as i64;
                let db = pb - c0[2] as i64;
                dr * dr + dg * dg + db * db
            };
            let d1 = {
                let dr = pr - c1[0] as i64;
                let dg = pg - c1[1] as i64;
                let db = pb - c1[2] as i64;
                dr * dr + dg * dg + db * db
            };
            assign[i] = if d0 <= d1 { 0 } else { 1 }; // tie → 0 (계약)
        }
        for cluster in 0..2usize {
            let mut s = [0i64; 3];
            let mut cnt = 0i64;
            for (i, p) in opaque.iter().enumerate() {
                if assign[i] == cluster as i64 {
                    s[0] += p[0] as i64;
                    s[1] += p[1] as i64;
                    s[2] += p[2] as i64;
                    cnt += 1;
                }
            }
            if cnt > 0 {
                centroids[cluster] = [
                    (s[0] / cnt) as u8,
                    (s[1] / cnt) as u8,
                    (s[2] / cnt) as u8,
                ];
            }
        }
    }
    let count0 = assign.iter().filter(|&&a| a == 0).count();
    let count1 = assign.len() - count0;
    let mut dominant = if count0 >= count1 { 0usize } else { 1usize }; // tie → 0 (계약)
    if detail_bias {
        // 눈/아웃라인 같은 어두운 소수 디테일 보존: 두 클러스터 명도차가 크고
        // 어두운 쪽 점유가 40% 이상이면 다수결 대신 어두운 클러스터.
        let darker = if luma3(&centroids[0]) <= luma3(&centroids[1]) { 0usize } else { 1usize };
        let darker_count = assign.iter().filter(|&&a| a == darker as i64).count();
        let share = darker_count * 100 / opaque.len();
        if darker != dominant
            && share >= DETAIL_BIAS_SHARE as usize
            && luma3(&centroids[darker]) < DETAIL_BIAS_DARK_LUMA
            && luma3(&centroids[1 - darker]) - luma3(&centroids[darker]) > DETAIL_BIAS_GAP
        {
            dominant = darker;
        }
    }
    let members: Vec<&Rgba> = opaque
        .iter()
        .enumerate()
        .filter(|(i, _)| assign[*i] == dominant as i64)
        .map(|(_, p)| p)
        .collect();
    let mut out = [0u8; 3];
    for c in 0..3 {
        out[c] = (members.iter().map(|p| p[c] as i64).sum::<i64>() / members.len() as i64) as u8;
    }
    out
}

/// 명시 절단선으로 블록 샘플링 — 지배색 + α 255 (블록의 절반 초과가 불투명일 때만;
/// 그렇지 않으면 투명 유지). 거리/합산 전부 정수.
pub fn snap_by_edges(
    rgba: &[u8],
    w: usize,
    x_edges: &[usize],
    y_edges: &[usize],
    detail_bias: bool,
) -> (Vec<u8>, usize, usize) {
    let ow = x_edges.len().saturating_sub(1);
    let oh = y_edges.len().saturating_sub(1);
    let mut out = vec![0u8; ow * oh * 4];
    let opaque_of = |x: usize, y: usize| -> Option<Rgba> {
        let i = (y * w + x) * 4;
        let p: Rgba = rgba[i..i + 4].try_into().unwrap();
        (p[3] >= OPAQUE_ALPHA).then_some(p)
    };
    for oy in 0..oh {
        for ox in 0..ow {
            let mut block: Vec<Rgba> = Vec::new();
            for y in y_edges[oy]..y_edges[oy + 1] {
                for x in x_edges[ox]..x_edges[ox + 1] {
                    if let Some(p) = opaque_of(x, y) {
                        block.push(p);
                    }
                }
            }
            if block.len() * 2 < (y_edges[oy + 1] - y_edges[oy]) * (x_edges[ox + 1] - x_edges[ox]) {
                continue; // 불투명 절반 이하 → 투명 유지
            }
            let color = dominant_block_color(&block, detail_bias);
            let o = (oy * ow + ox) * 4;
            out[o] = color[0];
            out[o + 1] = color[1];
            out[o + 2] = color[2];
            out[o + 3] = 255;
        }
    }
    (out, ow, oh)
}

/// kCentroid 스타일 축소 — 각 출력 픽셀이 소스 블록의 지배 2-means 클러스터
/// 중심을 취한다 (어두운 아웃라인이 LANCZOS 평균이나 NEAREST 임의 샘플링으로
/// 뭉개지지 않는다). 블록 경계는 정수 산식 ox·src//target (부동소수 없음).
pub fn kcentroid_downscale(
    rgba: &[u8],
    w: usize,
    h: usize,
    target_w: usize,
    target_h: usize,
    detail_bias: bool,
) -> (Vec<u8>, usize, usize) {
    let mut out = vec![0u8; target_w * target_h * 4];
    for oy in 0..target_h {
        let y0 = oy * h / target_h;
        let y1 = std::cmp::max(y0 + 1, (oy + 1) * h / target_h);
        for ox in 0..target_w {
            let x0 = ox * w / target_w;
            let x1 = std::cmp::max(x0 + 1, (ox + 1) * w / target_w);
            let mut block: Vec<Rgba> = Vec::new();
            for y in y0..y1 {
                for x in x0..x1 {
                    let i = (y * w + x) * 4;
                    block.push([rgba[i], rgba[i + 1], rgba[i + 2], rgba[i + 3]]);
                }
            }
            let opaque: Vec<Rgba> = block
                .iter()
                .filter(|p| p[3] >= OPAQUE_ALPHA)
                .cloned()
                .collect();
            let o = (oy * target_w + ox) * 4;
            if opaque.len() * 2 < block.len() {
                continue; // 투명 유지 (이미 0)
            }
            if opaque.len() == 1 {
                out[o..o + 4].copy_from_slice(&opaque[0]);
                continue;
            }
            let color = dominant_block_color(&opaque, detail_bias);
            let alpha_value = opaque.iter().map(|p| p[3] as i64).sum::<i64>() / opaque.len() as i64;
            out[o] = color[0];
            out[o + 1] = color[1];
            out[o + 2] = color[2];
            out[o + 3] = alpha_value as u8;
        }
    }
    (out, target_w, target_h)
}

// --- ⑥ binarize -------------------------------------------------------------------

/// α<128 → (0,0,0,0); 128≤α<255 → α=255. 픽셀 언페이크 경로의 이진 관례.
pub fn binarize_alpha(rgba: &[u8]) -> Vec<u8> {
    let mut out = rgba.to_vec();
    for i in 0..out.len() / 4 {
        let a = out[i * 4 + 3];
        if a < BINARY_ALPHA {
            out[i * 4] = 0;
            out[i * 4 + 1] = 0;
            out[i * 4 + 2] = 0;
            out[i * 4 + 3] = 0;
        } else if a != 255 {
            out[i * 4 + 3] = 255;
        }
    }
    out
}

// --- ⑤ shared palette (median-cut, 행 공유) ----------------------------------------

/// 행 전체(프레임들)의 불투명 색을 모아 median-cut 팔레트. 행이 팔레트를
/// 공유하면 프레임 간 색 플리커가 사라진다. 최대 `size`색 — 자동 규격 32.
pub fn build_shared_palette(frames: &[Vec<u8>], size: usize) -> Vec<Rgb> {
    let mut colors: Vec<Rgb> = Vec::new();
    for rgba in frames {
        for i in 0..rgba.len() / 4 {
            if rgba[i * 4 + 3] >= OPAQUE_ALPHA {
                colors.push([rgba[i * 4], rgba[i * 4 + 1], rgba[i * 4 + 2]]);
            }
        }
    }
    if colors.is_empty() {
        return Vec::new();
    }
    fn box_widest(box_colors: &[Rgb]) -> (i64, usize) {
        let mut best_range = -1i64;
        let mut best_channel = 0usize;
        for channel in 0..3 {
            let lo = box_colors.iter().map(|c| c[channel]).min().unwrap();
            let hi = box_colors.iter().map(|c| c[channel]).max().unwrap();
            let range = hi as i64 - lo as i64;
            // strict > — first-win (낮은 채널 유지)
            if range > best_range {
                best_range = range;
                best_channel = channel;
            }
        }
        (best_range, best_channel)
    }
    let mut boxes: Vec<Vec<Rgb>> = vec![colors];
    while boxes.len() < size {
        // first-win max spread
        let mut best: Option<(i64, usize, usize)> = None;
        for (index, box_colors) in boxes.iter().enumerate() {
            if box_colors.len() < 2 {
                continue;
            }
            let (spread, channel) = box_widest(box_colors);
            if spread > 0 && best.map(|(bs, _, _)| spread > bs).unwrap_or(true) {
                best = Some((spread, channel, index));
            }
        }
        let (_, channel, index) = match best {
            Some(b) => b,
            None => break,
        };
        let mut box_colors = boxes.remove(index);
        // sort by the chosen channel — 삽입 순서 의존 제거: 결정론 정렬 키는
        // (채널값, r, g, b) 전체 비교로 동률도 결정론화
        box_colors.sort_by(|a, b| {
            a[channel]
                .cmp(&b[channel])
                .then(a[0].cmp(&b[0]))
                .then(a[1].cmp(&b[1]))
                .then(a[2].cmp(&b[2]))
        });
        let mid = box_colors.len() / 2;
        let right = box_colors.split_off(mid);
        boxes.push(box_colors);
        boxes.push(right);
    }
    boxes
        .iter()
        .filter(|b| !b.is_empty())
        .map(|b| {
            let mut out = [0u8; 3];
            for c in 0..3 {
                out[c] = (b.iter().map(|p| p[c] as i64).sum::<i64>() / b.len() as i64) as u8;
            }
            out
        })
        .collect()
}

/// 팔레트 재매핑: α<128 → 투명, 불투명은 최근접 팔레트색(제곱거리 int, first-win
/// 동점은 팔레트 앞쪽) — 디더링 없음(AC#3: 결정적 최근접 1:1 매핑이 전부).
pub fn apply_palette(rgba: &[u8], palette: &[Rgb]) -> (Vec<u8>, usize) {
    let mut out = rgba.to_vec();
    let mut remapped = 0usize;
    if palette.is_empty() {
        return (out, 0);
    }
    let mut cache: std::collections::HashMap<Rgb, Rgb> = std::collections::HashMap::new();
    for i in 0..out.len() / 4 {
        let a = out[i * 4 + 3];
        if a < OPAQUE_ALPHA {
            out[i * 4] = 0;
            out[i * 4 + 1] = 0;
            out[i * 4 + 2] = 0;
            out[i * 4 + 3] = 0;
            continue;
        }
        let key: Rgb = out[i * 4..i * 4 + 3].try_into().unwrap();
        let color = match cache.get(&key) {
            Some(c) => *c,
            None => {
                // first-win min: 동점은 팔레트 앞쪽 (계약: 결정적 최근접)
                let mut best = palette[0];
                let mut best_d = dist2(&key, palette[0]);
                for &c in &palette[1..] {
                    let d = dist2(&key, c);
                    if d < best_d {
                        best_d = d;
                        best = c;
                    }
                }
                cache.insert(key, best);
                best
            }
        };
        if color != key {
            remapped += 1;
        }
        out[i * 4] = color[0];
        out[i * 4 + 1] = color[1];
        out[i * 4 + 2] = color[2];
        out[i * 4 + 3] = 255;
    }
    (out, remapped)
}

fn dist2(a: &[u8; 3], b: Rgb) -> i64 {
    let dr = a[0] as i64 - b[0] as i64;
    let dg = a[1] as i64 - b[1] as i64;
    let db = a[2] as i64 - b[2] as i64;
    dr * dr + dg * dg + db * db
}

// --- ⑦ row frame registration -------------------------------------------------------

/// 프레임 간 정합: 안정 부위(상체 65% — int 절단)의 알파 겹침을 최대화하는
/// 정수 시프트(dx∈[−8,8], dy∈[−3,3])를 프레임마다 찾아 공통 캔버스에 앉히고
/// union bbox 로 크롭. frame 0 은 시프트 0 (기준). strict > — 동점은
/// (dy 오름, dx 오름) 첫 조합 유지 = 최소 이동.
/// (걷기시트 행 파이프라인(M3)과 본 카드 테스트가 사용 — 단일 프레임 스냅
/// 경로는 미사용.)
#[allow(dead_code)]
pub fn register_row_frames(frames: Vec<(usize, usize, Vec<u8>)>) -> Vec<(usize, usize, Vec<u8>)> {
    if frames.is_empty() {
        return frames;
    }
    // any-alpha bbox crop
    let mut cropped: Vec<(usize, usize, Vec<u8>)> = Vec::new();
    for (w, h, rgba) in frames {
        let (bw, bh, bx, by) = bbox_any(&rgba, w, h);
        if bw == 0 || bh == 0 {
            cropped.push((w, h, rgba));
            continue;
        }
        cropped.push((bw, bh, crop(&rgba, w, bx, by, bw, bh)));
    }
    let canvas_w = cropped.iter().map(|(w, _, _)| *w).max().unwrap() + REGISTER_SLACK_X as usize * 2;
    let canvas_h = cropped.iter().map(|(_, h, _)| *h).max().unwrap() + REGISTER_SLACK_Y as usize * 2;

    let base_pos = |fw: usize, fh: usize| -> (i64, i64) {
        (
            (canvas_w - fw) as i64 / 2,
            canvas_h as i64 - REGISTER_SLACK_Y as i64 - fh as i64,
        )
    };

    let (ref_w, ref_h, ref_rgba) = &cropped[0];
    let (ref_x, ref_y) = base_pos(*ref_w, *ref_h);
    // 상체 한계: int 절단 (계약 — int()와 floor 혼용표: 양수라 동일, 주석 명시)
    let upper_limit = ref_y + (*ref_h as i64 * REGISTER_UPPER_RATIO / 100);
    let mut ref_mask: std::collections::HashSet<(i64, i64)> = std::collections::HashSet::new();
    for y in 0..*ref_h {
        if ref_y + y as i64 >= upper_limit {
            break;
        }
        for x in 0..*ref_w {
            let i = (y * ref_w + x) * 4;
            if ref_rgba[i + 3] >= OPAQUE_ALPHA {
                ref_mask.insert((ref_x + x as i64, ref_y + y as i64));
            }
        }
    }

    let mut registered: Vec<(usize, usize, Vec<u8>)> = Vec::new();
    for (index, (fw, fh, rgba)) in cropped.iter().enumerate() {
        let (base_x, base_y) = base_pos(*fw, *fh);
        let mut best_dx = 0i64;
        let mut best_dy = 0i64;
        if index > 0 && !ref_mask.is_empty() {
            let mut points: Vec<(i64, i64)> = Vec::new();
            for y in 0..*fh {
                for x in 0..*fw {
                    let i = (y * fw + x) * 4;
                    if rgba[i + 3] >= OPAQUE_ALPHA && (base_y + y as i64) < upper_limit {
                        points.push((base_x + x as i64, base_y + y as i64));
                    }
                }
            }
            let mut best_score: i64 = -1;
            for dy in -REGISTER_SLACK_Y..=REGISTER_SLACK_Y {
                for dx in -REGISTER_SLACK_X..=REGISTER_SLACK_X {
                    let score = points
                        .iter()
                        .filter(|&&(px, py)| ref_mask.contains(&(px + dx, py + dy)))
                        .count() as i64;
                    // strict > — first-win: dy 오름 → dx 오름 순서라 동점은
                    // 최소 |dx|,|dy| 조합이 남는다 (계약: 최소 dy·dx 우선)
                    if score > best_score {
                        best_score = score;
                        best_dx = dx;
                        best_dy = dy;
                    }
                }
            }
        }
        let paste_x = (base_x + best_dx).clamp(0, (canvas_w - fw) as i64) as usize;
        let paste_y = (base_y + best_dy).clamp(0, (canvas_h - fh) as i64) as usize;
        let mut canvas = vec![0u8; canvas_w * canvas_h * 4];
        blit(&mut canvas, canvas_w, canvas_h, paste_x, paste_y, rgba, *fw, *fh);
        registered.push((canvas_w, canvas_h, canvas));
    }
    // union bbox crop — 슬랙 여백이 셀보다 커져 배치 시 발이 잘리는 것 방지
    let mut union = vec![0u8; canvas_w * canvas_h * 4];
    for (w, _h, rgba) in &registered {
        alpha_over(&mut union, rgba);
    }
    let (bw, bh, bx, by) = bbox_any(&union, canvas_w, canvas_h);
    if bw == 0 || bh == 0 {
        return registered;
    }
    registered
        .into_iter()
        .map(|(_w, _h, rgba)| (bw, bh, crop(&rgba, canvas_w, bx, by, bw, bh)))
        .collect()
}

fn bbox_any(rgba: &[u8], w: usize, h: usize) -> (usize, usize, usize, usize) {
    let mut min_x = w;
    let mut min_y = h;
    let mut max_x = 0usize;
    let mut max_y = 0usize;
    let mut any = false;
    for y in 0..h {
        for x in 0..w {
            let i = (y * w + x) * 4;
            if rgba[i] != 0 || rgba[i + 1] != 0 || rgba[i + 2] != 0 || rgba[i + 3] != 0 {
                any = true;
                min_x = min_x.min(x);
                min_y = min_y.min(y);
                max_x = max_x.max(x);
                max_y = max_y.max(y);
            }
        }
    }
    if !any {
        (0, 0, 0, 0)
    } else {
        (max_x - min_x + 1, max_y - min_y + 1, min_x, min_y)
    }
}

fn crop(rgba: &[u8], w: usize, x0: usize, y0: usize, cw: usize, ch: usize) -> Vec<u8> {
    let mut out = vec![0u8; cw * ch * 4];
    for y in 0..ch {
        for x in 0..cw {
            let src = ((y0 + y) * w + (x0 + x)) * 4;
            let dst = (y * cw + x) * 4;
            out[dst..dst + 4].copy_from_slice(&rgba[src..src + 4]);
        }
    }
    out
}

fn blit(dst: &mut [u8], dw: usize, dh: usize, x0: usize, y0: usize, src: &[u8], sw: usize, sh: usize) {
    for y in 0..sh {
        if y0 + y >= dh {
            break;
        }
        for x in 0..sw {
            if x0 + x >= dw {
                break;
            }
            let di = ((y0 + y) * dw + (x0 + x)) * 4;
            let si = (y * sw + x) * 4;
            dst[di..di + 4].copy_from_slice(&src[si..si + 4]);
        }
    }
}

/// straight alpha over (dst 위에 src 합성 — union 증거용)
fn alpha_over(dst: &mut [u8], src: &[u8]) {
    for i in 0..dst.len() / 4 {
        let sa = src[i * 4 + 3] as i64;
        if sa == 0 {
            continue;
        }
        let da = dst[i * 4 + 3] as i64;
        let out_a = sa + da * (255 - sa) / 255;
        for c in 0..3 {
            let sc = src[i * 4 + c] as i64;
            let dc = dst[i * 4 + c] as i64;
            let v = if out_a == 0 {
                0
            } else {
                (sc * sa + dc * da * (255 - sa) / 255) / out_a
            };
            dst[i * 4 + c] = v.clamp(0, 255) as u8;
        }
        dst[i * 4 + 3] = out_a.clamp(0, 255) as u8;
    }
}

// --- pipeline entry -----------------------------------------------------------------

#[derive(Debug, Clone, Serialize)]
pub struct PixelSnapStats {
    /// 감지된 논리 픽셀 pitch (1 = 격자 확신 없음 — 스냅 안 함).
    pub pitch: i64,
    pub phase_x: f64,
    pub phase_y: f64,
    pub snapped_width: usize,
    pub snapped_height: usize,
    /// 프리셋 초과분 kcentroid 축소 여부.
    pub conformed: bool,
    pub palette_size: usize,
    pub palette_remapped_px: usize,
    /// 컷 수 (x절단-1)×(y절단-1).
    pub cells: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct PixelSnapReport {
    pub png_base64: String,
    pub stats: PixelSnapStats,
}

/// 통합 노출: HD 알파 PNG → 스냅된 픽셀 프레임(논리 크기). Review·게이트가
/// 소비할 형태. 파이프라인 순서(노트 B ⑧): 격자검출 → 균일도 위상 → 질량 스냅
/// → 2-means 스냅 → 행 공유 팔레트(단일 프레임이라 자기 자신과 공유) → binarize.
/// `preset`(16/32)을 주고 스냅 결과가 초과하면 kcentroid(detail_bias)로 규격 축소.
pub fn pixel_snap_report(
    png_bytes: &[u8],
    max_pitch: i64,
    detail_bias: bool,
    preset: Option<u32>,
) -> Result<PixelSnapReport, String> {
    use base64::Engine;
    let img = image::load_from_memory(png_bytes).map_err(|e| format!("decode failed: {e}"))?;
    let rgba = img.to_rgba8().into_raw();
    let w = img.width() as usize;
    let h = img.height() as usize;

    // ① 프레임별 격자 검출 (정수 pitch — 확신 없으면 1)
    let pitch = detect_pixel_pitch(&rgba, w, h, max_pitch);
    let mut stats = PixelSnapStats {
        pitch,
        phase_x: 0.0,
        phase_y: 0.0,
        snapped_width: w,
        snapped_height: h,
        conformed: false,
        palette_size: 0,
        palette_remapped_px: 0,
        cells: 0,
    };

    let mut frame: Vec<u8>;
    if pitch >= 2 {
        // ② 균일도 위상 (셀 균일도 실측 — 히스토그램 위상은 기각됨)
        let (phase_x, phase_y) = best_phase(&rgba, w, h, (pitch, pitch));
        stats.phase_x = phase_x;
        stats.phase_y = phase_y;
        let mut x_edges = grid_edges(w, pitch as f64, phase_x);
        let mut y_edges = grid_edges(h, pitch as f64, phase_y);
        // ③ 질량 스냅 (슬리버 가드 0.6×pitch)
        let (rx, ry) = refine_edges_to_boundaries(
            &rgba, w, h, x_edges.clone(), y_edges.clone(), pitch as f64, pitch as f64,
        );
        x_edges = rx;
        y_edges = ry;
        stats.cells = (x_edges.len().saturating_sub(1)) * (y_edges.len().saturating_sub(1));
        // ④ 2-means 스냅 (detail_bias — 눈·1px 라인 생존)
        let (snapped, sw, sh) = snap_by_edges(&rgba, w, &x_edges, &y_edges, detail_bias);
        stats.snapped_width = sw;
        stats.snapped_height = sh;
        frame = snapped;
    } else {
        frame = rgba.clone();
    }

    // 프리셋 규격: 스냅 결과가 논리 크기를 넘으면 kcentroid(detail_bias) 축소
    if let Some(preset) = preset {
        let preset = preset as usize;
        if stats.snapped_width > preset || stats.snapped_height > preset {
            let (cw, ch) = (stats.snapped_width, stats.snapped_height);
            let scale = f64::min(preset as f64 / cw as f64, preset as f64 / ch as f64);
            let tw = std::cmp::max(1, py_round(cw as f64 * scale)) as usize;
            let th = std::cmp::max(1, py_round(ch as f64 * scale)) as usize;
            let (down, dw, dh) = kcentroid_downscale(&frame, cw, ch, tw, th, detail_bias);
            frame = down;
            stats.snapped_width = dw;
            stats.snapped_height = dh;
            stats.conformed = true;
        }
        // 셀 내용 bbox 크롭 (프리셋 안착)
        let (bw, bh, bx, by) = bbox_any(&frame, stats.snapped_width, stats.snapped_height);
        if bw > 0 && (bw != stats.snapped_width || bh != stats.snapped_height) {
            frame = crop(&frame, stats.snapped_width, bx, by, bw, bh);
            stats.snapped_width = bw;
            stats.snapped_height = bh;
        }
    }

    // ⑤ 행 공유 팔레트 (단일 프레임 — 자기 자신과 공유; 자동 규격 최대 32색)
    let palette = build_shared_palette(&[frame.clone()], PALETTE_MAX);
    stats.palette_size = palette.len();
    let (mut frame, remapped) = apply_palette(&frame, &palette);
    stats.palette_remapped_px = remapped;

    // ⑥ binarize (α<128 투명, 나머지 255)
    frame = binarize_alpha(&frame);

    let img = image::RgbaImage::from_raw(
        stats.snapped_width as u32,
        stats.snapped_height as u32,
        frame,
    )
    .ok_or("buffer size mismatch")?;
    let mut cursor = std::io::Cursor::new(Vec::new());
    img.write_to(&mut cursor, image::ImageFormat::Png)
        .map_err(|e| format!("encode failed: {e}"))?;
    Ok(PixelSnapReport {
        png_base64: base64::engine::general_purpose::STANDARD.encode(cursor.into_inner()),
        stats,
    })
}

// --- tests -----------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn solid(w: usize, h: usize, rgba: [u8; 4]) -> Vec<u8> {
        let mut data = vec![0u8; w * h * 4];
        for i in 0..w * h {
            data[i * 4..i * 4 + 4].copy_from_slice(&rgba);
        }
        data
    }

    fn put(data: &mut [u8], w: usize, x: usize, y: usize, rgba: [u8; 4]) {
        data[(y * w + x) * 4..(y * w + x) * 4 + 4].copy_from_slice(&rgba);
    }

    fn get(data: &[u8], w: usize, x: usize, y: usize) -> [u8; 4] {
        data[(y * w + x) * 4..(y * w + x) * 4 + 4].try_into().unwrap()
    }

    fn encode_for_test(data: &[u8], w: usize, h: usize) -> Vec<u8> {
        let img = image::RgbaImage::from_raw(w as u32, h as u32, data.to_vec()).unwrap();
        let mut out = std::io::Cursor::new(Vec::new());
        img.write_to(&mut out, image::ImageFormat::Png).unwrap();
        out.into_inner()
    }

    /// 80×80, 8px 블록 격자 (체커보드 블랙/화이트), 알파 255.
    fn pitch_fixture(pitch: usize) -> (Vec<u8>, usize, usize) {
        let (w, h) = (pitch * 10, pitch * 10);
        let mut data = vec![0u8; w * h * 4];
        for y in 0..h {
            for x in 0..w {
                let dark = ((x / pitch) + (y / pitch)) % 2 == 0;
                let v = if dark { 20u8 } else { 230u8 };
                put(&mut data, w, x, y, [v, v, v, 255]);
            }
        }
        (data, w, h)
    }

    #[test]
    fn round_half_even_matches_python() {
        // python round: banker's — half to even
        assert_eq!(round_half_even(0.5), 0.0);
        assert_eq!(round_half_even(1.5), 2.0);
        assert_eq!(round_half_even(2.5), 2.0);
        assert_eq!(round_half_even(3.5), 4.0);
        assert_eq!(round_half_even(-0.5), 0.0); // -0.0 == 0.0
        assert_eq!(round_half_even(16.5), 16.0);
        assert_eq!(py_round(2.5), 2);
        assert_eq!(py_round(15.5), 16);
    }

    #[test]
    fn detect_pitch_finds_true_grid_and_falls_back_on_noise() {
        // 8px 격자 → pitch 8
        let (data, w, h) = pitch_fixture(8);
        assert_eq!(detect_pixel_pitch(&data, w, h, 48), 8);
        // 16px 격자 → 8이 아니라 16 (히스토그램 런 방식이 2를 내놓던 사고의 재발 방지)
        let (data, w, h) = pitch_fixture(16);
        assert_eq!(detect_pixel_pitch(&data, w, h, 48), 16);
        // 균일 무노이즈 단색 — 에지가 없어 확신 없음 → 1 (스냅 안 함 폴백)
        let flat = solid(64, 64, [100, 100, 100, 255]);
        assert_eq!(detect_pixel_pitch(&flat, 64, 64, 48), 1);
    }

    #[test]
    fn best_phase_finds_aligned_offset() {
        // 8px 격자를 위상 0으로 그렸을 때 — best_phase가 (0,0) 근처를 골라야 한다.
        let (data, w, h) = pitch_fixture(8);
        let pitch = detect_pixel_pitch(&data, w, h, 48);
        assert!(pitch >= 2);
        let (ph_x, ph_y) = best_phase(&data, w, h, (pitch, pitch));
        // 격자선은 x%8==0 — 정렬 위상은 0 (또는 pitch 전체 순환 등가)
        assert!(
            ph_x < 1.0 || (ph_x - 8.0).abs() < 1.0,
            "phase x must land near 0: {ph_x}"
        );
        assert!(
            ph_y < 1.0 || (ph_y - 8.0).abs() < 1.0,
            "phase y must land near 0: {ph_y}"
        );
    }

    #[test]
    fn snap_by_edges_restores_logical_pixels() {
        // 8px 블록 스냅: 80×80 → 10×10 논리 픽셀, 체커보드 색 복원.
        let (data, w, h) = pitch_fixture(8);
        let edges: Vec<usize> = (0..=10).map(|i| i * 8).collect();
        let (out, ow, oh) = snap_by_edges(&data, w, &edges, &edges, true);
        assert_eq!((ow, oh), (10, 10));
        assert_eq!(get(&out, ow, 0, 0)[0], 20); // dark block
        assert_eq!(get(&out, ow, 1, 0)[0], 230); // light block
        assert_eq!(get(&out, ow, 9, 9)[0], 20);
        // 모든 픽셀 alpha 255 (블록 절반 초과 불투명)
        for i in 0..ow * oh {
            assert_eq!(out[i * 4 + 3], 255);
        }
    }

    #[test]
    fn kcentroid_keeps_dark_minority_with_detail_bias() {
        // 4×4 블록: 밝은 9px + 어두운 7px (44% — detail_bias 점유 바 40% 통과).
        // 눈·아웃라인 analogue: 어두운 소수가 명도차 50000+ 로 존재할 때 살아남는다.
        let (w, h) = (4usize, 4usize);
        let mut data = solid(w, h, [220, 200, 180, 255]);
        let dark = [20u8, 20, 30];
        for (x, y) in [(0usize, 0usize), (1, 0), (0, 1), (1, 1), (2, 1), (0, 2), (1, 2)] {
            put(&mut data, w, x, y, [dark[0], dark[1], dark[2], 255]);
        }
        let (down, _, _) = kcentroid_downscale(&data, w, h, 1, 1, true);
        let luma = |c: [u8; 3]| c[0] as i64 * LUMA_R + c[1] as i64 * LUMA_G + c[2] as i64 * LUMA_B;
        let c: [u8; 3] = down[0..3].try_into().unwrap();
        // detail_bias: 어두운 클러스터(점유 50% ≥ 40%, 루마차 > 50000) 선택
        assert!(
            luma(c) < luma([220, 200, 180]),
            "dark detail must survive: {c:?}"
        );
        // detail_bias 끄면 다수결(밝은 9px)이 이긴다
        let (down2, _, _) = kcentroid_downscale(&data, w, h, 1, 1, false);
        let c2: [u8; 3] = down2[0..3].try_into().unwrap();
        assert!(luma(c2) > luma([200, 200, 180]), "no bias → majority wins: {c2:?}");
    }

    #[test]
    fn palette_locked_to_32_and_dither_free() {
        // 200개 무작위-like 색 → 팔레트 ≤ 32, 재매핑 후 모든 픽셀이 팔레트 색.
        let (w, h) = (40usize, 40usize);
        let mut data = solid(w, h, [0, 0, 0, 255]);
        let mut seed = 123456789u64;
        let mut next = || {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (seed >> 33) as u8
        };
        for y in 0..h {
            for x in 0..w {
                put(&mut data, w, x, y, [next(), next(), next(), 255]);
            }
        }
        let palette = build_shared_palette(&[data.clone()], PALETTE_MAX);
        assert!(
            (1..=32).contains(&palette.len()),
            "auto palette must respect the 32-colour contract: {}",
            palette.len()
        );
        let (out, _) = apply_palette(&data, &palette);
        // 디더링 없음: 모든 픽셀이 팔레트 색 그대로 (결정적 최근접 1:1)
        for y in 0..h {
            for x in 0..w {
                let p = get(&out, w, x, y);
                assert_eq!(p[3], 255);
                assert!(
                    palette.iter().any(|c| *c == [p[0], p[1], p[2]]),
                    "pixel {x},{y} is not a palette colour: {p:?}"
                );
            }
        }
        // 결정론: 같은 입력 → 같은 출력
        let (out2, _) = apply_palette(&data, &palette);
        assert_eq!(out, out2);
    }

    #[test]
    fn register_row_frames_removes_body_sway() {
        // 16×20 프레임 3개: 상체는 같은 위치, 하체(다리)가 좌우로 흔들린다.
        let (w, h) = (16usize, 20usize);
        let mut make = |leg_dx: i64| -> (usize, usize, Vec<u8>) {
            let mut data = solid(w, h, [0, 0, 0, 0]);
            // 상체: x 4..12, y 2..12
            for y in 2..12 {
                for x in 4..12 {
                    put(&mut data, w, x, y, [200, 40, 40, 255]);
                }
            }
            // 다리: y 12..18, 베이스 x 6..10 에서 leg_dx 만큼 이동
            for y in 12..18 {
                for x in 6..10 {
                    let nx = (x as i64 + leg_dx).clamp(0, w as i64 - 1) as usize;
                    put(&mut data, w, nx, y, [60, 60, 90, 255]);
                }
            }
            (w, h, data)
        };
        let frames = vec![make(0), make(2), make(-2)];
        let registered = register_row_frames(frames);
        assert_eq!(registered.len(), 3);
        // 모든 프레임 같은 크기 (공통 캔버스 + union bbox 크롭)
        let (rw, rh, _) = registered[0];
        for (w, h, _) in &registered {
            assert_eq!((*w, *h), (rw, rh), "registered frames share one canvas size");
        }
        // 상체가 정합: 같은 좌표의 상체 픽셀이 3프레임 모두 불투명 (흔들림 제거)
        for (w, _, rgba) in &registered {
            let body = get(rgba, *w, 6 + REGISTER_SLACK_X as usize, 4);
            assert_eq!(body[3], 255, "upper body must align across frames");
        }
    }

    #[test]
    fn binarize_alpha_hard_threshold() {
        let mut data = solid(4, 1, [0, 0, 0, 0]);
        put(&mut data, 4, 0, 0, [10, 20, 30, 127]);
        put(&mut data, 4, 1, 0, [10, 20, 30, 128]);
        put(&mut data, 4, 2, 0, [10, 20, 30, 200]);
        put(&mut data, 4, 3, 0, [10, 20, 30, 255]);
        let out = binarize_alpha(&data);
        assert_eq!(get(&out, 4, 0, 0), [0, 0, 0, 0]);
        assert_eq!(get(&out, 4, 1, 0), [10, 20, 30, 255]);
        assert_eq!(get(&out, 4, 2, 0), [10, 20, 30, 255]);
        assert_eq!(get(&out, 4, 3, 0), [10, 20, 30, 255]);
    }

    /// 통합: pitch_fixture(8) → pixel_snap_report — 스냅+팔레트+binarize 전 경로.
    #[test]
    fn pixel_snap_pipeline_end_to_end() {
        use base64::Engine;
        let (data, w, h) = pitch_fixture(8);
        let png = encode_for_test(&data, w, h);
        let report = pixel_snap_report(&png, 48, true, None).expect("pipeline must succeed");
        assert_eq!(report.stats.pitch, 8);
        assert_eq!(report.stats.snapped_width, 10);
        assert_eq!(report.stats.snapped_height, 10);
        assert_eq!(report.stats.cells, 100);
        assert!(report.stats.palette_size >= 2 && report.stats.palette_size <= PALETTE_MAX);
        // 출력은 논리 해상도 (10×10) — 디더링 없음: 색은 2종
        let out = image::load_from_memory(
            &base64::engine::general_purpose::STANDARD
                .decode(&report.png_base64)
                .unwrap(),
        )
        .unwrap()
        .to_rgba8()
        .into_raw();
        let mut colors: Vec<[u8; 4]> = Vec::new();
        for i in 0..out.len() / 4 {
            let p: [u8; 4] = out[i * 4..i * 4 + 4].try_into().unwrap();
            if !colors.contains(&p) {
                colors.push(p);
            }
        }
        assert!(colors.len() <= 2, "flat fixture must snap to ≤2 colours: {colors:?}");
    }

    /// AC#1: 32 프리셋 — 1024 HD 입력이 32px 논리 프레임으로 규격 축소된다.
    #[test]
    fn preset_32_conforms_large_input() {
        // 32px 블록 격자 1024×1024 → 스냅 32×32 논리 (프리셋 32 그대로 통과)
        let (data, w, h) = pitch_fixture(32);
        assert_eq!(detect_pixel_pitch(&data, w, h, 48), 32);
        let png = encode_for_test(&data, w, h);
        let report = pixel_snap_report(&png, 48, true, Some(32)).expect("pipeline must succeed");
        // 320px 소스 ÷ 32px 블록 = 10×10 논리 픽셀 — 프리셋 32 이내 통과
        assert!(report.stats.snapped_width <= 32 && report.stats.snapped_height <= 32);
        assert_eq!(report.stats.snapped_width, 10);
        assert!(!report.stats.conformed);
        // AC#1 축소 경로: 프리셋 8은 10×10을 8 이내로 kcentroid 규격 축소한다.
        let report8 = pixel_snap_report(&png, 48, true, Some(8)).expect("conform must succeed");
        assert!(report8.stats.conformed);
        assert!(report8.stats.snapped_width <= 8 && report8.stats.snapped_height <= 8);
    }
}
