mod comfy;
mod progress;
mod template;

use comfy::{ComfyManager, ComfyStatus, GpuInfo};
use template::TemplateKind;

#[tauri::command]
fn templates_list() -> Result<Vec<template::TemplateInfo>, String> {
    template::templates_list()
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
) -> Result<comfy::GenResult, String> {
    let kind = TemplateKind::from_id(&template).ok_or_else(|| {
        let known = TemplateKind::ALL
            .iter()
            .map(|k| k.id())
            .collect::<Vec<_>>()
            .join(", ");
        format!("unknown template `{template}` (known: {known})")
    })?;
    let mut map = match params {
        None | Some(serde_json::Value::Null) => serde_json::Map::new(),
        Some(serde_json::Value::Object(m)) => m,
        Some(_) => return Err("params must be a JSON object".to_string()),
    };
    let required = template::required_params(kind.json())
        .map_err(|e| format!("template introspection failed: {e}"))?;
    ensure_param(&mut map, &required, "seed", || serde_json::json!(comfy::random_seed()));
    ensure_param(&mut map, &required, "ckpt_name", || {
        serde_json::json!(comfy::DEFAULT_CHECKPOINT)
    });
    ensure_param(&mut map, &required, "lora_name", || {
        serde_json::json!(comfy::DEFAULT_LORA)
    });
    ensure_param(&mut map, &required, "lora_strength_model", || serde_json::json!(0.8));
    ensure_param(&mut map, &required, "lora_strength_clip", || serde_json::json!(1.0));
    state.generate(kind, map, app).await
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .manage(ComfyManager::default())
        .invoke_handler(tauri::generate_handler![
            templates_list,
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
