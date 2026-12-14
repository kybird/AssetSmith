mod batch;
mod comfy;
mod export;
mod loopcheck;
mod adopt;
mod kenney_indexer;
#[cfg(test)]
mod regression;
mod queue;
mod regen;
mod preview;
mod recovery;
mod style_anchor;
mod t4;
mod t5;
mod t7;
mod tile;
mod vfx;
mod walk_cnet;
mod curation;
mod gates;
mod matte;
mod pixel;
mod progress;
mod template;
mod unity_meta;

use comfy::{ComfyManager, ComfyStatus, GpuInfo};
use template::TemplateKind;

const DEFAULT_NEGATIVE: &str = "blurry, low quality";

/// T4 방향 정지 기본 음수 — hassaku(Illustrious)용. rigpose 실증 문서
/// (docs/reference/research/2026-12-12-rigpose-trial.md) §3.2 음수 v1 + §3.3 v2
/// 구성을 방향 시트용으로 재구성했다: 최다 결함이었던 '양손 합장' 계열과
/// A-포즈 전용 문구(T-pose·무기 금지 — 캐릭터 프롬프트가 소품을 원할 수 있어
/// 충돌 회피), 성별 편향어(multiple boys/2boys → duo)는 뺐다. 형식 보호
/// (frame·border·multiple characters·busy background)는 템플릿 접미사가 소유.
const DEFAULT_DIRECTION_NEGATIVE: &str = "worst quality, low quality, jpeg artifacts, signature, cropped, out of frame, multiple views, extra limbs, extra arms, duo, chibi, close-up, portrait, upper body only, sitting, kneeling, leaning, hunched, crouching";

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

/// 내보내기 축소 — 매트 미리보기(게이트 전 육안 확인 지점, 카드 '내보내기
/// 축소 규격' 보강 2). 승인본 HD 셀들에 매트(튜닝 홍수)+유령 프루닝을 돌려
/// HD 해상도 결과와 셀별 보고를 돌려준다. 판정·기록·저장 없음 — export와
/// 같은 함수라 보인 것과 구운 것이 같다(결정론).
#[tauri::command]
fn export_matte_preview(frames: Vec<String>) -> Result<Vec<export::ExportCellOutcome>, String> {
    export::matte_preview_cells(&frames)
}

/// 내보내기 축소 본체 — 승인본 HD 셀 → 매트(과다 제거 안전장치) → 유령
/// 프루닝 → 정수 축소(cell_size: 32·64·128·256, 기본 32 = 기존 계약) → 축소
/// 뒤 32색 팔레트+binarize+아웃라인 → 게이트(축소 뒤 최종 시트) → 납품 3종.
/// 반환은 save_unity_deliverable이 그대로 소비하는 모양(sheet·meta·manifest).
#[tauri::command]
fn export_scaled_deliverable(
    frames: Vec<String>,
    states: Vec<String>,
    instances: Vec<Vec<usize>>,
    cell_size: usize,
    fps: Option<u32>,
    asset_id: String,
    game_input: String,
    detail_bias: Option<bool>,
    strict: Option<bool>,
) -> Result<export::ScaledExportReport, String> {
    export::export_scaled_deliverable(
        &frames,
        &states,
        &instances,
        cell_size,
        fps.unwrap_or(unity_meta::DEFAULT_FPS),
        &asset_id,
        &game_input,
        detail_bias.unwrap_or(true),
        strict.unwrap_or(false),
    )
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

// ── T2 아이콘 배치 (M3 첫 멤버 — 순차 루프, 큐 인프라는 큐-매니저 카드 소관) ──

/// 목록(N줄: 이름·개별 프롬프트) → 아이콘 순차 생성 → 항목별 후처리(매트→
/// 프리셋 스냅·아이콘별 독립 팔레트·아웃라인) → SheetLayout 2^n 그리드 조립 →
/// 납품물 3종. 항목별 진행은 batch-progress 이벤트, 전 항목 상태는 결과에
/// 기록된다(조용한 누락 금지). 실패 아이콘은 시트에서 제외되고 이유가 남는다.
#[tauri::command]
async fn batch_generate_icons(
    state: tauri::State<'_, ComfyManager>,
    app: tauri::AppHandle,
    items: Vec<batch::BatchItem>,
    cell_size: u32,
    asset_id: String,
    negative: Option<String>,
    detail_bias: Option<bool>,
    output_dir: Option<String>,
) -> Result<batch::BatchReport, String> {
    use tauri::Emitter;
    if items.is_empty() {
        return Err("빈 목록 — 배치 항목이 1개 이상 필요하다 (loud reject)".into());
    }
    if cell_size != 16 && cell_size != 32 {
        return Err(format!(
            "cell_size {cell_size}는 프리셋 밖이다 — 16|32 중 하나다 (클램프 금지)"
        ));
    }
    let required =
        template::required_params(TemplateKind::T1Icon.json()).map_err(|e| {
            format!("template introspection failed: {e}")
        })?;
    let manager = state.inner();
    let negative = negative.unwrap_or_else(|| DEFAULT_NEGATIVE.to_string());
    let detail_bias = detail_bias.unwrap_or(true);
    let report = batch::run_batch(
        &items,
        cell_size as usize,
        &asset_id,
        "keyboard",
        detail_bias,
        |i, total, name, phase| {
            let _ = app.emit(
                "batch-progress",
                serde_json::json!({ "index": i, "total": total, "item": name, "phase": phase }),
            );
        },
        |_i, item| {
            let mut params = serde_json::Map::new();
            params.insert("prompt".into(), serde_json::json!(item.prompt));
            params.insert("negative".into(), serde_json::json!(negative.clone()));
            params.insert("width".into(), serde_json::json!(1024));
            params.insert("height".into(), serde_json::json!(1024));
            // 독립 시드 — 항목마다 새로 뽑는다. 같은 프롬프트+같은 시드 재제출은
            // 노드 캐시히트(progress 0)로 보인다 (Case 11).
            params.insert("seed".into(), serde_json::json!(comfy::random_seed()));
            ensure_param(&mut params, &required, "ckpt_name", || {
                serde_json::json!(comfy::DEFAULT_CHECKPOINT)
            });
            ensure_param(&mut params, &required, "lora_name", || {
                serde_json::json!(comfy::DEFAULT_LORA)
            });
            ensure_param(&mut params, &required, "lora_strength_model", || {
                serde_json::json!(0.8)
            });
            ensure_param(&mut params, &required, "lora_strength_clip", || {
                serde_json::json!(1.0)
            });
            let manager = manager;
            let app = app.clone();
            async move {
                let generated = manager
                    .generate(TemplateKind::T1Icon, params, app, None)
                    .await
                    .map_err(|e| batch::ItemFail::Generate {
                        attempts: e.attempts,
                        message: e.message,
                        seeds: e.seeds,
                    })?;
                // GenResult.image_data_url은 data URL — base64 본문만 떼어낸다.
                let png = generated
                    .image_data_url
                    .split(',')
                    .nth(1)
                    .map(|s| s.to_string())
                    .ok_or_else(|| batch::ItemFail::Process {
                        message: "생성 결과가 data:image/png;base64 형태가 아니다".into(),
                    })?;
                Ok(batch::Generated {
                    png_base64: png,
                    seed: generated.seed,
                    // 성공 = 마지막 시도 — 총 시도 수는 GenerationError 증거로만 기록된다.
                    attempts: 1,
                    params: generated.params,
                })
            }
        },
    )
    .await?;
    if let Some(dir) = output_dir {
        let deliverable = report
            .deliverable
            .as_ref()
            .ok_or("납품물이 조립돼 있지 않다 (No Silent Fallback)")?;
        let written =
            unity_meta::write_deliverable(std::path::Path::new(&dir), deliverable, None)?;
        eprintln!("assetsmith: batch deliverable written to {}", written.display());
        // 원본 보존 — 1024² 항목 원본을 시트 폴더 안 orig/ 에 (카드 '아이콘 배치
        // 원본 보존' 2026-12-13). 납품 시트(32px)·채택 흐름은 그대로다. 기록 실패는
        // loud — 조용히 흘리면 "원본을 남겼다"는 거짓 보고가 된다.
        let orig_dir = batch::write_batch_originals(&written, &report.originals)?;
        eprintln!(
            "assetsmith: batch originals written to {} ({} items)",
            orig_dir.display(),
            report.originals.len()
        );
    }
    Ok(report)
}

// ── T5 4방향 걷기시트 (M3 — 시트 통생성·행 분할·정렬·gait QA) ─────────

/// T5 게이트 조회 — 켜짐/꺼짐·사유·기본값 적용 여부.
#[tauri::command]
fn t5_gate_get() -> t5::T5Gate {
    t5::t5_gate_state()
}

/// T5 게이트 설정 — 사유 필수(조용한 상태 변경 금지). M5 판정 후 폴백·복구에 쓴다.
#[tauri::command]
fn t5_gate_set(enabled: bool, reason: String) -> Result<t5::T5Gate, String> {
    let dir = kenney_indexer::app_data_dir();
    t5::set_t5_gate_in(&dir, enabled, &reason)?;
    Ok(t5::t5_gate_state_in(&dir))
}

/// 승인된 마스터 스틸 → 4walk LoRA 네이티브 4×4 시트 통생성 → 매트(크로마
/// 홍수) → 행별 프리셋 스냅(32px 트랙) → register_row_frames 정렬(AC#2 ≤1px)
/// → shared 팔레트(16프레임 하나) → gait QA(15% 경보·3종 어휘) → 4×4 시트.
/// walk 상태는 M5 모션 QA 확인 전까지 experimental로 보고된다.
#[tauri::command]
async fn t5_generate_walksheet(
    state: tauri::State<'_, ComfyManager>,
    app: tauri::AppHandle,
    master_still_path: String,
    character_prompt: String,
    negative: Option<String>,
    seed: Option<u64>,
    cell_size: Option<u32>,
    asset_id: Option<String>,
    detail_bias: Option<bool>,
    output_dir: Option<String>,
) -> Result<t5::T5Report, String> {
    // M5 폴백 장치 — T5가 꺼져 있으면 조용히 실패하지 않고 이유를 드러낸다.
    t5::ensure_t5_enabled()?;
    use base64::Engine;
    use tauri::Emitter;
    let master_path = master_still_path.trim().to_string();
    if master_path.is_empty() || !std::path::Path::new(&master_path).is_file() {
        return Err(format!("마스터 스틸을 못 읽는다: {master_path}"));
    }
    let cell_size = cell_size.unwrap_or(32);
    if cell_size != 16 && cell_size != 32 {
        return Err(format!("cell_size {cell_size}는 프리셋 밖이다 — 16|32 중 하나다"));
    }
    let master_bytes =
        std::fs::read(&master_path).map_err(|e| format!("마스터 스틸 읽기 실패: {e}"))?;
    let img = image::load_from_memory(&master_bytes)
        .map_err(|e| format!("마스터 스틸 디코딩 실패: {e}"))?
        .to_rgba8();
    let (mw, mh) = (img.width() as usize, img.height() as usize);
    let master_rgba = img.into_raw();
    let manager = state.inner();
    let negative = negative.unwrap_or_else(|| DEFAULT_NEGATIVE.to_string());
    let detail_bias = detail_bias.unwrap_or(true);
    let asset = asset_id.unwrap_or_else(|| "t5-walksheet".to_string());
    let report = t5::run_t5(
        master_rgba,
        mw,
        mh,
        character_prompt.trim(),
        &t5::DIRECTIONS_ALL,
        4,
        cell_size as usize,
        &asset,
        "keyboard",
        detail_bias,
        |stage, detail| {
            let _ = app.emit(
                "t5-progress",
                serde_json::json!({ "stage": stage, "detail": detail }),
            );
        },
        |prompt, reference| {
            let manager = manager;
            let app = app.clone();
            let negative = negative.clone();
            let seed = seed;
            async move {
                // 참조 = 가이드가 합성된 이미지(앵커 바이트) — 시트 통생성이라
                // 마스터 직접 참조는 없다(가이드에 신원 포함).
                let reference_name = match &reference {
                    t4::CutReference::Anchor(b64) => {
                        let bytes = base64::engine::general_purpose::STANDARD
                            .decode(b64.as_bytes())
                            .map_err(|e| t4::ItemFail::Process {
                                message: format!("가이드 base64 디코딩 실패: {e}"),
                            })?;
                        manager
                            .upload_reference_bytes(&bytes, "png")
                            .await
                            .map_err(|e| t4::ItemFail::Generate {
                                attempts: 1,
                                message: e.message().to_string(),
                                seeds: vec![],
                            })?
                    }
                    t4::CutReference::Master(path) => manager
                        .upload_reference(path)
                        .await
                        .map_err(|e| t4::ItemFail::Generate {
                            attempts: 1,
                            message: e.message().to_string(),
                            seeds: vec![],
                        })?,
                };
                let mut params = serde_json::Map::new();
                params.insert("prompt".into(), serde_json::json!(prompt));
                params.insert("negative".into(), serde_json::json!(negative));
                // klein base 4B만 — distilled는 4walk 품질 파탄 (LoRA README).
                params.insert("ckpt_name".into(), serde_json::json!(comfy::DEFAULT_KLEIN_BASE));
                params.insert("lora_name".into(), serde_json::json!(comfy::DEFAULT_LORA_4WALK));
                params.insert("lora_strength".into(), serde_json::json!(1.0));
                params.insert("clip_name".into(), serde_json::json!(comfy::DEFAULT_CLIP_QWEN));
                params.insert("vae_name".into(), serde_json::json!(comfy::DEFAULT_VAE_FLUX2));
                params.insert("reference_image".into(), serde_json::json!(reference_name));
                params.insert(
                    "seed".into(),
                    serde_json::json!(seed.unwrap_or_else(comfy::random_seed)),
                );
                let generated = manager
                    .generate(TemplateKind::T4Direction, params, app, None)
                    .await
                    .map_err(|e| t4::ItemFail::Generate {
                        attempts: e.attempts,
                        message: e.message,
                        seeds: e.seeds,
                    })?;
                let png = generated
                    .image_data_url
                    .split(',')
                    .nth(1)
                    .map(|s| s.to_string())
                    .ok_or_else(|| t4::ItemFail::Process {
                        message: "생성 결과가 data URL이 아니다".into(),
                    })?;
                Ok(t4::Generated {
                    png_base64: png,
                    seed: generated.seed,
                    attempts: 1,
                    params: generated.params,
                })
            }
        },
    )
    .await?;
    if let Some(dir) = output_dir {
        let deliverable = report
            .deliverable
            .as_ref()
            .ok_or("납품물이 조립돼 있지 않다 (No Silent Fallback)")?;
        // 기록 직후 재검증용 지문 — 마스터 스틸이 이 플로우가 읽은 유일한
        // 로컬 입력이다. output_dir이 정션으로 마스터를 덮어쓰려 하면 잡는다.
        let mut guard = crate::recovery::InputGuard::new();
        guard
            .fingerprint(std::path::Path::new(&master_path))
            .map_err(|e| format!("마스터 스틸 지문 실패: {e}"))?;
        let written = unity_meta::write_deliverable(
            std::path::Path::new(&dir),
            deliverable,
            Some(&guard),
        )?;
        eprintln!("assetsmith: t5 deliverable written to {}", written.display());
    }
    Ok(report)
}

// ── 걷기 HD — 기존 시트 뼈대 추출 후 ControlNet 프레임별 재생성 ─────────
//
// walk_cnet 모듈(마일스톤 '원본 크게', 카드 2026-12-12)의 명령 계층. t5의
// 4walk 생성 경로는 건드리지 않는다 — 소스 시트가 제공되면 그대로 쓰고,
// 없으면 t5를 한 번 구동해 512² 원본을 얻는다(출처는 리포트 skeleton_source
// 로 명시 기록 — 조용한 폴백이 아니라 기록된 소스 생산이다).

/// walk_cnet 실경로 클로저 — 매트된 셀 업로드 → DW 추출 그래프 → 스켈레톤
/// PNG 바이트. (seed는 여기서 쓰지 않는다 — 클로저 검증 계약의 자리만 둔다.)
async fn walk_hd_extract_cell(
    manager: &ComfyManager,
    port: u16,
    cell_png: Vec<u8>,
) -> Result<Vec<u8>, t4::ItemFail> {
    use base64::Engine;
    let name = manager
        .upload_reference_bytes(&cell_png, "png")
        .await
        .map_err(|e| t4::ItemFail::Process {
            message: e.message().to_string(),
        })?;
    let workflow = walk_cnet::build_extraction_workflow(&name);
    let client_id = format!("assetsmith-{}", uuid::Uuid::new_v4());
    let result = regen::post_and_wait(port, &client_id, &workflow).await;
    match result {
        Ok(g) => base64::engine::general_purpose::STANDARD
            .decode(g.image_data_url.split(',').nth(1).unwrap_or(""))
            .map_err(|e| t4::ItemFail::Process {
                message: format!("스켈레톤 base64 디코딩 실패: {e}"),
            }),
        Err(e) => Err(t4::ItemFail::Process {
            message: e.message().to_string(),
        }),
    }
}

/// walk_cnet 실경로 클로저 — 뼈대·네거티브로 ControlNet 프레임 생성.
#[allow(clippy::too_many_arguments)]
async fn walk_hd_generate_frame(
    manager: &ComfyManager,
    port: u16,
    master_reference_name: &str,
    prompt: String,
    negative: String,
    skeleton_png: Vec<u8>,
    seed: u64,
) -> Result<t4::Generated, t4::ItemFail> {
    use base64::Engine;
    let skeleton_name = manager
        .upload_reference_bytes(&skeleton_png, "png")
        .await
        .map_err(|e| t4::ItemFail::Process {
            message: e.message().to_string(),
        })?;
    let workflow = walk_cnet::build_generation_workflow(
        &skeleton_name,
        master_reference_name,
        &prompt,
        &negative,
        seed,
    );
    let client_id = format!("assetsmith-{}", uuid::Uuid::new_v4());
    let result = regen::post_and_wait(port, &client_id, &workflow).await;
    match result {
        Ok(g) => {
            let bytes = base64::engine::general_purpose::STANDARD
                .decode(g.image_data_url.split(',').nth(1).unwrap_or(""))
                .map_err(|e| t4::ItemFail::Process {
                    message: format!("프레임 base64 디코딩 실패: {e}"),
                })?;
            Ok(t4::Generated {
                png_base64: base64::engine::general_purpose::STANDARD.encode(&bytes),
                seed: g.seed,
                attempts: 1,
                params: serde_json::json!({ "walk_hd": true }),
            })
        }
        Err(e) => Err(t4::ItemFail::Process {
            message: e.message().to_string(),
        }),
    }
}

/// 기본 한 장 승인본(신원) + 기존 4walk 시트(동작 뼈대 소스) → DW 뼈대 추출 →
/// ControlNet(xinsir 포즈·strength 1.0) 프레임별 1024² 생성 → 셀 1024 시트.
/// 소스 시트 경로가 없으면 t5(4walk 폴백, 존치)를 한 번 구동해 512² 원본을
/// 생산하고 출처를 리포트에 명시한다. 진행은 `walk-hd-progress` 이벤트로
/// 스트리밍된다(16프레임 — 수 분 소요, 진행 표시 필수).
#[tauri::command]
#[allow(clippy::too_many_arguments)]
async fn walk_generate_hd_sheet(
    state: tauri::State<'_, ComfyManager>,
    app: tauri::AppHandle,
    master_still_path: String,
    character_prompt: String,
    source_sheet_path: Option<String>,
    negative: Option<String>,
    seed: Option<u64>,
    cell_size: Option<u32>,
    asset_id: Option<String>,
    detail_bias: Option<bool>,
    output_dir: Option<String>,
) -> Result<walk_cnet::WalkHdReport, String> {
    use base64::Engine;
    use tauri::Emitter;
    let master_path = master_still_path.trim().to_string();
    if master_path.is_empty() || !std::path::Path::new(&master_path).is_file() {
        return Err(format!("기본 승인본(마스터 스틸)을 못 읽는다: {master_path}"));
    }
    let cell_size = cell_size.unwrap_or(1024);
    if cell_size != 1024 {
        return Err(format!(
            "cell_size {cell_size}는 걷기 HD 트랙의 프리셋 밖이다 — 1024다 (클램프 금지)"
        ));
    }
    let negative = negative.unwrap_or_else(|| DEFAULT_DIRECTION_NEGATIVE.to_string());
    let detail_bias = detail_bias.unwrap_or(true);
    let asset = asset_id.unwrap_or_else(|| "walk-hd".to_string());
    let manager = state.inner();

    // 소스 시트 — 제공되면 그것(기존 4walk 런 원본), 없으면 t5 폴백 1회.
    let (source_bytes, source_provenance) = match source_sheet_path.as_deref().map(str::trim) {
        Some(path) if !path.is_empty() => {
            if !std::path::Path::new(path).is_file() {
                return Err(format!("소스 시트를 못 읽는다: {path}"));
            }
            (
                std::fs::read(path).map_err(|e| format!("소스 시트 읽기 실패: {e}"))?,
                format!("provided:{path}"),
            )
        }
        _ => {
            app.emit(
                "walk-hd-progress",
                serde_json::json!({ "stage": "source", "detail": "t5-4walk", "phase": "generating" }),
            )
            .ok();
            let master_bytes = std::fs::read(&master_path)
                .map_err(|e| format!("기본 승인본 읽기 실패: {e}"))?;
            let img = image::load_from_memory(&master_bytes)
                .map_err(|e| format!("기본 승인본 디코딩 실패: {e}"))?
                .to_rgba8();
            let (mw, mh) = (img.width() as usize, img.height() as usize);
            let report = t5::run_t5(
                img.into_raw(),
                mw,
                mh,
                character_prompt.trim(),
                &t5::DIRECTIONS_ALL,
                4,
                32,
                &asset,
                "keyboard",
                detail_bias,
                |stage, detail| {
                    let _ = app.emit(
                        "t5-progress",
                        serde_json::json!({ "stage": stage, "detail": detail }),
                    );
                },
                |prompt, reference| {
                    let manager = manager;
                    let app = app.clone();
                    let negative = negative.clone();
                    let seed = seed;
                    async move {
                        let reference_name = match &reference {
                            t4::CutReference::Anchor(b64) => {
                                let bytes = base64::engine::general_purpose::STANDARD
                                    .decode(b64.as_bytes())
                                    .map_err(|e| t4::ItemFail::Process {
                                        message: format!("가이드 base64 디코딩 실패: {e}"),
                                    })?;
                                manager
                                    .upload_reference_bytes(&bytes, "png")
                                    .await
                                    .map_err(|e| t4::ItemFail::Generate {
                                        attempts: 1,
                                        message: e.message().to_string(),
                                        seeds: vec![],
                                    })?
                            }
                            t4::CutReference::Master(path) => manager
                                .upload_reference(path)
                                .await
                                .map_err(|e| t4::ItemFail::Generate {
                                    attempts: 1,
                                    message: e.message().to_string(),
                                    seeds: vec![],
                                })?,
                        };
                        let mut params = serde_json::Map::new();
                        params.insert("prompt".into(), serde_json::json!(prompt));
                        params.insert("negative".into(), serde_json::json!(negative));
                        // klein base 4B만 — distilled는 4walk 품질 파탄 (LoRA README).
                        params.insert("ckpt_name".into(), serde_json::json!(comfy::DEFAULT_KLEIN_BASE));
                        params.insert("lora_name".into(), serde_json::json!(comfy::DEFAULT_LORA_4WALK));
                        params.insert("lora_strength".into(), serde_json::json!(1.0));
                        params.insert("clip_name".into(), serde_json::json!(comfy::DEFAULT_CLIP_QWEN));
                        params.insert("vae_name".into(), serde_json::json!(comfy::DEFAULT_VAE_FLUX2));
                        params.insert("reference_image".into(), serde_json::json!(reference_name));
                        params.insert(
                            "seed".into(),
                            serde_json::json!(seed.unwrap_or_else(comfy::random_seed)),
                        );
                        let generated = manager
                            .generate(TemplateKind::T4Direction, params, app, None)
                            .await
                            .map_err(|e| t4::ItemFail::Generate {
                                attempts: e.attempts,
                                message: e.message,
                                seeds: e.seeds,
                            })?;
                        let png = generated
                            .image_data_url
                            .split(',')
                            .nth(1)
                            .map(|s| s.to_string())
                            .ok_or(t4::ItemFail::Process {
                                message: "생성 결과가 data URL이 아니다".into(),
                            })?;
                        Ok(t4::Generated {
                            png_base64: png,
                            seed: generated.seed,
                            attempts: 1,
                            params: generated.params,
                        })
                    }
                },
            )
            .await
            .map_err(|e| format!("t5 폴백 소스 생산 실패(4walk 경로 존치): {e}"))?;
            // t5의 512² 원본 — 매트 전 생성 원본. T5Report에 남는다(증거).
            let raw = report
                .raw_sheet_png_base64
                .as_ref()
                .ok_or("t5 폴백이 512² 원본을 남기지 않았다 (loud)")?;
            let bytes = base64::engine::general_purpose::STANDARD
                .decode(raw.as_bytes())
                .map_err(|e| format!("t5 512² 원본 디코딩 실패: {e}"))?;
            (bytes, "t5-4walk-generated".to_string())
        }
    };

    // 마스터 참조 업로드 — 프레임마다 같은 승인본 하나(카드 ③).
    let master_name = manager
        .upload_reference(&master_path)
        .await
        .map_err(|e| format!("기본 승인본 업로드 실패: {}", e.message()))?;
    let port = manager.runtime_info()["port"].as_u64().unwrap_or(8188) as u16;

    let report = walk_cnet::run_walk_hd(
        &source_bytes,
        &source_provenance,
        character_prompt.trim(),
        &negative,
        &walk_cnet::DIRECTIONS_ALL,
        4,
        cell_size as usize,
        &asset,
        "keyboard",
        detail_bias,
        |stage, detail, phase| {
            let _ = app.emit(
                "walk-hd-progress",
                serde_json::json!({ "stage": stage, "detail": detail, "phase": phase }),
            );
        },
        |cell_png| {
            let manager = manager;
            async move { walk_hd_extract_cell(manager, port, cell_png).await }
        },
        |prompt, frame_negative, skeleton_png, frame_seed| {
            let manager = manager;
            let master_name = master_name.clone();
            async move {
                walk_hd_generate_frame(
                    manager,
                    port,
                    &master_name,
                    prompt,
                    frame_negative,
                    skeleton_png,
                    frame_seed,
                )
                .await
            }
        },
    )
    .await?;
    if let Some(dir) = output_dir {
        let deliverable = report
            .deliverable
            .as_ref()
            .ok_or("납품물이 조립돼 있지 않다 (No Silent Fallback)")?;
        let mut guard = crate::recovery::InputGuard::new();
        guard
            .fingerprint(std::path::Path::new(&master_path))
            .map_err(|e| format!("기본 승인본 지문 실패: {e}"))?;
        let written = unity_meta::write_deliverable(
            std::path::Path::new(&dir),
            deliverable,
            Some(&guard),
        )?;
        eprintln!("assetsmith: walk-hd deliverable written to {}", written.display());
    }
    Ok(report)
}

// ── T6 타일·타일셋 (M3 — 시밀러 합성·blob 47컷·G8 이음새 게이트) ────────

/// 프롬프트 → SDXL 타일 1장 → G8 이음새 실측(어긋남 픽셀 수) → 오프셋 블렌드
/// 시밀러 합성(노드가 없는 설치의 결정론 대안 — 조사 2026-12-11) → G8 재측정
/// → 프리셋 스냅 → blob 47+풀타일 48컷 파생 → 시트 조립. 타일은 매트 경로
/// 아님(크로마 없음 — 원본 텍스처 유지).
#[tauri::command]
async fn t6_generate_tileset(
    state: tauri::State<'_, ComfyManager>,
    app: tauri::AppHandle,
    prompt: String,
    negative: Option<String>,
    seed: Option<u64>,
    tile_size: Option<u32>,
    asset_id: Option<String>,
    output_dir: Option<String>,
) -> Result<serde_json::Value, String> {
    use base64::Engine;
    use tauri::Emitter;
    let tile_size = tile_size.unwrap_or(32);
    if tile_size != 16 && tile_size != 32 {
        return Err(format!("tile_size {tile_size}는 프리셋 밖이다 — 16|32 중 하나다"));
    }
    let manager = state.inner();
    let negative = negative.unwrap_or_else(|| DEFAULT_NEGATIVE.to_string());
    let asset = asset_id.unwrap_or_else(|| "t6-tileset".to_string());
    let _ = app.emit("t6-progress", serde_json::json!({"stage": "tile", "detail": "generating"}));
    let mut params = serde_json::Map::new();
    params.insert("prompt".into(), serde_json::json!(prompt.trim()));
    params.insert("negative".into(), serde_json::json!(negative));
    params.insert("width".into(), serde_json::json!(1024));
    params.insert("height".into(), serde_json::json!(1024));
    params.insert("seed".into(), serde_json::json!(seed.unwrap_or_else(comfy::random_seed)));
    ensure_param(&mut params, &template::required_params(TemplateKind::T6Tile.json())?, "ckpt_name", || serde_json::json!(comfy::DEFAULT_CHECKPOINT));
    ensure_param(&mut params, &template::required_params(TemplateKind::T6Tile.json())?, "lora_name", || serde_json::json!(comfy::DEFAULT_LORA));
    ensure_param(&mut params, &template::required_params(TemplateKind::T6Tile.json())?, "lora_strength_model", || serde_json::json!(0.8));
    ensure_param(&mut params, &template::required_params(TemplateKind::T6Tile.json())?, "lora_strength_clip", || serde_json::json!(1.0));
    let generated = manager
        .generate(TemplateKind::T6Tile, params, app.clone(), None)
        .await
        .map_err(|e| format!("타일 생성 실패({}회 시도): {}", e.attempts, e.message))?;
    let png = generated
        .image_data_url
        .split(',')
        .nth(1)
        .map(|s| s.to_string())
        .ok_or("생성 결과가 data URL이 아니다")?;
    let hd = base64::engine::general_purpose::STANDARD
        .decode(png.as_bytes())
        .map_err(|e| format!("타일 PNG 디코딩 실패: {e}"))?;
    let img = image::load_from_memory(&hd)
        .map_err(|e| format!("타일 재디코딩 실패: {e}"))?
        .to_rgba8();
    let (w, h) = (img.width() as usize, img.height() as usize);
    let raw = img.into_raw();

    // ① G8 — seamless 미적용 생성의 이음새 실측 (게이트 먼저, 최적화 나중).
    let _ = app.emit("t6-progress", serde_json::json!({"stage": "g8", "detail": "before"}));
    let before = gates::g8_inspect_seam(&raw, w, h, 48);

    // ② 오프셋 블렌드 시밀러 합성 (결정론 — Case 33).
    let _ = app.emit("t6-progress", serde_json::json!({"stage": "seamless", "detail": "offset-blend"}));
    let blended = tile::offset_blend_seamless(&raw, w, h, w / 8);
    let after = gates::g8_inspect_seam(&blended, w, h, 48);
    let g8_before = gates::g8_tile_seam(&before, &gates::GatePolicy { strict: false });
    let g8_after = gates::g8_tile_seam(&after, &gates::GatePolicy { strict: false });

    // ③ 프리셋 스냅 — tile_size 프리셋 (16|32).
    let _ = app.emit("t6-progress", serde_json::json!({"stage": "snap", "detail": "preset"}));
    // 타일은 bbox-crop하면 안 된다 — kcentroid 직접 호출로 정확히 프리셋 크기.
    let (tile_img, _tw, _th) =
        pixel::kcentroid_downscale(&blended, w, h, tile_size as usize, tile_size as usize, true);

    // ④ blob 47+풀타일 파생 (결정론) + 시트 조립.
    let _ = app.emit("t6-progress", serde_json::json!({"stage": "blob", "detail": "derive"}));
    let tiles = tile::derive_tileset_48(&tile_img, tile_size as usize);
    let deliverable =
        tile::assemble_tileset_sheet(&tiles, tile_size as usize, &asset)?;
    if let Some(dir) = output_dir {
        let written = unity_meta::write_deliverable(
            std::path::Path::new(&dir),
            &deliverable,
            None, // T6는 로컬 입력 파일이 없다 — 재검증 대상 지문 공집합
        )?;
        eprintln!("assetsmith: t6 deliverable written to {}", written.display());
    }
    Ok(serde_json::json!({
        "tileSize": tile_size,
        "seed": generated.seed,
        "g8Before": {
            "wrapMismatchPx": before.wrap_mismatch_px,
            "seamMeanDist": before.seam_mean_dist,
            "interiorBaseline": before.interior_baseline,
            "continuous": before.continuous,
            "verdict": g8_before.verdict,
        },
        "g8After": {
            "wrapMismatchPx": after.wrap_mismatch_px,
            "seamMeanDist": after.seam_mean_dist,
            "interiorBaseline": after.interior_baseline,
            "continuous": after.continuous,
            "verdict": g8_after.verdict,
        },
        "cuts": tiles.len(),
        "sheetPngBase64": base64::engine::general_purpose::STANDARD.encode(&deliverable.sheet_png),
        "manifestJson": deliverable.manifest_json,
    }))
}

// ── T7 시밀러 텍스처 (M3 — T6 인프라 재사용·단독 PNG) ─────────────────

/// 프롬프트 → 512/1024 시밀러 텍스처 PNG 단건. 출력 2^n 강제(512/1024 외
/// loud reject — 조용한 리사이즈 금지). 매트 호출 없음 — 텍스처는 알파 없는
/// 원본. seamless는 오프셋 블렌드(T6 인프라), 이음새 검증은 G8Tile 재사용.
#[tauri::command]
async fn t7_generate_texture(
    state: tauri::State<'_, ComfyManager>,
    app: tauri::AppHandle,
    prompt: String,
    negative: Option<String>,
    seed: Option<u64>,
    size: Option<u32>,
    output_dir: Option<String>,
) -> Result<t7::T7Report, String> {
    use base64::Engine;
    use tauri::Emitter;
    let size = size.unwrap_or(512);
    let manager = state.inner();
    let negative = negative.unwrap_or_else(|| DEFAULT_NEGATIVE.to_string());
    let _ = app.emit(
        "t7-progress",
        serde_json::json!({"stage": "texture", "detail": "generating", "size": size}),
    );
    let report = t7::run_t7(
        prompt.trim(),
        size as usize,
        |stage, detail| {
            let _ = app.emit(
                "t7-progress",
                serde_json::json!({"stage": stage, "detail": detail}),
            );
        },
        |prompt, sz| {
            let manager = manager;
            let app = app.clone();
            let negative = negative.clone();
            let seed = seed;
            async move {
                let mut params = serde_json::Map::new();
                params.insert("prompt".into(), serde_json::json!(prompt));
                // 크로마 배경 리터럴 금지 — 배경이 곧 콘텐츠다 (Notes ③).
                params.insert("negative".into(), serde_json::json!(negative));
                params.insert("width".into(), serde_json::json!(sz));
                params.insert("height".into(), serde_json::json!(sz));
                params.insert(
                    "seed".into(),
                    serde_json::json!(seed.unwrap_or_else(comfy::random_seed)),
                );
                let required = match template::required_params(TemplateKind::T6Tile.json()) {
                    Ok(r) => r,
                    Err(e) => {
                        return Err(t4::ItemFail::Process {
                            message: format!("template introspection failed: {e}"),
                        })
                    }
                };
                ensure_param(
                    &mut params,
                    &required,
                    "ckpt_name",
                    || serde_json::json!(comfy::DEFAULT_CHECKPOINT),
                );
                ensure_param(
                    &mut params,
                    &required,
                    "lora_name",
                    || serde_json::json!(comfy::DEFAULT_LORA),
                );
                ensure_param(
                    &mut params,
                    &required,
                    "lora_strength_model",
                    || serde_json::json!(0.8),
                );
                ensure_param(
                    &mut params,
                    &required,
                    "lora_strength_clip",
                    || serde_json::json!(1.0),
                );
                let generated = manager
                    .generate(TemplateKind::T6Tile, params, app, None)
                    .await
                    .map_err(|e| t4::ItemFail::Generate {
                        attempts: e.attempts,
                        message: e.message,
                        seeds: e.seeds,
                    })?;
                let png = generated
                    .image_data_url
                    .split(',')
                    .nth(1)
                    .map(|s| s.to_string())
                    .ok_or_else(|| t4::ItemFail::Process {
                        message: "생성 결과가 data URL이 아니다".into(),
                    })?;
                Ok(t4::Generated {
                    png_base64: png,
                    seed: generated.seed,
                    attempts: 1,
                    params: generated.params,
                })
            }
        },
    )
    .await?;
    if let Some(dir) = output_dir {
        write_t7_texture_files(
            std::path::Path::new(&dir),
            report.size,
            &report.texture_png_base64,
            None, // T7은 로컬 입력 파일이 없다 — 공집합 지문(변형이 오면 실방어 자리)
        )?;
    }
    Ok(report)
}

/// T7 텍스처 파일 기록 + 기록 직후 재검증 (소건 재작업 연결 지점 ③).
///
/// `guard`가 있으면 기록된 텍스처의 실경로가 입력 지문 경로와 겹치면
/// 이번에 쓴 파일만 되돌리고 loud 실패한다. 현재 T7 플로우는 로컬 입력 파일이
/// 없어 명령은 None을 넘긴다(공집합 지문 — 검증 항상 Ok). 로컬 입력이 생기는
/// 변형(참조 기반 T7 등)이 오면 이 자리가 실방어가 된다. 테스트는 t7.rs.
fn write_t7_texture_files(
    dir: &std::path::Path,
    size: usize,
    texture_png_base64: &str,
    guard: Option<&crate::recovery::InputGuard>,
) -> Result<(), String> {
    use base64::Engine;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(texture_png_base64.as_bytes())
        .map_err(|e| format!("텍스처 base64 디코딩 실패: {e}"))?;
    std::fs::create_dir_all(dir).map_err(|e| format!("출력 폴더 생성 실패: {e}"))?;
    let written = dir.join(format!("t7-texture-{size}.png"));
    // 사전 스냅샷 — 기록이 입력 파일을 덮어쓴 경우(정션 착지) 원본 내용 복원용.
    let snapshot = std::fs::read(&written).ok();
    std::fs::write(&written, &bytes).map_err(|e| format!("텍스처 저장 실패: {e}"))?;
    if let Some(guard) = guard {
        if let Err(e) = guard.verify_output_after_write(&written) {
            match snapshot {
                Some(old) => {
                    let _ = std::fs::write(&written, &old); // 덮어쓴 입력 내용 복원
                }
                None => {
                    let _ = std::fs::remove_file(&written);
                }
            }
            return Err(format!(
                "텍스처 기록 후 겹침 재검증 실패 — 기록 롤백(스냅샷 복원, 입력 내용 보존): {e}"
            ));
        }
    }
    eprintln!("assetsmith: t7 texture written to {}", written.display());
    Ok(())
}

// ── T8 절차 VFX (M3 — CPU 결정론 시뮬·시트/APNG·loopcheck) ─────────────

/// 파라미터(색·강도) → 불·연기·물 VFX 프레임 → loopcheck 루프 판정 → 시트
/// 또는 APNG. CPU 결정론(Pixelbolt식 — ComfyUI 불필요), 매트·팔레트 경로
/// 아님(알파 직접 생산). walk_status 어휘와 별개로 **loop · partial ·
/// one-shot** 판정은 loopcheck 수학이 담당한다.
#[tauri::command]
async fn t8_generate_vfx(
    app: tauri::AppHandle,
    kind: String,
    seed: Option<u64>,
    frames: Option<usize>,
    intensity: Option<f64>,
    cell_size: Option<u32>,
    asset_id: Option<String>,
    output_dir: Option<String>,
) -> Result<serde_json::Value, String> {
    use base64::Engine;
    use tauri::Emitter;
    let vfx_kind = vfx::VfxKind::from_str(&kind)
        .ok_or_else(|| format!("모르는 VFX 종류 '{kind}' — fire|smoke|water 중 하나다 (loud reject)"))?;
    let cell_size = cell_size.unwrap_or(32);
    if cell_size != 16 && cell_size != 32 {
        return Err(format!("cell_size {cell_size}는 프리셋 밖이다 — 16|32 중 하나다"));
    }
    let mut params = vfx::VfxParams::default_for(vfx_kind, seed.unwrap_or_else(|| {
        // 시드 미지정 — T8은 CPU 결정론이므로 u64 max에서 파생하는 결정론 기본.
        crate::unity_meta::fnv1a64(kind.as_bytes())
    }));
    if let Some(f) = frames {
        if f < 4 || f > 32 {
            return Err(format!("frames {f}는 범위 밖이다 — 4~32 (loud reject)"));
        }
        params.frames = f;
    }
    if let Some(v) = intensity {
        if !(0.0..=2.0).contains(&v) {
            return Err(format!("intensity {v}는 범위 밖이다 — 0.0~2.0 (loud reject, 클램프 금지)"));
        }
        params.intensity = v;
    }
    let asset = asset_id.unwrap_or_else(|| format!("t8-{}", vfx_kind.as_str()));
    let _ = app.emit("t8-progress", serde_json::json!({"stage": "render", "detail": kind}));
    let frames = vfx::render_frames(&params, cell_size as usize, cell_size as usize);

    // 루프 판정 — T8의 핵심 가치 (loopcheck 수학, 조사 E 이식).
    let refs: Vec<&(usize, usize, Vec<u8>)> = frames.iter().collect();
    let loop_report = loopcheck::judge(&refs);
    let _ = app.emit(
        "t8-progress",
        serde_json::json!({"stage": "loopcheck", "detail": loop_report.kind.as_str()}),
    );

    // 시트 조립 (SheetLayout 재사용 — 2^n).
    let deliverable =
        vfx::assemble_vfx_sheet(&frames, cell_size as usize, &asset)?;
    // APNG — 시트 선택지.
    let apng = vfx::encode_apng(&frames, 80).ok();
    if let Some(dir) = output_dir {
        let d = std::path::PathBuf::from(&dir);
        std::fs::create_dir_all(&d).map_err(|e| format!("출력 폴더 생성 실패: {e}"))?;
        let sheet = d.join(format!("t8-{}-sheet.png", vfx_kind.as_str()));
        std::fs::write(&sheet, &deliverable.sheet_png)
            .map_err(|e| format!("시트 저장 실패: {e}"))?;
        let written = d.join(format!("t8-{}-manifest.json", vfx_kind.as_str()));
        std::fs::write(&written, &deliverable.manifest_json)
            .map_err(|e| format!("manifest 저장 실패: {e}"))?;
        if let Some(apng_bytes) = &apng {
            let ap = d.join(format!("t8-{}-anim.png", vfx_kind.as_str()));
            std::fs::write(&ap, apng_bytes).map_err(|e| format!("APNG 저장 실패: {e}"))?;
        }
        eprintln!("assetsmith: t6-style deliverable written to {}", d.display());
    }
    Ok(serde_json::json!({
        "kind": vfx_kind.as_str(),
        "seed": params.seed,
        "intensity": params.intensity,
        "frames": frames.len(),
        "cellSize": cell_size,
        "loop": loop_report,
        "sheetPngBase64": base64::engine::general_purpose::STANDARD.encode(&deliverable.sheet_png),
        "apngBytes": apng.as_ref().map(|a| a.len()),
    }))
}

// ── 생성 큐 매니저 (M3 — GPU 열거 배분·우선순위 큐·복원) ───────────────

/// GPU 열거 → 인스턴스 배분 계획. 실기 list_gpus() 결과를 plan_instances에
/// 넣어 결정론 배분을 얻는다 (0대 none·1대 single·n대 multi — AC#1).
#[tauri::command]
fn queue_gpu_plan() -> Result<queue::GpuPlan, String> {
    let gpus = comfy::list_gpus()?;
    Ok(queue::plan_instances(gpus.len()))
}

/// 큐 스냅샷 — UI 조회.
#[tauri::command]
fn queue_list(state: tauri::State<'_, queue::QueueStore>) -> Result<Vec<queue::QueueItem>, String> {
    state.all()
}

/// 큐 항목 제출.
#[tauri::command]
fn queue_enqueue(
    state: tauri::State<'_, queue::QueueStore>,
    name: String,
    kind: String,
    priority: Option<i64>,
    payload: Option<serde_json::Value>,
) -> Result<i64, String> {
    if name.trim().is_empty() {
        return Err("이름이 비어 있다 — 큐 항목 식별 필요 (loud reject)".into());
    }
    let priority = priority.unwrap_or(100);
    if !(0..=1000).contains(&priority) {
        return Err(format!("priority {priority}는 범위 밖이다 — 0~1000 (loud reject)"));
    }
    state.enqueue(
        name.trim(),
        &kind,
        priority,
        &payload.unwrap_or(serde_json::Value::Null),
    )
}

/// 우선순위 변경 — **대기(queued) 항목에만 적용**, 실행 중 항목 소급 불가
/// (명시 계약 — running이면 Ok(false), UI가 상태를 보여준다).
#[tauri::command]
fn queue_reprioritize(
    state: tauri::State<'_, queue::QueueStore>,
    id: i64,
    priority: i64,
) -> Result<bool, String> {
    if !(0..=1000).contains(&priority) {
        return Err(format!("priority {priority}는 범위 밖이다 — 0~1000"));
    }
    state.reprioritize(id, priority)
}

/// 큐 항목 → 생성 계획 — kind 라우팅 + payload→템플릿 파라미터 (순수 — 테스트 가능).
/// `None` = 생성 없는 작업(noop). `Err` = 라우팅 불가(loud reject — 조용한 스킵 금지).
/// 계약: kind "icon"은 payload.prompt 필수, width는 512|1024 프리셋.
pub(crate) fn queue_item_plan(
    item: &queue::QueueItem,
) -> Result<Option<(TemplateKind, serde_json::Map<String, serde_json::Value>)>, String> {
    match item.kind.as_str() {
        "noop" => Ok(None),
        "icon" => {
            let prompt = item
                .payload
                .get("prompt")
                .and_then(|p| p.as_str())
                .map(|s| s.trim().to_string());
            let prompt = match prompt {
                Some(p) if !p.is_empty() => p,
                _ => {
                    return Err(format!(
                        "icon 항목 '{}'에 payload.prompt가 없다 — 생성 불가 (loud reject)",
                        item.name
                    ))
                }
            };
            let (w, h) = match item.payload.get("width").and_then(|v| v.as_u64()) {
                None | Some(512) => (512u32, 512u32),
                Some(1024) => (1024u32, 1024u32),
                Some(other) => {
                    return Err(format!("width {other}는 프리셋 밖이다 — 512|1024 (loud reject)"))
                }
            };
            let mut params = serde_json::Map::new();
            params.insert(
                "prompt".into(),
                serde_json::json!(format!("{prompt}, pixelartstyle, centered single subject")),
            );
            params.insert("negative".into(), serde_json::json!(DEFAULT_NEGATIVE));
            params.insert("width".into(), serde_json::json!(w));
            params.insert("height".into(), serde_json::json!(h));
            // 항목마다 독립 시드 갱신 — 노드 캐시 함정 (Case 11).
            let seed_base = item
                .payload
                .get("seed_base")
                .and_then(|v| v.as_u64())
                .unwrap_or(0);
            params.insert(
                "seed".into(),
                serde_json::json!(seed_base + comfy::random_seed() % 1000),
            );
            params.insert("ckpt_name".into(), serde_json::json!(comfy::DEFAULT_CHECKPOINT));
            params.insert("lora_name".into(), serde_json::json!(comfy::DEFAULT_LORA));
            params.insert("lora_strength_model".into(), serde_json::json!(0.8));
            params.insert("lora_strength_clip".into(), serde_json::json!(1.0));
            Ok(Some((TemplateKind::T1Icon, params)))
        }
        other => Err(format!(
            "kind '{other}'에 연결된 worker가 없다 — icon|noop만 지원 (loud reject)"
        )),
    }
}

/// 큐 항목 1건의 실생성 worker — queue_drain 명령과 라이브 테스트가 공유한다
/// (live_batch_30 하네스와 동일 경로: ComfyManager::generate).
pub(crate) async fn queue_generate_item<R: tauri::Runtime>(
    manager: &ComfyManager,
    app: tauri::AppHandle<R>,
    item: &queue::QueueItem,
) -> Result<(), String> {
    match queue_item_plan(item)? {
        None => Ok(()),
        Some((kind, params)) => manager
            .generate(kind, params, app, None)
            .await
            .map(|_| ())
            .map_err(|e| format!("{}회 시도(시드 {:?}): {}", e.attempts, e.seeds, e.message)),
    }
}

/// 큐 드레인 — 대기 항목을 배분 계획대로 소비. worker는 실생성 연결(소건
/// 2026-12-12): kind "icon" → T1Icon 실생성(ComfyManager::generate —
/// live_batch_30 하네스와 동일 경로), "noop" → 생성 없는 작업, 미지정 → loud.
#[tauri::command]
async fn queue_drain(
    state: tauri::State<'_, queue::QueueStore>,
    comfy: tauri::State<'_, ComfyManager>,
    app: tauri::AppHandle,
    gpu_count: Option<usize>,
) -> Result<queue::QueueDrainReport, String> {
    let gpus = match gpu_count {
        Some(n) => n,
        None => comfy::list_gpus()?.len(),
    };
    let plan = queue::plan_instances(gpus);
    let store = state.inner();
    let manager = comfy.inner();
    queue::run_queue(store, &plan, |item, _port| {
        let manager = manager;
        let app = app.clone();
        async move { queue_generate_item(manager, app, &item).await }
    })
    .await
}

// ── Kenney 인덱서 (M4 — All-in-1 스캔·SQLite FTS5) ────────────────────

/// Kenney 팩 디렉터리 → FTS5 인덱스 스캔. 결정론(같은 팩 → 같은 인덱스).
#[tauri::command]
fn kenney_scan(
    _state: tauri::State<'_, queue::QueueStore>,
    pack_dir: String,
    source: Option<String>,
) -> Result<kenney_indexer::IndexStats, String> {
    if !std::path::Path::new(&pack_dir).is_dir() {
        return Err(format!("팩 디렉터리을 못 읽는다: {pack_dir}"));
    }
    let db_path = std::path::PathBuf::from("kenney_assets.sqlite");
    let conn = rusqlite::Connection::open(&db_path)
        .map_err(|e| format!("kenney DB 열기 실패: {e}"))?;
    kenney_indexer::scan_and_index(
        &conn,
        std::path::Path::new(&pack_dir),
        source.as_deref().unwrap_or("kenney.nl"),
        &|count, path| {
            if count % 1000 == 0 || count <= 5 {
                eprintln!("[kenney] indexed {count} — {path}");
            }
        },
    )
}

/// Kenney FTS5 검색 — 역할·스타일·크기·타일가능·텍스트 필터.
#[tauri::command]
fn kenney_search(
    query: Option<String>,
    role: Option<String>,
    style: Option<String>,
    size: Option<String>,
    tileable: Option<bool>,
) -> Result<Vec<kenney_indexer::KenneyAsset>, String> {
    let db_path = std::path::PathBuf::from("kenney_assets.sqlite");
    let conn = rusqlite::Connection::open(&db_path)
        .map_err(|e| format!("kenney DB 열기 실패: {e}"))?;
    kenney_indexer::search(
        &conn,
        query.as_deref(),
        role.as_deref(),
        style.as_deref(),
        size.as_deref(),
        tileable,
        200,
    )
}

/// 컨택트시트 생성 — 검색 결과 상위 N장을 NEAREST 그리드 PNG로 합성.
/// 반환: 그리드 PNG base64 + 셀별 좌표(클릭 → 셀 역매핑) + 검색 결과.
#[tauri::command]
fn kenney_contact_sheet(
    query: Option<String>,
    role: Option<String>,
    style: Option<String>,
    size: Option<String>,
    tileable: Option<bool>,
    pack_root: String,
    thumb_size: Option<usize>,
    cols: Option<usize>,
    max_cells: Option<usize>,
) -> Result<serde_json::Value, String> {
    let db_path = std::path::PathBuf::from("kenney_assets.sqlite");
    let conn = rusqlite::Connection::open(&db_path)
        .map_err(|e| format!("kenney DB 열기 실패: {e}"))?;
    let cs = kenney_indexer::generate_contact_sheet(
        &conn,
        query.as_deref(),
        role.as_deref(),
        style.as_deref(),
        size.as_deref(),
        tileable,
        std::path::Path::new(&pack_root),
        thumb_size.unwrap_or(64),
        cols.unwrap_or(6),
        max_cells.unwrap_or(24),
    )?;
    use base64::Engine;
    Ok(serde_json::json!({
        "pngBase64": base64::engine::general_purpose::STANDARD.encode(&cs.png_bytes),
        "cells": cs.cells,
        "cols": cs.cols,
        "cellSize": cs.cell_size,
    }))
}

/// 채택 → 출력 복사 + manifest (§4.5 — M4 완료기준 갭 해소).
/// 출력 루트 미지정 시 `<app_data_dir>/output` (dest는 그 아래 `kenney/<팩 상대경로>`).
/// 충돌 정책: 동일 내용 멱등 스킵, 다른 내용 loud reject (덮어쓰기·접미사 변경 없음).
#[tauri::command]
fn kenney_adopt(
    paths: Vec<String>,
    pack_root: String,
    out_root: Option<String>,
) -> Result<adopt::AdoptReport, String> {
    if pack_root.trim().is_empty() {
        return Err("팩 루트가 비었다 — 검색에 쓴 packRoot를 그대로 쓴다 (loud reject)".into());
    }
    let pack = std::path::PathBuf::from(pack_root.trim());
    let out = match out_root {
        Some(s) if !s.trim().is_empty() => std::path::PathBuf::from(s.trim()),
        _ => kenney_indexer::app_data_dir().join("output"),
    };
    adopt::adopt(&paths, &pack, &out)
}

/// Kenney 인덱스 통계./// Kenney 인덱스 통계.
#[tauri::command]
fn kenney_stats() -> Result<kenney_indexer::IndexStats, String> {
    let db_path = std::path::PathBuf::from("kenney_assets.sqlite");
    let conn = rusqlite::Connection::open(&db_path)
        .map_err(|e| format!("kenney DB 열기 실패: {e}"))?;
    kenney_indexer::index_stats(&conn, "kenney.nl")
}

// ── 미리보기 (M-화면재구성 — 경로만 보이던 곳에 실제 그림, 설계 §6·§11) ──

/// 파일 경로 → 축소 PNG data_url + 가로세로. png·jpg·webp(내용 판정)만 열고
/// 긴 변은 max_edge(기본 512, 상한 2048) 이하로 줄인다 — 큰 파일도 화면이
/// 느려지지 않게. 읽기 전용 — 디스크에 아무것도 쓰지 않는다.
#[tauri::command]
fn image_preview(path: String, max_edge: Option<u32>) -> Result<serde_json::Value, String> {
    preview::image_preview_data(&path, max_edge)
}

/// 결과 저장 — data:image/png;base64 data URL → 앱 데이터 폴더 아래
/// 작업/<kind>/<label>-<시각>.png → {path}. 같은 이름 절대 미덮어쓰기(연번),
/// kind 화이트리스트·label 살균은 preview.rs가 담당한다.
#[tauri::command]
/// 승인본 저장 + PNG 봉투 ('승인본 PNG 봉투' 카드) — meta_json(생성 설정 JSON)이
/// 넘어오면 iTXt 청크 2개('parameters'·'assetsmith')를 기록한다. 승인 3경로만
/// 넘기는 세션 후보 단계(보존 정책)는 파일을 쓰지 않는다. meta 가 없으면 청크
/// 없이 기존 계약 그대로(옛 호출부 호환).
fn save_result(
    data_url: String,
    kind: String,
    label: String,
    meta_json: Option<String>,
) -> Result<serde_json::Value, String> {
    preview::save_result_with_meta_into(
        &kenney_indexer::app_data_dir(),
        &data_url,
        &kind,
        &label,
        meta_json.as_deref(),
    )
}

/// 보존함 목록 ('보존함 목록 — 저장 그림 열거 invoke' 카드) — 작업 폴더의 저장
/// 그림을 기본 메타(경로·kind·라벨·mtime·size)와 함께 mtime 최신순으로 열거한다.
/// 보존 정책(승인본만 파일)이 적용된 뒤 작업 폴더는 승인 이력이므로, 이 목록이
/// 보존함 브라우저의 뒷단이다. 부재 폴더·빈 결과는 오류가 아니라 빈 목록이다.
/// 러스트 상태 없음 — 파일 시스템 열거만 한다(저장 계약·파일명 규칙 불변).
#[tauri::command]
fn list_saved_images() -> Result<Vec<preview::SavedImageEntry>, String> {
    preview::list_saved_images_into(&kenney_indexer::app_data_dir(), preview::LIST_SAVED_CAP)
}

/// Unity 납품 3종 저장 — unity_generate_deliverable 결과(시트 PNG·meta·manifest)를
/// 한 묶음으로 기록한다. 실제 기록은 unity_meta::write_deliverable 을 재사용
/// (<base>/curated/ 아래 sheet.png·sheet.png.meta·manifest.json). target_dir 가
/// 있으면 <target_dir>/<label>/curated/, 없으면 앱 데이터 작업 폴더
/// 작업/<kind>/<label>-<시각>/curated/ (save_result 이름 규칙).
#[tauri::command]
fn save_unity_deliverable(
    target_dir: Option<String>,
    kind: String,
    label: String,
    sheet_png_base64: String,
    sheet_meta_yaml: String,
    manifest_json: String,
) -> Result<serde_json::Value, String> {
    preview::save_unity_deliverable_into(
        &kenney_indexer::app_data_dir(),
        target_dir.as_deref(),
        &kind,
        &label,
        &sheet_png_base64,
        &sheet_meta_yaml,
        &manifest_json,
    )
}

// ── Review 큐레이션 (M2 — 사이드카·지문·409 계약) ─────────────────────

fn resolve_run(run_dir: &str) -> Result<(std::path::PathBuf, curation::RunManifest, curation::FramesManifest), String> {
    let dir = std::path::PathBuf::from(run_dir);
    let run = curation::load_run(&dir).map_err(|e| e.to_string())?;
    let manifest = curation::load_frames_manifest(&dir).map_err(|e| e.to_string())?;
    Ok((dir, run, manifest))
}

/// 런 스냅샷 — Review 화면이 한 번 받는 것. 격자 피치는 여기서 **서버 1회**
/// 측정한다(계약 ⑪ — 검출은 서버, 워프만 클라 미러). 표시 계약 4요소의
/// 충족 여부도 함께 돌려 화면 기동 시 self-report 한다.
// ── 부분 재생성 (마일스톤 '다시 그리기' — 마스크 인페인트 단순 경로) ──────

/// 마스크 칠한 부분만 다시 그린다 — 원본 승인본 + 마스크 + 부분 프롬프트에서
/// 후보 1~4장을 만든다. 그래프는 실증(2026-12-12)의 단순 경로 그대로
/// (regen.rs — 노드별 단위 시험이 실증 문서 §3 과 대조한다). 진행은 기존
/// comfy-progress 이벤트, 결과는 base64 data URL 로 프론트에 — 저장(파일 기록)
/// 은 프론트의 승인 흐름(save_result)이 한다.
#[tauri::command]
async fn partial_regen(
    state: tauri::State<'_, ComfyManager>,
    app: tauri::AppHandle,
    original_path: String,
    mask_png_base64: String,
    prompt: String,
    negative: Option<String>,
    denoise: f64,
    seed: Option<u64>,
    count: Option<u32>,
) -> Result<regen::RegenReport, String> {
    let args = regen::RegenArgs {
        original_path,
        mask_png_base64,
        prompt,
        negative,
        denoise,
        seed,
        count: count.unwrap_or(regen::DEFAULT_COUNT),
    };
    regen::run_regen(state.inner(), app, args).await
}

// ── T4 4방향 정지 (M3 — 2단계 앵커 + shared 팔레트) ───────────────────

/// T4 컷 생성 1회 — 참조 결합(스테이지1: 마스터 파일, 스테이지2: 앵커 바이트) →
/// T4DirectionSdxl 템플릿 생성(hassaku SDXL 1024² 정사각) → PNG base64 추출.
/// 4방향 경로(t4_generate_sheet)와 단일 방향 경로(t4_direction_single)가 같은
/// 조립을 쓴다('앞 뷰 칸에서 이 뷰만 다시 그리기' 카드 — 계약 불변, 조립만 공유).
async fn generate_t4_cut(
    manager: &ComfyManager,
    app: tauri::AppHandle,
    item: crate::batch::BatchItem,
    reference: t4::CutReference,
    negative: String,
    seed: Option<u64>,
) -> Result<t4::Generated, t4::ItemFail> {
    use base64::Engine;
    // 참조 결합 — 스테이지1은 마스터 파일(경로가 참조명), 스테이지2는
    // 앵커 바이트. base 재부착은 드라이버가 구조적으로 못 하게 한다.
    let reference_name = match &reference {
        t4::CutReference::Master(path) => manager
            .upload_reference(path)
            .await
            .map_err(|e| t4::ItemFail::Generate {
                attempts: 1,
                message: e.message().to_string(),
                seeds: vec![],
            })?,
        t4::CutReference::Anchor(b64) => {
            let bytes = base64::engine::general_purpose::STANDARD
                .decode(b64.as_bytes())
                .map_err(|e| t4::ItemFail::Process {
                    message: format!("앵커 base64 디코딩 실패: {e}"),
                })?;
            manager
                .upload_reference_bytes(&bytes, "png")
                .await
                .map_err(|e| t4::ItemFail::Generate {
                    attempts: 1,
                    message: e.message().to_string(),
                    seeds: vec![],
                })?
        }
    };
    let mut params = serde_json::Map::new();
    params.insert("prompt".into(), serde_json::json!(item.prompt));
    params.insert("negative".into(), serde_json::json!(negative));
    // 방향 본대 모델 — hassaku(Illustrious, SDXL 계열) 1024² 정사각
    // (카드 '방향 4장 고해상도', 2026-12-12). klein+4walk 경로는
    // t5 폴백과 T4Direction 템플릿에 존치된다.
    params.insert(
        "ckpt_name".into(),
        serde_json::json!(comfy::DEFAULT_CHECKPOINT_ILLUSTRIOUS),
    );
    params.insert("reference_image".into(), serde_json::json!(reference_name));
    // 유령 스프라이트 금지 조항(결함 1, 라이브 실측 정정 2026-12-12) —
    // 템플릿 접미사로 4컷 전부 적용. 후처리 안전망(prune_detached_blobs)과 두 겹.
    params.insert(
        "sprite_forbid".into(),
        serde_json::json!(t4::SPRITE_FORBID_CLAUSE),
    );
    // 시드+latent 조합 — latent는 템플릿이 1024² 정사각으로 고정
    // (참조를 ImageScale 1024²로 정사각화해 VAEEncode), 시드는
    // 지정 또는 무작위 (하나로 제한 금지 — 둘 다 고정 계약).
    params.insert(
        "seed".into(),
        serde_json::json!(seed.unwrap_or_else(comfy::random_seed)),
    );
    let generated = manager
        .generate(TemplateKind::T4DirectionSdxl, params, app, None)
        .await
        .map_err(|e| t4::ItemFail::Generate {
            attempts: e.attempts,
            message: e.message,
            seeds: e.seeds,
        })?;
    let png = generated
        .image_data_url
        .split(',')
        .nth(1)
        .map(|s| s.to_string())
        .ok_or_else(|| t4::ItemFail::Process {
            message: "생성 결과가 data URL이 아니다".into(),
        })?;
    Ok(t4::Generated {
        png_base64: png,
        seed: generated.seed,
        attempts: 1,
        params: generated.params,
    })
}

/// 승인된 마스터 스틸 → 4컷 정지 시트(front/left/right/back).
/// 스테이지1 앵커는 마스터 참조, 스테이지2는 앵커 참조(base 재부착 금지 —
/// 드라이버가 CutReference로 강제). 4컷은 shared 팔레트를 공유한다.
/// 진행은 t4-progress 이벤트, 전 컷 상태+방향 게이트(기록 전용)는 결과에.
#[tauri::command]
async fn t4_generate_sheet(
    state: tauri::State<'_, ComfyManager>,
    app: tauri::AppHandle,
    master_still_path: String,
    character_prompt: String,
    negative: Option<String>,
    seed: Option<u64>,
    cell_size: Option<u32>,
    asset_id: Option<String>,
    directions: Option<Vec<String>>,
    detail_bias: Option<bool>,
    output_dir: Option<String>,
) -> Result<t4::T4Report, String> {
    use tauri::Emitter;
    use base64::Engine;
    let master_path = master_still_path.trim().to_string();
    if master_path.is_empty() {
        return Err("마스터 스틸 경로가 비어 있다 — 승인된 스틸(또는 샘플)이 필요하다".into());
    }
    if !std::path::Path::new(&master_path).is_file() {
        return Err(format!("마스터 스틸을 못 읽는다: {master_path}"));
    }
    let cell_size = cell_size.unwrap_or(32);
    // 1024 = HD 방향 셀 — 기본 한 장과 같은 해상도로 각 방향을 생성하고 승인
    // 단위로 삼는다(카드 '방향 4장 고해상도', 2026-12-12). 1024는 32·64·128·256
    // 을 정수 나누어떨어지므로 다음 카드 '내보내기 축소 규격'과도 정합이다.
    if cell_size != 16 && cell_size != 32 && cell_size != 1024 {
        return Err(format!(
            "cell_size {cell_size}는 프리셋 밖이다 — 16|32|1024 중 하나다"
        ));
    }
    let dirs: Vec<t4::Direction> = match directions {
        None => t4::DIRECTIONS_ALL.to_vec(),
        Some(list) => {
            let mut out = Vec::new();
            for d in &list {
                let dir = t4::Direction::from_str(d).ok_or_else(|| {
                    format!("모르는 방향 '{d}' — front|left|right|back 중 하나다 (loud reject)")
                })?;
                if !out.contains(&dir) {
                    out.push(dir);
                }
            }
            if out.is_empty() {
                return Err("빈 방향 목록 — 최소 front가 필요하다".into());
            }
            out
        }
    };
    let manager = state.inner();
    let negative = negative.unwrap_or_else(|| DEFAULT_DIRECTION_NEGATIVE.to_string());
    let detail_bias = detail_bias.unwrap_or(true);
    let asset = asset_id.unwrap_or_else(|| "t4-sheet".to_string());
    let report = t4::run_t4(
        &master_path,
        character_prompt.trim(),
        &dirs,
        cell_size as usize,
        &asset,
        "keyboard",
        detail_bias,
        |stage, dir, phase| {
            let _ = app.emit(
                "t4-progress",
                serde_json::json!({ "stage": stage, "direction": dir, "phase": phase }),
            );
        },
        |item, reference| {
            let manager = manager;
            let app = app.clone();
            let negative = negative.clone();
            let seed = seed;
            async move {
                generate_t4_cut(manager, app, item, reference, negative, seed).await
            }
        },
    )
    .await?;
    if let Some(dir) = output_dir {
        let deliverable = report
            .deliverable
            .as_ref()
            .ok_or("납품물이 조립돼 있지 않다 (No Silent Fallback)")?;
        // 기록 직후 재검증용 지문 — 마스터 스틸이 이 플로우의 로컬 입력.
        let mut guard = crate::recovery::InputGuard::new();
        guard
            .fingerprint(std::path::Path::new(&master_path))
            .map_err(|e| format!("마스터 스틸 지문 실패: {e}"))?;
        let written = unity_meta::write_deliverable(
            std::path::Path::new(&dir),
            deliverable,
            Some(&guard),
        )?;
        eprintln!("assetsmith: t4 deliverable written to {}", written.display());
    }
    Ok(report)
}

// ── T4 단일 방향 정지 ('앞 뷰 칸에서 이 뷰만 다시 그리기' 카드) ──────────────
//
// 뷰 칸(앞·왼·오른·뒷) 하나만 다시 그린다: 기준 한 장(마스터 참조) + Direction
// 1개 → 1024² 한 장. run_t4 를 방향 1개로 구동한다 — 스테이지1 앵커(마스터
// 참조)가 곧 결과 컷이고 스테이지2 액션 컷은 요청이 없어 생략된다. 방향 프롬프트
// 고정 문구(2026-12-12 개정)·게이트(기록 전용)·후처리는 4방향 경로와 같은
// 코드다. 기존 t4_generate_sheet(4방향 한 번에)는 계약 불변.
/// 결과 — 단일 방향 1장(1024²)과 실제 생성 시드. 뷰 1칸 교체가 이 그림·시드로
/// 이뤄진다('한 장 생성' 카드의 시드 배지와 같은 데이터 흐름).
#[derive(serde::Serialize)]
struct T4SingleResult {
    direction: String,
    seed: u64,
    image_data_url: String,
}

#[tauri::command]
async fn t4_direction_single(
    state: tauri::State<'_, ComfyManager>,
    app: tauri::AppHandle,
    master_still_path: String,
    character_prompt: String,
    direction: String,
    negative: Option<String>,
    seed: Option<u64>,
    detail_bias: Option<bool>,
) -> Result<T4SingleResult, String> {
    use tauri::Emitter;
    let master_path = master_still_path.trim().to_string();
    if master_path.is_empty() {
        return Err("마스터 스틸 경로가 비어 있다 — 승인된 스틸(또는 샘플)이 필요하다".into());
    }
    if !std::path::Path::new(&master_path).is_file() {
        return Err(format!("마스터 스틸을 못 읽는다: {master_path}"));
    }
    let dir = t4::Direction::from_str(direction.trim()).ok_or_else(|| {
        format!(
            "모르는 방향 '{}' — front|left|right|back 중 하나다 (loud reject)",
            direction.trim()
        )
    })?;
    let manager = state.inner();
    let negative = negative.unwrap_or_else(|| DEFAULT_DIRECTION_NEGATIVE.to_string());
    let detail_bias = detail_bias.unwrap_or(true);
    let report = t4::run_t4(
        &master_path,
        character_prompt.trim(),
        &[dir],
        1024, // HD — 뷰 칸은 기준 한 장과 같은 해상도(카드 '방향 4장 고해상도')
        "t4-single",
        "keyboard",
        detail_bias,
        |stage, d, phase| {
            let _ = app.emit(
                "t4-progress",
                serde_json::json!({ "stage": stage, "direction": d, "phase": phase }),
            );
        },
        |item, reference| {
            let manager = manager;
            let app = app.clone();
            let negative = negative.clone();
            let seed = seed;
            async move {
                generate_t4_cut(manager, app, item, reference, negative, seed).await
            }
        },
    )
    .await?;
    // No Silent Fallback — 성공 컷의 실제 시드와 시트(=이 방향 원본 1024²)를 꺼낸다.
    let success = report
        .results
        .iter()
        .find(|r| r.status == "success")
        .ok_or_else(|| "단일 방향 생성이 실패했다 (No Silent Fallback)".to_string())?;
    let seed_actual = success
        .seed
        .ok_or_else(|| "성공 컷에 시드가 없다 (No Silent Fallback)".to_string())?;
    let sheet_b64 = report
        .sheet_png_base64
        .clone()
        .ok_or_else(|| "납품물이 조립돼 있지 않다 (No Silent Fallback)".to_string())?;
    Ok(T4SingleResult {
        direction: dir.as_str().to_string(),
        seed: seed_actual,
        image_data_url: format!("data:image/png;base64,{sheet_b64}"),
    })
}

#[tauri::command]
fn curation_open(run_dir: String) -> Result<serde_json::Value, String> {
    let (dir, run, manifest) = resolve_run(&run_dir)?;
    let revision = curation::run_revision(&dir);
    let (doc, report) =
        curation::load_report(&dir, &run, &manifest).map_err(|e| e.to_string())?;
    let mut states = Vec::new();
    let mut refs_missing: Vec<String> = Vec::new();
    let mut sourceless: Vec<String> = Vec::new();
    let mut grid_ok = run.cell.width > 0 && run.cell.height > 0;
    for rs in &run.states {
        let total = curation::frame_total(&manifest, &rs.name);
        let mut frames = Vec::new();
        let mut pixel_scale = 0i64;
        let mut has_any_frame = false;
        let mut has_orig = false;
        for i in 0..total {
            let canon = dir.join(format!("frames/{}/frame-{i}.png", rs.name));
            let orig = dir.join(format!("frames/{}/orig/frame-{i}.png", rs.name));
            let present = canon.is_file();
            let o = orig.is_file();
            has_any_frame |= present;
            has_orig |= o;
            if !pixel_scale_needs_skip(pixel_scale) {
                if present {
                    if let Ok(img) = image::open(&canon) {
                        let rgba = img.to_rgba8();
                        pixel_scale = pixel::detect_pixel_pitch(
                            rgba.as_raw(),
                            img.width() as usize,
                            img.height() as usize,
                            48,
                        );
                    }
                }
            }
            frames.push(serde_json::json!({
                "index": i,
                "present": present,
                "hasOrig": o,
            }));
        }
        if rs.materials.is_empty() {
            refs_missing.push(rs.name.clone());
        }
        if !has_orig {
            sourceless.push(rs.name.clone());
        }
        if has_any_frame && pixel_scale < 1 {
            grid_ok = false;
        }
        states.push(serde_json::json!({
            "name": rs.name,
            "direction": rs.direction,
            "fps": rs.fps,
            "materials": rs.materials,
            "total": total,
            "pixelScale": pixel_scale,
            "frames": frames,
        }));
    }
    let directions: Vec<String> = run
        .states
        .iter()
        .filter_map(|s| s.direction.clone())
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .collect();
    let anchors: Vec<curation::AnchorResolution> = directions
        .iter()
        .filter_map(|d| curation::resolve_anchor(&run, doc.as_ref(), &manifest, d))
        .collect();
    let base_ok = run
        .base
        .as_ref()
        .map(|b| dir.join(b).is_file())
        .unwrap_or(false);
    Ok(serde_json::json!({
        "runDir": run_dir,
        "runRevision": revision,
        "cell": run.cell,
        "base": run.base.as_ref().filter(|_| base_ok),
        "states": states,
        "curation": doc,
        "curationDropped": report.dropped,
        "anchorsStale": report.anchors_stale,
        "anchors": anchors,
        "bakeStamp": curation::read_bake_stamp(&dir),
        "contract": {
            "base": base_ok,
            "refsMissing": refs_missing,
            "grid": grid_ok,
            "sourceless": sourceless,
        },
    }))
}

fn pixel_scale_needs_skip(scale: i64) -> bool {
    scale >= 1 // 이미 쟀다 — 첫 실재 프레임 1회만 (계약 ⑪: 검출은 서버 1회)
}

/// 큐레이션 저장 — 낡은(또는 없는) run_revision 에코는 Revision(409 계약),
/// in-flight 재계산 중은 Busy(503 계약), 손상은 Corrupt. 조용한 덮어쓰기는
/// 없다.
#[tauri::command]
fn curation_save(
    run_dir: String,
    payload: curation::CurationDoc,
    manager: tauri::State<'_, curation::CurationManager>,
) -> Result<curation::SaveOutcome, curation::SaveError> {
    if !manager.try_begin_op() {
        return Err(curation::SaveError::busy(None));
    }
    let result = (|| {
        let (dir, run, manifest) = resolve_run(&run_dir).map_err(|e| curation::SaveError::io(e))?;
        curation::save(&dir, &run, &manifest, payload)
    })();
    manager.end_op();
    result
}

/// 런 안의 프레임 파일을 data URL로 — 화면이 프레임을 늘려 그릴 때 쓴다.
/// rel은 런 디렉터 안의 .png로 한정한다(경로 탈출 금지).
#[tauri::command]
fn curation_frame(run_dir: String, rel: String) -> Result<String, String> {
    let dir = std::path::PathBuf::from(&run_dir);
    if rel.split(['/', '\\']).any(|seg| seg == "..") {
        return Err("path escapes run dir".into());
    }
    let path = dir.join(&rel);
    if !path.is_file() {
        return Err(format!("not found: {rel}"));
    }
    if path.extension().and_then(|e| e.to_str()).map(|e| e != "png").unwrap_or(true) {
        return Err("only .png is served".into());
    }
    let bytes = std::fs::read(&path).map_err(|e| format!("{rel}: {e}"))?;
    use base64::Engine;
    Ok(format!(
        "data:image/png;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(bytes)
    ))
}

/// 성공한 굽기 직후 호출 — 현재 세대 도장. 미굽음 배지의 진실.
#[tauri::command]
fn curation_stamp_bake(run_dir: String) -> Result<curation::BakeStamp, String> {
    let dir = std::path::PathBuf::from(run_dir);
    curation::stamp_bake(&dir)
}

/// 데모 런 생성 — ComfyUI 없이 Review 화면을 검증할 수 있는 표준 픽스처
/// (2행 × 4프레임 + orig 쌍둥이 + 세그먼트 원료). 경로를 반환한다.
#[tauri::command]
fn sample_run_create(base_dir: String) -> Result<String, String> {
    let root = std::path::PathBuf::from(base_dir).join("curation-sample");
    std::fs::create_dir_all(root.join("frames")).map_err(|e| e.to_string())?;
    for (state, color, input_color) in [
        ("idle", 200u8, [200u8, 40, 40]),
        ("walk", 100u8, [40u8, 40, 200]),
    ] {
        for i in 0..4usize {
            write_sample_png(
                &root.join(format!("frames/{state}/frame-{i}.png")),
                64,
                64,
                [color + (i as u8) * 8, input_color[1], input_color[2], 255],
            );
            write_sample_png(
                &root.join(format!("frames/{state}/orig/frame-{i}.png")),
                128,
                128,
                [input_color[0], input_color[1], input_color[2], 255],
            );
        }
        write_sample_png(
            &root.join(format!("inputs/{state}.png")),
            256,
            256,
            [input_color[0], input_color[1], input_color[2], 255],
        );
    }
    let run_json = serde_json::json!({
        "version": 1, "kind": curation::RUN_KIND,
        "cell": {"width": 64, "height": 64},
        "base": "inputs/idle.png",
        "states": [
            {"name": "idle", "direction": "idle", "fps": 8,
             "materials": [{"role": "prompt", "label": "potion idle", "source": "seed:1234"}],
             "segments": [{"label": "primary", "start": 0, "frames": 4, "input": "inputs/idle.png"}]},
            {"name": "walk", "direction": "walk", "fps": 8,
             "materials": [{"role": "prompt", "label": "potion walk", "source": "seed:5678"}],
             "segments": [{"label": "primary", "start": 0, "frames": 4, "input": "inputs/walk.png"}]}
        ],
        "params": {"template": "t1_icon", "note": "sample run — curation demo"}
    });
    std::fs::write(
        root.join(curation::RUN_MANIFEST_FILENAME),
        serde_json::to_string_pretty(&run_json).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    let manifest = serde_json::json!({
        "rows": [
            {"state": "idle", "files": [
                "frames/idle/frame-0.png", "frames/idle/frame-1.png",
                "frames/idle/frame-2.png", "frames/idle/frame-3.png"]},
            {"state": "walk", "files": [
                "frames/walk/frame-0.png", "frames/walk/frame-1.png",
                "frames/walk/frame-2.png", "frames/walk/frame-3.png"]}
        ]
    });
    std::fs::write(
        root.join(curation::FRAMES_MANIFEST_REL),
        serde_json::to_string_pretty(&manifest).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    Ok(root.to_string_lossy().to_string())
}

fn write_sample_png(path: &std::path::Path, w: u32, h: u32, rgba: [u8; 4]) {
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let mut img = image::RgbaImage::new(w, h);
    for p in img.pixels_mut() {
        *p = image::Rgba(rgba);
    }
    let _ = img.save(path);
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
            .plugin(tauri_plugin_dialog::init())
        .manage(ComfyManager::default())
        .manage(queue::QueueStore::open(
            &kenney_indexer::app_data_dir().join("queue.sqlite"),
        ).unwrap_or_else(|_| queue::QueueStore::in_memory().unwrap()))
        .manage(curation::CurationManager::default())
        .invoke_handler(tauri::generate_handler![
            templates_list,
            matte_remove_background,
            pixel_snap_frame,
            unity_generate_deliverable,
            export_matte_preview,
            export_scaled_deliverable,
            comfy_status,
            comfy_start,
            comfy_stop,
            comfy_gpus,
            comfy_runtime_info,
            comfy_generate,
            partial_regen,
            batch_generate_icons,
            t4_generate_sheet,
            t4_direction_single,
            t5_generate_walksheet,
            t5_gate_get,
            t5_gate_set,
            walk_generate_hd_sheet,
            t6_generate_tileset,
            t7_generate_texture,
            t8_generate_vfx,
            kenney_scan,
            kenney_search,
            kenney_contact_sheet,
            kenney_adopt,
            kenney_stats,
            image_preview,
            save_result,
            list_saved_images,
            save_unity_deliverable,
            queue_gpu_plan,
            queue_list,
            queue_enqueue,
            queue_reprioritize,
            queue_drain,
            curation_open,
            curation_save,
            curation_frame,
            curation_stamp_bake,
            sample_run_create
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
