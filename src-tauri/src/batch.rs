//! T2 아이콘 배치 — 목록(N줄: 이름·개별 프롬프트) 기반 아이콘 그리드 시트.
//!
//! 계약 (카드 지시서 2026-12-11):
//! - **순차 루프** — 항목마다 T1 템플릿+generate() 인프라 재사용, 독립 시드.
//!   전역 큐·동시성·GPU 라우팅은 생성-큐-매니저 카드 소관이라 여기서 만들지
//!   않는다(경계 침범 금지 — 순차 루프로 AC 충족).
//! - 항목별 **전체 상태 기록**(success/failed+이유) — 조용한 누락 금지.
//!   실패 아이콘은 시트에서 제외되고 이유가 결과에 남는다.
//! - 생성 실패는 **항목 단위**로 흡수한다 — ComfyManager::generate가 이미
//!   M1 재시도 정책(총 3회·시드 갱신·서버 사망=retryable)을 돌리므로 한 항목의
//!   서버 사망이 배치 전체를 죽이지 않는다.
//! - 후처리는 항목별 **독립 팔레트**(shared palette는 애니메이션 프레임용
//!   T4/T5 소관 — T2 아이콘은 서로 다른 주제다). pixel_snap_report가 단일
//!   프레임 팔레트(자기 자신과 공유)를 이미 그렇게 계산한다.
//! - 조립 전 **셀 정합 단언** — 스냅 결과가 프리셋보다 크면 클램프 대신
//!   loud 실패(항목명 명시). unity_meta::fit_cell이 조용히 흡수하기 전에
//!   잡는 방어선이다.

use base64::Engine;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// 배치 항목 — 목록 한 줄 (이름·개별 프롬프트).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatchItem {
    pub name: String,
    pub prompt: String,
}

/// 항목별 상태 — 전 항목이 반드시 하나를 가진다 (조용한 누락 금지).
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct BatchItemResult {
    pub name: String,
    /// "success" | "failed"
    pub status: String,
    /// 최종 사용 시드 (노드 캐시 함정 ①의 증거 — 항목마다 독립이다).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub seed: Option<u64>,
    pub attempts: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

/// 생성기의 성과 — HD PNG(base64)와 재현 근거.
pub struct Generated {
    pub png_base64: String,
    pub seed: u64,
    pub attempts: u32,
    /// 재현 파라미터 에코 — manifest generation 필드로 흘러간다.
    pub params: Value,
}

/// 생성기의 실패 — M1 정책 소진(Generate) 또는 처리 실패(Process).
#[derive(Debug, Clone)]
pub enum ItemFail {
    /// ComfyManager::generate가 run_with_retry 소진 후 돌려주는 구조화 오류.
    Generate { attempts: u32, message: String, seeds: Vec<u64> },
    Process { message: String },
}

/// 후처리를 마친 아이콘 — 시트 조립 입력.
pub struct BatchIcon {
    pub name: String,
    pub w: usize,
    pub h: usize,
    pub rgba: Vec<u8>,
    pub seed: u64,
    pub attempts: u32,
    pub params: Value,
}

/// 배치 결과 — 전 항목 상태 + (성공이 있으면) 조립된 납품물 3종.
#[derive(Debug, Clone, Serialize)]
pub struct BatchReport {
    /// 목록 순서 그대로 — 전 항목 상태 (조용한 누락 금지의 본체).
    pub results: Vec<BatchItemResult>,
    pub asset_id: String,
    pub cell_size: usize,
    /// 성공 아이콘 수 == 시트 유니크 셀 수 (AC 일치 증거).
    pub success_count: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sheet_png_base64: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sheet_meta_yaml: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub manifest_json: Option<String>,
    /// 조립 원본 — write_deliverable(curated/)이 소비한다 (IPC 직렬화 제외).
    #[serde(skip)]
    pub deliverable: Option<crate::unity_meta::UnityDeliverable>,
}

/// 조립 전 셀 정합 단언 (함정 ③) — 프리셋보다 큰 스냅은 클램프 없이
/// 항목명을 밝혀 loud 실패한다. fit_cell이 조용히 축소 흡수하기 전에 잡는다.
pub fn check_cell_fit(name: &str, w: usize, h: usize, cell_size: usize) -> Result<(), String> {
    if w == 0 || h == 0 {
        return Err(format!(
            "아이콘 '{name}'의 스냅 결과가 비어 있다 ({w}x{h}) — 빈 칸을 굽지 않는다"
        ));
    }
    if w > cell_size || h > cell_size {
        return Err(format!(
            "아이콘 '{name}'의 스냅 결과 {w}x{h}가 프리셋 {cell_size}를 초과한다 — 클램프하지 않는다 (셀 정합 단언)"
        ));
    }
    Ok(())
}

/// HD PNG 한 장 → 매트(크로마키) → 프리셋 스냅(아이콘별 독립 팔레트·아웃라인)
/// → RGBA. 반환 (w, h, rgba). 항목 단위 실패는 Process로 흡수된다.
/// T4가 컷 처리에 재사용한다(팔레트는 t4가 컷 후 shared 재적용한다).
pub(crate) fn process_icon(
    name: &str,
    png_base64: &str,
    cell_size: usize,
    detail_bias: bool,
) -> Result<(usize, usize, Vec<u8>), String> {
    matte_snap_check(name, png_base64, cell_size, detail_bias, false)
}

/// HD 방향 컷 후처리 — **가장자리 홍수 매트** + 스냅(격자 스냅·양자화 3종 생략)
/// + 셀 정합 단언. [라이브 실측 정정 2026-12-12] 결함 3(격자 스냅 피치 오판정·
/// 32색 양자화 띠짐)으로 격자 스냅·양자화를 생략하고, 2차 실측 결함(모델이 그린
/// 세이지 그라데이션 배경을 엄격 초록 키가 못 걸러 유령 프루닝이 무력화)으로
/// 매트를 홍수 방식(matte::remove_background_flood — 근원=테두리)으로 바꾼다.
/// 원본 최고 품질 보존이 마일스톤 '원본 크게'의 존재 이유다. 격자 스냅·양자화
/// 3종은 내보내기 축소 단계(카드 '내보내기 축소 규격')가 축소 뒤 적용한다.
pub(crate) fn process_cut_hd(
    name: &str,
    png_base64: &str,
    cell_size: usize,
    detail_bias: bool,
) -> Result<(usize, usize, Vec<u8>), String> {
    matte_snap_check(name, png_base64, cell_size, detail_bias, true)
}

/// 공통 절차 — 매트 → 스냅 → 정합 단언. `hd=false`는 픽셀 트랙(엄격 크로마키 +
/// 아이콘별 팔레트·아웃라인), `hd=true`는 HD 트랙(홍수 매트 + 무양자화 원본 보존).
fn matte_snap_check(
    name: &str,
    png_base64: &str,
    cell_size: usize,
    detail_bias: bool,
    hd: bool,
) -> Result<(usize, usize, Vec<u8>), String> {
    let hd_png = base64::engine::general_purpose::STANDARD
        .decode(png_base64.as_bytes())
        .map_err(|e| format!("생성 PNG base64 디코딩 실패: {e}"))?;
    // ① 배경 제거 — 픽셀 트랙은 크로마키 3패스(green 스크린 전제), HD 트랙은
    //    가장자리 홍수(2차 라이브 실측 정정 — 세이지 그린 그라데이션 대응).
    let matte = if hd {
        crate::matte::remove_background_flood_report(&hd_png)?
    } else {
        crate::matte::remove_background_report(&hd_png)?
    };
    // 배경 비율 안전장치(조용한 누락 금지) — 홍수가 배경을 거의 못 걷었으면
    // 기록을 남긴다: 배경이 남으면 유령이 배경과 이어져 프루닝이 무력해진다.
    // 흐름은 막지 않는다(경고 기록 전용 — stats.key_unsafe_warning이 물증).
    if hd && matte.stats.key_unsafe_warning {
        eprintln!(
            "[hd-matte] '{name}' 배경 제거 비율이 비정상적으로 낮다 (keyed {}px) — 매트 실패 의심, 유령 프루닝이 무력할 수 있다",
            matte.stats.keyed_px
        );
    }
    let alpha = base64::engine::general_purpose::STANDARD
        .decode(matte.png_base64.as_bytes())
        .map_err(|e| format!("매트 PNG 디코딩 실패: {e}"))?;
    // ② 픽셀 스냅 — 픽셀 트랙(16|32)은 아이콘별 독립 팔레트+1px 아웃라인,
    //    HD 트랙(1024)은 격자 스냅·양자화 없이 원본 해상도 보존.
    let snap = if hd {
        crate::pixel::pixel_snap_hd_report(&alpha, 48, detail_bias, Some(cell_size as u32))?
    } else {
        crate::pixel::pixel_snap_report(&alpha, 48, detail_bias, Some(cell_size as u32), true)?
    };
    let snapped = base64::engine::general_purpose::STANDARD
        .decode(snap.png_base64.as_bytes())
        .map_err(|e| format!("스냅 PNG 디코딩 실패: {e}"))?;
    let img = image::load_from_memory(&snapped).map_err(|e| format!("스냅 PNG 재디코딩 실패: {e}"))?;
    let w = img.width() as usize;
    let h = img.height() as usize;
    // ③ 셀 정합 단언 — 클램프 아닌 loud, 항목명 명시 (fit_cell 흡수 전 방어선)
    check_cell_fit(name, w, h, cell_size)?;
    Ok((w, h, img.to_rgba8().into_raw()))
}

/// 시트 조립 — 성공 아이콘들만 SheetLayout 2^n 그리드로. 단일 상태 "icons"의
/// 인스턴스 0..N이 곧 그리드라, 시트 유니크 셀 수 == 성공 아이콘 수다 (AC 일치).
#[allow(clippy::too_many_arguments)]
pub fn assemble_batch_sheet(
    icons: &[BatchIcon],
    cell_size: usize,
    asset_id: &str,
    game_input: &str,
    detail_bias: bool,
) -> Result<crate::unity_meta::UnityDeliverable, String> {
    if icons.is_empty() {
        return Err("성공 아이콘이 0개다 — 빈 시트를 만들 이유가 없다 (No Silent Fallback)".into());
    }
    let sources: Vec<crate::unity_meta::SourceFrame> = icons
        .iter()
        .map(|ic| (ic.w, ic.h, ic.rgba.clone()))
        .collect();
    let timeline = crate::unity_meta::StateTimeline {
        state: "icons".to_string(),
        instances: (0..icons.len())
            .map(|i| crate::unity_meta::CellKey::at(i, 0.0))
            .collect(),
    };
    let generation_params = serde_json::json!({
        "batch": icons.iter().map(|ic| serde_json::json!({
            "name": ic.name, "seed": ic.seed, "attempts": ic.attempts, "params": ic.params,
        })).collect::<Vec<_>>(),
    });
    let req = crate::unity_meta::DeliverableRequest {
        sources: &sources,
        states: &[timeline],
        cell_width: cell_size,
        cell_height: cell_size,
        tile_size: cell_size as u32,
        fps: crate::unity_meta::DEFAULT_FPS,
        asset_id,
        base_name: asset_id,
        game_input,
        frame_variant: "pixel",
        curation_applied: false,
        generation_params: &generation_params,
        detail_bias,
    };
    crate::unity_meta::generate_deliverable(&req)
}

/// 배치 드라이버 — 목록을 **순차** 돌린다. 생성기는 주입한다(ComfyUI 없이
/// 테스트 가능; 실경로는 ComfyManager::generate — M1 재시도 정책 재사용).
/// `on_progress(index, total, item_name, phase)` — phase는
/// "generating"|"processing"|"assembling"|"done".
pub async fn run_batch<G, Fut, P>(
    items: &[BatchItem],
    cell_size: usize,
    asset_id: &str,
    game_input: &str,
    detail_bias: bool,
    mut on_progress: P,
    mut generate_one: G,
) -> Result<BatchReport, String>
where
    G: FnMut(usize, &BatchItem) -> Fut,
    Fut: std::future::Future<Output = Result<Generated, ItemFail>>,
    P: FnMut(usize, usize, &str, &str),
{
    if items.is_empty() {
        return Err("빈 목록 — 배치 항목이 1개 이상 필요하다 (loud reject)".into());
    }
    if cell_size != 16 && cell_size != 32 {
        return Err(format!(
            "cell_size {cell_size}는 프리셋 밖이다 — 16|32 중 하나다 (loud reject, 클램프 금지)"
        ));
    }
    let total = items.len();
    let mut results: Vec<BatchItemResult> = Vec::with_capacity(total);
    let mut icons: Vec<BatchIcon> = Vec::new();
    for (i, item) in items.iter().enumerate() {
        on_progress(i, total, &item.name, "generating");
        match generate_one(i, item).await {
            Err(ItemFail::Generate { attempts, message, seeds }) => {
                // 시도별 시드 전체가 이유에 남는다 — 재시도 증거 (무음 폴밑 금지).
                results.push(BatchItemResult {
                    name: item.name.clone(),
                    status: "failed".into(),
                    seed: None,
                    attempts,
                    reason: Some(format!(
                        "생성 실패({attempts}회 시도, 시드 {seeds:?}): {message}"
                    )),
                });
            }
            // 생성기(주입)가 처리 실패를 직접 돌려주는 경로 — lib.rs는 Generate만
            // 내보내지만 테스트 주입 생성기는 양쪽을 쓸 수 있다.
            Err(ItemFail::Process { message }) => {
                results.push(BatchItemResult {
                    name: item.name.clone(),
                    status: "failed".into(),
                    seed: None,
                    attempts: 0,
                    reason: Some(format!("처리 실패: {message}")),
                });
            }
            Ok(generated) => {
                on_progress(i, total, &item.name, "processing");
                match process_icon(&item.name, &generated.png_base64, cell_size, detail_bias) {
                    Err(e) => {
                        results.push(BatchItemResult {
                            name: item.name.clone(),
                            status: "failed".into(),
                            seed: Some(generated.seed),
                            attempts: generated.attempts,
                            reason: Some(format!("후처리 실패: {e}")),
                        });
                    }
                    Ok((w, h, rgba)) => {
                        results.push(BatchItemResult {
                            name: item.name.clone(),
                            status: "success".into(),
                            seed: Some(generated.seed),
                            attempts: generated.attempts,
                            reason: None,
                        });
                        icons.push(BatchIcon {
                            name: item.name.clone(),
                            w,
                            h,
                            rgba,
                            seed: generated.seed,
                            attempts: generated.attempts,
                            params: generated.params,
                        });
                    }
                }
            }
        }
    }
    on_progress(total.saturating_sub(1), total, "—", "assembling");
    let deliverable = assemble_batch_sheet(&icons, cell_size, asset_id, game_input, detail_bias)?;
    on_progress(total.saturating_sub(1), total, "—", "done");
    let success_count = icons.len();
    Ok(BatchReport {
        results,
        asset_id: asset_id.to_string(),
        cell_size,
        success_count,
        sheet_png_base64: Some(base64::engine::general_purpose::STANDARD.encode(&deliverable.sheet_png)),
        sheet_meta_yaml: Some(deliverable.sheet_meta_yaml.clone()),
        manifest_json: Some(deliverable.manifest_json.clone()),
        deliverable: Some(deliverable),
    })
}

// ── 테스트 ───────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    /// 가짜 생성기용 HD PNG — 지정 색의 불투명 사각형 (크로마키 배경 포함).
    fn hd_png(rgb: [u8; 3], size: u32) -> String {
        let bg = [0u8, 255, 0];
        let mut img = image::RgbaImage::new(size, size);
        for (x, y, p) in img.enumerate_pixels_mut() {
            let subject = x >= size / 4 && x < size * 3 / 4 && y >= size / 4 && y < size * 3 / 4;
            *p = if subject {
                image::Rgba([rgb[0], rgb[1], rgb[2], 255])
            } else {
                image::Rgba([bg[0], bg[1], bg[2], 255])
            };
        }
        let mut buf = std::io::Cursor::new(Vec::new());
        image::DynamicImage::ImageRgba8(img)
            .write_to(&mut buf, image::ImageFormat::Png)
            .unwrap();
        base64::engine::general_purpose::STANDARD.encode(buf.into_inner())
    }

    fn fake_ok(png: String, seed: u64) -> Generated {
        Generated {
            png_base64: png,
            seed,
            attempts: 1,
            params: serde_json::json!({"prompt": "fake"}),
        }
    }

    fn items4() -> Vec<BatchItem> {
        vec![
            BatchItem { name: "potion_red".into(), prompt: "red potion".into() },
            BatchItem { name: "potion_blue".into(), prompt: "blue potion".into() },
            BatchItem { name: "gem".into(), prompt: "gem".into() },
            BatchItem { name: "coin".into(), prompt: "coin".into() },
        ]
    }

    /// AC#1 — N≥3 목록이 순차 생성되어 시트로 모인다:
    /// ① 전 항목 상태 기록(실패 포함·목록 순서) ② 시트 셀 수 == 성공 수.
    #[tokio::test]
    async fn batch_sequential_list_produces_sheet_and_full_status() {
        let items = items4();
        // 가짜 생성기 — 3번째 항목만 재시도 소진 실패 (배치 전체가 죽지 않는다).
        let calls = std::cell::Cell::new(0usize);
        let seen_seeds = std::rc::Rc::new(std::cell::RefCell::new(Vec::<u64>::new()));
        let report = run_batch(
            &items,
            32,
            "batch-test",
            "keyboard",
            true,
            |_i, _n, _name, _phase| {},
            |i, item| {
                calls.set(calls.get() + 1);
                let name = item.name.clone();
                let seen = seen_seeds.clone();
                async move {
                    assert_eq!(name, ["potion_red", "potion_blue", "gem", "coin"][i]);
                    if name == "gem" {
                        return Err(ItemFail::Generate {
                            attempts: 3,
                            message: "생성 보류: 2회 재시도 후에도 실패".into(),
                            seeds: vec![1, 2, 3],
                        });
                    }
                    let seed = 1000 + i as u64; // 항목마다 독립 시드 (노드 캐시 함정 ①)
                    seen.borrow_mut().push(seed);
                    Ok(fake_ok(hd_png([200, 30, 30], 256), seed))
                }
            },
        )
        .await
        .unwrap();
        // ① 전 항목 상태 기록 — 목록 순서 그대로, 조용한 누락 없음.
        assert_eq!(report.results.len(), 4, "전 항목 상태가 기록돼야 한다");
        for (r, item) in report.results.iter().zip(&items) {
            assert_eq!(r.name, item.name, "결과는 목록 순서를 유지한다");
        }
        assert_eq!(report.results[2].status, "failed");
        let reason = report.results[2].reason.as_ref().unwrap();
        assert!(reason.contains("생성 실패"), "실패 이유가 보여야 한다: {reason}");
        assert!(reason.contains("3회"), "재시도 소진 횟수가 증거로 남는다");
        assert_eq!(report.results[0].status, "success");
        assert_eq!(report.results[1].status, "success");
        assert_eq!(report.results[3].status, "success");
        // 노드 캐시 함정 ① — 항목별 시드가 독립이다 (같은 시드 재제출 금지).
        let mut sorted = seen_seeds.borrow().clone();
        sorted.sort();
        sorted.dedup();
        assert_eq!(sorted.len(), seen_seeds.borrow().len(), "항목 시드가 서로 겹쳤다 — 노드 캐시히트 위험");
        assert_eq!(calls.get(), 4, "순차 생성 — 항목당 생성기 1회");
        // ② 시트 셀 수 일치 — 성공 3 == 유니크 셀 3 (2^n 캔버스: 4열×32px=128, 1행 32).
        assert_eq!(report.success_count, 3);
        let sheet = report.sheet_png_base64.as_ref().unwrap();
        let bytes = base64::engine::general_purpose::STANDARD.decode(sheet).unwrap();
        let img = image::load_from_memory(&bytes).unwrap();
        let (sw, sh) = (img.width(), img.height());
        assert!(
            sw.is_power_of_two() && sh.is_power_of_two(),
            "시트는 2^n 캔버스다: {sw}x{sh}"
        );
        assert_eq!((sw, sh), (128, 32), "3개 셀 → 2^n 그리드(4열×32px, 1행)");
        let manifest: serde_json::Value = serde_json::from_str(report.manifest_json.as_ref().unwrap()).unwrap();
        let rects = manifest["rects"].as_array().expect("manifest rects");
        assert_eq!(rects.len(), 3, "manifest rect 수 == 성공 아이콘 수 (실패 제외)");
    }

    /// 함정 ③ — 셀 정합 단언은 클램프 아닌 loud이며 항목명을 밝힌다.
    #[test]
    fn oversized_cell_is_loudly_rejected_not_clamped() {
        let err = check_cell_fit("potion_red", 48, 32, 32).unwrap_err();
        assert!(err.contains("potion_red"), "항목명이 명시돼야 한다: {err}");
        assert!(err.contains("클램프하지 않는다"));
        assert!(check_cell_fit("ok", 32, 32, 32).is_ok());
        assert!(check_cell_fit("small", 16, 16, 32).is_ok(), "셀보다 작은 스냅은 정상 (정수배 확대는 fit_cell 소관)");
        assert!(check_cell_fit("empty", 0, 8, 32).is_err());
    }

    /// 전량 실패 — 빈 시트를 만들지 않고 loud 실패한다 (No Silent Fallback).
    #[tokio::test]
    async fn all_failed_batch_is_loud() {
        let items = items4();
        let result = run_batch(
            &items,
            32,
            "all-fail",
            "keyboard",
            true,
            |_i, _n, _name, _phase| {},
            |_i, _item| async {
                Err(ItemFail::Generate {
                    attempts: 3,
                    message: "서버 사망 — 연결 거부".into(),
                    seeds: vec![7, 8, 9],
                })
            },
        )
        .await;
        let err = result.unwrap_err();
        assert!(err.contains("성공 아이콘이 0개"), "전량 실패는 loud다: {err}");
    }

    /// 후처리 단계 실패도 항목 단위로 흡수되고 이유가 남는다 (배치 생존).
    #[tokio::test]
    async fn processing_failure_is_absorbed_per_item() {
        let items = vec![
            BatchItem { name: "good".into(), prompt: "good".into() },
            BatchItem { name: "corrupt".into(), prompt: "corrupt".into() },
        ];
        let report = run_batch(
            &items,
            32,
            "proc-fail",
            "keyboard",
            true,
            |_i, _n, _name, _phase| {},
            |_i, item| {
                let name = item.name.clone();
                async move {
                    if name == "corrupt" {
                        // 유효하지 않은 PNG — 후처리 단계에서 실패한다.
                        Ok(fake_ok(
                            base64::engine::general_purpose::STANDARD.encode(b"not a png"),
                            5,
                        ))
                    } else {
                        Ok(fake_ok(hd_png([40, 200, 40], 256), 6))
                    }
                }
            },
        )
        .await
        .unwrap();
        assert_eq!(report.results[0].status, "success");
        assert_eq!(report.results[1].status, "failed");
        let reason = report.results[1].reason.as_ref().unwrap();
        assert!(reason.contains("후처리 실패"), "후처리 실패 이유가 남는다: {reason}");
        assert_eq!(report.success_count, 1);
        assert!(report.sheet_png_base64.is_some(), "생존 항목으로 시트는 만들어진다");
    }

    /// 진행 콜백 계약 — 배치가 항목별 진행을 흘린다 (UI emit의 근거).
    #[tokio::test]
    async fn progress_callback_sees_phases_in_order() {
        let items = items4();
        let mut events: Vec<(usize, String, String)> = Vec::new();
        run_batch(
            &items,
            32,
            "progress-test",
            "keyboard",
            true,
            |i, _n, name, phase| events.push((i, name.to_string(), phase.to_string())),
            |_i, _item| async { Ok(fake_ok(hd_png([10, 10, 200], 256), 42)) },
        )
        .await
        .unwrap();
        assert_eq!(events[0], (0, "potion_red".into(), "generating".into()));
        assert_eq!(events[1], (0, "potion_red".into(), "processing".into()));
        assert!(
            events.iter().any(|(_, n, p)| n == "—" && p == "assembling"),
            "조립 단계도 통지된다"
        );
        assert!(
            events.iter().any(|(_, n, p)| n == "—" && p == "done"),
            "완료 단계도 통지된다"
        );
        let generating = events.iter().filter(|(_, _, p)| p == "generating").count();
        assert_eq!(generating, 4, "항목별 generating이 목록 수만큼 온다");
    }

    /// 프리셋 밖 셀 크기 — 클램프 없이 loud reject다 (계약 ⑮ 계열).
    #[tokio::test]
    async fn non_preset_cell_size_is_loudly_rejected() {
        let items = items4();
        let result = run_batch(
            &items,
            24,
            "bad-preset",
            "keyboard",
            true,
            |_i, _n, _name, _phase| {},
            |_i, _item| async { Ok(fake_ok(hd_png([1, 2, 3], 256), 1)) },
        )
        .await;
        let err = result.unwrap_err();
        assert!(err.contains("프리셋 밖"), "프리셋 16|32만: {err}");
    }

    /// 실생성 경로 (ignored — ComfyUI 8188 가동 필요): T1 템플릿+generate()
    /// 인프라로 아이콘 3장을 실제 생성해 배치 시트로 모은다.
    /// 실행: cargo test live_batch_three_icons -- --ignored --nocapture
    #[tokio::test]
    #[ignore = "requires a running ComfyUI on 127.0.0.1:8188"]
    async fn live_batch_three_icons() {
        // ComfyManager::generate가 AppHandle을 요구한다 — mock 런타임으로
        // emit을 흡수한다 (dev-dependencies tauri test feature).
        let app = tauri::test::mock_app();
        let handle = app.handle().clone();
        let manager = std::rc::Rc::new(crate::comfy::ComfyManager::default());
        let items = vec![
            BatchItem { name: "live_red".into(), prompt: "a red potion bottle, game item icon, crisp pixel art".into() },
            BatchItem { name: "live_blue".into(), prompt: "a blue potion bottle, game item icon, crisp pixel art".into() },
            BatchItem { name: "live_sword".into(), prompt: "a small sword, game item icon, crisp pixel art".into() },
        ];
        let report = run_batch(
            &items,
            32,
            "live-batch",
            "keyboard",
            true,
            |i, total, name, phase| {
                eprintln!("[batch] {i}/{total} {name} — {phase}");
            },
            |i, item| {
                let manager = manager.clone();
                let app = handle.clone();
                let prompt = item.prompt.clone();
                async move {
                    use crate::template::TemplateKind;
                    let mut params = serde_json::Map::new();
                    params.insert("prompt".into(), serde_json::json!(prompt));
                    params.insert("negative".into(), serde_json::json!("blurry, low quality"));
                    params.insert("width".into(), serde_json::json!(1024));
                    params.insert("height".into(), serde_json::json!(1024));
                    // 독립 시드 — 항목마다 새로 뽑는다 (노드 캐시 함정 ①).
                    params.insert("seed".into(), serde_json::json!(crate::comfy::random_seed()));
                    let generated = manager
                        .generate(TemplateKind::T1Icon, params, app, None)
                        .await
                        .map_err(|e| ItemFail::Generate {
                            attempts: e.attempts,
                            message: e.message,
                            seeds: e.seeds,
                        })?;
                    Ok(Generated {
                        png_base64: generated.image_data_url,
                        seed: generated.seed,
                        attempts: 1,
                        params: generated.params,
                    })
                }
            },
        )
        .await
        .unwrap();
        assert_eq!(report.results.len(), 3);
        assert!(report.success_count >= 1, "적어도 1장은 성공해야 실증이다");
        let sheet = report.sheet_png_base64.unwrap();
        let bytes = base64::engine::general_purpose::STANDARD.decode(&sheet).unwrap();
        let img = image::load_from_memory(&bytes).unwrap();
        eprintln!("[batch] live sheet: {}x{}, success={}", img.width(), img.height(), report.success_count);
        assert!(img.width().is_power_of_two());
    }
}
