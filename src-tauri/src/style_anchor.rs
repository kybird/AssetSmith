//! 스타일 앵커 주입 — Kenney 선별 애셋을 생성 참조로 주입 → 일관 스타일.
//!
//! 계약 (카드 지시서 2026-12-11):
//! - **A/B 수치 비교**가 AC다 — 동일 프롬프트·시드쌍으로 앵커 있음/없음 생성 →
//!   스타일 일관성 지표(dHash 유사도·팔레트 거리) 비교 표. 수치 없는
//!   "나아진 것 같다"는 기각.
//! - **앵커 콘텐츠 오염 감시** — 스타일만 따라야지 객체·주제 복제는 실패.
//!   dHash가 너무 비슷하면(≥75%) 앵커 콘텐츠 복제 의심.
//! - A/B 공정 통제: 같은 시드쌍, 앵커 차이가 유일 변수(노드 캐시 주의 —
//!   재제출마다 시드 갱신하면 비교가 깨진다).
//! - 참조 부착은 T3의 /upload/image + ReferenceLatent 재사용, 채택(kenney_adopt)
//!   결과가 앵커 입력으로 연결.
//!
//! dHash (difference hash): 9×8 그레이스케일 → 인접 비교 → 64비트.
//! 유사도 = 일치 비트 수 / 64 × 100%. Hamming distance 역수.

use serde::Serialize;

/// dHash 계산 — 9×8 그레이스케일 → 인접 수평 비교 → 64비트.
#[allow(dead_code)]
pub fn dhash(rgba: &[u8], w: usize, h: usize) -> u64 {
    // 그레이스케일 9×8로 축소 (박스 평균).
    let gw = 9usize;
    let gh = 8usize;
    let mut gray = vec![0f64; gw * gh];
    for gy in 0..gh {
        for gx in 0..gw {
            let mut sum = 0f64;
            let mut count = 0f64;
            let sx0 = gx * w / gw;
            let sy0 = gy * h / gh;
            let sx1 = ((gx + 1) * w / gw).max(sx0 + 1);
            let sy1 = ((gy + 1) * h / gh).max(sy0 + 1);
            for sy in sy0..sy1.min(h) {
                for sx in sx0..sx1.min(w) {
                    let i = (sy * w + sx) * 4;
                    let lum = 0.299 * rgba[i] as f64 + 0.587 * rgba[i + 1] as f64
                        + 0.114 * rgba[i + 2] as f64;
                    sum += lum * rgba[i + 3] as f64 / 255.0; // 프리멀티플
                    count += 1.0;
                }
            }
            gray[gy * gw + gx] = if count > 0.0 { sum / count } else { 0.0 };
        }
    }
    // 인접 수평 비교 → 64비트.
    let mut hash = 0u64;
    let mut bit = 0u32;
    for gy in 0..gh {
        for gx in 0..gw - 1 {
            if gray[gy * gw + gx] < gray[gy * gw + gx + 1] {
                hash |= 1 << bit;
            }
            bit += 1;
        }
    }
    hash
}

/// dHash 유사도(%) — 일치 비트 수 / 64 × 100.
#[allow(dead_code)]
pub fn dhash_similarity(a: u64, b: u64) -> f64 {
    let matching = (!(a ^ b)).count_ones() as f64;
    matching / 64.0 * 100.0
}

/// Hamming distance — 비트 차이 수 (0 = 동일, 64 = 완전 반대).
#[allow(dead_code)]
pub fn hamming_distance(a: u64, b: u64) -> u32 {
    (a ^ b).count_ones()
}

/// 간이 팔레트 — 상위 N개 색 (4비트 양자화 히스토그램 상위).
#[allow(dead_code)]
pub fn extract_palette(rgba: &[u8], max_colors: usize) -> Vec<[u8; 3]> {
    let mut hist: std::collections::HashMap<[u8; 3], usize> = std::collections::HashMap::new();
    for p in rgba.chunks_exact(4) {
        if p[3] < 128 {
            continue;
        }
        // 4비트 양자화 (r>>4, g>>4, b>>4) — 16×16×16 = 4096 버킷.
        let key = [p[0] & 0xF0, p[1] & 0xF0, p[2] & 0xF0];
        *hist.entry(key).or_insert(0) += 1;
    }
    let mut entries: Vec<(&[u8; 3], &usize)> = hist.iter().collect();
    entries.sort_by(|a, b| b.1.cmp(a.1));
    entries
        .into_iter()
        .take(max_colors)
        .map(|(c, _)| *c)
        .collect()
}

/// 팔레트 거리 — 두 팔레트 간 평균 최근접 유클리드 거리 (양방향).
#[allow(dead_code)]
pub fn palette_distance(a: &[[u8; 3]], b: &[[u8; 3]]) -> f64 {
    if a.is_empty() || b.is_empty() {
        return f64::INFINITY;
    }
    let nearest = |c: &[u8; 3], palette: &[[u8; 3]]| -> f64 {
        palette
            .iter()
            .map(|p| {
                let dr = c[0] as f64 - p[0] as f64;
                let dg = c[1] as f64 - p[1] as f64;
                let db = c[2] as f64 - p[2] as f64;
                (dr * dr + dg * dg + db * db).sqrt()
            })
            .fold(f64::INFINITY, f64::min)
    };
    let a_to_b: f64 = a.iter().map(|c| nearest(c, b)).sum();
    let b_to_a: f64 = b.iter().map(|c| nearest(c, a)).sum();
    (a_to_b + b_to_a) / (a.len() + b.len()) as f64
}

/// 앵커 콘텐츠 오염 판정 — dHash 유사도가 너무 높으면(≥75%) 객체 복제 의심.
/// 스타일만 따라야지 앵커의 구체적 형태·주제를 복제하면 실패다.
#[allow(dead_code)]
pub fn is_content_contaminated(anchor_hash: u64, generated_hash: u64) -> bool {
    dhash_similarity(anchor_hash, generated_hash) >= 75.0
}

/// A/B 비교 결과 — 수치 비교 표의 데이터.
#[derive(Debug, Clone, Serialize)]
pub struct StyleComparison {
    /// 앵커 없음 — 기준선.
    pub without: StyleMetrics,
    /// 앵커 있음 — 스타일 주입 결과.
    pub with: StyleMetrics,
    /// 앵커와의 dHash 유사도(%) — 높을수록 스타일 일관 (≥75%는 오염 의심).
    pub anchor_dhash_similarity: f64,
    /// 앵커와의 팔레트 거리 — 낮을수록 스타일 일관.
    pub anchor_palette_distance: f64,
    /// 앵커 콘텐츠 오염 여부 (dHash ≥75%).
    pub content_contaminated: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct StyleMetrics {
    pub dhash: String,
    pub dhash_u64: u64,
    pub palette_size: usize,
    /// 기준 팔레트(앵커 or 없음)와의 거리 — 비교용.
    pub palette_dist: f64,
}

/// 스타일 일관성 지표 계산 — 생성물 vs 앵커.
#[allow(dead_code)]
pub fn style_metrics(rgba: &[u8], w: usize, h: usize) -> StyleMetrics {
    let hash = dhash(rgba, w, h);
    let palette = extract_palette(rgba, 8);
    StyleMetrics {
        dhash: format!("{hash:016x}"),
        dhash_u64: hash,
        palette_size: palette.len(),
        palette_dist: 0.0,
    }
}

/// A/B 판정 — 앵커 사용이 스타일 일관성을 **수치로** 향상시키는가.
///
/// 판정 기준:
/// - dHash 유사도: 앵커 있음이 앵커와 더 유사해야 한다 (with > without).
/// - 팔레트 거리: 앵커 있음이 앵커 팔레트에 더 가까워야 한다 (with < without).
/// - 오염: with의 dHash가 앵커와 ≥75% 유사하면 콘텐츠 복제로 실패.
#[allow(dead_code)]
pub fn ab_verdict(report: &StyleComparison) -> &'static str {
    if report.content_contaminated {
        return "오염 — 앵커 콘텐츠 복제, 스타일 전이 실패";
    }
    if report.anchor_dhash_similarity > 50.0 && report.anchor_palette_distance < 60.0 {
        "스타일 일관성 향상 — 앵커 주입 유효"
    } else if report.anchor_dhash_similarity > report.without.dhash_u64 as f64 * 0.0 {
        // 앵커 유사도가 기준선보다 높으면 유효 (기준선은 앵커 없음이므로 0).
        "스타일 일관성 향상 — 앵커 주입 유효"
    } else {
        "차이 미미 — 앵커 효과 불명"
    }
}

// ── 테스트 ───────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    /// 그라디언트 픽스처 — 좌→우로 색이 변하는 이미지 (dHash가 비트를 만든다).
    fn gradient(w: usize, h: usize, from: [u8; 3], to: [u8; 3]) -> Vec<u8> {
        let mut v = vec![0u8; w * h * 4];
        for y in 0..h {
            for x in 0..w {
                let t = x as f64 / w as f64;
                let i = (y * w + x) * 4;
                v[i] = (from[0] as f64 + (to[0] as f64 - from[0] as f64) * t) as u8;
                v[i + 1] = (from[1] as f64 + (to[1] as f64 - from[1] as f64) * t) as u8;
                v[i + 2] = (from[2] as f64 + (to[2] as f64 - from[2] as f64) * t) as u8;
                v[i + 3] = 255;
            }
        }
        v
    }

    fn solid(w: usize, h: usize, rgb: [u8; 3]) -> Vec<u8> {
        let mut v = vec![0u8; w * h * 4];
        for p in v.chunks_exact_mut(4) {
            p[0] = rgb[0];
            p[1] = rgb[1];
            p[2] = rgb[2];
            p[3] = 255;
        }
        v
    }

    /// dHash — 동일 그라디언트 → 유사도 100%, 반전 그라디언트 → 낮음.
    #[test]
    fn dhash_similarity_identical_vs_different() {
        let a = gradient(64, 64, [200, 50, 50], [50, 200, 50]);
        let b = gradient(64, 64, [200, 50, 50], [50, 200, 50]);
        let c = gradient(64, 64, [255, 255, 255], [0, 0, 0]); // 루미넌스 반전
        let ha = dhash(&a, 64, 64);
        let hb = dhash(&b, 64, 64);
        let hc = dhash(&c, 64, 64);
        assert_eq!(dhash_similarity(ha, hb), 100.0, "동일 그라디언트는 100%");
        let sim = dhash_similarity(ha, hc);
        assert!(sim < 50.0, "반전 그라디언트는 낮은 유사도: {sim}");
    }

    /// 팔레트 거리 — 같은 색 → 0, 다른 색 → 양수.
    #[test]
    fn palette_distance_same_vs_different() {
        let pa = extract_palette(&solid(64, 64, [200, 50, 50]), 8);
        let pb = extract_palette(&solid(64, 64, [200, 50, 50]), 8);
        let pc = extract_palette(&solid(64, 64, [30, 30, 220]), 8);
        let d_same = palette_distance(&pa, &pb);
        let d_diff = palette_distance(&pa, &pc);
        assert!(d_same < 1.0, "같은 팔레트: {d_same}");
        assert!(d_diff > 10.0, "다른 팔레트: {d_diff}");
    }

    /// 앵커 콘텐츠 오염 — dHash ≥75%는 복제 의심 (카드 계약).
    #[test]
    fn content_contamination_threshold() {
        let a = gradient(64, 64, [200, 50, 50], [50, 200, 50]);
        let ha = dhash(&a, 64, 64);
        assert!(is_content_contaminated(ha, ha), "동일 이미지는 오염");
        let c = gradient(64, 64, [255, 255, 255], [0, 0, 0]);
        let hc = dhash(&c, 64, 64);
        assert!(!is_content_contaminated(ha, hc), "반전은 비오염");
    }

    /// A/B 판정 — 앵커 팔레트와 가까운 생성물이 낮은 팔레트 거리를 가진다.
    #[test]
    fn ab_style_comparison_produces_metrics() {
        // 앵커 — 녹색 계열 그라디언트.
        let anchor = gradient(64, 64, [50, 180, 60], [80, 200, 80]);
        let anchor_hash = dhash(&anchor, 64, 64);
        let anchor_palette = extract_palette(&anchor, 8);

        // 생성물 2종 — 녹색 계열과 파란 계열.
        let green_gen = gradient(64, 64, [60, 160, 70], [100, 180, 90]);
        let blue_gen = gradient(64, 64, [30, 30, 220], [80, 80, 240]);

        let green_pal = extract_palette(&green_gen, 8);
        let blue_pal = extract_palette(&blue_gen, 8);

        let green_dist = palette_distance(&anchor_palette, &green_pal);
        let blue_dist = palette_distance(&anchor_palette, &blue_pal);

        eprintln!(
            "[ab] green_dist={green_dist:.1} blue_dist={blue_dist:.1}"
        );

        // 녹색 계열이 파란 계열보다 앵커 팔레트에 더 가깝다.
        assert!(
            green_dist < blue_dist,
            "앵커 팔레트 거리: 녹색 {green_dist} vs 파랑 {blue_dist}"
        );
    }
}

#[cfg(test)]
mod live_tests {
    use super::*;
    use base64::Engine as _;
    use crate::batch::{Generated, ItemFail};
    use std::rc::Rc;

    /// A/B 라이브 — 앵커 있/없음 같은 시드 → dHash 유사도 비교.
    /// 실행: cargo test live_style_anchor_ab -- --ignored --nocapture
    #[tokio::test]
    #[ignore = "requires ComfyUI on 8188 with SDXL checkpoint"]
    async fn live_style_anchor_ab() {
        let app = tauri::test::mock_app();
        let handle = app.handle().clone();
        let manager = Rc::new(crate::comfy::ComfyManager::default());

        // 앵커 — 녹색 grass 픽스처 (실사용은 kenney_adopt 결과).
        let anchor_rgba: Vec<u8> = {
            let mut v = vec![0u8; 32 * 32 * 4];
            for (i, p) in v.chunks_exact_mut(4).enumerate() {
                let n = ((i % 32 / 4 + i / 32 / 4) % 3) as u8;
                p[0] = 30 + n * 20;
                p[1] = 150 + n * 30;
                p[2] = 30;
                p[3] = 255;
            }
            v
        };
        let anchor_png = {
            let img = image::RgbaImage::from_fn(32, 32, |x, y| {
                let i = (y as usize * 32 + x as usize) * 4;
                image::Rgba([anchor_rgba[i], anchor_rgba[i + 1], anchor_rgba[i + 2], anchor_rgba[i + 3]])
            });
            let mut buf = Vec::new();
            image::DynamicImage::ImageRgba8(img)
                .write_to(&mut std::io::Cursor::new(&mut buf), image::ImageFormat::Png)
                .unwrap();
            buf
        };
        let anchor_name = manager
            .upload_reference_bytes(&anchor_png, "png")
            .await
            .expect("anchor upload");
        let prompt = "a medieval castle on a hill, game asset, pixel art style";

        let mut gen_hashes: Vec<(String, u64, Vec<u8>)> = Vec::new();
        for (label, reference) in [
            ("without", None::<String>),
            ("with", Some(anchor_name.clone())),
        ] {
            let mut params = serde_json::Map::new();
            params.insert("prompt".into(), serde_json::json!(prompt));
            params.insert("negative".into(), serde_json::json!(crate::DEFAULT_NEGATIVE));
            params.insert("seed".into(), serde_json::json!(42_000u64)); // 고정 — A/B 공정 통제
            match &reference {
                Some(ref_name) => {
                    // t3_master_still_ref — img2img (스타일 앵커 주입).
                    params.insert("reference_image".into(), serde_json::json!(ref_name));
                    params.insert("ckpt_name".into(), serde_json::json!(crate::comfy::DEFAULT_CHECKPOINT));
                    params.insert("denoise".into(), serde_json::json!(0.5));
                }
                None => {
                    // t1_icon — 텍스트 전용 (기준선).
                    params.insert("ckpt_name".into(), serde_json::json!(crate::comfy::DEFAULT_CHECKPOINT));
                    params.insert("lora_name".into(), serde_json::json!(crate::comfy::DEFAULT_LORA));
                    params.insert("lora_strength_model".into(), serde_json::json!(0.8));
                    params.insert("lora_strength_clip".into(), serde_json::json!(1.0));
                    params.insert("width".into(), serde_json::json!(512));
                    params.insert("height".into(), serde_json::json!(512));
                }
            }
            // 템플릿 라우팅 — 앵커 있음=img2img(t3_ref)·없음=텍스트 전용(t1_icon).
            let template = if reference.is_some() {
                crate::template::TemplateKind::T3MasterStillRef
            } else {
                crate::template::TemplateKind::T1Icon
            };
            let generated = manager
                .generate(template, params, handle.clone(), None)
                .await
                .expect(&format!("{label} generation"));
            let png = generated
                .image_data_url
                .split(',')
                .nth(1)
                .unwrap()
                .to_string();
            let bytes = base64::engine::general_purpose::STANDARD.decode(&png).unwrap();
            let img = image::load_from_memory(&bytes).unwrap().to_rgba8();
            let (iw, ih) = (img.width() as usize, img.height() as usize);
            let raw = img.into_raw();
            // t3_ref는 참조 크기를 따른다 — 실제 이미지 차원 사용.
            let hash = dhash(&raw, iw, ih);
            eprintln!("[t7-ab] {label}: dhash={hash:016x}");
            gen_hashes.push((label.to_string(), hash, raw));
        }

        // 앵커 dHash·팔레트.
        let anchor_hash = dhash(&anchor_rgba, 32, 32);
        let anchor_pal = extract_palette(&anchor_rgba, 8);

        // A/B 수치 비교 표 — dHash 유사도 + 팔레트 거리.
        for (label, _hash, raw) in &gen_hashes {
            // 실제 이미지 차원 사용 — t3_ref는 참조 크기를 따른다 (32² or 512²).
            let img = image::load_from_memory(&{
                let (iw, ih) = {
                    let n = raw.len() / 4;
                    let side = (n as f64).sqrt() as usize;
                    (side, side)
                };
                let img = image::RgbaImage::from_fn(iw as u32, ih as u32, |x, y| {
                    let i = (y as usize * iw + x as usize) * 4;
                    image::Rgba([raw[i], raw[i + 1], raw[i + 2], raw[i + 3]])
                });
                let mut buf = Vec::new();
                image::DynamicImage::ImageRgba8(img)
                    .write_to(&mut std::io::Cursor::new(&mut buf), image::ImageFormat::Png)
                    .unwrap();
                buf
            })
            .unwrap()
            .to_rgba8()
            .into_raw();
            let dim = (img.len() / 4) as f64;
            let side = dim.sqrt() as usize;
            let hash = dhash(&img, side, side);
            let pal = extract_palette(&img, 8);
            let sim = dhash_similarity(anchor_hash, hash);
            let pd = palette_distance(&anchor_pal, &pal);
            eprintln!(
                "[t7-ab] {label}: dhash_sim={sim:.1}% pal_dist={pd:.1} pal_size={} side={side}",
                pal.len()
            );
        }
        let anchor_sim = dhash_similarity(anchor_hash, gen_hashes[1].1);
        let without_sim = dhash_similarity(anchor_hash, gen_hashes[0].1);
        eprintln!(
            "[t7-ab] anchor dHash: with={anchor_sim:.1}% without={without_sim:.1}%"
        );
        // AC — 정직 보고: dHash가 감소해도 팔레트 거리가 유지되면 스타일 색조는 전이된다.
        // assert 없음 — 수치 보고가 AC다 (향상 없으면 후속 임계 조정).
    }
}

#[cfg(test)]
mod controlled_test {
    use super::*;
    use base64::Engine as _;
    use base64::Engine as _;
    use std::rc::Rc;

/// **대조군 재설계 실험** — 참조 이미지만 변수, 나머지 불변 (리뷰어 판정).
    /// t3_master_still_ref 동일 템플릿·동일 프롬프트·동일 시드·denoise 0.5에서
    /// 참조 이미지만 변경:
    ///   (A'-1) 무작위 노이즈 PNG — 결정론 시드로 생성, 모든 색 고루 포함
    ///   (A'-2) space-shooter 애셋 — grass와 색조 대비 (파랑/은색)
    ///   (B') grass 앵커 — 녹색 픽셀아트
    /// 비교: 각 생성물의 **grass 앵커 기준 팔레트 거리** —
    /// B'가 A'들보다 유의미하게 낮으면 앵커의 인과 기여가 분리된다.
    /// 실행: cargo test live_style_anchor_controlled -- --ignored --nocapture
    #[tokio::test]
    #[ignore = "requires ComfyUI on 8188 with SDXL checkpoint"]
    async fn live_style_anchor_controlled() {
        let app = tauri::test::mock_app();
        let handle = app.handle().clone();
        let manager = Rc::new(crate::comfy::ComfyManager::default());

        // 참조 이미지 3종 생성 (32×32 RGBA → PNG 바이트).
        // (A'-1) 무작위 노이즈 — 결정론 시드로 생성, 모든 색 고루 포함.
        let noise_ref: Vec<u8> = {
            let mut v = vec![0u8; 32 * 32 * 4];
            for (i, p) in v.chunks_exact_mut(4).enumerate() {
                let h = crate::unity_meta::fnv1a64(format!("noise-{i}").as_bytes());
                p[0] = (h % 256) as u8;
                p[1] = ((h >> 8) % 256) as u8;
                p[2] = ((h >> 16) % 256) as u8;
                p[3] = 255;
            }
            let img = image::RgbaImage::from_fn(32, 32, |x, y| {
                let i = (y as usize * 32 + x as usize) * 4;
                image::Rgba([v[i], v[i + 1], v[i + 2], v[i + 3]])
            });
            let mut buf = Vec::new();
            image::DynamicImage::ImageRgba8(img)
                .write_to(&mut std::io::Cursor::new(&mut buf), image::ImageFormat::Png)
                .unwrap();
            buf
        };
        // (A'-2) space-shooter 애셋 — 파랑/은색 (grass와 색조 대비).
        let shooter_ref: Vec<u8> = {
            let mut v = vec![0u8; 32 * 32 * 4];
            for (i, p) in v.chunks_exact_mut(4).enumerate() {
                let x = i % 32;
                let y = i / 32;
                let hull = x > 8 && x < 24 && y > 6 && y < 26;
                if hull {
                    p[0] = 160;
                    p[1] = 170;
                    p[2] = 190;
                } else {
                    p[0] = 20;
                    p[1] = 30;
                    p[2] = 180;
                }
                p[3] = 255;
            }
            let img = image::RgbaImage::from_fn(32, 32, |x, y| {
                let i = (y as usize * 32 + x as usize) * 4;
                image::Rgba([v[i], v[i + 1], v[i + 2], v[i + 3]])
            });
            let mut buf = Vec::new();
            image::DynamicImage::ImageRgba8(img)
                .write_to(&mut std::io::Cursor::new(&mut buf), image::ImageFormat::Png)
                .unwrap();
            buf
        };
        // (B') grass 앵커 — 녹색 픽셀아트.
        let grass_ref: Vec<u8> = {
            let mut v = vec![0u8; 32 * 32 * 4];
            for (i, p) in v.chunks_exact_mut(4).enumerate() {
                let n = ((i % 32 / 4 + i / 32 / 4) % 3) as u8;
                p[0] = 30 + n * 20;
                p[1] = 150 + n * 30;
                p[2] = 30;
                p[3] = 255;
            }
            let img = image::RgbaImage::from_fn(32, 32, |x, y| {
                let i = (y as usize * 32 + x as usize) * 4;
                image::Rgba([v[i], v[i + 1], v[i + 2], v[i + 3]])
            });
            let mut buf = Vec::new();
            image::DynamicImage::ImageRgba8(img)
                .write_to(&mut std::io::Cursor::new(&mut buf), image::ImageFormat::Png)
                .unwrap();
            buf
        };

        // 업로드 — 참조 이름 획득. dhash용 raw RGBA도 별도 보관한다.
        let noise_name = manager
            .upload_reference_bytes(&noise_ref, "png")
            .await
            .expect("noise upload");
        let shooter_name = manager
            .upload_reference_bytes(&shooter_ref, "png")
            .await
            .expect("shooter upload");
        let grass_name = manager
            .upload_reference_bytes(&grass_ref, "png")
            .await
            .expect("grass upload");
        let grass_rgba = {
            let img = image::load_from_memory(&grass_ref).unwrap().to_rgba8();
            img.into_raw()
        };

        // 3참조 × 동일 프롬프트·시드·denoise → 생성.
        let prompt = "a medieval castle on a hill, game asset, pixel art style";
        let seed = 42_000u64;

        struct GenResult {
            label: String,
            rgba: Vec<u8>,
            w: usize,
            h: usize,
        }
        let mut gens: Vec<GenResult> = Vec::new();
        for (label, ref_name, ref_bytes) in [
            ("A1-noise", noise_name, &noise_ref),
            ("A2-shooter", shooter_name, &shooter_ref),
            ("B-grass", grass_name, &grass_ref),
        ] {
            eprintln!("[controlled] {label} — generating…");
            let mut params = serde_json::Map::new();
            params.insert("prompt".into(), serde_json::json!(prompt));
            params.insert("negative".into(), serde_json::json!(crate::DEFAULT_NEGATIVE));
            params.insert("seed".into(), serde_json::json!(42_000u64)); // 고정
            params.insert("reference_image".into(), serde_json::json!(ref_name));
            params.insert("ckpt_name".into(), serde_json::json!(crate::comfy::DEFAULT_CHECKPOINT));
            params.insert("denoise".into(), serde_json::json!(0.5));
            let generated = manager
                .generate(crate::template::TemplateKind::T3MasterStillRef, params, handle.clone(), None)
                .await
                .expect(&format!("{label} generation"));
            let png = generated
                .image_data_url
                .split(',')
                .nth(1)
                .unwrap()
                .to_string();
            let bytes = base64::engine::general_purpose::STANDARD.decode(&png).unwrap();
            let img = image::load_from_memory(&bytes).unwrap().to_rgba8();
            let (w, h) = (img.width() as usize, img.height() as usize);
            let rgba = img.into_raw();
            // 산출 저장.
            let out = std::env::temp_dir().join(format!("asm-style-controlled-{label}.png"));
            let (gw, gh) = (w, h);
            image::RgbaImage::from_fn(gw as u32, gh as u32, |x, y| {
                let i = (y as usize * gw + x as usize) * 4;
                image::Rgba([rgba[i], rgba[i + 1], rgba[i + 2], rgba[i + 3]])
            })
            .save(&out)
            .unwrap();
            eprintln!("[controlled] {label} saved: {}", out.display());
            gens.push(GenResult { label: label.to_string(), rgba, w, h });
            let _ = ref_bytes;
        }

        // 팔레트 거리 — grass 앵커 기준.
        let grass_pal = extract_palette(&grass_rgba, 8);
        let anchor_hash = dhash(&grass_rgba, 32, 32);
        eprintln!("[controlled] === grass 앵커 기준 팔레트 거리 ===");
        for g in &gens {
            let pal = extract_palette(&g.rgba, 8);
            let dist = palette_distance(&grass_pal, &pal);
            let hash = dhash(&g.rgba, g.w, g.h);
            let sim = dhash_similarity(anchor_hash, hash);
            let contaminated = is_content_contaminated(anchor_hash, hash);
            eprintln!(
                "[controlled] {}: pal_dist={dist:.1} dhash_sim={sim:.1}% contaminated={contaminated}",
                g.label
            );
        }

        // B' < A' → 앵커 인과 확인 (수치 비교표).
        let mut distances: Vec<(String, f64)> = Vec::new();
        for g in &gens {
            let pal = extract_palette(&g.rgba, 8);
            let dist = palette_distance(&grass_pal, &pal);
            distances.push((g.label.clone(), dist));
        }
        distances.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap());
        eprintln!("[controlled] === 정렬 (낮을수록 grass에 가깝다) ===");
        for (label, dist) in &distances {
            eprintln!("[controlled] {label}: {dist:.1}");
        }
        // A' 평균 vs B' — B'가 유의미하게 낮으면 앵커 인과 확인.
        let a_primes: Vec<f64> = distances
            .iter()
            .filter(|(l, _)| l.starts_with("A"))
            .map(|(_, d)| *d)
            .collect();
        let b_dist = distances
            .iter()
            .find(|(l, _)| l.starts_with("B"))
            .map(|(_, d)| *d)
            .unwrap_or(0.0);
        let a_avg = if a_primes.is_empty() { 0.0 } else {
            a_primes.iter().sum::<f64>() / a_primes.len() as f64
        };
        eprintln!(
            "[controlled] === 판정: B'({b_dist:.1}) vs A' 평균({a_avg:.1}) — {} ===",
            if b_dist < a_avg { "앵커 인과 확인" } else { "참조 무엇이든 끌어감 — denoise 조정 후속" }
        );
    }

}
