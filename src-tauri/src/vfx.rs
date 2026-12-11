//! T8 절차 VFX — 파라미터(색·강도) → 불·연기·물 시트/APNG (CPU 결정론).
//!
//! Pixelbolt(skulitom/Pixelbolt, MIT)식 절차 시뮬 채택 — 연구 §2.4: VFX는
//! 확산 모델이 아니라 절차 시뮬이 정답(GPU 무관·결정론·무료). 본 모듈은
//! 참조 구현을 읽고 포팅한 Rust 결정론 렌더러다 (MIT 라이선스 — 알고리즘
//! 참조 수준의 독자 구현, 원본 코드 미포함).
//!
//! 계약:
//! - **결정론** — 같은 파라미터+시드 → 바이트 동일 프레임 (splitmix64 해시).
//! - 루프 판정은 **loopcheck.rs**(조사 E 수학)가 담당 — 이 모듈은 판정
//!   대상 시퀀스를 생산한다.
//! - 매트·팔레트 경로 아님 — 원하는 알파를 직접 생산한다.
//! - 시트는 SheetLayout 재사용(2^n), APNG는 png 크레이트로 인코딩.


/// splitmix64 — 결정론 해시 노이즈의 근원. 같은 입력 → 같은 출력 (무상태).
fn splitmix64(x: u64) -> u64 {
    let mut z = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// 3입력 해시 — (seed, 좌표, 시간) → u64.
fn hash3(a: u64, b: u64, c: u64) -> u64 {
    splitmix64(a ^ splitmix64(b).wrapping_add(splitmix64(c)))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum VfxKind {
    #[serde(rename = "fire")]
    Fire,
    #[serde(rename = "smoke")]
    Smoke,
    #[serde(rename = "water")]
    Water,
}

impl VfxKind {
    pub fn as_str(self) -> &'static str {
        match self {
            VfxKind::Fire => "fire",
            VfxKind::Smoke => "smoke",
            VfxKind::Water => "water",
        }
    }
    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "fire" => Some(VfxKind::Fire),
            "smoke" => Some(VfxKind::Smoke),
            "water" => Some(VfxKind::Water),
            _ => None,
        }
    }
}

/// 렌더 파라미터 — 색·강도·시드. **같은 파라미터 → 바이트 동일 프레임**(AC#1).
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct VfxParams {
    pub kind: VfxKind,
    pub seed: u64,
    pub frames: usize,
    /// 저역·중간·고역 팔레트 색 — 종류별 기본값에서 변주 가능.
    pub color_low: [u8; 3],
    pub color_mid: [u8; 3],
    pub color_high: [u8; 3],
    /// 강도 0.0~2.0 — 노이즈 진폭·불꽃 높이 배율 (AC#1 파라미터 반영 축).
    pub intensity: f64,
}

impl VfxParams {
    pub fn default_for(kind: VfxKind, seed: u64) -> Self {
        let (low, mid, high) = match kind {
            VfxKind::Fire => ([64, 8, 0], [224, 96, 16], [255, 224, 96]),
            VfxKind::Smoke => ([40, 40, 48], [120, 120, 130], [210, 210, 218]),
            VfxKind::Water => ([8, 24, 96], [40, 120, 200], [160, 230, 255]),
        };
        Self {
            kind,
            seed,
            frames: 8,
            color_low: low,
            color_mid: mid,
            color_high: high,
            intensity: 1.0,
        }
    }
}

/// 값 노이즈 — 격자 해시 + smoothstep 보간 (coarse 격자로 덩어리 형태).
fn value_noise(seed: u64, x: i64, y: i64, frame: i64, cell: i64, scale: f64) -> f64 {
    let fx = x as f64 / cell as f64 * scale;
    let fy = (y + frame) as f64 / cell as f64 * scale;
    let x0 = fx.floor() as i64;
    let y0 = fy.floor() as i64;
    let tx = smooth(fx - x0 as f64);
    let ty = smooth(fy - y0 as f64);
    let h = |xx: i64, yy: i64| -> f64 {
        (hash3(seed, xx as u64, yy as u64) % 10000) as f64 / 10000.0
    };
    let v00 = h(x0, y0);
    let v10 = h(x0 + 1, y0);
    let v01 = h(x0, y0 + 1);
    let v11 = h(x0 + 1, y0 + 1);
    let top = v00 + (v10 - v00) * tx;
    let bottom = v01 + (v11 - v01) * tx;
    top + (bottom - top) * ty
}

fn smooth(t: f64) -> f64 {
    t * t * (3.0 - 2.0 * t)
}

/// 팔레트 램프 — low→mid→high 3정지점 선형 보간.
fn ramp(v: f64, p: &VfxParams) -> [u8; 4] {
    let v = v.clamp(0.0, 1.0);
    let (lo, mid, hi) = (p.color_low, p.color_mid, p.color_high);
    let lerp = |a: u8, b: u8, t: f64| -> u8 {
        (a as f64 + (b as f64 - a as f64) * t).clamp(0.0, 255.0) as u8
    };
    if v < 0.5 {
        let t = v / 0.5;
        [lerp(lo[0], mid[0], t), lerp(lo[1], mid[1], t), lerp(lo[2], mid[2], t), 255]
    } else {
        let t = (v - 0.5) / 0.5;
        [lerp(mid[0], hi[0], t), lerp(mid[1], hi[1], t), lerp(mid[2], hi[2], t), 255]
    }
}

/// 프레임 하나 렌더 — w×h RGBA. 결정론 (params + frame_idx의 순수 함수).
pub fn render_frame(params: &VfxParams, frame_idx: usize, w: usize, h: usize) -> Vec<u8> {
    let mut out = vec![0u8; w * h * 4];
    let intensity = params.intensity.clamp(0.0, 2.0);
    let frame = frame_idx as i64;
    for y in 0..h {
        // 세로 진행: 아래에서 위로 — y 좌표를 뒤집어 아래가 바닥.
        let fy = (h - 1 - y) as f64 / h as f64;
        for x in 0..w {
            let base = match params.kind {
                VfxKind::Fire => {
                    // 화염: 바닥 강하고 꼭대기로 갈수록 감쇠 + 플리커.
                    let n = value_noise(params.seed, x as i64, y as i64, frame, 12, 1.0 + intensity);
                    let flick = value_noise(
                        params.seed ^ 0xF17E,
                        x as i64,
                        y as i64,
                        frame,
                        6,
                        2.0 + intensity,
                    );
                    let shape = 1.0 - fy; // 아래(1)→위(0)
                    let v = (n * 0.7 + flick * 0.3) * shape.powf(0.7) * intensity * 1.4
                        + fy * fy * 0.35;
                    v
                }
                VfxKind::Smoke => {
                    // 연기: 느린 상승 + 넓은 확산, 알파가 부드럽게 감쇠.
                    let n = value_noise(params.seed, x as i64, y as i64, frame, 18, 1.2);
                    let shape = 1.0 - fy;
                    let v = (n * shape.powf(1.2) * intensity * 1.1 + fy * 0.2).min(1.0);
                    v
                }
                VfxKind::Water => {
                    // 물: 두 개의 정현파 간섭 + 노이즈 (수면 반짝임).
                    let fx = x as f64;
                    let phase = (fx / w as f64 * std::f64::consts::TAU
                        * (1.0 + intensity)
                        + frame as f64 * std::f64::consts::TAU / params.frames.max(1) as f64)
                        .sin();
                    let n = value_noise(params.seed, x as i64, y as i64, frame, 10, 1.5);
                    let v = 0.5 + phase * 0.25 + (n - 0.5) * intensity * 0.4;
                    v
                }
            };
            let i = (y * w + x) * 4;
            let [r, g, b, a] = ramp(base.clamp(0.0, 1.0), params);
            out[i] = r;
            out[i + 1] = g;
            out[i + 2] = b;
            // 연기만 알파 변주 — 불·물은 불투명 텍스처.
            out[i + 3] = if params.kind == VfxKind::Smoke {
                (base.clamp(0.15, 1.0) * 255.0) as u8
            } else {
                a
            };
        }
    }
    out
}

/// 전 프레임 렌더 — 결정론 시퀀스.
pub fn render_frames(params: &VfxParams, w: usize, h: usize) -> Vec<(usize, usize, Vec<u8>)> {
    (0..params.frames)
        .map(|f| (w, h, render_frame(params, f, w, h)))
        .collect()
}

/// 시트 조립 — SheetLayout 재사용 (2^n 캔버스).
pub fn assemble_vfx_sheet(
    frames: &[(usize, usize, Vec<u8>)],
    cell_size: usize,
    asset_id: &str,
) -> Result<crate::unity_meta::UnityDeliverable, String> {
    if frames.is_empty() {
        return Err("빈 VFX 프레임 — 조립 불가 (No Silent Fallback)".into());
    }
    let sources: Vec<crate::unity_meta::SourceFrame> =
        frames.iter().map(|(w, h, rgba)| (*w, *h, rgba.clone())).collect();
    let timeline = crate::unity_meta::StateTimeline {
        state: "vfx".to_string(),
        instances: (0..frames.len())
            .map(|i| crate::unity_meta::CellKey::at(i, 0.0))
            .collect(),
    };
    let req = crate::unity_meta::DeliverableRequest {
        sources: &sources,
        states: &[timeline],
        cell_width: cell_size,
        cell_height: cell_size,
        tile_size: cell_size as u32,
        fps: crate::unity_meta::DEFAULT_FPS,
        asset_id,
        base_name: asset_id,
        game_input: "keyboard",
        frame_variant: "pixel",
        curation_applied: false,
        generation_params: &serde_json::json!({
            "vfx": { "frames": frames.len(), "procedural": true, "deterministic": true }
        }),
        detail_bias: true,
    };
    crate::unity_meta::generate_deliverable(&req)
}

/// APNG 인코딩 — png 크레이트 0.18 set_animated/set_frame_delay (애니메이션 산출물).
pub fn encode_apng(
    frames: &[(usize, usize, Vec<u8>)],
    delay_ms: u16,
) -> Result<Vec<u8>, String> {
    if frames.is_empty() {
        return Err("빈 프레임 — APNG 인코딩 불가 (No Silent Fallback)".into());
    }
    let (w, h, _) = frames[0];
    for (fw, fh, rgba) in frames {
        if (*fw, *fh) != (w, h) || rgba.len() != w * h * 4 {
            return Err(format!(
                "프레임 크기 불일치 {}x{} vs {}x{} (len {}) — 첫 프레임과 같아야 한다",
                fw, fh, w, h, rgba.len()
            ));
        }
    }
    let mut buf = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut buf, w as u32, h as u32);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder
            .set_animated(frames.len() as u32, 0) // 0 = 무한 반복
            .map_err(|e| format!("APNG set_animated 실패: {e}"))?;
        let mut writer = encoder
            .write_header()
            .map_err(|e| format!("APNG 헤더 실패: {e}"))?;
        for (_, _, rgba) in frames {
            writer
                .set_frame_delay(delay_ms, 1000)
                .map_err(|e| format!("APNG set_frame_delay 실패: {e}"))?;
            writer
                .write_image_data(rgba)
                .map_err(|e| format!("APNG 프레임 실패: {e}"))?;
        }
        writer.finish().map_err(|e| format!("APNG 완료 실패: {e}"))?;
    }
    // 산출 자체검증 — acTL 청크가 없으면 APNG가 아니다 (조용한 손상 금지).
    debug_assert!(is_apng(&buf), "APNG 인코더가 acTL을 쓰지 않았다");
    Ok(buf)
}

/// APNG 바이트 시그니처 — acTL 청크 존재 확인 (진짜 APNG인지).
#[allow(dead_code)]
pub fn is_apng(bytes: &[u8]) -> bool {
    let sig = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    if bytes.len() < 8 || bytes[..8] != sig {
        return false;
    }
    bytes.windows(4).any(|w| w == b"acTL")
}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::loopcheck::{self, LoopKind};

    /// AC#1 — 같은 시드·다른 파라미터 → 다른 프레임 (결정론은 유지).
    #[test]
    fn parameter_change_reflects_in_frames() {
        let base = VfxParams { seed: 42, intensity: 1.0, ..VfxParams::default_for(VfxKind::Fire, 42) };
        let hotter = VfxParams { intensity: 2.0, ..base.clone() };
        let hue_shift = VfxParams {
            color_mid: [40, 200, 40],
            ..base.clone()
        };
        let a = render_frame(&base, 3, 32, 32);
        let b = render_frame(&hotter, 3, 32, 32);
        let c = render_frame(&hue_shift, 3, 32, 32);
        assert_ne!(a, b, "강도 변경이 프레임에 반영되어야 한다 (AC#1)");
        assert_ne!(a, c, "색 변경이 프레임에 반영되어야 한다 (AC#1)");
        // 결정론 — 같은 파라미터+시드 → 같은 프레임.
        let a2 = render_frame(&base, 3, 32, 32);
        assert_eq!(a, a2, "결정론 위반 — 같은 입력에 다른 출력");
    }

    /// AC#2 — 시트 출력 (SheetLayout 재사용, 2^n).
    #[test]
    fn vfx_sheet_assembles() {
        let params = VfxParams::default_for(VfxKind::Fire, 7);
        let frames = render_frames(&params, 32, 32);
        assert_eq!(frames.len(), 8);
        let d = assemble_vfx_sheet(&frames, 32, "t8-fire").unwrap();
        assert!(d.layout.sheet_width.is_power_of_two());
        assert!(d.layout.sheet_height.is_power_of_two());
        assert_eq!(d.layout.cells.len(), 8);
        let manifest: serde_json::Value = serde_json::from_str(&d.manifest_json).unwrap();
        assert_eq!(
            manifest["frame_layout"]["vfx"]["frames"].as_array().unwrap().len(),
            8
        );
    }

    /// APNG 출력 — acTL 청크 존재 (진짜 APNG) + 프레임 수 일치.
    #[test]
    fn apng_encoding_produces_actl() {
        let params = VfxParams::default_for(VfxKind::Water, 11);
        let frames = render_frames(&params, 32, 32);
        let apng = encode_apng(&frames, 80).unwrap();
        assert!(is_apng(&apng), "acTL 청크가 없다 — APNG 아니다");
        assert!(apng.len() > frames.len() * 32 * 32 * 4 / 10, "APNG가 비정상적으로 작다");
    }

    /// T8 루프 판정 — fire 시퀀스가 loop 수학으로 판정되는 물증 (핵심 가치).
    #[test]
    fn t8_fire_frames_judged_by_loop_math() {
        let params = VfxParams::default_for(VfxKind::Fire, 21);
        let frames = render_frames(&params, 32, 32);
        let refs: Vec<&(usize, usize, Vec<u8>)> = frames.iter().collect();
        let report = loopcheck::judge(&refs);
        eprintln!(
            "[loopcheck-fire] kind={} period={} periodicity={:.3} required={:.3} seam={:.2} drawings={}",
            report.kind.as_str(),
            report.period,
            report.periodicity,
            report.required,
            report.seam_ratio,
            report.drawings
        );
        // 불 시뮬은 위로 스크롤되는 결정론 필드라 모션이 존재한다 —
        // presence 0으로 루프 판정이 무효화되면 안 된다.
        assert!(
            report.periodicity > 0.0,
            "periodicity가 0 — 시뮬 모션이 프레임에 반영 안 됨"
        );
        assert!(
            matches!(report.kind, LoopKind::Loop | LoopKind::Partial),
            "불 시퀀스 판정: {:?}",
            report.kind
        );
    }

    /// 연기·물도 루프 수학에 유의미한 모션을 준다.
    #[test]
    fn smoke_and_water_have_motion() {
        for kind in [VfxKind::Smoke, VfxKind::Water] {
            let params = VfxParams::default_for(kind, 33);
            let frames = render_frames(&params, 32, 32);
            let refs: Vec<&(usize, usize, Vec<u8>)> = frames.iter().collect();
            let report = loopcheck::judge(&refs);
            eprintln!(
                "[loopcheck-{0}] kind={1} periodicity={2:.3}",
                kind.as_str(),
                report.kind.as_str(),
                report.periodicity
            );
            assert!(report.periodicity > 0.0, "{0} 모션 부재", kind.as_str());
        }
    }
}
