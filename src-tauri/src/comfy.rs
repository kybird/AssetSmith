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
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::{AppHandle, Emitter};

const DEFAULT_RUNTIME_ROOT: &str = r"D:\Project\ComfyUI\ComfyUI-Easy-Install";
const DEFAULT_PORT: u16 = 8188;
const STARTUP_TIMEOUT_SECS: u64 = 120;
const POLL_INTERVAL_MS: u64 = 2_000;
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
pub const DEFAULT_CHECKPOINT: &str = "sd_xl_base_1.0.safetensors";
pub const DEFAULT_LORA: &str = "pixel-art-xl.safetensors";
/// T4 세트 — klein base 4B + 4walk LoRA (Apache-2.0, HF svntax-dev).
/// distilled는 4walk LoRA 품질을 파괴한다(README 명시) — base만 사용.
pub const DEFAULT_KLEIN_BASE: &str = "flux-2-klein-base-4b.safetensors";
pub const DEFAULT_LORA_4WALK: &str = "pixel_4walk_small_flux2_klein_base_4b_v1.safetensors";
pub const DEFAULT_CLIP_QWEN: &str = "qwen_3_4b.safetensors";
pub const DEFAULT_VAE_FLUX2: &str = "flux2-vae.safetensors";
/// T4 방향 정지 본대 체크포인트 — hassaku XL Illustrious v3.0(SDXL 계열,
/// misri/hassakuXLIllustrious_v30, HF 비게이트 6,938,040,448B). 카드 '방향 4장
/// 고해상도'(2026-12-12) 지시: 방향 시트를 기본 한 장급 1024²로 굽는 모델.
/// 실증: docs/reference/research/2026-12-12-rigpose-trial.md §9 — 같은 체크포인트가
/// 832×1216에서 6/6 일관성(hassaku+DiffControlNetLoader). T1/T3·타일 경로의
/// DEFAULT_CHECKPOINT(sd_xl_base)는 무변경 — 이 상수는 t4 방향 전용이다.
pub const DEFAULT_CHECKPOINT_ILLUSTRIOUS: &str = "hassakuXLIllustrious_v30.safetensors";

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

/// Maximum 2 retries after the initial attempt (plan §3.2 — 3 attempts total,
/// then the generation is parked as `held`). sprite-gen's max-passes 3 is a
/// reference value only; the plan's max 2 wins here (card note).
pub const MAX_RETRIES: u32 = 2;

/// 크래시 자동 재기동 상한 — 작업(generate() 호출)당 1회(계획 §6 M4 카드 ③:
/// 무한 재기동 금지). 재기동 대기 시간의 상한은 start() 의
/// STARTUP_TIMEOUT_SECS(120s) 이 그대로 적용된다 — 대기 시계와 재시도 시계는
/// 분리돼 있어 재기동 대기가 다음 시도의 600s 폴링 상한을 소모하지 않는다.
pub const CRASH_RESTARTS_PER_TASK: u32 = 1;

/// 크래시 자동 재기동 시도의 결과 — 기록·UI 알림·테스트 단언의 증거
/// (조용한 복구 금지, 카드 ④).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RestartOutcome {
    /// 서버가 살아 있었다 — 이 실패의 원인은 서버 밖(타임아웃 등). 재기동
    /// 대상이 아니므로 시도하지 않고 작업의 재기동 예산도 소모하지 않는다.
    ServerAlive,
    /// 앱이 직접 띄운 인스턴스였다 — 좀비 pid 정리 후 재기동해 준비 완료.
    Restarted { pid: u32 },
    /// 재기동을 시도했지만 준비 상한(STARTUP_TIMEOUT_SECS) 내에 뜨지 않았다.
    /// 이후 재시도는 죽은 서버를 향해 진행되어 정직하게 held 로 끝난다.
    RestartFailed(String),
    /// 사용자가 따로 띄운 인스턴스(attach)였다 — 소유하지 않은 프로세스다.
    /// 정책: 함부로 재기동하지 않는다(stop() 이 남의 인스턴스를 죽이지 않는
    /// 것과 같은 계약). 실패는 재시도→held 로 이어진다.
    NotOwned,
}

/// Internal failure taxonomy — the retry/non-retry bifurcation as a type.
#[derive(Debug, Clone)]
#[allow(dead_code)] // prompt_id is serialized evidence, never read Rust-side
pub(crate) enum GenFail {
    /// Pre-submission rejection (template render, missing checkpoint/LoRA,
    /// unreadable reference, graph rejected 4xx). Deterministic — retrying
    /// reproduces it, so it holds immediately.
    Fatal(String),
    /// Runtime failure (transport, queue, execution error, timeout). A fresh
    /// seed may succeed — retry.
    Retryable {
        message: String,
        /// Set when a job was already queued; evidence for post-mortem.
        prompt_id: Option<String>,
    },
}

impl GenFail {
    pub(crate) fn message(&self) -> &str {
        match self {
            GenFail::Fatal(m) => m,
            GenFail::Retryable { message, .. } => message,
        }
    }
}

/// Structured terminal state of a generation that did not produce an image.
/// `held` = retryable failures exhausted MAX_RETRIES (Review screen will pick
/// these up in M2; until then the UI shows this object verbatim). `failed` =
/// rejected before submission. The seed history is the evidence record — a
/// failed attempt must leave nothing else behind ("실패는 아무것도 남기지
/// 않는다"), and every retry branch is named through `kind` + this struct.
#[derive(Debug, Clone, Serialize)]
pub struct GenerationError {
    /// "held" (retries exhausted) | "failed" (pre-submission rejection)
    pub status: String,
    /// "retryable_exhausted" | "pre_submission_rejected"
    pub kind: String,
    pub attempts: u32,
    pub last_error: String,
    /// One seed per attempt, in order — each retry refreshed it (raw Case 11:
    /// an identical prompt+seed replays ComfyUI's node cache as instant fake
    /// success, so failed seeds must never be reused).
    pub seeds: Vec<u64>,
    pub message: String,
}

fn trunc(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        format!("{}…", s.chars().take(max).collect::<String>())
    }
}

impl GenerationError {
    /// Pre-submission rejection that never entered the retry loop
    /// (unknown template id, non-object params, introspection failure).
    pub fn rejected(message: impl Into<String>) -> Self {
        let m = message.into();
        GenerationError {
            status: "failed".into(),
            kind: "pre_submission_rejected".into(),
            attempts: 0,
            last_error: m.clone(),
            seeds: Vec::new(),
            message: format!("제출 전 거부(재시도 불가): {m}"),
        }
    }
}

/// Bounded retry loop (card: 생성 재시도 정책). Attempt 1 runs with
/// `initial_seed`; every retry refreshes the seed. Fatal failures hold
/// immediately; retryable failures hold after `max_retries`.
pub(crate) async fn run_with_retry<F, Fut>(
    initial_seed: u64,
    max_retries: u32,
    mut attempt: F,
) -> Result<GenResult, GenerationError>
where
    F: FnMut(u64) -> Fut,
    Fut: std::future::Future<Output = Result<GenResult, GenFail>>,
{
    let mut seeds = vec![initial_seed];
    let mut retries_done = 0u32;
    loop {
        let seed = *seeds.last().expect("seed history is never empty");
        match attempt(seed).await {
            Ok(result) => return Ok(result),
            Err(fail) => {
                let message = fail.message().to_string();
                match fail {
                    GenFail::Fatal(_) => {
                        return Err(GenerationError {
                            status: "failed".into(),
                            kind: "pre_submission_rejected".into(),
                            attempts: seeds.len() as u32,
                            last_error: message.clone(),
                            seeds: seeds.clone(),
                            message: format!("제출 전 거부(재시도 불가): {message}"),
                        });
                    }
                    GenFail::Retryable { .. } if retries_done >= max_retries => {
                        return Err(GenerationError {
                            status: "held".into(),
                            kind: "retryable_exhausted".into(),
                            attempts: seeds.len() as u32,
                            last_error: message.clone(),
                            seeds: seeds.clone(),
                            message: format!(
                                "생성 보류: {max_retries}회 재시도 후에도 실패 — 마지막 오류: {message}"
                            ),
                        });
                    }
                    GenFail::Retryable { .. } => {
                        retries_done += 1;
                        let fresh = random_seed();
                        eprintln!(
                            "assetsmith: retry {retries_done}/{max_retries} after failure ({message}) — fresh seed {fresh}"
                        );
                        seeds.push(fresh);
                    }
                }
            }
        }
    }
}

/// 재기동 사실의 UI 알림 — 기존 comfy-progress 이벤트를 재사용한다(프론트
/// 변경 없음). kind 는 ws_closed: 진행 줄의 기존 문구 "연결이 닫혔다 — 결과를
/// 기다리는 중" 이 재기동 대기 중의 실제 상태와 일치하고, 재기동되면 다음
/// 시도의 execution_start 가 이어진다. 원문 진단은 message 에 실린다.
/// 툴바의 ComfyUI 상태 배지는 기존 3초 comfy_status 폴링이 사망→복구를
/// 그대로 반영한다. 상세 기록은 restart_after_crash 의 eprintln 이 담당.
fn notify_restart<R: tauri::Runtime>(app: &AppHandle<R>, outcome: &RestartOutcome) {
    let message = match outcome {
        RestartOutcome::ServerAlive => return, // 알림 대상 아님 — 재기동하지 않았다
        RestartOutcome::Restarted { pid } => {
            format!("server crashed — auto-restarted (pid {pid}), task resumes on retry")
        }
        RestartOutcome::RestartFailed(reason) => {
            format!("server crashed — auto-restart failed: {reason}")
        }
        RestartOutcome::NotOwned => {
            "server crashed — attached instance is not auto-restarted (user-started ComfyUI)".into()
        }
    };
    let _ = app.emit(
        progress::EVENT_NAME,
        progress::ProgressEvent {
            kind: "ws_closed".into(),
            node: None,
            value: None,
            max: None,
            prompt_id: None,
            message: Some(message),
        },
    );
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

    /// M4 크래시 자동 재기동 — 서버 사망(연결 거부)이 확인된 지점에서만 불린다.
    /// 사망 판정은 객관적 프로브(/system_stats 전송 실패)로 하며, 살아 있는
    /// 서버(원인이 서버 밖인 실패 — 타임아웃 등)는 재기동하지 않는다(카드 ③:
    /// 재기동해도 소용없는 원인은 Fatal 그대로). 앱이 직접 띄운 인스턴스만
    /// 재기동한다 — 좀비 pid(포트는 닫혔는데 pid 가 살아 있음)는 stop() 의
    /// taskkill /T /F 계약을 재사용해 정리하고 start()(attach 우선·준비 상한
    /// STARTUP_TIMEOUT_SECS)로 다시 띄운다. attach(사용자 인스턴스)는 소유하지
    /// 않은 프로세스다 — 재기동하지 않고 NotOwned 로 사실만 기록한다(정책).
    /// 모든 분기가 eprintln 로 기록된다 — 조용한 복구 금지(카드 ④).
    pub async fn restart_after_crash(&self) -> RestartOutcome {
        if self.status().await.reachable {
            eprintln!("assetsmith: comfy failure with server alive — no restart (cause is outside the server)");
            return RestartOutcome::ServerAlive;
        }
        let owned = self.child_pid.lock().unwrap().is_some();
        if !owned {
            eprintln!(
                "assetsmith: comfy crash detected — attached instance, not ours to restart (policy: user-started ComfyUI is never auto-restarted)"
            );
            return RestartOutcome::NotOwned;
        }
        // 좀비 정리 — 이미 죽은 pid 의 taskkill 은 실패가 정상이므로 결과는
        // 기록만 하고 진행한다.
        if let Err(e) = self.stop() {
            eprintln!("assetsmith: comfy zombie cleanup skipped: {e}");
        }
        eprintln!("assetsmith: comfy crash detected — auto-restarting (app-spawned instance)");
        match self.start().await {
            Ok(_) => {
                let pid = self.child_pid.lock().unwrap().unwrap_or(0);
                eprintln!("assetsmith: comfy restarted and ready (pid {pid}) — task will resume on the next retry");
                RestartOutcome::Restarted { pid }
            }
            Err(e) => {
                eprintln!("assetsmith: comfy restart failed within the startup bound: {e}");
                RestartOutcome::RestartFailed(e)
            }
        }
    }
}

impl ComfyManager {
    /// Render a workflow template with `params`, queue it, and stream WS
    /// progress events to the frontend while it runs. Returns the finished
    /// PNG as a data URL, or a structured `GenerationError` (held/failed)
    /// once the bounded retry policy is exhausted. Missing/un-substitutable
    /// parameters are rejected by the renderer before anything is submitted.
    /// `reference_path` (a local file) is uploaded to ComfyUI input first —
    /// T3's reference variant consumes it via LoadImage.
    pub async fn generate<R: tauri::Runtime>(
        &self,
        template: TemplateKind,
        params: Map<String, serde_json::Value>,
        app: AppHandle<R>,
        reference_path: Option<String>,
    ) -> Result<GenResult, GenerationError> {
        let initial_seed = params
            .get("seed")
            .and_then(|v| v.as_u64())
            .unwrap_or_else(random_seed);
        // M4 크래시 자동 재기동 예산 — 작업당 CRASH_RESTARTS_PER_TASK(1) 회.
        // ServerAlive 는 시도가 아니므로 예산을 소모하지 않는다(이후 시도에서
        // 실제 사망을 볼 수 있다). 클로저는 한 작업 안에서 순차 호출되므로
        // 읽기→증가 사이 경합은 없다.
        let restarts_done = Arc::new(AtomicU32::new(0));
        run_with_retry(initial_seed, MAX_RETRIES, move |seed| {
            let mut params = params.clone();
            params.insert("seed".into(), serde_json::json!(seed));
            // A fresh session id per attempt: POST /prompt's `client_id` and
            // the WS subscription's `clientId` must be the same value or the
            // progress events for this job are filtered away server-side.
            let client_id = format!("assetsmith-{}", uuid::Uuid::new_v4());
            // Subscribe before the POST so execution_start is not missed.
            let ws = tokio::spawn(progress::stream_until_done(
                app.clone(),
                self.port,
                client_id.clone(),
            ));
            let reference = reference_path.clone();
            let notice_app = app.clone();
            let restarts_done = restarts_done.clone();
            async move {
                let result = self
                    .generate_inner(template, &mut params, &client_id, reference)
                    .await;
                // M4 크래시 자동 재기동 — Retryable 실패 뒤에만, 그리고 서버가
                // 실제로 죽어 있을 때만(객관적 프로브). run_with_retry 본문의
                // 재시도 횟수·시드 갱신 계약은 그대로다(카드: 최소 변경).
                if result.is_err() && restarts_done.load(Ordering::SeqCst) < CRASH_RESTARTS_PER_TASK {
                    let outcome = self.restart_after_crash().await;
                    if !matches!(outcome, RestartOutcome::ServerAlive) {
                        // 시도(또는 정책 판정)가 1회분 — 예산 소진, 무한 재기동 금지.
                        restarts_done.fetch_add(1, Ordering::SeqCst);
                        notify_restart(&notice_app, &outcome);
                    }
                }
                // Per-attempt teardown ("실패는 아무것도 남기지 않는다"): the
                // failed attempt's WS subscription and seed die with it — no
                // app-side artifact survives into the next attempt that a
                // later attempt could mistake for success. (ComfyUI-side
                // output files are server territory, not ours.)
                ws.abort();
                result
            }
        })
        .await
    }

    async fn generate_inner(
        &self,
        template: TemplateKind,
        params: &mut Map<String, serde_json::Value>,
        client_id: &str,
        reference_path: Option<String>,
    ) -> Result<GenResult, GenFail> {
        let ckpt = params
            .get("ckpt_name")
            .and_then(|v| v.as_str())
            .ok_or_else(|| GenFail::Fatal("missing required parameter `ckpt_name`".into()))?;
        let seed = params
            .get("seed")
            .and_then(|v| v.as_u64())
            .ok_or_else(|| GenFail::Fatal("missing required parameter `seed`".into()))?;
        let ckpt_dir = self.root.join("ComfyUI").join("models").join("checkpoints");
        let unet_dir = self.root.join("ComfyUI").join("models").join("diffusion_models");
        // UNETLoader 템플릿(T4 — klein base)은 diffusion_models/를 본다 —
        // 체크포인트 체인과 diffusion-model 체인은 로더가 다르다. 둘 중 하나에
        // 있으면 통과, 없으면 두 경로를 모두 밝혀 실패한다.
        if !ckpt_dir.join(ckpt).is_file() && !unet_dir.join(ckpt).is_file() {
            return Err(GenFail::Fatal(format!(
                "checkpoint not found: {} (또는 {}) — still downloading?",
                ckpt_dir.join(ckpt).display(),
                unet_dir.join(ckpt).display()
            )));
        }
        // Templates may chain LoraLoader — fail before submission when the
        // LoRA file is absent (same fail-early contract as the checkpoint).
        if let Some(lora) = params.get("lora_name").and_then(|v| v.as_str()) {
            let lora_dir = self.root.join("ComfyUI").join("models").join("loras");
            if !lora_dir.join(lora).is_file() {
                return Err(GenFail::Fatal(format!(
                    "LoRA not found: {}",
                    lora_dir.join(lora).display()
                )));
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
        // errors out here, before the HTTP call below. Deterministic —
        // retrying would reproduce it, so it is Fatal.
        let workflow = template
            .render(params)
            .map_err(|e| GenFail::Fatal(e))?;

        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(30))
            .build()
            .map_err(|e| GenFail::Retryable {
                message: format!("client build failed: {e}"),
                prompt_id: None,
            })?;

        let resp = client
            .post(format!("{}/prompt", self.base_url()))
            .json(&serde_json::json!({"prompt": workflow, "client_id": client_id}))
            .send()
            .await
            .map_err(|e| GenFail::Retryable {
                message: format!("POST /prompt failed: {e} — ComfyUI running?"),
                prompt_id: None,
            })?;
        let status = resp.status();
        if !status.is_success() {
            // ComfyUI returns 400 with node_errors for invalid graphs — keep it.
            let body = resp.text().await.unwrap_or_default();
            let detail = trunc(&format!("POST /prompt HTTP {status} — {body}"), 500);
            // 4xx = the graph itself was rejected (deterministic → Fatal);
            // 5xx = server-side trouble that may recover (→ retryable).
            return Err(if (400..500).contains(&status.as_u16()) {
                GenFail::Fatal(detail)
            } else {
                GenFail::Retryable {
                    message: detail,
                    prompt_id: None,
                }
            });
        }
        let prompt_id = resp
            .json::<serde_json::Value>()
            .await
            .map_err(|e| GenFail::Retryable {
                message: format!("bad /prompt response: {e}"),
                prompt_id: None,
            })?
            .get("prompt_id")
            .and_then(|v| v.as_str())
            .ok_or_else(|| GenFail::Retryable {
                message: "missing prompt_id".into(),
                prompt_id: None,
            })?
            .to_string();

        // Poll /history until the job reports completed (first SDXL run includes model load).
        // A dead server produces consecutive transport failures — bail out
        // early instead of burning the full 600s deadline on a corpse.
        let deadline = std::time::Instant::now() + Duration::from_secs(600);
        let mut consecutive_fail = 0u32;
        const MAX_CONSECUTIVE_POLL_FAILURES: u32 = 20; // ~30s at the 1.5s cadence
        let poll_dead = |message: String, consecutive_fail: u32| -> Option<GenFail> {
            (consecutive_fail >= MAX_CONSECUTIVE_POLL_FAILURES).then(|| GenFail::Retryable {
                message: format!(
                    "history poll: {consecutive_fail} consecutive failures ({message})"
                ),
                prompt_id: Some(prompt_id.clone()),
            })
        };
        loop {
            if std::time::Instant::now() >= deadline {
                return Err(GenFail::Retryable {
                    message: "generation timed out (600s)".into(),
                    prompt_id: Some(prompt_id.clone()),
                });
            }
            tokio::time::sleep(Duration::from_millis(1500)).await;
            let hist = match client
                .get(format!("{}/history/{}", self.base_url(), prompt_id))
                .send()
                .await
            {
                Ok(r) if r.status().is_success() => match r.json::<serde_json::Value>().await {
                    Ok(v) => {
                        consecutive_fail = 0;
                        v
                    }
                    Err(e) => {
                        consecutive_fail += 1;
                        if let Some(f) = poll_dead(e.to_string(), consecutive_fail) {
                            return Err(f);
                        }
                        continue;
                    }
                },
                Ok(r) => {
                    consecutive_fail += 1;
                    if let Some(f) = poll_dead(format!("HTTP {}", r.status()), consecutive_fail) {
                        return Err(f);
                    }
                    continue;
                }
                Err(e) => {
                    consecutive_fail += 1;
                    if let Some(f) = poll_dead(e.to_string(), consecutive_fail) {
                        return Err(f);
                    }
                    continue;
                }
            };
            let Some(entry) = hist.get(&prompt_id) else { continue };
            if !entry.pointer("/status/completed").and_then(|v| v.as_bool()).unwrap_or(false) {
                continue;
            }
            if entry.pointer("/status/status_str").and_then(|v| v.as_str()) == Some("error") {
                return Err(GenFail::Retryable {
                    message: format!("generation error: {}", trunc(&entry.to_string(), 500)),
                    prompt_id: Some(prompt_id.clone()),
                });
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
                .ok_or_else(|| {
                    GenFail::Fatal("job completed but no image in outputs".into())
                })?;
            let filename = img
                .get("filename")
                .and_then(|v| v.as_str())
                .ok_or_else(|| GenFail::Fatal("missing filename".into()))?
                .to_string();
            let subfolder = img.get("subfolder").and_then(|v| v.as_str()).unwrap_or("");
            let ftype = img.get("type").and_then(|v| v.as_str()).unwrap_or("output");
            let bytes = client
                .get(format!("{}/view", self.base_url()))
                .query(&[("filename", filename.as_str()), ("subfolder", subfolder), ("type", ftype)])
                .send()
                .await
                .map_err(|e| GenFail::Retryable {
                    message: format!("GET /view failed: {e}"),
                    prompt_id: Some(prompt_id.clone()),
                })?
                .bytes()
                .await
                .map_err(|e| GenFail::Retryable {
                    message: format!("read image failed: {e}"),
                    prompt_id: Some(prompt_id.clone()),
                })?;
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
    pub async fn upload_reference(&self, path: &str) -> Result<String, GenFail> {
        let bytes = std::fs::read(path)
            .map_err(|e| GenFail::Fatal(format!("reference file unreadable: {path}: {e}")))?;
        let raw_ext = std::path::Path::new(path)
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("png");
        self.upload_reference_bytes(&bytes, raw_ext).await
    }

    /// In-memory reference upload (T4 2단계: 앵커 컷을 스테이지2 참조로).
    /// 파일 경로 없이 바이트를 ComfyUI input으로 올린다 — LoadImage 이름 반환은
    /// upload_reference와 같은 계약.
    pub async fn upload_reference_bytes(
        &self,
        bytes: &[u8],
        ext_hint: &str,
    ) -> Result<String, GenFail> {
        let mut ext: String = ext_hint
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
                reqwest::multipart::Part::bytes(bytes.to_vec()).file_name(name.clone()),
            );
        let resp = reqwest::Client::builder()
            .timeout(Duration::from_secs(60))
            .build()
            .map_err(|e| GenFail::Retryable {
                message: format!("client build failed: {e}"),
                prompt_id: None,
            })?
            .post(format!("{}/upload/image", self.base_url()))
            .multipart(form)
            .send()
            .await
            .map_err(|e| GenFail::Retryable {
                message: format!("POST /upload/image failed: {e} — ComfyUI running?"),
                prompt_id: None,
            })?;
        let status = resp.status();
        if !status.is_success() {
            let body = resp.text().await.unwrap_or_default();
            return Err(GenFail::Retryable {
                message: format!("POST /upload/image HTTP {status} — {}", trunc(&body, 300)),
                prompt_id: None,
            });
        }
        let body: serde_json::Value = resp.json().await.map_err(|e| GenFail::Retryable {
            message: format!("bad /upload/image response: {e}"),
            prompt_id: None,
        })?;
        let name = body
            .get("name")
            .and_then(|v| v.as_str())
            .ok_or_else(|| {
                GenFail::Retryable {
                    message: format!("upload response missing name: {}", trunc(&body.to_string(), 300)),
                    prompt_id: None,
                }
            })?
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
    use std::sync::{Arc, Mutex};

    #[test]
    fn loadimage_name_composes_subfolder_prefix() {
        assert_eq!(loadimage_name("a.png", ""), "a.png");
        assert_eq!(loadimage_name("a.png", "assetsmith"), "assetsmith/a.png");
    }

    #[test]
    fn reference_path_missing_file_fails_fast_as_fatal() {
        // Synchronous part of the contract: unreadable reference must never
        // reach the upload stage as a silent empty payload — and it is
        // deterministic, so the retry policy must treat it as Fatal.
        let mgr = ComfyManager::default();
        let err = tokio::runtime::Runtime::new()
            .unwrap()
            .block_on(mgr.upload_reference(r"Z:\definitely\missing.png"))
            .unwrap_err();
        match err {
            GenFail::Fatal(m) => assert!(m.contains("reference file unreadable"), "{m}"),
            other => panic!("missing file must be Fatal, got {other:?}"),
        }
    }

    fn ok_result(seed: u64) -> Result<GenResult, GenFail> {
        Ok(GenResult {
            image_data_url: format!("data:image/png;base64,placeholder-{seed}"),
            filename: "out.png".into(),
            seed,
            params: serde_json::Value::Null,
        })
    }

    fn retryable(msg: &str) -> Result<GenResult, GenFail> {
        Err(GenFail::Retryable {
            message: msg.into(),
            prompt_id: None,
        })
    }

    #[tokio::test]
    async fn retries_twice_then_succeeds_with_fresh_seeds() {
        // AC#1: two retryable failures then success — 3 attempts, and the
        // seed must refresh on every retry (Case 11: same seed replays the
        // node cache as instant fake success).
        let script: Arc<Mutex<Vec<Result<GenResult, GenFail>>>> =
            Arc::new(Mutex::new(vec![retryable("boom1"), retryable("boom2")]));
        let seeds: Arc<Mutex<Vec<u64>>> = Arc::new(Mutex::new(Vec::new()));
        let s2 = seeds.clone();
        let result = run_with_retry(100, MAX_RETRIES, move |seed| {
            let script = script.clone();
            let seeds = s2.clone();
            async move {
                seeds.lock().unwrap().push(seed);
                let mut q = script.lock().unwrap();
                match q.pop() {
                    Some(next) => next,
                    None => ok_result(seed),
                }
            }
        })
        .await
        .expect("third attempt must succeed");
        let history = seeds.lock().unwrap().clone();
        assert_eq!(history.len(), 3, "1 initial + 2 retries");
        assert_ne!(history[0], history[1]);
        assert_ne!(history[1], history[2]);
        assert_eq!(result.seed, history[2], "reported seed is the successful one");
    }

    #[tokio::test]
    async fn exhausted_retries_yield_held_with_evidence() {
        let seeds: Arc<Mutex<Vec<u64>>> = Arc::new(Mutex::new(Vec::new()));
        let s2 = seeds.clone();
        let err = run_with_retry(7, MAX_RETRIES, move |seed| {
            let seeds = s2.clone();
            async move {
                seeds.lock().unwrap().push(seed);
                retryable("stuck")
            }
        })
        .await
        .unwrap_err();
        assert_eq!(err.status, "held", "exhausted retryables must hold");
        assert_eq!(err.kind, "retryable_exhausted");
        assert_eq!(err.attempts, 3, "1 initial + MAX_RETRIES(2)");
        assert_eq!(err.seeds[0], 7, "initial seed preserved in evidence");
        assert_eq!(err.seeds.len(), 3);
        assert_ne!(err.seeds[1], err.seeds[0]);
        assert_ne!(err.seeds[2], err.seeds[1]);
        assert!(err.last_error.contains("stuck"), "last error is the evidence");
        assert!(err.message.contains("보류"));
    }

    #[tokio::test]
    async fn fatal_fails_immediately_without_retry() {
        let calls: Arc<Mutex<u32>> = Arc::new(Mutex::new(0));
        let c2 = calls.clone();
        let err = run_with_retry(1, MAX_RETRIES, move |_seed| {
            let calls = c2.clone();
            async move {
                *calls.lock().unwrap() += 1;
                Err(GenFail::Fatal("bad template".into()))
            }
        })
        .await
        .unwrap_err();
        assert_eq!(err.status, "failed", "fatal must not be retried");
        assert_eq!(err.kind, "pre_submission_rejected");
        assert_eq!(err.attempts, 1);
        assert_eq!(*calls.lock().unwrap(), 1, "attempt closure called exactly once");
        assert!(err.last_error.contains("bad template"));
    }

    #[tokio::test]
    async fn fatal_after_retryable_stops_retrying() {
        let calls: Arc<Mutex<u32>> = Arc::new(Mutex::new(0));
        let attempt_no: Arc<Mutex<u32>> = Arc::new(Mutex::new(0));
        let c2 = calls.clone();
        let a2 = attempt_no.clone();
        let err = run_with_retry(5, MAX_RETRIES, move |seed| {
            let calls = c2.clone();
            let attempt_no = a2.clone();
            async move {
                *calls.lock().unwrap() += 1;
                let n = *attempt_no.lock().unwrap();
                *attempt_no.lock().unwrap() += 1;
                let outcome = if n == 0 {
                    retryable("transient")
                } else {
                    Err(GenFail::Fatal("deterministic now".into()))
                };
                match outcome {
                    Ok(r) => Ok(r),
                    Err(f) => {
                        let _ = seed; // seed is refreshed on the retryable path
                        Err(f)
                    }
                }
            }
        })
        .await
        .unwrap_err();
        assert_eq!(err.status, "failed", "fatal ends the loop immediately");
        assert_eq!(*calls.lock().unwrap(), 2, "no attempts after a fatal");
        assert_eq!(err.attempts, 2);
    }

    // ── M4 크래시 자동 재기동 — 정책 단위 시험(외부 프로세스 부작용 없음) ──

    /// 닫힌 포트(127.0.0.1:1 — 연결 거부 즉시 반환) + 존재할 수 없는 런타임
    /// 경로 — 재기동 시도가 상한 안에서 정직하게 실패하는 것을 증명하는 안전장치.
    /// pid 는 살아 있을 수 없는 값(Windows 의 pid 할당 범위 밖).
    fn manager_that_cannot_start(spawned: bool) -> ComfyManager {
        ComfyManager {
            root: PathBuf::from(r"Z:\assetsmith-test-nonexistent"),
            port: 1,
            use_sage_attention: false,
            child_pid: Mutex::new(spawned.then_some(2_147_483_647)),
        }
    }

    #[tokio::test]
    async fn crash_restart_policy_leaves_attached_instances_alone() {
        // 카드 ② — 사용자가 띄운 인스턴스(attach)는 재기동하지 않는다.
        let mgr = manager_that_cannot_start(false);
        assert_eq!(mgr.restart_after_crash().await, RestartOutcome::NotOwned);
        // child_pid 는 그대로 None — 아무 프로세스도 만지지 않았다.
        assert!(mgr.child_pid.lock().unwrap().is_none());
    }

    #[tokio::test]
    async fn crash_restart_attempt_is_bounded_and_honest_on_failure() {
        // 카드 ①·③ — 소유 인스턴스는 재기동을 시도한다(좀비 정리 → start()).
        // 런타임 경로가 없으면 start() 사전 검사가 즉시 실패한다 — 상한 밖
        // 대기 없이 RestartFailed 로 정직하게 끝난다.
        let mgr = manager_that_cannot_start(true);
        match mgr.restart_after_crash().await {
            RestartOutcome::RestartFailed(reason) => assert!(
                reason.contains("python not found"),
                "bound failure must carry start()'s reason: {reason}"
            ),
            other => panic!("expected RestartFailed, got {other:?}"),
        }
    }

    #[tokio::test]
    async fn crash_restart_probe_spares_live_servers() {
        // 카드 ③ — 서버가 살아 있는 실패(타임아웃·GPU 밖 원인)는 재기동하지
        // 않는다. 환경 적응형 단언: 8188 관측 결과와 분기가 일치해야 한다.
        let mgr = ComfyManager::default();
        let alive = mgr.status().await.reachable;
        assert_eq!(
            mgr.restart_after_crash().await,
            if alive { RestartOutcome::ServerAlive } else { RestartOutcome::NotOwned },
            "probe outcome must match the observed liveness"
        );
    }

    /// Find the ComfyUI PID listening on `port` and taskkill its tree.
    fn kill_comfyui_on_port(port: u16) -> Option<u32> {
        let out = std::process::Command::new("netstat").args(["-ano"]).output().ok()?;
        let text = String::from_utf8_lossy(&out.stdout);
        for line in text.lines() {
            if line.contains(&format!(":{port}")) && line.contains("LISTENING") {
                if let Some(pid) = line.split_whitespace().last() {
                    let _ = std::process::Command::new("taskkill")
                        .args(["/PID", pid, "/T", "/F"])
                        .output();
                    return pid.parse().ok();
                }
            }
        }
        None
    }

    fn t3_kill_params() -> Map<String, serde_json::Value> {
        let mut m = Map::new();
        m.insert("prompt".into(), serde_json::json!("retry kill test master still"));
        m.insert("negative".into(), serde_json::json!("blurry"));
        m.insert("seed".into(), serde_json::json!(random_seed()));
        m.insert("width".into(), serde_json::json!(832u32));
        m.insert("height".into(), serde_json::json!(1216u32));
        m.insert("ckpt_name".into(), serde_json::json!(DEFAULT_CHECKPOINT));
        m
    }

    // AC#1 live evidence — requires ComfyUI on 127.0.0.1:8188 AND KILLS it
    // mid-flight; run LAST (other live tests need a live server).
    // Run: cargo test -- --ignored comfy::tests::live_retry --nocapture
    #[tokio::test]
    #[ignore = "requires a running ComfyUI on 127.0.0.1:8188 and kills it mid-flight"]
    async fn live_retry_holds_when_comfyui_dies_midflight() {
        let mgr = ComfyManager::default();
        let params = t3_kill_params();

        // Attempt 1 in the background; the server dies while it runs.
        let mgr2 = ComfyManager::default();
        let mut p2 = params.clone();
        let job = tokio::spawn(async move {
            mgr2
                .generate_inner(TemplateKind::T3MasterStill, &mut p2, "assetsmith-kill-test", None)
                .await
        });
        tokio::time::sleep(Duration::from_secs(10)).await; // POST done, job executing
        let killed = kill_comfyui_on_port(8188);
        assert!(killed.is_some(), "expected a ComfyUI process listening on 8188");
        println!("[live-retry] killed ComfyUI pid {killed:?} mid-generation");

        let first = job.await.expect("task join");
        match &first {
            Err(GenFail::Retryable { message, .. }) => assert!(
                message.contains("consecutive failures"),
                "server death must surface as unreachable, got: {message}"
            ),
            other => panic!("expected retryable server-death failure, got {other:?}"),
        }
        println!("[live-retry] attempt 1 classified Retryable: {}", first.err().map(|f| f.message().to_string()).unwrap_or_default());

        // The real policy: fresh-seed retries against a still-dead server → held.
        let mgr = Arc::new(mgr);
        let initial_seed = params.get("seed").and_then(|v| v.as_u64()).expect("seed");
        let err = run_with_retry(initial_seed, MAX_RETRIES, move |_seed| {
            let mgr = mgr.clone();
            let mut p = params.clone();
            async move {
                mgr.generate_inner(TemplateKind::T3MasterStill, &mut p, "assetsmith-kill-test", None)
                    .await
            }
        })
        .await
        .unwrap_err();
        assert_eq!(err.status, "held", "exhausted retries must hold: {err:?}");
        assert_eq!(err.attempts, 3, "1 initial + 2 retries");
        assert_eq!(err.seeds.len(), 3);
        assert_ne!(err.seeds[0], err.seeds[1]);
        assert_ne!(err.seeds[1], err.seeds[2]);
        println!(
            "[live-retry] held after {} attempts — last_error={}",
            err.attempts, err.last_error
        );
    }

    // M4 AC#1 라이브 실증 — 앱이 직접 띄운 ComfyUI 를 작업 실행 중에 죽이면
    // (이 시험은 우리 pid 로만 죽인다 — 사용자 인스턴스에 붙어 있으면 시작을
    // 거부한다) 자동 재기동 후 재시도가 이어져 작업이 완료된다.
    // Run: cargo test -- --ignored comfy::tests::live_crash_autorestart --nocapture
    #[tokio::test]
    #[ignore = "spawns and kills its own ComfyUI on 127.0.0.1:8188; cold restart can take minutes"]
    async fn live_crash_autorestart_resumes_task() {
        let app = tauri::test::mock_app();
        let handle = app.handle().clone();
        let mgr = ComfyManager::default();
        let started = mgr.start().await.expect("ComfyUI must start");
        assert!(started.reachable, "start() must end reachable: {started:?}");
        let pid_before = mgr
            .child_pid
            .lock()
            .unwrap()
            .expect("test requires an APP-SPAWNED instance — stop user-started ComfyUI on 8188 first");
        println!("[live-restart] ComfyUI ready — app-spawned pid {pid_before}");

        let mgr = Arc::new(mgr);
        let params = t3_kill_params();
        let job = {
            let mgr = mgr.clone();
            let handle = handle.clone();
            let params = params.clone();
            tokio::spawn(async move {
                mgr.generate(TemplateKind::T3MasterStill, params, handle, None)
                    .await
            })
        };
        // POST 완료·실행 중 타이밍에 우리 pid 로 크래시 시뮬레이션. stop() 을
        // 쓰지 않는다 — pid 소유 기록(child_pid)이 사라지면 재기동 정책이
        // attach 로 오인한다(실제 크래시는 기록을 남긴 채 프로세스만 죽는다).
        tokio::time::sleep(Duration::from_secs(10)).await;
        let kill = Command::new("taskkill")
            .args(["/PID", &pid_before.to_string(), "/T", "/F"])
            .output()
            .expect("taskkill runs");
        assert!(
            kill.status.success(),
            "expected to kill our own pid {pid_before}: {}",
            String::from_utf8_lossy(&kill.stderr)
        );
        println!("[live-restart] killed pid {pid_before} mid-generation — waiting for auto-restart");

        let ok = job
            .await
            .expect("task join")
            .expect("task must resume on the auto-restarted server and complete");
        println!("[live-restart] task resumed and completed — seed {}", ok.seed);

        // 재기동의 객관적 증거: 소유 pid 가 새 인스턴스로 교체됐고 서버가 떠 있다.
        let pid_after = mgr
            .child_pid
            .lock()
            .unwrap()
            .expect("restart must record a new owned pid");
        assert_ne!(pid_after, pid_before, "restart must spawn a fresh instance");
        assert!(mgr.status().await.reachable, "restarted server must be reachable");
        println!("[live-restart] auto-restart verified — pid {pid_before} -> {pid_after}");
    }
}
