mod comfy;
mod gates;
mod matte;
mod pixel;
mod progress;
mod template;
mod unity_meta;

use comfy::{ComfyManager, ComfyStatus, GpuInfo};
use template::TemplateKind;

#[tauri::command]
fn templates_list() -> Result<Vec<template::TemplateInfo>, String> {
    template::templates_list()
}

/// M2 post-processing pipeline, pass 1: HD generation PNG bytes → chroma
/// matte → alpha PNG + evidence stats. Review·게이트가 소비할 형태.
#[tauri::command]
fn matte_remove_background(png_base64: String) -> Result<matte::MatteReport, String> {
    use base64::Engine;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(png_base64.as_bytes())
        .map_err(|e| format!("invalid base64: {e}"))?;
    matte::remove_background_report(&bytes)
}

/// M2 post-processing pipeline, pass 3: 스냅 프레임들 → Unity 납품물 3종
/// (sheet.png + sheet.png.meta + manifest.json, curated/ 계층) + G7 판정.
#[tauri::command]
fn unity_generate_deliverable(
    frames: Vec<String>,
    states: Vec<String>,
    instances: Vec<Vec<usize>>,
    cell_width: usize,
    cell_height: usize,
    fps: Option<u32>,
    tile_size: Option<u32>,
    asset_id: String,
    base_name: Option<String>,
    game_input: String,
    frame_variant: String,
    curation_applied: Option<bool>,
    generation_params: Option<serde_json::Value>,
    detail_bias: Option<bool>,
    strict: Option<bool>,
) -> Result<serde_json::Value, String> {
    let mut sources: Vec<(usize, usize, Vec<u8>)> = Vec::new();
    for (idx, b64) in frames.iter().enumerate() {
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(b64.as_bytes())
            .map_err(|e| format!("frame {idx} invalid base64: {e}"))?;
        let img = image::load_from_memory(&bytes)
            .map_err(|e| format!("frame {idx} decode failed: {e}"))?;
        sources.push((img.width() as usize, img.height() as usize, img.to_rgba8().into_raw()));
    }
    let timelines: Vec<unity_meta::StateTimeline> = states
        .iter()
        .zip(instances.iter())
        .map(|(state, idxs)| unity_meta::StateTimeline {
            state: state.clone(),
            instances: idxs.iter().map(|&i| unity_meta::CellKey::at(i, 0.0)).collect(),
        })
        .collect();
    let req = unity_meta::DeliverableRequest {
        sources: &sources,
        states: &timelines,
        cell_width,
        cell_height,
        tile_size: tile_size.unwrap_or(32),
        fps: fps.unwrap_or(unity_meta::DEFAULT_FPS),
        asset_id: &asset_id,
        base_name: base_name.as_deref().unwrap_or(&asset_id),
        game_input: &game_input,
        frame_variant: &frame_variant,
        curation_applied: curation_applied.unwrap_or(false),
        generation_params: &generation_params.unwrap_or(serde_json::Value::Null),
        detail_bias: detail_bias.unwrap_or(true),
    };
    let deliverable = unity_meta::generate_deliverable(&req)?;
    let policy = gates::GatePolicy { strict: strict.unwrap_or(false) };
    let ids = deliverable.layout.internal_ids(&asset_id);
    let g7 = gates::g7_unity_meta(&deliverable.layout, &ids, &policy);
    use base64::Engine;
    Ok(serde_json::json!({
        "sheet_png_base64": base64::engine::general_purpose::STANDARD.encode(&deliverable.sheet_png),
        "sheet_meta_yaml": deliverable.sheet_meta_yaml,
        "manifest_json": deliverable.manifest_json,
        "g7": g7,
        "layout": deliverable.layout,
    }))
}

/// M2 post-processing pipeline, pass 2: HD 알파 PNG → 스냅된 픽셀 프레임(논리
/// 크기) + 격자/팔레트 증거. `preset`은 16/32 논리 규격 (초과 시 kcentroid 축소).
#[tauri::command]
fn pixel_snap_frame(
    png_base64: String,
    max_pitch: Option<i64>,
    detail_bias: Option<bool>,
    preset: Option<u32>,
    outline: Option<bool>,
) -> Result<pixel::PixelSnapReport, String> {
    use base64::Engine;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(png_base64.as_bytes())
        .map_err(|e| format!("invalid base64: {e}"))?;
    pixel::pixel_snap_report(
        &bytes,
        max_pitch.unwrap_or(48),
        detail_bias.unwrap_or(true),
        preset,
        outline.unwrap_or(true), // 인접색 1px 아웃라인 — 제품 기본 ON (계획 §3.2)
    )
}

#[tauri::command]
async fn comfy_status(state: tauri::State<'_, ComfyManager>) -> Result<ComfyStatus, String> {
    Ok(state.status().await)
}

#[tauri::command]
async fn comfy_start(state: tauri::State<'_, ComfyManager>) -> Result<ComfyStatus, String> {
    state.start().await
}

#[tauri::command]
fn comfy_stop(state: tauri::State<'_, ComfyManager>) -> Result<String, String> {
    state.stop()
}

#[tauri::command]
fn comfy_gpus() -> Result<Vec<GpuInfo>, String> {
    comfy::list_gpus()
}

#[tauri::command]
fn comfy_runtime_info(state: tauri::State<'_, ComfyManager>) -> serde_json::Value {
    state.runtime_info()
}

/// Fill caller-blank parameters with app defaults — but only keys the
/// template actually requires. The engine rejects params a template never
/// references, so blind injection would poison templates without them
/// (e.g. LoRA defaults into a LoRA-less template). A JSON null counts as
/// blank (the UI sends null for "random seed").
fn ensure_param(
    params: &mut serde_json::Map<String, serde_json::Value>,
    required: &[String],
    key: &str,
    make: fn() -> serde_json::Value,
) {
    if !required.iter().any(|r| r == key) {
        return;
    }
    let blank = params.get(key).map(|v| v.is_null()).unwrap_or(true);
    if blank {
        params.insert(key.to_string(), make());
    }
}

#[tauri::command]
async fn comfy_generate(
    state: tauri::State<'_, ComfyManager>,
    app: tauri::AppHandle,
    template: String,
    params: Option<serde_json::Value>,
) -> Result<comfy::GenResult, comfy::GenerationError> {
    let kind = TemplateKind::from_id(&template).ok_or_else(|| {
        let known = TemplateKind::ALL
            .iter()
            .map(|k| k.id())
            .collect::<Vec<_>>()
            .join(", ");
        comfy::GenerationError::rejected(format!(
            "unknown template `{template}` (known: {known})"
        ))
    })?;
    let mut map = match params {
        None | Some(serde_json::Value::Null) => serde_json::Map::new(),
        Some(serde_json::Value::Object(m)) => m,
        Some(_) => {
            return Err(comfy::GenerationError::rejected(
                "params must be a JSON object",
            ))
        }
    };
    // `reference_image` is a local file path consumed Rust-side (uploaded to
    // ComfyUI input, then swapped for the assigned name) — never a template
    // placeholder, so take it out before the strict engine sees the map.
    let reference_path: Option<String> = match map.remove("reference_image") {
        None | Some(serde_json::Value::Null) => None,
        Some(serde_json::Value::String(s)) if !s.trim().is_empty() => Some(s),
        Some(serde_json::Value::String(_)) => None, // blank = no reference
        Some(_) => {
            return Err(comfy::GenerationError::rejected(
                "reference_image must be a file path string",
            ))
        }
    };
    // T3 routes to its img2img variant when a reference is supplied. That
    // variant takes its latent size from the reference image, so the
    // always-sent width/height would be dead parameters — strip them.
    let kind = if kind == TemplateKind::T3MasterStill && reference_path.is_some() {
        map.remove("width");
        map.remove("height");
        TemplateKind::T3MasterStillRef
    } else {
        kind
    };
    let required = template::required_params(kind.json()).map_err(|e| {
        comfy::GenerationError::rejected(format!("template introspection failed: {e}"))
    })?;
    ensure_param(&mut map, &required, "seed", || serde_json::json!(comfy::random_seed()));
    ensure_param(&mut map, &required, "ckpt_name", || {
        serde_json::json!(comfy::DEFAULT_CHECKPOINT)
    });
    ensure_param(&mut map, &required, "lora_name", || {
        serde_json::json!(comfy::DEFAULT_LORA)
    });
    ensure_param(&mut map, &required, "lora_strength_model", || serde_json::json!(0.8));
    ensure_param(&mut map, &required, "lora_strength_clip", || serde_json::json!(1.0));
    // img2img keeps part of the reference: denoise below 1.0 (orchestrator
    // default 0.55). Text-only T3 has no denoise placeholder — skipped.
    ensure_param(&mut map, &required, "denoise", || serde_json::json!(0.55));
    state.generate(kind, map, app, reference_path).await
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .manage(ComfyManager::default())
        .invoke_handler(tauri::generate_handler![
            templates_list,
            matte_remove_background,
            pixel_snap_frame,
            unity_generate_deliverable,
            comfy_status,
            comfy_start,
            comfy_stop,
            comfy_gpus,
            comfy_runtime_info,
            comfy_generate
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
