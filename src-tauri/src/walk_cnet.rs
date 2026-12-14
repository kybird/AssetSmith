//! 걷기 프레임 고해상도 — 기존 4walk 시트 뼈대 추출 후 ControlNet 프레임별 재생성.
//! (마일스톤 '원본 크게 — 고해상도 생성과 결정론 축소', 카드 2026-12-12.)
//!
//! 4walk LoRA(512²·캐릭터 32px 스펙 잠금)를 걷기 원본에서 은퇴시키고, 기존
//! 시트 프레임에서 뼈대를 추출해 기본 한 장 급(1024²) 해상도의 프레임을 만든다:
//!
//! ```text
//! 기존 4walk 시트(512² 원본) → 4×4 분할(t5 ③과 같은 격자 분할)
//!   → 셀별 크로마 매트 + 흰 배경 합성   ← 뼈대 추출의 전제 (스파이크 실측 ①)
//!   → DWPreprocessor(bbox None·dw-ll onnx) 프레임별 스켈레톤 (512²)
//!   → 1024² NEAREST 확대 (카드 ③)
//!   → ControlNetApplyAdvanced(strength 1.0·vae 연결) + 기본 승인본 img2img 참조
//!     프레임별 1024² 생성 (rigpose 실증 §9 + t4_direction_sdxl 참조 체인)
//!   → 16프레임(4방향×4) 시트를 셀 1024로 조립 (unity_meta — 4096²)
//! ```
//!
//! 실측 근거 (2026-12-13 스파이크 — ComfyUI 8188, 소스
//! docs/reference/walk-hd-trial/source-sheet-v1-301.png, 4walk 런 산출물):
//!
//! - **크로마 그린 배경이 dw-ll 검출을 막는다.** 그린 원본 128² 셀: front 행
//!   4프레임 중 3프레임 0%(전흑), left 행은 다리뼈만 부분. 같은 셀을 크로마
//!   매트 뒤 **흰 배경**으로 합성하면 front f0 상체 7.2%·left f0 전신 12.4%
//!   관절이 검출됐다. 서버측 resolution 1024·NEAREST 사전확대·행 크롭·투명
//!   알파(검정 합성)는 전부 검출 회복에 실패 — 배경색이 원인이지 해상도가
//!   아니었다. 그래서 매트+흰 합성이 이 파이프라인의 첫 단계다.
//! - **검출은 프레임마다 편차가 있다.** 흰 매트 기준 left 행 f0 전신(full)·
//!   f1 다리뼈만·f3 부분 — 부분 검출도 포즈 조건으로 진행하고
//!   [FrameSkeleton]에 잉크 비율(‰)을 기록한다(조용한 누락 금지). 잉크 0인
//!   프레임은 검출 실패로 기록하고 생성에서 제외한다 — 빈 뼈대를 조용히
//!   txt2img로 대체하는 것(조용한 폴백)은 하지 않는다.
//! - **그래프 배선 실측.** [build_generation_workflow]의 KSampler model 입력은
//!   체크포인트 직결이다 — DiffControlNetLoader의 출력은 CONTROL_NET뿐이라
//!   model에 연결하면 `return_type_mismatch model, received_type(CONTROL_NET)
//!   mismatch input_type(MODEL)`로 400 거부된다(스파이크 1차 실측).
//! - denoise 0.85는 참조 생존 값(t4_direction_sdxl 템플릿 — 1.0 img2img는
//!   참조 내용을 삼킨다), strength 1.0은 rigpose 실증 §9의 6/6 일관성 조건.
//!   스파이크 1프레임 실측: 기사 신원(참조) 유지 + 소스 셀의 자세(스켈레톤)
//!   이식, 웜 10.1s/장·콜드 183s(§9의 10~13s/장과 일치).
//! - **좌우 측면 한계 학습 (카드 부가 검증).** 포즈 뼈대만으로는 정면 참조가
//!   정면으로 당긴다(left f0 스켈레톤 전신인데 생성이 정면 위주 — 스파이크
//!   gen-44002). 포즈 + t4 강화 측면 문구 병용 시 정면 고착은 탈출했으나
//!   left가 back으로 샌 실측이 있다(gen-44003 — 자세·보행 이식은 뚜렷하다).
//!   프롬프트만으로 측면이 안 나오던 t4 한계(2026-12-12 실측)는 포즈 조건이
//!   **부분 해결** — 방향 정밀 조준은 후속 카드 몫. 이 모듈은 방향 문구를
//!   [walking_direction_suffix]로 분리해 뒤 카드가 어휘만 갈아 끼울 수 있게
//!   둔다. 반복 실험 금지(t4 2차 실측 선례).
//!
//! 계약:
//! - t5 4walk 생성 경로는 건드리지 않는다(폴백·비교 대상 존치). 이 모듈은
//!   소스 시트를 **입력으로만** 받는다 — 제공 경로가 없으면 호출 계층
//!   (lib.rs walk_generate_hd_sheet)이 t5를 한 번 구동해 512² 원본을 얻고,
//!   출처를 리포트 `skeleton_source`에 명시 기록한다.
//! - 리그 편집기(미구현)에 의존하지 않는다 — 뼈대 출처는 기존 시트 프레임.
//! - '포즈 조건 재그림' 카드(스튜디오 안 재그림)와 별개다 — 이 모듈은 걷기
//!   시트 생성 파이프라인 교체다.
//! - HD(1024) 트랙은 t4와 같은 원본 보존 계약: 매트·프루닝·팔레트 양자화는
//!   내보내기 축소 단계(카드 '내보내기 축소 규격') 몫 — 이 단계에서 하지
//!   않는다(shared_palette_size는 항상 0).
//! - QA 어휘는 t5를 재사용한다(gait 15% 경보·presence 1%·3종 판정) — 걷기
//!   판정이 경로마다 다른 어휘를 쓰면 비교 불가다. 1024² 프레임의 등록 정렬은
//!   스켈레톤 격자(같은 시트 같은 셀 위치)와 ControlNet 편차(§9: 시드 간
//!   편차 0)가 갖고 온다 — register_row_frames 재정렬은 하지 않는다.

use base64::Engine;
use serde::Serialize;
use serde_json::{json, Value};

pub use crate::batch::Generated;
pub use crate::t4::DIRECTIONS_ALL;
use crate::t4::Direction;

/// xinsir 포즈 ControlNet — diffusers 포맷, `DiffControlNetLoader`로 로드한다
/// (rigpose 실증 §9: 2,502,139,104B · sha256 b8524e55… · apache-2.0 승인 완료).
pub const CONTROLNET_XINSIR: &str = "xinsir-openpose-sdxl-1.0.safetensors";
/// 방향 본대 체크포인트 — t4 HD 트랙과 같은 hassaku(rigpose §9가 같은 모델에서
/// DiffControlNetLoader 6/6 일관성 실측).
pub const WALK_CNET_CHECKPOINT: &str = crate::comfy::DEFAULT_CHECKPOINT_ILLUSTRIOUS;
/// DWPreprocessor의 뼈대 렌더 해상도 — 512(스파이크 실측: res 512와 1024의
/// 검출 차이 없음. 512² 뼈대를 Rust NEAREST로 1024²에 올려 쓴다 — 카드 ③).
pub const SKELETON_RESOLUTION: i64 = 512;
/// 스켈레톤 잉크 비율(전체 픽셀 중 비검정)이 이 밑이면 검출 실패로 본다.
/// DW 뼈대 렌더는 검정 배경 위 형광 관절선이므로 0‰ = 전흑 = 검출 0이다
/// (스파이크 실측: 실패 프레임은 정확히 0‰, 최소 부분 검출은 3‰ 이상).
pub const SKELETON_EMPTY_PERMILLE: i64 = 0;
/// 샘플링 — rigpose 실증 §2·§9 조건(steps 28·cfg 6.0·dpmpp_2m/karras).
pub const WALK_CNET_STEPS: i64 = 28;
pub const WALK_CNET_CFG: f64 = 6.0;
pub const WALK_CNET_SAMPLER: &str = "dpmpp_2m";
pub const WALK_CNET_SCHEDULER: &str = "karras";
/// 참조 생존 denoise — t4_direction_sdxl 템플릿 값(1.0 img2img는 참조를 삼킨다).
pub const WALK_CNET_DENOISE: f64 = 0.85;
/// 포즈 조건 강도 — rigpose 실증 §9(6/6 일관성) 조건.
pub const WALK_CNET_STRENGTH: f64 = 1.0;
/// 유령 스프라이트 금지 조항 — t4::SPRITE_FORBID_CLAUSE 재사용(결함 1 두 겹
/// 프롬프트층). 긍정 프롬프트 접미사로 들어간다.
pub use crate::t4::SPRITE_FORBID_CLAUSE as WALK_SPRITE_FORBID;

/// 걷기 프레임 방향 문구 — t4 방향 어휘의 걷기 변주. **후속 카드가 어휘만
/// 갈아 끼우는 지점**으로 분리해 뒀다(좌우 측면 한계 학습 — 모듈 머리말).
pub fn walking_direction_suffix(direction: Direction) -> &'static str {
    match direction {
        Direction::Front => "walking toward the viewer, front view",
        Direction::Left => {
            "walking left, full side profile view, facing left, character seen from its left side, from side"
        }
        Direction::Right => {
            "walking right, full side profile view, facing right, character seen from its right side, from side"
        }
        Direction::Back => "walking away from the viewer, back view, from behind",
    }
}

// ── 순수 단계 (단위 시험 대상 — ComfyUI 없이 검증) ──────────────────────────

/// 시트를 rows×cols 격자로 분할한다 — t5 ③과 같은 행 우선 분할(loud 계약:
/// 셀이 0px로 떨어지면 거절). 걷기 소스는 512² 4×4가 정격이다.
pub fn split_sheet_cells(
    rgba: &[u8],
    sheet_w: usize,
    sheet_h: usize,
    rows: usize,
    cols: usize,
) -> Result<Vec<(usize, usize, Vec<u8>)>, String> {
    if rows == 0 || cols == 0 {
        return Err(format!("분할 격자 {rows}×{cols}는 0을 가질 수 없다 (loud)"));
    }
    let cell_w = sheet_w / cols;
    let cell_h = sheet_h / rows;
    if cell_w == 0 || cell_h == 0 {
        return Err(format!(
            "시트 {sheet_w}x{sheet_h}에서 {rows}x{cols} 분할 불가 — 셀이 0px다 (loud)"
        ));
    }
    let mut cells = Vec::with_capacity(rows * cols);
    for r in 0..rows {
        for c in 0..cols {
            let x0 = c * cell_w;
            let y0 = r * cell_h;
            let mut cell = vec![0u8; cell_w * cell_h * 4];
            for y in 0..cell_h {
                for x in 0..cell_w {
                    let si = ((y0 + y) * sheet_w + x0 + x) * 4;
                    let di = (y * cell_w + x) * 4;
                    cell[di..di + 4].copy_from_slice(&rgba[si..si + 4]);
                }
            }
            cells.push((cell_w, cell_h, cell));
        }
    }
    Ok(cells)
}

/// 크로마 매트 뒤 **흰 배경에 합성**한다 — 뼈대 추출 전제 단계(모듈 머리말
/// 스파이크 실측: 그린 배경은 dw-ll 검출을 막고, 흰 배경은 회복시킨다).
/// 매트 기계는 t5가 쓰는 것과 같은 matte::remove_background_report다.
pub fn matte_to_white(
    rgba: &[u8],
    w: u32,
    h: u32,
) -> Result<(usize, usize, Vec<u8>), String> {
    let img = image::RgbaImage::from_fn(w, h, |x, y| {
        let i = (y as usize * w as usize + x as usize) * 4;
        image::Rgba([rgba[i], rgba[i + 1], rgba[i + 2], rgba[i + 3]])
    });
    let mut png = Vec::new();
    image::DynamicImage::ImageRgba8(img)
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .map_err(|e| format!("셀 PNG 인코딩 실패: {e}"))?;
    let matte = crate::matte::remove_background_report(&png)?;
    let alpha_png = base64::engine::general_purpose::STANDARD
        .decode(matte.png_base64.as_bytes())
        .map_err(|e| format!("매트 PNG 디코딩 실패: {e}"))?;
    let matted = image::load_from_memory(&alpha_png)
        .map_err(|e| format!("매트 PNG 재디코딩 실패: {e}"))?
        .to_rgba8();
    let (mw, mh) = (matted.width() as usize, matted.height() as usize);
    let mut out = vec![255u8; mw * mh * 4]; // 흰 캔버스
    for (i, px) in matted.pixels().enumerate() {
        let a = px[3] as u32;
        if a == 0 {
            continue;
        }
        let di = i * 4;
        for c in 0..3 {
            // 알파 블렌딩 — 반투명 경계선도 배경색 오염 없이 흰 위에 안착.
            out[di + c] = ((px[c] as u32 * a + out[di + c] as u32 * (255 - a)) / 255) as u8;
        }
    }
    Ok((mw, mh, out))
}

/// NEAREST 확대 — 뼈대 그림을 1024²로 올린다(카드 ③). 선 굵기 계단은 xinsir가
/// 스케일 강건(rigpose §9: scale_stick_for_xinsr_cn disable에서 6/6)이므로
/// 보간 없는 정수 복제가 정격이다.
pub fn upscale_nearest(
    rgba: &[u8],
    w: u32,
    h: u32,
    target: u32,
) -> Result<(usize, usize, Vec<u8>), String> {
    if w == 0 || h == 0 {
        return Err("뼈대 이미지 크기가 0이다 (loud)".into());
    }
    let img = image::RgbaImage::from_fn(w, h, |x, y| {
        let i = (y as usize * w as usize + x as usize) * 4;
        image::Rgba([rgba[i], rgba[i + 1], rgba[i + 2], rgba[i + 3]])
    });
    let upscaled = image::imageops::resize(&img, target, target, image::imageops::FilterType::Nearest);
    Ok((target as usize, target as usize, upscaled.into_raw()))
}

/// 스켈레톤 잉크 비율(‰) — 전체 픽셀 중 비검정(r+g+b > 30) 비율. DW 뼈대는
/// 검정 배경 위 형광선이므로 이 값이 검출량의 실측이다(AC#1).
pub fn ink_share_permille(rgba: &[u8]) -> i64 {
    if rgba.is_empty() {
        return 0;
    }
    let inked = rgba
        .chunks_exact(4)
        .filter(|p| (p[0] as i32 + p[1] as i32 + p[2] as i32) > 30)
        .count();
    (inked * 1000 / (rgba.len() / 4)) as i64
}

/// HD 프레임의 움직임 마스크 — 네 코너 평균색(배경)과의 색 거리로 주제를 가른다.
/// HD 트랙은 배경이 불투명하므로 t5의 알파 마스크([t5::visible_mask] 상당)가
/// 모든 픽셀에서 참이 된다 — 라이브 실측(2026-12-13, 16프레임 시트)에서 행
/// 전부 presence 0·max_pair 0이 나온 것이 이 맹점의 확인이다. 프레임이
/// 아무리 달라도 알파는 전부 255다. 색 거리 문턱은 보수적으로 48(0~441 스케일)
/// — 생성 배경(연한 세이지·비네트)과 주제(은백 갑옷)의 거리 실측에 근거.
pub fn hd_motion_mask(rgba: &[u8], w: usize, h: usize) -> Vec<bool> {
    let corner_mean = |x0: usize, y0: usize| -> [f64; 3] {
        let (bw, bh) = (w.min(8), h.min(8));
        let mut sum = [0f64; 3];
        let mut n = 0f64;
        for y in y0..y0 + bh {
            for x in x0..x0 + bw {
                let i = (y * w + x) * 4;
                sum[0] += rgba[i] as f64;
                sum[1] += rgba[i + 1] as f64;
                sum[2] += rgba[i + 2] as f64;
                n += 1.0;
            }
        }
        [sum[0] / n, sum[1] / n, sum[2] / n]
    };
    let corners = [
        corner_mean(0, 0),
        corner_mean(w.saturating_sub(8), 0),
        corner_mean(0, h.saturating_sub(8)),
        corner_mean(w.saturating_sub(8), h.saturating_sub(8)),
    ];
    let bg = [
        corners.iter().map(|c| c[0]).sum::<f64>() / 4.0,
        corners.iter().map(|c| c[1]).sum::<f64>() / 4.0,
        corners.iter().map(|c| c[2]).sum::<f64>() / 4.0,
    ];
    rgba.chunks_exact(4)
        .map(|p| {
            let d0 = p[0] as f64 - bg[0];
            let d1 = p[1] as f64 - bg[1];
            let d2 = p[2] as f64 - bg[2];
            (d0 * d0 + d1 * d1 + d2 * d2).sqrt() > 48.0
        })
        .collect()
}

/// 상체(상위 65%) 무게중심 x — HD 마스크판 ([t5::upper_body_centroid_x] 상당).
fn hd_upper_body_centroid_x(rgba: &[u8], w: usize, h: usize) -> Option<f64> {
    let mask = hd_motion_mask(rgba, w, h);
    let end = h * 65 / 100;
    let mut sum = 0f64;
    let mut count = 0f64;
    for y in 0..end.min(h) {
        for x in 0..w {
            if mask[y * w + x] {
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

/// 행의 걷기 판정 — HD판. t5 어휘(3종 판정·gait 15% 경보·presence 1%)와 같은
/// 판정식에 마스크 소스만 바꾼다: HD 프레임은 배경이 불투명해 알파 마스크로는
/// 움직임이 보이지 않기 때문이다(라이브 실측 — 모듈 머리말).
pub fn judge_row_hd(direction: Direction, frames: &[(usize, usize, Vec<u8>)]) -> crate::t5::RowVerdict {
    let masks: Vec<Vec<bool>> = frames
        .iter()
        .map(|(w, h, rgba)| hd_motion_mask(rgba, *w, *h))
        .collect();
    let mut max_pair = 0i64;
    for pair in masks.windows(2) {
        let d = crate::t5::pair_diff_ratio(&pair[0], &pair[1]);
        if d > max_pair {
            max_pair = d;
        }
    }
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
    let still_warn = presence < crate::t5::MOTION_PRESENCE_MIN;
    let gait_warn = !still_warn && max_pair < crate::t5::GAIT_DIFF_WARN;
    let verdict = if still_warn {
        crate::t5::Verdict::Experimental
    } else if gait_warn {
        crate::t5::Verdict::BestEffort
    } else {
        crate::t5::Verdict::Pass
    };
    crate::t5::RowVerdict {
        direction: direction.as_str().to_string(),
        verdict: verdict.as_str().to_string(),
        max_pair_diff: max_pair,
        motion_presence: presence,
        gait_warn,
        still_warn,
    }
}

/// 등록 후 상체 잔여 드리프트 — HD판([t5::measure_registration] 상당).
/// 스켈레톤 격자(같은 시트 같은 셀 위치)가 정렬을 갖고 오므로 재정렬 없이 측정만 한다.
pub fn measure_registration_hd(
    direction: Direction,
    frames: &[(usize, usize, Vec<u8>)],
) -> crate::t5::RowRegistration {
    let mut centroid_x: Vec<f64> = frames
        .iter()
        .filter_map(|(w, h, rgba)| hd_upper_body_centroid_x(rgba, *w, *h))
        .collect();
    centroid_x.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let max_drift = if centroid_x.len() < 2 {
        0
    } else {
        let spread = (centroid_x.last().unwrap() - centroid_x.first().unwrap()).abs();
        spread.round() as i64
    };
    crate::t5::RowRegistration {
        direction: direction.as_str().to_string(),
        max_upper_drift_px: max_drift,
        min_overlap_score: 100,
    }
}

/// 뼈대 추출 그래프 — LoadImage → DWPreprocessor → SaveImage.
/// 계약(rigpose 실증 §7·object_info 실측 2026-12-13): bbox_detector는 반드시
/// 문자열 "None"(사람 검출기는 스타일화 캐릭터를 못 알아본다 — 기본값
/// yolox_l.onnx가 아닌 "None"을 명시), pose_estimator는 dw-ll_ucoco_384.onnx
/// (기본값 torchscript 아님), scale_stick_for_xinsr_cn은 "disable"(§9 실측
/// 조건), detect_face는 disable(§7 준비본 조건).
pub fn build_extraction_workflow(skeleton_source_name: &str) -> Value {
    json!({
        "1": { "class_type": "LoadImage", "inputs": { "image": skeleton_source_name } },
        "2": { "class_type": "DWPreprocessor", "inputs": {
            "image": ["1", 0],
            "detect_hand": "enable",
            "detect_body": "enable",
            "detect_face": "disable",
            "resolution": SKELETON_RESOLUTION,
            "bbox_detector": "None",
            "pose_estimator": "dw-ll_ucoco_384.onnx",
            "scale_stick_for_xinsr_cn": "disable" } },
        "3": { "class_type": "SaveImage", "inputs": {
            "filename_prefix": "assetsmith/walk-hd-skeleton", "images": ["2", 0] } }
    })
}

/// 걷기 프레임 생성 그래프 — 기본 승인본 img2img 참조 체인(t4_direction_sdxl
/// 패턴: LoadImage → ImageScale 1024² → VAEEncode → KSampler latent) + 포즈
/// ControlNet(rigpose §9 패턴: DiffControlNetLoader xinsir + ControlNetApply
/// Advanced strength 1.0·vae 연결). 배선 실측: KSampler model은 체크포인트
/// 직결(DiffControlNetLoader 출력은 CONTROL_NET — 모듈 머리말).
pub fn build_generation_workflow(
    skeleton_name: &str,
    reference_name: &str,
    prompt: &str,
    negative: &str,
    seed: u64,
) -> Value {
    json!({
        "1": { "class_type": "CheckpointLoaderSimple", "inputs": { "ckpt_name": WALK_CNET_CHECKPOINT } },
        "2": { "class_type": "DiffControlNetLoader", "inputs": {
            "model": ["1", 0], "control_net_name": CONTROLNET_XINSIR } },
        "3": { "class_type": "CLIPTextEncode", "inputs": { "text": prompt, "clip": ["1", 1] } },
        "4": { "class_type": "CLIPTextEncode", "inputs": { "text": negative, "clip": ["1", 1] } },
        "5": { "class_type": "LoadImage", "inputs": { "image": skeleton_name } },
        "6": { "class_type": "ControlNetApplyAdvanced", "inputs": {
            "positive": ["3", 0], "negative": ["4", 0], "control_net": ["2", 0],
            "image": ["5", 0], "strength": WALK_CNET_STRENGTH,
            "start_percent": 0.0, "end_percent": 1.0, "vae": ["1", 2] } },
        "7": { "class_type": "LoadImage", "inputs": { "image": reference_name } },
        "8": { "class_type": "ImageScale", "inputs": {
            "upscale_method": "bilinear", "width": 1024, "height": 1024,
            "crop": "disabled", "image": ["7", 0] } },
        "9": { "class_type": "VAEEncode", "inputs": { "pixels": ["8", 0], "vae": ["1", 2] } },
        "10": { "class_type": "KSampler", "inputs": {
            "seed": seed, "steps": WALK_CNET_STEPS, "cfg": WALK_CNET_CFG,
            "sampler_name": WALK_CNET_SAMPLER, "scheduler": WALK_CNET_SCHEDULER,
            "denoise": WALK_CNET_DENOISE, "model": ["1", 0],
            "positive": ["6", 0], "negative": ["6", 1], "latent_image": ["9", 0] } },
        "11": { "class_type": "VAEDecode", "inputs": { "samples": ["10", 0], "vae": ["1", 2] } },
        "12": { "class_type": "SaveImage", "inputs": {
            "filename_prefix": "assetsmith/walk-hd-frame", "images": ["11", 0] } }
    })
}

// ── 리포트 형태 ─────────────────────────────────────────────────────────────

/// 프레임 하나의 뼈대 실측 — AC#1(관절 검출 실측)의 기록 단위.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct FrameSkeleton {
    pub direction: String,
    pub index: usize,
    /// 스켈레톤 잉크 비율(‰) — [ink_share_permille] 실측. 0은 검출 실패다.
    pub ink_permille: i64,
    /// "ok" | "empty" (잉크 [SKELETON_EMPTY_PERMILLE] 이하)
    pub status: String,
}

/// 프레임 하나의 생성 결과 — 항목별 상태는 t4::T4CutResult와 같은 정신
/// (조용한 누락 금지 — 실패도 이유가 남는다).
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct WalkHdFrame {
    pub direction: String,
    pub index: usize,
    pub status: String, // "success" | "failed"
    pub ink_permille: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub seed: Option<u64>,
    pub attempts: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct WalkHdReport {
    /// 행별 걷기 QA — t5 어휘 재사용(gait 15% 경보·3종 판정).
    pub rows: Vec<crate::t5::RowVerdict>,
    /// 행별 등록 — t5 어휘(상체 무게중심 드리프트).
    pub registration: Vec<crate::t5::RowRegistration>,
    /// 16프레임 전부의 상태 — 성공·실패가 모두 남는다.
    pub frames: Vec<WalkHdFrame>,
    /// 뼈대 소스 출처 — "provided:<경로>" | "t5-4walk-generated" (조용한
    /// 폴백 금지: 소스가 어디서 왔는지 리포트가 증거로 남긴다).
    pub skeleton_source: String,
    /// HD 트랙은 양자화하지 않는다 — 항상 0(내보내기 축소 단계 몫).
    pub shared_palette_size: usize,
    pub frames_success: usize,
    /// 성공 프레임의 실제 생성 시드 — 프레임 순서 그대로.
    /// ('시트 후보 시드 노출' 카드 — 시트 후보 배지의 근거. 실패 프레임은 제외.)
    pub seeds: Vec<u64>,
    pub cell_size: usize,
    /// 프레임 생성 구간(추출 제외) 소요 — §9 실측(10~13s/장) 대조용.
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

/// 걷기 HD 파이프라인 — 소스 시트 분할부터 16프레임 시트 조립까지.
/// `extract_skeleton`은 흰 배경 합성된 셀 PNG 바이트를 받아 DW 스켈레톤 PNG
/// 바이트를 돌려주고(실경로: 업로드 → [build_extraction_workflow] → 대기),
/// `generate_frame`은 (프롬프트, 네거티브, 1024² 뼈대 PNG 바이트, 시드)를 받아
/// 프레임을 생성한다(실경로: [build_generation_workflow]). 둘 다 주입 —
/// ComfyUI 없이 테스트한다(t4·t5와 같은 계약).
#[allow(clippy::too_many_arguments)]
pub async fn run_walk_hd<P, E, EF, G, GF>(
    source_sheet_png: &[u8],
    source_provenance: &str,
    character_prompt: &str,
    negative: &str,
    directions: &[Direction],
    frames_per_row: usize,
    cell_size: usize,
    asset_id: &str,
    game_input: &str,
    detail_bias: bool,
    mut on_progress: P,
    mut extract_skeleton: E,
    mut generate_frame: G,
) -> Result<WalkHdReport, String>
where
    P: FnMut(&str, &str, &str),
    E: FnMut(Vec<u8>) -> EF,
    EF: std::future::Future<Output = Result<Vec<u8>, crate::batch::ItemFail>>,
    G: FnMut(String, String, Vec<u8>, u64) -> GF,
    GF: std::future::Future<Output = Result<Generated, crate::batch::ItemFail>>,
{
    if directions.is_empty() {
        return Err("빈 방향 목록 — 최소 1행이 필요하다 (loud reject)".into());
    }
    if cell_size == 0 {
        return Err(format!("cell_size {cell_size}는 0일 수 없다 (loud reject)"));
    }
    if frames_per_row == 0 {
        return Err(format!("frames_per_row {frames_per_row}는 0일 수 없다 (loud reject)"));
    }
    let sheet = image::load_from_memory(source_sheet_png)
        .map_err(|e| format!("소스 시트를 못 읽는다: {e}"))?
        .to_rgba8();
    let (sw, sh) = (sheet.width() as usize, sheet.height() as usize);
    let cells = split_sheet_cells(&sheet, sw, sh, directions.len(), frames_per_row)?;

    // ① 셀별 매트+흰 합성 → 뼈대 추출 → 1024² NEAREST 확대.
    let mut skeletons: Vec<Option<(usize, usize, Vec<u8>)>> = Vec::with_capacity(cells.len());
    let mut skeleton_records: Vec<FrameSkeleton> = Vec::with_capacity(cells.len());
    for (idx, (w, h, rgba)) in cells.iter().enumerate() {
        let direction = directions[idx / frames_per_row];
        on_progress("skeleton", &format!("{}#{idx}", direction.as_str()), "matting");
        let white = match matte_to_white(rgba, *w as u32, *h as u32) {
            Ok(v) => v,
            Err(e) => {
                // 매트 실패 셀 — 검출 불가로 기록하고 건너뛴다(조용한 누락 금지:
                // [FrameSkeleton] status로 남는다).
                eprintln!("[walk-hd] cell {idx} 매트 실패: {e}");
                skeleton_records.push(FrameSkeleton {
                    direction: direction.as_str().to_string(),
                    index: idx % frames_per_row,
                    ink_permille: 0,
                    status: "empty".into(),
                });
                skeletons.push(None);
                continue;
            }
        };
        on_progress("skeleton", &format!("{}#{idx}", direction.as_str()), "extracting");
        let cell_png = encode_png(white.0 as u32, white.1 as u32, &white.2)?;
        let skeleton_png = match extract_skeleton(cell_png).await {
            Ok(bytes) => bytes,
            Err(fail) => {
                eprintln!("[walk-hd] cell {idx} 추출 실패: {}", fail_message(&fail));
                skeleton_records.push(FrameSkeleton {
                    direction: direction.as_str().to_string(),
                    index: idx % frames_per_row,
                    ink_permille: 0,
                    status: "empty".into(),
                });
                skeletons.push(None);
                continue;
            }
        };
        let skel = image::load_from_memory(&skeleton_png)
            .map_err(|e| format!("스켈레톤 PNG 재디코딩 실패: {e}"))?
            .to_rgba8();
        let ink = ink_share_permille(&skel);
        let record = FrameSkeleton {
            direction: direction.as_str().to_string(),
            index: idx % frames_per_row,
            ink_permille: ink,
            status: if ink <= SKELETON_EMPTY_PERMILLE { "empty" } else { "ok" }.into(),
        };
        if record.status == "ok" {
            on_progress("skeleton", &format!("{}#{idx}", direction.as_str()), "upscaling");
            let upscaled = upscale_nearest(&skel, skel.width(), skel.height(), cell_size as u32)?;
            skeletons.push(Some(upscaled));
        } else {
            skeletons.push(None);
        }
        skeleton_records.push(record);
    }
    let skeleton_ok = skeletons.iter().filter(|s| s.is_some()).count();
    if skeleton_ok == 0 {
        return Err(format!(
            "뼈대 검출이 전 프레임에서 실패했다 (0/{total}) — 크로마 매트+흰 배경 합성이 소스 시트에 동작하지 않았다 (loud)",
            total = skeletons.len()
        ));
    }

    // ② 프레임별 생성 — 참조는 프레임마다 같은 기본 승인본 하나(카드 ③).
    let started = std::time::Instant::now();
    let base_seed = crate::comfy::random_seed();
    let mut frames: Vec<WalkHdFrame> = Vec::with_capacity(skeletons.len());
    let mut surviving: Vec<(usize, usize, Vec<u8>)> = Vec::new(); // 행 우선 생존 프레임
    for (idx, skeleton) in skeletons.iter().enumerate() {
        let direction = directions[idx / frames_per_row];
        let frame_no = idx % frames_per_row;
        let Some((sw_cell, sh_cell, skel_rgba)) = skeleton else {
            // 뼈대 없는 프레임 — 빈 칸 대신 기록으로 남긴다.
            let rec = &skeleton_records[idx];
            frames.push(WalkHdFrame {
                direction: direction.as_str().to_string(),
                index: frame_no,
                status: "failed".into(),
                ink_permille: rec.ink_permille,
                seed: None,
                attempts: 0,
                reason: Some(format!("뼈대 검출 실패 (잉크 {}‰)", rec.ink_permille)),
            });
            continue;
        };
        on_progress("generate", &format!("{}#{}", direction.as_str(), frame_no), "generating");
        let prompt = format!(
            "{} — {}, single character walking, centered, full body, head to toe, feet on ground, whole body visible, simple flat pure green background. {}",
            character_prompt,
            walking_direction_suffix(direction),
            WALK_SPRITE_FORBID,
        );
        let frame_negative = format!(
            "{negative}, frame, border, text, watermark, multiple characters, busy background, sprite icon, sprite sheet, inset thumbnail, miniature, split panel"
        );
        let seed = base_seed.wrapping_add(idx as u64);
        let skeleton_png = encode_png(*sw_cell as u32, *sh_cell as u32, skel_rgba)?;
        match generate_frame(prompt, frame_negative, skeleton_png, seed).await {
            Ok(generated) => {
                let img = image::load_from_memory(
                    &base64::engine::general_purpose::STANDARD
                        .decode(generated.png_base64.as_bytes())
                        .map_err(|e| format!("프레임 PNG 디코딩 실패: {e}"))?,
                )
                .map_err(|e| format!("프레임 PNG 재디코딩 실패: {e}"))?
                .to_rgba8();
                surviving.push((img.width() as usize, img.height() as usize, img.into_raw()));
                frames.push(WalkHdFrame {
                    direction: direction.as_str().to_string(),
                    index: frame_no,
                    status: "success".into(),
                    ink_permille: skeleton_records[idx].ink_permille,
                    seed: Some(generated.seed),
                    attempts: generated.attempts,
                    reason: None,
                });
            }
            Err(fail) => {
                let (attempts, seed) = match &fail {
                    crate::batch::ItemFail::Generate { attempts, seeds, .. } => {
                        (*attempts, seeds.last().copied())
                    }
                    crate::batch::ItemFail::Process { .. } => (1, None),
                };
                frames.push(WalkHdFrame {
                    direction: direction.as_str().to_string(),
                    index: frame_no,
                    status: "failed".into(),
                    ink_permille: skeleton_records[idx].ink_permille,
                    seed,
                    attempts,
                    reason: Some(fail_message(&fail)),
                });
            }
        }
    }
    let generation_ms = Some(started.elapsed().as_millis());
    let frames_success = frames.iter().filter(|f| f.status == "success").count();
    if frames_success == 0 {
        let reasons: Vec<String> = frames
            .iter()
            .filter_map(|f| f.reason.clone())
            .collect();
        return Err(format!(
            "생성된 프레임이 0장이다 — 뼈대는 있었으나 ControlNet 생성이 전부 실패했다: {}",
            reasons.join(" / ")
        ));
    }

    // ③ QA — t5 어휘(행별 gait·presence + 등록). 생존 프레임만 측정한다.
    // 행별 생존 수는 frames 기록에서 센다 — surviving은 행 중간 실패 때 다음
    // 행 프레임이 앞으로 당겨지므로 total-슬라이드로 자르면 행이 섞인다.
    on_progress("qa", "—", "gait");
    let mut rows_qa = Vec::new();
    let mut registration = Vec::new();
    let mut cursor = 0usize;
    for (r, direction) in directions.iter().enumerate() {
        let count = frames[r * frames_per_row..(r + 1) * frames_per_row]
            .iter()
            .filter(|f| f.status == "success")
            .count();
        if count == 0 {
            continue;
        }
        let slice = &surviving[cursor..cursor + count];
        cursor += count;
        rows_qa.push(judge_row_hd(*direction, slice));
        registration.push(measure_registration_hd(*direction, slice));
    }

    // ④ 시트 조립 — 셀 1024, 상태 = 방향별 생존 프레임 인스턴스.
    on_progress("assemble", "—", "sheet");
    let sources: Vec<crate::unity_meta::SourceFrame> =
        surviving.iter().map(|(w, h, rgba)| (*w, *h, rgba.clone())).collect();
    let mut source_cursor = 0usize;
    let mut timelines = Vec::with_capacity(directions.len());
    for (r, direction) in directions.iter().enumerate() {
        let count = frames[r * frames_per_row..(r + 1) * frames_per_row]
            .iter()
            .filter(|f| f.status == "success")
            .count();
        if count == 0 {
            continue;
        }
        timelines.push(crate::unity_meta::StateTimeline {
            state: direction.as_str().to_string(),
            instances: (0..count)
                .map(|j| crate::unity_meta::CellKey::at(source_cursor + j, 0.0))
                .collect(),
        });
        source_cursor += count;
    }
    let generation_params = json!({
        "walk_hd": {
            "skeleton_source": source_provenance,
            "directions": directions.iter().map(|d| d.as_str()).collect::<Vec<_>>(),
            "frames_per_row": frames_per_row,
            "frames_success": frames_success,
            "skeleton_ink_permille": skeleton_records.iter().map(|s| s.ink_permille).collect::<Vec<_>>(),
            "generation_ms": generation_ms,
            "checkpoint": WALK_CNET_CHECKPOINT,
            "controlnet": CONTROLNET_XINSIR,
            "denoise": WALK_CNET_DENOISE,
            "strength": WALK_CNET_STRENGTH,
            "shared_palette_size": 0, // HD 트랙 — 양자화는 내보내기 단계 몫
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
    on_progress("done", "—", "—");
    // seeds 를 먼저 계산(빌림)한 뒤 frames 를 이동시킨다 — 순서 계약.
    let seeds: Vec<u64> = frames
        .iter()
        .filter(|f| f.status == "success")
        .filter_map(|f| f.seed)
        .collect();
    Ok(WalkHdReport {
        rows: rows_qa,
        registration,
        frames,
        skeleton_source: source_provenance.to_string(),
        shared_palette_size: 0,
        frames_success,
        seeds,
        cell_size,
        generation_ms,
        sheet_png_base64: Some(base64::engine::general_purpose::STANDARD.encode(&deliverable.sheet_png)),
        sheet_meta_yaml: Some(deliverable.sheet_meta_yaml.clone()),
        manifest_json: Some(deliverable.manifest_json.clone()),
        deliverable: Some(deliverable),
    })
}

fn encode_png(w: u32, h: u32, rgba: &[u8]) -> Result<Vec<u8>, String> {
    let img = image::RgbaImage::from_fn(w, h, |x, y| {
        let i = (y as usize * w as usize + x as usize) * 4;
        image::Rgba([rgba[i], rgba[i + 1], rgba[i + 2], rgba[i + 3]])
    });
    let mut buf = Vec::new();
    image::DynamicImage::ImageRgba8(img)
        .write_to(&mut std::io::Cursor::new(&mut buf), image::ImageFormat::Png)
        .map_err(|e| format!("PNG 인코딩 실패: {e}"))?;
    Ok(buf)
}

fn fail_message(fail: &crate::batch::ItemFail) -> String {
    match fail {
        crate::batch::ItemFail::Generate { attempts, message, seeds } => {
            format!("생성 실패({attempts}회 시도, 시드 {seeds:?}): {message}")
        }
        crate::batch::ItemFail::Process { message } => format!("처리 실패: {message}"),
    }
}

// ── 시험 ────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use crate::batch::ItemFail;

    fn test_directions() -> &'static [Direction] {
        &[
            Direction::Front,
            Direction::Left,
            Direction::Right,
            Direction::Back,
        ]
    }

    /// 합성 512² 4×4 소스 시트 — 초록 배경에 행별로 주제색이 다른 인형.
    /// walk 시트의 형태(검출 대상)와 크로마 배경(매트 대상)을 갖춘다.
    fn synth_sheet() -> Vec<u8> {
        let size = 512usize;
        let cell = 128usize;
        let mut img = vec![0u8; size * size * 4];
        for p in img.chunks_exact_mut(4) {
            p.copy_from_slice(&[0, 255, 0, 255]);
        }
        let subject: [[u8; 3]; 4] = [[200, 40, 40], [40, 90, 200], [220, 180, 40], [90, 40, 200]];
        for row in 0..4usize {
            for f in 0..4usize {
                let cx = f * cell + cell / 2;
                let cy = row * cell + cell / 2;
                let rgb = subject[row];
                // 몸통 24×48 — 128² 셀에서 관절 검출될 만한 크기.
                for dy in -32..16i64 {
                    for dx in -12..12i64 {
                        let x = (cx as i64 + dx) as usize;
                        let y = (cy as i64 + dy) as usize;
                        let i = (y * size + x) * 4;
                        img[i..i + 4].copy_from_slice(&[rgb[0], rgb[1], rgb[2], 255]);
                    }
                }
            }
        }
        img
    }

    fn sheet_png() -> Vec<u8> {
        encode_png(512, 512, &synth_sheet()).unwrap()
    }

    /// 가짜 뼈대 — 검정 배경에 형광 선(잉크 > 0). 잉크 0 실패 흉내는 러너
    /// 실험이 전용 픽스처(empty_skeleton_png)로 만든다.
    fn fake_skeleton_png() -> Vec<u8> {
        let mut img = vec![0u8; 128 * 128 * 4];
        for x in 40..88usize {
            let i = (64 * 128 + x) * 4;
            img[i] = 0;
            img[i + 1] = 255;
            img[i + 2] = 200;
            img[i + 3] = 255;
        }
        encode_png(128, 128, &img).unwrap()
    }

    fn empty_skeleton_png() -> Vec<u8> {
        let img = vec![0u8; 128 * 128 * 4];
        encode_png(128, 128, &img).unwrap()
    }

    fn ok_frame(seed: u64) -> Generated {
        // 1024² 초록 배경 프레임 — HD 트랙 원본(매트 없음)과 같은 형태.
        let mut img = vec![0u8; 1024 * 1024 * 4];
        for p in img.chunks_exact_mut(4) {
            p.copy_from_slice(&[140, 200, 140, 255]);
        }
        for y in 256..768usize {
            for x in 448..576usize {
                let i = (y * 1024 + x) * 4;
                img[i..i + 4].copy_from_slice(&[200, 40, 40, 255]);
            }
        }
        Generated {
            png_base64: base64::engine::general_purpose::STANDARD
                .encode(encode_png(1024, 1024, &img).unwrap()),
            seed,
            attempts: 1,
            params: serde_json::json!({"walk_hd": true}),
        }
    }

    // ── 분할 ────────────────────────────────────────────────────────────

    #[test]
    fn split_cells_yields_grid_with_correct_pixels() {
        let sheet = synth_sheet();
        let cells = split_sheet_cells(&sheet, 512, 512, 4, 4).unwrap();
        assert_eq!(cells.len(), 16);
        for (w, h, rgba) in &cells {
            assert_eq!((*w, *h), (128, 128));
            assert_eq!(rgba.len(), 128 * 128 * 4);
        }
        // 행 0(빨강 주제)의 셀 0 — 주제 픽셀이 셀 안에 남는다.
        let red = cells[0]
            .2
            .chunks_exact(4)
            .filter(|p| p[0] > 150 && p[1] < 100)
            .count();
        assert!(red > 0, "행 0 셀 0에 빨강 주제가 있어야 한다: {red}");
        // 행 3(보라 주제)의 셀 15 — 격자 위치가 어긋나면 이 칸이 비어 있다.
        let violet = cells[15]
            .2
            .chunks_exact(4)
            .filter(|p| p[2] > 150 && p[0] > 50 && p[1] < 100)
            .count();
        assert!(violet > 0, "행 3 셀 15에 보라 주제가 있어야 한다: {violet}");
        // 배경(초록)도 그대로 — 매트 단계의 입력이 된다.
        let green = cells[5]
            .2
            .chunks_exact(4)
            .filter(|p| p[1] == 255 && p[0] == 0)
            .count();
        assert!(green > 0);
    }

    #[test]
    fn split_cells_loud_rejects_degenerate_grids() {
        let sheet = synth_sheet();
        let e = split_sheet_cells(&sheet, 512, 512, 0, 4).unwrap_err();
        assert!(e.contains("loud"), "{e}");
        let e = split_sheet_cells(&sheet, 512, 512, 4, 0).unwrap_err();
        assert!(e.contains("loud"), "{e}");
        // 5행 요청 — 분할은 격자만 지키면 셀 수를 늘린다(16이 아니라 20).
        assert_eq!(split_sheet_cells(&sheet, 512, 512, 5, 4).unwrap().len(), 20);
    }

    // ── 매트+흰 합성 ────────────────────────────────────────────────────

    #[test]
    fn matte_to_white_replaces_green_with_white_and_keeps_subject() {
        let sheet = synth_sheet();
        let cells = split_sheet_cells(&sheet, 512, 512, 4, 4).unwrap();
        let (w, h, rgba) = matte_to_white(&cells[0].2, 128, 128).unwrap();
        assert_eq!((w, h), (128, 128));
        // 초록은 흰으로 바뀐다 — 크로마 그린 픽셀이 0이어야 한다.
        let green = rgba
            .chunks_exact(4)
            .filter(|p| p[1] > 200 && p[0] < 100 && p[2] < 100)
            .count();
        assert_eq!(green, 0, "크로마 그린 잔존 {green} — 흰 배경 합성 실패");
        // 주제(빨강)는 살아남는다.
        let red = rgba
            .chunks_exact(4)
            .filter(|p| p[0] > 150 && p[1] < 100)
            .count();
        assert!(red > 0, "주제 소실 — 매트가 주제까지 먹었다");
        // 배경은 흰색이다.
        let white = rgba
            .chunks_exact(4)
            .filter(|p| p[0] == 255 && p[1] == 255 && p[2] == 255)
            .count();
        assert!(
            white >= 128 * 128 - red - 10,
            "배경이 흰색이 아니다: white={white} red={red}"
        );
    }

    // ── NEAREST 확대·잉크 실측 ──────────────────────────────────────────

    #[test]
    fn upscale_nearest_replicates_pixels_exactly() {
        let mut cell = vec![0u8; 2 * 2 * 4];
        cell[0] = 10;
        cell[1] = 20;
        cell[2] = 30;
        cell[3] = 255;
        let (w, h, out) = upscale_nearest(&cell, 2, 2, 4).unwrap();
        assert_eq!((w, h), (4, 4));
        // (0,0) 픽셀이 2×2 블록으로 복제된다 — 보간색이 없어야 한다.
        for (x, y) in [(0usize, 0usize), (1, 0), (0, 1), (1, 1)] {
            let i = (y * 4 + x) * 4;
            assert_eq!(&out[i..i + 3], &[10, 20, 30], "NEAREST 블록 ({x},{y})");
        }
        let e = upscale_nearest(&cell, 0, 0, 4).unwrap_err();
        assert!(e.contains("loud"), "{e}");
    }

    #[test]
    fn ink_share_measures_nonblack_pixels_in_permille() {
        assert_eq!(ink_share_permille(&[0, 0, 0, 255]), 0, "전흑 = 검출 0");
        // 1000 픽셀 중 1 픽셀 잉크 = 1‰.
        let mut rgba = vec![0u8; 1000 * 4];
        rgba[0] = 255;
        rgba[1] = 255;
        rgba[2] = 0;
        rgba[3] = 255;
        assert_eq!(ink_share_permille(&rgba), 1);
        // 경계값 — r+g+b가 정확히 30이면 잉크 아니다(> 30).
        let mut edge = vec![0u8; 100 * 4];
        edge[0] = 10;
        edge[1] = 10;
        edge[2] = 10;
        edge[3] = 255;
        assert_eq!(ink_share_permille(&edge), 0);
    }

    // ── HD 움직임 판정 (불투명 배경 — 알파 마스크 맹점의 실측 정정) ──────

    /// HD 프레임 픽스처 — 옅은 세이지 배경 + 위치를 옮길 수 있는 주제 블록.
    fn hd_frame(subject_x: usize, subject: bool) -> (usize, usize, Vec<u8>) {
        hd_frame_w(subject_x, 12, subject)
    }

    /// 주제 폭을 정하는 변형 — 미약한 차이(1px 이동)의 diff 비율을 계산 가능한
    /// 수준으로 낮추는 데 쓴다(12px 주제의 1px 이동은 정확히 15%가 나온다).
    fn hd_frame_w(subject_x: usize, subject_w: usize, subject: bool) -> (usize, usize, Vec<u8>) {
        let mut img = vec![0u8; 64 * 64 * 4];
        for p in img.chunks_exact_mut(4) {
            p.copy_from_slice(&[150, 170, 150, 255]); // 불투명 배경
        }
        if subject {
            for y in 8..40usize {
                for x in subject_x..subject_x + subject_w {
                    let i = (y * 64 + x) * 4;
                    img[i..i + 4].copy_from_slice(&[200, 40, 40, 255]);
                }
            }
        }
        (64, 64, img)
    }

    #[test]
    fn hd_motion_mask_sees_subject_on_opaque_background() {
        let (_, _, rgba) = hd_frame(20, true);
        let mask = hd_motion_mask(&rgba, 64, 64);
        let subject = mask.iter().filter(|m| **m).count();
        assert!(
            subject >= 12 * 30 - 10,
            "주제 블록 {subject}픽셀은 배경과 다르다 — {subject} < 예상 최소"
        );
        // 배경 코너는 마스크 밖이다.
        assert!(!mask[0], "코너 배경은 주제가 아니다");
        // 알파 마스크였다면 전부 참 — 색 거리 마스크는 아니다.
        assert!(subject < 64 * 64, "배경까지 주제로 세지 않는다");
    }

    #[test]
    fn judge_row_hd_follows_motion_where_alpha_mask_is_blind() {
        // 알파 마스크라면 전부 불투명이라 presence 0(라이브 실측의 맹점).
        // 색 거리 마스크는 주제 이동을 본다 — toggling → pass.
        let toggling = vec![hd_frame(4, true), hd_frame(40, true), hd_frame(4, true), hd_frame(40, true)];
        let v = judge_row_hd(Direction::Front, &toggling);
        assert!(!v.still_warn, "주제가 움직인다: {:?}", v);
        assert_eq!(v.verdict, "pass", "큰 스윙은 15%를 넘는다: {:?}", v);
        // 동일 프레임 — presence 0 → experimental (t5 어휘 동일).
        let identical = vec![hd_frame(4, true), hd_frame(4, true)];
        let v = judge_row_hd(Direction::Front, &identical);
        assert!(v.still_warn);
        assert_eq!(v.verdict, "experimental");
        // 미약한 차이 — best-effort + gait_warn (15% 미만 경보). 30px 주제의
        // 1px 이동: changed 64 / union 992 ≈ 6.4% — 15% 경보 안.
        let faint = vec![hd_frame_w(4, 30, true), hd_frame_w(5, 30, true)];
        let v = judge_row_hd(Direction::Front, &faint);
        assert!(v.gait_warn, "작은 이동은 15% 미만: {:?}", v);
        assert_eq!(v.verdict, "best-effort");
    }

    #[test]
    fn hd_registration_measures_upper_body_drift() {
        // 상체 주제 위치가 8px 다른 두 프레임 — 무게중심 x 드리프트 8px 기록.
        let shifted = vec![hd_frame(4, true), hd_frame(12, true)];
        let reg = measure_registration_hd(Direction::Left, &shifted);
        assert!(reg.max_upper_drift_px > 0, "밀린 상체는 드리프트를 남긴다: {:?}", reg);
    }

    // ── 그래프 조립 (노드별 실증 대조) ──────────────────────────────────

    /// 뼈대 추출 그래프 — rigpose §7 준비본 + object_info 실측 조건 대조.
    #[test]
    fn extraction_workflow_matches_rigpose_conditions() {
        let wf = build_extraction_workflow("asm-cell.png");
        assert_eq!(wf["1"]["class_type"], json!("LoadImage"));
        assert_eq!(wf["1"]["inputs"]["image"], json!("asm-cell.png"));
        let dw = &wf["2"];
        assert_eq!(dw["class_type"], json!("DWPreprocessor"));
        assert_eq!(
            dw["inputs"]["bbox_detector"],
            json!("None"),
            "사람 검출기 금지 — 문자열 None 명시(기본값 yolox 아님)"
        );
        assert_eq!(
            dw["inputs"]["pose_estimator"],
            json!("dw-ll_ucoco_384.onnx"),
            "기본 torchscript 아님 — onnx 명시"
        );
        assert_eq!(
            dw["inputs"]["scale_stick_for_xinsr_cn"],
            json!("disable"),
            "rigpose §9 실측 조건"
        );
        assert_eq!(dw["inputs"]["resolution"], json!(SKELETON_RESOLUTION));
        assert_eq!(dw["inputs"]["detect_face"], json!("disable"));
        assert_eq!(dw["inputs"]["detect_hand"], json!("enable"));
        assert_eq!(dw["inputs"]["detect_body"], json!("enable"));
        assert_eq!(dw["inputs"]["image"], json!(["1", 0]));
        assert_eq!(wf["3"]["class_type"], json!("SaveImage"));
    }

    /// 생성 그래프 — rigpose §9 + t4_direction_sdxl 참조 체인 대조.
    #[test]
    fn generation_workflow_matches_rigpose_and_t4sdxl_patterns() {
        let wf = build_generation_workflow(
            "asm-skeleton.png",
            "asm-master.png",
            "a knight — walking left",
            "blurry, low quality",
            44001,
        );
        // ControlNet 스택 — DiffControlNetLoader(xinsir) + ApplyAdvanced(strength 1.0, vae 연결).
        assert_eq!(wf["2"]["class_type"], json!("DiffControlNetLoader"));
        assert_eq!(wf["2"]["inputs"]["control_net_name"], json!(CONTROLNET_XINSIR));
        assert_eq!(wf["2"]["inputs"]["model"], json!(["1", 0]));
        let apply = &wf["6"];
        assert_eq!(apply["class_type"], json!("ControlNetApplyAdvanced"));
        assert_eq!(apply["inputs"]["control_net"], json!(["2", 0]));
        assert_eq!(apply["inputs"]["image"], json!(["5", 0]), "포즈 이미지는 뼈대 LoadImage");
        assert_eq!(
            apply["inputs"]["strength"],
            json!(WALK_CNET_STRENGTH),
            "rigpose §9 — strength 1.0"
        );
        assert_eq!(apply["inputs"]["start_percent"], json!(0.0));
        assert_eq!(apply["inputs"]["end_percent"], json!(1.0));
        assert_eq!(apply["inputs"]["vae"], json!(["1", 2]), "vae 연결 — §9 조건");
        // KSampler — model은 체크포인트 직결(DiffControlNetLoader 출력은 CONTROL_NET뿐).
        let ks = &wf["10"];
        assert_eq!(ks["class_type"], json!("KSampler"));
        assert_eq!(
            ks["inputs"]["model"],
            json!(["1", 0]),
            "체크포인트 직결 — 스파이크 400 실측(return_type_mismatch)"
        );
        assert_eq!(ks["inputs"]["positive"], json!(["6", 0]), "조건은 ApplyAdvanced 통과");
        assert_eq!(ks["inputs"]["negative"], json!(["6", 1]));
        assert_eq!(ks["inputs"]["denoise"], json!(WALK_CNET_DENOISE), "참조 생존 0.85");
        assert_eq!(ks["inputs"]["steps"], json!(WALK_CNET_STEPS), "§2 — steps 28");
        assert_eq!(ks["inputs"]["cfg"], json!(WALK_CNET_CFG), "§2 — cfg 6.0");
        assert_eq!(ks["inputs"]["sampler_name"], json!("dpmpp_2m"));
        assert_eq!(ks["inputs"]["scheduler"], json!("karras"));
        assert_eq!(ks["inputs"]["seed"], json!(44001));
        // img2img 참조 체인 — t4_direction_sdxl 패턴(1024² 정사각 latent).
        assert_eq!(wf["7"]["class_type"], json!("LoadImage"));
        assert_eq!(wf["7"]["inputs"]["image"], json!("asm-master.png"));
        let scale = &wf["8"];
        assert_eq!(scale["class_type"], json!("ImageScale"));
        assert_eq!(scale["inputs"]["width"], json!(1024));
        assert_eq!(scale["inputs"]["height"], json!(1024));
        assert_eq!(wf["9"]["class_type"], json!("VAEEncode"));
        assert_eq!(wf["9"]["inputs"]["pixels"], json!(["8", 0]));
        assert_eq!(ks["inputs"]["latent_image"], json!(["9", 0]), "참조 latent로 생성");
        assert_eq!(wf["12"]["class_type"], json!("SaveImage"));
    }

    // ── 러너 (가짜 클로저 — ComfyUI 없이) ───────────────────────────────

    /// 온전한 16프레임 흐름 — 4096² 시트, 방향별 상태 4인스턴스, 전 프레임 기록.
    #[tokio::test]
    async fn walk_hd_assembles_16_frame_sheet_at_cell_1024() {
        let sheet = sheet_png();
        let stages: std::rc::Rc<std::cell::RefCell<Vec<(String, String, String)>>> =
            std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let stages2 = stages.clone();
        let report = run_walk_hd(
            &sheet,
            "provided:test",
            "a knight",
            "blurry",
            test_directions(),
            4,
            1024,
            "walk-hd-test",
            "keyboard",
            true,
            |stage, detail, phase| {
                stages2
                    .borrow_mut()
                    .push((stage.into(), detail.into(), phase.into()))
            },
            |_cell_png| async move { Ok(fake_skeleton_png()) },
            |prompt, negative, skeleton_png, seed| async move {
                // 프롬프트·네거티브 계약 — 방향 문구·금지 조항·스프라이트 태그가 실린다.
                assert!(prompt.contains("single character walking"), "{prompt}");
                assert!(prompt.contains(WALK_SPRITE_FORBID), "{prompt}");
                assert!(
                    negative.contains("sprite icon") && negative.contains("split panel"),
                    "네거티브에 스프라이트·썸네일 금지 태그가 있다: {negative}"
                );
                assert!(!skeleton_png.is_empty(), "뼈대 PNG가 비었다");
                Ok(ok_frame(seed))
            },
        )
        .await
        .unwrap();
        assert_eq!(report.frames.len(), 16);
        assert_eq!(report.frames_success, 16);
        assert!(
            report.frames.iter().all(|f| f.status == "success"),
            "{:?}",
            report.frames
        );
        assert!(
            report.frames.iter().all(|f| f.ink_permille > 0),
            "가짜 뼈대는 잉크가 있다"
        );
        // 시트 — 4방향×4프레임, 셀 1024 → 4096²(양축 2^n, unity_meta G7 계약).
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(report.sheet_png_base64.as_ref().unwrap())
            .unwrap();
        let img = image::load_from_memory(&bytes).unwrap();
        assert_eq!((img.width(), img.height()), (4096, 4096), "셀 1024 걷기 시트");
        // 칸별 가시 픽셀 — 16칸이 실제로 구워졌는지(Case 30 교훈 단언).
        let sheet_img = image::load_from_memory(&bytes).unwrap().to_rgba8();
        for row in 0..4usize {
            for col in 0..4usize {
                let mut visible = 0;
                'probe: for y in 0..1024usize {
                    for x in 0..1024usize {
                        if sheet_img
                            .get_pixel((col * 1024 + x) as u32, (row * 1024 + y) as u32)[3]
                            >= 128
                        {
                            visible = 1;
                            break 'probe;
                        }
                    }
                }
                assert!(visible > 0, "행 {row} 열 {col} 칸이 비어 있다");
            }
        }
        // QA — 4행 판정·등록 기록.
        assert_eq!(report.rows.len(), 4);
        assert_eq!(report.registration.len(), 4);
        assert_eq!(report.shared_palette_size, 0, "HD 트랙 — 양자화 없음");
        assert_eq!(report.skeleton_source, "provided:test");
        assert_eq!(report.cell_size, 1024);
        assert!(report.generation_ms.is_some());
        // 진행 이벤트 — skeleton→generate→assemble 흐름이 남는다.
        let stages = stages.borrow();
        assert!(stages.iter().any(|(s, _, _)| s == "skeleton"));
        assert!(stages.iter().any(|(s, _, _)| s == "generate"));
        assert!(stages.iter().any(|(s, _, _)| s == "assemble"));
        // manifest — walk_hd 생성 파라미터가 증거로 남는다.
        let manifest: serde_json::Value =
            serde_json::from_str(report.manifest_json.as_ref().unwrap()).unwrap();
        let whd = &manifest["generation"]["walk_hd"];
        assert_eq!(whd["skeleton_source"], json!("provided:test"));
        assert_eq!(whd["frames_success"], json!(16));
        assert_eq!(whd["controlnet"], json!(CONTROLNET_XINSIR));
        for d in ["front", "left", "right", "back"] {
            assert!(
                manifest["frame_layout"].get(d).is_some(),
                "frame_layout에 방향 {d}가 없다"
            );
        }
    }

    /// 프레임별 실패 흡수 — 뼈대 0인 프레임은 기록되고 나머지로 시트가 만들어진다
    /// (t4 스테이지2 개별 실패와 같은 정신 — 조용한 폴백이 아니라 명시 기록).
    #[tokio::test]
    async fn walk_hd_absorbs_empty_skeleton_frames_with_records() {
        let sheet = sheet_png();
        let report = run_walk_hd(
            &sheet,
            "provided:test",
            "a knight",
            "blurry",
            test_directions(),
            4,
            1024,
            "walk-hd-skip",
            "keyboard",
            true,
            |_s, _d, _p| {},
            |_cell_png| {
                // 호출 순서 5(왼쪽 행 1번째)만 잉크 0 뼈대 — 실패 프레임 흉내.
                use std::sync::atomic::{AtomicUsize, Ordering};
                static CALLS: AtomicUsize = AtomicUsize::new(0);
                let n = CALLS.fetch_add(1, Ordering::SeqCst);
                async move {
                    if n == 5 {
                        Ok(empty_skeleton_png())
                    } else {
                        Ok(fake_skeleton_png())
                    }
                }
            },
            |_p, _n, _s, seed| async move { Ok(ok_frame(seed)) },
        )
        .await
        .unwrap();
        assert_eq!(report.frames.len(), 16);
        assert_eq!(report.frames_success, 15);
        let failed = &report.frames[5];
        assert_eq!(failed.status, "failed");
        assert_eq!(failed.ink_permille, 0);
        assert!(
            failed.reason.as_deref().unwrap().contains("뼈대 검출 실패"),
            "{:?}",
            failed
        );
        // 왼쪽 행은 3프레임 — manifest frame_layout의 left frames가 3개다.
        let manifest: serde_json::Value =
            serde_json::from_str(report.manifest_json.as_ref().unwrap()).unwrap();
        assert_eq!(
            manifest["frame_layout"]["left"]["frames"]
                .as_array()
                .unwrap()
                .len(),
            3
        );
        assert_eq!(
            manifest["frame_layout"]["front"]["frames"]
                .as_array()
                .unwrap()
                .len(),
            4
        );
    }

    /// 뼈대가 전부 비면 loud — 빈 시트를 만들지 않는다(No Silent Fallback).
    #[tokio::test]
    async fn walk_hd_all_empty_skeletons_is_loud() {
        let sheet = sheet_png();
        let err = run_walk_hd(
            &sheet,
            "provided:test",
            "a knight",
            "blurry",
            test_directions(),
            4,
            1024,
            "walk-hd-all-empty",
            "keyboard",
            true,
            |_s, _d, _p| {},
            |_cell| async move { Ok(empty_skeleton_png()) },
            |_p, _n, _s, seed| async move { Ok(ok_frame(seed)) },
        )
        .await
        .unwrap_err();
        assert!(err.contains("뼈대 검출이 전 프레임에서 실패"), "{err}");
        assert!(err.contains("0/16"), "전수 실패 수를 밝힌다: {err}");
    }

    /// 생성이 전부 실패하면 loud — 뼈대가 있어도 빈 시트는 없다.
    #[tokio::test]
    async fn walk_hd_all_generation_failures_is_loud() {
        let sheet = sheet_png();
        let err = run_walk_hd(
            &sheet,
            "provided:test",
            "a knight",
            "blurry",
            test_directions(),
            4,
            1024,
            "walk-hd-gen-fail",
            "keyboard",
            true,
            |_s, _d, _p| {},
            |_cell| async move { Ok(fake_skeleton_png()) },
            |_p, _n, _s, _seed| async move {
                Err(ItemFail::Generate {
                    attempts: 3,
                    message: "서버 사망".into(),
                    seeds: vec![1, 2, 3],
                })
            },
        )
        .await
        .unwrap_err();
        assert!(err.contains("0장"), "{err}");
    }

    /// 빈 방향 목록·깨진 소스 시트 — loud reject (t4와 같은 계약).
    #[tokio::test]
    async fn walk_hd_rejects_degenerate_inputs_loud() {
        let sheet = sheet_png();
        let err = run_walk_hd(
            &sheet,
            "provided:test",
            "a knight",
            "blurry",
            &[],
            4,
            1024,
            "walk-hd-empty",
            "keyboard",
            true,
            |_s, _d, _p| {},
            |_cell| async move { Ok(fake_skeleton_png()) },
            |_p, _n, _s, seed| async move { Ok(ok_frame(seed)) },
        )
        .await
        .unwrap_err();
        assert!(err.contains("loud"), "{err}");
        let err = run_walk_hd(
            b"not a png",
            "provided:test",
            "a knight",
            "blurry",
            test_directions(),
            4,
            1024,
            "walk-hd-bad-sheet",
            "keyboard",
            true,
            |_s, _d, _p| {},
            |_cell| async move { Ok(fake_skeleton_png()) },
            |_p, _n, _s, seed| async move { Ok(ok_frame(seed)) },
        )
        .await
        .unwrap_err();
        assert!(err.contains("소스 시트"), "{err}");
    }

    /// 시드 — 프레임마다 base+i (결정론; 같은 프롬프트+같은 시드 재사용 방지).
    #[tokio::test]
    async fn walk_hd_seeds_differ_per_frame() {
        let sheet = sheet_png();
        let seeds: std::rc::Rc<std::cell::RefCell<Vec<u64>>> =
            std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let seeds2 = seeds.clone();
        let report = run_walk_hd(
            &sheet,
            "provided:test",
            "a knight",
            "blurry",
            test_directions(),
            4,
            1024,
            "walk-hd-seeds",
            "keyboard",
            true,
            |_s, _d, _p| {},
            |_cell| async move { Ok(fake_skeleton_png()) },
            |_p, _n, _s, seed| {
                let seeds = seeds2.clone();
                async move {
                    seeds.borrow_mut().push(seed);
                    Ok(ok_frame(seed))
                }
            },
        )
        .await
        .unwrap();
        let seeds = seeds.borrow();
        assert_eq!(seeds.len(), 16);
        let unique: std::collections::BTreeSet<u64> = seeds.iter().copied().collect();
        assert_eq!(unique.len(), 16, "16프레임 시드가 전부 달라야 한다: {seeds:?}");
        // ('시트 후보 시드 노출' 카드) report.seeds 도 같은 시드를 **프레임 순서
        // 그대로** 담는다 — 뮤테이션(역순 뒤집기)이 이 단언을 깨게 만든다.
        assert_eq!(report.seeds, *seeds, "report.seeds = 프레임 순서대로");
        // 성공 프레임 순서와의 일치 — 성공만 모였을 때도 프레임 순서가 유지된다.
        let success_seeds: Vec<u64> = report
            .frames
            .iter()
            .filter(|f| f.status == "success")
            .filter_map(|f| f.seed)
            .collect();
        assert_eq!(success_seeds, report.seeds);
        // 뮤테이션 감시 — 생성기 콜백이 기록한 **프레임 생성 순서의 시드**와
        // report.seeds 가 정확히 같아야 한다. 역순·셔플이면 이 단언이 깨진다.
        assert_eq!(report.seeds, *seeds);
    }
}

// ── 실측 (ignored — ComfyUI 8188 · GPU를 다른 작업자와 공유 중이니 큐 확인) ──
//
// 실행: cargo test --release -p assetsmith --lib -- --ignored live_walk_hd --nocapture
// 소스 시트는 docs/reference/walk-hd-trial/source-sheet-v1-301.png — 4walk 런
// 산출물(%TEMP%/asm-warrior-variants v1-raw-301, 512² 4×4)의 보존본이다.
// 마스터 참조는 같은 폴더의 master-reference.png — hassaku 승인 본
// (rig-trial/apose-ok-20261213.png와 같은 그림, rigpose §9가 같은 모델에서
// DiffControlNetLoader 6/6 일관성 실측).

#[cfg(test)]
mod live_tests {
    use super::*;
    use crate::batch::ItemFail;

    fn trial_paths() -> (std::path::PathBuf, std::path::PathBuf) {
        let docs = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("CARGO_MANIFEST_DIR에는 부모가 있다")
            .join("docs/reference/walk-hd-trial");
        let sheet = docs.join("source-sheet-v1-301.png");
        let master = docs.join("master-reference.png");
        (sheet, master)
    }

    /// AC#1·AC#2·AC#4 — 소스 512² 시트 16프레임 온전 경로:
    /// 매트+흰 합성 → DW 뼈대 추출 → 1024² NEAREST → ControlNet 생성
    /// → 셀 1024 시트 조립. 프레임별 잉크(‰) 표가 AC#1 관절 검출 실측이다.
    /// 물증은 %TEMP%/asm-walk-hd-live/ (스켈레톤·프레임·시트 PNG).
    #[tokio::test]
    #[ignore = "requires ComfyUI on 127.0.0.1:8188 — 16회 DWPreprocessor + 최대 16회 SDXL ControlNet (~5분)"]
    async fn live_walk_hd_full_sheet_16_frames() {
        let (sheet_path, master_path) = trial_paths();
        let sheet_bytes = std::fs::read(&sheet_path).expect("소스 시트 보존본");
        let mgr = std::rc::Rc::new(crate::comfy::ComfyManager::default());
        let port = mgr.runtime_info()["port"].as_u64().unwrap_or(8188) as u16;
        let master_name = mgr
            .upload_reference(master_path.to_str().unwrap())
            .await
            .expect("마스터 참조 업로드");
        let out_dir = std::env::temp_dir().join("asm-walk-hd-live");
        std::fs::create_dir_all(&out_dir).unwrap();

        let mgr2 = mgr.clone();
        let out_dir2 = out_dir.clone();
        let extract = |cell_png: Vec<u8>| {
            let mgr = mgr2.clone();
            let out_dir = out_dir2.clone();
            async move {
                let name = mgr
                    .upload_reference_bytes(&cell_png, "png")
                    .await
                    .map_err(|e| ItemFail::Process {
                        message: e.message().to_string(),
                    })?;
                let wf = build_extraction_workflow(&name);
                match crate::regen::post_and_wait(port, "assetsmith-walk-hd", &wf).await {
                    Ok(g) => {
                        let bytes = base64::engine::general_purpose::STANDARD
                            .decode(g.image_data_url.split(',').nth(1).unwrap_or(""))
                            .map_err(|e| ItemFail::Process {
                                message: format!("스켈레톤 base64 디코딩 실패: {e}"),
                            })?;
                        let stamp = std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .unwrap()
                            .as_millis();
                        let _ = std::fs::write(out_dir.join(format!("skel-{stamp}.png")), &bytes);
                        Ok(bytes)
                    }
                    Err(e) => Err(ItemFail::Process {
                        message: e.message().to_string(),
                    }),
                }
            }
        };
        let mgr3 = mgr.clone();
        let out_dir3 = out_dir.clone();
        let master_name3 = master_name.clone();
        let generate = |prompt: String, negative: String, skeleton_png: Vec<u8>, seed: u64| {
            let mgr = mgr3.clone();
            let out_dir = out_dir3.clone();
            let master = master_name3.clone();
            async move {
                let skeleton_name = mgr
                    .upload_reference_bytes(&skeleton_png, "png")
                    .await
                    .map_err(|e| ItemFail::Process {
                        message: e.message().to_string(),
                    })?;
                let wf = build_generation_workflow(&skeleton_name, &master, &prompt, &negative, seed);
                match crate::regen::post_and_wait(port, "assetsmith-walk-hd", &wf).await {
                    Ok(g) => {
                        let bytes = base64::engine::general_purpose::STANDARD
                            .decode(g.image_data_url.split(',').nth(1).unwrap_or(""))
                            .map_err(|e| ItemFail::Process {
                                message: format!("프레임 base64 디코딩 실패: {e}"),
                            })?;
                        let _ = std::fs::write(
                            out_dir.join(format!("frame-{seed}.png")),
                            &bytes,
                        );
                        Ok(Generated {
                            png_base64: base64::engine::general_purpose::STANDARD.encode(&bytes),
                            seed: g.seed,
                            attempts: 1,
                            params: serde_json::json!({"walk_hd": true}),
                        })
                    }
                    Err(e) => Err(ItemFail::Process {
                        message: e.message().to_string(),
                    }),
                }
            }
        };
        let started = std::time::Instant::now();
        let report = run_walk_hd(
            &sheet_bytes,
            "provided:walk-hd-trial/source-sheet-v1-301.png",
            "knight in silver armor with red plume helmet",
            "worst quality, low quality, jpeg artifacts, watermark, text, signature, cropped, out of frame, multiple views, extra limbs, extra arms, multiple boys, 2boys, duo, chibi, close-up, portrait, upper body only, sitting, kneeling, leaning, hunched, crouching",
            &DIRECTIONS_ALL,
            4,
            1024,
            "walk-hd-live",
            "keyboard",
            true,
            |stage, detail, phase| eprintln!("[walk-hd-live] {stage} {detail} — {phase}"),
            extract,
            generate,
        )
        .await
        .expect("라이브 온전 파이프라인");
        let total = started.elapsed().as_secs();
        eprintln!("[walk-hd-live] === AC#1 관절 검출 실측 (잉크 ‰ — 0은 검출 실패) ===");
        for f in &report.frames {
            eprintln!(
                "[walk-hd-live] {}#{} ink={}‰ status={} seed={:?}",
                f.direction, f.index, f.ink_permille, f.status, f.seed
            );
        }
        for r in &report.rows {
            eprintln!(
                "[walk-hd-live] QA {} — {} max_pair={} presence={}",
                r.direction, r.verdict, r.max_pair_diff, r.motion_presence
            );
        }
        eprintln!(
            "[walk-hd-live] 성공 {}/16 · total {total}s → {}",
            report.frames_success,
            out_dir.display()
        );
        // 물증 — 스켈레톤·프레임은 클로저가 이미 남겼고, 시트를 남긴다.
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(report.sheet_png_base64.as_ref().unwrap())
            .unwrap();
        std::fs::write(out_dir.join("sheet-live.png"), &bytes).unwrap();
        let img = image::load_from_memory(&bytes).unwrap();
        eprintln!(
            "[walk-hd-live] sheet {}x{} → {}",
            img.width(),
            img.height(),
            out_dir.join("sheet-live.png").display()
        );
        assert!(report.frames_success >= 1, "적어도 1프레임은 실증되어야 한다");
        assert_eq!(report.skeleton_source, "provided:walk-hd-trial/source-sheet-v1-301.png");
    }
}
