// 내보내기 축소 규격 — 승인본(고해상도 시트·1024px 셀)을 그대로 쓰지 않고
// 내보낼 때 셀 크기를 골라 정수 축소 후 양자화해 납품 시트를 만든다 (카드
// '내보내기 축소 규격 — 고해상도 원본에서 셀 크기 골라 정수 축소').
//
// 순서 계약(보강 1 — HD 팔레트 띠짐 실측): 고해상도 원본(무팔레트) → 매트
// (튜닝 홍수 — Case 72 처방) → 유령 프루닝(알파 분리 상태에서) → 셀 크기
// 선택·정수 축소(kcentroid — fit_cell의 축소 원칙과 같은 기계) → **축소 뒤**
// 32색 shared 팔레트+binarize_alpha+enforce_outline_adjacent(t4 픽셀 트랙과
// 같은 양자화 3종) → 게이트(축소 뒤 최종 시트 — 축소 전 판정으로 속이지
// 않는다) → 납품 3종(unity_meta::generate_deliverable — save_unity_deliverable
// 흐름 무변경).
//
// 매트 안전장치(보강 2 — 3회 실측 교훈): ①연쇄 허용폭 Δ²≤100·술어는 시드
// 판정 전용(matte.rs 튜닝 홍수), ②과다 제거 안전장치 — 매트가 불투명 픽셀의
// 과반을 걷어내면 캐릭터를 먹었을 가능성(3차 실측: 각 행 상체 파편만 잔존) →
// 경고 + 원본 유지(매트 포기), ③저제거 경고 — 5% 미만이면 배경 잔존(2차
// 실측: 프루닝 무력). 두 경고 모두 흐름은 막지 않고 기록+미리보기로 사람의
// 판정(게이트 전 육안 확인 지점)에 올린다.

use serde::Serialize;

use crate::gates::{self, GateOutcome, GatePolicy};
use crate::unity_meta::{self, DeliverableRequest, StateTimeline};

/// 내보내기 셀 크기 목록 — 1024 원본의 정수 축소 전 구간(1024/셀 = 32·16·8·4).
/// 기본 32는 기존 계약(PPU 32·durations 균등 round(1000/fps))과 동일하다.
pub const EXPORT_CELL_SIZES: [usize; 4] = [32, 64, 128, 256];

/// 과다 제거 안전장치 임계 — 매트가 불투명 픽셀의 80% 이상을 걷으면 캐릭터를
/// 먹었을 가능성(3차 실측: 상체 파편만 잔존 — 제거율 90%대). 정상 매트는
/// 배경+유ghost가 셀의 대부분이어도 캐릭터 중심부를 남긴다. 넘으면 매트를
/// 포기하고 원본(배경 포함)을 유지한다 — 유령보다 캐릭터 보존이 우선이고,
/// 실패는 사람의 육안 확인 지점에서 판정된다(named, not judged).
pub const MATTE_OVER_REMOVAL_RATIO: f64 = 0.80;

/// 셀 1장의 매트·프루닝 보고 — manifest generation에 명시 기록된다(조용한
/// 누락 금지 — t4의 "deferred-to-export" 명시 기록 계약과 같은 원칙).
#[derive(Debug, Clone, Serialize)]
pub struct MatteCellReport {
    /// 매트로 걷어낸 불투명 픽셀 비율(%) — keyed×100/opaque.
    pub removed_pct: i64,
    /// 과다 제거 폴백 — 원본(무매트)을 유지했다.
    pub over_removal_fallback: bool,
    /// 저제거 경고 — 5% 미만 제거(배경 잔존·프루닝 무력 신호, 2차 실측).
    pub low_removal_warning: bool,
    /// 이미 투명 배경 — 매트 불필요(픽셀 트랙 시트의 통과 경로).
    pub native_alpha: bool,
    /// 어떤 매트 경로가 걸렸는지 (flood-tuned:border-greenish-seed 등).
    pub key_selection: Option<String>,
}

/// 셀 1장의 내보내기 전 처리 결과 — 미리보기 PNG가 게이트 전 육안 확인
/// 지점(카드 보강 2)의 물건이다. HD 해상도 그대로: 썸네일로는 파편·유령이
/// 안 보인다는 Case 72 교훈.
#[derive(Debug, Clone, Serialize)]
pub struct ExportCellOutcome {
    pub matte: MatteCellReport,
    /// 프루닝으로 잘라낸 유령 성분 수 (폴백 시 0 — 프루닝 건너뜀).
    pub pruned_blobs: usize,
    /// 매트+프루닝 뒤 HD 셀 PNG(base64). 폴백이면 원본 그대로.
    pub preview_png_base64: String,
    /// 미리보기가 원본임을 명시(폴백 true) — 배경이 남아 있는 게 정상 상태.
    pub fallback_kept_original: bool,
}

/// 내보내기 축소 결과 — 납품 3종(기존 save_unity_deliverable 계약 그대로
/// 소비) + 셀 보고 + 게이트 판정(축소 뒤 최종 시트 기준).
#[derive(Debug, Clone, Serialize)]
pub struct ScaledExportReport {
    pub source_cell: usize,
    pub cell_size: usize,
    /// 셀별 매트·프루닝 보고 — 미리보기 포함.
    pub cells: Vec<ExportCellOutcome>,
    /// 사람이 봐야 하는 경고(과다 제거 폴백·저제거·게이트 Warn/Fail 요약).
    pub warnings: Vec<String>,
    /// shared 팔레트 크기 (≤ PALETTE_MAX=32).
    pub palette_size: usize,
    pub sheet_png_base64: String,
    pub sheet_meta_yaml: String,
    pub manifest_json: String,
    /// G1~G6(run_gates) + G7(조립 레이아웃) — 모두 축소 뒤 최종 시트 기준.
    /// G8(타일 이음새)은 타일 경로 전용이라 이 경로에 없다.
    pub gate_outcomes: Vec<GateOutcome>,
}

/// 셀 1장 — 매트(튜닝 홍수) → 과다 제거 안전장치 → 유령 프루닝. 반환:
/// (가공된 HD 셀 폭, 높이, RGBA, 보고). 미리보기(base64 PNG)는 export와
/// preview가 **같은 함수**로 만든다 — 보인 것과 구운 것이 같다(결정론).
pub fn matte_and_prune_cell(png_bytes: &[u8]) -> Result<(usize, usize, Vec<u8>, ExportCellOutcome), String> {
    let img = image::load_from_memory(png_bytes).map_err(|e| format!("cell decode failed: {e}"))?;
    let (w, h) = (img.width() as usize, img.height() as usize);
    let original_rgba = img.to_rgba8().into_raw();
    let opaque_before = original_rgba.chunks_exact(4).filter(|p| p[3] != 0).count();

    let (matted_png, stats) = crate::matte::remove_background_flood_tuned(png_bytes)?;
    let keyed = stats.keyed_px;
    let removed_pct = if opaque_before > 0 {
        (keyed * 100 / opaque_before) as i64
    } else {
        0
    };
    let mut report = MatteCellReport {
        removed_pct,
        over_removal_fallback: false,
        low_removal_warning: stats.key_unsafe_warning,
        native_alpha: stats.native_alpha,
        key_selection: stats.key_selection.clone(),
    };

    // 과다 제거 안전장치 — 매트 포기, 원본 유지(배경 포함). 프루닝도 건너뛴다:
    // 무매트 상태에서는 유령이 배경 성분과 연결돼 무력하다(2차 실측).
    let over_removal = opaque_before > 0
        && (keyed as f64) >= opaque_before as f64 * MATTE_OVER_REMOVAL_RATIO;
    let (rgba, pruned) = if over_removal {
        report.over_removal_fallback = true;
        (original_rgba, 0usize)
    } else {
        let mut matted = image::load_from_memory(&matted_png)
            .map_err(|e| format!("matted re-decode failed: {e}"))?
            .to_rgba8()
            .into_raw();
        // 유령 잘라내기 — 매트 직후 알파 분리 상태에서(순서 계약: matte.rs
        // remove_background_flood 문서). 면적 임계 기계 재사용(최대 성분 보존,
        // 나머지는 셀 면적 5% 미만만 제거).
        let pruned = crate::pixel::prune_detached_blobs(&mut matted, w, h, w);
        (matted, pruned)
    };
    let preview = crate::matte::encode_png(&rgba, w, h)?;
    use base64::Engine;
    let outcome = ExportCellOutcome {
        pruned_blobs: pruned,
        preview_png_base64: base64::engine::general_purpose::STANDARD.encode(&preview),
        fallback_kept_original: report.over_removal_fallback,
        matte: report,
    };
    Ok((w, h, rgba, outcome))
}

/// 매트 미리보기 — 내보내기와 같은 matte_and_prune_cell을 셀마다 돌리고
/// 보고만 모은다. 판정·기록·저장 없음 — 게이트 전 육안 확인 지점 전용.
pub fn matte_preview_cells(frame_pngs: &[String]) -> Result<Vec<ExportCellOutcome>, String> {
    use base64::Engine;
    let mut outcomes = Vec::with_capacity(frame_pngs.len());
    for (idx, b64) in frame_pngs.iter().enumerate() {
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(b64.as_bytes())
            .map_err(|e| format!("cell {idx} invalid base64: {e}"))?;
        let (_, _, _, outcome) = matte_and_prune_cell(&bytes)?;
        outcomes.push(outcome);
    }
    Ok(outcomes)
}

/// 내보내기 축소 본체 — 승인본 HD 셀(base64 PNG)을 받아 매트 → 프루닝 →
/// 정수 축소 → 축소 뒤 양자화 3종 → 조립(cell_width=cell_height=cell_size —
/// generate_deliverable이 목표 셀 크기로 굽는다) → 게이트 → 납품 3종.
/// 기본 32는 기존 계약과 동일: PPU = tile_size = 32, durations 균등
/// round(1000/fps) 회귀 없음.
pub fn export_scaled_deliverable(
    frame_pngs: &[String],
    states: &[String],
    instances: &[Vec<usize>],
    cell_size: usize,
    fps: u32,
    asset_id: &str,
    game_input: &str,
    detail_bias: bool,
    strict: bool,
) -> Result<ScaledExportReport, String> {
    use base64::Engine;
    if !EXPORT_CELL_SIZES.contains(&cell_size) {
        return Err(format!(
            "cell size {cell_size} is not an export size — 허용: {EXPORT_CELL_SIZES:?} (기본 32)"
        ));
    }
    if frame_pngs.is_empty() {
        return Err("no frames — 승인본 셀이 비어 있다 (No Silent Fallback)".into());
    }

    // 디코드 + 1단계(매트+프루닝)를 한 번에 — 결과와 보고를 함께 모은다.
    let mut sources: Vec<(usize, usize, Vec<u8>)> = Vec::with_capacity(frame_pngs.len());
    let mut cells: Vec<ExportCellOutcome> = Vec::with_capacity(frame_pngs.len());
    let mut source_cell = 0usize;
    for (idx, b64) in frame_pngs.iter().enumerate() {
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(b64.as_bytes())
            .map_err(|e| format!("cell {idx} invalid base64: {e}"))?;
        let (w, h, rgba, outcome) = matte_and_prune_cell(&bytes)?;
        if w != h {
            return Err(format!("cell {idx} is not square ({w}×{h}) — 셀은 정사각형이어야 한다"));
        }
        if source_cell == 0 {
            source_cell = w;
        } else if source_cell != w {
            return Err(format!(
                "cell {idx} size {w} differs from cell 0 size {source_cell} — 시트 칸 크기 불일치"
            ));
        }
        sources.push((w, h, rgba));
        cells.push(outcome);
    }
    if source_cell < cell_size || source_cell % cell_size != 0 {
        return Err(format!(
            "integer downscale impossible: {source_cell}/{cell_size} — 1024원본은 32·64·128·256 전 구간 정수"
        ));
    }
    let ratio = source_cell / cell_size;

    // 2단계 — 정수 축소(kcentroid: 알파≥128 블록 지배색, 픽셀 혼합 없음).
    let mut small: Vec<Vec<u8>> = Vec::with_capacity(sources.len());
    for (w, h, rgba) in &sources {
        let (down, _, _) =
            crate::pixel::kcentroid_downscale(rgba, *w, *h, cell_size, cell_size, detail_bias);
        small.push(down);
    }

    // 3단계 — **축소 뒤** 양자화 3종(t4 픽셀 트랙과 같은 기계·순서): 32색
    // shared 팔레트 → apply_palette → binarize_alpha → enforce_outline_adjacent.
    // HD 단계에서 양자화를 새기면 띠짐이 원본에 남는다(보강 1 실측) — 여기서만.
    let frames_for_palette: Vec<Vec<u8>> = small.iter().map(|f| f.clone()).collect();
    let palette = crate::pixel::build_shared_palette(&frames_for_palette, crate::pixel::PALETTE_MAX);
    let mut quantized: Vec<Vec<u8>> = Vec::with_capacity(small.len());
    for rgba in &small {
        let (remapped, _) = crate::pixel::apply_palette(rgba, &palette);
        let mut q = crate::pixel::binarize_alpha(&remapped);
        crate::pixel::enforce_outline_adjacent(&mut q, cell_size, cell_size);
        quantized.push(q);
    }

    // 4단계 — 조립: 목표 셀 크기로 구워진다(fit_cell은 소스==셀이면 identity).
    let rgba_frames: Vec<(usize, usize, Vec<u8>)> = quantized
        .iter()
        .map(|q| (cell_size, cell_size, q.clone()))
        .collect();
    let timelines: Vec<StateTimeline> = states
        .iter()
        .zip(instances.iter())
        .map(|(state, idxs)| StateTimeline {
            state: state.clone(),
            instances: idxs.iter().map(|&i| unity_meta::CellKey::at(i, 0.0)).collect(),
        })
        .collect();
    if timelines.is_empty() {
        return Err("no states — 납품물은 최소 1개 상태를 필요로 한다".into());
    }

    // 명시 기록 — 매트·프루닝·축소 증거를 manifest generation에 남긴다
    // (조용한 누락 금지).
    let generation_params = serde_json::json!({
        "export_scale": {
            "source_cell": source_cell,
            "target_cell": cell_size,
            "ratio": ratio,
        },
        "cells": cells
            .iter()
            .map(|c| serde_json::json!({
                "matte_removed_pct": c.matte.removed_pct,
                "matte_over_removal_fallback": c.matte.over_removal_fallback,
                "matte_low_removal_warning": c.matte.low_removal_warning,
                "matte_native_alpha": c.matte.native_alpha,
                "matte_key_selection": c.matte.key_selection,
                "blob_pruned": c.pruned_blobs,
            }))
            .collect::<Vec<_>>(),
        "shared_palette_size": palette.len(),
    });

    let req = DeliverableRequest {
        sources: &rgba_frames,
        states: &timelines,
        cell_width: cell_size,
        cell_height: cell_size,
        tile_size: cell_size as u32,
        fps,
        asset_id,
        base_name: asset_id,
        game_input,
        frame_variant: "pixel",
        curation_applied: false,
        generation_params: &generation_params,
        detail_bias,
    };
    let deliverable = unity_meta::generate_deliverable(&req)?;

    // 5단계 — 게이트: **축소+정리 뒤 최종 시트**에 적용한다(축소 전 판정으로
    // 속이지 않는다). G1~G6(run_gates 재사용) + G7(조립 레이아웃). pitch 힌트
    // 1 — 축소 뒤 논리 픽셀은 1:1이라 스냅 대상 아님(G2는 Named로 기록).
    // G8(타일 이음새)은 타일 경로 전용 — 이 경로에는 없다.
    let policy = GatePolicy { strict };
    let mut gate_outcomes = gates::run_gates(&rgba_frames, frame_pngs.len(), 1, None, &policy);
    let ids = deliverable.layout.internal_ids(asset_id);
    gate_outcomes.push(gates::g7_unity_meta(&deliverable.layout, &ids, &policy));

    // 경고 수집 — 사람이 봐야 하는 것만(과다 제거 폴백·저제거·게이트 미통과).
    let mut warnings = Vec::new();
    for (idx, c) in cells.iter().enumerate() {
        if c.matte.over_removal_fallback {
            warnings.push(format!(
                "셀 {idx}: 매트 제거율 {}% ≥ 안전 임계 — 캐릭터 훼손 의심(3차 실측). 원본(배경 포함)을 유지했다 — 미리보기에서 확인하고 판정하라",
                c.matte.removed_pct
            ));
        } else if c.matte.low_removal_warning {
            warnings.push(format!(
                "셀 {idx}: 매트 제거율 {}% < 5% — 배경 잔존 의심(2차 실측: 프루닝 무력). 미리보기에서 확인하라",
                c.matte.removed_pct
            ));
        }
    }
    for g in &gate_outcomes {
        // Named(판별 불가 — named, not judged)는 결함이 아니라 기록이라 경고가
        // 아니다. Warn·Fail만 사람의 판정 대상으로 올린다.
        if matches!(g.verdict, gates::GateVerdict::Warn | gates::GateVerdict::Fail) {
            warnings.push(format!("{}: {}", g.gate.name(), g.detail));
        }
    }

    Ok(ScaledExportReport {
        source_cell,
        cell_size,
        cells,
        warnings,
        palette_size: palette.len(),
        sheet_png_base64: base64::engine::general_purpose::STANDARD.encode(&deliverable.sheet_png),
        sheet_meta_yaml: deliverable.sheet_meta_yaml,
        manifest_json: deliverable.manifest_json,
        gate_outcomes,
    })
}

// --- tests -----------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    use base64::Engine;

    /// 세이지 그라데이션(실측 앵커 — 방향-1797085741897.png, matte.rs 튜닝 시험
    ///과 같은 분포) + 은색 갑옷(냉회색) + 붉은 깃털 + 구석 유령. 매트·프루닝·
    /// 축소·양자화 사슬을 자극하는 최소 시트.
    fn hd_cell_png(size: usize) -> Vec<u8> {
        let anchors: [(usize, [i64; 3]); 5] = [
            (0, [115, 132, 125]),
            (size / 4, [121, 139, 133]),
            (size / 2, [113, 144, 134]),
            (3 * size / 4, [105, 129, 118]),
            (size - 1, [75, 92, 84]),
        ];
        let sage_at = |y: usize| -> [u8; 3] {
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
        let mut img = image::RgbaImage::new(size as u32, size as u32);
        for y in 0..size {
            let bg = sage_at(y);
            for x in 0..size {
                let quarter = size / 4;
                let half = size / 2;
                let in_armor = (quarter..quarter * 3).contains(&x) && (quarter..quarter * 3).contains(&y);
                let in_plume = (half - 8..half + 8).contains(&x) && (quarter - 8..quarter).contains(&y);
                let in_ghost = (x < size / 16 && y < size / 16) || (x >= size - size / 16 && y >= size - size / 16);
                let c = if in_ghost {
                    [200u8, 30, 30]
                } else if in_plume {
                    [200u8, 30, 30]
                } else if in_armor {
                    if (x + y) % 8 == 0 {
                        [150u8, 160, 170]
                    } else {
                        [168u8, 176, 182]
                    }
                } else {
                    bg
                };
                img.put_pixel(x as u32, y as u32, image::Rgba([c[0], c[1], c[2], 255]));
            }
        }
        let mut buf = std::io::Cursor::new(Vec::new());
        image::DynamicImage::ImageRgba8(img)
            .write_to(&mut buf, image::ImageFormat::Png)
            .unwrap();
        buf.into_inner()
    }

    fn cell_b64(size: usize) -> String {
        base64::engine::general_purpose::STANDARD.encode(hd_cell_png(size))
    }

    /// 매트→프루닝 단계: 세이지 배경 제거·냉회색 갑옷 보존·유령 잘라내기가
    /// 셀 1장 처리에서 함께 성립한다(미리보기 PNG도 같은 함수에서 나온다).
    #[test]
    fn matte_and_prune_cell_removes_sage_keeps_armor_prunes_ghosts() {
        let png = hd_cell_png(128);
        let (w, h, rgba, outcome) = matte_and_prune_cell(&png).unwrap();
        assert_eq!((w, h), (128, 128), "HD 셀은 원본 해상도 그대로");
        assert!(!outcome.matte.native_alpha);
        assert!(outcome.matte.removed_pct > 30, "배경 대부분 제거: {:?}", outcome.matte);
        assert!(!outcome.matte.over_removal_fallback, "정상 매트 — 폴백 없음");
        assert!(!outcome.matte.low_removal_warning);
        assert_eq!(outcome.pruned_blobs, 2, "구석 유령 2기 잘림: {}", outcome.pruned_blobs);
        assert!(!outcome.fallback_kept_original);
        let at = |x: usize, y: usize| rgba[(y * w + x) * 4 + 3];
        assert_eq!(at(2, 64), 0, "배경 알파 0");
        assert_eq!(at(64, 64), 255, "갑옷 보존");
        assert_eq!(at(4, 4), 0, "유령 프루닝(알파 0)");
        // 미리보기 PNG — 같은 상태(알파 분리+프루닝)를 HD 해상도로 담는다.
        let preview_bytes = base64::engine::general_purpose::STANDARD
            .decode(&outcome.preview_png_base64)
            .unwrap();
        let prev = image::load_from_memory(&preview_bytes).unwrap();
        assert_eq!((prev.width(), prev.height()), (128, 128));
        assert_eq!(prev.to_rgba8().into_raw()[(64 * 128 + 2) * 4 + 3], 0);
    }

    /// 과다 제거 안전장치 — 캐릭터 없는 세이지 프레임(배경만)은 매트가 거의
    /// 전부를 걷어 80% 임계를 넘는다 → 매트를 포기하고 원본(모두 불투명)을
    /// 유지 + 경고. 파편만 남는 3차 실측이 조용히 재현되지 않게 하는 방어선.
    #[test]
    fn over_removal_fallback_keeps_original() {
        let size = 64usize;
        let mut img = image::RgbaImage::new(size as u32, size as u32);
        for y in 0..size {
            for x in 0..size {
                let c = [115u8, 132, 125]; // 세이지만 있는 프레임 — 매트가 전부 걷는다
                img.put_pixel(x as u32, y as u32, image::Rgba([c[0], c[1], c[2], 255]));
            }
        }
        let mut buf = std::io::Cursor::new(Vec::new());
        image::DynamicImage::ImageRgba8(img)
            .write_to(&mut buf, image::ImageFormat::Png)
            .unwrap();
        let (w, h, rgba, outcome) = matte_and_prune_cell(&buf.into_inner()).unwrap();
        assert_eq!((w, h), (size, size));
        assert!(outcome.matte.over_removal_fallback, "제거율 ≥ 80% → 폴백: {:?}", outcome.matte);
        assert!(outcome.fallback_kept_original);
        assert_eq!(outcome.pruned_blobs, 0, "폴백에서는 프루닝도 건너뛴다");
        assert!(
            rgba.chunks_exact(4).all(|p| p[3] == 255),
            "원본이 통째로 유지된다(파편화 금지)"
        );
    }

    /// 기본 계약 회귀 — cell_size 32(기본)는 기존 계약과 동일: PPU=tile=32,
    /// durations 균등 round(1000/fps)=100(fps 10), 2^n 시트, 게이트는 축소 뒤
    /// 최종 프레임에 적용, manifest generation에 축소·매트 증거 명시 기록.
    #[test]
    fn export_scaled_deliverable_default32_contract() {
        let frames = vec![cell_b64(64), cell_b64(64)];
        let report = export_scaled_deliverable(
            &frames,
            &["front".to_string(), "back".to_string()],
            &[vec![0], vec![1]],
            32,
            10,
            "knight-export",
            "keyboard",
            true,
            false,
        )
        .unwrap();
        assert_eq!(report.source_cell, 64);
        assert_eq!(report.cell_size, 32);
        assert!(
            report.palette_size > 0 && report.palette_size <= 32,
            "shared 팔레트 ≤32: {}",
            report.palette_size
        );
        // 게이트 — 축소 뒤 최종 프레임 기준 7건(G1~G6 + G7; G8은 타일 경로 전용).
        assert_eq!(report.gate_outcomes.len(), 7);
        let g7 = report
            .gate_outcomes
            .iter()
            .find(|g| g.gate == crate::gates::GateId::G7Meta)
            .expect("G7 결과가 있다");
        assert!(
            matches!(g7.verdict, crate::gates::GateVerdict::Pass),
            "G7 통과: {:?}",
            g7
        );
        let manifest: serde_json::Value = serde_json::from_str(&report.manifest_json).unwrap();
        assert_eq!(manifest["preset"]["ppu"], 32, "PPU = 타일 크기 = 목표 셀");
        assert_eq!(manifest["preset"]["tile_size"], 32);
        assert_eq!(manifest["sheet"]["cell_width"], 32);
        assert_eq!(manifest["frame_layout"]["front"]["durations_ms"], 100, "fps 10 → 100ms 균등");
        assert_eq!(manifest["generation"]["export_scale"]["ratio"], 2);
        assert_eq!(manifest["generation"]["export_scale"]["target_cell"], 32);
        assert!(
            manifest["generation"]["cells"][0]["matte_removed_pct"].as_i64().unwrap() > 30,
            "매트 증거가 명시 기록된다: {}",
            manifest["generation"]["cells"][0]
        );
        // 시트 — 2상태×1프레임 = 1열×2행 → 32×64 (2^n).
        let sheet = image::load_from_memory(
            &base64::engine::general_purpose::STANDARD
                .decode(&report.sheet_png_base64)
                .unwrap(),
        )
        .unwrap();
        assert_eq!((sheet.width(), sheet.height()), (32, 64));
        // 정상 매트라 사람 경고는 없다.
        assert!(
            report.warnings.is_empty(),
            "정상 경로 경고 없음: {:?}",
            report.warnings
        );
    }

    /// 정수 축소 전제 — 임의 리사이즈는 존재하지 않는다: 목록 밖 셀 크기와
    /// 정수배가 아닌 조합은 거절된다(조사 결론 '정수 축소·팔레트').
    #[test]
    fn export_rejects_non_integer_and_out_of_list_sizes() {
        let frames = vec![cell_b64(64)];
        let states = ["front".to_string()];
        let e = export_scaled_deliverable(&frames, &states, &[vec![0]], 48, 10, "a", "keyboard", true, false)
            .unwrap_err();
        assert!(e.contains("not an export size"), "{e}");
        let e = export_scaled_deliverable(&frames, &states, &[vec![0]], 256, 10, "a", "keyboard", true, false)
            .unwrap_err();
        assert!(e.contains("integer downscale impossible"), "64/256 → 거절: {e}");
        let e = export_scaled_deliverable(&frames, &states, &[vec![0]], 64, 10, "a", "keyboard", true, false)
            .unwrap();
        assert_eq!(e.cell_size, 64, "64는 목록에 있고 64/64=1 정수 — 허용");
    }

    /// 미리보기와 내보내기가 같은 처리 함수를 쓴다 — 보인 것과 구운 것이 같다
    /// (결정론: 같은 입력이면 셀 보고가 동일).
    #[test]
    fn matte_preview_matches_export_cells() {
        let frames = vec![cell_b64(64), cell_b64(64)];
        let previews = matte_preview_cells(&frames).unwrap();
        assert_eq!(previews.len(), 2);
        let report = export_scaled_deliverable(
            &frames,
            &["front".to_string(), "back".to_string()],
            &[vec![0], vec![1]],
            32,
            10,
            "knight-export",
            "keyboard",
            true,
            false,
        )
        .unwrap();
        for (p, c) in previews.iter().zip(report.cells.iter()) {
            assert_eq!(p.matte.removed_pct, c.matte.removed_pct);
            assert_eq!(p.pruned_blobs, c.pruned_blobs);
            assert_eq!(p.preview_png_base64, c.preview_png_base64);
        }
    }
}
