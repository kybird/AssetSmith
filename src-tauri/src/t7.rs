//! T7 시밀러 텍스처 — 프롬프트 → 512/1024 시밀러 PNG 단건 (T6 인프라 전량 재사용).
//!
//! 계약 (카드 지시서 2026-12-11):
//! - **출력 2^n 강제** — 512/1024 외 요청은 loud reject (조용한 리사이즈 금지).
//! - **매트 호출 금지** — 텍스처는 알파 없는 원본 그대로다 (배경이 곧 콘텐츠 —
//!   크로마 배경 리터럴도 프롬프트에 넣지 않는다).
//! - seamless 메커니즘은 T6에서 입증된 **오프셋 블렌드**(seamless 노드 부재 —
//!   원시 Case 33), 이음새 검증은 **G8Tile**(g8_inspect_seam 2×2 랩 배열) 재사용.
//! - AC 물증: G8 **Pass 또는 Warn 기록** — 고주파 텍스처의 Warn은 알려진 한계
//!   (Case 33 seed B)로 정직 기록하며, 최적화 루프는 별도 카드다.
//! - tile.rs의 blob 47 파생·게이트 규칙·T8 루프 수학은 재사용만 (변경 금지).
//! - T6 시트 파이프라인과 혼동 금지 — T7은 **단독 PNG**, 시트 조립 없음.

use base64::Engine;
use serde::Serialize;

pub use crate::batch::{Generated, ItemFail};

/// 허용 출력 — 512/1024만 (2^n 강제, 그 외는 loud reject).
pub const ALLOWED_SIZES: [usize; 2] = [512, 1024];

#[derive(Debug, Clone, Serialize)]
pub struct SeamRecord {
    pub wrap_mismatch_px: usize,
    pub seam_mean_dist: i64,
    pub interior_baseline: i64,
    pub continuous: bool,
    /// "pass" | "warn" (G8Tile 판정 — strict=false 계약).
    pub verdict: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct T7Report {
    pub size: usize,
    pub seed: u64,
    /// seamless 적용 전 — 생성 원본의 이음새 실측 (이탈의 정직한 기록).
    pub before: SeamRecord,
    /// 최종 이음새 실측 — AC 물증 (Pass 또는 Warn 기록).
    pub after: SeamRecord,
    /// before가 이미 통과하면 블렌드를 태우지 않는다 (게이트 먼저·최적화 나중
    /// — 오프셋 블렌드는 고주파 콘텐츠를 해칠 수 있다: live 실측 63px→474px).
    pub blend_applied: bool,
    pub texture_png_base64: String,
}

fn record(inspect: &crate::gates::SeamInspect) -> SeamRecord {
    let verdict = crate::gates::g8_tile_seam(inspect, &crate::gates::GatePolicy { strict: false });
    SeamRecord {
        wrap_mismatch_px: inspect.wrap_mismatch_px,
        seam_mean_dist: inspect.seam_mean_dist,
        interior_baseline: inspect.interior_baseline,
        continuous: inspect.continuous,
        verdict: match verdict.verdict {
            crate::gates::GateVerdict::Pass => "pass".to_string(),
            crate::gates::GateVerdict::Warn => "warn".to_string(),
            crate::gates::GateVerdict::Named { reason } => format!("named: {reason}"),
            crate::gates::GateVerdict::Fail => "fail".to_string(),
        },
    }
}

/// T7 드라이버 — 생성(주입) → G8 before → 오프셋 블렌드 → G8 after.
/// **매트는 이 경로에 존재하지 않는다**(컴파일 타임부터 — 호출부가 없다).
pub async fn run_t7<P, G, Fut>(
    prompt: &str,
    size: usize,
    mut on_progress: P,
    mut generate_texture: G,
) -> Result<T7Report, String>
where
    P: FnMut(&str, &str),
    G: FnMut(String, usize) -> Fut,
    Fut: std::future::Future<Output = Result<Generated, ItemFail>>,
{
    if !ALLOWED_SIZES.contains(&size) {
        let allowed = ALLOWED_SIZES
            .iter()
            .map(|s| s.to_string())
            .collect::<Vec<_>>()
            .join("|");
        // 2^n 강제 — 조용한 리사이즈 금지 (카드 Notes ②).
        return Err(format!(
            "size {size}는 허용 목록 밖이다 — {allowed} 중 하나다 (loud reject, 리사이즈 없음)"
        ));
    }
    let generated = generate_texture(prompt.to_string(), size)
        .await
        .map_err(|e| match e {
            ItemFail::Generate { attempts, message, seeds } => {
                format!("텍스처 생성 실패({attempts}회 시도, 시드 {seeds:?}): {message}")
            }
            ItemFail::Process { message } => format!("텍스처 처리 실패: {message}"),
        })?;
    let hd = base64::engine::general_purpose::STANDARD
        .decode(generated.png_base64.as_bytes())
        .map_err(|e| format!("텍스처 PNG 디코딩 실패: {e}"))?;
    let img = image::load_from_memory(&hd)
        .map_err(|e| format!("텍스처 재디코딩 실패: {e}"))?
        .to_rgba8();
    let (w, h) = (img.width() as usize, img.height() as usize);
    if (w, h) != (size, size) {
        // 생성기가 요청 크기를 벗어나 산출하면 조용히 받지 않는다.
        return Err(format!(
            "생성 결과 {w}x{h}가 요청 {size}²과 다르다 — 조용한 리사이즈 금지 (loud reject)"
        ));
    }
    let raw = img.into_raw();

    // G8 before — seamless 적용 전 생성 원본의 이음새 (이탈의 정직한 기록).
    let before_inspect = crate::gates::g8_inspect_seam(&raw, w, h, 48);
    let before = record(&before_inspect);

    // 게이트 먼저·최적화 나중: before가 이미 연속이면 원본을 그대로 채택한다 —
    // 오프셋 블렌드는 고주파 콘텐츠의 중앙 사각형을 해칠 수 있다 (live 실측:
    // before pass 63px → 무조건 블렌드 시 474px로 악화).
    let (final_rgba, after_inspect, blend_applied) = if before_inspect.continuous {
        (raw.clone(), before_inspect.clone(), false)
    } else {
        on_progress("seamless", "offset-blend");
        let blended = crate::tile::offset_blend_seamless(&raw, w, h, w / 8);
        let after_inspect = crate::gates::g8_inspect_seam(&blended, w, h, 48);
        (blended, after_inspect, true)
    };
    let after = record(&after_inspect);

    // 딜리버러블 인코딩 — 필드 계약(texture_png_base64)대로 **PNG**로 실어 보낸다.
    // 구현은 raw RGBA를 base64로 실어 보냈고, 소비자 전부(App img src·
    // t7-texture-*.png 파일 기록)는 PNG을 기대해 조용히 깨졌다 — 통합 회귀
    // 스위트가 발견 (Case 48).
    let mut png = Vec::new();
    {
        let img = image::RgbaImage::from_fn(size as u32, size as u32, |x, y| {
            let i = (y as usize * size as usize + x as usize) * 4;
            image::Rgba([
                final_rgba[i],
                final_rgba[i + 1],
                final_rgba[i + 2],
                final_rgba[i + 3],
            ])
        });
        image::DynamicImage::ImageRgba8(img)
            .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
            .map_err(|e| format!("텍스처 PNG 인코딩 실패: {e}"))?;
    }

    Ok(T7Report {
        size,
        seed: generated.seed,
        before,
        after,
        blend_applied,
        texture_png_base64: base64::engine::general_purpose::STANDARD.encode(&png),
    })
}

// ── 테스트 ───────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    /// 2^n 강제 — 512/1024 외는 loud reject, 조용한 리사이즈 없다 (Notes ②).
    /// 검증은 생성기 호출보다 먼저다 — 생성기가 호출되면 판정이 실패한다.
    #[tokio::test]
    async fn size_outside_allowed_is_loudly_rejected() {
        for size in [256usize, 768, 2048, 100] {
            let err = run_t7("stone", size, |_a, _b| {}, |_, _| async move {
                Err(ItemFail::Process { message: "생성기가 호출됐다 — 검증 누락".into() })
            })
            .await
            .unwrap_err();
            assert!(err.contains("loud reject"), "size {size}: {err}");
        }
    }

    /// 매트 호출 금지의 구조적 증거 — run_t7 경로는 remove_background를
    /// 호출하지 않는다(컴파일 단위에서 grep 가능) + 텍스처는 **알파 없는
    /// 원본** 계약(오프셋 블렌드가 알파 255 강제 — T6/T7 공통). 중앙 픽셀은
    /// 블렌드 원본 가중 255 지점이라 RGB 바이트가 그대로 나온다.
    #[tokio::test]
    async fn t7_output_is_opaque_original_no_matte() {
        // 512² 픽스처 — 중앙 픽셀만 식별 가능한 특이 RGB.
        let mut rgba = vec![0u8; 512 * 512 * 4];
        for p in rgba.chunks_exact_mut(4) {
            p[0] = 100;
            p[1] = 120;
            p[2] = 80;
            p[3] = 255;
        }
        let c = (256 * 512 + 256) * 4;
        rgba[c] = 13;
        rgba[c + 1] = 137;
        rgba[c + 2] = 200;
        let big_img = image::RgbaImage::from_fn(512, 512, |x, y| {
            let i = (y as usize * 512 + x as usize) * 4;
            image::Rgba([rgba[i], rgba[i + 1], rgba[i + 2], rgba[i + 3]])
        });
        let mut png2 = Vec::new();
        image::DynamicImage::ImageRgba8(big_img)
            .write_to(&mut std::io::Cursor::new(&mut png2), image::ImageFormat::Png)
            .unwrap();
        let report = run_t7("mossy stone", 512, |_a, _b| {}, |_, _| {
            let png = png2.clone();
            async move {
                Ok(Generated {
                    png_base64: base64::engine::general_purpose::STANDARD.encode(&png),
                    seed: 3,
                    attempts: 1,
                    params: serde_json::json!({"t7": true}),
                })
            }
        })
        .await
        .unwrap();
        // 필드 계약(texture_png_base64)대로 **PNG**가 온다 — Case 48 수정.
        // (구현이 raw RGBA를 실어 보내 App img·파일 기록이 조용히 깨졌었다.)
        let out = base64::engine::general_purpose::STANDARD
            .decode(report.texture_png_base64.as_bytes())
            .unwrap();
        let img = image::load_from_memory(&out)
            .expect("texture_png_base64는 디코딩 가능한 PNG이어야 한다")
            .to_rgba8();
        assert_eq!((img.width(), img.height()), (512, 512), "PNG 크기 512²");
        let out = img.into_raw();
        // 알파 없는 원본 계약 — 전 픽셀 불투명 (매트·반투명 없음).
        assert!(
            out.chunks_exact(4).all(|p| p[3] == 255),
            "T7 텍스처는 알파 없는 원본이다"
        );
        // 중앙 픽셀 RGB 보존 — 블렌드 원본 가중 255 지점.
        assert_eq!(
            &out[c..c + 3],
            &rgba[c..c + 3],
            "중앙 픽셀 RGB 불일치: {:?} vs {:?}",
            &out[c..c + 3],
            &rgba[c..c + 3]
        );
    }

    /// G8 before/after 기록 — 어긋난 랩은 before에 정직 기록되고 블렌드 후
    /// 판정(Pass/Warn)이 after에 남는다 (AC 물증).
    #[tokio::test]
    async fn t7_records_g8_before_after() {
        // 랩 어긋남 픽스처 — 연속 램프 + 고원 (Case 33 표준 케이스).
        let mut base = vec![0u8; 512 * 512 * 4];
        for y in 0..512usize {
            for x in 0..512usize {
                let i = (y * 512 + x) * 4;
                let v = (x * 2).min(300).min(255) as u8;
                base[i] = v;
                base[i + 1] = v;
                base[i + 2] = v;
                base[i + 3] = 255;
            }
        }
        let base_rc = std::rc::Rc::new(base);
        let report = run_t7("cracked stone", 512, |_a, _b| {}, |_prompt, _size| {
            let b = base_rc.clone();
            async move { Ok(ok_sheet_fixture((*b).clone())) }
        })
        .await
        .unwrap();
        // before — 원본 랩 어긋남이 정직 기록된다.
        assert!(
            report.before.wrap_mismatch_px > 0 || !report.before.continuous,
            "어긋난 픽스처의 before가 연속으로 기록됐다: {:?}",
            report.before
        );
        // after — 블렌드가 이음새을 잡는다 (Pass 또는 Warn 기록 — AC 물증).
        assert!(
            report.after.verdict == "pass" || report.after.verdict == "warn",
            "after 판정 어휘: {}",
            report.after.verdict
        );
        assert!(
            report.after.seam_mean_dist <= report.before.seam_mean_dist,
            "블렌드 후 이음새가 개선돼야 한다: {:?} → {:?}",
            report.before,
            report.after
        );
        // 결정론 — T6 블렌드 재사용 (같은 입력 → 같은 after).
        let again = run_t7("cracked stone", 512, |_a, _b| {}, |_prompt, _size| {
            let b = base_rc.clone();
            async move { Ok(ok_sheet_fixture((*b).clone())) }
        })
        .await
        .unwrap();
        assert_eq!(report.texture_png_base64, again.texture_png_base64);
    }

    fn ok_sheet_fixture(rgba: Vec<u8>) -> Generated {
        let img = image::RgbaImage::from_fn(512, 512, |x, y| {
            let i = (y as usize * 512 + x as usize) * 4;
            image::Rgba([rgba[i], rgba[i + 1], rgba[i + 2], rgba[i + 3]])
        });
        let mut buf = Vec::new();
        image::DynamicImage::ImageRgba8(img)
            .write_to(&mut std::io::Cursor::new(&mut buf), image::ImageFormat::Png)
            .unwrap();
        Generated {
            png_base64: base64::engine::general_purpose::STANDARD.encode(&buf),
            seed: 9,
            attempts: 1,
            params: serde_json::json!({"t7": true}),
        }
    }

    /// 실생성 경로 (ignored — ComfyUI 8188 + SDXL 필요).
    /// 실행: cargo test live_t7_seamless_texture -- --ignored --nocapture
    #[tokio::test]
    #[ignore = "requires ComfyUI on 8188 with SDXL checkpoint"]
    async fn live_t7_seamless_texture() {
        let app = tauri::test::mock_app();
        let handle = app.handle().clone();
        let manager = std::rc::Rc::new(crate::comfy::ComfyManager::default());
        let report = run_t7(
            "weathered stone brick wall texture, top-down, uniform rough masonry, pixel art style",
            512,
            |stage, detail| eprintln!("[t7] {stage} — {detail}"),
            |prompt, size| {
                let manager = manager.clone();
                let app = handle.clone();
                async move {
                    let mut params = serde_json::Map::new();
                    params.insert("prompt".into(), serde_json::json!(prompt));
                    // 크로마 배경 리터럴 금지 — 배경이 곧 콘텐츠다 (Notes ③).
                    params.insert(
                        "negative".into(),
                        serde_json::json!("borders, frame, centered subject, text, watermark"),
                    );
                    params.insert("width".into(), serde_json::json!(size));
                    params.insert("height".into(), serde_json::json!(size));
                    params.insert(
                        "seed".into(),
                        serde_json::json!(crate::comfy::random_seed()),
                    );
                    params.insert(
                        "ckpt_name".into(),
                        serde_json::json!(crate::comfy::DEFAULT_CHECKPOINT),
                    );
                    params.insert("lora_name".into(), serde_json::json!(crate::comfy::DEFAULT_LORA));
                    params.insert(
                        "lora_strength_model".into(),
                        serde_json::json!(0.8),
                    );
                    params.insert("lora_strength_clip".into(), serde_json::json!(1.0));
                    let generated = manager
                        .generate(
                            crate::template::TemplateKind::T6Tile,
                            params,
                            app,
                            None,
                        )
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
        .unwrap();
        eprintln!(
            "[t7] before: mismatch={}px seam={} interior={} verdict={}",
            report.before.wrap_mismatch_px,
            report.before.seam_mean_dist,
            report.before.interior_baseline,
            report.before.verdict
        );
        eprintln!(
            "[t7] after: mismatch={}px seam={} interior={} verdict={} (AC 물증 — Pass 또는 Warn)",
            report.after.wrap_mismatch_px,
            report.after.seam_mean_dist,
            report.after.interior_baseline,
            report.after.verdict
        );
        let out_dir = std::env::temp_dir().join("asm-t7-live");
        std::fs::create_dir_all(&out_dir).unwrap();
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(report.texture_png_base64.as_bytes())
            .unwrap();
        std::fs::write(out_dir.join("texture-seamless.png"), &bytes).unwrap();
        // 확장자-내용 일치 고정 — 이 저장은 Case 48(28271d5)으로 PNG bytes를
        // 쓰게 됐지만, 단언이 없으면 raw RGBA 회귀가 조용히 지나간다(소건 취지).
        assert!(
            bytes.starts_with(&[0x89, b'P', b'N', b'G']),
            "texture-seamless.png는 PNG 시그니처여야 한다 — {}B",
            bytes.len()
        );
        let reopened = image::open(out_dir.join("texture-seamless.png"))
            .expect("디버그 산출 PNG은 디코더로 열려야 한다");
        assert_eq!(
            (reopened.width(), reopened.height()),
            (report.size as u32, report.size as u32),
            "디버그 산출은 요청 크기와 동일"
        );
        eprintln!("[t7] texture saved: {} ({}²)", out_dir.join("texture-seamless.png").display(), report.size);
        assert!(
            report.after.verdict == "pass" || report.after.verdict == "warn",
            "AC 물증: Pass 또는 Warn 기록"
        );
    }

    /// 기록 직후 재검증 — 정션 착지로 텍스처가 입력 파일 위에 쓰이면 loud 거절·
    /// 스냅샷 복원, 겹침 없는 기록은 Ok. (소건 재작업 연결 지점 ③ — Windows)
    #[cfg(windows)]
    #[test]
    fn write_t7_texture_files_junction_landing_is_rejected() {
        let dir = std::env::temp_dir().join(format!(
            "asm-t7-wr-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let real = dir.join("real");
        std::fs::create_dir_all(&real).unwrap();
        let input = real.join("t7-texture-512.png");
        std::fs::write(&input, b"precious input texture").unwrap();
        let mut guard = crate::recovery::InputGuard::new();
        guard.fingerprint(&input).unwrap();

        // 정션 — 출력 디렉터리가 입력 폴더를 가리킨다.
        let outj = dir.join("outj");
        let out = std::process::Command::new("cmd")
            .args([
                "/C",
                "mklink",
                "/J",
                &format!("\\\\?\\{}", outj.display()),
                &format!("\\\\?\\{}", real.display()),
            ])
            .output()
            .expect("mklink 실행");
        assert!(out.status.success(), "정션 실패: {}", String::from_utf8_lossy(&out.stderr));

        // 가짜 텍스처 base64 — PNG 시그니처+크기만 맞춘 최소 PNG.
        let mut png = Vec::new();
        {
            let img = image::RgbaImage::from_fn(512, 512, |x, y| {
                image::Rgba([(x % 256) as u8, (y % 256) as u8, 128, 255])
            });
            image::DynamicImage::ImageRgba8(img)
                .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
                .unwrap();
        }
        let b64 = base64::engine::general_purpose::STANDARD.encode(&png);

        let err = crate::write_t7_texture_files(&outj, 512, &b64, Some(&guard)).unwrap_err();
        assert!(err.contains("기록 롤백"), "{err}");
        // 스냅샷 복원 — 덮어써진 입력 내용이 돌아온다 (삭제가 아니라 복원).
        assert_eq!(
            std::fs::read(&input).unwrap(),
            b"precious input texture",
            "입력 내용 보존"
        );

        // 겹침 없는 기록은 Ok.
        let clean_dir = dir.join("clean");
        crate::write_t7_texture_files(&clean_dir, 512, &b64, Some(&guard)).expect("정상 기록");
        assert!(clean_dir.join("t7-texture-512.png").is_file());

        // 뒷정리 — rmdir로 정션만 제거.
        let rm = std::process::Command::new("cmd")
            .args(["/C", "rmdir", &format!("\\\\?\\{}", outj.display())])
            .output()
            .expect("rmdir 실행");
        assert!(rm.status.success());
        std::fs::remove_dir_all(&dir).ok();
    }
}
