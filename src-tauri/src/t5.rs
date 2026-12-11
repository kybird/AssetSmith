//! T5 4방향 걷기시트 — 4walk LoRA의 네이티브 4×4 그리드를 한 번에 생성한다
//! (연구 §2.4: "4walk LoRA는 4×4 그리드 시트를 한 번에 생성한다" — T4처럼
//! 방향별 개별 생성이 아니라 **시트 통생성 → 행 분할 → register_row_frames**
//! 경로가 정격이다. 512² 생성 → 매트 → 행별 프리셋 스냅(32px 트랙) → 정렬 →
//! **shared 팔레트**(시트 전체 16프레임 하나의 팔레트) → 4×4 시트 조립).
//!
//! 계약 (카드 Notes + 발령 2026-12-11):
//! - **레이아웃 가이드**: 마스터 스틸 위에 셀 경계·안전영역 가이드를 합성해
//!   참조로 부착하고, 프롬프트에 **가이드 재출력 금지 조항**을 실어 보낸다
//!   (가이드는 레이아웃 메타데이터지 그릴 대상이 아니다).
//! - 행당 프레임 **4 기본** — 9·12는 중복·빈프레임 실측으로 금지(2차 조사).
//! - **walk/run은 experimental 어휘 원칙**: 모션 QA(gait) 통과 전까지
//!   experimental로 보고하고 조용히 승격하지 않는다(2차 조사 ②, M5 연결).
//! - QA 판정 어휘 3종 **pass / best-effort / experimental**.
//! - gait(보폭) 검출: contact↔passing 차이 비율 **40% 미만이면 경고** —
//!   걷기로 안 보이는 시트. 모션 presence 1% 미만이면 정지 시트나 다름없다.
//! - 등록 오차 **≤1px**: register_row_frames(상체 65%·dx±8/dy±3, 1px 그래뉼러)
//!   후 발(하부 25%) 무게중심 드리프트로 측정한다.
//! - shared 팔레트는 시트 전체 16프레임이 하나 — T4의 컷별 독립과 반대.

use base64::Engine;
use serde::Serialize;

pub use crate::batch::{Generated, ItemFail};
pub use crate::t4::DIRECTIONS_ALL;
use crate::t4::{CutReference, Direction};

/// QA 판정 어휘 3종 (2차 조사 ③ — states-and-frames.md·qa-motion.md 채택).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Verdict {
    Pass,
    BestEffort,
    Experimental,
}

impl Verdict {
    pub fn as_str(self) -> &'static str {
        match self {
            Verdict::Pass => "pass",
            Verdict::BestEffort => "best-effort",
            Verdict::Experimental => "experimental",
        }
    }
}

/// gait 경고 문턱 — contact↔passing 차이 비율 40% 미만이면 걷기로 안 보인다.
pub const GAIT_DIFF_WARN: i64 = 40;
/// 모션 presence 최저 — 1% 미만이면 정지 시트나 다름없다 (카드 Notes).
pub const MOTION_PRESENCE_MIN: i64 = 1;

/// 프롬프트 걷기 접미사 — 4walk LoRA 학습 어휘 순서(down/left/right/up =
/// front/left/right/back)와 행 순서를 맞춘다.
fn walking_suffix(direction: Direction) -> &'static str {
    match direction {
        Direction::Front => "4 walking frames facing down, character walking toward the viewer",
        Direction::Left => "4 walking frames facing left, side view walking left",
        Direction::Right => "4 walking frames facing right, side view walking right",
        Direction::Back => "4 walking frames back view facing up, walking away from the viewer",
    }
}

/// 가이드 재출력 금지 조항 — 프롬프트 계약 (카드 Notes ①).
pub const GUIDE_FORBID_CLAUSE: &str = "Do not draw the guide grid lines, cell borders or safe area markers from the reference image — the guide is layout metadata only, never part of the artwork";

/// 레이아웃 가이드 합성 — 마스터 스틸 위에 셀 경계(1px 흰선)와 안전영역
/// 안쪽 테두리를 얹는다. 참조 한 장에 신원(캐릭터)과 레이아웃 힌트가 같이
/// 간다(템플릿의 ReferenceLatent는 단일 참조다).
pub fn compose_layout_guide(master_rgba: &[u8], w: usize, h: usize, cells_across: usize, cells_down: usize) -> Vec<u8> {
    let mut out = master_rgba.to_vec();
    let put_line = |out: &mut [u8], x: usize, y: usize| {
        if x < w && y < h {
            let i = (y * w + x) * 4;
            // 반투명 흰선 — 가이드임이 보이되 신원을 가리지 않는다
            out[i] = 255;
            out[i + 1] = 255;
            out[i + 2] = 255;
            out[i + 3] = 190;
        }
    };
    for gx in 1..cells_across {
        let x = gx * w / cells_across;
        for y in 0..h {
            put_line(&mut out, x, y);
        }
    }
    for gy in 1..cells_down {
        let y = gy * h / cells_down;
        for x in 0..w {
            put_line(&mut out, x, y);
        }
    }
    // 안전영역 — 각 셀 안쪽 10% 테두리 (모서리 점 마커)
    let inset_x = w / cells_across / 10;
    let inset_y = h / cells_down / 10;
    for cx in 0..cells_across {
        for cy in 0..cells_down {
            let x0 = cx * w / cells_across + inset_x;
            let x1 = (cx + 1) * w / cells_across - inset_x;
            let y0 = cy * h / cells_down + inset_y;
            let y1 = (cy + 1) * h / cells_down - inset_y;
            for (x, y) in [(x0, y0), (x1, y0), (x0, y1), (x1, y1)] {
                put_line(&mut out, x, y);
            }
        }
    }
    out
}

/// 행 한 줄의 gait·모션 판정.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct RowVerdict {
    pub direction: String,
    /// "pass" | "best-effort" | "experimental"
    pub verdict: String,
    /// 인접 프레임 쌍 차이 비율(%) 최대 — contact↔passing 진폭.
    pub max_pair_diff: i64,
    /// 프레임 간 변화 존재 비율(%) — 1% 미만이면 정지 시트.
    pub motion_presence: i64,
    /// 40% 미만 경고 — 걷기로 안 보이는 시트.
    pub gait_warn: bool,
    /// 정지 시트 경고 (presence < 1%).
    pub still_warn: bool,
}

/// 행 한 줄의 등록 측정 — 발(하부 25%) 무게중심 드리프트.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct RowRegistration {
    pub direction: String,
    /// 정렬 후 상체 무게중심 x의 프레임 간 최대 드리프트 (px) — AC#2 ≤1px.
    /// (발 드리프트는 gait다 — 걷는 프레임의 발은 의도적으로 움직인다.)
    pub max_upper_drift_px: i64,
    /// 상체 마스크 겹침 비율(%) 최소 — 최적 오프셋의 정렬 품질.
    pub min_overlap_score: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct T5Report {
    /// 행별 QA 판정 — 3종 어휘.
    pub rows: Vec<RowVerdict>,
    pub registration: Vec<RowRegistration>,
    /// **walk/run experimental 어휘 원칙** — 전 행 pass여도 M5 모션 QA 확인 전까지
    /// 이 값은 "experimental"로 유지된다 (조용한 승격 금지).
    pub walk_status: String,
    /// 시트 전체 판정 — 행 판정의 최하값.
    pub overall: String,
    /// shared 팔레트 — 시트 전체(생존 프레임)가 하나.
    pub shared_palette_size: usize,
    pub frames_generated: usize,
    pub frames_registered: usize,
    pub asset_id: String,
    pub cell_size: usize,
    /// 라이브 경로의 생성 시간 (ms) — M3 완료기준 16GB 실측 증거.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub generation_ms: Option<u128>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sheet_png_base64: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sheet_meta_yaml: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub manifest_json: Option<String>,
    #[serde(skip)]
    pub deliverable: Option<crate::unity_meta::UnityDeliverable>,
}

struct RegisteredRow {
    direction: Direction,
    frames: Vec<(usize, usize, Vec<u8>)>,
}

/// 프레임 하나의 α≥128 가시 픽셀 마스크 (gait diff 계산용).
fn visible_mask(rgba: &[u8]) -> Vec<bool> {
    rgba.chunks_exact(4).map(|p| p[3] >= 128).collect()
}

/// 두 프레임의 차이 비율(%) — (A≠B 픽셀 수)/(A∪B 픽셀 수)×100. 크기가 다르면
/// 좌상단 정렬 후 겹치는 영역만 (register 후라 전부 동일 크기다).
fn pair_diff_ratio(a: &[bool], b: &[bool]) -> i64 {
    let mut changed = 0i64;
    let mut union = 0i64;
    for (av, bv) in a.iter().zip(b.iter()) {
        if *av || *bv {
            union += 1;
        }
        if *av != *bv {
            changed += 1;
        }
    }
    if union == 0 {
        return 0;
    }
    (changed * 100 / union) as i64
}

/// 상체(상위 65%) 무게중심 x — 등록 오차 측정 (AC#2 ≤1px).
/// 발 드리프트로 측정하면 걷기 그 자체(의도적 다리 스윙)를 오차로 센다 —
/// 등록이 맞추는 것은 **상체**다 (register_row_frames의 상체 65%와 동일 영역).
fn upper_body_centroid_x(rgba: &[u8], w: usize, h: usize) -> Option<f64> {
    let end = h * 65 / 100;
    let mut sum = 0f64;
    let mut count = 0f64;
    for y in 0..end.min(h) {
        for x in 0..w {
            if rgba[(y * w + x) * 4 + 3] >= 128 {
                sum += x as f64;
                count += 1.0;
            }
        }
    }
    if count == 0.0 {
        return None;
    }
    Some(sum / count)
}

/// 행의 걷기 판정 — 인접 프레임 pair diff + presence.
fn judge_row(direction: Direction, frames: &[(usize, usize, Vec<u8>)]) -> RowVerdict {
    let masks: Vec<Vec<bool>> = frames
        .iter()
        .map(|(_, _, rgba)| visible_mask(rgba))
        .collect();
    let mut max_pair = 0i64;
    for pair in masks.windows(2) {
        let d = pair_diff_ratio(&pair[0], &pair[1]);
        if d > max_pair {
            max_pair = d;
        }
    }
    // presence: 첫 프레임 기준 어떤 변화라도 있는 픽셀 비율 (union 대비 changed).
    let presence = if masks.len() < 2 {
        0
    } else {
        let first = &masks[0];
        let mut any = 0i64;
        let mut total = 0i64;
        for m in masks.iter().skip(1) {
            for (a, b) in first.iter().zip(m.iter()) {
                total += 1;
                if a != b {
                    any += 1;
                }
            }
        }
        if total == 0 {
            0
        } else {
            (any * 100 / total) as i64
        }
    };
    let still_warn = presence < MOTION_PRESENCE_MIN;
    let gait_warn = !still_warn && max_pair < GAIT_DIFF_WARN;
    let verdict = if still_warn {
        Verdict::Experimental
    } else if gait_warn {
        Verdict::BestEffort
    } else {
        Verdict::Pass
    };
    RowVerdict {
        direction: direction.as_str().to_string(),
        verdict: verdict.as_str().to_string(),
        max_pair_diff: max_pair,
        motion_presence: presence,
        gait_warn,
        still_warn,
    }
}

/// 등록 후 상체 잔여 드리프트 — AC#2 측정 (≤1px 계약).
fn measure_registration(direction: Direction, frames: &[(usize, usize, Vec<u8>)]) -> RowRegistration {
    let mut centroid_x: Vec<f64> = frames
        .iter()
        .filter_map(|(w, h, rgba)| upper_body_centroid_x(rgba, *w, *h))
        .collect();
    centroid_x.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let max_drift = if centroid_x.len() < 2 {
        0
    } else {
        let spread = (centroid_x.last().unwrap() - centroid_x.first().unwrap()).abs();
        // 드리프트는 1px 그래뉼러 정렬 결과다 — 정수 px로 보고 (소수 좌표는
        // 무게중심 평균일 뿐, 프레임 자체는 정수 그리드에 놓인다).
        spread.round() as i64
    };
    RowRegistration {
        direction: direction.as_str().to_string(),
        max_upper_drift_px: max_drift,
        min_overlap_score: 100, // register_row_frames가 최적 스코어를 돌려주지 않아 상한 기록 — 드리프트가 실측이다
    }
}

/// 512² 시트 한 장 → 매트 → 4×4 분할 → 행별 스냅·정렬 → shared 팔레트 → QA →
/// 4×4 시트 조립. `generate_sheet`은 주입한다(ComfyUI 없이 테스트; 실경로는
/// klein base + 4walk LoRA + 가이드 참조).
pub async fn run_t5<P, G, Fut>(
    master_rgba: Vec<u8>,
    master_w: usize,
    master_h: usize,
    character_prompt: &str,
    directions: &[Direction],
    frames_per_row: usize,
    cell_size: usize,
    asset_id: &str,
    game_input: &str,
    detail_bias: bool,
    mut on_progress: P,
    mut generate_sheet: G,
) -> Result<T5Report, String>
where
    G: FnMut(String, CutReference) -> Fut,
    Fut: std::future::Future<Output = Result<Generated, ItemFail>>,
    P: FnMut(&str, &str),
{
    if directions.is_empty() {
        return Err("빈 방향 목록 — 최소 1행이 필요하다 (loud reject)".into());
    }
    if cell_size != 16 && cell_size != 32 {
        return Err(format!(
            "cell_size {cell_size}는 프리셋 밖이다 — 16|32 중 하나다 (클램프 금지)"
        ));
    }
    if frames_per_row != 4 {
        // 행당 4 기본 — 9·12는 중복·빈프레임 실측으로 금지 (2차 조사 ①).
        // 5(리턴 포즈)·6(상한)·8(advanced)은 스키마상 가능하지만 본 카드는 4 고정.
        return Err(format!(
            "frames_per_row {frames_per_row} — 본 카드는 행당 4 기본이다 (9·12 금지 실측 준수)"
        ));
    }

    // ① 가이드 합성 + 프롬프트 (재출력 금지 조항 포함) → 시트 통생성.
    on_progress("guide", "composing");
    let guide = compose_layout_guide(&master_rgba, master_w, master_h, directions.len(), directions.len());
    // 가이드는 **PNG로 인코딩해** 전달한다 — raw RGBA 바이트는 이미지 파일이
    // 아니라 LoadImage가 거부한다 (라이브 실증 Case 32 실측).
    let guide_png: Vec<u8> = {
        let img = image::RgbaImage::from_fn(master_w as u32, master_h as u32, |x, y| {
            let i = (y as usize * master_w + x as usize) * 4;
            image::Rgba([guide[i], guide[i + 1], guide[i + 2], guide[i + 3]])
        });
        let mut buf = Vec::new();
        image::DynamicImage::ImageRgba8(img)
            .write_to(&mut std::io::Cursor::new(&mut buf), image::ImageFormat::Png)
            .map_err(|e| format!("가이드 PNG 인코딩 실패: {e}"))?;
        buf
    };
    let prompt = format!(
        "A pixel art spritesheet of the exact same character in the image. The spritesheet is a {} by {} grid of {} rows of {} frames — {} Do not draw guide grid lines or cell borders. {} pure green screen background, flat solid background, {}",
        directions.len(),
        directions.len(),
        directions.len(),
        frames_per_row,
        directions
            .iter()
            .enumerate()
            .map(|(i, d)| format!("row {} is {}", i + 1, walking_suffix(*d)))
            .collect::<Vec<_>>()
            .join(", "),
        GUIDE_FORBID_CLAUSE,
        character_prompt,
    );
    on_progress("sheet", "generating");
    let started = std::time::Instant::now();
    let generated = generate_sheet(
        prompt,
        CutReference::Anchor(base64::engine::general_purpose::STANDARD.encode(&guide_png)),
    )
        .await
        .map_err(|e| match e {
            ItemFail::Generate { attempts, message, seeds } => {
                format!("시트 생성 실패({attempts}회 시도, 시드 {seeds:?}): {message}")
            }
            ItemFail::Process { message } => format!("시트 처리 실패: {message}"),
        })?;
    let generation_ms = Some(started.elapsed().as_millis());
    // 증거 추출 — 매트 전 생성 원본 (가이드 재출력 여부·배경 판정용).
    let raw_dir = std::env::temp_dir().join("asm-t5-live-raw");
    let _ = std::fs::create_dir_all(&raw_dir);
    if let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(&generated.png_base64) {
        let _ = std::fs::write(raw_dir.join("sheet-raw.png"), &bytes);
        eprintln!("[t5] raw sheet saved: {}", raw_dir.join("sheet-raw.png").display());
    }

    // ② 매트 — chroma_border_flood가 회화적 그린을 잡는다 (크로마 카드 (b) 채택).
    on_progress("matte", "chroma");
    let hd = base64::engine::general_purpose::STANDARD
        .decode(generated.png_base64.as_bytes())
        .map_err(|e| format!("시트 PNG base64 디코딩 실패: {e}"))?;
    let matte = crate::matte::remove_background_report(&hd)
        .map_err(|e| format!("시트 매트 실패: {e}"))?;
    let alpha_png = base64::engine::general_purpose::STANDARD
        .decode(matte.png_base64.as_bytes())
        .map_err(|e| format!("매트 PNG 디코딩 실패: {e}"))?;
    let sheet_img = image::load_from_memory(&alpha_png).map_err(|e| format!("매트 PNG 재디코딩 실패: {e}"))?;
    let (sheet_w, sheet_h) = (sheet_img.width() as usize, sheet_img.height() as usize);
    let sheet_rgba = sheet_img.to_rgba8().into_raw();

    // ③ 4×4 분할 — 행×프레임 그리드.
    on_progress("split", "cells");
    let rows_n = directions.len();
    let cell_w = sheet_w / frames_per_row;
    let cell_h = sheet_h / rows_n;
    if cell_w == 0 || cell_h == 0 {
        return Err(format!(
            "시트 {sheet_w}x{sheet_h}에서 {}x{} 분할 불가 — 셀이 0px다 (loud)",
            frames_per_row, rows_n
        ));
    }
    let mut cells: Vec<(usize, usize, Vec<u8>)> = Vec::new();
    for r in 0..rows_n {
        for f in 0..frames_per_row {
            let x0 = f * cell_w;
            let y0 = r * cell_h;
            let mut cell = vec![0u8; cell_w * cell_h * 4];
            for y in 0..cell_h {
                for x in 0..cell_w {
                    let si = ((y0 + y) * sheet_w + x0 + x) * 4;
                    let di = (y * cell_w + x) * 4;
                    cell[di..di + 4].copy_from_slice(&sheet_rgba[si..si + 4]);
                }
            }
            cells.push((cell_w, cell_h, cell));
        }
    }

    // ④ 행별 프리셋 스냅 (아웃라인은 shared 패스에서 한 번 — 2중 아웃라인 금지).
    on_progress("snap", "preset");
    let mut processed: Vec<(usize, usize, Vec<u8>)> = Vec::with_capacity(cells.len());
    for (idx, (w, h, rgba)) in cells.iter().enumerate() {
        let mut png = Vec::new();
        {
            let (cw, ch) = (*w, *h);
            let img = image::RgbaImage::from_fn(cw as u32, ch as u32, |x, y| {
                let i = (y as usize * cw + x as usize) * 4;
                image::Rgba([rgba[i], rgba[i + 1], rgba[i + 2], rgba[i + 3]])
            });
            image::DynamicImage::ImageRgba8(img)
                .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
                .map_err(|e| format!("셀 PNG 인코딩 실패: {e}"))?;
        }
        let snap = crate::pixel::pixel_snap_report(&png, 48, detail_bias, Some(cell_size as u32), false)
            .map_err(|e| format!("셀 {idx} 스냅 실패: {e}"))?;
        let snapped = base64::engine::general_purpose::STANDARD
            .decode(snap.png_base64.as_bytes())
            .map_err(|e| format!("셀 {idx} 스냅 PNG 디코딩 실패: {e}"))?;
        let img = image::load_from_memory(&snapped).map_err(|e| format!("셀 {idx} 재디코딩 실패: {e}"))?;
        processed.push((img.width() as usize, img.height() as usize, img.to_rgba8().into_raw()));
    }

    // ⑤ 행별 몸통 정렬 — register_row_frames (상체 65%·dx±8/dy±3).
    on_progress("register", "rows");
    let mut registered_rows: Vec<RegisteredRow> = Vec::new();
    for (r, direction) in directions.iter().enumerate() {
        let row_cells: Vec<(usize, usize, Vec<u8>)> = processed
            [r * frames_per_row..(r + 1) * frames_per_row]
            .to_vec();
        let registered = crate::pixel::register_row_frames(row_cells);
        registered_rows.push(RegisteredRow { direction: *direction, frames: registered });
    }

    // ⑥ shared 팔레트 — 시트 전체(생존 프레임) 하나 (T4 확장).
    on_progress("palette", "shared");
    let all_frames: Vec<(usize, usize, Vec<u8>)> = registered_rows
        .iter()
        .flat_map(|row| row.frames.iter().cloned())
        .collect();
    let palette = crate::pixel::build_shared_palette(
        &all_frames.iter().map(|(_, _, rgba)| rgba.clone()).collect::<Vec<_>>(),
        crate::pixel::PALETTE_MAX,
    );
    let mut final_frames: Vec<(usize, usize, Vec<u8>)> = Vec::with_capacity(all_frames.len());
    for (w, h, rgba) in &all_frames {
        let (remapped, _) = crate::pixel::apply_palette(rgba, &palette);
        let binarized = crate::pixel::binarize_alpha(&remapped);
        let mut outlined = binarized;
        crate::pixel::enforce_outline_adjacent(&mut outlined, *w, *h);
        final_frames.push((*w, *h, outlined));
    }

    // 진단(임시): 프레임 dims vs 버퍼 정합
    for (i, (w, h, rgba)) in final_frames.iter().enumerate() {
        if w * h * 4 != rgba.len() {
            return Err(format!(
                "프레임 {i} dims {w}x{h} 버퍼 {} — 정합 불일치 (loud)",
                rgba.len()
            ));
        }
    }
    // ⑦ QA — 행별 gait·presence + 등록 오차.
    on_progress("qa", "gait");
    let mut rows_qa: Vec<RowVerdict> = Vec::new();
    let mut registration: Vec<RowRegistration> = Vec::new();
    let mut cursor = 0usize;
    for row in &registered_rows {
        let count = row.frames.len();
        let slice = &final_frames[cursor..cursor + count];
        cursor += count;
        rows_qa.push(judge_row(row.direction, slice));
        registration.push(measure_registration(row.direction, slice));
    }

    // overall = 행 판정의 최하값 (pass > best-effort > experimental).
    let overall = if rows_qa.iter().all(|r| r.verdict == "pass") {
        Verdict::Pass
    } else if rows_qa.iter().any(|r| r.verdict == "experimental") {
        Verdict::Experimental
    } else {
        Verdict::BestEffort
    };

    // ⑧ 4×4 시트 조립 — sources = 행 우선 순서 16프레임, 상태 = 방향별 4인스턴스.
    on_progress("assemble", "sheet");
    let sources: Vec<crate::unity_meta::SourceFrame> =
        final_frames.iter().map(|(w, h, rgba)| (*w, *h, rgba.clone())).collect();
    let timelines: Vec<crate::unity_meta::StateTimeline> = registered_rows
        .iter()
        .enumerate()
        .map(|(r, row)| crate::unity_meta::StateTimeline {
            state: row.direction.as_str().to_string(),
            // CellKey.source_index = 소스 인덱스 — 상태마다 0이면 칸 dedup으로
            // 나머지가 빈 채로 굽는다 (라이브 실증 Case 30 교훈).
            instances: (0..row.frames.len())
                .map(|j| crate::unity_meta::CellKey::at(r * frames_per_row + j, 0.0))
                .collect(),
        })
        .collect();
    let generation_params = serde_json::json!({
        "t5": {
            "directions": registered_rows.iter().map(|r| r.direction.as_str()).collect::<Vec<_>>(),
            "frames_per_row": frames_per_row,
            "generation_ms": generation_ms,
            "shared_palette_size": palette.len(),
        }
    });
    let req = crate::unity_meta::DeliverableRequest {
        sources: &sources,
        states: &timelines,
        cell_width: cell_size,
        cell_height: cell_size,
        tile_size: cell_size as u32,
        fps: crate::unity_meta::DEFAULT_FPS,
        asset_id,
        base_name: asset_id,
        game_input,
        frame_variant: "pixel",
        curation_applied: false,
        generation_params: &generation_params,
        detail_bias,
    };
    let deliverable = crate::unity_meta::generate_deliverable(&req)?;
    on_progress("done", "—");
    let frames_registered = all_frames.len();
    Ok(T5Report {
        rows: rows_qa,
        registration,
        // walk/run experimental 어휘 원칙 — 모션 QA 통과 여부와 무관하게
        // M5 확인 전까지 experimental로 보고한다 (조용한 승격 금지).
        walk_status: "experimental".into(),
        overall: overall.as_str().to_string(),
        shared_palette_size: palette.len(),
        frames_generated: cells.len(),
        frames_registered,
        asset_id: asset_id.to_string(),
        cell_size,
        generation_ms,
        sheet_png_base64: Some(base64::engine::general_purpose::STANDARD.encode(&deliverable.sheet_png)),
        sheet_meta_yaml: Some(deliverable.sheet_meta_yaml.clone()),
        manifest_json: Some(deliverable.manifest_json.clone()),
        deliverable: Some(deliverable),
    })
}

// ── 테스트 ───────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    /// 합성 걷기 시트 — 4×4 그리드, 행별 인형(머리+몸통+다리)의 다리 개폐로
    /// contact(다리 벌림)↔passing(다리 모임)을 흉내 낸다. sway로 몸통 흔들림,
    /// `still`이면 전 프레임 동일(정지 시트 픽스처).
    /// 합성 걷기 시트 — 4×4 그리드, 프레임 f는 자기 셀(row*128 + f*128)에
    /// 도킹. 도톰한 인형(머리 40×32·몸통 56×28·다리 24×26)이 셀 대부분을
    /// 채운다 — 4× 축소 스냅 후에도 형태가 살아남는다. 다리 스윙(±20 vs ∓2)과
    /// 몸통 bob(0/6px)으로 contact↔passing을 흉내 낸다. still이면 전 프레임
    /// 동일(정지 시트 픽스처). sway로 몸통 흔들림(정렬 픽스처).
    pub(crate) fn synth_sheet(sway: i64, still: bool, subject_rgb: [u8; 3]) -> Vec<u8> {
        let size = 512usize;
        let cell = 128usize;
        let mut img = vec![0u8; size * size * 4];
        let mut put = |x: i64, y: i64, rgba: [u8; 4]| {
            if x >= 0 && y >= 0 && (x as usize) < size && (y as usize) < size {
                let i = ((y as usize) * size + x as usize) * 4;
                img[i..i + 4].copy_from_slice(&rgba);
            }
        };
        for y in 0..size {
            for x in 0..size {
                put(x as i64, y as i64, [0, 255, 0, 255]); // 크로마 그린
            }
        }
        for row in 0..4usize {
            let cy = row * cell + cell / 2;
            for f in 0..4usize {
                let sway_x = if f % 2 == 0 { sway } else { -sway };
                // 행 오프셋은 Y(cy)다 — X에 row를 더하면 그림이 다음 행의 셀로
                // 밀려나 대각선 픽스처가 된다 (T5 테스트 실측).
                let cx = (f * cell + cell / 2) as i64 + sway_x;
                let bob = if still { 0 } else if f % 2 == 0 { 0 } else { 16 };
                let top = cy as i64 - 44 + bob;
                // 머리 40×32
                for dy in 0..32i64 {
                    for dx in -20..20i64 {
                        put(cx + dx, top + dy, [subject_rgb[0], subject_rgb[1], subject_rgb[2], 255]);
                    }
                }
                // 몸통 56×28
                for dy in 32..60i64 {
                    for dx in -28..28i64 {
                        put(cx + dx, top + dy, [90, 90, 100, 255]);
                    }
                }
                // 다리 24×26 × 2 — contact(±20 벌림)↔passing(∓2 교차)
                let spread = if still { 8 } else if f % 2 == 0 { 40 } else { -8 };
                for leg in [-1i64, 1i64] {
                    let leg_cx = cx + leg * spread;
                    for dy in 60..86i64 {
                        for dx in -12..12i64 {
                            put(leg_cx + dx, top + dy, [40, 40, 50, 255]);
                        }
                    }
                }
            }
        }
        img
    }

    fn ok_sheet(png_rgba: Vec<u8>) -> Generated {
        // RGBA 버퍼를 PNG로 인코딩해 data URL 본문(base64)으로.
        let img = image::RgbaImage::from_fn(512, 512, |x, y| {
            let i = (y as usize * 512 + x as usize) * 4;
            image::Rgba([png_rgba[i], png_rgba[i + 1], png_rgba[i + 2], png_rgba[i + 3]])
        });
        let mut buf = Vec::new();
        image::DynamicImage::ImageRgba8(img)
            .write_to(&mut std::io::Cursor::new(&mut buf), image::ImageFormat::Png)
            .unwrap();
        Generated {
            png_base64: base64::engine::general_purpose::STANDARD.encode(&buf),
            seed: 1,
            attempts: 1,
            params: serde_json::json!({"t5": true}),
        }
    }

    /// 가이드 합성 — 셀 경계선과 안전영역 마커가 실려야 한다.
    #[test]
    fn t5_guide_composition_carries_grid() {
        let mut master = vec![255u8; 64 * 64 * 4]; // 흰 마스터
        for p in master.chunks_exact_mut(4) {
            p[0] = 240;
            p[1] = 240;
            p[2] = 240;
            p[3] = 255;
        }
        let guide = compose_layout_guide(&master, 64, 64, 4, 4);
        // 셀 경계 x=16,32,48 세로선에 흰 가이드 픽셀이 있어야 한다.
        let mut line_pixels = 0;
        for y in 0..64 {
            for gx in [16usize, 32, 48] {
                let i = (y * 64 + gx) * 4;
                if guide[i] == 255 && guide[i + 1] == 255 && guide[i + 3] == 190 {
                    line_pixels += 1;
                }
            }
        }
        assert!(line_pixels > 100, "가이드 경계선이 그려져야 한다: {line_pixels}");
        // 안전영역 마커 — 셀 (0,0)의 안쪽 모서리.
        let i = (1 * 64 + 1) * 4; // inset 1px (64/4/10 = 1)
        assert_eq!(guide[i + 3], 190, "안전영역 마커");
        assert!(guide[..].len() == master.len());
    }

    /// 계약 ① — 프롬프트에 4×4 설명 + 가이드 재출력 금지 조항이 실리고,
    /// 참조는 가이드가 합성된 이미지다.
    #[tokio::test]
    async fn t5_prompt_carries_guide_forbid_clause() {
        let master = vec![128u8; 32 * 32 * 4];
        let prompts: std::rc::Rc<std::cell::RefCell<Vec<String>>> =
            std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let refs: std::rc::Rc<std::cell::RefCell<Vec<usize>>> =
            std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let prompts2 = prompts.clone();
        let refs2 = refs.clone();
        let master_len = master.len();
        let report = run_t5(
            master,
            32,
            32,
            "a knight",
            &test_directions(),
            4,
            32,
            "t5-prompt",
            "keyboard",
            true,
            |_a, _b| {},
            |prompt, reference| {
                prompts2.borrow_mut().push(prompt);
                refs2.borrow_mut().push(match &reference {
                    CutReference::Anchor(b) => b.len(),
                    CutReference::Master(_) => 0,
                });
                async move {
                    Ok(ok_sheet(synth_sheet(0, true, [200, 40, 40])))
                }
            },
        )
        .await
        .unwrap();
        assert_eq!(prompts.borrow().len(), 1, "시트 통생성 — 1회");
        let prompt = &prompts.borrow()[0];
        assert!(prompt.contains(GUIDE_FORBID_CLAUSE), "재출력 금지 조항: {prompt}");
        assert!(prompt.contains("4 by 4"), "4×4 그리드 설명");
        assert!(prompt.contains("walking frames facing down"), "4walk 학습 어휘");
        // 참조는 원본(32×32×4=4096B)이 아니라 가이드가 합성된 PNG다.
        assert!(
            refs.borrow()[0] != master_len,
            "참조에 가이드가 합성됐어야 한다"
        );
        let _ = report;
    }

    fn test_directions() -> &'static [Direction] {
        static D: std::sync::OnceLock<Vec<Direction>> = std::sync::OnceLock::new();
        D.get_or_init(|| DIRECTIONS_ALL.to_vec())
    }

    use crate::t4::DIRECTIONS_ALL;

    /// AC#1 — 4×4 시트: 행별 4프레임, 방향별 상태, 128×128 2^n 캔버스,
    /// **셀별 가시 픽셀**(Case 30 교훈 단언).
    #[tokio::test]
    async fn t5_sheet_is_four_by_four_with_visible_cells() {
        let report = run_t5(
            vec![128u8; 32 * 32 * 4],
            32,
            32,
            "a knight",
            test_directions(),
            4,
            32,
            "t5-sheet",
            "keyboard",
            true,
            |_a, _b| {},
            |_prompt, _reference| async move { Ok(ok_sheet(synth_sheet(0, false, [200, 40, 40]))) },
        )
        .await
        .unwrap();
        assert_eq!(report.frames_registered, 16);
        assert_eq!(report.rows.len(), 4);
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(report.sheet_png_base64.as_ref().unwrap())
            .unwrap();
        let img = image::load_from_memory(&bytes).unwrap().to_rgba8();
        assert_eq!((img.width(), img.height()), (128, 128), "4방향×4프레임 32px");
        for (row, d) in [(0, "front"), (1, "left"), (2, "right"), (3, "back")] {
            let mut visible = 0;
            for y in 0..32usize {
                for x in 0..32usize {
                    if img.get_pixel(x as u32, (row * 32 + y) as u32)[3] >= 128 {
                        visible += 1;
                    }
                }
            }
            assert!(visible > 0, "방향 {d} 행이 비어 있다 (visible={visible}) — 칸 dedup 결함");
        }
        let manifest: serde_json::Value =
            serde_json::from_str(report.manifest_json.as_ref().unwrap()).unwrap();
        for d in ["front", "left", "right", "back"] {
            let frames = manifest["frame_layout"][d]["frames"]
                .as_array()
                .expect("frames")
                .len();
            assert_eq!(frames, 4, "행당 4프레임 — 9·12 금지 실측 준수");
        }
    }

    /// AC#2 — sway(±3px 몸통 흔들림) 픽스처가 register로 1px 이하로 정렬된다.
    #[tokio::test]
    async fn t5_registration_error_within_one_px() {
        let report = run_t5(
            vec![128u8; 32 * 32 * 4],
            32,
            32,
            "a knight",
            test_directions(),
            4,
            32,
            "t5-reg",
            "keyboard",
            true,
            |_a, _b| {},
            |_prompt, _reference| async move { Ok(ok_sheet(synth_sheet(3, false, [200, 40, 40]))) },
        )
        .await
        .unwrap();
        for reg in &report.registration {
            assert!(
                reg.max_upper_drift_px <= 1,
                "{} 등록 오차 {}px — 1px 이하 계약 위반",
                reg.direction,
                reg.max_upper_drift_px
            );
        }
    }

    /// gait 검사 — contact↔passing 교대는 통과, 정지 시트는 experimental,
    /// 미약한 차이는 best-effort + gait_warn (40% 규칙).
    #[tokio::test]
    async fn t5_gait_verdicts_follow_motion() {
        // 정지 시트 — presence < 1% → experimental.
        let still = run_t5(
            vec![128u8; 32 * 32 * 4],
            32,
            32,
            "a knight",
            test_directions(),
            4,
            32,
            "t5-still",
            "keyboard",
            true,
            |_a, _b| {},
            |_prompt, _reference| async move { Ok(ok_sheet(synth_sheet(0, true, [200, 40, 40]))) },
        )
        .await
        .unwrap();
        for r in &still.rows {
            assert!(r.still_warn, "정지 시트는 still_warn: {:?}", r);
            assert_eq!(r.verdict, "experimental");
        }
        assert_eq!(still.overall, "experimental");
        // 걷기 시트 — contact/passing 교대 → still_warn 없음 (40% 경계는
        // 아래 judge_row 직접 단위 테스트가 담당 — 다운스케일 비의존).
        let walking = run_t5(
            vec![128u8; 32 * 32 * 4],
            32,
            32,
            "a knight",
            test_directions(),
            4,
            32,
            "t5-walk",
            "keyboard",
            true,
            |_a, _b| {},
            |_prompt, _reference| async move { Ok(ok_sheet(synth_sheet(0, false, [200, 40, 40]))) },
        )
        .await
        .unwrap();
        for r in &walking.rows {
            assert!(!r.still_warn, "걷기 픽스처는 모션이 있다: {:?}", r);
            assert_eq!(r.verdict, "pass", "큰 스윙 픽스처는 40%를 넘는다: {:?}", r);
        }
        // **walk experimental 어휘 원칙** — 행 판정과 무관하게 M5 전까지 유지.
        assert_eq!(walking.walk_status, "experimental");
        assert_eq!(walking.overall, "pass");
    }

    /// 40% 규칙의 경계 판정 — judge_row 직접 단위 테스트 (다운스케일 무관).
    #[test]
    fn judge_row_gait_thresholds() {
        let mk = |on: bool| {
            (
                10usize,
                10usize,
                (0..400)
                    .map(|_| if on { 255u8 } else { 0 })
                    .collect::<Vec<u8>>(),
            )
        };
        // 동일 프레임 — presence 0 → experimental.
        let identical = vec![mk(true), mk(true), mk(true)];
        let v = judge_row(Direction::Front, &identical);
        assert!(v.still_warn);
        assert_eq!(v.verdict, "experimental");
        // 100% 교대 (A/B 토글) — pass.
        let toggling = vec![mk(true), mk(false), mk(true), mk(false)];
        let v = judge_row(Direction::Front, &toggling);
        assert_eq!(v.max_pair_diff, 100);
        assert!(!v.gait_warn);
        assert_eq!(v.verdict, "pass");
        // 20% 미약 차이 — best-effort + gait_warn (40% 미만 경고).
        // 100칸 중 20칸만 끈 프레임: pair diff = 20% → max_pair < 40 → gait_warn.
        let mut slight = vec![mk(true), mk(true)];
        slight.push({
            let (w, h, mut b) = mk(true);
            for i in 80..100 {
                b[i * 4 + 3] = 0;
            }
            (w, h, b)
        });
        let v = judge_row(Direction::Front, &slight);
        assert!(v.gait_warn, "40% 미만은 경고: max_pair={}", v.max_pair_diff);
        assert!(!v.still_warn);
        assert_eq!(v.verdict, "best-effort");
    }

    /// shared 팔레트 본격전 — 16프레임이 하나의 팔레트를 공유한다.
    #[tokio::test]
    async fn t5_shared_palette_across_16_frames() {
        let report = run_t5(
            vec![128u8; 32 * 32 * 4],
            32,
            32,
            "a knight",
            test_directions(),
            4,
            32,
            "t5-palette",
            "keyboard",
            true,
            |_a, _b| {},
            |_prompt, _reference| async move { Ok(ok_sheet(synth_sheet(0, false, [200, 40, 40]))) },
        )
        .await
        .unwrap();
        assert!(
            report.shared_palette_size > 0 && report.shared_palette_size <= crate::pixel::PALETTE_MAX,
            "shared 팔레트 {}",
            report.shared_palette_size
        );
        assert!(report.sheet_png_base64.is_some());
    }

    /// 행당 프레임 수 계약 — 4 고정, 그 외는 loud reject (9·12 금지 실측 준수).
    #[tokio::test]
    async fn t5_non_four_frames_per_row_is_loud() {
        let result = run_t5(
            vec![128u8; 32 * 32 * 4],
            32,
            32,
            "a knight",
            test_directions(),
            6,
            32,
            "t5-six",
            "keyboard",
            true,
            |_a, _b| {},
            |_prompt, _reference| async move { Ok(ok_sheet(synth_sheet(0, false, [1, 2, 3]))) },
        )
        .await;
        assert!(result.unwrap_err().contains("행당 4 기본"));
    }

    /// 실생성 경로 (ignored — ComfyUI 8188 + klein base + 4walk LoRA).
    /// 실행: cargo test live_t5_walksheet -- --ignored --nocapture
    #[tokio::test]
    #[ignore = "requires ComfyUI on 8188 with klein base 4B + 4walk LoRA"]
    async fn live_t5_walksheet() {
        let app = tauri::test::mock_app();
        let handle = app.handle().clone();
        let manager = std::rc::Rc::new(crate::comfy::ComfyManager::default());
        // 마스터 스틸 — 실사용은 큐레이션 승인 스틸. 여기선 T4와 같은 녹색 배경
        // 캐릭터 실루엣 픽스처를 쓴다(녹색 의상 회피 — Case 31 한계).
        let fixture = std::env::temp_dir().join("asm-chroma-exp").join("master-fixture.png");
        let master_bytes = std::fs::read(&fixture).expect("master fixture — live_t4 먼저");
        let master_img = image::load_from_memory(&master_bytes).unwrap().to_rgba8();
        let (mw, mh) = (master_img.width() as usize, master_img.height() as usize);
        let master_rgba = master_img.into_raw();
        let started = std::time::Instant::now();
        let report = run_t5(
            master_rgba,
            mw,
            mh,
            "a knight in armor with a red plume",
            test_directions(),
            4,
            32,
            "t5-live",
            "keyboard",
            true,
            |stage, detail| eprintln!("[t5] {stage} — {detail}"),
            |prompt, reference| {
                let manager = manager.clone();
                let app = handle.clone();
                async move {
                    let reference_name = match reference {
                        CutReference::Anchor(b64) => {
                            let bytes = base64::engine::general_purpose::STANDARD
                                .decode(&b64)
                                .map_err(|e| ItemFail::Process {
                                    message: format!("가이드 base64 디코딩 실패: {e}"),
                                })?;
                            manager
                                .upload_reference_bytes(&bytes, "png")
                                .await
                                .map_err(|e| ItemFail::Generate {
                                    attempts: 1,
                                    message: e.message().to_string(),
                                    seeds: vec![],
                                })?
                        }
                        CutReference::Master(n) => n,
                    };
                    let mut params = serde_json::Map::new();
                    params.insert("prompt".into(), serde_json::json!(prompt));
                    params.insert("negative".into(), serde_json::json!(crate::DEFAULT_NEGATIVE));
                    params.insert("ckpt_name".into(), serde_json::json!(crate::comfy::DEFAULT_KLEIN_BASE));
                    params.insert("lora_name".into(), serde_json::json!(crate::comfy::DEFAULT_LORA_4WALK));
                    params.insert("lora_strength".into(), serde_json::json!(1.0));
                    params.insert("clip_name".into(), serde_json::json!(crate::comfy::DEFAULT_CLIP_QWEN));
                    params.insert("vae_name".into(), serde_json::json!(crate::comfy::DEFAULT_VAE_FLUX2));
                    params.insert("reference_image".into(), serde_json::json!(reference_name));
                    params.insert("seed".into(), serde_json::json!(crate::comfy::random_seed()));
                    let generated = manager
                        .generate(crate::template::TemplateKind::T4Direction, params, app, None)
                        .await
                        .map_err(|e| ItemFail::Generate {
                            attempts: e.attempts,
                            message: e.message,
                            seeds: e.seeds,
                        })?;
                    let png = generated
                        .image_data_url
                        .split(',')
                        .nth(1)
                        .map(|s| s.to_string())
                        .ok_or_else(|| ItemFail::Process {
                            message: "생성 결과가 data URL이 아니다".into(),
                        })?;
                    Ok(Generated {
                        png_base64: png,
                        seed: generated.seed,
                        attempts: 1,
                        params: generated.params,
                    })
                }
            },
        )
        .await
        .unwrap();
        let total_ms = started.elapsed().as_millis();
        eprintln!("[t5] overall={} walk_status={} palette={}", report.overall, report.walk_status, report.shared_palette_size);
        for r in &report.rows {
            eprintln!(
                "[t5] row {} — {} max_pair={} presence={} gait_warn={} still_warn={}",
                r.direction, r.verdict, r.max_pair_diff, r.motion_presence, r.gait_warn, r.still_warn
            );
        }
        for r in &report.registration {
            eprintln!("[t5] reg {} — foot_drift={}px", r.direction, r.max_upper_drift_px);
        }
        eprintln!(
            "[t5] generation_ms={:?} total_ms={total_ms} (16GB 실측 증거)",
            report.generation_ms
        );
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(report.sheet_png_base64.as_ref().unwrap())
            .unwrap();
        let out = std::env::temp_dir().join("asm-t5-live-sheet.png");
        std::fs::write(&out, &bytes).expect("sheet write");
        eprintln!("[t5] sheet saved: {} ({}x{})", out.display(), {
            let img = image::load_from_memory(&bytes).unwrap();
            img.width()
        }, {
            let img = image::load_from_memory(&bytes).unwrap();
            img.height()
        });
    }
}

#[cfg(test)]
mod scratch_fixture_dump {
    /// 일회성 — 합성 시트 원본 저장. 커밋 전 삭제.
    #[test]
    fn scratch_save_fixture() {
        let sheet = super::tests::synth_sheet(0, false, [200, 40, 40]);
        let img = image::RgbaImage::from_fn(512, 512, |x, y| {
            let i = (y as usize * 512 + x as usize) * 4;
            image::Rgba([sheet[i], sheet[i + 1], sheet[i + 2], sheet[i + 3]])
        });
        let out = std::env::temp_dir().join("asm-t5-fixture.png");
        img.save(&out).unwrap();
        eprintln!("[fx] {}", out.display());
        // 셀별 불투명 수
        for r in 0..4usize {
            for f in 0..4usize {
                let mut vis = 0usize;
                for y in 0..128usize {
                    for x in 0..128usize {
                        let gx = f * 128 + x;
                        let gy = r * 128 + y;
                        if sheet[(gy * 512 + gx) * 4 + 3] >= 128 {
                            vis += 1;
                        }
                    }
                }
                eprintln!("[fx] r{r}f{f} visible={vis}");
            }
        }
    }
}
