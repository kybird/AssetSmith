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

/// Fill caller-blank parameters with app defaults. A JSON null counts as
/// blank (the UI sends null for "random seed"), so normalize it too.
fn ensure_param(
    params: &mut serde_json::Map<String, serde_json::Value>,
    key: &str,
    make: fn() -> serde_json::Value,
) {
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
    ensure_param(&mut map, "seed", || serde_json::json!(comfy::random_seed()));
    ensure_param(&mut map, "ckpt_name", || serde_json::json!(comfy::DEFAULT_CHECKPOINT));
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
