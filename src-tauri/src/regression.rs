//! T1~T8 통합 회귀 라이브 테스트 (M5 — 회귀 테스트 스위트 카드).
//!
//! **#[ignore] 전용** — `cargo test` 기본 실행에 절대 걸리지 않는다.
//! (라이브 테스트가 일반 테스트에 섞여 cargo test가 12분이 된 사고의 재발 방지.)
//! 실행: cargo test live_regression_t1_to_t8 --release -- --ignored --nocapture
//!
//! 각 템플릿을 실생성 1회씩 돌려 **후처리 → 게이트 → 딜리버러블**까지 가고,
//! 산출물은 **구조 단언**으로 검증한다(생성물은 시드 따라 달라지므로 바이트
//! 동일성은 쓰지 않는다):
//! - 셀 가시 픽셀 > 0 (α≥128)
//! - 프리셋 크기(16|32)·2^n 캔버스
//! - 매니페스트 필수 필드(schema_version·asset_id·rects·sheet.power_of_two)
//!
//! 경로별 실생성 수: T1(1) T2(2) T3(1) T3Ref(1) T4(2) T5(1) T6(1) T7(1) T8(0
//! — 절차형) = 10세대 + klein 콜드 로드. 소요 약 5~8분.

#[cfg(test)]
mod live_t1_to_t8 {
    use crate::batch::{BatchItem, Generated, ItemFail};
    use crate::t4::CutReference;
    use base64::Engine;
    use serde_json::Value;

    /// α≥128 가시 픽셀 수 — 셀 내용 존재의 구조 단언.
    fn visible_px(rgba: &[u8]) -> usize {
        rgba.chunks_exact(4).filter(|p| p[3] >= 128).count()
    }

    /// base64 PNG → (w, h, rgba) 구조 단언 디코더.
    fn decode_png(b64: &str, what: &str) -> (usize, usize, Vec<u8>) {
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(b64)
            .unwrap_or_else(|e| panic!("{what}: base64 디코딩 실패 {e}"));
        let img = image::load_from_memory(&bytes)
            .unwrap_or_else(|e| panic!("{what}: PNG 디코딩 실패 {e}"))
            .to_rgba8();
        (img.width() as usize, img.height() as usize, img.into_raw())
    }

    /// 매니페스트 필수 필드 — 딜리버러블 계약의 구조 단언.
    fn assert_manifest(manifest_json: &str, what: &str) {
        let v: Value =
            serde_json::from_str(manifest_json).unwrap_or_else(|e| panic!("{what}: manifest 파싱 실패 {e}"));
        assert!(!v["schema_version"].is_null(), "{what}: schema_version 없다");
        assert!(!v["asset_id"].is_null(), "{what}: asset_id 없다");
        assert!(
            v["rects"].as_array().map(|a| !a.is_empty()).unwrap_or(false),
            "{what}: rects 빈 배열"
        );
        assert_eq!(
            v["sheet"]["power_of_two"], true,
            "{what}: 시트는 2^n 캔버스여야 한다"
        );
        assert!(
            v["sheet"]["cell_width"] == 16 || v["sheet"]["cell_width"] == 32,
            "{what}: 셀은 프리셋 16|32 — {}",
            v["sheet"]["cell_width"]
        );
    }

    fn master_fixture() -> (usize, usize, Vec<u8>, Vec<u8>) {
        let path = std::env::temp_dir()
            .join("asm-chroma-exp")
            .join("master-fixture.png");
        let bytes = std::fs::read(&path).expect("master fixture — live_t4 등이 먼저 생성");
        let img = image::load_from_memory(&bytes).expect("fixture decode").to_rgba8();
        let size = (img.width() as usize, img.height() as usize);
        (size.0, size.1, img.into_raw(), bytes)
    }

    fn icon_render_closure(
        manager: std::rc::Rc<crate::comfy::ComfyManager>,
        handle: tauri::AppHandle<tauri::test::MockRuntime>,
    ) -> impl FnMut(usize, &BatchItem) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<Generated, ItemFail>>>> {
        move |_i, item| {
            let manager = manager.clone();
            let handle = handle.clone();
            let prompt = item.prompt.clone();
            Box::pin(async move {
                let mut params = serde_json::Map::new();
                params.insert("prompt".into(), serde_json::json!(prompt));
                params.insert("negative".into(), serde_json::json!(crate::DEFAULT_NEGATIVE));
                params.insert("width".into(), serde_json::json!(1024));
                params.insert("height".into(), serde_json::json!(1024));
                params.insert("seed".into(), serde_json::json!(crate::comfy::random_seed()));
                params.insert("ckpt_name".into(), serde_json::json!(crate::comfy::DEFAULT_CHECKPOINT));
                params.insert("lora_name".into(), serde_json::json!(crate::comfy::DEFAULT_LORA));
                params.insert("lora_strength_model".into(), serde_json::json!(0.8));
                params.insert("lora_strength_clip".into(), serde_json::json!(1.0));
                let generated = manager
                    .generate(crate::template::TemplateKind::T1Icon, params, handle, None)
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
            })
        }
    }

    /// T1~T8 통합 회귀 — 전 템플릿 실생성 후 구조 단언.
    #[tokio::test]
    #[ignore = "requires ComfyUI — T1~T8 전 템플릿 실생성 통합 회귀(약 5~8분)"]
    async fn live_regression_t1_to_t8() {
        let app = tauri::test::mock_app();
        let handle = app.handle().clone();
        let manager = std::rc::Rc::new(crate::comfy::ComfyManager::default());
        let (mw, mh, master_rgba, master_bytes) = master_fixture();

        // ── T1 · T2 — 아이콘 단건/배치 (run_batch 통과) ─────────────────
        eprintln!("[reg] === T1/T2 batch ===");
        let t1_items = vec![BatchItem {
            name: "reg_red_potion".into(),
            prompt: "a red potion bottle, game item icon, crisp pixel art".into(),
        }];
        let t1 = crate::batch::run_batch(
            &t1_items,
            32,
            "reg-t1",
            "keyboard",
            true,
            |i, total, name, phase| eprintln!("[t1] {i}/{total} {name} — {phase}"),
            icon_render_closure(manager.clone(), handle.clone()),
        )
        .await
        .expect("T1 배치 실행");
        assert_eq!(t1.success_count, 1, "T1: 1건 성공");
        let (w, h, sheet) = decode_png(
            t1.sheet_png_base64.as_ref().expect("T1 시트"),
            "T1 sheet",
        );
        assert!(w.is_power_of_two() && h.is_power_of_two(), "T1: 2^n 캔버스 {w}x{h}");
        assert!(visible_px(&sheet) > 0, "T1: 시트에 가시 픽셀 있다");
        assert_manifest(
            t1.manifest_json.as_ref().expect("T1 manifest"),
            "T1",
        );

        let t2_items = vec![
            BatchItem {
                name: "reg_blue_potion".into(),
                prompt: "a blue potion bottle, game item icon, crisp pixel art".into(),
            },
            BatchItem {
                name: "reg_sword".into(),
                prompt: "a small sword, game item icon, crisp pixel art".into(),
            },
        ];
        let t2 = crate::batch::run_batch(
            &t2_items,
            32,
            "reg-t2",
            "keyboard",
            true,
            |i, total, name, phase| eprintln!("[t2] {i}/{total} {name} — {phase}"),
            icon_render_closure(manager.clone(), handle.clone()),
        )
        .await
        .expect("T2 배치 실행");
        assert_eq!(t2.success_count, 2, "T2: 2건 성공");
        assert_manifest(t2.manifest_json.as_ref().expect("T2 manifest"), "T2");

        // ── T3 — 마스터 스틸 (텍스트 전용 + 참조 변주) ──────────────────
        eprintln!("[reg] === T3 still ===");
        let mut t3_params = serde_json::Map::new();
        t3_params.insert(
            "prompt".into(),
            serde_json::json!("a knight in armor with a red plume, full body, master still"),
        );
        t3_params.insert("negative".into(), serde_json::json!(crate::DEFAULT_NEGATIVE));
        t3_params.insert("seed".into(), serde_json::json!(crate::comfy::random_seed()));
        t3_params.insert("width".into(), serde_json::json!(832));
        t3_params.insert("height".into(), serde_json::json!(1216));
        t3_params.insert("ckpt_name".into(), serde_json::json!(crate::comfy::DEFAULT_CHECKPOINT));
        let t3 = manager
            .generate(crate::template::TemplateKind::T3MasterStill, t3_params, handle.clone(), None)
            .await
            .expect("T3 생성");
        let (tw, th, traw) = decode_png(
            t3.image_data_url.split(',').nth(1).expect("T3 data URL"),
            "T3 still",
        );
        assert_eq!((tw, th), (832, 1216), "T3: 요청 크기 그대로(조용한 리사이즈 금지)");
        assert!(visible_px(&traw) > 0, "T3: 스틸에 내용 있다");

        eprintln!("[reg] === T3Ref img2img ===");
        let ref_name = manager
            .upload_reference_bytes(&master_bytes, "png")
            .await
            .expect("T3Ref 참조 업로드");
        let mut t3r_params = serde_json::Map::new();
        t3r_params.insert(
            "prompt".into(),
            serde_json::json!("the same character waving one hand"),
        );
        t3r_params.insert("negative".into(), serde_json::json!(crate::DEFAULT_NEGATIVE));
        t3r_params.insert("seed".into(), serde_json::json!(crate::comfy::random_seed()));
        t3r_params.insert("ckpt_name".into(), serde_json::json!(crate::comfy::DEFAULT_CHECKPOINT));
        t3r_params.insert("reference_image".into(), serde_json::json!(ref_name));
        t3r_params.insert("denoise".into(), serde_json::json!(0.55));
        let t3r = manager
            .generate(crate::template::TemplateKind::T3MasterStillRef, t3r_params, handle.clone(), None)
            .await
            .expect("T3Ref 생성");
        let (rw, rh, rraw) = decode_png(
            t3r.image_data_url.split(',').nth(1).expect("T3Ref data URL"),
            "T3Ref still",
        );
        assert_eq!((rw, rh), (mw, mh), "T3Ref: img2img는 참조 크기를 따른다");
        assert!(visible_px(&rraw) > 0, "T3Ref: 내용 있다");

        // ── T4 — 4방향 정지 (2단계 앵커, front 1방향으로 세대 절약) ─────
        eprintln!("[reg] === T4 4방향(front) ===");
        let t4 = crate::t4::run_t4(
            &ref_name,
            "a knight in armor with a red plume",
            &[crate::t4::Direction::Front],
            32,
            "reg-t4",
            "keyboard",
            true,
            |stage, dir, phase| eprintln!("[t4] stage{stage} {dir} — {phase}"),
            |req, reference| {
                let manager = manager.clone();
                let handle = handle.clone();
                async move {
                    let reference_name = match reference {
                        CutReference::Anchor(b64) => {
                            let bytes = base64::engine::general_purpose::STANDARD
                                .decode(&b64)
                                .map_err(|e| ItemFail::Process {
                                    message: format!("앵커 base64 디코딩 실패: {e}"),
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
                    params.insert("prompt".into(), serde_json::json!(req.prompt));
                    params.insert("negative".into(), serde_json::json!(crate::DEFAULT_NEGATIVE));
                    params.insert("ckpt_name".into(), serde_json::json!(crate::comfy::DEFAULT_KLEIN_BASE));
                    params.insert("lora_name".into(), serde_json::json!(crate::comfy::DEFAULT_LORA_4WALK));
                    params.insert("lora_strength".into(), serde_json::json!(1.0));
                    params.insert("clip_name".into(), serde_json::json!(crate::comfy::DEFAULT_CLIP_QWEN));
                    params.insert("vae_name".into(), serde_json::json!(crate::comfy::DEFAULT_VAE_FLUX2));
                    params.insert("reference_image".into(), serde_json::json!(reference_name));
                    params.insert("seed".into(), serde_json::json!(crate::comfy::random_seed()));
                    let generated = manager
                        .generate(crate::template::TemplateKind::T4Direction, params, handle, None)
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
        .expect("T4 실행");
        assert_eq!(t4.success_count, 1, "T4: front 1컷 성공");
        assert!(t4.shared_palette_size > 0, "T4: shared 팔레트 산출");
        assert_manifest(t4.manifest_json.as_ref().expect("T4 manifest"), "T4");

        // ── T5 — 4방향 걷기시트 (시트 통생성 1세대) ─────────────────────
        eprintln!("[reg] === T5 walksheet ===");
        let t5 = crate::t5::run_t5(
            master_rgba.clone(),
            mw,
            mh,
            "a knight in armor with a red plume",
            &crate::t5::DIRECTIONS_ALL,
            4,
            32,
            "reg-t5",
            "keyboard",
            true,
            |stage, detail| eprintln!("[t5] {stage} — {detail}"),
            |prompt, reference| {
                let manager = manager.clone();
                let handle = handle.clone();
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
                        .generate(crate::template::TemplateKind::T4Direction, params, handle, None)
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
        .expect("T5 실행");
        assert_eq!(t5.rows.len(), 4, "T5: 4행 QA");
        assert_eq!(t5.frames_registered, 16, "T5: 16프레임 등록");
        assert!(t5.shared_palette_size > 0, "T5: shared 팔레트");
        let (sw, sh, ssheet) = decode_png(t5.sheet_png_base64.as_ref().expect("T5 시트"), "T5 sheet");
        assert_eq!((sw, sh), (128, 128), "T5: 4×4 32px 셀 → 128² 캔버스");
        assert!(visible_px(&ssheet) > 0, "T5: 시트 가시 픽셀");
        assert_manifest(t5.manifest_json.as_ref().expect("T5 manifest"), "T5");

        // ── T6 — 시밀러 타일세트 ────────────────────────────────────────
        eprintln!("[reg] === T6 tileset ===");
        let mut t6_params = serde_json::Map::new();
        t6_params.insert(
            "prompt".into(),
            serde_json::json!("seamless grass texture for a 2d game, dense uniform pixel art grass, top-down view, no objects"),
        );
        t6_params.insert("negative".into(), serde_json::json!("borders, frame, objects, characters, text"));
        t6_params.insert("width".into(), serde_json::json!(1024));
        t6_params.insert("height".into(), serde_json::json!(1024));
        t6_params.insert("seed".into(), serde_json::json!(crate::comfy::random_seed()));
        t6_params.insert("ckpt_name".into(), serde_json::json!(crate::comfy::DEFAULT_CHECKPOINT));
        t6_params.insert("lora_name".into(), serde_json::json!(crate::comfy::DEFAULT_LORA));
        t6_params.insert("lora_strength_model".into(), serde_json::json!(0.8));
        t6_params.insert("lora_strength_clip".into(), serde_json::json!(1.0));
        let t6 = manager
            .generate(crate::template::TemplateKind::T6Tile, t6_params, handle.clone(), None)
            .await
            .expect("T6 생성");
        let t6_png = t6
            .image_data_url
            .split(',')
            .nth(1)
            .expect("T6 data URL")
            .to_string();
        let t6_bytes = base64::engine::general_purpose::STANDARD.decode(&t6_png).expect("T6 png");
        let t6_img = image::load_from_memory(&t6_bytes).expect("T6 decode").to_rgba8();
        let (t6w, t6h) = (t6_img.width() as usize, t6_img.height() as usize);
        let t6_raw = t6_img.into_raw();
        let blended = crate::tile::offset_blend_seamless(&t6_raw, t6w, t6h, t6w / 8);
        let after = crate::gates::g8_inspect_seam(&blended, t6w, t6h, 48);
        let verdict = crate::gates::g8_tile_seam(&after, &crate::gates::GatePolicy { strict: false });
        assert!(
            verdict.verdict == crate::gates::GateVerdict::Pass
                || verdict.verdict == crate::gates::GateVerdict::Warn,
            "T6: G8 Pass|Warn 계약 — {:?}",
            verdict.verdict
        );
        let (tile, tw2, th2) =
            crate::pixel::kcentroid_downscale(&blended, t6w, t6h, 32, 32, true);
        assert_eq!((tw2, th2), (32, 32), "T6: 타일은 프리셋 크기로 수렴");
        let tiles = crate::tile::derive_tileset_48(&tile, 32);
        assert_eq!(tiles.len(), 48, "T6: blob 47 파생 → 47+1 타일");
        let t6d = crate::tile::assemble_tileset_sheet(&tiles, 32, "reg-t6").expect("T6 시트");
        let (s6w, s6h, s6) = decode_png(
            &base64::engine::general_purpose::STANDARD.encode(&t6d.sheet_png),
            "T6 sheet",
        );
        assert!(s6w.is_power_of_two() && s6h.is_power_of_two(), "T6: 2^n 시트 {s6w}x{s6h}");
        assert!(visible_px(&s6) > 0, "T6: 시트 가시 픽셀");

        // ── T7 — 시밀러 텍스처 단건 (512 2^n 강제) ──────────────────────
        eprintln!("[reg] === T7 texture ===");
        let t7 = crate::t7::run_t7(
            "seamless stone floor texture, pixel art, top-down, uniform",
            512,
            |stage, detail| eprintln!("[t7] {stage} — {detail}"),
            |prompt, size| {
                let manager = manager.clone();
                let handle = handle.clone();
                async move {
                    let mut params = serde_json::Map::new();
                    params.insert("prompt".into(), serde_json::json!(prompt));
                    params.insert("negative".into(), serde_json::json!("borders, frame, objects, characters, text"));
                    params.insert("width".into(), serde_json::json!(size));
                    params.insert("height".into(), serde_json::json!(size));
                    params.insert("seed".into(), serde_json::json!(crate::comfy::random_seed()));
                    params.insert("ckpt_name".into(), serde_json::json!(crate::comfy::DEFAULT_CHECKPOINT));
                    params.insert("lora_name".into(), serde_json::json!(crate::comfy::DEFAULT_LORA));
                    params.insert("lora_strength_model".into(), serde_json::json!(0.8));
                    params.insert("lora_strength_clip".into(), serde_json::json!(1.0));
                    let generated = manager
                        .generate(crate::template::TemplateKind::T6Tile, params, handle, None)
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
        .expect("T7 실행");
        assert_eq!(t7.size, 512, "T7: 2^n 강제");
        let (t7w, t7h, _) = decode_png(&t7.texture_png_base64, "T7 texture");
        assert_eq!((t7w, t7h), (512, 512), "T7: 요청 크기 산출");
        assert!(
            t7.after.verdict == "pass" || t7.after.verdict == "warn",
            "T7: G8 Pass|Warn 기록 계약 — {}",
            t7.after.verdict
        );

        // ── T8 — 절차 VFX (ComfyUI 불필요 — 결정론) ─────────────────────
        eprintln!("[reg] === T8 vfx ===");
        let params = crate::vfx::VfxParams::default_for(crate::vfx::VfxKind::Fire, 42);
        let frames = crate::vfx::render_frames(&params, 32, 32);
        assert!(frames.len() >= 4, "T8: 최소 4프레임 — {}", frames.len());
        let refs: Vec<&(usize, usize, Vec<u8>)> = frames.iter().collect();
        let loop_report = crate::loopcheck::judge(&refs);
        let t8d = crate::vfx::assemble_vfx_sheet(&frames, 32, "reg-t8").expect("T8 시트");
        let (s8w, s8h, s8) = decode_png(
            &base64::engine::general_purpose::STANDARD.encode(&t8d.sheet_png),
            "T8 sheet",
        );
        assert!(s8w.is_power_of_two() && s8h.is_power_of_two(), "T8: 2^n 시트");
        assert!(visible_px(&s8) > 0, "T8: 시트 가시 픽셀");
        let apng = crate::vfx::encode_apng(&frames, 80).expect("T8 APNG");
        assert!(crate::vfx::is_apng(&apng), "T8: APNG acTL 청크 존재");
        eprintln!(
            "[reg] === 전 템플릿 통과 — T8 loop={} · T7 seam {} · T5 rows {} ===",
            loop_report.kind.as_str(),
            t7.after.verdict,
            t5.rows.len()
        );
    }
}

/// 방법 카드 예시 이미지 수집 — 각 방법을 1회 실생성해
/// src/assets/method-samples/<id>.png(긴 변 512px 이하)로 저장.
/// 시드를 고정해 재현 가능 — 카탈로그에 시드를 기록한다.
#[cfg(test)]
mod live_method_samples_tests {
    use crate::batch::{Generated, ItemFail};
    use crate::t4::{CutReference, Direction};
    use base64::Engine as _;
    use std::rc::Rc;

    fn save_sample(id: &str, bytes: &[u8]) -> String {
        // 설계 §5·§11 — 예시 이미지는 프론트엔드 src/assets(Vite import 대상).
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("매니페스트 상위")
            .join("src/assets/method-samples");
        std::fs::create_dir_all(&dir).unwrap();
        let img = image::load_from_memory(bytes).expect("디코딩").to_rgba8();
        // 긴 변 512px 이하로 축소.
        let (w, h) = (img.width(), img.height());
        let long = w.max(h);
        let scale = if long > 512 { 512.0 / long as f64 } else { 1.0 };
        let (nw, nh) = ((w as f64 * scale) as u32, (h as f64 * scale) as u32);
        let resized = image::DynamicImage::ImageRgba8(img)
            .resize_exact(
                nw.max(1),
                nh.max(1),
                image::imageops::FilterType::Lanczos3,
            )
            .to_rgba8();
        let mut out = Vec::new();
        image::DynamicImage::ImageRgba8(resized)
            .write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png)
            .unwrap();
        std::fs::write(dir.join(format!("{id}.png")), &out).unwrap();
        format!("{id}.png {}B {}x{}", out.len(), nw, nh)
    }

    async fn generate(
        manager: &Rc<crate::comfy::ComfyManager>,
        handle: &tauri::AppHandle<tauri::test::MockRuntime>,
        kind: crate::template::TemplateKind,
        params: serde_json::Map<String, serde_json::Value>,
        guide_b64: Option<String>,
    ) -> Result<Generated, String> {
        let reference_name = if let Some(b64) = guide_b64 {
            let bytes = base64::engine::general_purpose::STANDARD
                .decode(&b64)
                .map_err(|e| format!("가이드 디코딩 실패: {e}"))?;
            Some(
                manager
                    .upload_reference_bytes(&bytes, "png")
                    .await
                    .map_err(|e| e.message().to_string())?,
            )
        } else {
            None
        };
        let mut params = params;
        if let Some(name) = reference_name {
            params.insert("reference_image".into(), serde_json::json!(name));
        }
        manager
            .generate(kind, params, handle.clone(), None)
            .await
            .map(|g| Generated {
                png_base64: g
                    .image_data_url
                    .split(',')
                    .nth(1)
                    .unwrap_or_default()
                    .to_string(),
                seed: g.seed,
                attempts: 1,
                params: g.params,
            })
            .map_err(|e| e.message)
    }

    fn decode_png(data_url_png_base64: &str) -> Vec<u8> {
        base64::engine::general_purpose::STANDARD
            .decode(data_url_png_base64)
            .expect("png base64")
    }

    /// 8방법 1회 실생성 — 예시 이미지 수집 (ComfyUI 8188 필요).
    /// 실행: cargo test live_collect_method_samples --release -- --ignored --nocapture
    #[tokio::test]
    #[ignore = "requires ComfyUI — 8방법 1회 실생성(예시 이미지 수집)"]
    async fn live_collect_method_samples() {
        let app = tauri::test::mock_app();
        let handle = app.handle().clone();
        let manager = Rc::new(crate::comfy::ComfyManager::default());

        // ── icon-single (t1_icon, 시드 4201) ────────────────────────────
        {
            let mut p = serde_json::Map::new();
            p.insert("prompt".into(), serde_json::json!("a red potion bottle, game item icon, crisp pixel art"));
            p.insert("negative".into(), serde_json::json!(crate::DEFAULT_NEGATIVE));
            p.insert("width".into(), serde_json::json!(1024));
            p.insert("height".into(), serde_json::json!(1024));
            p.insert("seed".into(), serde_json::json!(4201u64));
            p.insert("ckpt_name".into(), serde_json::json!(crate::comfy::DEFAULT_CHECKPOINT));
            p.insert("lora_name".into(), serde_json::json!(crate::comfy::DEFAULT_LORA));
            p.insert("lora_strength_model".into(), serde_json::json!(0.8));
            p.insert("lora_strength_clip".into(), serde_json::json!(1.0));
            let g = generate(&manager, &handle, crate::template::TemplateKind::T1Icon, p, None)
                .await
                .expect("icon-single");
            let bytes = decode_png(&g.png_base64);
            eprintln!("[samples] icon-single: {}", save_sample("icon-single", &bytes));
        }

        // ── icon-batch (batch_generate_icons, 시드 4202·3건 중 1건) ─────
        {
            let items = vec![
                crate::batch::BatchItem {
                    name: "sample-blue".into(),
                    prompt: "a blue mana crystal, game item icon, crisp pixel art".into(),
                },
                crate::batch::BatchItem {
                    name: "sample-sword".into(),
                    prompt: "a small bronze sword, game item icon, crisp pixel art".into(),
                },
                crate::batch::BatchItem {
                    name: "sample-herb".into(),
                    prompt: "a green healing herb, game item icon, crisp pixel art".into(),
                },
            ];
            let report = crate::batch::run_batch(
                &items,
                32,
                "method-samples",
                "keyboard",
                true,
                |i, total, name, phase| eprintln!("[samples] batch {i}/{total} {name} — {phase}"),
                |_i, item| {
                    let manager = manager.clone();
                    let handle = handle.clone();
                    let prompt = item.prompt.clone();
                    Box::pin(async move {
                        let mut params = serde_json::Map::new();
                        params.insert("prompt".into(), serde_json::json!(prompt));
                        params.insert("negative".into(), serde_json::json!(crate::DEFAULT_NEGATIVE));
                        params.insert("width".into(), serde_json::json!(1024));
                        params.insert("height".into(), serde_json::json!(1024));
                        params.insert("seed".into(), serde_json::json!(4202u64));
                        params.insert("ckpt_name".into(), serde_json::json!(crate::comfy::DEFAULT_CHECKPOINT));
                        params.insert("lora_name".into(), serde_json::json!(crate::comfy::DEFAULT_LORA));
                        params.insert("lora_strength_model".into(), serde_json::json!(0.8));
                        params.insert("lora_strength_clip".into(), serde_json::json!(1.0));
                        let generated = manager
                            .generate(crate::template::TemplateKind::T1Icon, params, handle, None)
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
                                message: "data URL 아님".into(),
                            })?;
                        Ok(Generated {
                            png_base64: png,
                            seed: generated.seed,
                            attempts: 1,
                            params: generated.params,
                        })
                    })
                },
            )
            .await
            .expect("icon-batch");
            let bytes = base64::engine::general_purpose::STANDARD
                .decode(report.sheet_png_base64.as_ref().expect("배치 시트"))
                .unwrap();
            eprintln!("[samples] icon-batch: {}", save_sample("icon-batch", &bytes));
        }

        // ── character-still (t3_master_still, 시드 4203) ────────────────
        {
            let mut p = serde_json::Map::new();
            p.insert("prompt".into(), serde_json::json!("a chibi knight in silver armor, full body, master still, game character"));
            p.insert("negative".into(), serde_json::json!(crate::DEFAULT_NEGATIVE));
            p.insert("seed".into(), serde_json::json!(4203u64));
            p.insert("width".into(), serde_json::json!(832));
            p.insert("height".into(), serde_json::json!(1216));
            p.insert("ckpt_name".into(), serde_json::json!(crate::comfy::DEFAULT_CHECKPOINT));
            let g = generate(&manager, &handle, crate::template::TemplateKind::T3MasterStill, p, None)
                .await
                .expect("character-still");
            let bytes = decode_png(&g.png_base64);
            eprintln!("[samples] character-still: {}", save_sample("character-still", &bytes));
        }

        // ── character-directions — 실제 명령(t4_generate_sheet 드라이버)이
        // 돌려주는 매트·팔레트 적용 시트로 수집 (스타일 카드 ⑦). ──
        {
            let master = std::path::PathBuf::from(
                r"D:\Project\ToySurvival_walktest\Assets\_Project\Resources\Textures\knight.png",
            );
            let master_bytes = std::fs::read(&master).expect("기사 시트 읽기");
            let ref_name = manager
                .upload_reference_bytes(&master_bytes, "png")
                .await
                .expect("마스터 업로드");
            let report = crate::t4::run_t4(
                &ref_name,
                "a chibi knight in silver armor with a red plume, holding a greatsword and a shield",
                &[
                    Direction::Front,
                    Direction::Left,
                    Direction::Right,
                    Direction::Back,
                ],
                32,
                "method-samples",
                "keyboard",
                true,
                |stage, dir, phase| eprintln!("[samples] t4 stage{stage} {dir} — {phase}"),
                |req, reference| {
                    let manager = manager.clone();
                    let handle = handle.clone();
                    async move {
                        let reference_name = match reference {
                            CutReference::Anchor(b64) => {
                                let bytes = base64::engine::general_purpose::STANDARD
                                    .decode(&b64)
                                    .map_err(|e| ItemFail::Process {
                                        message: format!("앵커 base64 디코딩 실패: {e}"),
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
                        let mut p = serde_json::Map::new();
                        p.insert("prompt".into(), serde_json::json!(req.prompt));
                        p.insert("negative".into(), serde_json::json!(crate::DEFAULT_NEGATIVE));
                        p.insert("ckpt_name".into(), serde_json::json!(crate::comfy::DEFAULT_KLEIN_BASE));
                        p.insert("lora_name".into(), serde_json::json!(crate::comfy::DEFAULT_LORA_4WALK));
                        p.insert("lora_strength".into(), serde_json::json!(1.0));
                        p.insert("clip_name".into(), serde_json::json!(crate::comfy::DEFAULT_CLIP_QWEN));
                        p.insert("vae_name".into(), serde_json::json!(crate::comfy::DEFAULT_VAE_FLUX2));
                        p.insert("reference_image".into(), serde_json::json!(reference_name));
                        p.insert("seed".into(), serde_json::json!(4204u64));
                        let generated = manager
                            .generate(crate::template::TemplateKind::T4Direction, p, handle, None)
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
                            .map(|x| x.to_string())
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
            .expect("character-directions 드라이버");
            let bytes = base64::engine::general_purpose::STANDARD
                .decode(report.sheet_png_base64.as_ref().expect("4방향 시트"))
                .expect("base64");
            eprintln!(
                "[samples] character-directions: {} (성공 {}/4)",
                save_sample("character-directions", &bytes),
                report.success_count
            );
        }

        // ── character-walk — 실제 명령(t5_generate_walksheet)이 돌려주는
        // 매트·팔레트 적용 시트로 수집 (스타일 카드 ⑦). 마스터는 중립 캔버스
        // (텍스트 전용 warrior — 참조 기각 방침 유지). ──
        {
            let (mw, mh, master) = {
                let img = image::RgbaImage::from_pixel(512, 512, image::Rgba([128, 128, 132, 255]));
                (512usize, 512usize, img.into_raw())
            };
            let report = crate::t5::run_t5(
                master,
                mw,
                mh,
                "a pixel art warrior with a sword and a shield",
                &[
                    Direction::Front,
                    Direction::Left,
                    Direction::Right,
                    Direction::Back,
                ],
                4,
                32,
                "method-samples",
                "keyboard",
                true,
                |stage, detail| eprintln!("[samples] t5 {stage} — {detail}"),
                |prompt, reference| {
                    let manager = manager.clone();
                    let handle = handle.clone();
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
                        let mut p = serde_json::Map::new();
                        p.insert("prompt".into(), serde_json::json!(prompt));
                        p.insert("negative".into(), serde_json::json!(crate::DEFAULT_NEGATIVE));
                        p.insert("ckpt_name".into(), serde_json::json!(crate::comfy::DEFAULT_KLEIN_BASE));
                        p.insert("lora_name".into(), serde_json::json!(crate::comfy::DEFAULT_LORA_4WALK));
                        p.insert("lora_strength".into(), serde_json::json!(1.0));
                        p.insert("clip_name".into(), serde_json::json!(crate::comfy::DEFAULT_CLIP_QWEN));
                        p.insert("vae_name".into(), serde_json::json!(crate::comfy::DEFAULT_VAE_FLUX2));
                        p.insert("reference_image".into(), serde_json::json!(reference_name));
                        p.insert("seed".into(), serde_json::json!(4205u64));
                        let generated = manager
                            .generate(crate::template::TemplateKind::T4Direction, p, handle, None)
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
                            .map(|x| x.to_string())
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
            .expect("character-walk 드라이버");
            let bytes = base64::engine::general_purpose::STANDARD
                .decode(report.sheet_png_base64.as_ref().expect("걷기시트"))
                .expect("base64");
            eprintln!(
                "[samples] character-walk: {} (overall {} — 참고용)",
                save_sample("character-walk", &bytes),
                report.overall
            );
        }

        // ── tiles-single (t6_tile, 시드 4206) ───────────────────────────
        {
            let mut p = serde_json::Map::new();
            p.insert("prompt".into(), serde_json::json!("seamless grass texture for a 2d game, dense uniform pixel art grass, top-down view, no objects"));
            p.insert("negative".into(), serde_json::json!("borders, frame, objects, characters, text"));
            p.insert("width".into(), serde_json::json!(1024));
            p.insert("height".into(), serde_json::json!(1024));
            p.insert("seed".into(), serde_json::json!(4206u64));
            p.insert("ckpt_name".into(), serde_json::json!(crate::comfy::DEFAULT_CHECKPOINT));
            p.insert("lora_name".into(), serde_json::json!(crate::comfy::DEFAULT_LORA));
            p.insert("lora_strength_model".into(), serde_json::json!(0.8));
            p.insert("lora_strength_clip".into(), serde_json::json!(1.0));
            let g = generate(&manager, &handle, crate::template::TemplateKind::T6Tile, p, None)
                .await
                .expect("tiles-single");
            let bytes = decode_png(&g.png_base64);
            eprintln!("[samples] tiles-single: {}", save_sample("tiles-single", &bytes));
        }

        // ── texture-single (t7, 시드 4207) — tile.rs live 하네스 재사용 ─
        {
            let mut p = serde_json::Map::new();
            p.insert("prompt".into(), serde_json::json!("seamless stone floor texture, pixel art, top-down, uniform"));
            p.insert("negative".into(), serde_json::json!("borders, frame, objects, characters, text"));
            p.insert("width".into(), serde_json::json!(512));
            p.insert("height".into(), serde_json::json!(512));
            p.insert("seed".into(), serde_json::json!(4207u64));
            p.insert("ckpt_name".into(), serde_json::json!(crate::comfy::DEFAULT_CHECKPOINT));
            p.insert("lora_name".into(), serde_json::json!(crate::comfy::DEFAULT_LORA));
            p.insert("lora_strength_model".into(), serde_json::json!(0.8));
            p.insert("lora_strength_clip".into(), serde_json::json!(1.0));
            let g = generate(&manager, &handle, crate::template::TemplateKind::T6Tile, p, None)
                .await
                .expect("texture-single");
            let bytes = decode_png(&g.png_base64);
            eprintln!("[samples] texture-single: {}", save_sample("texture-single", &bytes));
        }

        // ── vfx-single (t8 절차 — ComfyUI 불필요, 시드 4208) ────────────
        {
            let params = crate::vfx::VfxParams::default_for(crate::vfx::VfxKind::Fire, 4208);
            let frames = crate::vfx::render_frames(&params, 32, 32);
            let deliverable = crate::vfx::assemble_vfx_sheet(&frames, 32, "method-samples").expect("vfx 시트");
            eprintln!(
                "[samples] vfx-single: {}",
                save_sample("vfx-single", &deliverable.sheet_png)
            );
        }

        eprintln!("[samples] === 수집 완료 ===");
    }
}
