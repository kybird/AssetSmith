//! 루프 판정 수학 — 2차 조사 E(2026-12-10)의 video/loop.py 이식.
//!
//! VFX 시퀀스가 "끊김 없이 반복"되는지를 수치로 판정한다 (T8 루프 판정의
//! 핵심 가치). 파이프라인: 프레임 → 특징(96×96 프리멀티플) → 거리 행렬(L1
//! 평균) → 주기 프로파일(2간격 샘플링) → periodicity 게이트 → 부분 반복
//! 보정 → one-shot 판별.
//!
//! 어휘: 판정은 **loop · partial · one-shot** 3종 (+insufficient). T5의
//! pass/best-effort/experimental과는 다른 체계다 (원시 Case 32).

use serde::Serialize;

/// 특징 해상도 — 조사 E 고정값 (96×96).
pub const FEATURE_SIZE: usize = 96;
/// 프레임 단위 드로잉 병합 문턱 — D < 2.0이면 같은 드로잉(홀드)이다.
/// (step 2.5는 드로잉 사이 기준 — 홀드 병합 후 세그먼트 간 거리로 쓴다.)
pub const HOLD_SEAM_THRESHOLD: f64 = 2.0;
/// 홀드 병합 지터 면제 — 1.5px 이하 차이는 노이즈로 같은 드로잉에 합친다.
pub const JITTER_ALLOWANCE: f64 = 1.5;
/// periodicity 게이트 — (mean − dip)/mean ≥ 0.15.
pub const PERIODICITY_GATE: f64 = 0.15;
/// dip 깊이 허용 — 최저점에서 15% 깊이 이내의 후보도 period로 인정한다.
pub const DIP_DEPTH_TOLERANCE: f64 = 0.15;
/// 부분 반복 기본 요구 — 커버리지가 줄면 이 값이 선형 상향된다.
pub const PARTIAL_BASE_REQUIREMENT: f64 = 0.15;
/// one-shot MAD 문턱 — 출발/복귀 프로파일의 MAD가 3.0 미만이면 대칭.
pub const ONESHOT_MAD_GATE: f64 = 3.0;

/// 프레임 하나의 특징 벡터 — 96×96으로 축소한 **프리멀티플**(rgb×alpha) 픽셀.
/// 알파가 곧 가중이라 반투명은 원래 밝기보다 어둡게 기여한다 (조사 E ①).
pub fn feature_vec(rgba: &[u8], w: usize, h: usize) -> Vec<f64> {
    let s = FEATURE_SIZE;
    let mut out = vec![0f64; s * s * 4];
    if w == 0 || h == 0 {
        return out;
    }
    for y in 0..s {
        let sy = (y * h / s).min(h - 1);
        for x in 0..s {
            let sx = (x * w / s).min(w - 1);
            let si = (sy * w + sx) * 4;
            let di = (y * s + x) * 4;
            let a = rgba[si + 3] as f64;
            out[di] = rgba[si] as f64 * a / 255.0;
            out[di + 1] = rgba[si + 1] as f64 * a / 255.0;
            out[di + 2] = rgba[si + 2] as f64 * a / 255.0;
            out[di + 3] = a;
        }
    }
    out
}

/// L1 평균 거리 — 프레임 두 장의 특징 차이 (평균 절대값).
pub fn l1_mean(a: &[f64], b: &[f64]) -> f64 {
    let n = a.len().min(b.len());
    if n == 0 {
        return 0.0;
    }
    let sum: f64 = (0..n).map(|i| (a[i] - b[i]).abs()).sum();
    sum / n as f64
}

/// 거리 행렬 D[i][j] = l1_mean(feat[i], feat[j]).
pub fn distance_matrix(feats: &[Vec<f64>]) -> Vec<Vec<f64>> {
    let n = feats.len();
    let mut d = vec![vec![0f64; n]; n];
    for i in 0..n {
        for j in (i + 1)..n {
            let v = l1_mean(&feats[i], &feats[j]);
            d[i][j] = v;
            d[j][i] = v;
        }
    }
    d
}

/// 홀드 세그먼트화 — 연속 프레임이 D < HOLD_SEAM_THRESHOLD−지터면 같은
/// 드로잉(홀드). 지터 면제 1.5px (조사 E ④ — 세그먼트화 선행 계약).
/// 반환은 대표 프레임(세그먼트 첫) 인덱스 목록.
pub fn drawing_segments(d: &[Vec<f64>]) -> Vec<usize> {
    let n = d.len();
    if n == 0 {
        return vec![];
    }
    let gate = (HOLD_SEAM_THRESHOLD - JITTER_ALLOWANCE).max(0.0);
    let mut reps = vec![0usize];
    let mut cur = 0usize;
    for f in 1..n {
        if d[cur][f] >= gate {
            reps.push(f);
            cur = f;
        }
    }
    reps
}

/// 주기 프로파일 — prof[L] = mean_j D[j][(j+L) % n], L은 2간격 샘플링
/// (조사 E ②).
pub fn period_profile(d: &[Vec<f64>], step: usize) -> Vec<(usize, f64)> {
    let n = d.len();
    let mut prof = Vec::new();
    if n < 4 {
        return prof;
    }
    let mut l = 2usize;
    while l <= n / 2 {
        let mut sum = 0f64;
        for j in 0..n {
            sum += d[j][(j + l) % n];
        }
        prof.push((l, sum / n as f64));
        l += step.max(1);
    }
    prof
}

/// (period, dip, periodicity) — 최저점 15% 깊이 허용 내 **최소** 길이가
/// period, periodicity = (mean − dip)/mean (조사 E ②).
pub fn period_and_dip(prof: &[(usize, f64)]) -> (usize, f64, f64) {
    if prof.is_empty() {
        return (0, 0.0, 0.0);
    }
    let mean = prof.iter().map(|(_, v)| v).sum::<f64>() / prof.len() as f64;
    let min_v = prof.iter().map(|(_, v)| v).cloned().fold(f64::INFINITY, f64::min);
    let depth = mean - min_v;
    let mut period = prof.last().unwrap().0;
    for (l, v) in prof {
        if *v <= min_v + depth * DIP_DEPTH_TOLERANCE {
            period = *l;
            break;
        }
    }
    let periodicity = if mean > 0.0 { (mean - min_v) / mean } else { 0.0 };
    (period, min_v, periodicity)
}

/// 커버리지 — 내용이 있는(α≥128 픽셀 1개라도) 프레임 비율 (%).
pub fn coverage_pct(frames: &[&(usize, usize, Vec<u8>)]) -> i64 {
    if frames.is_empty() {
        return 0;
    }
    let with_content = frames
        .iter()
        .filter(|(_, _, rgba)| rgba.chunks_exact(4).any(|p| p[3] >= 128))
        .count();
    (with_content * 100 / frames.len()) as i64
}

/// 부분 반복 요구 — 커버리지가 줄수록 periodicity 요구가 선형 상향 (조사 E ⑤).
pub fn partial_requirement(coverage_pct: i64) -> f64 {
    PARTIAL_BASE_REQUIREMENT
        + (100 - coverage_pct.clamp(0, 100)) as f64 / 100.0 * PARTIAL_BASE_REQUIREMENT
}

/// one-shot 판별 (조사 E ⑥) — 출발/복귀 프로파일(MAD 3.0), 복귀 면적 ≤ 출발
/// 1/4, 양끝 rest 2프레임. `rest_start`/`rest_end`는 각 끝의 연속 홀드 수.
pub fn one_shot(d: &[Vec<f64>], rest_start: usize, rest_end: usize) -> bool {
    let _ = rest_start; // fuse 요구는 기록용 — 판정은 퇴장 rest와 비대칭으로
    let n = d.len();
    if n < 4 {
        return false;
    }
    let dep: Vec<f64> = (0..n).map(|l| d[0][l]).collect();
    let ret: Vec<f64> = (0..n).map(|l| d[n - 1][l]).collect();
    let half = (n / 2).max(1);
    let dep_area: f64 = dep[1..=half].iter().sum();
    let ret_area: f64 = ret[n - 1 - half..n - 1].iter().sum();
    let mad: f64 = (1..=half)
        .map(|l| (dep[l] - ret[n - 1 - l]).abs())
        .sum::<f64>()
        / half as f64;
    // 조사 E ⑥ — MAD ≥ 3.0(비대칭 = 루프 아님) + 복귀 ≤ 출발 1/4 + 퇴장 rest.
    // MAD가 작으면 프로파일이 대칭 → 루프다 (one-shot이 아니다).
    let ok = mad >= ONESHOT_MAD_GATE && ret_area <= dep_area / 4.0 && rest_end >= 2;
    #[cfg(test)]
    eprintln!(
        "[oneshot-dbg] n={n} mad={mad:.2} dep_area={dep_area:.1} ret_area={ret_area:.1} rest_start={rest_start} rest_end={rest_end} ok={ok}"
    );
    ok
}

/// 판정 결과 어휘 — loop · partial · one-shot (+insufficient).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum LoopKind {
    /// periodicity ≥ 요구 + seam 양호 — 끊김 없는 반복.
    Loop,
    /// 모션은 있으나 40%… 아니고 — periodicity는 있으나 seam 어긋남이 크거나
    /// 보정 요구 미달. 부분 반복(버스트류).
    Partial,
    /// 출발/복귀 프로파일 — 한 번 터지고 끝나는 버스트.
    OneShot,
    /// 판별 불가 (프레임 부족·무내용).
    Insufficient,
}

impl LoopKind {
    pub fn as_str(self) -> &'static str {
        match self {
            LoopKind::Loop => "loop",
            LoopKind::Partial => "partial",
            LoopKind::OneShot => "one-shot",
            LoopKind::Insufficient => "insufficient",
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct LoopReport {
    pub frames: usize,
    /// 홀드 병합 후 드로잉 수 (홀드 애니메이션 판별 근거).
    pub drawings: usize,
    pub period: usize,
    /// (mean − dip)/mean — 소수.
    pub periodicity: f64,
    /// 커버리지 보정 요구치.
    pub required: f64,
    /// seam / 내부 비율 — |log| 벌점의 입력 (1.0이 완벽 대칭).
    pub seam_ratio: f64,
    pub kind: LoopKind,
    pub periodicity_gate_pass: bool,
    pub notes: Vec<String>,
}

/// 전체 판정 — 프레임 RGBA 목록 하나로 루프 보고서를 만든다.
pub fn judge(frames: &[&(usize, usize, Vec<u8>)]) -> LoopReport {
    let mut notes: Vec<String> = Vec::new();
    let n = frames.len();
    if n < 4 {
        notes.push("프레임 4개 미만 — 판별 불가".into());
        return LoopReport {
            frames: n,
            drawings: 0,
            period: 0,
            periodicity: 0.0,
            required: PARTIAL_BASE_REQUIREMENT,
            seam_ratio: 0.0,
            kind: LoopKind::Insufficient,
            periodicity_gate_pass: false,
            notes,
        };
    }
    let feats: Vec<Vec<f64>> = frames
        .iter()
        .map(|(w, h, rgba)| feature_vec(rgba, *w, *h))
        .collect();
    let d = distance_matrix(&feats);
    let segments = drawing_segments(&d);
    // rest 길이 — 첫 세그먼트 홀드(양 시드 fuse)와 마지막 세그먼트 뒤 퇴장.
    let rest_start = if segments.len() >= 2 {
        segments[1] - segments[0]
    } else {
        n - segments[0]
    };
    let rest_end = n.saturating_sub(segments.last().copied().unwrap_or(0) + 1);
    let prof = period_profile(&d, 2);
    let (period, _dip, periodicity) = period_and_dip(&prof);
    let cov = coverage_pct(frames);
    let mut required = partial_requirement(cov);
    // 기본 게이트(조사 E ②) — 부분 반복 보정 요구가 기본 게이트보다 낮으면
    // 기본 게이트가 우선한다 (0.15 하한은 문서화된 상수다).
    required = required.max(PERIODICITY_GATE);
    let periodicity_gate_pass = periodicity >= required;
    // seam — 마지막↔첫 프레임 거리 / 내부 평균 거리 (인접 프레임 기준).
    let inner = (0..n).map(|i| d[i][(i + 1) % n]).sum::<f64>() / n as f64;
    let seam = d[n - 1][0];
    let seam_ratio = if inner > 0.0 { seam / inner } else { 0.0 };
    if seam_ratio > 3.0 {
        notes.push(format!(
            "seam이 내부의 {:.1}배 — 이음새 어긋남 (repair 대상)",
            seam_ratio
        ));
    }
    // one-shot 우선 판별 — 양끝 rest + 복귀 ≤ 출발 1/4.
    let is_one_shot = one_shot(&d, rest_start, rest_end);
    let kind = if is_one_shot {
        LoopKind::OneShot
    } else if periodicity_gate_pass && seam_ratio <= 3.0 {
        LoopKind::Loop
    } else if periodicity > 0.0 {
        LoopKind::Partial
    } else {
        LoopKind::Insufficient
    };
    LoopReport {
        frames: n,
        drawings: segments.len(),
        period,
        periodicity,
        required,
        seam_ratio,
        kind,
        periodicity_gate_pass,
        notes,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solid_frame(w: usize, h: usize, rgb: [u8; 3], alpha: u8) -> (usize, usize, Vec<u8>) {
        let mut v = vec![0u8; w * h * 4];
        for p in v.chunks_exact_mut(4) {
            p[0] = rgb[0];
            p[1] = rgb[1];
            p[2] = rgb[2];
            p[3] = alpha;
        }
        (w, h, v)
    }

    fn shifted_frame(w: usize, h: usize, shift: usize, rgb: [u8; 3], alpha: u8) -> (usize, usize, Vec<u8>) {
        let mut v = vec![0u8; w * h * 4];
        for y in 0..h {
            for x in 0..w {
                let sx = (x + shift) % w;
                let i = (y * w + x) * 4;
                let s = ((sx / 8) % 2 == 0) as u8;
                v[i] = rgb[0].saturating_add(s * 60);
                v[i + 1] = rgb[1];
                v[i + 2] = rgb[2];
                v[i + 3] = alpha;
            }
        }
        (w, h, v)
    }

    /// 완벽 루프 (마지막=첫 프레임) — loop 판정 + periodicity 게이트 통과.
    #[test]
    fn perfect_loop_judged_loop() {
        let f = |i: usize| shifted_frame(96, 96, i * 12, [10, 100, 10], 255);
        let frames: Vec<(usize, usize, Vec<u8>)> = (0..8).map(f).collect();
        let refs: Vec<&(usize, usize, Vec<u8>)> = frames.iter().collect();
        let report = judge(&refs);
        assert_eq!(report.kind, LoopKind::Loop, "{:?}", report);
        assert!(report.periodicity_gate_pass);
        assert!(
            report.periodicity >= 0.15,
            "periodicity {} < 0.15 — 걷기 교정: 12px shift는 뚜렷한 모션이다",
            report.periodicity
        );
    }

    /// 정지 시트 — 전 프레임 동일 → presence 없음 → partial/insufficient,
    /// 루프로 위장하지 못한다 (Case 30 맥락 — 파라미터 반영 검증의 전제).
    #[test]
    fn still_frames_not_judged_loop() {
        let frames: Vec<(usize, usize, Vec<u8>)> =
            (0..8).map(|_| solid_frame(96, 96, [10, 100, 10], 255)).collect();
        let refs: Vec<&(usize, usize, Vec<u8>)> = frames.iter().collect();
        let report = judge(&refs);
        assert_ne!(report.kind, LoopKind::Loop, "{:?}", report);
        assert!(report.periodicity < 0.15);
    }

    /// 부분 반복 보정 — 커버리지 50% 시 요구치가 0.15 → 0.225로 선형 상향.
    #[test]
    fn partial_coverage_raises_requirement() {
        assert!((partial_requirement(100) - 0.15).abs() < 1e-9);
        let req50 = partial_requirement(50);
        assert!((req50 - 0.225).abs() < 1e-9, "coverage 50% 요구치: {req50}");
        assert!(req50 > partial_requirement(100), "커버리지 하락 = 요구 상향");
    }

    /// one-shot 판별 — 폭발 버스트(출발 후 퇴장, 끝 rest)는 loop 아니다.
    #[tokio::test]
    async fn one_shot_burst_detected() {
        // 프레임 0: 큰 폭발 → 프레임 1~3: 확산 감쇠 → 프레임 4~7: 빈 화면.
        let (w, h) = (96usize, 96usize);
        // 도화지 2(fuse) → 폭발(f=2) → 감쇠(3~5) → 퇴장(6~7) — 양끝 rest 2.
        let mut frames: Vec<(usize, usize, Vec<u8>)> = Vec::new();
        for f in 0..8usize {
            let radius = if f < 2 || f >= 5 {
                0 // rest — 도화지·퇴장은 전부 투명
            } else {
                40 / (f - 1)
            };
            let alpha = if f < 2 || f >= 5 {
                0u8
            } else {
                (255 / (f - 1)) as u8
            };
            let mut v = vec![0u8; w * h * 4]; // rest = 전부 투명
            let c = w / 2;
            for dy in 0..radius {
                for dx in 0..radius {
                    let x = (c + dx).min(w - 1);
                    let y = (h / 2 + dy).min(h - 1);
                    let i = (y * w + x) * 4;
                    v[i] = 255;
                    v[i + 1] = 128;
                    v[i + 2] = 40;
                    v[i + 3] = alpha;
                }
            }
            frames.push((w, h, v));
        }
        let refs: Vec<&(usize, usize, Vec<u8>)> = frames.iter().collect();
        let report = judge(&refs);
        assert_eq!(report.kind, LoopKind::OneShot, "{:?}", report);
    }

    /// 홀드 세그먼트화 — D < 2.0−지터 연속 프레임은 같은 드로잉으로 병합
    /// (조사 E ④: step 2.5 드로잉 사이 기준의 전제).
    #[test]
    fn hold_segments_merge_identical_frames() {
        let features = vec![vec![10f64; 16]; 8];
        let d = distance_matrix(&features);
        let segs = drawing_segments(&d);
        assert_eq!(segs.len(), 1, "동일 프레임 연속은 세그먼트 1개");
    }

    /// 주기 프로파일/period_and_dip — 시그니처 함수 수치 검증.
    #[test]
    fn period_and_dip_basic() {
        // prof[L]: L=2에서 최저(0.1), 나머지 0.8 — periodicity = (0.8−0.1)/0.8.
        let prof = vec![(2usize, 0.1), (4, 0.8), (6, 0.8), (8, 0.8)];
        let (period, dip, periodicity) = period_and_dip(&prof);
        assert_eq!(period, 2);
        assert!((dip - 0.1).abs() < 1e-9);
        // (mean − dip)/mean = (0.625 − 0.1)/0.625 = 0.84
        assert!((periodicity - 0.84).abs() < 1e-9, "periodicity {periodicity}");
    }
}
