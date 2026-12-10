// ComfyUI process lifecycle (M0).
//
// ComfyUI is an external runtime driven over HTTP — never embedded.
// Default target is the existing Easy-Install edition on this machine;
// the path becomes a persisted setting in a later milestone.

use crate::progress;
use crate::template::TemplateKind;
use serde::Serialize;
use serde_json::Map;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::time::Duration;
use tauri::AppHandle;

const DEFAULT_RUNTIME_ROOT: &str = r"D:\Project\ComfyUI\ComfyUI-Easy-Install";
const DEFAULT_PORT: u16 = 8188;
const STARTUP_TIMEOUT_SECS: u64 = 120;
const POLL_INTERVAL_MS: u64 = 2_000;
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
pub const DEFAULT_CHECKPOINT: &str = "sd_xl_base_1.0.safetensors";
pub const DEFAULT_LORA: &str = "pixel-art-xl.safetensors";

#[derive(Debug, Clone, Serialize)]
pub struct GpuInfo {
    pub index: u32,
    pub name: String,
    pub vram_mb: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct ComfyStatus {
    pub reachable: bool,
    pub port: u16,
    pub spawned_by_app: bool,
    pub system_stats: Option<serde_json::Value>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct GenResult {
    pub image_data_url: String,
    pub filename: String,
    pub seed: u64,
    /// Effective parameters used for this generation — the anchor record
    /// T4/T5 and the M2 manifest need for reproducibility.
    pub params: serde_json::Value,
}

pub struct ComfyManager {
    root: PathBuf,
    port: u16,
    use_sage_attention: bool,
    child_pid: Mutex<Option<u32>>,
}

impl Default for ComfyManager {
    fn default() -> Self {
        Self {
            root: PathBuf::from(DEFAULT_RUNTIME_ROOT),
            port: DEFAULT_PORT,
            use_sage_attention: true,
            child_pid: Mutex::new(None),
        }
    }
}

#[cfg(windows)]
fn hide_console(cmd: &mut Command) {
    use std::os::windows::process::CommandExt;
    cmd.creation_flags(CREATE_NO_WINDOW);
}

#[cfg(not(windows))]
fn hide_console(_cmd: &mut Command) {}

impl ComfyManager {
    pub fn runtime_info(&self) -> serde_json::Value {
        let python = self.python_path();
        serde_json::json!({
            "root": self.root,
            "python": python,
            "python_exists": python.is_file(),
            "main_py_exists": self.root.join("ComfyUI").join("main.py").is_file(),
            "port": self.port,
            "use_sage_attention": self.use_sage_attention,
        })
    }

    fn python_path(&self) -> PathBuf {
        self.root.join("python_embeded").join("python.exe")
    }

    fn base_url(&self) -> String {
        format!("http://127.0.0.1:{}", self.port)
    }

    pub async fn status(&self) -> ComfyStatus {
        let spawned_by_app = self.child_pid.lock().unwrap().is_some();
        let url = format!("{}/system_stats", self.base_url());
        let client = match reqwest::Client::builder().timeout(Duration::from_secs(3)).build() {
            Ok(c) => c,
            Err(e) => {
                return ComfyStatus { reachable: false, port: self.port, spawned_by_app, system_stats: None, error: Some(e.to_string()) }
            }
        };
        match client.get(&url).send().await {
            Ok(resp) if resp.status().is_success() => match resp.json::<serde_json::Value>().await {
                Ok(v) => ComfyStatus { reachable: true, port: self.port, spawned_by_app, system_stats: Some(v), error: None },
                Err(e) => ComfyStatus { reachable: false, port: self.port, spawned_by_app, system_stats: None, error: Some(format!("bad json: {e}")) },
            },
            Ok(resp) => ComfyStatus { reachable: false, port: self.port, spawned_by_app, system_stats: None, error: Some(format!("HTTP {}", resp.status())) },
            Err(e) => ComfyStatus { reachable: false, port: self.port, spawned_by_app, system_stats: None, error: Some(e.to_string()) },
        }
    }

    /// Start ComfyUI, or attach when an instance is already serving the port.
    pub async fn start(&self) -> Result<ComfyStatus, String> {
        let current = self.status().await;
        if current.reachable {
            return Ok(current); // attach
        }

        let python = self.python_path();
        if !python.is_file() {
            return Err(format!("python not found: {}", python.display()));
        }
        let main_py = self.root.join("ComfyUI").join("main.py");
        if !main_py.is_file() {
            return Err(format!("main.py not found: {}", main_py.display()));
        }

        // ComfyUI startup diagnostics go to stderr — keep them in a log file.
        let log_path = std::env::temp_dir().join(format!("assetsmith-comfyui-{}.log", self.port));
        let log = std::fs::File::options()
            .create(true).write(true).truncate(true)
            .open(&log_path)
            .map_err(|e| format!("cannot open log {}: {e}", log_path.display()))?;

        let mut cmd = Command::new(&python);
        cmd.current_dir(&self.root)
            .args(["-I", "-W", "ignore::FutureWarning"])
            .arg(&main_py)
            .arg("--windows-standalone-build")
            .arg("--port").arg(self.port.to_string());
        if self.use_sage_attention {
            cmd.arg("--use-sage-attention");
        }
        cmd.stdout(Stdio::null()).stderr(Stdio::from(log));
        hide_console(&mut cmd);
        let child = cmd.spawn().map_err(|e| format!("spawn failed: {e}"))?;
        // Dropping std Child does not kill the process; we manage it by pid
        // so stop() can kill the whole process tree via taskkill.
        let pid = child.id();
        drop(child);
        *self.child_pid.lock().unwrap() = Some(pid);

        let deadline = std::time::Instant::now() + Duration::from_secs(STARTUP_TIMEOUT_SECS);
        loop {
            let s = self.status().await;
            if s.reachable {
                return Ok(s);
            }
            if std::time::Instant::now() >= deadline {
                return Err(format!(
                    "ComfyUI not ready within {STARTUP_TIMEOUT_SECS}s (pid {pid}, log: {})",
                    log_path.display()
                ));
            }
            tokio::time::sleep(Duration::from_millis(POLL_INTERVAL_MS)).await;
        }
    }

    /// Kill the instance this app spawned. Attached instances are left running.
    pub fn stop(&self) -> Result<String, String> {
        let mut guard = self.child_pid.lock().unwrap();
        match guard.take() {
            None => Ok("not spawned by this app; attached instance left running".to_string()),
            Some(pid) => {
                let mut cmd = Command::new("taskkill");
                cmd.args(["/PID", &pid.to_string(), "/T", "/F"]);
                hide_console(&mut cmd);
                let out = cmd.output().map_err(|e| format!("taskkill failed: {e}"))?;
                if out.status.success() {
                    Ok(format!("stopped pid {pid}"))
                } else {
                    Err(format!(
                        "taskkill failed: {}",
                        String::from_utf8_lossy(&out.stderr).trim()
                    ))
                }
            }
        }
    }
}

impl ComfyManager {
    /// Render a workflow template with `params`, queue it, and stream WS
    /// progress events to the frontend while it runs. Returns the finished
    /// PNG as a data URL. Missing/un-substitutable parameters are rejected
    /// by the renderer before anything is submitted.
    /// `reference_path` (a local file) is uploaded to ComfyUI input first —
    /// T3's reference variant consumes it via LoadImage.
    pub async fn generate(
        &self,
        template: TemplateKind,
        mut params: Map<String, serde_json::Value>,
        app: AppHandle,
        reference_path: Option<String>,
    ) -> Result<GenResult, String> {
        // A fresh session id per generation: POST /prompt's `client_id` and
        // the WS subscription's `clientId` must be the same value or the
        // progress events for this job are filtered away server-side.
        let client_id = format!("assetsmith-{}", uuid::Uuid::new_v4());
        // Subscribe before the POST so execution_start is not missed.
        let ws = tokio::spawn(progress::stream_until_done(
            app,
            self.port,
            client_id.clone(),
        ));
        let result = self
            .generate_inner(template, &mut params, &client_id, reference_path)
            .await;
        // /history polling decided the outcome; the stream is best-effort.
        ws.abort();
        result
    }

    async fn generate_inner(
        &self,
        template: TemplateKind,
        params: &mut Map<String, serde_json::Value>,
        client_id: &str,
        reference_path: Option<String>,
    ) -> Result<GenResult, String> {
        let ckpt = params
            .get("ckpt_name")
            .and_then(|v| v.as_str())
            .ok_or("missing required parameter `ckpt_name`")?;
        let seed = params
            .get("seed")
            .and_then(|v| v.as_u64())
            .ok_or("missing required parameter `seed`")?;
        let ckpt_dir = self.root.join("ComfyUI").join("models").join("checkpoints");
        if !ckpt_dir.join(ckpt).is_file() {
            return Err(format!(
                "checkpoint not found: {} — still downloading?",
                ckpt_dir.join(ckpt).display()
            ));
        }
        // Templates may chain LoraLoader — fail before submission when the
        // LoRA file is absent (same fail-early contract as the checkpoint).
        if let Some(lora) = params.get("lora_name").and_then(|v| v.as_str()) {
            let lora_dir = self.root.join("ComfyUI").join("models").join("loras");
            if !lora_dir.join(lora).is_file() {
                return Err(format!("LoRA not found: {}", lora_dir.join(lora).display()));
            }
        }
        // Reference img2img: upload the local file and swap the path for the
        // name ComfyUI assigned — LoadImage's `image` input must match the
        // upload response exactly (name + subfolder prefix).
        if let Some(path) = reference_path {
            let name = self.upload_reference(&path).await?;
            params.insert("reference_image".into(), serde_json::json!(name));
        }

        // Render fails closed: any unresolved placeholder or unknown param
        // errors out here, before the HTTP call below.
        let workflow = template.render(params)?;

        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(30))
            .build()
            .map_err(|e| format!("client build failed: {e}"))?;

        let resp = client
            .post(format!("{}/prompt", self.base_url()))
            .json(&serde_json::json!({"prompt": workflow, "client_id": client_id}))
            .send()
            .await
            .map_err(|e| format!("POST /prompt failed: {e} — ComfyUI running?"))?;
        let status = resp.status();
        if !status.is_success() {
            // ComfyUI returns 400 with node_errors for invalid graphs — keep it.
            let body = resp.text().await.unwrap_or_default();
            return Err(format!("POST /prompt HTTP {status} — {body}"));
        }
        let prompt_id = resp
            .json::<serde_json::Value>()
            .await
            .map_err(|e| format!("bad /prompt response: {e}"))?
            .get("prompt_id")
            .and_then(|v| v.as_str())
            .ok_or("missing prompt_id")?
            .to_string();

        // Poll /history until the job reports completed (first SDXL run includes model load).
        let deadline = std::time::Instant::now() + Duration::from_secs(600);
        loop {
            if std::time::Instant::now() >= deadline {
                return Err("generation timed out (600s)".to_string());
            }
            tokio::time::sleep(Duration::from_millis(1500)).await;
            let hist = match client
                .get(format!("{}/history/{}", self.base_url(), prompt_id))
                .send()
                .await
            {
                Ok(r) if r.status().is_success() => {
                    r.json::<serde_json::Value>().await.unwrap_or(serde_json::Value::Null)
                }
                _ => continue,
            };
            let Some(entry) = hist.get(&prompt_id) else { continue };
            if !entry.pointer("/status/completed").and_then(|v| v.as_bool()).unwrap_or(false) {
                continue;
            }
            if entry.pointer("/status/status_str").and_then(|v| v.as_str()) == Some("error") {
                return Err(format!("generation error: {entry}"));
            }
            // First image across all output nodes — node ids are template
            // details, not something the polling layer should know.
            let img = entry
                .get("outputs")
                .and_then(|o| o.as_object())
                .and_then(|outputs| {
                    outputs.values().find_map(|out| {
                        out.get("images")?.as_array()?.first().cloned()
                    })
                })
                .ok_or("job completed but no image in outputs")?;
            let filename = img
                .get("filename")
                .and_then(|v| v.as_str())
                .ok_or("missing filename")?
                .to_string();
            let subfolder = img.get("subfolder").and_then(|v| v.as_str()).unwrap_or("");
            let ftype = img.get("type").and_then(|v| v.as_str()).unwrap_or("output");
            let bytes = client
                .get(format!("{}/view", self.base_url()))
                .query(&[("filename", filename.as_str()), ("subfolder", subfolder), ("type", ftype)])
                .send()
                .await
                .map_err(|e| format!("GET /view failed: {e}"))?
                .bytes()
                .await
                .map_err(|e| format!("read image failed: {e}"))?;
            use base64::Engine;
            let b64 = base64::engine::general_purpose::STANDARD.encode(&bytes);
            return Ok(GenResult {
                image_data_url: format!("data:image/png;base64,{b64}"),
                filename,
                seed,
                params: serde_json::Value::Object(params.clone()),
            });
        }
    }
}

/// Nanotime-derived fallback seed used when the caller leaves it blank.
pub fn random_seed() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos() as u64
        % 4_294_967_295
}

/// ComfyUI LoadImage's `image` input expects "subfolder/name" when the
/// upload landed in a subfolder; an empty subfolder means the bare name.
pub fn loadimage_name(name: &str, subfolder: &str) -> String {
    if subfolder.is_empty() {
        name.to_string()
    } else {
        format!("{subfolder}/{name}")
    }
}

impl ComfyManager {
    /// Upload a local reference image to ComfyUI's input dir and return the
    /// exact value LoadImage's `image` input expects. Extension is preserved —
    /// ComfyUI decodes by content, but the name must stay consistent.
    pub async fn upload_reference(&self, path: &str) -> Result<String, String> {
        let bytes = std::fs::read(path)
            .map_err(|e| format!("reference file unreadable: {path}: {e}"))?;
        let raw_ext = std::path::Path::new(path)
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("png");
        let mut ext: String = raw_ext
            .chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .take(6)
            .collect();
        ext = ext.to_lowercase();
        if ext.is_empty() {
            ext = "png".to_string();
        }
        let name = format!("assetsmith-ref-{}.{}", uuid::Uuid::new_v4(), ext);

        let form = reqwest::multipart::Form::new()
            .text("overwrite", "true")
            .text("type", "input")
            .part(
                "image",
                reqwest::multipart::Part::bytes(bytes).file_name(name.clone()),
            );
        let resp = reqwest::Client::builder()
            .timeout(Duration::from_secs(60))
            .build()
            .map_err(|e| format!("client build failed: {e}"))?
            .post(format!("{}/upload/image", self.base_url()))
            .multipart(form)
            .send()
            .await
            .map_err(|e| format!("POST /upload/image failed: {e} — ComfyUI running?"))?;
        let status = resp.status();
        if !status.is_success() {
            let body = resp.text().await.unwrap_or_default();
            return Err(format!("POST /upload/image HTTP {status} — {body}"));
        }
        let body: serde_json::Value = resp
            .json()
            .await
            .map_err(|e| format!("bad /upload/image response: {e}"))?;
        let name = body
            .get("name")
            .and_then(|v| v.as_str())
            .ok_or_else(|| format!("upload response missing name: {body}"))?
            .to_string();
        let subfolder = body.get("subfolder").and_then(|v| v.as_str()).unwrap_or("");
        Ok(loadimage_name(&name, subfolder))
    }
}

pub fn list_gpus() -> Result<Vec<GpuInfo>, String> {
    let mut cmd = Command::new("nvidia-smi");
    cmd.args(["--query-gpu=index,name,memory.total", "--format=csv,noheader,nounits"]);
    hide_console(&mut cmd);
    let out = cmd.output().map_err(|e| format!("nvidia-smi failed: {e}"))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let mut gpus = Vec::new();
    for line in text.lines().filter(|l| !l.trim().is_empty()) {
        let parts: Vec<&str> = line.split(',').map(|p| p.trim()).collect();
        if parts.len() < 3 {
            continue;
        }
        gpus.push(GpuInfo {
            index: parts[0].parse().map_err(|_| format!("bad index: {:?}", parts[0]))?,
            name: parts[1].to_string(),
            vram_mb: parts[2].parse().map_err(|_| format!("bad vram: {:?}", parts[2]))?,
        });
    }
    Ok(gpus)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loadimage_name_composes_subfolder_prefix() {
        assert_eq!(loadimage_name("a.png", ""), "a.png");
        assert_eq!(loadimage_name("a.png", "assetsmith"), "assetsmith/a.png");
    }

    #[test]
    fn reference_path_missing_file_fails_fast() {
        // Synchronous part of the contract: unreadable reference must never
        // reach the upload stage as a silent empty payload.
        let mgr = ComfyManager::default();
        let err = tokio::runtime::Runtime::new()
            .unwrap()
            .block_on(mgr.upload_reference(r"Z:\definitely\missing.png"))
            .unwrap_err();
        assert!(err.contains("reference file unreadable"), "{err}");
    }
}
