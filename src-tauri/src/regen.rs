//! 부분 재생성(마스크 인페인트) — 뒤 단 명령 `partial_regen` (마일스톤
//! '다시 그리기 — 부분 재생성과 포즈 조건', 카드 2026-12-12).
//!
//! 그래프는 실증의 **단순 경로 그대로**다 — 한 노드도 바꾸지 않는다
//! (docs/reference/research/2026-12-12-partial-regen-trial.md §3, 2026-12-12):
//!
//! ```text
//! LoadImage(원본) + LoadImage(마스크) → ImageToMask(channel red)
//!   → VAEEncodeForInpaint(grow_mask_by 6)
//!   → KSampler(steps 28, cfg 6.0, dpmpp_2m / karras, denoise)
//!   → VAEDecode → InvertMask
//!   → ImageCompositeMasked(destination=결과, source=원본, mask=역마스크)
//!   → SaveImage
//! ```
//!
//! - 마스크 밖 보장: VAEDecode 는 잠재 왕복 때문에 마스크 밖도 흔들리므로
//!   마지막에 **원본을 역마스크로 다시 덧입힌다** — α=0 영역은 원본과 비트 단위
//!   동일(실증 차분: 7회 전부 max diff 0).
//! - 잘라내어 크게 그리기(crop&stitch)는 쓰지 않는다 — 실증에서 4변형 전부
//!   붕괴(원인 미확정). 재검증 금지(카드 지시서), 필요해지면 무소속 카드로.
//! - 늘 **승인본 원본 + 마스크**에서 시작한다(Case 55 — 연쇄 편집 금지). 이
//!   명령은 결과를 저장하지 않는다 — base64 로 프론트에 돌려 후보로 보이고,
//!   저장은 프론트의 승인 흐름(`save_result`)이 한다.
//! - 외부 API 0, 새 노드 0, 새 가중치 0 — 설치된 ComfyUI 핵심 노드만.

use crate::comfy::{GenFail, GenResult};
use serde::Serialize;
use serde_json::{json, Value};
use std::time::Duration;

/// 실증 그래프의 샘플링 상수 — 카드·실증 문서 §3 과 대조된다.
pub const REGEN_STEPS: i64 = 28;
pub const REGEN_CFG: f64 = 6.0;
pub const REGEN_SAMPLER: &str = "dpmpp_2m";
pub const REGEN_SCHEDULER: &str = "karras";
/// VAEEncodeForInpaint 의 마스크 확장 — denoise 와 헷갈리지 않는 것(카드 주의).
pub const GROW_MASK_BY: i64 = 6;
/// 후보 수 — 기본 2, 최대 4 (카드 지시서).
pub const DEFAULT_COUNT: u32 = 2;
pub const MAX_COUNT: u32 = 4;
const FILENAME_PREFIX: &str = "assetsmith/partial-regen";
/// 마스크가 그림 거의 전체(이 비율 이상)를 덮으면 부분 재생성이 아니게 된다 —
/// 안내하고 막는다(카드: '마스크가 전신을 덮으면 안내하고 막는다').
pub const FULL_COVER_RATIO: f64 = 0.99;

/// 후보 한 장 — 성공은 base64 data URL, 실패는 이유가 남는다(조용한 누락 금지,
/// T4 의 항목별 상태와 같은 정신).
#[derive(Debug, Clone, Serialize)]
pub struct RegenCandidate {
    pub status: String, // "success" | "failed"
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub filename: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub seed: Option<u64>,
    pub attempts: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

/// 명령 결과 — 전 후보 상태 + 성공 수.
#[derive(Debug, Clone, Serialize)]
pub struct RegenReport {
    pub candidates: Vec<RegenCandidate>,
    pub success_count: usize,
}

/// 명령 입력 — lib.rs 의 partial_regen 이 조립한다.
#[derive(Debug, Clone)]
pub struct RegenArgs {
    pub original_path: String,
    pub mask_png_base64: String,
    pub prompt: String,
    pub negative: Option<String>,
    pub denoise: f64,
    pub seed: Option<u64>,
    pub count: u32,
}

// ── 순수 검증·조립 (단위 시험 대상) ─────────────────────────────────────────

/// '바꾸는 정도' 3단 — 실증 3단(0.5/0.75/1.0)만 받는다. 그 밖은 클램프 없이
/// loud reject (t4 의 cell_size 와 같은 계약).
pub fn validate_denoise(denoise: f64) -> Result<f64, String> {
    // 정확히 같은 값만 — 0.55 같은 중간값은 이 명령의 어휘가 아니다.
    for step in [0.5, 0.75, 1.0] {
        if (denoise - step).abs() < f64::EPSILON {
            return Ok(denoise);
        }
    }
    Err(format!(
        "바꾸는 정도는 살짝(0.5)·많이(0.75)·완전히(1.0) 중 하나다 — {denoise} 은 3단 밖이다"
    ))
}

/// 후보 수 — 1..=4 밖은 loud reject. 기본 2 는 호출부(None → DEFAULT_COUNT).
pub fn validate_count(count: u32) -> Result<u32, String> {
    if (1..=MAX_COUNT).contains(&count) {
        Ok(count)
    } else {
        Err(format!(
            "후보 수는 1~{MAX_COUNT} 장이다 — {count} 장은 범위 밖이다"
        ))
    }
}

/// 후보별 시드 — 같은 시드면 같은 후보가 나오므로(ComfyUI 노드 캐시 포함)
/// 후보마다 다르게 만든다. 시드를 주면 s, s+1, … 로 늘리고, 빈 칸이면
/// 무작위(주입된 난수원)로 채운다.
pub fn candidate_seeds(base: Option<u64>, count: u32, mut random: impl FnMut() -> u64) -> Vec<u64> {
    match base {
        Some(s) => (0..count)
            .map(|i| s.wrapping_add(i as u64))
            .collect(),
        None => (0..count).map(|_| random()).collect(),
    }
}

/// data URL 접두사를 벗겨 PNG 바이트로 — 프론트는 `data:image/png;base64,…`
/// 형태의 마스크를 올려 둔다(maskResult.maskPng). 원문 base64 도 받는다.
pub fn decode_mask_png_base64(mask_png_base64: &str) -> Result<Vec<u8>, String> {
    let raw = mask_png_base64
        .strip_prefix("data:image/png;base64,")
        .unwrap_or(mask_png_base64)
        .trim();
    use base64::Engine;
    base64::engine::general_purpose::STANDARD
        .decode(raw)
        .map_err(|e| format!("마스크를 base64 로 못 읽는다: {e}"))
}

/// 원본·마스크 크기 대조 — 다르면 거절(loud, 카드 지시서).
pub fn validate_sizes(orig_w: u32, orig_h: u32, mask_w: u32, mask_h: u32) -> Result<(), String> {
    if orig_w == mask_w && orig_h == mask_h {
        Ok(())
    } else {
        Err(format!(
            "원본({orig_w}×{orig_h})과 마스크({mask_w}×{mask_h}) 크기가 다르다 — 원본 해상도의 마스크가 필요하다"
        ))
    }
}

/// 마스크 덮음 비율 — 흰(빨강 채널 ≥128) 픽셀 비율. 0(빈 마스크)과 1 근처
/// (전체 덮음)은 호출부가 안내하고 막는다.
pub fn mask_cover_ratio(mask_png: &[u8]) -> Result<f64, String> {
    let img = image::load_from_memory(mask_png)
        .map_err(|e| format!("마스크 PNG 을 못 읽는다: {e}"))?
        .to_rgba8();
    let (w, h) = (img.width() as usize, img.height() as usize);
    let total = w * h;
    if total == 0 {
        return Err("마스크가 비어 있다 (0×0)".into());
    }
    let white = img.pixels().filter(|p| p.0[0] >= 128).count();
    Ok(white as f64 / total as f64)
}

/// 실증 그래프 조립 — 노드·인자가 실증 문서 §3 과 노드별로 일치해야 한다
/// (단위 시험이 노드별로 대조한다: 마스크 방향·grow 6·역마스크 합성 포함).
///
/// 노드 배선 (실증 문서 §3 그대로):
/// ```text
/// 1 LoadImage(원본)      2 LoadImage(마스크)
/// 3 ImageToMask(channel red) ← 2
/// 4 CheckpointLoaderSimple → model/clip/vae
/// 5 CLIPTextEncode(긍정)  6 CLIPTextEncode(부정)  ← 4 clip
/// 7 VAEEncodeForInpaint(pixels←1, vae←4, mask←3, grow_mask_by 6)
/// 8 KSampler(seed, steps 28, cfg 6.0, dpmpp_2m/karras, denoise, latent←7)
/// 9 VAEDecode(samples←8, vae←4)
/// 10 InvertMask(mask←3)
/// 11 ImageCompositeMasked(destination←9 결과, source←1 원본, mask←10 역마스크)
/// 12 SaveImage(images←11)
/// ```
pub fn build_workflow(
    original_name: &str,
    mask_name: &str,
    prompt: &str,
    negative: &str,
    denoise: f64,
    seed: u64,
) -> Value {
    json!({
        "1": { "class_type": "LoadImage", "inputs": { "image": original_name } },
        "2": { "class_type": "LoadImage", "inputs": { "image": mask_name } },
        "3": { "class_type": "ImageToMask", "inputs": { "image": ["2", 0], "channel": "red" } },
        "4": { "class_type": "CheckpointLoaderSimple", "inputs": { "ckpt_name": crate::comfy::DEFAULT_CHECKPOINT } },
        "5": { "class_type": "CLIPTextEncode", "inputs": { "text": prompt, "clip": ["4", 1] } },
        "6": { "class_type": "CLIPTextEncode", "inputs": { "text": negative, "clip": ["4", 1] } },
        "7": { "class_type": "VAEEncodeForInpaint", "inputs": {
            "pixels": ["1", 0], "vae": ["4", 2], "mask": ["3", 0], "grow_mask_by": GROW_MASK_BY } },
        "8": { "class_type": "KSampler", "inputs": {
            "seed": seed, "steps": REGEN_STEPS, "cfg": REGEN_CFG,
            "sampler_name": REGEN_SAMPLER, "scheduler": REGEN_SCHEDULER,
            "denoise": denoise, "model": ["4", 0], "positive": ["5", 0],
            "negative": ["6", 0], "latent_image": ["7", 0] } },
        "9": { "class_type": "VAEDecode", "inputs": { "samples": ["8", 0], "vae": ["4", 2] } },
        "10": { "class_type": "InvertMask", "inputs": { "mask": ["3", 0] } },
        "11": { "class_type": "ImageCompositeMasked", "inputs": {
            "destination": ["9", 0], "source": ["1", 0], "x": 0, "y": 0,
            "resize_source": false, "mask": ["10", 0] } },
        "12": { "class_type": "SaveImage", "inputs": { "filename_prefix": FILENAME_PREFIX, "images": ["11", 0] } }
    })
}

// ── 실행 (ComfyUI HTTP) ─────────────────────────────────────────────────────

/// 그래프를 큐에 넣고 /history 로 완료를 기다린 뒤 결과 PNG 을 받아온다.
/// comfy.rs generate_inner 의 흐름과 같다(POST → poll → /view) — comfy.rs 는
/// 이 카드 영역이 아니라 여기서만 둔다. 진행은 이미 스폰된 WS 스트림
/// (progress::stream_until_done)이 comfy-progress 로 흘려 보낸다.
/// (walk_cnet 걷기 HD 경로가 같은 흐름을 재사용한다 — 가시성만 pub(crate),
/// 로직 무변경.)
pub(crate) async fn post_and_wait(
    port: u16,
    client_id: &str,
    workflow: &Value,
) -> Result<GenResult, GenFail> {
    let base = format!("http://127.0.0.1:{port}");
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(30))
        .build()
        .map_err(|e| GenFail::Retryable {
            message: format!("client build failed: {e}"),
            prompt_id: None,
        })?;

    let resp = client
        .post(format!("{base}/prompt"))
        .json(&serde_json::json!({"prompt": workflow, "client_id": client_id}))
        .send()
        .await
        .map_err(|e| GenFail::Retryable {
            message: format!("POST /prompt failed: {e} — ComfyUI running?"),
            prompt_id: None,
        })?;
    let status = resp.status();
    if !status.is_success() {
        let body = resp.text().await.unwrap_or_default();
        let detail = format!("POST /prompt HTTP {status} — {}", trunc(&body, 500));
        // 4xx = 그래프 자체가 거부됨(결정적 → Fatal), 5xx = 서버 쪽 문제(재시도).
        return Err(if (400..500).contains(&status.as_u16()) {
            GenFail::Fatal(detail)
        } else {
            GenFail::Retryable { message: detail, prompt_id: None }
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

    // /history 폴링 — 첫 실행은 체크포인트 로드로 느리다(실증: 56.3s).
    let deadline = std::time::Instant::now() + Duration::from_secs(600);
    let mut consecutive_fail = 0u32;
    const MAX_CONSECUTIVE_POLL_FAILURES: u32 = 20; // 1.5s 간격으로 ~30s
    loop {
        if std::time::Instant::now() >= deadline {
            return Err(GenFail::Retryable {
                message: "generation timed out (600s)".into(),
                prompt_id: Some(prompt_id.clone()),
            });
        }
        tokio::time::sleep(Duration::from_millis(1500)).await;
        let hist = match client
            .get(format!("{base}/history/{prompt_id}"))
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
                    if consecutive_fail >= MAX_CONSECUTIVE_POLL_FAILURES {
                        return Err(GenFail::Retryable {
                            message: format!("history poll: {consecutive_fail} consecutive failures ({e})"),
                            prompt_id: Some(prompt_id.clone()),
                        });
                    }
                    continue;
                }
            },
            Ok(r) => {
                consecutive_fail += 1;
                if consecutive_fail >= MAX_CONSECUTIVE_POLL_FAILURES {
                    return Err(GenFail::Retryable {
                        message: format!(
                            "history poll: {consecutive_fail} consecutive failures (HTTP {})",
                            r.status()
                        ),
                        prompt_id: Some(prompt_id.clone()),
                    });
                }
                continue;
            }
            Err(e) => {
                consecutive_fail += 1;
                if consecutive_fail >= MAX_CONSECUTIVE_POLL_FAILURES {
                    return Err(GenFail::Retryable {
                        message: format!("history poll: {consecutive_fail} consecutive failures ({e})"),
                        prompt_id: Some(prompt_id.clone()),
                    });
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
        let img = entry
            .get("outputs")
            .and_then(|o| o.as_object())
            .and_then(|outputs| {
                outputs.values().find_map(|out| out.get("images")?.as_array()?.first().cloned())
            })
            .ok_or_else(|| GenFail::Fatal("job completed but no image in outputs".into()))?;
        let filename = img
            .get("filename")
            .and_then(|v| v.as_str())
            .ok_or_else(|| GenFail::Fatal("missing filename".into()))?
            .to_string();
        let subfolder = img.get("subfolder").and_then(|v| v.as_str()).unwrap_or("");
        let ftype = img.get("type").and_then(|v| v.as_str()).unwrap_or("output");
        let bytes = client
            .get(format!("{base}/view"))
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
            seed: 0, // 호출부(attempt)가 실제 시드를 덮어 쓴다 — 이 계층은 모른다.
            params: serde_json::Value::Null,
        });
    }
}

fn trunc(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        format!("{}…", s.chars().take(max).collect::<String>())
    }
}

/// 부분 재생성 실행 — 검증 → 업로드 → 후보 수만큼 생성. 한 후보는
/// comfy::run_with_retry 의 한정 재시도(최대 MAX_RETRIES)를 탄다.
pub async fn run_regen<R: tauri::Runtime>(
    mgr: &crate::comfy::ComfyManager,
    app: tauri::AppHandle<R>,
    args: RegenArgs,
) -> Result<RegenReport, String> {
    // ── 검증 (서버 호출 전에 전부 — loud reject) ────────────────────────────
    let original_path = args.original_path.trim();
    if original_path.is_empty() {
        return Err("원본 승인본 경로가 비어 있다 — 부분 재생성은 승인본 위에서 한다".into());
    }
    if !std::path::Path::new(original_path).is_file() {
        return Err(format!("원본 승인본을 못 읽는다: {original_path}"));
    }
    let prompt = args.prompt.trim();
    if prompt.is_empty() {
        return Err("프롬프트가 비어 있다 — 캐릭터 프롬프트 또는 부분 프롬프트가 필요하다".into());
    }
    let denoise = validate_denoise(args.denoise)?;
    let count = validate_count(args.count)?;
    let negative = args
        .negative
        .map(|n| n.trim().to_string())
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| crate::DEFAULT_NEGATIVE.to_string());

    // 마스크 — data URL 접두사를 벗기고 디코딩한 뒤 원본과 크기를 대조한다.
    let mask_bytes = decode_mask_png_base64(&args.mask_png_base64)?;
    let mask_img = image::load_from_memory(&mask_bytes)
        .map_err(|e| format!("마스크 PNG 을 못 읽는다: {e}"))?
        .to_rgba8();
    let orig_img = image::open(original_path)
        .map_err(|e| format!("원본 승인본을 못 읽는다: {original_path}: {e}"))?;
    validate_sizes(orig_img.width(), orig_img.height(), mask_img.width(), mask_img.height())?;
    let ratio = mask_cover_ratio(&mask_bytes)?;
    if ratio == 0.0 {
        return Err("마스크가 비었다 — 다시 그릴 부분을 먼저 칠한다".into());
    }
    if ratio >= FULL_COVER_RATIO {
        return Err(format!(
            "마스크가 그림 거의 전체({:.0}%)를 덮는다 — 부분 재생성이 아니게 된다. 다시 그릴 부분을 좁혀 다시 고른다",
            ratio * 100.0
        ));
    }

    // ── 업로드 — comfy.rs upload_reference 계열(원본 경로, 마스크 바이트) ──
    let original_name = mgr
        .upload_reference(original_path)
        .await
        .map_err(|e| format!("원본 업로드 실패: {}", e.message()))?;
    let mask_name = mgr
        .upload_reference_bytes(&mask_bytes, "png")
        .await
        .map_err(|e| format!("마스크 업로드 실패: {}", e.message()))?;
    let port = mgr.runtime_info()["port"].as_u64().unwrap_or(8188) as u16;

    // ── 후보별 생성 — 후보마다 다른 시드(카드 주의: 같은 시드 = 같은 후보) ──
    let seeds = candidate_seeds(args.seed, count, crate::comfy::random_seed);
    let mut candidates = Vec::with_capacity(seeds.len());
    for seed in seeds {
        let app = app.clone();
        // 후보마다(그리고 재시도마다) 참조 이름·문구를 클론해 넣는다 — run_with_retry
        // 의 시도 클로저는 소비되므로 다음 후보를 위해 원본을 남겨 둔다.
        let original_name = original_name.clone();
        let mask_name = mask_name.clone();
        let negative = negative.clone();
        let prompt = prompt.to_string();
        let result = crate::comfy::run_with_retry(seed, crate::comfy::MAX_RETRIES, move |seed| {
            let workflow = build_workflow(&original_name, &mask_name, &prompt, &negative, denoise, seed);
            // POST 의 client_id 와 WS 구독의 clientId 가 같아야 진행 이벤트가 온다.
            let client_id = format!("assetsmith-{}", uuid::Uuid::new_v4());
            let ws = tokio::spawn(crate::progress::stream_until_done(
                app.clone(),
                port,
                client_id.clone(),
            ));
            async move {
                let result = post_and_wait(port, &client_id, &workflow).await;
                // 시도 단위 정리("실패는 아무것도 남기지 않는다") — WS 구독은 이
                // 시도와 함께 죽는다.
                ws.abort();
                result.map(|mut g| {
                    g.seed = seed; // post_and_wait 계층은 시드를 모른다
                    g
                })
            }
        })
        .await;
        candidates.push(match result {
            Ok(g) => RegenCandidate {
                status: "success".into(),
                data_url: Some(g.image_data_url),
                filename: Some(g.filename),
                seed: Some(g.seed),
                attempts: 1,
                reason: None,
            },
            Err(e) => RegenCandidate {
                status: "failed".into(),
                data_url: None,
                filename: None,
                seed: e.seeds.last().copied(),
                attempts: e.attempts,
                reason: Some(e.message),
            },
        });
    }

    let success_count = candidates.iter().filter(|c| c.status == "success").count();
    if success_count == 0 {
        let reasons: Vec<String> = candidates
            .iter()
            .filter_map(|c| c.reason.clone())
            .collect();
        return Err(format!(
            "부분 재생성 실패 — {count} 후보가 모두 실패했다: {}",
            reasons.join(" / ")
        ));
    }
    Ok(RegenReport { candidates, success_count })
}

// ── 시험 ────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use base64::Engine;

    /// 실증 그래프 대조 — 노드별로 실증 문서 §3 과 같은지 본다.
    /// 그래프: LoadImage(원본)+LoadImage(마스크) → ImageToMask(red)
    /// → VAEEncodeForInpaint(grow 6) → KSampler(steps 28, cfg 6.0,
    /// dpmpp_2m/karras) → VAEDecode → InvertMask → ImageCompositeMasked
    /// (destination=결과, source=원본, mask=역마스크) → SaveImage.
    fn trial_workflow() -> Value {
        build_workflow(
            "original.png",
            "mask.png",
            "knight in armor, helmet plume is bright blue",
            "blurry, low quality",
            1.0,
            90001,
        )
    }

    #[test]
    fn graph_has_all_trial_nodes_with_exact_classes() {
        let wf = trial_workflow();
        let classes: Vec<&str> = wf
            .as_object()
            .expect("workflow is an object")
            .values()
            .filter_map(|n| n.get("class_type").and_then(|c| c.as_str()))
            .collect();
        for expected in [
            "LoadImage",
            "ImageToMask",
            "CheckpointLoaderSimple",
            "CLIPTextEncode",
            "VAEEncodeForInpaint",
            "KSampler",
            "VAEDecode",
            "InvertMask",
            "ImageCompositeMasked",
            "SaveImage",
        ] {
            assert!(
                classes.iter().any(|c| c == &expected),
                "실증 그래프에 {expected} 노드가 없다: {classes:?}"
            );
        }
        // LoadImage 는 원본·마스크 두 장이다.
        assert_eq!(
            classes.iter().filter(|c| **c == "LoadImage").count(),
            2,
            "원본·마스크 두 장의 LoadImage"
        );
    }

    #[test]
    fn mask_flows_loadimage_to_image_to_mask_red_to_inpaint_encode() {
        let wf = trial_workflow();
        // 마스크 LoadImage → ImageToMask(channel red) — 방향이 반대면 원본이
        // 지워진다(카드 주의: ImageToMask 채널 방향).
        let img2mask = wf
            .as_object()
            .unwrap()
            .values()
            .find(|n| n["class_type"] == "ImageToMask")
            .expect("ImageToMask node");
        assert_eq!(img2mask["inputs"]["channel"], json!("red"), "실증: channel red");
        let mask_input = img2mask["inputs"]["image"].as_array().expect("image input ref");
        let mask_node = wf.get(mask_input[0].as_str().unwrap()).expect("mask LoadImage");
        assert_eq!(mask_node["class_type"], "LoadImage", "ImageToMask 는 마스크 LoadImage 를 본다");
        assert_eq!(mask_node["inputs"]["image"], json!("mask.png"));
        // ImageToMask → VAEEncodeForInpaint(mask), grow_mask_by 6.
        let encode = wf
            .as_object()
            .unwrap()
            .values()
            .find(|n| n["class_type"] == "VAEEncodeForInpaint")
            .expect("VAEEncodeForInpaint node");
        let encode_mask_ref = encode["inputs"]["mask"].as_array().expect("mask ref");
        let encode_mask_node = wf
            .get(encode_mask_ref[0].as_str().unwrap())
            .expect("ImageToMask node");
        assert_eq!(encode_mask_node["class_type"], "ImageToMask");
        assert_eq!(
            encode["inputs"]["grow_mask_by"],
            json!(GROW_MASK_BY),
            "실증: grow_mask_by 6"
        );
        // VAEEncodeForInpaint 의 pixels 는 **원본** LoadImage 다.
        let pixels_ref = encode["inputs"]["pixels"].as_array().expect("pixels ref");
        let pixels_node = wf.get(pixels_ref[0].as_str().unwrap()).expect("orig LoadImage");
        assert_eq!(pixels_node["class_type"], "LoadImage");
        assert_eq!(pixels_node["inputs"]["image"], json!("original.png"));
    }

    #[test]
    fn ksampler_matches_trial_settings_and_consumes_inpaint_latent() {
        let wf = trial_workflow();
        let ks = wf
            .as_object()
            .unwrap()
            .values()
            .find(|n| n["class_type"] == "KSampler")
            .expect("KSampler node");
        assert_eq!(ks["inputs"]["steps"], json!(REGEN_STEPS), "실증: steps 28");
        assert_eq!(ks["inputs"]["cfg"], json!(REGEN_CFG), "실증: cfg 6.0");
        assert_eq!(ks["inputs"]["sampler_name"], json!("dpmpp_2m"), "실증: dpmpp_2m");
        assert_eq!(ks["inputs"]["scheduler"], json!("karras"), "실증: karras");
        assert_eq!(ks["inputs"]["denoise"], json!(1.0), "denoise 는 인자로 들어온 값");
        assert_eq!(ks["inputs"]["seed"], json!(90001));
        // latent_image 는 VAEEncodeForInpaint 다 — 인페인트 잠재.
        let latent_ref = ks["inputs"]["latent_image"].as_array().expect("latent ref");
        let latent_node = wf.get(latent_ref[0].as_str().unwrap()).expect("encode node");
        assert_eq!(latent_node["class_type"], "VAEEncodeForInpaint");
        // 조건은 CLIPTextEncode 두 개(긍정=프롬프트, 부정=네거티브).
        let pos_ref = ks["inputs"]["positive"].as_array().unwrap();
        let neg_ref = ks["inputs"]["negative"].as_array().unwrap();
        let pos = wf.get(pos_ref[0].as_str().unwrap()).unwrap();
        let neg = wf.get(neg_ref[0].as_str().unwrap()).unwrap();
        assert_eq!(pos["class_type"], "CLIPTextEncode");
        assert_eq!(neg["class_type"], "CLIPTextEncode");
        assert_eq!(pos["inputs"]["text"], json!("knight in armor, helmet plume is bright blue"));
        assert_eq!(neg["inputs"]["text"], json!("blurry, low quality"));
    }

    #[test]
    fn composite_restores_original_outside_mask_via_inverted_mask() {
        let wf = trial_workflow();
        let composite = wf
            .as_object()
            .unwrap()
            .values()
            .find(|n| n["class_type"] == "ImageCompositeMasked")
            .expect("ImageCompositeMasked node");
        // destination=결과(VAEDecode), source=원본(LoadImage), mask=역마스크.
        let dest_ref = composite["inputs"]["destination"].as_array().expect("dest ref");
        let dest = wf.get(dest_ref[0].as_str().unwrap()).expect("VAEDecode");
        assert_eq!(dest["class_type"], "VAEDecode", "destination 은 결과 그림이다");
        let src_ref = composite["inputs"]["source"].as_array().expect("src ref");
        let src = wf.get(src_ref[0].as_str().unwrap()).expect("LoadImage");
        assert_eq!(src["class_type"], "LoadImage", "source 는 원본이다");
        assert_eq!(src["inputs"]["image"], json!("original.png"));
        let mask_ref = composite["inputs"]["mask"].as_array().expect("mask ref");
        let inv = wf.get(mask_ref[0].as_str().unwrap()).expect("InvertMask");
        assert_eq!(inv["class_type"], "InvertMask", "합성 마스크는 역마스크다");
        // InvertMask 는 ImageToMask 결과를 뒤집는다.
        let inv_src_ref = inv["inputs"]["mask"].as_array().expect("invert src ref");
        let inv_src = wf.get(inv_src_ref[0].as_str().unwrap()).expect("ImageToMask");
        assert_eq!(inv_src["class_type"], "ImageToMask");
        // 합성 위치·크기 — 원본 좌표계 그대로.
        assert_eq!(composite["inputs"]["x"], json!(0));
        assert_eq!(composite["inputs"]["y"], json!(0));
        assert_eq!(composite["inputs"]["resize_source"], json!(false));
        // SaveImage 는 합성 결과를 저장한다.
        let save = wf
            .as_object()
            .unwrap()
            .values()
            .find(|n| n["class_type"] == "SaveImage")
            .expect("SaveImage node");
        let save_ref = save["inputs"]["images"].as_array().expect("images ref");
        let saved = wf.get(save_ref[0].as_str().unwrap()).expect("composite");
        assert_eq!(saved["class_type"], "ImageCompositeMasked");
    }

    #[test]
    fn denoise_three_steps_only_loud_reject_outside() {
        for ok in [0.5, 0.75, 1.0] {
            assert_eq!(validate_denoise(ok).unwrap(), ok);
        }
        for bad in [0.0, 0.3, 0.6, 1.1, -1.0] {
            let e = validate_denoise(bad).unwrap_err();
            assert!(e.contains("0.5") || e.contains("바꾸는 정도"), "{bad}: {e}");
        }
    }

    #[test]
    fn count_two_default_max_four_loud_reject_outside() {
        assert_eq!(validate_count(1).unwrap(), 1);
        assert_eq!(validate_count(DEFAULT_COUNT).unwrap(), 2);
        assert_eq!(validate_count(MAX_COUNT).unwrap(), 4);
        assert!(validate_count(0).is_err(), "0 장은 후보가 아니다");
        assert!(validate_count(5).is_err(), "최대 4 — 초과는 loud reject");
    }

    #[test]
    fn candidate_seeds_increment_when_given_and_differ_when_random() {
        // 시드를 주면 s, s+1, … — 후보마다 다르다.
        assert_eq!(candidate_seeds(Some(100), 3, || 0), vec![100, 101, 102]);
        // u64 경계에서도 패닉 없이 다음 시드로 넘어간다(wrapping).
        assert_eq!(candidate_seeds(Some(u64::MAX), 2, || 0), vec![u64::MAX, 0]);
        // 빈 칸은 후보마다 무작위 — 주입된 난수원이 서로 다른 값을 주면 서로 다른 시드.
        let mut n = 0u64;
        let seeds = candidate_seeds(None, 3, || {
            n += 7;
            n
        });
        assert_eq!(seeds.len(), 3);
        assert_ne!(seeds[0], seeds[1]);
        assert_ne!(seeds[1], seeds[2]);
    }

    #[test]
    fn mask_base64_accepts_data_url_prefix_and_raw() {
        let bytes = b"png-bytes";
        let raw = base64::engine::general_purpose::STANDARD.encode(bytes);
        assert_eq!(decode_mask_png_base64(&raw).unwrap(), bytes.to_vec());
        assert_eq!(
            decode_mask_png_base64(&format!("data:image/png;base64,{raw}")).unwrap(),
            bytes.to_vec()
        );
        assert!(decode_mask_png_base64("!!not base64!!").is_err());
    }

    #[test]
    fn size_mismatch_is_loud_and_equal_passes() {
        assert!(validate_sizes(832, 1216, 832, 1216).is_ok());
        let e = validate_sizes(832, 1216, 512, 512).unwrap_err();
        assert!(e.contains("832") && e.contains("512"), "양쪽 크기를 밝힌다: {e}");
    }

    fn gray_png(width: u32, height: u32, white: bool) -> Vec<u8> {
        let mut img = image::GrayImage::new(width, height);
        for p in img.pixels_mut() {
            *p = if white { image::Luma([255]) } else { image::Luma([0]) };
        }
        let mut buf = std::io::Cursor::new(Vec::new());
        image::DynamicImage::ImageLuma8(img)
            .write_to(&mut buf, image::ImageFormat::Png)
            .unwrap();
        buf.into_inner()
    }

    #[test]
    fn cover_ratio_counts_white_pixels_of_grayscale_mask() {
        let black = gray_png(4, 4, false);
        let white = gray_png(4, 4, true);
        assert_eq!(mask_cover_ratio(&black).unwrap(), 0.0);
        assert_eq!(mask_cover_ratio(&white).unwrap(), 1.0);
        // 디코딩 불가는 loud.
        assert!(mask_cover_ratio(b"not png").is_err());
    }

    // ── 실생성 (ignored — ComfyUI 8188 + 실증 원본·마스크 파일) ─────────────
    // 실행: cargo test -- --ignored live_partial_regen --nocapture
    // AC#1 로컬 실실행 물증. 실증 문서의 원본(apose)·깃털 마스크를 그대로 쓴다.
    #[tokio::test]
    #[ignore = "requires ComfyUI on 127.0.0.1:8188 (~1min first checkpoint load)"]
    async fn live_partial_regen_single_candidate() {
        // 실증이 쓴 입력: 원본은 rig-trial 의 832×1216(실증 문서 §2 명시),
        // 마스크는 inpaint-trial 의 깃털 타원(면적 6.5%). inpaint-trial 의
        // original-*.png 는 축소본(560×818)이라 크기 가드에 걸린다 — 실증 입력
        // 과 같은 원본을 쓴다.
        let docs = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("docs")
            .join("reference");
        let original = docs.join("rig-trial").join("apose").join("apose-ok-20261213.png");
        let mask = docs.join("inpaint-trial").join("mask-plume.png");
        let mask_bytes = std::fs::read(&mask).expect("trial mask");
        let mask_b64 = base64::engine::general_purpose::STANDARD.encode(&mask_bytes);
        let app = tauri::test::mock_app();
        let mgr = crate::comfy::ComfyManager::default();
        let report = run_regen(
            &mgr,
            app.handle().clone(),
            RegenArgs {
                original_path: original.to_string_lossy().into_owned(),
                mask_png_base64: mask_b64,
                prompt: "armored knight in silver armor, the helmet plume is bright blue"
                    .into(),
                negative: Some(crate::DEFAULT_NEGATIVE.into()),
                denoise: 1.0,
                seed: Some(crate::comfy::random_seed()),
                count: 1,
            },
        )
        .await
        .expect("live regen");
        eprintln!("[regen] success={}/{}", report.success_count, report.candidates.len());
        assert_eq!(report.success_count, 1, "실증 원본·마스크로 한 장은 성공해야 한다");
        let cand = &report.candidates[0];
        assert!(cand.data_url.as_deref().unwrap_or("").starts_with("data:image/png;base64,"));
        // 증거 추출 — 리뷰어가 육안 판정할 수 있게 디스크에 남긴다.
        let b64 = cand.data_url.as_ref().unwrap().split(',').nth(1).unwrap();
        let out = std::env::temp_dir().join("asm-regen-live-plume.png");
        std::fs::write(&out, base64::engine::general_purpose::STANDARD.decode(b64).unwrap())
            .expect("evidence write");
        eprintln!("[regen] evidence: {} (seed {:?})", out.display(), cand.seed);
    }

    // run_regen 의 검증 앞단 — 파일·마스크 문제는 ComfyUI 없이도 loud 다.
    #[test]
    fn run_regen_rejects_missing_original_without_server() {
        let app = tauri::test::mock_app();
        let mgr = crate::comfy::ComfyManager::default();
        let err = tokio::runtime::Runtime::new()
            .unwrap()
            .block_on(run_regen(
                &mgr,
                app.handle().clone(),
                RegenArgs {
                    original_path: r"Z:\definitely\missing.png".into(),
                    mask_png_base64: base64::engine::general_purpose::STANDARD
                        .encode(gray_png(4, 4, true)),
                    prompt: "a knight".into(),
                    negative: None,
                    denoise: 1.0,
                    seed: None,
                    count: DEFAULT_COUNT,
                },
            ))
            .unwrap_err();
        assert!(err.contains("못 읽는다") || err.contains("원본"), "{err}");
    }

    #[test]
    fn run_regen_rejects_full_cover_mask_with_guidance() {
        // 원본 4×4 실제 PNG + 전체 흰 마스크 — 서버 없이 검증 단계에서 막힌다.
        let dir = std::env::temp_dir().join("asm-regen-tests");
        std::fs::create_dir_all(&dir).unwrap();
        let orig_path = dir.join("orig.png");
        let mut img = image::RgbaImage::new(4, 4);
        for p in img.pixels_mut() {
            *p = image::Rgba([10, 20, 30, 255]);
        }
        img.save(&orig_path).unwrap();
        let app = tauri::test::mock_app();
        let mgr = crate::comfy::ComfyManager::default();
        let err = tokio::runtime::Runtime::new()
            .unwrap()
            .block_on(run_regen(
                &mgr,
                app.handle().clone(),
                RegenArgs {
                    original_path: orig_path.to_string_lossy().into_owned(),
                    mask_png_base64: base64::engine::general_purpose::STANDARD
                        .encode(gray_png(4, 4, true)),
                    prompt: "a knight".into(),
                    negative: None,
                    denoise: 0.75,
                    seed: None,
                    count: DEFAULT_COUNT,
                },
            ))
            .unwrap_err();
        assert!(err.contains("다시 고른다") || err.contains("좁혀"), "안내 문구: {err}");
    }

    #[test]
    fn run_regen_rejects_size_mismatch_with_both_sizes() {
        let dir = std::env::temp_dir().join("asm-regen-tests");
        std::fs::create_dir_all(&dir).unwrap();
        let orig_path = dir.join("orig2.png");
        let mut img = image::RgbaImage::new(4, 4);
        for p in img.pixels_mut() {
            *p = image::Rgba([10, 20, 30, 255]);
        }
        img.save(&orig_path).unwrap();
        let app = tauri::test::mock_app();
        let mgr = crate::comfy::ComfyManager::default();
        let err = tokio::runtime::Runtime::new()
            .unwrap()
            .block_on(run_regen(
                &mgr,
                app.handle().clone(),
                RegenArgs {
                    original_path: orig_path.to_string_lossy().into_owned(),
                    mask_png_base64: base64::engine::general_purpose::STANDARD
                        .encode(gray_png(8, 8, false)),
                    prompt: "a knight".into(),
                    negative: None,
                    denoise: 0.5,
                    seed: None,
                    count: DEFAULT_COUNT,
                },
            ))
            .unwrap_err();
        assert!(err.contains("크기"), "크기 불일치 안내: {err}");
    }

    #[test]
    fn run_regen_rejects_bad_denoise_before_any_server_call() {
        let dir = std::env::temp_dir().join("asm-regen-tests");
        std::fs::create_dir_all(&dir).unwrap();
        let orig_path = dir.join("orig3.png");
        let mut img = image::RgbaImage::new(4, 4);
        for p in img.pixels_mut() {
            *p = image::Rgba([10, 20, 30, 255]);
        }
        img.save(&orig_path).unwrap();
        let app = tauri::test::mock_app();
        let mgr = crate::comfy::ComfyManager::default();
        let err = tokio::runtime::Runtime::new()
            .unwrap()
            .block_on(run_regen(
                &mgr,
                app.handle().clone(),
                RegenArgs {
                    original_path: orig_path.to_string_lossy().into_owned(),
                    mask_png_base64: base64::engine::general_purpose::STANDARD
                        .encode(gray_png(4, 4, false)),
                    prompt: "a knight".into(),
                    negative: None,
                    denoise: 0.3,
                    seed: None,
                    count: DEFAULT_COUNT,
                },
            ))
            .unwrap_err();
        assert!(err.contains("0.5"), "바꾸는 정도 3단 안내: {err}");
    }

}
