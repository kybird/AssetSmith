mod comfy;

use comfy::{ComfyManager, ComfyStatus, GpuInfo};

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

#[tauri::command]
async fn comfy_generate(
    state: tauri::State<'_, ComfyManager>,
    prompt: String,
    negative: Option<String>,
    seed: Option<u64>,
    width: Option<u32>,
    height: Option<u32>,
) -> Result<comfy::GenResult, String> {
    state
        .generate(
            &prompt,
            negative.as_deref().unwrap_or(""),
            seed,
            width.unwrap_or(1024),
            height.unwrap_or(1024),
        )
        .await
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .manage(ComfyManager::default())
        .invoke_handler(tauri::generate_handler![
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
