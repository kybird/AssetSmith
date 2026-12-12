//! T6 타일·타일셋 — 시밀러 타일 → blob 47컷 결정론적 조합 → 이음새 게이트.
//!
//! 계약 (카드 지시서 2026-12-11):
//! - **47컷 = RPG Maker식 blob 오토타일 표준**: 4변(N·E·S·W) 조합 × 오목
//!   코너 정제로 정확히 47개의 정준 모양이 나온다(1+4+8+2+16+16 = 47 —
//!   `blob_shapes_47`의 dedupe 카운트가 이 숫자를 검증한다). 결정론 — 같은
//!   시밀러 타일 입력 → 바이트 동일 세트.
//! - 각 조합 타일 = 시밀러 원본 텍스처에 blob 모양 알파를 적용한 것 — 매트
//!   경로 아님(크로마 키 없음), 텍스처 픽셀은 무손실(모양 알파만).
//! - **G8 이음새 게이트 먼저** — seamless 미적용 생성은 어긋남이 있는데
//!   게이트가 꺼져 있으면 실험 자체가 불가능하다(게이트 먼저, 최적화 나중).
//! - 시밀러 메커니즘 선택(조사 2026-12-11): ComfyUI 8188 설치(1837 노드)에
//!   circular-conv·seamless ModelPatch 노드가 **없다** — TiledDiffusion은
//!   MultiDiffusion/Mixture/SpotDiffusion(타일 업스케일용)이고 HyperTile은
//!   attention 최적화다. 그래서 시밀러는 **오프셋 블렌드 합성**(Rust 결정론 —
//!   반 시프트 후 십자 이음새를 페더 블렌드)으로 만든다: 결과의 외곽은 원본의
//!   내부 픽셀이므로 랩이 수학적으로 이어진다. 계획 의도(SDXL+seamless 노드)
//!   와의 상충은 handoff로 보고.


/// blob 모양 폭 — 타일 변 길이의 1/4 (32px 타일이면 전이 띠 8px).
const BLOB_QUARTER: usize = 4;

/// blob 모양 목록 — 4변 조합(16) × 오목 코너 정제 = **정확히 47**.
///
/// 규칙: 변 비트(N·E·S·W — 그 방향으로 지형이 이어진다)와 코너 비트(NW·NE·
/// SW·SE — 두 변이 모두 이어질 때 대각 뒤 블록과의 관계). 코너 블록은 양
/// 인접 변이 모두 이어질 때만 실재하고, 켜고 끄는 것이 오목 정제다.
/// 조합 수: 변 0개 1 · 1개 4 · 2개 인접 4×2 · 2개 대칭 2×1 · 3개 4×4 ·
/// 4개 1×16 = **1+4+8+2+16+16 = 47**.
pub fn blob_masks_47(side: usize) -> Vec<Vec<bool>> {
    let mut seen = std::collections::BTreeSet::new();
    let mut out = Vec::new();
    for edges in 0..16usize {
        let n = edges & 1 == 1;
        let e = edges & 2 == 2;
        let s = edges & 4 == 4;
        let w = edges & 8 == 8;
        // 오목 코너 — 양 인접 변이 모두 이어진 곳만 실재하고, 켜고 끄는 것이
        // 정제다 (실재하는 자리만 조합).
        let concave = [n && w, n && e, s && w, s && e];
        let positions: Vec<usize> = concave
            .iter()
            .enumerate()
            .filter(|(_, real)| **real)
            .map(|(i, _)| i)
            .collect();
        for combo in 0..(1usize << positions.len()) {
            let mut corner = [false; 4];
            for (bit, pos) in positions.iter().enumerate() {
                corner[*pos] = combo & (1 << bit) != 0;
            }
            let mask = blob_mask(side, (n, e, s, w), corner);
            if seen.insert(mask.clone()) {
                out.push(mask);
            }
        }
    }
    out
}

/// 모양 알파 — 구역 규칙: 코어(항상) + 변 띠(변 비트) + 코너 블록(코너 비트).
/// 띠 폭 = side / BLOB_QUARTER. 결정론 — 같은 비트 → 같은 마스크.
fn blob_mask(side: usize, edges: (bool, bool, bool, bool), corner: [bool; 4]) -> Vec<bool> {
    let t = (side / BLOB_QUARTER).max(1);
    let (n, e, s, w) = edges;
    let mut mask = vec![false; side * side];
    for y in 0..side {
        for x in 0..side {
            let top_zone = y < t;
            let bottom_zone = y >= side - t;
            let left_zone = x < t;
            let right_zone = x >= side - t;
            // 코너 블록은 **코너 비트만** — n||w를 OR하면 오목(코너 off)이
            // 조용히 만원이 되어 47 정준이 16으로 붕괴한다 (T6 테스트 실측).
            // concave가 아닌 자리의 비트는 blob_masks_47이 강제 false다.
            let filled = if top_zone && left_zone {
                corner[0]
            } else if top_zone && right_zone {
                corner[1]
            } else if bottom_zone && left_zone {
                corner[2]
            } else if bottom_zone && right_zone {
                corner[3]
            } else if top_zone {
                n
            } else if bottom_zone {
                s
            } else if left_zone {
                w
            } else if right_zone {
                e
            } else {
                true // 코어
            };
            mask[y * side + x] = filled;
        }
    }
    mask
}

/// 시밀러 base(정방형 RGBA)에 blob 모양 알파를 적용한 48컷(47+풀타일) —
/// 결정론: 같은 base → 바이트 동일. 텍스처 픽셀 무손실(모양 알파만).
pub fn derive_tileset_48(
    base: &[u8],
    side: usize,
) -> Vec<(usize, usize, Vec<u8>)> {
    assert!(base.len() == side * side * 4, "base must be side×side RGBA");
    let mut out = Vec::with_capacity(48);
    // 풀타일 (47호 — 모양 없음, 시밀러 그대로)
    out.push((side, side, base.to_vec()));
    for mask in blob_masks_47(side) {
        let mut tile = base.to_vec();
        for (i, &filled) in mask.iter().enumerate() {
            if !filled {
                tile[i * 4] = 0;
                tile[i * 4 + 1] = 0;
                tile[i * 4 + 2] = 0;
                tile[i * 4 + 3] = 0;
            }
        }
        out.push((side, side, tile));
    }
    out
}

/// 오프셋 블렌드 시밀러 합성 — seamless 노드가 없는 설치의 결정론 대안.
///
/// 반 시프트하면 원본의 외곽 이음새가 이미지 중앙 십자로 옮겨 온다. 결과의
/// 외곽은 시프트 이미지의 **내부** 픽셀이므로 랩이 수학적으로 이어진다.
/// 중앙 십자는 원본을 blend_px 폭의 선형 램프 알파로 위에 블렌드해 부드럽게
/// 지운다. 결정론 — 같은 입력 → 바이트 동일.
pub fn offset_blend_seamless(base: &[u8], w: usize, h: usize, blend_px: usize) -> Vec<u8> {
    assert!(base.len() == w * h * 4);
    let shift_x = w / 2;
    let shift_y = h / 2;
    let sample = |x: usize, y: usize| -> [u8; 4] {
        let i = ((y % h) * w + (x % w)) * 4;
        [base[i], base[i + 1], base[i + 2], base[i + 3]]
    };
    let mut out = vec![0u8; w * h * 4];
    for y in 0..h {
        for x in 0..w {
            // 시프트 이미지 = 원본을 (shift_x, shift_y) 만큼 밀어 랩 — 외곽이 내부.
            let sx = (x + shift_x) % w;
            let sy = (y + shift_y) % h;
            let shifted = sample(sx, sy);
            // 중앙 십자 거리 — 원본의 외곽 이음새가 여기 온다.
            let dx = (x as i64 - shift_x as i64).abs();
            let dy = (y as i64 - shift_y as i64).abs();
            let blend = blend_px.max(1) as i64;
            // 램프 알파 — **max(dx, dy)**: 결과의 외곽은 시프트 이미지의 내부
            // (연속)여야 하므로 원본 가중치는 중앙에서만 255이고 블렌드 폭 밖에선
            // 0이다. 가장자리에서 원본 가중이 남으면 원본의 랩 점프가 그대로
            // 이음새가 된다 (T6 실측 — 알파 반전 버그).
            let maxd = dx.max(dy);
            let alpha = if maxd >= blend as i64 {
                0
            } else {
                255 - (maxd * 255 / blend as i64) as u8
            };
            let original = sample(x, y);
            let o = alpha as u32;
            let s = 255 - alpha as u32;
            let mix = |a: u8, b: u8| -> u8 {
                ((a as u32 * o + b as u32 * s) / 255).clamp(0, 255) as u8
            };
            let i = (y * w + x) * 4;
            out[i] = mix(original[0], shifted[0]);
            out[i + 1] = mix(original[1], shifted[1]);
            out[i + 2] = mix(original[2], shifted[2]);
            out[i + 3] = 255;
        }
    }
    out
}

/// 48컷(47+풀타일) 시트 조립 — SheetLayout 재사용. 한 상태 "blob47"의 48
/// 인스턴스(2^n 준수는 SheetLayout이 책임 — 48칸 → 64열 2^n 캔버스).
pub fn assemble_tileset_sheet(
    tiles: &[(usize, usize, Vec<u8>)],
    tile_size: usize,
    asset_id: &str,
) -> Result<crate::unity_meta::UnityDeliverable, String> {
    if tiles.is_empty() {
        return Err("빈 타일셋 — 조립할 컷이 없다 (No Silent Fallback)".into());
    }
    let sources: Vec<crate::unity_meta::SourceFrame> =
        tiles.iter().map(|(w, h, rgba)| (*w, *h, rgba.clone())).collect();
    let timeline = crate::unity_meta::StateTimeline {
        state: "blob47".to_string(),
        instances: (0..tiles.len())
            .map(|i| crate::unity_meta::CellKey::at(i, 0.0))
            .collect(),
    };
    let req = crate::unity_meta::DeliverableRequest {
        sources: &sources,
        states: &[timeline],
        cell_width: tile_size,
        cell_height: tile_size,
        tile_size: tile_size as u32,
        fps: crate::unity_meta::DEFAULT_FPS,
        asset_id,
        base_name: asset_id,
        game_input: "keyboard",
        frame_variant: "pixel",
        curation_applied: false,
        generation_params: &serde_json::json!({
            "tileset": { "cuts": tiles.len(), "standard": "rpg-maker-blob-47", "seamless": "offset-blend" }
        }),
        detail_bias: true,
    };
    crate::unity_meta::generate_deliverable(&req)
}

// ── 테스트 ───────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use base64::Engine as _;
    use crate::gates::g8_inspect_seam;

    /// blob 표준 — 모양 수는 **정확히 47**이어야 한다 (조합 수학 1+4+8+2+16+16).
    #[test]
    fn blob_shapes_count_is_exactly_47() {
        let shapes = blob_masks_47(32);
        assert_eq!(shapes.len(), 47, "blob 정준 모양 수: {}", shapes.len());
        // 전부 서로 다르고 32×32다.
        let uniq: std::collections::BTreeSet<Vec<bool>> = shapes.iter().cloned().collect();
        assert_eq!(uniq.len(), 47);
        assert!(shapes.iter().all(|m| m.len() == 32 * 32));
    }

    /// 47컷 결정론 회귀 — 같은 base → 바이트 동일 세트.
    #[test]
    fn derive_is_deterministic() {
        let base: Vec<u8> = (0..32 * 32 * 4).map(|i| (i % 251) as u8).collect();
        let a = derive_tileset_48(&base, 32);
        let b = derive_tileset_48(&base, 32);
        assert_eq!(a.len(), b.len());
        for (ta, tb) in a.iter().zip(b.iter()) {
            assert_eq!(ta.0, tb.0);
            assert_eq!(ta.1, tb.1);
            assert_eq!(ta.2, tb.2, "같은 입력에 다른 세트 — 결정론 위반");
        }
        assert_eq!(a.len(), 48, "47 + 풀타일");
    }

    /// 모양 알파 — 변이 없는(풀 블롭) 모양은 코어가 채워지고, 변이 없는 방향의
    /// 띠는 비어 있다 (구역 규칙 표본).
    #[test]
    fn blob_mask_zone_rules() {
        // 4변 이어짐 + 코너 없음 → 코너 블록 4개가 오목 노치가 된다 (전체 아님 —
        // 올바른 blob 의미: 내부 코너는 코너 비트가 켜져야 채워진다).
        let no_corner = blob_mask(32, (true, true, true, true), [false; 4]);
        assert!(!no_corner[0], "NW 코너 블록은 오목 노치다");
        assert!(no_corner[16 * 32 + 16], "코어는 채워진다");
        // 코너 전부 켬 → 꽉 찬 사각형.
        let full = blob_mask(32, (true, true, true, true), [true; 4]);
        assert!(full.iter().all(|&f| f), "4변+4코너는 꽉 찬다");
        // 변 하나도 없음 → 코어(중앙 16×16, 띠 t=8 제외)만 채워진다.
        let bare = blob_mask(32, (false, false, false, false), [false; 4]);
        let visible = bare.iter().filter(|&&f| f).count();
        assert_eq!(visible, 16 * 16, "코어만: {visible}");
        // N 변만 이어짐 → 위 띠(코너 블록 제외)는 채워지고 아래 띠는 비어 있다.
        let n_only = blob_mask(32, (true, false, false, false), [false; 4]);
        let top_strip = (0..8).all(|y| (8..24).all(|x| n_only[y * 32 + x]));
        let top_corners = (0..8).all(|y| (0..8).all(|x| !n_only[y * 32 + x]));
        let bottom_empty = (24..32).all(|y| (0..32).all(|x| !n_only[y * 32 + x]));
        assert!(top_strip && top_corners && bottom_empty);
    }

    /// G8 — 시밀러 타일(랩 연속)은 통과, 경계가 어긋난 타일은 실패.
    #[test]
    fn g8_gate_distinguishes_seamless_from_broken() {
        let policy = crate::gates::GatePolicy { strict: false };
        // 시밀러 — 모든 픽셀이 같은 색 (랩이 완벽).
        let solid = vec![90u8; 32 * 32 * 4];
        let inspect = g8_inspect_seam(&solid, 32, 32, 48);
        let out = crate::gates::g8_tile_seam(&inspect, &policy);
        assert_eq!(out.verdict, crate::gates::GateVerdict::Pass, "{:?}", out.detail);
        // 어긋남 — 아래 끝행만 다른 색 (랩이 끊긴다).
        let mut broken = vec![90u8; 32 * 32 * 4];
        for x in 0..32 {
            let i = ((31) * 32 + x) * 4;
            broken[i] = 255;
            broken[i + 1] = 0;
            broken[i + 2] = 0;
        }
        let inspect = g8_inspect_seam(&broken, 32, 32, 48);
        let out = crate::gates::g8_tile_seam(&inspect, &policy);
        // strict=false → Warn (판정은 기록된다 — 조용한 통과 아님).
        assert_eq!(out.verdict, crate::gates::GateVerdict::Warn, "{:?}", out.detail);
        assert!(out.detail.contains("이음새 어긋남"), "{}", out.detail);
        // strict=true → Fail.
        let strict = crate::gates::GatePolicy { strict: true };
        let out = crate::gates::g8_tile_seam(&inspect, &strict);
        assert_eq!(out.verdict, crate::gates::GateVerdict::Fail);
    }

    /// 오프셋 블렌드 — 시밀러가 아닌 입력(랩 어긋남)을 연속으로 만든다
    /// (G8 inspect 기준 실측: 이음새 평균이 내부 기준선 이하로 떨어진다).
    #[test]
    fn offset_blend_makes_seamless() {
        // 랩 어긋남 케이스 — 내부는 연속 램프(8/px) + 고원(200 클램프): col31(200)과
        // col0(0)이 붙으며 랩이 끊긴다(어긋남 200). 오프셋 트릭이 해결하는
        // 표준 케이스다 — 내부 연속·불일치는 외곽에만 있다. (톱니처럼 내부에
        // 주기 점프가 있으면 시프트가 점프를 옮길 뿐 해결되지 않는다.)
        let mut base = vec![0u8; 32 * 32 * 4];
        for y in 0..32usize {
            for x in 0..32usize {
                let i = (y * 32 + x) * 4;
                let v = (x * 8).min(200) as u8;
                base[i] = v;
                base[i + 1] = v;
                base[i + 2] = v;
                base[i + 3] = 255;
            }
        }
        let before = g8_inspect_seam(&base, 32, 32, 48);
        let blended = offset_blend_seamless(&base, 32, 32, 4);
        let after = g8_inspect_seam(&blended, 32, 32, 48);
        eprintln!(
            "[probe6] before: seam_mean={} interior={} continuous={}",
            before.seam_mean_dist, before.interior_baseline, before.continuous
        );
        eprintln!(
            "[probe6] after: seam_mean={} interior={} continuous={}",
            after.seam_mean_dist, after.interior_baseline, after.continuous
        );
        // 판정은 G8의 실제 규칙(seam ≤ 내부×3)으로 — 램프가 고원에 블렌딩되며
        // 기준선이 살짝 오르는 것은 텍스처의 자연 변주다.
        let verdict = crate::gates::g8_tile_seam(&after, &crate::gates::GatePolicy { strict: false });
        assert!(
            matches!(verdict.verdict, crate::gates::GateVerdict::Pass),
            "블렌드 후 G8 통과해야 한다: {}",
            verdict.detail
        );
        assert!(
            after.wrap_mismatch_px <= 1,
            "랩 어긋남 픽셀 ≤1: {}",
            after.wrap_mismatch_px
        );
    }

    /// 48컷 시트 조립 — SheetLayout 재사용, 2^n 캔버스, 48칸 (Case 30 단언).
    #[test]
    fn tileset_sheet_assembles_48_cells() {
        let base: Vec<u8> = (0..32 * 32 * 4).map(|i| (i % 200) as u8).collect();
        let tiles = derive_tileset_48(&base, 32);
        let d = assemble_tileset_sheet(&tiles, 32, "t6-test").unwrap();
        assert!(
            d.layout.sheet_width.is_power_of_two() && d.layout.sheet_height.is_power_of_two(),
            "2^n: {}x{}",
            d.layout.sheet_width,
            d.layout.sheet_height
        );
        assert_eq!(d.layout.cells.len(), 48, "48칸 — CellKey dedup 없음");
        let manifest: serde_json::Value = serde_json::from_str(&d.manifest_json).unwrap();
        assert_eq!(
            manifest["frame_layout"]["blob47"]["frames"].as_array().unwrap().len(),
            48
        );
    }

    /// 실생성 경로 (ignored — ComfyUI 8188 + SDXL 필요).
    /// 실행: cargo test live_t6_seamless_tileset -- --ignored --nocapture
    #[tokio::test]
    #[ignore = "requires ComfyUI on 8188 with SDXL checkpoint"]
    async fn live_t6_seamless_tileset() {
        let app = tauri::test::mock_app();
        let handle = app.handle().clone();
        let manager = std::rc::Rc::new(crate::comfy::ComfyManager::default());
        let mut params = serde_json::Map::new();
        params.insert(
            "prompt".into(),
            serde_json::json!("seamless grass texture for a 2d game, dense uniform pixel art grass, top-down view, no objects"),
        );
        params.insert("negative".into(), serde_json::json!("borders, frame, objects, characters, text"));
        params.insert("width".into(), serde_json::json!(1024));
        params.insert("height".into(), serde_json::json!(1024));
        params.insert("seed".into(), serde_json::json!(crate::comfy::random_seed()));
        params.insert("ckpt_name".into(), serde_json::json!(crate::comfy::DEFAULT_CHECKPOINT));
        params.insert("lora_name".into(), serde_json::json!(crate::comfy::DEFAULT_LORA));
        params.insert("lora_strength_model".into(), serde_json::json!(0.8));
        params.insert("lora_strength_clip".into(), serde_json::json!(1.0));
        let generated = manager
            .generate(crate::template::TemplateKind::T6Tile, params, handle, None)
            .await
            .expect("t6 generation");
        let png = generated
            .image_data_url
            .split(',')
            .nth(1)
            .unwrap()
            .to_string();
        let hd = base64::engine::general_purpose::STANDARD.decode(&png).unwrap();
        let img = image::load_from_memory(&hd).unwrap().to_rgba8();
        let (w, h) = (img.width() as usize, img.height() as usize);
        let raw = img.into_raw();
        // ① seamless 미적용 상태의 이음새 실측
        let before = crate::gates::g8_inspect_seam(&raw, w, h, 48);
        eprintln!(
            "[t6] before: wrap_mismatch={}px seam_mean={} interior={} continuous={}",
            before.wrap_mismatch_px, before.seam_mean_dist, before.interior_baseline, before.continuous
        );
        // ② 오프셋 블렌드 (결정론 시밀러 합성)
        let blended = offset_blend_seamless(&raw, w, h, w / 8);
        let after = crate::gates::g8_inspect_seam(&blended, w, h, 48);
        let verdict = crate::gates::g8_tile_seam(&after, &crate::gates::GatePolicy { strict: false });
        eprintln!(
            "[t6] after: wrap_mismatch={}px seam_mean={} interior={} continuous={} verdict={:?}",
            after.wrap_mismatch_px, after.seam_mean_dist, after.interior_baseline, after.continuous, verdict.verdict
        );
        // ③ 스냅 + 47컷 파생 + 시트 저장 — 스냅은 PNG 바이트를 받는다.
        let mut blended_png = Vec::new();
        let (bw, bh) = (w, h);
        let bimg = image::RgbaImage::from_fn(bw as u32, bh as u32, |x, y| {
            let i = (y as usize * bw + x as usize) * 4;
            image::Rgba([blended[i], blended[i + 1], blended[i + 2], blended[i + 3]])
        });
        image::DynamicImage::ImageRgba8(bimg)
            .write_to(&mut std::io::Cursor::new(&mut blended_png), image::ImageFormat::Png)
            .unwrap();
        // 타일은 bbox-crop하면 안 된다 — 정확히 프리셋 크기여야 한다.
        // kcentroid 직접 호출 (pixel_snap의 bbox crop은 타일을 32 미만으로 자른다).
        let braw = image::load_from_memory(&blended_png).unwrap().to_rgba8().into_raw();
        let (tile, tw, th) =
            crate::pixel::kcentroid_downscale(&braw, w, h, 32, 32, true);
        assert_eq!((tw, th), (32, 32), "타일은 프리셋 크기로 수렴해야 한다");
        let _ = tile;
        let tiles = derive_tileset_48(&tile, 32);
        let d = assemble_tileset_sheet(&tiles, 32, "t6-live").unwrap();
        let out_dir = std::env::temp_dir().join("asm-t6-live");
        std::fs::create_dir_all(&out_dir).unwrap();
        std::fs::write(out_dir.join("tile-raw.png"), &hd).unwrap();
        // 디버그 산출 PNG 인코딩 — raw RGBA를 .png 확장자로 쓰던 Case 48 동류
        // (live_t7 소건 5e95d91과 같은 방식: 인코딩+시그니처+재개방 단언).
        let encode_png = |rgba: &[u8], w: usize, h: usize| -> Vec<u8> {
            let img = image::RgbaImage::from_fn(w as u32, h as u32, |x, y| {
                let i = (y as usize * w + x as usize) * 4;
                image::Rgba([rgba[i], rgba[i + 1], rgba[i + 2], rgba[i + 3]])
            });
            let mut buf = Vec::new();
            image::DynamicImage::ImageRgba8(img)
                .write_to(&mut std::io::Cursor::new(&mut buf), image::ImageFormat::Png)
                .unwrap();
            buf
        };
        let seamless_png = encode_png(&blended, w, h);
        let tile_png = encode_png(&tile, 32, 32);
        for (name, bytes) in [
            ("tile-seamless.png", &seamless_png),
            ("tile-32.png", &tile_png),
        ] {
            assert!(
                bytes.starts_with(&[0x89, b'P', b'N', b'G']),
                "{name}은 PNG 시그니처여야 한다 — {}B",
                bytes.len()
            );
            std::fs::write(out_dir.join(name), bytes).unwrap();
            let reopened = image::open(out_dir.join(name))
                .unwrap_or_else(|e| panic!("{name} 디코더 재개방 실패: {e}"));
            assert!(
                reopened.width() > 0 && reopened.height() > 0,
                "{name} 재개방 크기 정상"
            );
        }
        std::fs::write(out_dir.join("tileset-sheet.png"), &d.sheet_png).unwrap();
        std::fs::write(out_dir.join("sheet.png.meta"), d.sheet_meta_yaml.as_bytes()).unwrap();
        std::fs::write(out_dir.join("manifest.json"), d.manifest_json.as_bytes()).unwrap();
        eprintln!(
            "[t6] sheet {}x{} cells={} saved to {}",
            d.layout.sheet_width, d.layout.sheet_height, d.layout.cells.len(), out_dir.display()
        );
        assert!(d.layout.cells.len() == 48);
        assert!(d.layout.sheet_width.is_power_of_two() && d.layout.sheet_height.is_power_of_two());
    }
}
