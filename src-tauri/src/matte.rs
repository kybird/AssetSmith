// Chroma-key background removal (M2 pass 1) — the "픽셀은 후처리에서 만든다"
// core, pass one of the post-processing pipeline.
//
// Ported from sprite-gen's measured chroma engine (Apache-2.0,
// sprite_gen/frames/extract.py `remove_chroma_background` core) to the card's
// contract, NOT line-for-line:
//
//   pass 1  hard key cut     — color distance 96 to the declared key AND to the
//                              painted background detected on the borders
//                              (generators paint #00FF00 as (8,162,24)); the
//                              painted ball only claims pixels carrying the
//                              key's border signature, grown 8-connectedly;
//                              erased pixels' RGB is cleared to (0,0,0)
//   pass 2  soft-alpha unmix — blend model observed = (1-k)·subject + k·key,
//                              solved from the key-tint score; fringe reach 4px
//                              Chebyshev, in-band blends unmix only at depth ≤2
//   pass 3  trapped-spill    — a connected key-tinted cluster ≤0.5% of the
//           despill            subject with at least one strongly tinted pixel
//                              is generator spill: despilled in place, alpha
//                              kept (re-scored on the POST-unmix data)
//   gate    native alpha     — alpha-0 ≥5% of pixels && ≥50% of the 1px border
//                              → the image already has alpha: skip chroma
//   gate    painted          — grey/white square runs on the frame edges: the
//           checkerboard       model painted the editor's transparency
//                              checkerboard → refuse before keying
//   scrub   transparent pixels get RGB (0,0,0) — no halo residue
//
// Integer-arithmetic principle (카드 노트): detection, masks, distances
// (squared, compared against threshold²), tint (cross-multiplied rationals)
// and branch priority are exact integer math; the only floats are the blend
// solve in unmix/despill, the same fixed float64 sequence the reference uses.
// Branch order mirrors the reference's np.select condlist — reordering
// changes output wherever two conditions hold at once.

use serde::Serialize;
use std::collections::BTreeMap;

type Rgb = [u8; 3];

// --- constants (sprite-gen extract.py, ported verbatim) -----------------------

const KEY_CHANNEL_LIT: i64 = 192; // a channel the key saturates
const KEY_CHANNEL_DARK: i64 = 64; // a channel the key leaves dark
const KEY_FAMILY_MIN_KEYED: i64 = KEY_CHANNEL_DARK;
const KEY_FAMILY_MAX_UNKEYED_RATIO: i64 = 35; // percent — 0.35, cross-multiplied
const KEY_FAMILY_KEYED_BALANCE: i64 = 80; // percent — 0.8 (two-channel keys)
const BORDER_KEY_MAX_UNKEYED_RATIO: i64 = 35; // against the brightest keyed channel
const BORDER_KEY_MAX_LEAN_RATIO: i64 = 50; // a green screen leans cyan/yellow: under half
const KEY_DETECT_CORNER_DIV: usize = 5;
const KEY_DETECT_MIN_FRACTION: i64 = 12; // percent
const KEY_DETECT_BIN_SHIFT: u32 = 3; // RGB histogram bin width 8 — the mode, never a mean
const KEY_DETECT_LEAN_LEFT_MIN_FRACTION: i64 = 2; // percent
const KEY_DETECT_NEIGHBOUR_BINS: i64 = 1;
pub const DEFAULT_KEY_THRESHOLD: i64 = 96;
pub const DEFAULT_FRINGE_KEY_THRESHOLD: i64 = 180;
pub const DEFAULT_FRINGE_DELTA: i64 = 18;
const IN_BAND_UNMIX_KEY_DEPTH: i64 = 2;
const SPILL_MIN_TINT: i64 = 40; // visible-residue bar
const DEFAULT_UNMIX_REACH: i64 = 4;
const SPILL_CLUSTER_FLOOR: i64 = 32;
const DEPTH_UNSEEN: i64 = 255;

// np.select class order — the condlist order IS the if/elif order.
const CLASS_KEYED: u8 = 0;
const CLASS_SUBJECT: u8 = 1;
const CLASS_BLEND_IN_BAND: u8 = 2;
const CLASS_BLEND_OUT_OF_BAND: u8 = 3;

const KEY_CANDIDATES: [(&str, Rgb); 4] = [
    ("magenta", [255, 0, 255]),
    ("green", [0, 255, 0]),
    ("cyan", [0, 255, 255]),
    ("blue", [0, 77, 255]),
];

// --- options / result ---------------------------------------------------------

#[derive(Debug, Clone)]
pub struct MatteOptions {
    pub key_threshold: i64,
    pub fringe_threshold: i64,
    pub fringe_delta: i64,
    pub unmix_reach: i64,
    /// Trapped-spill bar: a cluster is spill when its strongest tint beats this.
    pub spill_min_tint: i64,
}

impl Default for MatteOptions {
    fn default() -> Self {
        MatteOptions {
            key_threshold: DEFAULT_KEY_THRESHOLD,
            fringe_threshold: DEFAULT_FRINGE_KEY_THRESHOLD,
            fringe_delta: DEFAULT_FRINGE_DELTA,
            unmix_reach: DEFAULT_UNMIX_REACH,
            spill_min_tint: SPILL_MIN_TINT,
        }
    }
}

#[derive(Debug, Default, Clone, Serialize)]
pub struct MatteStats {
    /// The declared key the matte keyed with.
    pub key: Option<Rgb>,
    /// "material_preference_safe" | "scored_fallback" | "fallback".
    pub key_selection: Option<String>,
    /// True when no safe candidate existed — the 1st-percentile ranking won.
    pub key_unsafe_warning: bool,
    /// The background colour as actually painted on the borders, when detected.
    pub painted_key: Option<Rgb>,
    /// AC#3: native alpha detected — chroma skipped.
    pub native_alpha: bool,
    pub native_alpha_zero_pct: i64,
    pub native_alpha_border_zero_pct: i64,
    /// Painted transparency-checkerboard square size (the refusal signal).
    pub checkerboard_square_px: Option<i64>,
    pub keyed_px: usize,
    pub unmixed_px: usize,
    pub despilled_px: usize,
    /// Input pixels already transparent whose RGB carried residue (scrubbed).
    pub scrubbed_input: usize,
    /// Total alpha-0 pixels whose RGB was cleared at the end (no halo).
    pub scrubbed_total: usize,
}

// --- small primitives ---------------------------------------------------------

#[derive(Clone, Copy)]
struct Channels {
    keyed: [usize; 3],
    unkeyed: [usize; 3],
    keyed_n: usize,
    unkeyed_n: usize,
}

/// Which channels the key saturates / leaves dark. Degenerate keys (no lit
/// channel or no dark one) have no tint axis: keyed_n == 0 switches every
/// tint-dependent pass off (extract.py `_key_channel_split`).
fn key_channel_split(key: Rgb) -> Channels {
    let mut keyed = [0usize; 3];
    let mut unkeyed = [0usize; 3];
    let (mut kn, mut un) = (0usize, 0usize);
    for (i, &v) in key.iter().enumerate() {
        if v as i64 >= KEY_CHANNEL_LIT {
            keyed[kn] = i;
            kn += 1;
        }
        if (v as i64) < KEY_CHANNEL_DARK {
            unkeyed[un] = i;
            un += 1;
        }
    }
    if kn == 0 || un == 0 {
        Channels { keyed, unkeyed, keyed_n: 0, unkeyed_n: 0 }
    } else {
        Channels { keyed, unkeyed, keyed_n: kn, unkeyed_n: un }
    }
}

/// tint = mean(keyed) − mean(unkeyed), as the exact integer cross product:
/// tint_x = Σkeyed·un − Σunkeyed·kn (scale = kn·un). A comparison against an
/// integer threshold t becomes `tint_x > t·scale` — no floats.
fn tint_x(rgb: &[u8; 3], ch: &Channels) -> i64 {
    if ch.keyed_n == 0 {
        return 0;
    }
    let mut ks = 0i64;
    let mut us = 0i64;
    for &c in &ch.keyed[..ch.keyed_n] {
        ks += rgb[c] as i64;
    }
    for &c in &ch.unkeyed[..ch.unkeyed_n] {
        us += rgb[c] as i64;
    }
    ks * ch.unkeyed_n as i64 - us * ch.keyed_n as i64
}

fn tint_scale(ch: &Channels) -> i64 {
    ch.keyed_n as i64 * ch.unkeyed_n as i64
}

fn dist2(rgb: &[u8; 3], reference: Rgb) -> i64 {
    let mut acc = 0i64;
    for i in 0..3 {
        let d = rgb[i] as i64 - reference[i] as i64;
        acc += d * d;
    }
    acc
}

fn is_key_family(rgb: &[u8; 3], ch: &Channels) -> bool {
    if ch.keyed_n == 0 {
        return false;
    }
    let keyed_min = ch.keyed[..ch.keyed_n].iter().map(|&i| rgb[i] as i64).min().unwrap();
    let keyed_max = ch.keyed[..ch.keyed_n].iter().map(|&i| rgb[i] as i64).max().unwrap();
    let unkeyed_max = ch.unkeyed[..ch.unkeyed_n].iter().map(|&i| rgb[i] as i64).max().unwrap();
    keyed_min >= KEY_FAMILY_MIN_KEYED
        && unkeyed_max * 100 <= keyed_min * KEY_FAMILY_MAX_UNKEYED_RATIO
        && keyed_min * 100 >= keyed_max * KEY_FAMILY_KEYED_BALANCE
}

/// The border rule — a colour found on a flat border may be the key as painted
/// (Grok's (216,46,147) magenta, studio greens leaning cyan/yellow). Superset
/// of `is_key_family`: the hue signature without the keyed-channel balance.
/// `lean=false` holds every unkeyed channel to the dark bars (the pre-lean rule
/// a painted colour that does not lean carries).
fn is_border_key_candidate(rgb: &[u8; 3], ch: &Channels, lean: bool) -> bool {
    if ch.keyed_n == 0 {
        return false;
    }
    if is_key_family(rgb, ch) {
        return true;
    }
    let keyed_min = ch.keyed[..ch.keyed_n].iter().map(|&i| rgb[i] as i64).min().unwrap();
    let keyed_max = ch.keyed[..ch.keyed_n].iter().map(|&i| rgb[i] as i64).max().unwrap();
    let unkeyed_min = ch.unkeyed[..ch.unkeyed_n].iter().map(|&i| rgb[i] as i64).min().unwrap();
    let unkeyed_max = ch.unkeyed[..ch.unkeyed_n].iter().map(|&i| rgb[i] as i64).max().unwrap();
    let signature = keyed_min >= KEY_FAMILY_MIN_KEYED
        && unkeyed_min < KEY_CHANNEL_DARK
        && unkeyed_min * 100 <= keyed_max * BORDER_KEY_MAX_UNKEYED_RATIO
        && unkeyed_max * 100 < keyed_max * BORDER_KEY_MAX_LEAN_RATIO;
    if !lean {
        return signature
            && unkeyed_max < KEY_CHANNEL_DARK
            && unkeyed_max * 100 <= keyed_max * BORDER_KEY_MAX_UNKEYED_RATIO;
    }
    signature
}

/// Whether the painted colour is the key only through the lean.
fn painted_key_leans(painted: Rgb, ch: &Channels) -> bool {
    is_border_key_candidate(&painted, ch, true)
        && !is_border_key_candidate(&painted, ch, false)
}

/// One step of 8-connected growth — the 3x3 neighborhood, no wrap (the two
/// axes applied in sequence: a 3x3 dilation is separable, and Chebyshev
/// distance is exactly what repeating this step counts).
fn grow_chebyshev(mask: &[bool], w: usize, h: usize) -> Vec<bool> {
    let mut grown = mask.to_vec();
    for y in 0..h {
        let row = y * w;
        for x in 1..w {
            if mask[row + x - 1] {
                grown[row + x] = true;
            }
        }
        for x in 0..w - 1 {
            if mask[row + x + 1] {
                grown[row + x] = true;
            }
        }
    }
    let mut spread = grown.clone();
    for y in 1..h {
        for x in 0..w {
            if grown[(y - 1) * w + x] {
                spread[y * w + x] = true;
            }
        }
    }
    for y in 0..h - 1 {
        for x in 0..w {
            if grown[(y + 1) * w + x] {
                spread[y * w + x] = true;
            }
        }
    }
    spread
}

/// Every `allowed` pixel 8-connected to `seed` through `allowed` (seed included).
fn grow_into(seed: &[bool], allowed: &[bool], w: usize, h: usize) -> Vec<bool> {
    let mut reached: Vec<bool> = seed
        .iter()
        .zip(allowed.iter())
        .map(|(s, a)| *s && *a)
        .collect();
    loop {
        let grown = grow_chebyshev(&reached, w, h);
        let mut next: Vec<bool> = grown
            .iter()
            .zip(allowed.iter())
            .map(|(g, a)| *g && *a)
            .collect();
        let mut changed = false;
        for i in 0..next.len() {
            if next[i] && !reached[i] {
                changed = true;
            } else if reached[i] {
                next[i] = true;
            }
        }
        if !changed {
            return reached;
        }
        reached = next;
    }
}

/// The blend solve (reference `despill_color`): observed = (1-k)·subject + k·key,
/// k = tint/key_tint capped at 1. Returns (coverage, despilled RGB clamped).
/// The one sanctioned float sequence in the module.
fn despill_color(color: Rgb, key: Rgb, key_tint_x: i64, tint_x: i64) -> (f64, [u8; 3]) {
    if key_tint_x <= 0 {
        return (0.0, [0, 0, 0]);
    }
    // k = tint/key_tint — both are rationals over the same scale, the scales
    // cancel, so this is the integer ratio directly.
    let k = (tint_x as f64 / key_tint_x as f64).min(1.0);
    let coverage = 1.0 - k;
    if coverage <= 0.0 {
        return (0.0, [0, 0, 0]);
    }
    let mut unmixed = [0f64; 3];
    for i in 0..3 {
        unmixed[i] = (color[i] as f64 - k * key[i] as f64) / coverage;
    }
    let out = [
        unmixed[0].round().clamp(0.0, 255.0) as u8,
        unmixed[1].round().clamp(0.0, 255.0) as u8,
        unmixed[2].round().clamp(0.0, 255.0) as u8,
    ];
    (coverage, out)
}

/// Separate a key/subject blend into despilled RGB + partial alpha.
fn unmix_key_blend(
    color: Rgb,
    alpha: u8,
    key: Rgb,
    key_tint_x: i64,
    tint_x: i64,
) -> [u8; 4] {
    let (coverage, despilled) = despill_color(color, key, key_tint_x, tint_x);
    let out_alpha = (alpha as f64 * coverage).round() as i64;
    if out_alpha <= 0 {
        [0, 0, 0, 0]
    } else {
        [
            despilled[0],
            despilled[1],
            despilled[2],
            out_alpha.min(255) as u8,
        ]
    }
}

// --- ① background key detection (border protocol) ------------------------------

/// Corner patches (w/5 × h/5, min 2px else the full width/height) + the 1px
/// border — where the background lives (extract.py `_key_detect_sample_mask`).
fn key_detect_sample_mask(w: usize, h: usize) -> Vec<bool> {
    let mut mask = vec![false; w * h];
    if w == 0 || h == 0 {
        return mask;
    }
    let mut corner_w = (w / KEY_DETECT_CORNER_DIV).max(2);
    let mut corner_h = (h / KEY_DETECT_CORNER_DIV).max(2);
    if w / KEY_DETECT_CORNER_DIV < 2 {
        corner_w = w;
    }
    if h / KEY_DETECT_CORNER_DIV < 2 {
        corner_h = h;
    }
    for y in 0..h {
        let top_or_bottom = y < corner_h || y >= h - corner_h;
        for x in 0..w {
            if top_or_bottom && (x < corner_w || x >= w - corner_w) {
                mask[y * w + x] = true;
            }
            if y == 0 || y == h - 1 || x == 0 || x == w - 1 {
                mask[y * w + x] = true;
            }
        }
    }
    mask
}

fn bin_slot(rgb: &[u8; 3]) -> i64 {
    (((rgb[0] as i64) >> KEY_DETECT_BIN_SHIFT) << 10)
        | (((rgb[1] as i64) >> KEY_DETECT_BIN_SHIFT) << 5)
        | ((rgb[2] as i64) >> KEY_DETECT_BIN_SHIFT)
}

fn bin_near(a: i64, b: i64) -> bool {
    const BITS: i64 = 5;
    const MASK: i64 = (1 << BITS) - 1;
    [2 * BITS, BITS, 0]
        .iter()
        .all(|&shift| (((a >> shift) & MASK) - ((b >> shift) & MASK)).abs() <= KEY_DETECT_NEIGHBOUR_BINS)
}

#[derive(Default, Clone, Copy)]
struct Bin {
    count: i64,
    sums: [i64; 3],
}

fn add_bin(bins: &mut BTreeMap<i64, Bin>, slot: i64, rgb: &[u8; 3]) {
    let bin = bins.entry(slot).or_default();
    bin.count += 1;
    for c in 0..3 {
        bin.sums[c] += rgb[c] as i64;
    }
}

/// ① The flat background colour as the model actually painted it, or the
/// declared key. Samples corner patches + the 1px border (opaque pixels),
/// keeps those carrying the key's hue signature, and — at ≥12% of the samples
/// — returns the mean of the most populated 8-wide RGB histogram bin (mode,
/// never a mean; lowest slot on a tie). The lean is read only where the
/// pre-lean rule finds no background: its samples beyond the declared key's
/// cut, in the mode bin or beside it, must be ≥2% of the samples and the
/// candidates outside those bins <12%.
fn detect_background_key(
    data: &[u8],
    w: usize,
    h: usize,
    key: Rgb,
    threshold: i64,
    ch: &Channels,
) -> Rgb {
    if ch.keyed_n == 0 || w == 0 || h == 0 {
        return key;
    }
    let mask = key_detect_sample_mask(w, h);
    let thr2 = threshold * threshold;
    let mut before: BTreeMap<i64, Bin> = BTreeMap::new();
    let mut lean: BTreeMap<i64, Bin> = BTreeMap::new();
    let mut left: BTreeMap<i64, i64> = BTreeMap::new();
    let mut sampled = 0i64;
    for i in 0..w * h {
        if !mask[i] {
            continue;
        }
        if data[i * 4 + 3] == 0 {
            continue;
        }
        let rgb: [u8; 3] = data[i * 4..i * 4 + 3].try_into().unwrap();
        sampled += 1;
        let slot = bin_slot(&rgb);
        if is_border_key_candidate(&rgb, ch, false) {
            add_bin(&mut before, slot, &rgb);
        } else if is_border_key_candidate(&rgb, ch, true) {
            add_bin(&mut lean, slot, &rgb);
            if dist2(&rgb, key) > thr2 {
                *left.entry(slot).or_insert(0) += 1;
            }
        }
    }
    let before_total: i64 = before.values().map(|b| b.count).sum();
    let lean_total: i64 = lean.values().map(|b| b.count).sum();
    if sampled == 0 || (before_total + lean_total) * 100 < sampled * KEY_DETECT_MIN_FRACTION {
        return key;
    }
    fn answer_of(bins: &BTreeMap<i64, Bin>) -> Rgb {
        let mut best: Option<(i64, [i64; 3])> = None;
        for bin in bins.values() {
            match best {
                Some((bc, _)) if bin.count <= bc => {}
                _ => best = Some((bin.count, bin.sums)),
            }
        }
        let sums = best.expect("non-empty map").1;
        let members: i64 = bins.values().map(|b| b.count).sum::<i64>().max(1);
        [
            (sums[0] / members).clamp(0, 255) as u8,
            (sums[1] / members).clamp(0, 255) as u8,
            (sums[2] / members).clamp(0, 255) as u8,
        ]
    }
    if before_total * 100 >= sampled * KEY_DETECT_MIN_FRACTION {
        answer_of(&before)
    } else {
        let mut merged = before.clone();
        for (slot, bin) in &lean {
            let m = merged.entry(*slot).or_default();
            m.count += bin.count;
            for c in 0..3 {
                m.sums[c] += bin.sums[c];
            }
        }
        let mode = merged
            .iter()
            .max_by_key(|(slot, bin)| (bin.count, std::cmp::Reverse(**slot)))
            .map(|(slot, _)| *slot)
            .expect("non-empty map");
        let left_near: i64 = left
            .iter()
            .filter(|(slot, _)| bin_near(**slot, mode))
            .map(|(_, c)| *c)
            .sum();
        let family_out: i64 = merged
            .iter()
            .filter(|(slot, _)| !bin_near(**slot, mode))
            .map(|(_, b)| b.count)
            .sum();
        if left_near * 100 < sampled * KEY_DETECT_LEAN_LEFT_MIN_FRACTION
            || family_out * 100 >= sampled * KEY_DETECT_MIN_FRACTION
        {
            return key;
        }
        answer_of(&merged)
    }
}

// --- ⑤ painted transparency checkerboard ---------------------------------------

const CHECKER_LINES: usize = 8;
const CHECKER_GREY: i64 = 24;
const CHECKER_GREY_SHARE: i64 = 90; // percent
const CHECKER_STEP_SUM: i64 = 36; // 12 luma levels × 3 channels
const CHECKER_MIN_RUNS: i64 = 6;
const CHECKER_SQUARE_MIN: i64 = 4;
const CHECKER_SQUARE_MAX: i64 = 128;
const CHECKER_REGULAR: i64 = 75; // percent

/// The square size of one line (pixels), or None (integer port of
/// chroma.py `_checker_square`; luma = channel sum, thresholds ×3).
fn checker_square(line: &[[u8; 3]]) -> Option<i64> {
    let len = line.len();
    if len == 0 {
        return None;
    }
    let grey = line
        .iter()
        .filter(|p| {
            let mx = p[0].max(p[1]).max(p[2]) as i64;
            let mn = p[0].min(p[1]).min(p[2]) as i64;
            mx - mn <= CHECKER_GREY
        })
        .count() as i64;
    if grey * 100 < len as i64 * CHECKER_GREY_SHARE {
        return None;
    }
    let luma: Vec<i64> = line.iter().map(|p| (p[0] as i64) + (p[1] as i64) + (p[2] as i64)).collect();
    let mut sorted = luma.clone();
    sorted.sort_unstable();
    // nearest-rank percentiles 10 / 90
    let low_i = (len as f64 * 0.10).ceil() as usize;
    let high_i = (len as f64 * 0.90).ceil() as usize;
    let low = sorted[low_i.saturating_sub(1).min(len - 1)];
    let high = sorted[high_i.saturating_sub(1).min(len - 1)];
    if high - low < CHECKER_STEP_SUM {
        return None;
    }
    let mid2 = low + high; // luma > (low+high)/2  ⟺  luma*2 > low+high
    let mask: Vec<bool> = luma.iter().map(|&l| l * 2 > mid2).collect();
    let transitions: Vec<usize> = (1..len).filter(|&i| mask[i] != mask[i - 1]).collect();
    if transitions.is_empty() {
        return None;
    }
    let runs: Vec<i64> = transitions.windows(2).map(|p| (p[1] - p[0]) as i64).collect();
    if (runs.len() as i64) < CHECKER_MIN_RUNS {
        return None;
    }
    let mut sorted_runs = runs.clone();
    sorted_runs.sort_unstable();
    let median = sorted_runs[sorted_runs.len() / 2];
    if !(CHECKER_SQUARE_MIN..=CHECKER_SQUARE_MAX).contains(&median) {
        return None;
    }
    let tolerance = std::cmp::max(2, median / 4);
    let regular = runs.iter().filter(|&&r| (r - median).abs() <= tolerance).count() as i64;
    if regular * 100 < runs.len() as i64 * CHECKER_REGULAR {
        return None;
    }
    Some(median)
}

/// ⑤ Painted transparency checkerboard: an edge shows it when one of its 8
/// nearest lines is a checkerboard row; a checkerboard alternates along both
/// axes, so the image is one when top/bottom AND left/right show it. Returns
/// the median square size of the edges that show it.
pub fn painted_checkerboard(data: &[u8], w: usize, h: usize) -> Option<i64> {
    let mut squares: Vec<i64> = Vec::new();
    let mut vertical_hit = false;
    let mut horizontal_hit = false;
    for axis in 0..2 {
        for edge in 0..2 {
            for k in 0..CHECKER_LINES {
                let line: Option<Vec<[u8; 3]>> = match (axis, edge) {
                    (0, 0) if k < h => Some((0..w).map(|x| pixel_rgb(data, w, k, x)).collect()),
                    (0, 1) if k < h => Some((0..w).map(|x| pixel_rgb(data, w, h - 1 - k, x)).collect()),
                    (1, 0) if k < w => Some((0..h).map(|y| pixel_rgb(data, w, y, k)).collect()),
                    (1, 1) if k < w => Some((0..h).map(|y| pixel_rgb(data, w, y, w - 1 - k)).collect()),
                    _ => None,
                };
                if let Some(line) = line {
                    if let Some(square) = checker_square(&line) {
                        squares.push(square);
                        if axis == 0 {
                            horizontal_hit = true;
                        } else {
                            vertical_hit = true;
                        }
                        break;
                    }
                }
            }
        }
    }
    if !(horizontal_hit && vertical_hit) {
        return None;
    }
    squares.sort_unstable();
    Some(squares[squares.len() / 2])
}

fn pixel_rgb(data: &[u8], w: usize, y: usize, x: usize) -> [u8; 3] {
    let i = (y * w + x) * 4;
    [data[i], data[i + 1], data[i + 2]]
}

// --- ⑥ native alpha gate --------------------------------------------------------

/// AC#3: alpha-0 ≥5% of all pixels && ≥50% of the 1px border → the image
/// already carries a real transparent background: chroma keying must be
/// skipped (chroma.py bars RAW_ALPHA_MIN_ZERO_PCT 5.0 / BORDER 50.0).
fn native_alpha_gate(data: &[u8], w: usize, h: usize) -> (bool, i64, i64) {
    let total = (w * h) as i64;
    if total == 0 {
        return (false, 0, 0);
    }
    let alpha_zero: i64 = (0..total)
        .filter(|i| data[*i as usize * 4 + 3] == 0)
        .count() as i64;
    let border_total: i64 = if w >= 2 && h >= 2 {
        (2 * w + 2 * (h - 2)) as i64
    } else {
        total
    };
    let border_zero: i64 = (0..w).filter(|x| data[*x as usize * 4 + 3] == 0).count() as i64
        + (0..w)
            .filter(|x| data[((h - 1) * w + *x as usize) * 4 + 3] == 0)
            .count() as i64
        + (if h >= 2 {
            (1..h - 1)
                .filter(|y| data[(*y as usize * w) * 4 + 3] == 0)
                .count() as i64
                + (1..h - 1)
                    .filter(|y| data[(*y as usize * w + (w - 1)) * 4 + 3] == 0)
                    .count() as i64
        } else {
            0
        });
    let zero_pct_x100 = alpha_zero * 10000 / total;
    let border_pct_x100 = border_zero * 10000 / border_total;
    (
        alpha_zero > 0 && zero_pct_x100 >= 500 && border_pct_x100 >= 5000,
        zero_pct_x100 / 100,
        border_pct_x100 / 100,
    )
}

// --- ⑦ scrub ---------------------------------------------------------------------

/// Transparent pixels get RGB (0,0,0) — no halo residue. Returns
/// (input_scrubbed, total_scrubbed).
fn scrub_transparent(data: &mut [u8], total: usize) -> (usize, usize) {
    let mut input_scrubbed = 0usize;
    let mut total_scrubbed = 0usize;
    for i in 0..total {
        if data[i * 4 + 3] == 0 {
            if data[i * 4] != 0 || data[i * 4 + 1] != 0 || data[i * 4 + 2] != 0 {
                input_scrubbed += 1;
            }
            data[i * 4] = 0;
            data[i * 4 + 1] = 0;
            data[i * 4 + 2] = 0;
            total_scrubbed += 1;
        }
    }
    (input_scrubbed, total_scrubbed)
}

// --- ② hard key cut ---------------------------------------------------------------

/// (keyed_mask, key_distance²) — transparent input plus everything within
/// `threshold` of the declared key and, when a painted background was
/// detected, of the painted colour carrying the border signature, grown
/// 8-connectedly through the ball (the antialiased rim). Distances are
/// squared, compared against threshold² — exact integers.
fn hard_key_mask(
    rgb: &[[u8; 3]],
    alpha: &[u8],
    chroma_key: Rgb,
    painted_key: Rgb,
    threshold: i64,
    ch: &Channels,
    w: usize,
    h: usize,
) -> (Vec<bool>, Vec<i64>) {
    let n = rgb.len();
    let thr2 = threshold * threshold;
    let mut key_distance2: Vec<i64> = rgb.iter().map(|c| dist2(c, chroma_key)).collect();
    if painted_key != chroma_key && ch.keyed_n != 0 {
        // The painted colour's authority is border evidence, and a pixel deep
        // inside the frame has none — its ball erases the background: the
        // pixels that carry the key's hue signature themselves (leaning only
        // when the painted colour leans), plus whatever inside the ball
        // touches that keyed region (the antialiased rim). An isolated
        // look-alike patch inside the subject is left alone.
        let painted_distance2: Vec<i64> = rgb.iter().map(|c| dist2(c, painted_key)).collect();
        let in_ball: Vec<bool> = painted_distance2.iter().map(|&d| d <= thr2).collect();
        let lean = painted_key_leans(painted_key, ch);
        let mut painted_keyed: Vec<bool> = in_ball
            .iter()
            .zip(rgb.iter())
            .map(|(&ball, c)| ball && is_border_key_candidate(c, ch, lean))
            .collect();
        for i in 0..n {
            if in_ball[i] && key_distance2[i] <= thr2 {
                painted_keyed[i] = true;
            }
        }
        painted_keyed = grow_into(&painted_keyed, &in_ball, w, h);
        for i in 0..n {
            if painted_keyed[i] {
                key_distance2[i] = key_distance2[i].min(painted_distance2[i]);
            }
        }
    }
    let keyed_mask: Vec<bool> = (0..n)
        .map(|i| alpha[i] == 0 || key_distance2[i] <= thr2)
        .collect();
    (keyed_mask, key_distance2)
}

// --- ① key selection (hue table + 2-stage safety scoring) --------------------------

/// 주체 소재 색조 → 키 우선순위 (chroma-alpha.md 43-66 분기표 + 카드 노트 A):
/// 분홍/보라/자주/적색 계열 → green, 녹색/청록/올리브 계열 → magenta,
/// 청색 계열 → cyan/blue 회피. Border 실측(검출)과 interior 색조(선택)는
/// 다른 질문이다 — 선택은 이 표가, 검출은 경계가 권위다.
fn material_key_preference(hue_deg: i64) -> [usize; 4] {
    const MAGENTA: usize = 0;
    const GREEN: usize = 1;
    const CYAN: usize = 2;
    const BLUE: usize = 3;
    let red_family = hue_deg >= 270 || hue_deg < 45;
    let green_family = (60..200).contains(&hue_deg);
    let blue_family = (200..270).contains(&hue_deg);
    if red_family {
        [GREEN, MAGENTA, CYAN, BLUE]
    } else if green_family {
        [MAGENTA, GREEN, CYAN, BLUE]
    } else if blue_family {
        [MAGENTA, GREEN, BLUE, CYAN]
    } else {
        [GREEN, MAGENTA, CYAN, BLUE]
    }
}

/// Integer HSV hue (0..359), 360 = achromatic.
fn hue_deg(rgb: &[u8; 3]) -> i64 {
    let r = rgb[0] as i64;
    let g = rgb[1] as i64;
    let b = rgb[2] as i64;
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    if max == min {
        return 360;
    }
    let d = max - min;
    let h = if max == r {
        60 * (g - b) / d
    } else if max == g {
        120 + 60 * (b - r) / d
    } else {
        240 + 60 * (r - g) / d
    };
    h.rem_euclid(360)
}

#[derive(Debug, Clone, Serialize)]
pub struct KeyChoice {
    pub name: String,
    pub rgb: Rgb,
    /// "material_preference_safe" | "scored_fallback" | "fallback"
    pub selection: String,
    pub warned: bool,
    pub min_subject_distance: i64, // squared units
    pub percentile_score: i64,     // squared units
}

/// ① Key selection, 2단계 (카드 노트 ②): 후보 4색 × 주체 색 분포(≤256 샘플) —
/// 전 픽셀 거리>96 클리어 우선, 아니면 1퍼센타일 랭킹+경고. 소재 색조 분기표가
/// 우선순위를 주고, 안전 점수가 검증한다(어느 후보도 안전하지 않으면 랭킹+경고).
/// The dominant flat colour on the 1px border (mode 8-wide bin mean) — the
/// background estimate `choose_chroma_key` excludes from subject sampling.
/// 크로마 실험 하니스가 이탈률 판정에 재사용한다 (테스트 전용 소비).
pub(crate) fn border_mode_colour(data: &[u8], w: usize, h: usize) -> Option<Rgb> {
    let mut bins: BTreeMap<i64, Bin> = BTreeMap::new();
    let mut sampled = 0i64;
    let mut push = |x: usize, y: usize| {
        let i = (y * w + x) * 4;
        if data[i + 3] == 0 {
            return;
        }
        let rgb: [u8; 3] = data[i..i + 3].try_into().unwrap();
        add_bin(&mut bins, bin_slot(&rgb), &rgb);
        sampled += 1;
    };
    if w == 0 || h == 0 {
        return None;
    }
    for x in 0..w {
        push(x, 0);
        push(x, h - 1);
    }
    for y in 0..h {
        push(0, y);
        push(w - 1, y);
    }
    if sampled == 0 {
        return None;
    }
    let best = bins
        .iter()
        .max_by_key(|(slot, bin)| (bin.count, std::cmp::Reverse(**slot)))
        .map(|(slot, bin)| (*slot, bin.clone()))?;
    let members = bins.values().map(|b| b.count).sum::<i64>().max(1);
    // Only the mode bin's own members vote (a two-cluster border resolves to
    // the dominant cluster) and the cluster must hold a third of the border.
    if best.1.count * 100 < sampled * 33 {
        return None;
    }
    Some([
        (best.1.sums[0] / members.max(1)).clamp(0, 255) as u8,
        (best.1.sums[1] / members.max(1)).clamp(0, 255) as u8,
        (best.1.sums[2] / members.max(1)).clamp(0, 255) as u8,
    ])
}

/// 경계 연결 크로마 패밀리 홍수 — 배경 샘플 오염 차단 (Case 30 실험).
///
/// 회화적 크로마(클라인의 (26,210,12) 류)는 모드 반경 96을 벗어나 변주돼,
/// 변주 그린이 subject 샘플로 새어 들어가 녹색 키 후보의 안전 판정을 깨고
/// 마젠타 폴백(keyed_px 0)을 낳았다. 배경은 '경계에서 시작해 같은 크로마
/// 패밀리 안으로만 번지는 영역'으로 판정한다 — 소재 **내부** 크로마 소재
/// (녹색 망토 등)는 외곽선에 막혀 홍수가 도달하지 못한다
/// (large_green_material_inside_subject_is_not_despilled 회귀가 지키는 선).
/// 3패스(하드컷·언믹스·디필) 불변 — 샘플 수집의 검출 규칙만이다.
fn chroma_border_flood(data: &[u8], w: usize, h: usize) -> Option<Vec<bool>> {
    // 경계 링에서 패밀리별 점유율을 직접 잰다 — border_mode_colour의 33% flat
    // 게이트는 회화적 크로마의 변주를 None으로 만든다(실측: klein 그린은 모드
    // 점유 <33%). 패밀리 점유 ≥25%면 그 패밀리로 홍수한다.
    #[derive(Clone, Copy)]
    enum Family {
        Green,
        Magenta,
        Cyan,
        Blue,
    }
    let family_of = |c: &Rgb| -> Option<Family> {
        if c[1] >= 64 && c[0].min(c[2]) < 64 && c[1] >= c[0] && c[1] >= c[2] {
            Some(Family::Green) // 발령 규칙: G≥64·min(R,B)<64·G 우세
        } else if c[0] >= 64 && c[2] >= 64 && c[1] < 64 {
            Some(Family::Magenta)
        } else if c[1] >= 64 && c[2] >= 64 && c[0] < 64 {
            Some(Family::Cyan)
        } else if c[2] >= 64 && c[2] >= c[0] && c[2] >= c[1] && c[0].min(c[1]) < 64 {
            Some(Family::Blue)
        } else {
            None
        }
    };
    let mut total = 0i64;
    let mut counts = [0i64; 4];
    let count_border = |x: usize, y: usize, total: &mut i64, counts: &mut [i64; 4]| {
        let i = (y * w + x) * 4;
        if data[i + 3] == 0 {
            return;
        }
        let rgb: Rgb = data[i..i + 3].try_into().unwrap();
        *total += 1;
        if let Some(f) = family_of(&rgb) {
            counts[match f {
                Family::Green => 0,
                Family::Magenta => 1,
                Family::Cyan => 2,
                Family::Blue => 3,
            }] += 1;
        }
    };
    for x in 0..w {
        count_border(x, 0, &mut total, &mut counts);
        count_border(x, h - 1, &mut total, &mut counts);
    }
    for y in 0..h {
        count_border(0, y, &mut total, &mut counts);
        count_border(w - 1, y, &mut total, &mut counts);
    }
    if total == 0 {
        return None;
    }
    const FLOOD_MIN_BORDER_SHARE: i64 = 25; // percent
    let family = [
        Family::Green,
        Family::Magenta,
        Family::Cyan,
        Family::Blue,
    ]
    .into_iter()
    .zip(counts)
    .max_by_key(|(_, count)| *count)
    .filter(|(_, count)| count * 100 >= total * FLOOD_MIN_BORDER_SHARE)
    .map(|(f, _)| f);
    let predicate: fn(&Rgb) -> bool = match family? {
        Family::Green => |c: &Rgb| c[1] >= 64 && c[0].min(c[2]) < 64 && c[1] >= c[0] && c[1] >= c[2],
        Family::Magenta => |c: &Rgb| c[0] >= 64 && c[2] >= 64 && c[1] < 64,
        Family::Cyan => |c: &Rgb| c[1] >= 64 && c[2] >= 64 && c[0] < 64,
        Family::Blue => |c: &Rgb| c[2] >= 64 && c[2] >= c[0] && c[2] >= c[1] && c[0].min(c[1]) < 64,
    };
    let mut mask = vec![false; w * h];
    let mut queue = std::collections::VecDeque::new();
    let mut push = |i: usize, queue: &mut std::collections::VecDeque<usize>| {
        if !mask[i] {
            let rgb: Rgb = data[i * 4..i * 4 + 3].try_into().unwrap();
            if predicate(&rgb) {
                mask[i] = true;
                queue.push_back(i);
            }
        }
    };
    for x in 0..w {
        push(x, &mut queue);
        push((h - 1) * w + x, &mut queue);
    }
    for y in 0..h {
        push(y * w, &mut queue);
        push(y * w + w - 1, &mut queue);
    }
    while let Some(i) = queue.pop_front() {
        let x = i % w;
        let y = i / w;
        if x > 0 {
            push(i - 1, &mut queue);
        }
        if x + 1 < w {
            push(i + 1, &mut queue);
        }
        if y > 0 {
            push(i - w, &mut queue);
        }
        if y + 1 < h {
            push(i + w, &mut queue);
        }
    }
    Some(mask)
}

pub fn choose_chroma_key(data: &[u8], w: usize, h: usize) -> KeyChoice {
    // Subject samples: a grid of ≤256 opaque pixels beyond the erase radius of
    // the detected flat background (sprite-gen auto: "excludes the detected
    // flat opaque chroma background from subject scoring") — the background
    // must not poison the distance scoring.
    let bg_estimate = border_mode_colour(data, w, h);
    let thr2 = DEFAULT_KEY_THRESHOLD * DEFAULT_KEY_THRESHOLD;
    let total = w * h;
    let stride = std::cmp::max(1, total / 256);
    // 배경 판정은 두 층: (1) 모드 근접(기존 규칙) + (2) 경계 연결 크로마
    // 패밀리 홍수(신규 — 회화적 변주를 샘플 오염에서 차단, Case 30).
    let flood = chroma_border_flood(data, w, h);
    let mut samples: Vec<[u8; 3]> = Vec::new();
    let mut i = 0usize;
    while i < total && samples.len() < 256 {
        if data[i * 4 + 3] != 0 {
            let rgb: [u8; 3] = data[i * 4..i * 4 + 3].try_into().unwrap();
            let is_background = bg_estimate
                .map(|bg| dist2(&rgb, bg) <= thr2)
                .unwrap_or(false)
                || flood.as_ref().map(|f| f[i]).unwrap_or(false);
            if !is_background {
                samples.push(rgb);
            }
        }
        i += stride;
    }
    if samples.is_empty() {
        // No subject evidence at all — the declared default wins (fallback).
        let (name, rgb) = KEY_CANDIDATES[1];
        return KeyChoice {
            name: name.into(),
            rgb,
            selection: "fallback".into(),
            warned: false,
            min_subject_distance: 0,
            percentile_score: 0,
        };
    }

    // Material hue: the median sample's hue drives the preference table.
    let mut hues: Vec<i64> = samples.iter().map(hue_deg).filter(|&h| h != 360).collect();
    hues.sort_unstable();
    let dominant_hue = hues.get(hues.len() / 2).copied().unwrap_or(360);
    let preference = if dominant_hue == 360 {
        [1usize, 0, 2, 3] // achromatic subject: the green default first
    } else {
        material_key_preference(dominant_hue)
    };

    // 2-stage scoring per candidate: safe (min subject distance clears the
    // 96 erase radius) preferred; else the 1st-percentile ranking + warning.
    const MIN_SUBJECT_KEY_DISTANCE: i64 = 96;
    #[derive(Clone)]
    struct Scored {
        idx: usize,
        percentile: i64, // squared units — ranking is order-preserving
        min_d: i64,
        safe: bool,
    }
    let mut scored: Vec<Scored> = Vec::new();
    for (idx, (_, key)) in KEY_CANDIDATES.iter().enumerate() {
        let mut distances: Vec<i64> = samples.iter().map(|s| dist2(s, *key)).collect();
        distances.sort_unstable();
        let pi = std::cmp::min(distances.len() - 1, distances.len() / 100);
        scored.push(Scored {
            idx,
            percentile: distances[pi],
            min_d: distances[0],
            safe: distances[0] > MIN_SUBJECT_KEY_DISTANCE * MIN_SUBJECT_KEY_DISTANCE,
        });
    }
    let best_of = |pool: &[Scored]| -> Scored {
        pool.iter()
            .max_by(|a, b| {
                a.percentile
                    .cmp(&b.percentile)
                    .then(a.min_d.cmp(&b.min_d))
                    .then(b.idx.cmp(&a.idx)) // earlier preference wins ties
            })
            .cloned()
            .expect("pool non-empty")
    };
    let safe: Vec<Scored> = scored.iter().filter(|s| s.safe).cloned().collect();
    // The hue table speaks first: the first preference candidate that is safe.
    for &pref in &preference {
        if let Some(s) = safe.iter().find(|s| s.idx == pref) {
            let (name, rgb) = KEY_CANDIDATES[s.idx];
            return KeyChoice {
                name: name.into(),
                rgb,
                selection: "material_preference_safe".into(),
                warned: false,
                min_subject_distance: s.min_d,
                percentile_score: s.percentile,
            };
        }
    }
    // No candidate the hue table prefers is safe: score-ranked fallback.
    if !safe.is_empty() {
        let s = best_of(&safe);
        let (name, rgb) = KEY_CANDIDATES[s.idx];
        return KeyChoice {
            name: name.into(),
            rgb,
            selection: "scored_fallback".into(),
            warned: false,
            min_subject_distance: s.min_d,
            percentile_score: s.percentile,
        };
    }
    let s = best_of(&scored);
    let (name, rgb) = KEY_CANDIDATES[s.idx];
    KeyChoice {
        name: name.into(),
        rgb,
        selection: "scored_fallback".into(),
        warned: true,
        min_subject_distance: s.min_d,
        percentile_score: s.percentile,
    }
}

// --- pipeline entry -----------------------------------------------------------------

/// The three passes over an RGBA8 buffer (hard cut → classification/depths →
/// soft unmix → trapped-spill despill), returning the keyed mask for stats.
#[allow(clippy::too_many_arguments)]
fn matte_passes(
    data: &mut [u8],
    w: usize,
    h: usize,
    chroma_key: Rgb,
    painted_key: Rgb,
    opts: &MatteOptions,
    stats: &mut MatteStats,
) {
    let n = w * h;
    let rgb: Vec<[u8; 3]> = (0..n).map(|i| pixel_rgb(data, w, i / w, i % w)).collect();
    let alpha: Vec<u8> = (0..n).map(|i| data[i * 4 + 3]).collect();
    let ch = key_channel_split(chroma_key);
    let keyed_channels: Vec<usize> = ch.keyed[..ch.keyed_n].to_vec();
    let unkeyed_channels: Vec<usize> = ch.unkeyed[..ch.unkeyed_n].to_vec();

    // Classification is decided on the source colors before anything is
    // erased (np.select condlist order = if/elif order).
    let (keyed_mask, key_distance2) =
        hard_key_mask(&rgb, &alpha, chroma_key, painted_key, opts.key_threshold, &ch, w, h);
    let mut classes: Vec<u8> = vec![CLASS_BLEND_OUT_OF_BAND; n];
    for i in 0..n {
        classes[i] = if keyed_mask[i] {
            CLASS_KEYED
        } else if tint_x(&rgb[i], &ch) < opts.fringe_delta * tint_scale(&ch) {
            CLASS_SUBJECT
        } else if key_distance2[i] <= opts.fringe_threshold * opts.fringe_threshold {
            CLASS_BLEND_IN_BAND
        } else {
            CLASS_BLEND_OUT_OF_BAND
        };
    }
    for i in 0..n {
        if keyed_mask[i] {
            data[i * 4] = 0;
            data[i * 4 + 1] = 0;
            data[i * 4 + 2] = 0;
            data[i * 4 + 3] = 0;
        }
    }
    stats.keyed_px = keyed_mask.iter().filter(|&&k| k).count();

    // key_tint of the painted colour (the fringe was blended with what was
    // actually painted) — zero means the unmix/spill passes switch off.
    let painted_ch = key_channel_split(chroma_key); // channel split stays a declared-key property
    let key_tint_x = tint_x(&painted_key, &painted_ch);
    let scale = tint_scale(&painted_ch);
    let max_reach = if key_tint_x > 0 { opts.unmix_reach.min(DEPTH_UNSEEN - 1) } else { 0 };

    // Chebyshev depth to the nearest keyed-out pixel — outer background and
    // interior holes alike; the walk is not blocked by subject pixels.
    let mut depths: Vec<i64> = vec![DEPTH_UNSEEN; n];
    {
        let mut reached = keyed_mask.clone();
        for i in 0..n {
            if reached[i] {
                depths[i] = 0;
            }
        }
        let mut frontier = keyed_mask.clone();
        let mut depth = 0i64;
        while frontier.iter().any(|&f| f) && depth < max_reach {
            depth += 1;
            let grown = grow_chebyshev(&frontier, w, h);
            frontier = grown
                .iter()
                .zip(reached.iter())
                .map(|(g, r)| *g && !r)
                .collect();
            for i in 0..n {
                if frontier[i] {
                    depths[i] = depth;
                    reached[i] = true;
                }
            }
        }
    }

    // Soft-alpha unmix: out-of-band blends always, in-band blends only within
    // the AA band nearest the key (depth ≤2). Deeper key-tinted material stays
    // byte-identical (v1.10.1 guardrail).
    if key_tint_x > 0 && opts.unmix_reach > 0 {
        let reach = opts.unmix_reach.min(DEPTH_UNSEEN - 1);
        let mut unmixed = 0usize;
        for i in 0..n {
            let in_reach = depths[i] > 0 && depths[i] <= reach;
            let unmixable = in_reach
                && (((classes[i] == CLASS_BLEND_IN_BAND) && (depths[i] <= IN_BAND_UNMIX_KEY_DEPTH))
                    || (classes[i] == CLASS_BLEND_OUT_OF_BAND));
            if !unmixable {
                continue;
            }
            let color = pixel_rgb(data, w, i / w, i % w);
            let a = data[i * 4 + 3];
            let out = unmix_key_blend(color, a, painted_key, key_tint_x, tint_x(&color, &painted_ch));
            data[i * 4] = out[0];
            data[i * 4 + 1] = out[1];
            data[i * 4 + 2] = out[2];
            data[i * 4 + 3] = out[3];
            unmixed += 1;
        }
        stats.unmixed_px = unmixed;
    }

    // Trapped-spill despill — re-scored on the *current* colors: the unmix
    // pass above rewrote part of the image, and a pixel it despilled is no
    // longer a spill candidate (판정과 처치가 같은 막대를 읽는다).
    if key_tint_x > 0 && stats.keyed_px > 0 {
        let subject_count = n - stats.keyed_px;
        // spill_limit = max(32, round(subject × 0.5%)) — half-up integer round.
        let spill_limit = std::cmp::max(SPILL_CLUSTER_FLOOR, (subject_count as i64 * 5 + 500) / 1000);
        let candidate_bar = std::cmp::min(
            opts.fringe_delta * scale,
            opts.spill_min_tint * scale,
        );
        let current_tint: Vec<i64> = (0..n).map(|i| tint_x(&pixel_rgb(data, w, i / w, i % w), &painted_ch)).collect();
        let candidate: Vec<bool> = (0..n)
            .map(|i| data[i * 4 + 3] != 0 && current_tint[i] >= candidate_bar)
            .collect();
        let mut visited = vec![false; n];
        let mut despilled = 0usize;
        for start in 0..n {
            if !candidate[start] || visited[start] {
                continue;
            }
            // 8-connected flood over candidates
            let mut cluster: Vec<usize> = Vec::new();
            let mut stack = vec![start];
            visited[start] = true;
            let (x0, y0) = (start % w, start / w);
            let _ = (x0, y0);
            while let Some(index) = stack.pop() {
                cluster.push(index);
                let x = index % w;
                let y = index / w;
                for dy in -1i64..=1 {
                    for dx in -1i64..=1 {
                        let nx = x as i64 + dx;
                        let ny = y as i64 + dy;
                        if nx < 0 || ny < 0 || nx >= w as i64 || ny >= h as i64 {
                            continue;
                        }
                        let neighbor = (ny as usize) * w + nx as usize;
                        if candidate[neighbor] && !visited[neighbor] {
                            visited[neighbor] = true;
                            stack.push(neighbor);
                        }
                    }
                }
            }
            if cluster.len() as i64 > spill_limit {
                continue;
            }
            let strongest = cluster.iter().map(|&i| current_tint[i]).max().unwrap_or(0);
            if strongest <= opts.spill_min_tint * scale {
                continue;
            }
            for &index in &cluster {
                let color = pixel_rgb(data, w, index / w, index % w);
                let (coverage, out_rgb) =
                    despill_color(color, painted_key, key_tint_x, current_tint[index]);
                if coverage > 0.0 {
                    data[index * 4] = out_rgb[0];
                    data[index * 4 + 1] = out_rgb[1];
                    data[index * 4 + 2] = out_rgb[2];
                    // alpha kept — spill sits inside opaque subject; partial
                    // alpha here would punch pinholes through the sprite.
                    despilled += 1;
                }
            }
        }
        stats.despilled_px = despilled;
    }
    let _ = (keyed_channels, unkeyed_channels);
}

/// AC#2 haze audit: opaque pixels within 2px of transparency still carrying
/// visible key tint (tint > spill bar). Split by correctability —
/// `correctable` (tint below the painted key's own: the unmix/despill solve
/// could and should have removed it — the 헤이즈 the card refuses) vs
/// `overkey` (tint at or above the painted key: brighter-than-key subject
/// material the spill pass deliberately leaves — solving it would give
/// coverage ≤ 0, i.e. "not spill" by the reference's own judgment).
fn haze_audit(data: &[u8], w: usize, h: usize, chroma_key: Rgb, painted_key: Rgb) -> (usize, usize) {
    let n = w * h;
    let ch = key_channel_split(chroma_key);
    let transparent: Vec<bool> = (0..n).map(|i| data[i * 4 + 3] == 0).collect();
    let near = grow_chebyshev(&transparent, w, h);
    let key_tint_x = tint_x(&painted_key, &ch);
    let mut correctable = 0usize;
    let mut overkey = 0usize;
    for i in 0..n {
        if transparent[i] || data[i * 4 + 3] == 0 || !near[i] {
            continue;
        }
        let tx = tint_x(&pixel_rgb(data, w, i / w, i % w), &ch);
        if tx <= SPILL_MIN_TINT * tint_scale(&ch) {
            continue;
        }
        if key_tint_x > 0 && tx < key_tint_x {
            correctable += 1;
        } else {
            overkey += 1;
        }
    }
    (correctable, overkey)
}

/// Full pipeline: HD generation PNG bytes → chroma matte → alpha PNG bytes.
/// Errors on a painted checkerboard (keyed before it becomes garbage) and on
/// undecodable input.
pub fn remove_background(png_bytes: &[u8]) -> Result<(Vec<u8>, MatteStats), String> {
    remove_background_with(png_bytes, &MatteOptions::default())
}

pub fn remove_background_with(
    png_bytes: &[u8],
    opts: &MatteOptions,
) -> Result<(Vec<u8>, MatteStats), String> {
    let img = image::load_from_memory(png_bytes).map_err(|e| format!("decode failed: {e}"))?;
    let rgba = img.to_rgba8();
    let (w, h) = (rgba.width() as usize, rgba.height() as usize);
    let mut data = rgba.into_raw();
    let mut stats = MatteStats::default();

    // ⑤ painted checkerboard → refuse BEFORE keying (노트 ②: 키잉 전 거부)
    if let Some(square) = painted_checkerboard(&data, w, h) {
        stats.checkerboard_square_px = Some(square);
        return Err(format!(
            "painted transparency checkerboard detected ({square}px squares) — the model painted \
             the editor's transparency pattern instead of a chroma background; 크로마키 전 거부"
        ));
    }

    // ⑥ native alpha gate: alpha-0 ≥5% && border ≥50% → chroma skipped.
    let (native, zero_pct, border_pct) = native_alpha_gate(&data, w, h);
    stats.native_alpha = native;
    stats.native_alpha_zero_pct = zero_pct;
    stats.native_alpha_border_zero_pct = border_pct;
    if native {
        let (input_scrubbed, total_scrubbed) = scrub_transparent(&mut data, w * h);
        stats.scrubbed_input = input_scrubbed;
        stats.scrubbed_total = total_scrubbed;
        let png = encode_png(&data, w, h)?;
        return Ok((png, stats));
    }

    // ① key selection: material hue table + 2-stage safety scoring.
    let choice = choose_chroma_key(&data, w, h);
    stats.key_selection = Some(choice.selection.clone());
    stats.key_unsafe_warning = choice.warned;
    let chroma_key = choice.rgb;
    stats.key = Some(chroma_key);

    // painted background detection on the borders.
    let ch = key_channel_split(chroma_key);
    let painted = detect_background_key(&data, w, h, chroma_key, opts.key_threshold, &ch);
    if painted != chroma_key {
        stats.painted_key = Some(painted);
    }

    // ②③④ the three passes + ⑦ scrub.
    matte_passes(&mut data, w, h, chroma_key, painted, opts, &mut stats);
    let (input_scrubbed, total_scrubbed) = scrub_transparent(&mut data, w * h);
    stats.scrubbed_input = input_scrubbed;
    stats.scrubbed_total = total_scrubbed;

    let png = encode_png(&data, w, h)?;
    Ok((png, stats))
}

/// Report shape for the Review screen (M2) — pixels + evidence.
#[derive(Debug, Clone, Serialize)]
pub struct MatteReport {
    pub png_base64: String,
    pub stats: MatteStats,
    /// AC#2: correctable edge haze (must be 0).
    pub haze_px: usize,
    /// Brighter-than-key subject pixels beside transparency — material by the
    /// reference's own coverage judgment, reported, never corrected.
    pub haze_overkey_px: usize,
}

/// The command-facing variant: PNG in → alpha PNG + stats (+ haze audit)
/// out, everything base64 for the IPC bridge.
pub fn remove_background_report(png_bytes: &[u8]) -> Result<MatteReport, String> {
    use base64::Engine;
    let (png, stats) = remove_background(png_bytes)?;
    let decoded = image::load_from_memory(&png).map_err(|e| format!("re-decode failed: {e}"))?;
    let (w, h) = (decoded.width() as usize, decoded.height() as usize);
    let rgba = decoded.to_rgba8().into_raw();
    let key = stats.key.unwrap_or([0, 255, 0]);
    let painted = stats.painted_key.unwrap_or(key);
    let (haze_correctable, haze_overkey) = haze_audit(&rgba, w, h, key, painted);
    Ok(MatteReport {
        png_base64: base64::engine::general_purpose::STANDARD.encode(&png),
        stats,
        haze_px: haze_correctable,
        haze_overkey_px: haze_overkey,
    })
}

pub(crate) fn encode_png(rgba: &[u8], w: usize, h: usize) -> Result<Vec<u8>, String> {
    let img = image::RgbaImage::from_raw(w as u32, h as u32, rgba.to_vec())
        .ok_or_else(|| "buffer size mismatch".to_string())?;
    let mut out = std::io::Cursor::new(Vec::new());
    img.write_to(&mut out, image::ImageFormat::Png)
        .map_err(|e| format!("encode failed: {e}"))?;
    Ok(out.into_inner())
}

// --- HD 방향 컷용 가장자리 홍수 매트 ---------------------------------------------

/// [2차 라이브 실측 정정 2026-12-12, 결함: 유령 잔존] HD 방향 컷 배경 제거 —
/// **가장자리 홍수 채우기(근원=테두리)**. 모델이 요청한 비비드 초록 대신 옅은
/// 세이지 그린 그라데이션을 그리면 엄격한 초록 키(G≥64·min(R,B)<64)가 배경을
/// 못 걸렀다 — 배경이 남아 유령 스프라이트가 배경 성분과 이어졌고(또는 알파
/// 분리 전이라) 프루닝이 무력해졌다. 키 색 단일 매칭은 이 설치의 생성 배경
/// (그라데이션·변주)에 원래 부적합하다. M3에서 채택된 chroma_border_flood
/// 기계(근원=테두리, 배경 연결 성분 홍수)를 재사용하되 술어를 greenish
/// (g가 r·b보다 우세)로 완화하고 국소 유사색 확장으로 그라데이션을 따라간다.
/// 소재 **내부** 크로마 소재(녹색 망토)는 외곽선에 막혀 홍수가 도달하지 못한다
/// (chroma_border_flood와 같은 성질). 한계: 테두리에 닿은 그린 계열 소재는
/// 배경과 함께 제거될 수 있다(근원=테두리 방식의 본질적 한계).
/// 순서 계약: 매트(알파 분리) → prune_detached_blobs → 조립 — 매트가 배경을
/// 알파 0으로 분리해야 유령이 분리 성분이 되어 프루닝이 작동한다.
/// [존치 — 3차 판정 전환 2026-12-12] HD 생성 단계에서는 매트를 전부 생략한다
/// (원본 보존 — 홍수 술어가 냉회색 갑옷까지 먹은 3차 실측). 본 기계·단위 시험은
/// 내보내기 축소 단계(카드 '내보내기 축소 규격')가 실제 최종 물건 기준으로
/// 재사용·튜닝한다 — **삭제 금지**. 2회 실측 교훈(술어 완화가 갑옷을 먹음·
/// Δ²≤400 과도)도 그쪽 카드 지시서에 반영되어 있다.
#[allow(dead_code)]
pub fn remove_background_flood(png_bytes: &[u8]) -> Result<(Vec<u8>, MatteStats), String> {
    let img = image::load_from_memory(png_bytes).map_err(|e| format!("decode failed: {e}"))?;
    let rgba = img.to_rgba8();
    let (w, h) = (rgba.width() as usize, rgba.height() as usize);
    let mut data = rgba.into_raw();
    let mut stats = MatteStats::default();

    // painted checkerboard → refuse BEFORE keying (remove_background와 같은 계약)
    if let Some(square) = painted_checkerboard(&data, w, h) {
        stats.checkerboard_square_px = Some(square);
        return Err(format!(
            "painted transparency checkerboard detected ({square}px squares) — the model painted \
             the editor's transparency pattern instead of a chroma background; 크로마키 전 거부"
        ));
    }

    // native alpha gate — 이미 투명 배경이면 홍수 없이 통과 (chroma 생략 계약 동일)
    let (native, zero_pct, border_pct) = native_alpha_gate(&data, w, h);
    stats.native_alpha = native;
    stats.native_alpha_zero_pct = zero_pct;
    stats.native_alpha_border_zero_pct = border_pct;
    if native {
        let (input_scrubbed, total_scrubbed) = scrub_transparent(&mut data, w * h);
        stats.scrubbed_input = input_scrubbed;
        stats.scrubbed_total = total_scrubbed;
        let png = encode_png(&data, w, h)?;
        return Ok((png, stats));
    }

    // 증거 기록 — 제거 대상 배경의 추정색(경계 모드색; 없으면 관례 초록).
    let key = border_mode_colour(&data, w, h).unwrap_or([0, 255, 0]);
    stats.key = Some(key);
    stats.key_selection = Some("flood:border-greenish".to_string());

    let mask = border_flood_greenish(&data, w, h);
    let keyed = mask.iter().filter(|&&m| m).count();
    stats.keyed_px = keyed;
    // 배경 비율 안전장치(조용한 누락 금지) — 홍수가 불투명 픽셀의 5% 미만만
    // 걷었으면 매트 실패 의심: 배경이 남아 프루닝이 무력해진다는 신호다. 흐름은
    // 막지 않는다(기록 전용 — 경고는 stats.key_unsafe_warning으로 남는다).
    let opaque = data.chunks_exact(4).filter(|p| p[3] != 0).count();
    if opaque > 0 && keyed * 20 < opaque {
        stats.key_unsafe_warning = true;
    }
    for (i, m) in mask.iter().enumerate() {
        if *m {
            data[i * 4 + 3] = 0;
        }
    }
    let (input_scrubbed, total_scrubbed) = scrub_transparent(&mut data, w * h);
    stats.scrubbed_input = input_scrubbed;
    stats.scrubbed_total = total_scrubbed;
    let png = encode_png(&data, w, h)?;
    Ok((png, stats))
}

/// 명령 보고 변형 — remove_background_report와 같은 모양(IPC 브리지용).
/// [존치] remove_background_flood와 함께 내보내기 축소 단계 몫 — 삭제 금지.
#[allow(dead_code)]
pub fn remove_background_flood_report(png_bytes: &[u8]) -> Result<MatteReport, String> {
    use base64::Engine;
    let (png, stats) = remove_background_flood(png_bytes)?;
    let decoded = image::load_from_memory(&png).map_err(|e| format!("re-decode failed: {e}"))?;
    let (w, h) = (decoded.width() as usize, decoded.height() as usize);
    let rgba = decoded.to_rgba8().into_raw();
    // 홍수 경로는 디필 패스가 없다 — 헤이즈 감사는 추정 키 기준 기록 전용.
    let key = stats.key.unwrap_or([0, 255, 0]);
    let (haze_correctable, haze_overkey) = haze_audit(&rgba, w, h, key, key);
    Ok(MatteReport {
        png_base64: base64::engine::general_purpose::STANDARD.encode(&png),
        stats,
        haze_px: haze_correctable,
        haze_overkey_px: haze_overkey,
    })
}

/// 튜닝 홍수 매트 — 내보내기 축소 단계(카드 '내보내기 축소 규격')가 소비하는
/// 엔트리. 골격은 remove_background_flood와 같다(체커보드 거절 → 네이티브 알파
/// 게이트 → 경계 모드색 증거 → 홍수 마스크 → 알파 0 → 스크럽). 마스크만 튜닝
/// 경로다: 연쇄 허용폭 Δ²≤100, greenish 술어는 시드(테두리) 판정 전용 —
/// Case 72 3회 실측(Δ²≤400 확장+술어가 냉회색 갑옷을 먹음)의 처방 그대로.
/// key_selection으로 어떤 경로가 걸렸는지 manifest에 명시 기록된다(조용한
/// 누락 금지).
pub fn remove_background_flood_tuned(png_bytes: &[u8]) -> Result<(Vec<u8>, MatteStats), String> {
    let img = image::load_from_memory(png_bytes).map_err(|e| format!("decode failed: {e}"))?;
    let rgba = img.to_rgba8();
    let (w, h) = (rgba.width() as usize, rgba.height() as usize);
    let mut data = rgba.into_raw();
    let mut stats = MatteStats::default();

    if let Some(square) = painted_checkerboard(&data, w, h) {
        stats.checkerboard_square_px = Some(square);
        return Err(format!(
            "painted transparency checkerboard detected ({square}px squares) — the model painted \
             the editor's transparency pattern instead of a chroma background; 크로마키 전 거부"
        ));
    }

    let (native, zero_pct, border_pct) = native_alpha_gate(&data, w, h);
    stats.native_alpha = native;
    stats.native_alpha_zero_pct = zero_pct;
    stats.native_alpha_border_zero_pct = border_pct;
    if native {
        let (input_scrubbed, total_scrubbed) = scrub_transparent(&mut data, w * h);
        stats.scrubbed_input = input_scrubbed;
        stats.scrubbed_total = total_scrubbed;
        let png = encode_png(&data, w, h)?;
        return Ok((png, stats));
    }

    let key = border_mode_colour(&data, w, h).unwrap_or([0, 255, 0]);
    stats.key = Some(key);
    stats.key_selection = Some("flood-tuned:border-greenish-seed".to_string());

    let mask = border_flood(&data, w, h, 100, false);
    let keyed = mask.iter().filter(|&&m| m).count();
    stats.keyed_px = keyed;
    let opaque = data.chunks_exact(4).filter(|p| p[3] != 0).count();
    if opaque > 0 && keyed * 20 < opaque {
        stats.key_unsafe_warning = true;
    }
    for (i, m) in mask.iter().enumerate() {
        if *m {
            data[i * 4 + 3] = 0;
        }
    }
    let (input_scrubbed, total_scrubbed) = scrub_transparent(&mut data, w * h);
    stats.scrubbed_input = input_scrubbed;
    stats.scrubbed_total = total_scrubbed;
    let png = encode_png(&data, w, h)?;
    Ok((png, stats))
}

/// greenish 술어 — g가 r·b보다 우세하다. 세이지 그린 그라데이션(옅은 변주
/// 포함)을 담고, 중립색·피부톤·은색 갑옷은 가린다: 2g ≥ r+b+20.
fn greenish(c: &Rgb) -> bool {
    let (r, g, b) = (c[0] as i64, c[1] as i64, c[2] as i64);
    g >= r && g >= b && g * 2 >= r + b + 20
}

/// 가장자리 홍수 — 시드는 테두리의 greenish 픽셀, 확장은 greenish 이웃 또는
/// 직전 픽셀과 비슷한 색(4연결, 단계 Δ²≤400 — 부드러운 배경 그라데이션 추종).
/// chroma_border_flood의 골격(근원=테두리, 4연결 홍수)과 같다.
/// [존치 기계 — 3차 실측에서 배경은 걷지만 냉회색 갑옷까지 번져 먹은 경로.
/// 매개변수화만 남기고 행동은 그대로 보존한다 — 삭제 금지, 행동 변경 금지.]
fn border_flood_greenish(data: &[u8], w: usize, h: usize) -> Vec<bool> {
    border_flood(data, w, h, 400, true)
}

/// 홍수 마스크 본체 — 연쇄 허용폭(step_tol2)과 확장 중 술어 적용 여부를
/// 매개변수로 받는다. 시드는 항상 테두리의 greenish 판정(배경 색 가족의
/// 증거)이다.
/// [내보내기 축소 규격 2026-12-12 — Case 72 3회 실측 처방 반영]:
/// ①연쇄 허용폭 축소 — 실측(방향-1797085741897·1797084170467 배경 샘플)으로
/// 세이지 그라데이션의 인접 단계는 Δ²≤5 — 100이면 배경 추종에 충분하고, 갑옷
/// 내부 번짐(Δ²≤400 관측 결함)을 막는다. ②greenish 술어는 시드 판정 전용 —
/// 확장 중 술어는 은색 갑옷의 냉회색 음영을 먹었다(3차 실측: 각 행 상체
/// 파편만 잔존). 확장은 색 단계 유사성만 따른다.
fn border_flood(data: &[u8], w: usize, h: usize, step_tol2: i64, predicate_in_expansion: bool) -> Vec<bool> {
    let rgb = |i: usize| -> Rgb { data[i * 4..i * 4 + 3].try_into().unwrap() };
    let mut mask = vec![false; w * h];
    let mut queue = std::collections::VecDeque::new();
    for x in 0..w {
        for i in [x, (h - 1) * w + x] {
            if data[i * 4 + 3] != 0 && greenish(&rgb(i)) {
                mask[i] = true;
                queue.push_back(i);
            }
        }
    }
    for y in 0..h {
        for i in [y * w, y * w + w - 1] {
            if data[i * 4 + 3] != 0 && greenish(&rgb(i)) {
                mask[i] = true;
                queue.push_back(i);
            }
        }
    }
    while let Some(i) = queue.pop_front() {
        let cur = rgb(i);
        let x = i % w;
        let y = i / w;
        let consider = |j: usize, mask: &mut Vec<bool>, queue: &mut std::collections::VecDeque<usize>| {
            if mask[j] || data[j * 4 + 3] == 0 {
                return;
            }
            let c = rgb(j);
            if (predicate_in_expansion && greenish(&c)) || dist2(&c, cur) <= step_tol2 {
                mask[j] = true;
                queue.push_back(j);
            }
        };
        if x > 0 {
            consider(i - 1, &mut mask, &mut queue);
        }
        if x + 1 < w {
            consider(i + 1, &mut mask, &mut queue);
        }
        if y > 0 {
            consider(i - w, &mut mask, &mut queue);
        }
        if y + 1 < h {
            consider(i + w, &mut mask, &mut queue);
        }
    }
    mask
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

    // --- channel split & family rules ---

    #[test]
    fn channel_split_matches_key_geometry() {
        let green = key_channel_split([0, 255, 0]);
        assert_eq!(green.keyed_n, 1);
        assert_eq!(green.keyed[0], 1); // G keyed
        assert_eq!(green.unkeyed_n, 2); // R, B dark
        let magenta = key_channel_split([255, 0, 255]);
        assert_eq!(magenta.keyed_n, 2); // R, B keyed
        assert_eq!(magenta.unkeyed_n, 1); // G dark
        let grey = key_channel_split([128, 128, 128]);
        assert_eq!(grey.keyed_n, 0, "degenerate key has no tint axis");
    }

    #[test]
    fn border_rule_admits_painted_keys_and_refuses_subject_lookalikes() {
        let ch = key_channel_split([255, 0, 255]); // magenta
        // Grok paints #FF00FF as (216,46,147) — border candidate, not family.
        assert!(is_border_key_candidate(&[216, 46, 147], &ch, false));
        assert!(!is_key_family(&[216, 46, 147], &ch));
        // Hot pink / purple are SUBJECT colours (lit green = magenta's unkeyed).
        assert!(!is_border_key_candidate(&[250, 77, 150], &ch, true));
        assert!(!is_key_family(&[213, 112, 246], &ch));
        // ivory and cyan are never magenta candidates.
        assert!(!is_border_key_candidate(&[248, 247, 242], &ch, true));
        assert!(!is_border_key_candidate(&[0, 255, 255], &ch, true));

        let green = key_channel_split([0, 255, 0]);
        // (8,162,24) — the measured painted green — is family.
        assert!(is_key_family(&[8, 162, 24], &green));
        // Studio green (0,177,64) leans toward cyan: only the lean admits it.
        assert!(is_border_key_candidate(&[0, 177, 64], &green, true));
        assert!(!is_border_key_candidate(&[0, 177, 64], &green, false));
        assert!(painted_key_leans([0, 177, 64], &green));
        // The measured painted green does not lean.
        assert!(!painted_key_leans([8, 162, 24], &green));
        // Magenta never leans (one unkeyed channel).
        assert!(!painted_key_leans([216, 46, 147], &ch));
        // cyan exactly at the midpoint (0,200,100): blue is half of green — refused.
        assert!(!is_border_key_candidate(&[0, 200, 100], &green, true));
    }

    // --- painted key detection ---

    #[test]
    fn detect_background_key_reads_the_painted_colour() {
        let (w, h) = (64usize, 64usize);
        let mut data = solid(w, h, [8, 162, 24, 255]); // painted green everywhere
        let subject: [[u8; 3]; 4] = [[200, 30, 40], [198, 32, 44], [202, 28, 36], [199, 31, 42]];
        for y in 24..40 {
            for x in 24..40 {
                let c = subject[((y - 24) / 4 + (x - 24) / 4) % 4];
                put(&mut data, w, x, y, [c[0], c[1], c[2], 255]);
            }
        }
        let ch = key_channel_split([0, 255, 0]);
        let painted = detect_background_key(&data, w, h, [0, 255, 0], DEFAULT_KEY_THRESHOLD, &ch);
        let mean = |c: usize| {
            let mut s = 0i64;
            for y in 0..h {
                for x in 0..w {
                    if !(24..40).contains(&y) || !(24..40).contains(&x) {
                        s += data[(y * w + x) * 4 + c] as i64;
                    }
                }
            }
            s
        };
        let _ = mean;
        // The detection must leave the declared key for the painted colour.
        assert_ne!(painted, [0, 255, 0], "painted colour must be detected: {painted:?}");
        // And it must be in the painted family: green-dominant, dark R/B.
        assert!(painted[1] > 100 && painted[0] < 64 && painted[2] < 100, "{painted:?}");
    }

    #[test]
    fn detect_background_key_falls_back_to_declared_key_on_exact_key() {
        let (w, h) = (64usize, 64usize);
        let data = solid(w, h, [0, 255, 0, 255]);
        let ch = key_channel_split([0, 255, 0]);
        let painted = detect_background_key(&data, w, h, [0, 255, 0], DEFAULT_KEY_THRESHOLD, &ch);
        assert_eq!(painted, [0, 255, 0], "exact-key background keeps the declared key");
    }

    // --- checkerboard gate ---

    #[test]
    fn painted_checkerboard_is_detected_and_refused() {
        let (w, h) = (48usize, 48usize);
        let mut data = vec![0u8; w * h * 4];
        // 6px squares: a 48px line holds 8 runs (internal runs 6 ≥ CHECKER_MIN_RUNS).
        let sq = 6usize;
        for y in 0..h {
            for x in 0..w {
                let grey = ((x / sq) + (y / sq)) % 2 == 0;
                let v = if grey { 128u8 } else { 255u8 };
                put(&mut data, w, x, y, [v, v, v, 255]);
            }
        }
        let square = painted_checkerboard(&data, w, h);
        assert!(square.is_some(), "painted checkerboard must be detected");
        assert_eq!(square.unwrap(), sq as i64);
        let result = remove_background(&encode_for_test(&data, w, h));
        assert!(result.is_err(), "checkerboard must be refused before keying");
        assert!(result.unwrap_err().contains("checkerboard"));
    }

    #[test]
    fn plain_green_background_is_not_a_checkerboard() {
        let (w, h) = (48usize, 48usize);
        let data = solid(w, h, [8, 162, 24, 255]);
        assert!(painted_checkerboard(&data, w, h).is_none());
    }

    // --- native alpha gate ---

    #[test]
    fn native_alpha_gate_skips_chroma() {
        let (w, h) = (40usize, 40usize);
        let mut data = vec![0u8; w * h * 4];
        // fully transparent green everywhere (native alpha from the generator)
        for i in 0..w * h {
            put(&mut data, w, i % w, i / w, [8, 162, 24, 0]);
        }
        // opaque subject square in the middle (below the 5%-of-total alpha-0 bar
        // would fail, so keep the transparent share well above 5%: it is 100%−subject)
        for y in 16..24 {
            for x in 16..24 {
                put(&mut data, w, x, y, [200, 30, 40, 255]);
            }
        }
        let png = encode_for_test(&data, w, h);
        let (out_png, stats) = remove_background(&png).expect("native alpha path must succeed");
        assert!(stats.native_alpha, "alpha-0 ≥5% && border ≥50% must skip chroma");
        assert!(stats.native_alpha_zero_pct >= 5);
        assert!(stats.native_alpha_border_zero_pct >= 50);
        // chroma was skipped: the subject pixels are untouched.
        let out = decode(&out_png, w, h);
        assert_eq!(get(&out, w, 20, 20), [200, 30, 40, 255]);
        // transparent pixels scrubbed to black RGB.
        assert_eq!(get(&out, w, 0, 0), [0, 0, 0, 0]);
        assert_eq!(stats.scrubbed_total, w * h - 64);
    }

    // --- three passes on a synthetic scene ---

    /// 64×64: painted green (8,162,24) background, 20×20 red subject, one
    /// 50% blend column on its right edge, a 3×3 green spill pocket inside,
    /// and one alpha-0 pixel with RGB residue (scrub evidence).
    fn synthetic_scene() -> (Vec<u8>, usize, usize) {
        let (w, h) = (64usize, 64usize);
        let mut data = solid(w, h, [8, 162, 24, 255]);
        for y in 20..40 {
            for x in 20..40 {
                put(&mut data, w, x, y, [200, 30, 40, 255]);
            }
        }
        // antialiased right edge: 50% blend of red subject + painted key
        for y in 20..40 {
            put(&mut data, w, 40, y, [104, 96, 32, 255]);
        }
        // trapped spill pocket inside the subject (3×3 of key-tinted green)
        for y in 28..31 {
            for x in 26..29 {
                put(&mut data, w, x, y, [60, 140, 60, 255]);
            }
        }
        // an already-transparent pixel that carries RGB residue
        put(&mut data, w, 2, 2, [8, 162, 24, 0]);
        (data, w, h)
    }

    fn encode_for_test(data: &[u8], w: usize, h: usize) -> Vec<u8> {
        let img = image::RgbaImage::from_raw(w as u32, h as u32, data.to_vec()).unwrap();
        let mut out = std::io::Cursor::new(Vec::new());
        img.write_to(&mut out, image::ImageFormat::Png).unwrap();
        out.into_inner()
    }

    fn decode(png: &[u8], _w: usize, _h: usize) -> Vec<u8> {
        image::load_from_memory(png).unwrap().to_rgba8().into_raw()
    }

    #[test]
    fn three_passes_separate_subject_from_background() {
        let (data, w, h) = synthetic_scene();
        let png = encode_for_test(&data, w, h);
        let (out_png, stats) = remove_background(&png).expect("matte must succeed");

        // painted key detected from the borders.
        assert_eq!(stats.painted_key, Some([8, 162, 24]));

        let out = decode(&out_png, w, h);
        // ① background keyed out: alpha 0, RGB cleared (no halo).
        let bg = get(&out, w, 5, 5);
        assert_eq!(bg, [0, 0, 0, 0], "background must be fully keyed: {bg:?}");
        // ① subject interior survives byte-identical (untouched by design).
        let core = get(&out, w, 25, 25);
        assert_eq!(core, [200, 30, 40, 255], "untouched subject stays byte-identical");
        // ② the blend column unmixed: partial alpha, despilled toward red.
        let blend = get(&out, w, 40, 25);
        assert!(
            0 < blend[3] && blend[3] < 255,
            "AA blend must become partial alpha: {blend:?}"
        );
        assert!(blend[0] > blend[1], "despilled red-dominant: {blend:?}");
        assert_eq!(stats.unmixed_px, 20, "the 20px blend column");
        // ④ the spill pocket is despilled in place, alpha kept.
        let spill = get(&out, w, 27, 29);
        assert_eq!(spill[3], 255, "spill keeps alpha (no pinholes)");
        assert!(
            spill[0] > 60 && spill[1] < 140,
            "spill pixel must lose the green cast: {spill:?}"
        );
        assert!(stats.despilled_px > 0);
        // ⑦ the residue pixel: the hard cut keyed it (alpha-0 input is keyed
        // by contract) and its RGB was cleared — the scrubbed_input count only
        // grows on the native-alpha path, where residue survives the passes.
        assert_eq!(get(&out, w, 2, 2), [0, 0, 0, 0]);
        assert_eq!(stats.scrubbed_input, 0, "keyed pixels were already cleared");
        // AC#2: no haze — no opaque pixel near transparency carries visible tint.
        let key = stats.key.unwrap_or([0, 255, 0]);
        let painted = stats.painted_key.unwrap_or(key);
        assert_eq!(haze_audit(&out, w, h, key, painted).0, 0, "edge haze must be gone");
    }

    #[test]
    fn class_order_keyed_wins_over_fringe() {
        // A pixel inside the key ball that is also strongly tinted: keyed wins
        // (np.select condlist order = if/elif order).
        let (w, h) = (16usize, 16usize);
        let mut data = solid(w, h, [0, 255, 0, 255]);
        put(&mut data, w, 8, 8, [40, 220, 30, 255]); // tinted AND within 96 of pure green
        let opts = MatteOptions::default();
        let mut stats = MatteStats::default();
        let ch = key_channel_split([0, 255, 0]);
        let painted = detect_background_key(&data, w, h, [0, 255, 0], opts.key_threshold, &ch);
        matte_passes(&mut data, w, h, [0, 255, 0], painted, &opts, &mut stats);
        assert_eq!(get(&data, w, 8, 8), [0, 0, 0, 0], "keyed beats fringe");
        let _ = ch;
    }

    #[test]
    fn in_band_blend_below_depth_two_only() {
        // in-band blends deeper than depth 2 must stay byte-identical
        // (v1.10.1 guardrail), out-of-band blends unmix to reach 4.
        let (w, h) = (48usize, 48usize);
        let mut data = solid(w, h, [0, 255, 0, 255]);
        // a tinted-but-not-keyed pixel 3px from the keyed region (in-band, deep)
        for y in 0..h {
            put(&mut data, w, 40, y, [30, 200, 20, 255]); // tinted, within 180 of key
        }
        let opts = MatteOptions::default();
        let mut stats = MatteStats::default();
        let ch = key_channel_split([0, 255, 0]);
        let painted = detect_background_key(&data, w, h, [0, 255, 0], opts.key_threshold, &ch);
        matte_passes(&mut data, w, h, [0, 255, 0], painted, &opts, &mut stats);
        // depth from the keyed background (x<40 all keyed) is 1 → it DOES unmix
        // (within depth 2). Assert the documented behaviour for depth 1: unmixed.
        let px = get(&data, w, 40, 24);
        assert!(px[3] < 255, "in-band blend at depth 1 unmixes: {px:?}");
        let _ = ch;
    }

    #[test]
    fn large_green_material_inside_subject_is_not_despilled() {
        // A key-tinted region LARGER than the spill limit is intentional
        // material (hot-pink seed packet analogue) and stays untouched.
        let (w, h) = (64usize, 64usize);
        let mut data = solid(w, h, [8, 162, 24, 255]);
        // subject: big red square 30×30 (900 px)
        for y in 16..46 {
            for x in 16..46 {
                put(&mut data, w, x, y, [200, 30, 40, 255]);
            }
        }
        // a 16×16 green pocket inside it (256 px > 0.5% of 824 subject px)
        for y in 24..40 {
            for x in 24..40 {
                put(&mut data, w, x, y, [60, 140, 60, 255]);
            }
        }
        let png = encode_for_test(&data, w, h);
        let (_, stats) = remove_background(&png).expect("matte must succeed");
        assert_eq!(stats.despilled_px, 0, "large key-tinted material stays untouched");
    }

    #[test]
    fn key_selection_follows_material_hue() {
        let (w, h) = (32usize, 32usize);
        // red subject on a painted green background → green key preferred.
        let mut data = solid(w, h, [8, 162, 24, 255]);
        for y in 8..24 {
            for x in 8..24 {
                put(&mut data, w, x, y, [180, 30, 40, 255]);
            }
        }
        let choice = choose_chroma_key(&data, w, h);
        assert_eq!(choice.rgb, [0, 255, 0], "red-family material prefers green: {choice:?}");
        assert_eq!(choice.selection, "material_preference_safe");

        // green subject on magenta → magenta key preferred.
        let mut data = solid(w, h, [216, 46, 147, 255]);
        for y in 8..24 {
            for x in 8..24 {
                put(&mut data, w, x, y, [40, 160, 70, 255]);
            }
        }
        let choice = choose_chroma_key(&data, w, h);
        assert_eq!(choice.rgb, [255, 0, 255], "green-family material prefers magenta: {choice:?}");

        // blue subject → cyan demoted below magenta/green.
        let mut data = solid(w, h, [8, 162, 24, 255]);
        for y in 8..24 {
            for x in 8..24 {
                put(&mut data, w, x, y, [40, 60, 200, 255]);
            }
        }
        let choice = choose_chroma_key(&data, w, h);
        assert_ne!(choice.rgb, [0, 255, 255], "blue material must avoid cyan: {choice:?}");
    }

    // --- real T1 output regression (green-screen literal) -------------------

    /// The fixture is a real SDXL generation (T1 template appends "pure green
    /// screen background" to the prompt): painted-key + unmix + spill against
    /// production bytes, no synthetic idealisation.
    #[test]
    fn real_t1_output_separates_background_without_haze() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/t1_green_fixture.png");
        let png = std::fs::read(&path).expect("fixture must exist — copy a T1 green output");
        let (out_png, stats) = remove_background(&png).expect("matte must succeed");
        let decoded = image::load_from_memory(&png).unwrap().to_rgba8();
        let (w, h) = (decoded.width() as usize, decoded.height() as usize);
        let out = decode(&out_png, w, h);

        // AC#1: a large share of the background became transparent.
        let transparent = (0..w * h).filter(|&i| out[i * 4 + 3] == 0).count();
        let share_pct = transparent * 100 / (w * h);
        assert!(
            (15..=90).contains(&share_pct),
            "background must separate (transparent {share_pct}%)"
        );
        // AC#2: no haze — opaque pixels near transparency carry no CORRECTABLE
        // key tint (brighter-than-key material is reported, never corrected).
        let key = stats.key.unwrap_or([0, 255, 0]);
        let painted = stats.painted_key.unwrap_or(key);
        let (haze, overkey) = haze_audit(&out, w, h, key, painted);
        assert_eq!(haze, 0, "correctable edge haze must be gone (overkey {overkey})");
        // ⑦ scrub: every transparent pixel is black-backed.
        for i in 0..w * h {
            if out[i * 4 + 3] == 0 {
                assert_eq!(
                    [out[i * 4], out[i * 4 + 1], out[i * 4 + 2]],
                    [0, 0, 0],
                    "transparent pixel at {} carries RGB residue",
                    i
                );
            }
        }
        // The subject survived: some opaque material with non-key colour.
        let opaque_colored = (0..w * h)
            .filter(|&i| {
                out[i * 4 + 3] == 255
                    && {
                        let p = pixel_rgb(&out, w, i / w, i % w);
                        !(p[1] > 150 && p[0] < 100 && p[2] < 100)
                    }
            })
            .count();
        assert!(opaque_colored > 0, "subject material must survive");
    }

    /// [2차 라이브 실측 정정 2026-12-12] 세이지 그린 그라데이션 배경 + 주 피사체
    /// + 작은 분리 유령 2기 — 엄격 초록 키는 못 거르는 배경을 홍수 매트가 걷어내고
    /// (매트→알파 분리), prune_detached_blobs가 유령 2기를 잘라낸다(매트→prune
    /// 사슬 단언 — 순서 계약: 알파 분리가 먼저 와야 유령이 분리 성분이 된다).
    #[test]
    fn flood_matte_removes_sage_gradient_and_prune_removes_ghosts() {
        use base64::Engine;
        let (w, h) = (256usize, 256usize);
        let mut img = image::RgbaImage::new(w as u32, h as u32);
        for (x, y, p) in img.enumerate_pixels_mut() {
            // 세이지 그라데이션 — 대각선 리프트(라이브 실측: 옅은 세이지, 엄격 키
            // 술어 G≥64·min(R,B)<64를 만족하지 않는다: min(R,B)=150+ ≥ 64).
            let lift = ((x + y) % 48) as u8;
            let in_subject = (64..192).contains(&x) && (64..192).contains(&y);
            *p = if in_subject {
                image::Rgba([x as u8, 60, y as u8, 255]) // 은색 갑옷 대용 — 비그린
            } else {
                image::Rgba([140 + lift, 170 + lift, 140 + lift, 255])
            };
        }
        // 유령 2기 — 구석 작은 기사(투구+아머, 비그린) — 라이브 결함과 같은 형태.
        for (x0, y0) in [(8usize, 8usize), (230usize, 230usize)] {
            for y in y0..y0 + 12 {
                for x in x0..x0 + 12 {
                    img.put_pixel(x as u32, y as u32, image::Rgba([200, 30, 30, 255]));
                }
            }
        }
        let mut buf = std::io::Cursor::new(Vec::new());
        image::DynamicImage::ImageRgba8(img)
            .write_to(&mut buf, image::ImageFormat::Png)
            .unwrap();

        let report = remove_background_flood_report(&buf.into_inner()).unwrap();
        assert!(
            !report.stats.key_unsafe_warning,
            "홍수가 세이지 배경을 걷었으므로 경고가 없다: stats={:?}",
            report.stats
        );
        assert!(
            report.stats.keyed_px * 2 > w * h,
            "배경 절반이 이상 제거됐다: keyed={}",
            report.stats.keyed_px
        );
        let png_bytes = base64::engine::general_purpose::STANDARD
            .decode(&report.png_base64)
            .unwrap();
        let rgba = image::load_from_memory(&png_bytes)
            .unwrap()
            .to_rgba8()
            .into_raw();
        let at = |x: usize, y: usize| rgba[(y * w + x) * 4 + 3];
        assert_eq!(at(5, 128), 0, "배경(좌 변)은 알파 0");
        assert_eq!(at(128, 128), 255, "주 피사체는 보존");
        assert_eq!(at(14, 14), 255, "유령은 매트 단계에서 아직 살아 있다(비그린 — 분리 성분)");
        assert_eq!(at(236, 236), 255, "유령 2기도 살아 있다");

        // prune — 유령 2기가 분리 성분으로 잘려나간다(사슬 2단계).
        let mut out_rgba = rgba.clone();
        let removed = crate::pixel::prune_detached_blobs(&mut out_rgba, w, h, 1024);
        assert_eq!(removed, 2, "유령 정확히 2기가 잘린다: {removed}");
        assert_eq!(out_rgba[(14 * w + 14) * 4 + 3], 0, "유령 1기 제거");
        assert_eq!(out_rgba[(236 * w + 236) * 4 + 3], 0, "유령 2기 제거");
        assert_eq!(out_rgba[(128 * w + 128) * 4 + 3], 255, "주 피사체 보존");
    }

    /// 배경 비율 안전장치(조용한 누락 금지) — 그린 배경이 전혀 없는 이미지는
    /// 홍수가 거의 못 걷어 key_unsafe_warning이 켜진다(기록 전용 — 흐름은 막지
    /// 않는다: 매트 실패를 조용히 지나치지 않게 하는 신호).
    #[test]
    fn flood_matte_warns_when_no_green_background() {
        use base64::Engine;
        let (w, h) = (64usize, 64usize);
        let mut img = image::RgbaImage::new(w as u32, h as u32);
        for (_, _, p) in img.enumerate_pixels_mut() {
            *p = image::Rgba([200, 200, 210, 255]); // 은색 전체 — 배경 없음
        }
        let mut buf = std::io::Cursor::new(Vec::new());
        image::DynamicImage::ImageRgba8(img)
            .write_to(&mut buf, image::ImageFormat::Png)
            .unwrap();
        let report = remove_background_flood_report(&buf.into_inner()).unwrap();
        assert!(
            report.stats.key_unsafe_warning,
            "제거 비율 5% 미만 → 경고 기록: stats={:?}",
            report.stats
        );
        // 주 피사체는 무사히 보존된다(과다키 없음).
        let png_bytes = base64::engine::general_purpose::STANDARD
            .decode(&report.png_base64)
            .unwrap();
        let rgba = image::load_from_memory(&png_bytes)
            .unwrap()
            .to_rgba8()
            .into_raw();
        assert_eq!(rgba[(32 * w + 32) * 4 + 3], 255);
    }

    // --- 튜닝 홍수(내보내기 축소 단계 몫 — Case 72 3회 실측 처방) ---

    /// 실제 생성 배경의 세이지 그라데이션 — 방향-1797085741897.png 좌변 열
    /// 샘플(y=0·512·1024·2048·3072): (115,132,125)·(121,139,133)·(113,144,134)·
    /// (105,129,118)·(75,92,84). 인접 단계 Δ²≤5(실측) — 합성은 이 앵커를 세로로
    /// 선형 보간해 같은 완만함을 만든다. 처방 검증: Δ²≤100 연쇄로 배경 전체를
    /// 걷고, 은색 갑옷의 냉회색(술어에 걸리지도·Δ²≤100으로 닿지도 않는 색)은
    /// 그대로 남는다(3차 실측 — 갑옷 파괴 회귀 방지).
    #[test]
    fn tuned_flood_removes_real_sage_gradient_and_keeps_cold_gray_armor() {
        let (w, h) = (256usize, 256usize);
        let anchors: [(usize, [i64; 3]); 5] = [
            (0, [115, 132, 125]),
            (h / 4, [121, 139, 133]),
            (h / 2, [113, 144, 134]),
            (3 * h / 4, [105, 129, 118]),
            (h - 1, [75, 92, 84]),
        ];
        let sage_at = |y: usize| -> [u8; 3] {
            // 앵커 사이 선형 보간 — 인접 행 단계 Δ²≤12(실측 ≤5와 같은 완만함).
            let mut seg = 0;
            while seg + 1 < anchors.len() && y > anchors[seg + 1].0 {
                seg += 1;
            }
            let (y0, c0) = anchors[seg];
            let (y1, c1) = anchors[(seg + 1).min(anchors.len() - 1)];
            let t = if y1 == y0 {
                0.0
            } else {
                (y - y0) as f64 / (y1 - y0) as f64
            };
            [
                (c0[0] as f64 + (c1[0] - c0[0]) as f64 * t).round() as u8,
                (c0[1] as f64 + (c1[1] - c0[1]) as f64 * t).round() as u8,
                (c0[2] as f64 + (c1[2] - c0[2]) as f64 * t).round() as u8,
            ]
        };
        let mut img = image::RgbaImage::new(w as u32, h as u32);
        for y in 0..h {
            let bg = sage_at(y);
            for x in 0..w {
                // 은색 갑옷 대용 — 냉회색(청색 우세) 음영 2종 + 붉은 깃털. 냉회색
                // 은 greenish가 아니고 배경과의 단계 Δ²>100 — 3차 실측 결함 경로
                // (술어 발화·Δ²≤400 번짐)를 둘 다 차단하는 색이다.
                let in_armor = (64..192).contains(&x) && (64..192).contains(&y);
                let in_plume = (120..136).contains(&x) && (56..72).contains(&y);
                let c = if in_plume {
                    [200u8, 30, 30]
                } else if in_armor {
                    if (x + y) % 8 == 0 {
                        [150u8, 160, 170] // 갑옷 음영(냉회색)
                    } else {
                        [168u8, 176, 182] // 은색 본체(냉회색)
                    }
                } else {
                    bg
                };
                img.put_pixel(x as u32, y as u32, image::Rgba([c[0], c[1], c[2], 255]));
            }
        }
        // 유령 2기 — 구석 작은 붉은 블록(비그린 — 시드가 못 붙는다).
        for (x0, y0) in [(8usize, 8usize), (236usize, 236usize)] {
            for y in y0..y0 + 12 {
                for x in x0..x0 + 12 {
                    img.put_pixel(x as u32, y as u32, image::Rgba([200, 30, 30, 255]));
                }
            }
        }
        let mut buf = std::io::Cursor::new(Vec::new());
        image::DynamicImage::ImageRgba8(img)
            .write_to(&mut buf, image::ImageFormat::Png)
            .unwrap();

        let (png, stats) = remove_background_flood_tuned(&buf.into_inner()).unwrap();
        assert_eq!(
            stats.key_selection.as_deref(),
            Some("flood-tuned:border-greenish-seed"),
            "튜닝 경로임이 기록된다: stats={:?}",
            stats
        );
        assert!(
            !stats.key_unsafe_warning,
            "세이지 배경 대부분이 걷어진다 — 저제거 경고 없음: stats={:?}",
            stats
        );
        let rgba = image::load_from_memory(&png).unwrap().to_rgba8().into_raw();
        let at = |x: usize, y: usize| rgba[(y * w + x) * 4 + 3];
        assert_eq!(at(2, 128), 0, "배경(좌 변 세이지)은 알파 0");
        assert_eq!(at(128, 2), 0, "배경(상단 세이지)도 알파 0");
        assert_eq!(at(100, 100), 255, "은색 갑옷 본체는 보존(냉회색 — 3차 실측 회귀)");
        assert_eq!(at(128, 104), 255, "갑옷 음영(냉회색)도 보존");
        assert_eq!(at(128, 60), 255, "붉은 깃털은 보존");
        assert_eq!(at(14, 14), 255, "유령은 매트 단계에서 살아 있다(비그린 — 분리 성분)");

        // prune 사슬 — 유령 2기가 분리 성분으로 잘린다(매트→알파 분리→prune 순서 계약).
        let mut out_rgba = rgba.clone();
        let removed = crate::pixel::prune_detached_blobs(&mut out_rgba, w, h, 1024);
        assert_eq!(removed, 2, "유령 정확히 2기가 잘린다: {removed}");
        assert_eq!(out_rgba[(14 * w + 14) * 4 + 3], 0, "유령 1기 제거");
        assert_eq!(out_rgba[(236 * w + 236) * 4 + 3], 0, "유령 2기 제거");
        assert_eq!(out_rgba[(100 * w + 100) * 4 + 3], 255, "갑옷 본체는 최대 성분으로 보존");
    }

    /// 시드 술어의 도메인 — greenish가 아닌 완만한 배경(청회색 그라데이션)에는
    /// 시드가 못 붙어 아무것도 걷지 않는다. 실패는 조용히 지나치지 않고
    /// key_unsafe_warning으로 기록된다(매트 실패 신호 — 기록 전용, 흐름은
    /// 막지 않는다: 사람이 미리보기에서 판정한다).
    #[test]
    fn tuned_flood_seeds_only_on_greenish_and_names_the_failure() {
        let (w, h) = (64usize, 64usize);
        let mut img = image::RgbaImage::new(w as u32, h as u32);
        for y in 0..h {
            let t = y as f64 / (h - 1) as f64;
            let c = [
                (110.0 - 20.0 * t).round() as u8,
                (118.0 - 18.0 * t).round() as u8,
                (130.0 - 15.0 * t).round() as u8,
            ]; // 청회색 — g<r·b 우세 아님(2g < r+b+20) — 시드 불가
            for x in 0..w {
                img.put_pixel(x as u32, y as u32, image::Rgba([c[0], c[1], c[2], 255]));
            }
        }
        let mut buf = std::io::Cursor::new(Vec::new());
        image::DynamicImage::ImageRgba8(img)
            .write_to(&mut buf, image::ImageFormat::Png)
            .unwrap();
        let (png, stats) = remove_background_flood_tuned(&buf.into_inner()).unwrap();
        assert_eq!(stats.keyed_px, 0, "greenish 시드가 없으니 아무것도 걷지 않는다");
        assert!(
            stats.key_unsafe_warning,
            "매트 실패가 경고로 이름붙여진다(조용한 누락 금지): stats={:?}",
            stats
        );
        let rgba = image::load_from_memory(&png).unwrap().to_rgba8().into_raw();
        assert!(
            rgba.chunks_exact(4).all(|p| p[3] == 255),
            "원본이 그대로 유지된다(매트 포기가 아니라 시드 부재 — 제거 0)"
        );
    }
}
