// Quality gates G1..G7 (M2 judgment core) — inspect/score 분리.
//
// Ported from sprite-gen's QA (Apache-2.0, qa/inspect.py + qa/score.py) with
// the card's contract:
//
//   INSPECT (측정) — pure functions, metrics + warnings only, no judgment:
//     dHash silhouette similarity   — alpha composited on WHITE, grayscale,
//                                     9×8 box downscale, hamming/64 (배경 무관)
//     RGB histogram intersection    — alpha>16 pixels only, 64 bins
//                                     (r//64·16 + g//64·4 + b//64), 기본 꺼짐 —
//                                     켜는 것은 호출자 판단 (분리력 입증 전)
//     motion presence               — adjacent-frame diff at 64×64, mean of
//                                     4-channel sums / (64·64·4·255), bar 0.01
//     centroid sigma                — per-frame alpha(>10) weighted centroid,
//                                     population stdev across frames (보고 전용,
//                                     감점 아님)
//     isolated opaque pixels        — opaque with no opaque 8-neighbour
//     semi-alpha residue            — 0 < alpha < 128 (binarize 후 잔존분)
//     identical-run GCD             — runs of identical RGBA, GCD of lengths
//     palette                       — distinct opaque colours / off-palette count
//
//   SCORE (판정) — 100-point deduction table, ported verbatim from
//   qa/score.py `score_inspection`:
//     frame-count mismatch   −35 − 10×|found−expected|
//     each error             −13
//     each warning           −3
//     no motion (expected>1) −12
//     dHash drift (<0.55)    −10
//     histogram (<min, on)   −10
//     clamp [0,100]
//     PASS = every row ≥90 AND zero errors (평균 아님)
//
//   VERDICTS (우리 G1..G6 typed layer) — pass/warn/named/fail + 조치 enum:
//     named = 판별 불가 결함은 판정하지 말고 이름붙여 보존 ("named, not judged").
//     strict=false (기본) Fail verdicts downgrade to Warn — 게이트는 측정이
//     분리력을 증명한 뒤에만 기본화한다 (CHANGELOG: jolt 게이트가 30테이크 중
//     16개를 잘못 재촬영시킨 사례).
//
// ┌───── mapping table — 두 G 체계를 섞어 쓰지 않는다 (카드 노트 ①) ─────────┐
// │ OURS (계획 §4.3)          │ sprite-gen                                    │
// ├───────────────────────────┼───────────────────────────────────────────────┤
// │ G1 시트·그리드 정합        │ pixel-draw G1 (grid parsed whole) + qa rows   │
// │ G2 pixel_size GCD ≥ pitch  │ (대응 없음 — extract 그리드 crosscheck 경고와 │
// │                            │  같은 신호군; 검출 자체는 pixel.rs 소관)      │
// │ G3 알파 위생(haze·고립)    │ pixel-draw G5 (stray pixels = isolated_dots)  │
// │                            │ + pixel-draw G3 (alpha verdict) 부분          │
// │ G4 프레임 bbox 정합 ≤1px   │ pixel-draw G6 (same bottom row, height        │
// │ +바닥행                    │  spread ≤1, no duplicates)                    │
// │ G5 프레임 수 expected==found│ qa inspect rows (expected vs found)          │
// │ G6 팔레트 ≤32/프리셋       │ pixel-draw G2 (palette limit + off-palette)   │
// │ G7 Unity .meta             │ (대응 없음 — meta 생성기 카드로 이월, stub)   │
// │ G8 타일 이음새 (T6)        │ pixel-draw G4 (tile seam, warning) — T6에서   │
// │                            │ 구현 완료 (g8_tile_seam), T7은 같은 함수 재사용│
// └───────────────────────────┴───────────────────────────────────────────────┘
//
// Gate failure NEVER falls back silently (No Silent Fallback): every fail
// carries a named action; strict=false downgrades the VERDICT, not the record.

// 게이트 소비 계층(파이프라인 통합 카드·Review 화면)이 이어받기 전까지 라이브러리
// 빌드에서 전 항목이 dead_code로 뜬다 — 테스트가 이미 전 경로를 소비하는 계약상
// 의도된 상태다 (No Silent Fallback: 경고 제거가 아니라 소비 계층이 치료).
#![allow(dead_code)]

use serde::Serialize;

type RgbaFrame = (usize, usize, Vec<u8>); // (w, h, RGBA8)

// --- constants — every number carries its story --------------------------------

/// dHash 실루엣 유사도 하한 0.55 (sprite-gen inspect 기본값 — 낮을수록 실루엣
/// 드리프트: 포즈 불연속·신원 변화).
pub const DHASH_MIN: f64 = 0.55;
/// 히스토그램 교집합 하한 기본 0.0 = 꺼짐 — 색 드리프트 검출은 분리력 입증 후
/// 호출자가 임계를 정해 켠다 (측정은 항상 수집).
pub const HISTOGRAM_MIN_DEFAULT: f64 = 0.0;
/// 무동작 판정 바 0.01 — expected>1 인데 인접 프레임 차가 이보다 작으면 정지
/// 프레임 (감점 −12).
pub const MOTION_MIN: f64 = 0.01;
/// 감점표 (qa/score.py score_inspection, 그대로): 프레임수 불일치 기본 −35.
const FRAME_MISMATCH_BASE: i64 = 35;
/// 프레임수 불일치 차이 1당 추가 −10.
const FRAME_MISMATCH_PER: i64 = 10;
/// error 1개 −13 (에러는 경고보다 4.3배 — 즉시 불합격 요인).
const PER_ERROR: i64 = 13;
/// warning 1개 −3.
const PER_WARNING: i64 = 3;
/// 무동작 −12 (expected>1 인 생성의 존재 이유 반감).
const NO_MOTION_DEDUCTION: i64 = 12;
/// dHash 드리프트 −10.
const DHASH_DRIFT_DEDUCTION: i64 = 10;
/// 히스토그램 드리프트 −10 (켜졌을 때만).
const HISTOGRAM_DRIFT_DEDUCTION: i64 = 10;
/// row 합격 문턱 90 (감점제 — 평균 아님, 전 row ≥90 AND error 0).
pub const SCORE_PASS: f64 = 90.0;
/// G4 프레임 bbox 정합 허용 오차 ≤1px (등록 정합 — plan §4.3).
const REGISTRATION_TOLERANCE_PX: i64 = 1;
/// 알파 중심 추정의 무시 알파 ≤10 (소프트 매팅 프린지는 무게에서 제외).
const CENTROID_IGNORE_ALPHA: u8 = 10;
/// 히스토그램 픽셀 참여 알파 > 16 (qa/inspect.py `_rgb_histogram`).
const HISTOGRAM_MIN_ALPHA: u8 = 16;
/// motion 측정의 축소 해상도 64×64.
const MOTION_RES: usize = 64;
/// dHash 축소 해상도 9×8 = 64비트.
const DHASH_BITS: u32 = 64;

// --- INSPECT: 측정 (순수, 판정 없음) ---------------------------------------------

/// 흰 배경에 알파 합성 → 그레이스케일 → 9×8 박스 축소 → 64비트 dHash.
/// (PIL BILINEAR와 바이트 동일 계약이 아니라 "유사도 측정" 계약 — 임계값은 본
/// 구현 기준 보정. 박스 축소는 면적 가중으로 결정론적.)
pub fn dhash(rgba: &[u8], w: usize, h: usize) -> u64 {
    // 흰 배경 합성 (alpha=0 → 255 흰색)
    let mut flat = vec![255u8; w * h * 4];
    for i in 0..w * h {
        let a = rgba[i * 4 + 3] as i64;
        if a == 255 {
            for c in 0..3 {
                flat[i * 4 + c] = rgba[i * 4 + c];
            }
        } else if a > 0 {
            for c in 0..3 {
                let v = rgba[i * 4 + c] as i64 * a / 255 + 255 * (255 - a) / 255;
                flat[i * 4 + c] = v.clamp(0, 255) as u8;
            }
        }
        flat[i * 4 + 3] = 255;
    }
    // 그레이스케일 L (PIL: R·299 + G·587 + B·114, ÷1000)
    let gray: Vec<f64> = (0..w * h)
        .map(|i| {
            let r = flat[i * 4] as f64;
            let g = flat[i * 4 + 1] as f64;
            let b = flat[i * 4 + 2] as f64;
            (r * 299.0 + g * 587.0 + b * 114.0) / 1000.0
        })
        .collect();
    let small = box_downscale_gray(&gray, w, h, 9, 8);
    let mut value = 0u64;
    let mut bit = 0u32;
    for y in 0..8 {
        let row = y * 9;
        for x in 0..8 {
            if small[row + x] > small[row + x + 1] {
                value |= 1 << bit;
            }
            bit += 1;
        }
    }
    value
}

/// 면적 가중(박스) 그레이스케일 축소 — 결정론적, 순서 고정.
fn box_downscale_gray(src: &[f64], w: usize, h: usize, tw: usize, th: usize) -> Vec<f64> {
    let mut out = vec![0f64; tw * th];
    for ty in 0..th {
        let y0 = ty * h / th;
        let y1 = std::cmp::max(y0 + 1, (ty + 1) * h / th);
        for tx in 0..tw {
            let x0 = tx * w / tw;
            let x1 = std::cmp::max(x0 + 1, (tx + 1) * w / tw);
            let mut acc = 0f64;
            for y in y0..y1 {
                for x in x0..x1 {
                    acc += src[y * w + x];
                }
            }
            out[ty * tw + tx] = acc / ((y1 - y0) * (x1 - x0)) as f64;
        }
    }
    out
}

pub fn dhash_similarity(left: u64, right: u64) -> f64 {
    1.0 - ((left ^ right).count_ones() as f64 / DHASH_BITS as f64)
}

/// RGBA → 64빈 RGB 히스토그램 (알파 > 16 픽셀만, 정규화).
pub fn rgb_histogram(rgba: &[u8], w: usize, h: usize) -> [f64; 64] {
    let mut bins = [0i64; 64];
    let mut total = 0i64;
    for i in 0..w * h {
        let a = rgba[i * 4 + 3];
        if a <= HISTOGRAM_MIN_ALPHA {
            continue;
        }
        let r = (rgba[i * 4] / 64) as usize;
        let g = (rgba[i * 4 + 1] / 64) as usize;
        let b = (rgba[i * 4 + 2] / 64) as usize;
        bins[r * 16 + g * 4 + b] += 1;
        total += 1;
    }
    if total == 0 {
        return [0.0; 64];
    }
    let mut out = [0f64; 64];
    for (o, &b) in out.iter_mut().zip(bins.iter()) {
        *o = b as f64 / total as f64;
    }
    out
}

pub fn histogram_intersection(left: &[f64; 64], right: &[f64; 64]) -> f64 {
    left.iter().zip(right.iter()).map(|(a, b)| a.min(*b)).sum()
}

/// 박스 축소 RGBA(4채널) — motion 측정용.
fn box_downscale_rgba(rgba: &[u8], w: usize, h: usize, tw: usize, th: usize) -> Vec<[f64; 4]> {
    let mut out = vec![[0f64; 4]; tw * th];
    for ty in 0..th {
        let y0 = ty * h / th;
        let y1 = std::cmp::max(y0 + 1, (ty + 1) * h / th);
        for tx in 0..tw {
            let x0 = tx * w / tw;
            let x1 = std::cmp::max(x0 + 1, (tx + 1) * w / tw);
            let mut acc = [0f64; 4];
            for y in y0..y1 {
                for x in x0..x1 {
                    let i = (y * w + x) * 4;
                    for c in 0..4 {
                        acc[c] += rgba[i + c] as f64;
                    }
                }
            }
            let area = ((y1 - y0) * (x1 - x0)) as f64;
            out[ty * tw + tx] = [acc[0] / area, acc[1] / area, acc[2] / area, acc[3] / area];
        }
    }
    out
}

/// 인접 프레임 차의 4채널 평균 비율 (64×64 축소) — expected>1 인 행의 동작 존재 증거.
pub fn motion_presence(frames: &[RgbaFrame]) -> f64 {
    if frames.len() < 2 {
        return 0.0;
    }
    let mut values: Vec<f64> = Vec::new();
    for pair in frames.windows(2) {
        let (lw, lh) = (pair[0].0, pair[0].1);
        let (rw, rh) = (pair[1].0, pair[1].1);
        let a_small = box_downscale_rgba(&pair[0].2, lw, lh, MOTION_RES, MOTION_RES);
        let b_small = box_downscale_rgba(&pair[1].2, rw, rh, MOTION_RES, MOTION_RES);
        let mut total = 0f64;
        for (pa, pb) in a_small.iter().zip(b_small.iter()) {
            for c in 0..4 {
                total += (pa[c] - pb[c]).abs();
            }
        }
        values.push(total / (MOTION_RES * MOTION_RES * 4 * 255) as f64);
    }
    values.iter().sum::<f64>() / values.len() as f64
}

/// 알파(>10) 가중 중심 — None = 알파 질량 없음.
pub fn alpha_centroid(rgba: &[u8], w: usize, h: usize) -> Option<(f64, f64)> {
    let mut total = 0i64;
    let mut wx = 0i64;
    let mut wy = 0i64;
    for y in 0..h {
        for x in 0..w {
            let i = (y * w + x) * 4;
            let a = rgba[i + 3] as i64;
            if a <= CENTROID_IGNORE_ALPHA as i64 {
                continue;
            }
            total += a;
            wx += x as i64 * a;
            wy += y as i64 * a;
        }
    }
    if total == 0 {
        return None;
    }
    Some((wx as f64 / total as f64, wy as f64 / total as f64))
}

/// 모집단 표준편차 (pstdev) — 프레임 간 중심 흔들림, 보고 전용 (감점 아님).
fn pstdev(values: &[f64]) -> f64 {
    if values.len() < 2 {
        return 0.0;
    }
    let mean = values.iter().sum::<f64>() / values.len() as f64;
    let var = values.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / values.len() as f64;
    var.sqrt()
}

/// 불투명(α≥128)이지만 8방향 이웃에 불투명이 하나도 없는 고립 픽셀 수
/// (pixel-draw G5 / YCbCr matte cleanup이 지우는 것).
pub fn isolated_opaque_count(rgba: &[u8], w: usize, h: usize) -> usize {
    let opaque = |x: usize, y: usize| -> bool {
        x < w && y < h && rgba[(y * w + x) * 4 + 3] >= 128
    };
    let mut count = 0usize;
    for y in 0..h {
        for x in 0..w {
            if !opaque(x, y) {
                continue;
            }
            let mut any = false;
            for dy in -1i64..=1 {
                for dx in -1i64..=1 {
                    if dx == 0 && dy == 0 {
                        continue;
                    }
                    let nx = x as i64 + dx;
                    let ny = y as i64 + dy;
                    if nx >= 0 && ny >= 0 && opaque_at(rgba, w, h, nx as usize, ny as usize) {
                        any = true;
                    }
                }
            }
            if !any {
                count += 1;
            }
        }
    }
    count
}

fn opaque_at(rgba: &[u8], w: usize, h: usize, x: usize, y: usize) -> bool {
    x < w && y < h && rgba[(y * w + x) * 4 + 3] >= 128
}

/// binarize 후 남아야 할 반투명 잔존: 0 < alpha < 128 픽셀 수 (알파 위생).
pub fn semi_alpha_count(rgba: &[u8]) -> usize {
    (0..rgba.len() / 4)
        .filter(|&i| rgba[i * 4 + 3] > 0 && rgba[i * 4 + 3] < 128)
        .count()
}

/// 행(프레임)의 동일 RGBA 런 길이들의 GCD — 픽셀 블록 크기의 증거 (G2).
/// 단색 프레임은 런이 전체 폭뿐이라 GCD가 프레임 폭이 된다 — 판정은 호출자가
/// pitch와 비교해 할 것.
pub fn identical_run_gcd(rgba: &[u8], w: usize, h: usize) -> i64 {
    // 인덱스 단위 계약: a·b는 **픽셀 인덱스** — 바이트 창은 a*4..a*4+4 (바이트
    // 인덱스로 창을 잡으면 RGB+알파 경계가 어긋나 동일 픽셀도 다르다고 판정한다 —
    // 본 카드 실측 버그, raw Case 23).
    let same = |a: usize, b: usize| rgba[a * 4..a * 4 + 4] == rgba[b * 4..b * 4 + 4];

    fn gcd2(a: i64, b: i64) -> i64 {
        let (mut a, mut b) = (a, b);
        while b != 0 {
            let t = a % b;
            a = b;
            b = t;
        }
        a
    }
    let mut gcd = 0i64;
    let record = |run: usize, gcd: &mut i64| {
        *gcd = if *gcd == 0 { run as i64 } else { gcd2(*gcd, run as i64) };
    };
    for y in 0..h {
        let mut run = 1usize;
        for x in 1..w {
            let cur = y * w + x;
            let prev = cur - 1;
            if same(cur, prev) {
                run += 1;
            } else {
                record(run, &mut gcd);
                run = 1;
            }
        }
        record(run, &mut gcd);
    }
    for x in 0..w {
        let mut run = 1usize;
        for y in 1..h {
            let cur = y * w + x;
            let prev = (y - 1) * w + x;
            if same(cur, prev) {
                run += 1;
            } else {
                record(run, &mut gcd);
                run = 1;
            }
        }
        record(run, &mut gcd);
    }
    gcd
}

/// α≥128 픽셀의 bbox (x0, y0, x1, y1) — x1/y1 배타. None = 완전 투명.
pub fn solid_alpha_bbox(rgba: &[u8], w: usize, h: usize) -> Option<(usize, usize, usize, usize)> {
    let mut min_x = w;
    let mut min_y = h;
    let mut max_x = 0usize;
    let mut max_y = 0usize;
    let mut any = false;
    for y in 0..h {
        for x in 0..w {
            if rgba[(y * w + x) * 4 + 3] >= 128 {
                any = true;
                min_x = min_x.min(x);
                min_y = min_y.min(y);
                max_x = max_x.max(x);
                max_y = max_y.max(y);
            }
        }
    }
    if !any {
        None
    } else {
        Some((min_x, min_y, max_x + 1, max_y + 1))
    }
}

/// 불투명(α≥128) 서로 다른 색 수 (G6 측정).
pub fn distinct_opaque_colors(frames: &[RgbaFrame]) -> usize {
    let mut set: std::collections::BTreeSet<RgbKey> = std::collections::BTreeSet::new();
    for (_w, _h, rgba) in frames {
        for i in 0..rgba.len() / 4 {
            if rgba[i * 4 + 3] >= 128 {
                set.insert(RgbKey([rgba[i * 4], rgba[i * 4 + 1], rgba[i * 4 + 2]]));
            }
        }
    }
    set.len()
}

/// 프리셋 팔레트 밖 색 수 (고정 팔레트 모드 — G6 위반 본체).
pub fn off_palette_colors(frames: &[RgbaFrame], preset: &[[u8; 3]]) -> usize {
    let mut set: std::collections::BTreeSet<RgbKey> = std::collections::BTreeSet::new();
    for (_w, _h, rgba) in frames {
        for i in 0..rgba.len() / 4 {
            if rgba[i * 4 + 3] >= 128 {
                set.insert(RgbKey([rgba[i * 4], rgba[i * 4 + 1], rgba[i * 4 + 2]]));
            }
        }
    }
    set.iter()
        .filter(|c| !preset.iter().any(|p| c.0 == *p))
        .count()
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct RgbKey([u8; 3]);
impl From<RgbKey> for [u8; 3] {
    fn from(k: RgbKey) -> Self {
        k.0
    }
}

// --- inspection aggregate ---------------------------------------------------------

/// 측정 결과 총괄 — 판정(수치 임계)은 전부 score/gate 계층에서.
#[derive(Debug, Clone, Serialize)]
pub struct SimilarityMetrics {
    pub dhash_min: f64,
    pub dhash_mean: f64,
    pub histogram_min: f64,
    pub histogram_mean: f64,
    pub motion_presence: f64,
    pub centroid_sigma_x: f64,
    pub centroid_sigma_y: f64,
}

pub fn similarity_summary(frames: &[RgbaFrame]) -> SimilarityMetrics {
    let hashes: Vec<u64> = frames.iter().map(|(w, h, r)| dhash(r, *w, *h)).collect();
    let hists: Vec<[f64; 64]> = frames.iter().map(|(w, h, r)| rgb_histogram(r, *w, *h)).collect();
    let mut hist_pairs: Vec<f64> = Vec::new();
    let mut dhash_pairs: Vec<f64> = Vec::new();
    for i in 0..frames.len() {
        for j in i + 1..frames.len() {
            hist_pairs.push(histogram_intersection(&hists[i], &hists[j]));
            dhash_pairs.push(dhash_similarity(hashes[i], hashes[j]));
        }
    }
    let centroids: Vec<(f64, f64)> = frames
        .iter()
        .filter_map(|(w, h, r)| alpha_centroid(r, *w, *h))
        .collect();
    let xs: Vec<f64> = centroids.iter().map(|c| c.0).collect();
    let ys: Vec<f64> = centroids.iter().map(|c| c.1).collect();
    SimilarityMetrics {
        dhash_min: dhash_pairs.iter().copied().reduce(f64::min).unwrap_or(1.0),
        dhash_mean: if dhash_pairs.is_empty() {
            1.0
        } else {
            dhash_pairs.iter().sum::<f64>() / dhash_pairs.len() as f64
        },
        histogram_min: hist_pairs.iter().copied().reduce(f64::min).unwrap_or(1.0),
        histogram_mean: if hist_pairs.is_empty() {
            1.0
        } else {
            hist_pairs.iter().sum::<f64>() / hist_pairs.len() as f64
        },
        motion_presence: motion_presence(frames),
        centroid_sigma_x: pstdev(&xs),
        centroid_sigma_y: pstdev(&ys),
    }
}

// --- SCORE: 판정 (감점표 + 힌트) ----------------------------------------------------

#[derive(Debug, Clone, Serialize)]
pub struct Thresholds {
    pub dhash_min: f64,
    pub histogram_min: f64, // 0.0 = 꺼짐 (측정은 항상 수집)
    pub motion_min: f64,
}

impl Default for Thresholds {
    fn default() -> Self {
        Thresholds {
            dhash_min: DHASH_MIN,
            histogram_min: HISTOGRAM_MIN_DEFAULT,
            motion_min: MOTION_MIN,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct ScoreRow {
    pub state: String,
    pub score: f64,
    pub candidate_rank: i64,
    pub expected_frames: usize,
    pub found_frames: usize,
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
    pub hints: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ScoreReport {
    /// 모든 row ≥90 AND error 0 (평균 아님 — sprite-gen 계약 그대로)
    pub ok: bool,
    pub overall_score: f64,
    pub candidate_rank: i64,
    pub rows: Vec<ScoreRow>,
    pub hints: Vec<String>,
}

/// 감점 + 보정 힌트(재생성 프롬프트에 붙일 문장) 생성 — qa/score.py 포팅.
/// 힌트 문구는 테스트 픽스처로 동결한다 (inspect↔score 경계의 암묵 계약을
/// 구조화 kind + 문장 동결로 명시화 — 카드 노트 E ③).
pub fn score_row(
    state: &str,
    expected: usize,
    found: usize,
    errors: &[String],
    warnings: &[String],
    metrics: &SimilarityMetrics,
    thresholds: &Thresholds,
) -> ScoreRow {
    let mut score = 100.0;
    let mut deductions: Vec<(String, i64)> = Vec::new();
    if found != expected {
        let d = FRAME_MISMATCH_BASE + FRAME_MISMATCH_PER * (found as i64 - expected as i64).abs();
        score -= d as f64;
        deductions.push((format!("frame-count mismatch (found {found} != expected {expected})"), d));
    }
    if errors.is_empty() == false && !errors.is_empty() {
        score -= (PER_ERROR * errors.len() as i64) as f64;
        deductions.push((format!("{} error(s)", errors.len()), PER_ERROR * errors.len() as i64));
    }
    if !warnings.is_empty() {
        score -= (PER_WARNING * warnings.len() as i64) as f64;
        deductions.push((format!("{} warning(s)", warnings.len()), PER_WARNING * warnings.len() as i64));
    }
    if metrics.motion_presence < thresholds.motion_min && expected > 1 {
        score -= NO_MOTION_DEDUCTION as f64;
        deductions.push(("no motion".into(), NO_MOTION_DEDUCTION));
    }
    if metrics.dhash_min < thresholds.dhash_min {
        score -= DHASH_DRIFT_DEDUCTION as f64;
        deductions.push(("dHash drift".into(), DHASH_DRIFT_DEDUCTION));
    }
    if thresholds.histogram_min > 0.0 && metrics.histogram_min < thresholds.histogram_min {
        score -= HISTOGRAM_DRIFT_DEDUCTION as f64;
        deductions.push(("histogram drift".into(), HISTOGRAM_DRIFT_DEDUCTION));
    }
    let score = score.clamp(0.0, 100.0);
    let mut hints = correction_hints(state, expected, found, errors, warnings, metrics, thresholds);
    hints.sort();
    hints.dedup();
    ScoreRow {
        state: state.into(),
        score: (score * 100.0).round() / 100.0,
        candidate_rank: found as i64 * 100 - errors.len() as i64 * 10 - warnings.len() as i64,
        expected_frames: expected,
        found_frames: found,
        errors: errors.to_vec(),
        warnings: warnings.to_vec(),
        hints,
    }
}

/// 보정 힌트: **재생성 프롬프트에 그대로 붙일 문장**을 만든다 (노트 계약 —
/// 구조화 kind와 문구는 테스트 픽스처로 동결).
pub fn correction_hints(
    state: &str,
    expected: usize,
    found: usize,
    errors: &[String],
    _warnings: &[String],
    metrics: &SimilarityMetrics,
    thresholds: &Thresholds,
) -> Vec<String> {
    let mut hints: Vec<String> = Vec::new();
    if found != expected {
        hints.push(format!(
            "{state}: The previous strip was read as {found} pose(s), but the request requires exactly \
             {expected}. Regenerate as exactly {expected} full-body poses in {expected} equal invisible \
             horizontal slots. Keep clear gutters between poses; no limbs, props, shadows, or effects may \
             cross a slot boundary."
        ));
    }
    if thresholds.histogram_min > 0.0 && metrics.histogram_min < thresholds.histogram_min {
        hints.push(format!(
            "{state}: Frame-to-frame color identity drift was detected (RGB histogram similarity {:.3}). \
             Copy the accepted anchor palette, outfit colors, hair color, face markings, and outline weight \
             in every pose.",
            metrics.histogram_min
        ));
    }
    if metrics.dhash_min < thresholds.dhash_min {
        hints.push(format!(
            "{state}: Silhouette drift was detected (dHash similarity {:.3}). Keep the same body \
             proportions and camera angle; only change the limb motion needed for this action.",
            metrics.dhash_min
        ));
    }
    if metrics.motion_presence < thresholds.motion_min && expected > 1 {
        hints.push(format!(
            "{state}: Adjacent frames are too similar (motion presence {:.4}). Make the action visibly \
             progress across the row while preserving the same character identity and foot baseline.",
            metrics.motion_presence
        ));
    }
    for message in errors {
        let text = message.as_str();
        if text.contains("chroma-adjacent") {
            hints.push(format!(
                "{state}: Visible chroma residue remained after extraction. Use a flat clean chroma \
                 background and keep key-colored pixels away from the character."
            ));
        } else if text.contains("edge") {
            hints.push(format!(
                "{state}: Sprite content touched the frame edge. Leave the requested safe margin around \
                 every full-body pose."
            ));
        } else if text.contains("pitch") || text.contains("runlen") || text.contains("grid") {
            hints.push(format!(
                "{state}: Pixel-grid pitch instability was detected. Regenerate with a clearer true \
                 low-resolution pixel grid, or rerun extraction with the runlen crosscheck visible and \
                 review the before/after grid proof."
            ));
        }
    }
    hints
}

pub fn score_report(rows: &[ScoreRow]) -> ScoreReport {
    let scores: Vec<f64> = rows.iter().map(|r| r.score).collect();
    let ok = !rows.is_empty() && rows.iter().all(|r| r.score >= SCORE_PASS && r.errors.is_empty());
    ScoreReport {
        ok,
        overall_score: if scores.is_empty() {
            0.0
        } else {
            let mean = scores.iter().sum::<f64>() / scores.len() as f64;
            (mean * 100.0).round() / 100.0
        },
        candidate_rank: rows.iter().map(|r| r.candidate_rank).sum(),
        rows: rows.to_vec(),
        hints: {
            let mut hints: Vec<String> = rows.iter().flat_map(|r| r.hints.clone()).collect();
            hints.sort();
            hints.dedup();
            hints
        },
    }
}

// --- typed gates (우리 G1..G6) — pass/warn/named/fail + 조치 enum -------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum GateId {
    G1SheetFit,
    G2PixelSizeGcd,
    G3AlphaHygiene,
    G4FrameRegistration,
    G5FrameCount,
    G6Palette,
    G7Meta,
    G8Tile,
}

impl GateId {
    pub fn name(self) -> &'static str {
        match self {
            GateId::G1SheetFit => "G1 시트·그리드 정합",
            GateId::G2PixelSizeGcd => "G2 pixel_size GCD",
            GateId::G3AlphaHygiene => "G3 알파 위생",
            GateId::G4FrameRegistration => "G4 프레임 bbox 정합",
            GateId::G5FrameCount => "G5 프레임 수",
            GateId::G6Palette => "G6 팔레트 준수",
            GateId::G7Meta => "G7 Unity .meta 유효성",
            GateId::G8Tile => "G8 타일 이음새",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub enum GateVerdict {
    Pass,
    Warn,
    /// 판별 불가한 결함은 판정하지 말고 이름붙여 보존 ("named, not judged").
    Named { reason: String },
    Fail,
}

/// 실패 시 조치 (계획 §4.3 매핑) — 조치의 **실행**(재생성 호출 등)은 파이프라인
/// 통합 카드 소관. 이 카드는 결정까리.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum GateAction {
    /// G1 — 시트 재슬라이스
    Reslice,
    /// G2 — 스냅 재시도 (pixel.rs 스냅 경로 재실행)
    SnapRetry,
    /// G3 — 알파 클린업 재시도
    Cleanup,
    /// G6 — 팔레트 재매핑
    Repalette,
    /// G4·G5 — 재생성
    Regenerate,
}

#[derive(Debug, Clone, Serialize)]
pub struct GateOutcome {
    pub gate: GateId,
    pub verdict: GateVerdict,
    pub action: Option<GateAction>,
    pub detail: String,
}

/// strict=false (기본) Fail verdicts downgrade to Warn — 관측 가능하되 거절하지
/// 않는다 (측정 분리력 입증 전 기본화 금지 원칙). True = 실제 거절.
#[derive(Debug, Clone, Copy)]
pub struct GatePolicy {
    pub strict: bool,
}

impl Default for GatePolicy {
    fn default() -> Self {
        GatePolicy { strict: false }
    }
}

fn finalize(gate: GateId, action: GateAction, failed: bool, detail: String, policy: &GatePolicy) -> GateOutcome {
    let verdict = if failed {
        if policy.strict {
            GateVerdict::Fail
        } else {
            GateVerdict::Warn
        }
    } else {
        GateVerdict::Pass
    };
    GateOutcome {
        gate,
        verdict,
        action: failed.then_some(action),
        detail,
    }
}

/// G1 시트·그리드 정합 — 프레임 크기가 전부 동일해야 시트가 균등 슬롯으로
/// 잘린다. 실패 조치: Reslice.
pub fn g1_sheet_fit(frames: &[RgbaFrame], policy: &GatePolicy) -> GateOutcome {
    let sizes: Vec<(usize, usize)> = frames.iter().map(|(w, h, _)| (*w, *h)).collect();
    let uniform = sizes.windows(2).all(|a| a[0] == a[1]);
    let detail = format!("frame sizes: {sizes:?}");
    finalize(GateId::G1SheetFit, GateAction::Reslice, !uniform, detail, policy)
}

/// G2 pixel_size GCD — 동일 런 길이 GCD가 논리 pitch 이상이어야 스냅이 실제
/// 격자를 본 것이다. pitch 힌트가 1(확신 없음)이거나 프레임이 단색이면 판별
/// 불가 → Named (named, not judged). 실패 조치: SnapRetry.
pub fn g2_pixel_size_gcd(frames: &[RgbaFrame], pitch_hint: i64, policy: &GatePolicy) -> GateOutcome {
    if pitch_hint < 2 {
        return GateOutcome {
            gate: GateId::G2PixelSizeGcd,
            verdict: GateVerdict::Named {
                reason: "pixel pitch confidence below bar (pitch 1 = no grid) — 스냅 대상 아님".into(),
            },
            action: None,
            detail: format!("pitch hint {pitch_hint}"),
        };
    }
    let mut flat = true;
    let mut gcds: Vec<i64> = Vec::new();
    for (_w, _h, rgba) in frames {
        if rgba.len() >= 4 {
            let first: [u8; 4] = rgba[0..4].try_into().unwrap();
            flat = flat && rgba.chunks_exact(4).all(|p| *p == first);
        }
        gcds.push(identical_run_gcd(rgba, *_w, *_h));
    }
    if flat {
        return GateOutcome {
            gate: GateId::G2PixelSizeGcd,
            verdict: GateVerdict::Named {
                reason: "flat frame — pixel size unjudgeable (단색 프레임)".into(),
            },
            action: None,
            detail: "all frames are a single colour".into(),
        };
    }
    let worst = gcds.iter().cloned().min().unwrap_or(0);
    let failed = worst < pitch_hint;
    let detail = format!("per-frame identical-run GCD: {gcds:?} vs pitch {pitch_hint}");
    finalize(GateId::G2PixelSizeGcd, GateAction::SnapRetry, failed, detail, policy)
}

/// G3 알파 위생 — 고립 불투명 픽셀·binarize 후 반투명 잔존이 0이어야 한다.
/// 실패 조치: Cleanup.
pub fn g3_alpha_hygiene(frames: &[RgbaFrame], policy: &GatePolicy) -> GateOutcome {
    let mut isolated = 0usize;
    let mut semi = 0usize;
    for (w, h, rgba) in frames {
        isolated += isolated_opaque_count(rgba, *w, *h);
        semi += semi_alpha_count(rgba);
    }
    let failed = isolated > 0 || semi > 0;
    let detail = format!("isolated opaque px: {isolated}, semi-alpha px: {semi}");
    finalize(GateId::G3AlphaHygiene, GateAction::Cleanup, failed, detail, policy)
}

/// G4 프레임 bbox 정합 — 프레임별 solid-alpha bbox가 frame 0과 ≤1px 차이(등록
/// 정합) + 바닥행(bottom) 차 ≤1px. 실패 조치: Regenerate.
pub fn g4_frame_registration(frames: &[RgbaFrame], policy: &GatePolicy) -> GateOutcome {
    if frames.len() < 2 {
        return GateOutcome {
            gate: GateId::G4FrameRegistration,
            verdict: GateVerdict::Named {
                reason: "single frame — registration is frame-to-frame evidence".into(),
            },
            action: None,
            detail: "needs ≥2 frames".into(),
        };
    }
    let bboxes: Vec<Option<(usize, usize, usize, usize)>> =
        frames.iter().map(|(w, h, r)| solid_alpha_bbox(r, *w, *h)).collect();
    let base = bboxes[0];
    let mut worst = 0i64;
    let mut bottom_worst = 0i64;
    for b in bboxes.iter().skip(1) {
        if let (Some(base), Some(b)) = (base, b) {
            let dx = (b.0 as i64 - base.0 as i64).abs();
            let dy = (b.1 as i64 - base.1 as i64).abs();
            let db = (b.3 as i64 - base.3 as i64).abs();
            worst = worst.max(dx).max(dy);
            bottom_worst = bottom_worst.max(db);
        } else {
            // 투명 프레임 존재 = 등격 정의 붕괴 → 실패
            let detail = "a frame is fully transparent — registration undefined".into();
            return finalize(GateId::G4FrameRegistration, GateAction::Regenerate, true, detail, policy);
        }
    }
    let failed = worst > REGISTRATION_TOLERANCE_PX || bottom_worst > REGISTRATION_TOLERANCE_PX;
    let detail = format!(
        "bbox offsets ≤{worst}px, bottom-row offsets ≤{bottom_worst}px (tolerance {REGISTRATION_TOLERANCE_PX}px)"
    );
    finalize(GateId::G4FrameRegistration, GateAction::Regenerate, failed, detail, policy)
}

/// G5 프레임 수 — found == expected. 실패 조치: Regenerate.
pub fn g5_frame_count(frames: &[RgbaFrame], expected: usize, policy: &GatePolicy) -> GateOutcome {
    let found = frames.len();
    let failed = found != expected;
    let detail = format!("found {found} frames, expected {expected}");
    finalize(GateId::G5FrameCount, GateAction::Regenerate, failed, detail, policy)
}

/// G6 팔레트 준수 — 고정 프리셋 팔레트가 있으면 밖 색 0, 자동이면 ≤32색.
/// 실패 조치: Repalette.
pub fn g6_palette(frames: &[RgbaFrame], preset: Option<&[[u8; 3]]>, policy: &GatePolicy) -> GateOutcome {
    let distinct = distinct_opaque_colors(frames);
    match preset {
        Some(preset) => {
            let off = off_palette_colors(frames, preset);
            let failed = off > 0;
            let detail = format!("off-palette colours: {off}, distinct: {distinct}, preset: {}", preset.len());
            finalize(GateId::G6Palette, GateAction::Repalette, failed, detail, policy)
        }
        None => {
            let failed = distinct > 32;
            let detail = format!("distinct opaque colours: {distinct} (auto limit 32)");
            finalize(GateId::G6Palette, GateAction::Repalette, failed, detail, policy)
        }
    }
}

/// G7 Unity .meta 유효성 (게이트 카드에서 이월 — stub 교체 완료):
/// ① 캔버스 2^n (NPOT이면 npotScale에 따라 슬라이스 무시 — 조사문서 §4.7)
/// ② spriteID/internalID 유니크·비영 ③ rect 커버리지(모든 유니크 칸이 캔버스
/// 안, 격자라 중복 없음). 생성기(unity_meta)와 같은 SheetLayout 타입을 공유해
/// 검사 대상이 생성 결과와 정확히 일치한다. 실패 조치: Regenerate(meta 재생성).
pub fn g7_unity_meta(
    layout: &crate::unity_meta::SheetLayout,
    internal_ids: &[i64],
    policy: &GatePolicy,
) -> GateOutcome {
    let pot = layout.sheet_width.is_power_of_two() && layout.sheet_height.is_power_of_two();
    let ids_unique = internal_ids
        .iter()
        .collect::<std::collections::HashSet<_>>()
        .len()
        == internal_ids.len();
    let ids_nonzero = internal_ids.iter().all(|&i| i != 0);
    let ids_count_match = internal_ids.len() == layout.cells.len();
    let rects_in_bounds = layout.cells.iter().all(|(_, r)| {
        r.x + r.w <= layout.sheet_width && r.y + r.h <= layout.sheet_height
    });
    let rects_unique = layout
        .cells
        .iter()
        .map(|(_, r)| (r.x, r.y))
        .collect::<std::collections::HashSet<_>>()
        .len()
        == layout.cells.len();
    let mut problems: Vec<String> = Vec::new();
    if !pot {
        problems.push(format!(
            "canvas {}x{} is not power-of-two",
            layout.sheet_width, layout.sheet_height
        ));
    }
    if !ids_unique {
        problems.push("internalID 중복".into());
    }
    if !ids_nonzero {
        problems.push("internalID 0 포함".into());
    }
    if !ids_count_match {
        problems.push("internalID 수 ≠ 유니크 칸 수".into());
    }
    if !rects_in_bounds {
        problems.push("rect가 캔버스 밖".into());
    }
    if !rects_unique {
        problems.push("서로 다른 칸이 같은 rect".into());
    }
    let failed = !problems.is_empty();
    let detail = if problems.is_empty() {
        format!(
            "layout {}x{} (2^n), {} cells, {} unique ids — all valid",
            layout.sheet_width,
            layout.sheet_height,
            layout.cells.len(),
            internal_ids.len()
        )
    } else {
        format!("G7 위반: {}", problems.join("; "))
    };
    finalize(
        GateId::G7Meta,
        GateAction::Regenerate,
        failed,
        detail,
        policy,
    )
}

// ── G8 타일 이음새 (T6 — 게이트 카드 이월분, stub 교체 완료) ───────────

/// 2×2 반복 배열의 경계 연속성 실측 — inspect (판정 없는 측정).
///
/// 시밀러 계약: 타일의 아래 끝행이 위 첫행과, 오른 끝열이 왼 첫열과 이어져야
/// 한다. 2×2 배열에서 그 이음새는 (row h-1 ↔ row h)·(col w-1 ↔ col w)의
/// 인접 픽셀 거리로 측정되고, **내부 기준선**(타일 안의 인접 행·열 거리
/// 평균)과 비교해 이음새가 얼마나 더 어긋나는지로 정규화한다 — 텍스처가
/// 거칠수록 기준선도 커지므로 절대 픽셀 수만으로 판단하지 않는다.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SeamInspect {
    /// 에지 랩 어긋남 픽셀 수 — 이음새(아래→위·오른→왼)에서 임계값을 넘는
    /// 픽셀 수 (세로·가로 이음새 합계, 가로+세로 각 w/h당).
    pub wrap_mismatch_px: usize,
    /// 이음새 임계값 초과 비율(%) — 어긋남 픽셀 / 이음새 픽셀 총수.
    pub seam_mismatch_ratio: i64,
    /// 내부 기준선 — 인접 내부 픽셀 거리 평균 (제곱 근 제외 제곱합).
    pub interior_baseline: i64,
    /// 이음새 평균 거리 (내부 기준선과 같은 척도).
    pub seam_mean_dist: i64,
    /// 판정 입력 — seam_mean_dist ≤ interior_baseline × 비율이면 연속.
    pub continuous: bool,
}

pub fn g8_inspect_seam(tile_rgba: &[u8], w: usize, h: usize, mismatch_threshold: i64) -> SeamInspect {
    let dist2 = |i: usize, j: usize| -> i64 {
        let dr = tile_rgba[i] as i64 - tile_rgba[j] as i64;
        let dg = tile_rgba[i + 1] as i64 - tile_rgba[j + 1] as i64;
        let db = tile_rgba[i + 2] as i64 - tile_rgba[j + 2] as i64;
        dr * dr + dg * dg + db * db
    };
    // 이음새 — 아래 끝행(row h-1) ↔ 위 첫행(row 0)·오른 끝열 ↔ 왼 첫열.
    let mut seam_mismatch = 0usize;
    let mut seam_total = 0usize;
    let mut seam_sum = 0i64;
    for x in 0..w {
        let below = (x) * 4; // row 0
        let above = ((h - 1) * w + x) * 4; // row h-1
        let d = dist2(above, below);
        seam_sum += d;
        seam_total += 1;
        if d > mismatch_threshold * mismatch_threshold {
            seam_mismatch += 1;
        }
    }
    for y in 0..h {
        let right = (y * w) * 4; // col 0
        let left = (y * w + w - 1) * 4; // col w-1
        let d = dist2(left, right);
        seam_sum += d;
        seam_total += 1;
        if d > mismatch_threshold * mismatch_threshold {
            seam_mismatch += 1;
        }
    }
    // 내부 기준선 — 인접 내부 행·열 거리 평균 (이음새 제외).
    let mut interior_sum = 0i64;
    let mut interior_n = 0i64;
    for y in 0..h - 1 {
        for x in 0..w {
            interior_sum += dist2((y * w + x) * 4, ((y + 1) * w + x) * 4);
            interior_n += 1;
        }
    }
    for y in 0..h {
        for x in 0..w - 1 {
            interior_sum += dist2((y * w + x) * 4, (y * w + x + 1) * 4);
            interior_n += 1;
        }
    }
    let interior_baseline = if interior_n == 0 { 0 } else { interior_sum / interior_n };
    let seam_mean_dist = if seam_total == 0 { 0 } else { seam_sum / seam_total as i64 };
    // 연속 판정 — 이음새 평균이 내부 기준선의 3배 이내 (거친 텍스처의 자연
    // 변주를 실패로 세지 않는다; 3배면 시각적으로도 끊긴다).
    let continuous = seam_total > 0
        && interior_baseline == 0
        || seam_mean_dist <= interior_baseline * 3;
    SeamInspect {
        wrap_mismatch_px: seam_mismatch,
        seam_mismatch_ratio: if seam_total == 0 { 0 } else { seam_mismatch as i64 * 100 / seam_total as i64 },
        interior_baseline,
        seam_mean_dist,
        continuous,
    }
}

/// G8 타일 이음새 게이트 — inspect 결과를 판정으로 (strict=false 기본 Warn,
/// strict=true Fail). 실패 조치: Regenerate (seamless 재합성).
pub fn g8_tile_seam(inspect: &SeamInspect, policy: &GatePolicy) -> GateOutcome {
    let failed = !inspect.continuous;
    let detail = format!(
        "seam: mean {} vs interior {} (ratio {:.2}), wrap mismatch {}px ({}% of seam edge) — {}",
        inspect.seam_mean_dist,
        inspect.interior_baseline,
        if inspect.interior_baseline == 0 { 0.0 } else { inspect.seam_mean_dist as f64 / inspect.interior_baseline as f64 },
        inspect.wrap_mismatch_px,
        inspect.seam_mismatch_ratio,
        if inspect.continuous { "연속" } else { "이음새 어긋남 — seamless 재합성 필요" }
    );
    finalize(
        GateId::G8Tile,
        GateAction::Regenerate,
        failed,
        detail,
        policy,
    )
}


/// 전 게이트 독립 실행 (AC#1) — 각 게이트는 서로를 모르고 각자 판정한다.
pub fn run_gates(
    frames: &[RgbaFrame],
    expected_frames: usize,
    pitch_hint: i64,
    preset: Option<&[[u8; 3]]>,
    policy: &GatePolicy,
) -> Vec<GateOutcome> {
    vec![
        g1_sheet_fit(frames, policy),
        g2_pixel_size_gcd(frames, pitch_hint, policy),
        g3_alpha_hygiene(frames, policy),
        g4_frame_registration(frames, policy),
        g5_frame_count(frames, expected_frames, policy),
        g6_palette(frames, preset, policy),
    ]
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

    fn subject_frame(seed_movement: i64) -> RgbaFrame {
        // 32×32: 투명 배경 + 붉은 주체 12×12 (이동 seed_movement px) + 어두운 아웃라인
        let (w, h) = (32usize, 32usize);
        let mut data = vec![0u8; w * h * 4];
        let x0 = (8 + seed_movement) as usize;
        for y in 8..20 {
            for x in x0..x0 + 12 {
                let edge = y == 8 || y == 19 || x == x0 || x == x0 + 11;
                let c = if edge { [40u8, 10, 10] } else { [180u8, 40, 40] };
                put(&mut data, w, x, y, [c[0], c[1], c[2], 255]);
            }
        }
        (w, h, data)
    }

    #[test]
    fn dhash_detects_silhouette_change() {
        let a = subject_frame(0);
        let b = subject_frame(2);
        let same = subject_frame(0);
        let ha = dhash(&a.2, a.0, a.1);
        let hb = dhash(&b.2, b.0, b.1);
        let hc = dhash(&same.2, same.0, same.1);
        assert_eq!(ha, hc, "identical frames hash identically (determinism)");
        assert!(
            dhash_similarity(ha, hb) > 0.55,
            "small movement keeps silhouette similarity above bar"
        );
        // 완전히 다른 이미지: 유사도 급락 — 단색은 dHash가 구별 못 한다(균일 이미지
        // 2장의 해밍은 자의적). 세로 스트라이프(2px 교대 흑/백)는 수평 비교 비트의
        // 절반을 뒤집어 실루엣 유사도를 확실히 끌어내린다.
        let mut stripes = solid(32, 32, [0, 0, 0, 255]);
        for y in 0..32 {
            for x in 0..32 {
                if (x / 2) % 2 == 0 {
                    put(&mut stripes, 32, x, y, [255, 255, 255, 255]);
                }
            }
        }
        let ho = dhash(&stripes, 32, 32);
        assert!(dhash_similarity(ha, ho) < 0.55, "different silhouette drifts");
    }

    #[test]
    fn histogram_and_motion_measure_drift() {
        let a = subject_frame(0);
        let b = solid(32, 32, [240, 240, 20, 255]); // 완전 다른 색
        let ha = rgb_histogram(&a.2, a.0, a.1);
        let hb = rgb_histogram(&b, 32, 32);
        assert!(histogram_intersection(&ha, &hb) < 0.3, "different palettes barely intersect");
        let frames_moving = vec![subject_frame(0), subject_frame(3)];
        let frames_still = vec![subject_frame(0), subject_frame(0)];
        assert!(
            motion_presence(&frames_moving) > motion_presence(&frames_still),
            "movement raises motion presence"
        );
        assert_eq!(motion_presence(&frames_still), 0.0, "identical frames = zero motion");
    }

    fn quiet_metrics() -> SimilarityMetrics {
        // 외부 신호 전부 통과치 (motion 0.5 ≥ 0.01, dHash 1.0 ≥ 0.55, 히스토그램 꺼짐)
        SimilarityMetrics {
            dhash_min: 1.0,
            dhash_mean: 1.0,
            histogram_min: 1.0,
            histogram_mean: 1.0,
            motion_presence: 0.5,
            centroid_sigma_x: 0.0,
            centroid_sigma_y: 0.0,
        }
    }

    #[test]
    fn score_deduction_table_is_exact() {
        // 감점표 단정은 제어된 metrics로 — 외부 신호를 통과치로 고정해 감점 1개씩 격리
        let metrics = quiet_metrics();
        // 프레임수 불일치 1: 100 − 35 − 10 = 55
        let row = score_row("idle", 4, 3, &[], &[], &metrics, &Thresholds::default());
        assert_eq!(row.score, 55.0);
        // 프레임수 불일치 2: 100 − 35 − 20 = 45
        let row = score_row("idle", 4, 2, &[], &[], &metrics, &Thresholds::default());
        assert_eq!(row.score, 45.0);
        // error 1: −13
        let row = score_row("idle", 4, 4, &["e".to_string()], &[], &metrics, &Thresholds::default());
        assert_eq!(row.score, 87.0);
        // warning 1: −3
        let row = score_row("idle", 4, 4, &[], &["w".to_string()], &metrics, &Thresholds::default());
        assert_eq!(row.score, 97.0);
        // 무동작 −12: expected>1 인데 motion 0
        let mut still = metrics.clone();
        still.motion_presence = 0.0;
        let row = score_row("walk", 2, 2, &[], &[], &still, &Thresholds::default());
        assert_eq!(row.score, 88.0);
        // dHash 드리프트 −10
        let mut drift = metrics.clone();
        drift.dhash_min = 0.3;
        let row = score_row("idle", 4, 4, &[], &[], &drift, &Thresholds::default());
        assert_eq!(row.score, 90.0);
        // 히스토그램 −10 (켜진 경우만): threshold 0.5, min 0.3
        let mut hist_metrics = metrics.clone();
        hist_metrics.histogram_min = 0.3;
        let mut hist_thresholds = Thresholds::default();
        hist_thresholds.histogram_min = 0.5;
        let row = score_row("idle", 4, 4, &[], &[], &hist_metrics, &hist_thresholds);
        assert_eq!(row.score, 90.0);
        // 꺼진 히스토그램은 감점 없음 (기본 — 분리력 입증 전)
        let row = score_row("idle", 4, 4, &[], &[], &hist_metrics, &Thresholds::default());
        assert_eq!(row.score, 100.0);
        // 클램프: 불일치 4 + error 2 → 0 하한
        let row = score_row(
            "idle",
            8,
            4,
            &["e".to_string(), "e2".to_string()],
            &[],
            &metrics,
            &Thresholds::default(),
        );
        assert_eq!(row.score, 0.0);
    }

    #[test]
    fn score_ok_requires_all_rows_and_zero_errors() {
        // 전 row ≥90 && error 0 → ok
        let rows = vec![
            ScoreRow { state: "idle".into(), score: 100.0, candidate_rank: 400, expected_frames: 4, found_frames: 4, errors: vec![], warnings: vec![], hints: vec![] },
            ScoreRow { state: "walk".into(), score: 95.0, candidate_rank: 195, expected_frames: 2, found_frames: 2, errors: vec![], warnings: vec![], hints: vec![] },
        ];
        assert!(score_report(&rows).ok);
        // 89점 row 하나 → ok=false (평균 아님 — 전 row 기준이 계약)
        let rows = vec![
            ScoreRow { state: "idle".into(), score: 100.0, candidate_rank: 400, expected_frames: 4, found_frames: 4, errors: vec![], warnings: vec![], hints: vec![] },
            ScoreRow { state: "low".into(), score: 89.0, candidate_rank: 400, expected_frames: 4, found_frames: 4, errors: vec![], warnings: vec![], hints: vec![] },
        ];
        assert!(!score_report(&rows).ok);
        // error가 있으면 점수와 무관하게 불합격 (error 0 계약)
        let rows = vec![ScoreRow {
            state: "broken".into(),
            score: 100.0,
            candidate_rank: 400,
            expected_frames: 4,
            found_frames: 4,
            errors: vec!["boom".into()],
            warnings: vec![],
            hints: vec![],
        }];
        assert!(!score_report(&rows).ok);
    }

    #[test]
    fn correction_hints_are_prompt_sentences() {
        let metrics = similarity_summary(&[subject_frame(0)]);
        let row = score_row(
            "idle",
            4,
            3,
            &["idle: chroma-adjacent residue".to_string()],
            &[],
            &metrics,
            &Thresholds::default(),
        );
        let frame_hint = row
            .hints
            .iter()
            .find(|h| h.starts_with("idle: The previous strip was read as 3 pose(s)"))
            .expect("frame-count hint must be a full prompt sentence");
        assert!(frame_hint.contains("exactly 4 full-body poses"), "hint carries the concrete ask");
        let chroma = row
            .hints
            .iter()
            .find(|h| h.contains("chroma residue"))
            .expect("chroma-adjacent error drives the chroma hint");
        assert!(chroma.contains("idle:"));
        // 힌트는 재생성 프롬프트에 붙일 문장 — 명령문 형태 고정
        assert!(row.hints.iter().all(|h| h.starts_with("idle: ")));
    }

    #[test]
    fn gates_pass_a_clean_row_and_fail_injected_defects() {
        // 정상 행: 16px 블록 정렬 프레임 4장 (블록색이 프레임마다 블록 정렬로 변함 —
        // G2 동일 런 GCD ≥ pitch 충족 가능한 형태. 손그림 프레임은 에지 1px 런 때문에
        // gcd 1이 정답이고, 그런 입력은 G2 Named/설명 경로로 간다.)
        let mut clean: Vec<RgbaFrame> = Vec::new();
        for i in 0..4usize {
            let (w, h) = (32usize, 32usize);
            let mut data = solid(w, h, [0, 0, 0, 0]);
            for y in 0..h {
                for x in 0..w {
                    let block = ((x / 16) + (y / 16)) % 2;
                    let c = match block {
                        0 => [(160 - i * 10) as u8, 40, 40], // 블록 정렬 변화 (프레임별)
                        1 => [40u8, 60 + (i * 10) as u8, 90],
                        _ => unreachable!(),
                    };
                    put(&mut data, w, x, y, [c[0], c[1], c[2], 255]);
                }
            }
            clean.push((w, h, data));
        }
        let policy = GatePolicy { strict: true };
        let outcomes = run_gates(&clean, 4, 16, None, &policy);
        assert_eq!(outcomes.len(), 6);
        for outcome in &outcomes {
            assert_eq!(
                outcome.verdict,
                GateVerdict::Pass,
                "{:?} must pass on a clean block-aligned row: {}",
                outcome.gate.name(),
                outcome.detail
            );
            assert!(outcome.action.is_none());
        }
        // 프레임수 부족 → G5 fail + Regenerate
        let short: Vec<RgbaFrame> = clean[..3].to_vec();
        let outcomes = run_gates(&short, 4, 8, None, &policy);
        let g5 = outcomes.iter().find(|o| o.gate == GateId::G5FrameCount).unwrap();
        assert_eq!(g5.verdict, GateVerdict::Fail);
        assert_eq!(g5.action, Some(GateAction::Regenerate));
        // bbox 어긋남 → G4 fail + Regenerate
        let shifted: Vec<RgbaFrame> = vec![subject_frame(0), subject_frame(9)];
        let outcomes = run_gates(&shifted, 2, 8, None, &policy);
        let g4 = outcomes.iter().find(|o| o.gate == GateId::G4FrameRegistration).unwrap();
        assert_eq!(g4.verdict, GateVerdict::Fail);
        assert_eq!(g4.action, Some(GateAction::Regenerate));
        // 팔레트 초과 → G6 fail + Repalette
        let mut rainbow = solid(32, 32, [0, 0, 0, 0]);
        let mut hue = 0u16;
        for i in 0..40 {
            let (r, g, b) = hsv_to_rgb(hue);
            put(&mut rainbow, 32, (i % 8) * 4, (i / 8) * 4 + 1, [r, g, b, 255]);
            hue += 9;
        }
        let outcomes = run_gates(&[(32, 32, rainbow.clone())], 1, 8, None, &policy);
        let g6 = outcomes.iter().find(|o| o.gate == GateId::G6Palette).unwrap();
        assert_eq!(g6.verdict, GateVerdict::Fail);
        assert_eq!(g6.action, Some(GateAction::Repalette));
    }

    fn hsv_to_rgb(hue_deg: u16) -> (u8, u8, u8) {
        let h = (hue_deg % 360) as f64;
        let c = 255.0;
        let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
        let (r, g, b) = match (h / 60.0) as u32 {
            0 => (c, x, 0.0),
            1 => (x, c, 0.0),
            2 => (0.0, c, x),
            3 => (0.0, x, c),
            4 => (x, 0.0, c),
            _ => (c, 0.0, x),
        };
        (r as u8, g as u8, b as u8)
    }

    #[test]
    fn strict_false_downgrades_fail_to_warn_but_names_the_action() {
        let policy = GatePolicy { strict: false };
        let short: Vec<RgbaFrame> = vec![subject_frame(0), subject_frame(1)];
        let outcomes = run_gates(&short, 4, 8, None, &policy);
        let g5 = outcomes.iter().find(|o| o.gate == GateId::G5FrameCount).unwrap();
        assert_eq!(g5.verdict, GateVerdict::Warn, "측정 분리력 입증 전 기본화 금지 — Warn으로 관측");
        assert_eq!(g5.action, Some(GateAction::Regenerate), "조치는 기록된다 (verdict만 강등)");
    }

    #[test]
    fn named_not_judged_cases() {
        let policy = GatePolicy { strict: true };
        // pitch 힌트 1 = 격자 확신 없음 → G2 Named
        let frame = subject_frame(0);
        let outcomes = run_gates(&[frame], 1, 1, None, &policy);
        let g2 = outcomes.iter().find(|o| o.gate == GateId::G2PixelSizeGcd).unwrap();
        assert!(matches!(g2.verdict, GateVerdict::Named { .. }), "pitch 1 must be named, not judged");
        assert!(g2.action.is_none(), "named carries no action");
        // G8 — T6에서 실측 게이트로 교체 완료 (이월 해제): solid 타일은 통과.
        let solid_tile = vec![90u8; 32 * 32 * 4];
        let g8 = g8_tile_seam(&g8_inspect_seam(&solid_tile, 32, 32, 48), &GatePolicy { strict: false });
        assert!(matches!(g8.verdict, GateVerdict::Pass), "solid 타일은 이음새 연속");
    }

    #[test]
    fn g3_catches_isolated_and_semi_alpha() {
        let (w, h) = (16usize, 16usize);
        let mut data = solid(w, h, [0, 0, 0, 0]);
        // 고립 픽셀: (2,2) — 8방향 이웃 전부 투명
        put(&mut data, w, 2, 2, [255, 0, 0, 255]);
        // 반투명 잔존: (10,10)
        put(&mut data, w, 10, 10, [255, 0, 0, 64]);
        assert_eq!(isolated_opaque_count(&data, w, h), 1);
        assert_eq!(semi_alpha_count(&data), 1);
        let policy = GatePolicy { strict: true };
        let outcome = g3_alpha_hygiene(&[(w, h, data)], &policy);
        assert_eq!(outcome.verdict, GateVerdict::Fail);
        assert_eq!(outcome.action, Some(GateAction::Cleanup));
    }

    #[test]
    fn g2_measures_identical_run_gcd() {
        // 16px 블록 격자: 동일 런 GCD = 16
        let (w, h) = (32usize, 32usize);
        let mut data = vec![0u8; w * h * 4];
        for y in 0..h {
            for x in 0..w {
                let v = if ((x / 16) + (y / 16)) % 2 == 0 { 20u8 } else { 230u8 };
                put(&mut data, w, x, y, [v, v, v, 255]);
            }
        }
        assert_eq!(identical_run_gcd(&data, w, h), 16);
        let policy = GatePolicy { strict: true };
        let outcome = g2_pixel_size_gcd(&[(w, h, data)], 16, &policy);
        assert_eq!(outcome.verdict, GateVerdict::Pass);
    }
}
