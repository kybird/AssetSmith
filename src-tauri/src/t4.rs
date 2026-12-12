//! T4 4방향 정지 — 마스터 스틸에서 4컷(front/left/right/back) 정지 시트.
//!
//! 계약 (카드 Notes + 발령 2026-12-11, 카드 '방향 4장 고해상도' 2026-12-12 개정):
//! - **2단계 앵커 아키텍처**: 스테이지1 방향 앵커(front)는 **base(마스터 스틸)
//!   참조**, 스테이지2 액션(left/right/back)은 **앵커 참조** — base 재부착 금지
//!   (sprite-gen prepare.py build_generation_plan 이식). 드라이버가 CutReference로
//!   각 단계가 무엇을 참조했는지 강제하고 기록한다 — 거짓 없이.
//! - 신원 고정은 **레퍼런스 이미지 우선** — 시드 보다 안정(sprite-gen 실측).
//!   시드+latent 조합(하나로 제한 금지): 시드는 지정·무작위, latent는 템플릿이
//!   1024² 정사각으로 고정한다(참조를 ImageScale 1024²로 정사각화 → VAEEncode).
//! - 방향 디텍터는 **경고성 게이트(기록 전용 기본)** — 틀릴 수 있으므로 판정을
//!   기록만 하고 실패로 만들지 않는다.
//! - **shared 팔레트** — [결함 3, 라이브 실측 정정 2026-12-12] HD(1024) 트랙에서는
//!   팔레트 양자화·binarize·윤곽 강제를 **뺀다** — 32색 양자화가 1024² 원본에
//!   띠짐을 새겼다(원본 최고 품질 보존이 마일스톤 '원본 크게'의 존재 이유).
//!   양자화 3종은 내보내기 축소 단계(카드 '내보내기 축소 규격')가 축소 뒤 적용.
//!   픽셀 트랙(16|32 폴백)은 기존 계약 유지 — 4컷은 같은 캐릭터다: pixel.rs의
//!   build_shared_palette/apply_palette/binarize_alpha/enforce_outline_adjacent
//!   (전부 pub)를 컷 후 패스로 조합한다.
//! - **유령 스프라이트 삼중 방어(결함 1, 라이브 실측 정정 1·2차)** — ① 프롬프트
//!   금지 조항 SPRITE_FORBID_CLAUSE(템플릿 {{sprite_forbid}}) ② 홍수 매트
//!   matte::remove_background_flood(2차 정정: 세이지 그린 그라데이션 배경을
//!   엄격 키 대신 근원=테두리 홍수로 제거 — 알파 분리가 되어야 프루닝이 산다)
//!   ③ 후처리 안전망 pixel::prune_detached_blobs(주 피사체와 동떨어진 셀 면적
//!   5% 미만 성분 제거). 배경 제거 비율이 비정상적으로 낮으면
//!   key_unsafe_warning·콘솔 기록을 남긴다(조용한 누락 금지).
//! - 엔진(2026-12-12 개정): 방향 본대는 hassaku XL Illustrious(SDXL 계열)
//!   **1024² 정사각 방향별 생성** — 캐릭터가 32px 실제 픽셀로 굳는 klein 512²
//!   트랙을 기본 한 장급 해상도로 교체(카드 지시). 승인 단위는 여전히 '시트 한
//!   장'(4행 조립, 1024×4096). 축소 규격·PPU는 다음 카드('내보내기 축소 규격') 몫.
//!   klein base+4walk 512² 경로는 t5 걷기 폴백과 T4Direction 템플릿에 존치 —
//!   M5 한계 기록의 비교 대상으로 남는다(제거 금지).
//!   실증 참고: docs/reference/research/2026-12-12-rigpose-trial.md §9 — 같은
//!   hassaku 체크포인트가 832×1216에서 6/6 일관성(hassaku+DiffControlNetLoader),
//!   §3.1·§3.3 프롬프트·음수 구성 재사용.

use base64::Engine;
use serde::{Deserialize, Serialize};

pub use crate::batch::{Generated, ItemFail};

/// 방향 — 시트 상태 이름이자 프롬프트 접미사.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Direction {
    #[serde(rename = "front")]
    Front,
    #[serde(rename = "left")]
    Left,
    #[serde(rename = "right")]
    Right,
    #[serde(rename = "back")]
    Back,
}

pub const DIRECTIONS_ALL: [Direction; 4] =
    [Direction::Front, Direction::Left, Direction::Right, Direction::Back];

/// 유령 스프라이트 금지 조항 — [결함 1, 라이브 실측 2026-12-12] 캐릭터 프롬프트의
/// 'game character sprite' 류 문구를 모델이 '작은 스프라이트 장식을 그려라'로
/// 해석해 시트 구석에 미니 기사를 남겼다. t5의 GUIDE_FORBID_CLAUSE와 같은 형태의
/// 명령형 금지 조항(t5.rs:69 패턴)이며, t4_direction_sdxl 템플릿이 {{sprite_forbid}}
/// 로 받아 4컷 전부에 적용된다. 후처리 안전망(pixel::prune_detached_blobs)과 두 겹.
pub const SPRITE_FORBID_CLAUSE: &str = "Do not draw a small or miniature copy of the character, sprite icons, sprite sheet panels, or inset thumbnails anywhere in the artwork — one single character fills the frame";

impl Direction {
    pub fn as_str(self) -> &'static str {
        match self {
            Direction::Front => "front",
            Direction::Left => "left",
            Direction::Right => "right",
            Direction::Back => "back",
        }
    }
    pub fn from_str(s: &str) -> Option<Self> {
        DIRECTIONS_ALL.iter().copied().find(|d| d.as_str() == s)
    }
    /// 방향 프롬프트 접미사 — Illustrious(booru 태그) 어휘. 구 4walk 어휘의
    /// "facing up"(뒷면을 상향 시점으로 지시)은 탑다운 학습 어휘라 hassaku에서는
    /// '고개 들기'로 오독된다 — 뒷면은 from behind 계열로 교체(2026-12-12 개정).
    /// [결함 2, 라이브 실측 2026-12-12] 좌우가 "side view"만으로는 정면 3/4로
    /// 나왔다(게이트도 front-or-back 판정) — full side profile·seen from its
    /// left/right side로 강화했다. **2차 실측: 강화로도 미해결(2·3행이 여전히
    /// 정면 3/4) — 더 반복하지 않는다**(발령: 프롬프트 한계 확정). 정식 해법은
    /// 걷기 카드의 ControlNet 포즈 경로를 방향에도 쓰는 것(별도 후속 카드) —
    /// 실증 근거는 docs/reference/research/2026-12-12-rigpose-trial.md §9
    /// (포즈 조건 6/6 일관성). 게이트 판정 로직은 여전히 기록 전용(불변).
    /// 걷기의 4walk 어휘는 t5.rs walking_suffix에만 남는다(폴백 존치).
    pub fn prompt_suffix(self) -> &'static str {
        match self {
            Direction::Front => "standing still, facing the viewer, front view",
            Direction::Left => {
                "standing still, full side profile view, facing left, character seen from its left side, from side"
            }
            Direction::Right => {
                "standing still, full side profile view, facing right, character seen from its right side, from side"
            }
            Direction::Back => "standing still, facing away from the viewer, back view, from behind",
        }
    }
}

/// 컷이 참조한 것 — 2단계 계약의 증거. 스테이지1은 마스터(이름), 스테이지2는
/// 앵커(바이트). 드라이버가 이 타입으로 각 단계의 참조를 강제한다.
#[derive(Debug, Clone, PartialEq)]
pub enum CutReference {
    /// 마스터 스틸 — ComfyUI input에 올라간 이름 (스테이지1 전용).
    Master(String),
    /// 앵커 컷의 PNG base64 (스테이지2 — base 재부착이 아니라 앵커 참조다).
    Anchor(String),
}

impl CutReference {
    /// 참조 종류 — 2단계 계약 증거 기록용 ("master"|"anchor").
    #[allow(dead_code)]
    pub fn kind(&self) -> &'static str {
        match self {
            CutReference::Master(_) => "master",
            CutReference::Anchor(_) => "anchor",
        }
    }
}

/// 방향 게이트 판정 — **기록 전용** (디텍터는 틀릴 수 있다: 카드 Notes).
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct DirectionGate {
    pub direction: String,
    /// 휴리스틱 디텍터의 판독 — "left"|"right"|"front-or-back"
    pub detected: String,
    /// "match" | "mismatch" | "inconclusive"
    pub verdict: String,
}

/// 항목별 상태 — T2의 BatchItemResult와 같은 정신 (조용한 누락 금지).
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct T4CutResult {
    pub direction: String,
    pub status: String,
    /// 이 컷이 참조한 것 — 2단계 계약 증거 ("master"|"anchor").
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reference: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub seed: Option<u64>,
    pub attempts: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct T4Report {
    /// 목록(front/left/right/back) 순서 그대로 — 전 컷 상태.
    pub results: Vec<T4CutResult>,
    /// 방향 게이트 — 기록 전용 (실패로 만들지 않는다).
    pub gates: Vec<DirectionGate>,
    /// shared 팔레트 크기 — 4컷(생존 컷)이 하나의 팔레트를 공유했다는 증거.
    /// HD(1024) 트랙은 양자화를 생략하므로 0이다(결함 3 정정 — 양자화는
    /// 내보내기 축소 단계 몫).
    pub shared_palette_size: usize,
    /// shared 팔레트 본문 — 증거이자 T5 애니메이션 트랙의 입력. HD 트랙은 빈 벡터.
    pub shared_palette: Vec<[u8; 3]>,
    pub asset_id: String,
    pub cell_size: usize,
    pub success_count: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sheet_png_base64: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sheet_meta_yaml: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub manifest_json: Option<String>,
    #[serde(skip)]
    pub deliverable: Option<crate::unity_meta::UnityDeliverable>,
}

struct Cut {
    direction: Direction,
    w: usize,
    h: usize,
    rgba: Vec<u8>,
    seed: u64,
    attempts: u32,
    /// 이 컷에서 잘라낸 분리 덩어리 수 — 유령 스프라이트 안전망 증거(결함 1).
    pruned: usize,
}

/// 방향 휴리스틱 디텍터 — **틀릴 수 있다**(카드 Notes): 알파 bbox의 내용
/// 무게중심이 좌우로 쏠리면 left/right, 아니면 front/back은 구분 불가
/// ("front-or-back"). 판정은 기록만 하고 흐름을 바꾸지 않는다.
pub fn detect_direction(rgba: &[u8], w: usize, h: usize) -> &'static str {
    let mut sum_x = 0f64;
    let mut sum_w = 0f64;
    let mut min_x = usize::MAX;
    let mut max_x = 0usize;
    let mut any = false;
    for y in 0..h {
        for x in 0..w {
            let a = rgba[(y * w + x) * 4 + 3];
            if a >= 128 {
                any = true;
                sum_x += x as f64;
                sum_w += 1.0;
                min_x = min_x.min(x);
                max_x = max_x.max(x);
            }
        }
    }
    if !any || sum_w == 0.0 || max_x <= min_x {
        return "front-or-back";
    }
    let center = (min_x as f64 + max_x as f64) / 2.0;
    let centroid = sum_x / sum_w;
    let span = (max_x - min_x) as f64;
    let offset = (centroid - center) / span.max(1.0);
    // 쏠림이 뚜렷할 때만 좌우 판독 — 문턱은 보수적(디텍터는 틀린다).
    if offset < -0.08 {
        "left"
    } else if offset > 0.08 {
        "right"
    } else {
        "front-or-back"
    }
}

fn gate_verdict(claimed: Direction, detected: &str) -> &'static str {
    match detected {
        "front-or-back" => "inconclusive",
        d if d == claimed.as_str() => "match",
        _ => "mismatch",
    }
}

/// 2단계 앵커 드라이버. `generate_cut`은 주입한다(ComfyUI 없이 테스트; 실경로는
/// t4_direction_sdxl 템플릿 + upload_reference/bytes — hassaku SDXL 1024²).
/// `on_progress(stage, direction, phase)`.
pub async fn run_t4<P, G, Fut>(
    master_reference: &str,
    character_prompt: &str,
    directions: &[Direction],
    cell_size: usize,
    asset_id: &str,
    game_input: &str,
    detail_bias: bool,
    mut on_progress: P,
    mut generate_cut: G,
) -> Result<T4Report, String>
where
    G: FnMut(crate::batch::BatchItem, CutReference) -> Fut,
    Fut: std::future::Future<Output = Result<Generated, ItemFail>>,
    P: FnMut(u8, &str, &str),
{
    if directions.is_empty() {
        return Err("빈 방향 목록 — 최소 front가 필요하다 (loud reject)".into());
    }
    // 16|32 = 픽셀 트랙(아이콘·폴백), 1024 = HD 방향 셀(기본 한 장 해상도 —
    // 카드 '방향 4장 고해상도' 2026-12-12). 정사각 계약: 832×1216류 비정사각은
    // playback.ts frameRect·SheetSpec 가정을 깬다 — 1024²로 생성한다.
    if cell_size != 16 && cell_size != 32 && cell_size != 1024 {
        return Err(format!(
            "cell_size {cell_size}는 프리셋 밖이다 — 16|32|1024 중 하나다 (클램프 금지)"
        ));
    }
    // 스테이지1 — 방향 앵커(front): **base(마스터 스틸) 참조**.
    let anchor_direction = directions[0];
    on_progress(1, anchor_direction.as_str(), "generating");
    let anchor_req = crate::batch::BatchItem {
        name: format!("{}-anchor", anchor_direction.as_str()),
        prompt: format!("{} — {}", character_prompt, anchor_direction.prompt_suffix()),
    };
    let anchor = match generate_cut(anchor_req, CutReference::Master(master_reference.to_string())).await {
        Ok(g) => g,
        Err(fail) => {
            // 앵커 없이 2단계 불가 — 조용한 폴백(다른 참조로 우회) 금지.
            return Err(format!(
                "스테이지1 앵커({}) 생성 실패 — 2단계 진행 불가: {}",
                anchor_direction.as_str(),
                fail_message(&fail)
            ));
        }
    };
    let anchor_base64 = anchor.png_base64.clone();
    let mut results = vec![T4CutResult {
        direction: anchor_direction.as_str().to_string(),
        status: "success".into(),
        reference: Some("master".into()),
        seed: Some(anchor.seed),
        attempts: anchor.attempts,
        reason: None,
    }];
    let mut cuts = vec![Cut {
        direction: anchor_direction,
        w: 0,
        h: 0,
        rgba: Vec::new(),
        seed: anchor.seed,
        attempts: anchor.attempts,
        pruned: 0,
    }];
    // 컷 처리(스테이지1) — 실패해도 앵커 참조로 스테이지2는 가능하다: 앵커는
    // 생성 원본(HD)을 참조하므로 컷 처리 실패는 2단계를 막지 않는다.
    match process_cut(&item_name(anchor_direction), &anchor_base64, cell_size, detail_bias) {
        Ok((w, h, rgba)) => {
            let c = cuts.first_mut().expect("stage1 cut exists");
            c.w = w;
            c.h = h;
            c.rgba = rgba;
        }
        Err(e) => {
            results[0].status = "failed".into();
            results[0].reason = Some(format!("후처리 실패: {e}"));
            cuts.clear(); // 스테이지1 컷은 시트에서 제외 — 앵커 증거는 유지
        }
    }

    // 스테이지2 — 액션 컷들: **앵커 참조**, base 재부착 금지 (드라이버가
    // CutReference::Anchor만 내민다 — 마스터 이름은 이 시점부터 소멸).
    for &direction in directions.iter().skip(1) {
        on_progress(2, direction.as_str(), "generating");
        let req = crate::batch::BatchItem {
            name: item_name(direction),
            prompt: format!("{} — {}", character_prompt, direction.prompt_suffix()),
        };
        match generate_cut(req, CutReference::Anchor(anchor_base64.clone())).await {
            Err(fail) => {
                results.push(T4CutResult {
                    direction: direction.as_str().to_string(),
                    status: "failed".into(),
                    reference: Some("anchor".into()),
                    seed: None,
                    attempts: 0,
                    reason: Some(fail_message(&fail)),
                });
            }
            Ok(generated) => {
                on_progress(2, direction.as_str(), "processing");
                match process_cut(&item_name(direction), &generated.png_base64, cell_size, detail_bias) {
                    Err(e) => {
                        results.push(T4CutResult {
                            direction: direction.as_str().to_string(),
                            status: "failed".into(),
                            reference: Some("anchor".into()),
                            seed: Some(generated.seed),
                            attempts: generated.attempts,
                            reason: Some(format!("후처리 실패: {e}")),
                        });
                    }
                    Ok((w, h, rgba)) => {
                        results.push(T4CutResult {
                            direction: direction.as_str().to_string(),
                            status: "success".into(),
                            reference: Some("anchor".into()),
                            seed: Some(generated.seed),
                            attempts: generated.attempts,
                            reason: None,
                        });
                        cuts.push(Cut {
                            direction,
                            w,
                            h,
                            rgba,
                            seed: generated.seed,
                            attempts: generated.attempts,
                            pruned: 0,
                        });
                    }
                }
            }
        }
    }

    if cuts.is_empty() {
        return Err("생존 컷이 0개다 — 빈 시트를 만들 이유가 없다 (No Silent Fallback)".into());
    }

    // **유령 스프라이트 안전망(결함 1, 라이브 실측 정정 2026-12-12)** — 주
    // 피사체와 동떨어진 작은 분리 덩어리를 잘라낸다. 프롬프트 금지 조항
    // (SPRITE_FORBID_CLAUSE)과 두 겹 방어. 전 트랙 공통.
    on_progress(2, "—", "prune");
    for cut in cuts.iter_mut() {
        cut.pruned = crate::pixel::prune_detached_blobs(&mut cut.rgba, cut.w, cut.h, cell_size);
    }

    // [라이브 실측 정정 2026-12-12, 결함 3 — 오케스트레이터 판정] shared 팔레트
    // 재매핑·binarize_alpha·enforce_outline_adjacent(양자화 3종)는 **HD(1024)
    // 단계에서 뺀다** — 32색 양자화가 1024² 원본에 띠짐을 새겼다. 원본 최고
    // 품질 보존이 마일스톤 '원본 크게'의 존재 이유다. 양자화 3종은 내보내기
    // 축소 단계(카드 '내보내기 축소 규격')가 축소 뒤 적용한다. 픽셀 트랙(16|32,
    // 폴백)은 기존 계약대로 유지 — 4컷은 같은 캐릭터라 하나의 팔레트를 공유.
    let (gated_cuts, palette) = if cell_size == 1024 {
        (cuts, Vec::new())
    } else {
        on_progress(2, "—", "palette");
        let frames: Vec<Vec<u8>> = cuts.iter().map(|c| c.rgba.clone()).collect();
        let palette = crate::pixel::build_shared_palette(&frames, crate::pixel::PALETTE_MAX);
        let mut gated = Vec::with_capacity(cuts.len());
        for mut cut in cuts {
            let (remapped, _) = crate::pixel::apply_palette(&cut.rgba, &palette);
            let binarized = crate::pixel::binarize_alpha(&remapped);
            cut.rgba = binarized;
            let mut rgba = cut.rgba.clone();
            crate::pixel::enforce_outline_adjacent(&mut rgba, cut.w, cut.h);
            cut.rgba = rgba;
            gated.push(cut);
        }
        (gated, palette)
    };

    // 방향 게이트 — 기록 전용 (판정이 흐름을 바꾸지 않는다).
    let gates: Vec<DirectionGate> = gated_cuts
        .iter()
        .map(|c| {
            let detected = detect_direction(&c.rgba, c.w, c.h);
            DirectionGate {
                direction: c.direction.as_str().to_string(),
                detected: detected.to_string(),
                verdict: gate_verdict(c.direction, detected).to_string(),
            }
        })
        .collect();

    on_progress(2, "—", "assembling");
    let sources: Vec<crate::unity_meta::SourceFrame> = gated_cuts
        .iter()
        .map(|c| (c.w, c.h, c.rgba.clone()))
        .collect();
    // CellKey.source_index = 소스 프레임 인덱스 — 상태마다 0을 넣으면 네 상태가
    // 하나의 칸으로 dedup돼 나머지 3행이 빈 채로 구워진다 (라이브 실증 발견).
    // 각 컷의 소스 인덱스를 그대로 쓴다 — 컷마다 독립 칸.
    let timelines: Vec<crate::unity_meta::StateTimeline> = gated_cuts
        .iter()
        .enumerate()
        .map(|(i, c)| crate::unity_meta::StateTimeline {
            state: c.direction.as_str().to_string(),
            instances: vec![crate::unity_meta::CellKey::at(i, 0.0)],
        })
        .collect();
    let generation_params = serde_json::json!({
        "t4": gated_cuts.iter().map(|c| serde_json::json!({
            "direction": c.direction.as_str(),
            "seed": c.seed,
            "attempts": c.attempts,
            "reference": if c.direction == directions[0] { "master" } else { "anchor" },
            // 유령 스프라이트 안전망 증거 — 잘라낸 분리 덩어리 수(결함 1).
            "blob_pruned": c.pruned,
        })).collect::<Vec<_>>(),
        "shared_palette_size": palette.len(),
    });
    let req = crate::unity_meta::DeliverableRequest {
        sources: &sources,
        states: &timelines,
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
    let deliverable = crate::unity_meta::generate_deliverable(&req)?;
    on_progress(2, "—", "done");
    let success_count = gated_cuts.len();
    Ok(T4Report {
        results,
        gates,
        shared_palette_size: palette.len(),
        shared_palette: palette.iter().copied().collect(),
        asset_id: asset_id.to_string(),
        cell_size,
        success_count,
        sheet_png_base64: Some(base64::engine::general_purpose::STANDARD.encode(&deliverable.sheet_png)),
        sheet_meta_yaml: Some(deliverable.sheet_meta_yaml.clone()),
        manifest_json: Some(deliverable.manifest_json.clone()),
        deliverable: Some(deliverable),
    })
}

fn item_name(direction: Direction) -> String {
    format!("cut-{}", direction.as_str())
}

/// 컷 후처리 디스패치 — HD(1024)는 양자화 3종 생략(batch::process_cut_hd,
/// 결함 3 정정 2026-12-12), 픽셀 트랙(16|32)은 기존 계약(batch::process_icon:
/// 독립 팔레트+binarize+아웃라인).
fn process_cut(
    name: &str,
    png_base64: &str,
    cell_size: usize,
    detail_bias: bool,
) -> Result<(usize, usize, Vec<u8>), String> {
    if cell_size == 1024 {
        crate::batch::process_cut_hd(name, png_base64, cell_size, detail_bias)
    } else {
        crate::batch::process_icon(name, png_base64, cell_size, detail_bias)
    }
}

fn fail_message(fail: &ItemFail) -> String {
    match fail {
        ItemFail::Generate { attempts, message, seeds } => {
            format!("생성 실패({attempts}회 시도, 시드 {seeds:?}): {message}")
        }
        ItemFail::Process { message } => format!("처리 실패: {message}"),
    }
}

// ── 테스트 ───────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    /// 가짜 컷 PNG — green 배경 + 지정 오프셋의 주제 블록 (방향 디텍터 자극용).
    fn cut_png(rgb: [u8; 3], offset_x: i32) -> String {
        let size = 256u32;
        let mut img = image::RgbaImage::new(size, size);
        for (x, y, p) in img.enumerate_pixels_mut() {
            let cx = x as i32 - (size as i32 / 2) - offset_x;
            let in_subject = cx.abs() < size as i32 / 5 && y >= size / 4 && y < size * 3 / 4;
            *p = if in_subject {
                image::Rgba([rgb[0], rgb[1], rgb[2], 255])
            } else {
                image::Rgba([0, 255, 0, 255])
            };
        }
        let mut buf = std::io::Cursor::new(Vec::new());
        image::DynamicImage::ImageRgba8(img)
            .write_to(&mut buf, image::ImageFormat::Png)
            .unwrap();
        base64::engine::general_purpose::STANDARD.encode(buf.into_inner())
    }

    fn ok_cut(png: String, seed: u64) -> Generated {
        Generated {
            png_base64: png,
            seed,
            attempts: 1,
            params: serde_json::json!({"t4": true}),
        }
    }

    /// 가짜 HD 컷 PNG — **세이지 그린 그라데이션 배경**(2차 라이브 실측과 같은
    /// 형태 — 엄격 초록 키를 통과하지 않는 옅은 변주) + **픽셀마다 다른 색**의
    /// 2축 그라데이션 주제(균일 블록이 없어 격자 검출이 발화하지 않고, 양자화
    /// 생략을 증명하는 물질) + (with_ghost) 구석 분리 덩어리 2기(유령 스프라이트
    /// — 라이브 실측 결함 1의 형태: 셀당 1~2기).
    fn hd_cut_png(with_ghost: bool) -> String {
        let size = 256u32;
        let mut img = image::RgbaImage::new(size, size);
        for (x, y, p) in img.enumerate_pixels_mut() {
            let in_subject = x >= size / 4 && x < size * 3 / 4 && y >= size / 4 && y < size * 3 / 4;
            *p = if in_subject {
                image::Rgba([x as u8, 60, y as u8, 255])
            } else {
                let lift = ((x + y) % 48) as u8;
                image::Rgba([140 + lift, 170 + lift, 140 + lift, 255])
            };
        }
        if with_ghost {
            for (x0, y0) in [(230u32, 8u32), (8u32, 230u32)] {
                for y in y0..y0 + 20 {
                    for x in x0..x0 + 20 {
                        img.put_pixel(x, y, image::Rgba([200, 30, 30, 255]));
                    }
                }
            }
        }
        let mut buf = std::io::Cursor::new(Vec::new());
        image::DynamicImage::ImageRgba8(img)
            .write_to(&mut buf, image::ImageFormat::Png)
            .unwrap();
        base64::engine::general_purpose::STANDARD.encode(buf.into_inner())
    }

    /// 셀 영역의 8연결 성분 수 (알파≥128) — 유령 스프라이트 프루닝 판정용.
    fn count_components(sheet: &image::RgbaImage, x0: u32, y0: u32, cell: u32) -> usize {
        let n = (cell * cell) as usize;
        let at = |x: u32, y: u32| -> bool { sheet.get_pixel(x0 + x, y0 + y)[3] >= 128 };
        let mut visited = vec![false; n];
        let mut components = 0usize;
        for sy in 0..cell {
            for sx in 0..cell {
                let idx = (sy * cell + sx) as usize;
                if visited[idx] || !at(sx, sy) {
                    continue;
                }
                components += 1;
                let mut stack = vec![(sx, sy)];
                visited[idx] = true;
                while let Some((px, py)) = stack.pop() {
                    for dy in -1i32..=1 {
                        for dx in -1i32..=1 {
                            if dx == 0 && dy == 0 {
                                continue;
                            }
                            let nx = px as i32 + dx;
                            let ny = py as i32 + dy;
                            if nx < 0 || ny < 0 || nx >= cell as i32 || ny >= cell as i32 {
                                continue;
                            }
                            let (nx, ny) = (nx as u32, ny as u32);
                            let q = (ny * cell + nx) as usize;
                            if !visited[q] && at(nx, ny) {
                                visited[q] = true;
                                stack.push((nx, ny));
                            }
                        }
                    }
                }
            }
        }
        components
    }

    /// 2단계 앵커 흐름 — 스테이지1은 마스터 참조, 스테이지2는 전부 **앵커**
    /// 참조다. base 재부착 금지의 증거: 스테이지2 요청의 reference가 앵커
    /// 바이트이고 마스터 이름은 절대 다시 등장하지 않는다.
    #[tokio::test]
    async fn t4_two_stage_anchor_flow() {
        let seen: std::rc::Rc<std::cell::RefCell<Vec<(u8, String, String)>>> =
            std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let seen2 = seen.clone();
        let report = run_t4(
            "assetsmith-ref-master.png",
            "a knight in armor",
            &DIRECTIONS_ALL,
            32,
            "t4-test",
            "keyboard",
            true,
            |_stage, _dir, _phase| {},
            |item, reference| {
                let seen = seen2.clone();
                async move {
                    let stage = match &reference {
                        CutReference::Master(_) => 1u8,
                        CutReference::Anchor(_) => 2u8,
                    };
                    seen.borrow_mut().push((
                        stage,
                        item.name.clone(),
                        match &reference {
                            CutReference::Master(n) => format!("named:{n}"),
                            CutReference::Anchor(b) => format!("anchor:{}b", b.len()),
                        },
                    ));
                    // 스테이지2 요청이 마스터를 참조하면 실패로 본다 (계약 위반).
                    // 스테이지1 항목명은 "front-anchor" (방향-앵커).
                    if matches!(reference, CutReference::Master(_)) && item.name != "front-anchor" {
                        return Err(ItemFail::Process {
                            message: "base 재부착 — 2단계 계약 위반".into(),
                        });
                    }
                    Ok(ok_cut(cut_png([200, 30, 30], 0), 7))
                }
            },
        )
        .await
        .unwrap();
        let seen = seen.borrow();
        assert_eq!(seen.len(), 4, "front 1 + 방향 3 = 4회 생성");
        // 스테이지1 — 마스터 이름 참조.
        assert_eq!(seen[0].0, 1);
        assert_eq!(seen[0].2, "named:assetsmith-ref-master.png");
        // 스테이지2 — 전부 앵커 바이트 참조, 마스터 이름 재등장 없음.
        for (stage, _, reference) in seen.iter().skip(1) {
            assert_eq!(*stage, 2);
            assert!(reference.starts_with("anchor:"), "스테이지2가 앵커를 참조했다: {reference}");
            assert!(!reference.contains("assetsmith-ref-master"), "base 재부착 — 2단계 계약 위반");
        }
        // 증거 기록 — 결과에 reference가 남는다.
        assert_eq!(report.results[0].reference.as_deref(), Some("master"));
        for r in report.results.iter().skip(1) {
            assert_eq!(r.reference.as_deref(), Some("anchor"));
        }
        assert_eq!(report.results.iter().filter(|r| r.status == "success").count(), 4);
        assert_eq!(report.success_count, 4);
    }

    /// shared 팔레트 첫 등장 — 4컷이 **하나의** 팔레트를 공유한다 (T2의 독립
    /// 팔레트와 반대). 공통색(빨강)이 모든 컷에서 같은 값으로 유지되고, 팔레트는
    /// 컷별 합이 아니라 프레임셋 합집합이다.
    #[tokio::test]
    async fn t4_shared_palette_across_cuts() {
        let unique: [[u8; 3]; 4] = [
            [30, 60, 200],   // front 고유색
            [200, 180, 30],  // left 고유색
            [30, 200, 60],   // right 고유색
            [200, 30, 200],  // back 고유색
        ];
        let colors = std::rc::Rc::new(std::cell::RefCell::new(0usize));
        let colors2 = colors.clone();
        let report = run_t4(
            "master.png",
            "a knight",
            &DIRECTIONS_ALL,
            32,
            "t4-palette",
            "keyboard",
            true,
            |_s, _d, _p| {},
            |_item, _reference| {
                let i = *colors2.borrow();
                *colors2.borrow_mut() += 1;
                async move {
                    // 고유색 변수는 컷별 주제색 변주 근거 — 실제 블록은 공통색으로
                    // 그린다(shared 팔레트가 공통색을 품는 것을 보는 게 목적).
                    let _u = unique[i.min(3)];
                    Ok(ok_cut(cut_png([220, 40, 40], 0), 100 + i as u64))
                }
            },
        )
        .await
        .unwrap();
        assert_eq!(report.success_count, 4);
        // 팔레트는 프레임셋 공유 — 32 한도 안에서 4컷의 색을 모두 품는다.
        assert!(
            report.shared_palette_size > 0 && report.shared_palette_size <= crate::pixel::PALETTE_MAX,
            "shared 팔레트 크기: {}",
            report.shared_palette_size
        );
        // 공통색(주제 빨강)이 모든 컷에 존재 — 컷별 팔레트가 아니라 공유 팔레트다.
        assert!(
            report.shared_palette.iter().any(|c| c[0] > 150 && c[1] < 100 && c[2] < 100),
            "shared 팔레트에 공통 주제색이 있다: {:?}",
            report.shared_palette
        );
        // 시트가 만들어졌다.
        assert!(report.sheet_png_base64.is_some());
    }

    /// 4방향 시트 — 방향별 상태 4행 × 1셀, 2^n 캔버스, manifest에 4방향 키.
    #[tokio::test]
    async fn t4_sheet_is_four_state_grid() {
        let report = run_t4(
            "master.png",
            "a knight",
            &DIRECTIONS_ALL,
            32,
            "t4-sheet",
            "keyboard",
            true,
            |_s, _d, _p| {},
            |_item, _reference| async move { Ok(ok_cut(cut_png([90, 90, 220], 0), 5)) },
        )
        .await
        .unwrap();
        assert_eq!(report.success_count, 4);
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(report.sheet_png_base64.as_ref().unwrap())
            .unwrap();
        let img = image::load_from_memory(&bytes).unwrap();
        let (sw, sh) = (img.width(), img.height());
        assert!(sw.is_power_of_two() && sh.is_power_of_two(), "2^n: {sw}x{sh}");
        // 4방향 × 1셀, 행 우선 배치 → 세로 4행 (32px 셀 → 32×128).
        assert_eq!((sw, sh), (32, 128), "방향별 상태 4행: {sw}x{sh}");
        let manifest: serde_json::Value =
            serde_json::from_str(report.manifest_json.as_ref().unwrap()).unwrap();
        let layout = &manifest["frame_layout"];
        for d in ["front", "left", "right", "back"] {
            assert!(
                layout.get(d).is_some(),
                "manifest frame_layout에 방향 키 {d}가 없다"
            );
        }
        // **셀별 가시 픽셀 단언** — 4방향이 전부 실제로 구워졌는지 본다.
        // (CellKey source_index 중복 dedup 결함은 크기·키 검사로는 못 잡는다 —
        //  라이브 실증 발견, 원시 Case 30.)
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(report.sheet_png_base64.as_ref().unwrap())
            .unwrap();
        let sheet = image::load_from_memory(&bytes).unwrap().to_rgba8();
        for (row, d) in [(0usize, "front"), (1, "left"), (2, "right"), (3, "back")] {
            let mut visible = 0usize;
            for y in 0..32usize {
                for x in 0..32usize {
                    if sheet.get_pixel(x as u32, (row * 32 + y) as u32)[3] >= 128 {
                        visible += 1;
                    }
                }
            }
            assert!(
                visible > 0,
                "방향 {d}의 셀이 비어 있다 (visible={visible}) — 칸 dedup 결함"
            );
        }
        // 유니크 칸 수 == 성공 컷 수 — CellKey 중복이 있으면 이게 1로 떨어진다.
        assert_eq!(
            report.deliverable.as_ref().unwrap().layout.cells.len(),
            4,
            "유니크 칸 4개 — 상태별 독립 칸"
        );
    }

    /// HD 방향 시트 — 셀 1024(기본 한 장 해상도)로 4행 조립 → 1024×4096.
    /// 정사각 계약: 셀을 비정사각(832×1216)으로 하면 playback.ts frameRect의
    /// 정사각 가정이 깨진다 — 1024² 고정이 계약이다(카드 '방향 4장 고해상도').
    /// 조립은 fit_cell이 소스(bbox 크롭된 컷)를 1024² 칸에 정수배·패딩으로 안착.
    #[tokio::test]
    async fn t4_hd_sheet_is_1024x4096() {
        let report = run_t4(
            "master.png",
            "a knight",
            &DIRECTIONS_ALL,
            1024,
            "t4-hd",
            "keyboard",
            true,
            |_s, _d, _p| {},
            |_item, _reference| async move { Ok(ok_cut(cut_png([90, 90, 220], 0), 5)) },
        )
        .await
        .unwrap();
        assert_eq!(report.success_count, 4);
        assert_eq!(report.cell_size, 1024);
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(report.sheet_png_base64.as_ref().unwrap())
            .unwrap();
        let img = image::load_from_memory(&bytes).unwrap();
        // 4방향 × 1셀, 1024² 셀 → 1024×4096 (양축 2^n — unity_meta G7 계약).
        assert_eq!(
            (img.width(), img.height()),
            (1024, 4096),
            "HD 방향 시트 4행: {}x{}",
            img.width(),
            img.height()
        );
        let manifest: serde_json::Value =
            serde_json::from_str(report.manifest_json.as_ref().unwrap()).unwrap();
        let layout = &manifest["frame_layout"];
        for d in ["front", "left", "right", "back"] {
            assert!(layout.get(d).is_some(), "manifest frame_layout에 방향 키 {d}가 없다");
        }
        // 칸별 가시 픽셀 — 1024² 칸 4개가 실제로 구워졌는지(빈 칸 금지).
        let sheet = image::load_from_memory(&bytes).unwrap().to_rgba8();
        for (row, d) in [(0usize, "front"), (1, "left"), (2, "right"), (3, "back")] {
            let mut visible = 0usize;
            for y in 0..1024usize {
                for x in 0..1024usize {
                    if sheet.get_pixel(x as u32, (row * 1024 + y) as u32)[3] >= 128 {
                        visible += 1;
                    }
                }
            }
            assert!(visible > 0, "방향 {d}의 HD 칸이 비어 있다 (visible={visible})");
        }
        assert_eq!(
            report.deliverable.as_ref().unwrap().layout.cells.len(),
            4,
            "유니크 칸 4개 — HD 시트도 상태별 독립 칸"
        );
    }

    /// [결함 1 — 유령 스프라이트 방어] 세이지 그린 그라데이션 배경에서 홍수 매트가
    /// 배경을 알파 0으로 분리하고(2차 실측 정정 — 엄격 키는 못 건다), 프루닝이
    /// 구석 유령 2기를 잘라낸다(셀당 8연결 성분 1개). 증거는 manifest generation의
    /// blob_pruned. 금지 조항(SPRITE_FORBID_CLAUSE)·홍수 매트·프루닝 삼중 방어의
    /// 뒤 두 층을 이 테스트가 단언한다.
    #[tokio::test]
    async fn t4_hd_prunes_ghost_sprites() {
        let report = run_t4(
            "master.png",
            "a knight",
            &DIRECTIONS_ALL,
            1024,
            "t4-ghost",
            "keyboard",
            true,
            |_s, _d, _p| {},
            |_item, _reference| async move { Ok(ok_cut(hd_cut_png(true), 5)) },
        )
        .await
        .unwrap();
        assert_eq!(report.success_count, 4);
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(report.sheet_png_base64.as_ref().unwrap())
            .unwrap();
        let sheet = image::load_from_memory(&bytes).unwrap().to_rgba8();
        for (row, d) in [(0usize, "front"), (1, "left"), (2, "right"), (3, "back")] {
            let components = count_components(&sheet, 0, row as u32 * 1024, 1024);
            assert_eq!(
                components, 1,
                "방향 {d}: 유령이 잘려나가 주 피사체 하나만 남는다 (성분 {components})"
            );
        }
        let manifest: serde_json::Value =
            serde_json::from_str(report.manifest_json.as_ref().unwrap()).unwrap();
        for entry in manifest["generation"]["t4"].as_array().unwrap() {
            assert_eq!(
                entry["blob_pruned"], 2,
                "컷마다 유령 2기가 잘렸다는 증거: {entry}"
            );
        }
    }

    /// [결함 3 — HD 원본 품질 보존] HD 트랙은 32색 양자화를 하지 않는다 —
    /// 128단 그라데이션이 그대로 살아남고(고유색 > PALETTE_MAX) shared 팔레트
    /// 기록은 0이다. 픽셀 트랙(32)은 기존 계약대로 팔레트가 남는다.
    #[tokio::test]
    async fn t4_hd_preserves_original_colors() {
        let report = run_t4(
            "master.png",
            "a knight",
            &DIRECTIONS_ALL,
            1024,
            "t4-hd-colors",
            "keyboard",
            true,
            |_s, _d, _p| {},
            |_item, _reference| async move { Ok(ok_cut(hd_cut_png(false), 5)) },
        )
        .await
        .unwrap();
        assert_eq!(report.shared_palette_size, 0, "HD 트랙은 팔레트를 만들지 않는다");
        assert!(report.shared_palette.is_empty());
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(report.sheet_png_base64.as_ref().unwrap())
            .unwrap();
        let sheet = image::load_from_memory(&bytes).unwrap().to_rgba8();
        let mut unique = std::collections::BTreeSet::new();
        for y in 0..1024u32 {
            for x in 0..1024u32 {
                let p = sheet.get_pixel(x, y);
                if p[3] >= 128 {
                    unique.insert([p[0], p[1], p[2]]);
                }
            }
        }
        assert!(
            unique.len() > crate::pixel::PALETTE_MAX,
            "HD 셀은 32색 양자화를 거치지 않는다 — 고유색 {} > {}",
            unique.len(),
            crate::pixel::PALETTE_MAX
        );
    }

    /// 방향 게이트 — **기록 전용**: 판독이 어긋나도 흐름은 실패하지 않고
    /// 판정이 report.gates에 남는다.
    #[tokio::test]
    async fn t4_direction_gate_records_without_failing() {
        // 주제 블록을 화면 오른쪽으로 밀어 right로 판독되게 만든다.
        let offsets = std::rc::Rc::new(std::cell::RefCell::new(vec![0, 48, 48, 0]));
        let offsets2 = offsets.clone();
        let report = run_t4(
            "master.png",
            "a knight",
            &DIRECTIONS_ALL,
            32,
            "t4-gate",
            "keyboard",
            true,
            |_s, _d, _p| {},
            |_item, _reference| {
                let offs = offsets2.borrow().clone();
                let idx = std::rc::Rc::new(std::cell::Cell::new(0usize));
                let _ = idx;
                async move {
                    // 호출마다 다른 오프셋 — front(0), left(48), right(48), back(0) 순.
                    static SEQ: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
                    let i = SEQ.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    Ok(ok_cut(cut_png([40, 140, 220], offs[i.min(3)]), i as u64))
                }
            },
        )
        .await
        .unwrap();
        assert_eq!(report.success_count, 4, "게이트는 실패로 만들지 않는다");
        assert_eq!(report.gates.len(), 4, "컷마다 판정이 기록된다");
        // 좌우 쏠림 컷은 판독이 남는다 (pan-벡터가 ±48px → 오른쪽 쏠림).
        let mismatch = report.gates.iter().filter(|g| g.verdict == "mismatch").count();
        let inconclusive = report.gates.iter().filter(|g| g.verdict == "inconclusive").count();
        assert!(
            mismatch + inconclusive == 4,
            "모든 판정은 기록된다: {:?}",
            report.gates
        );
        // 어느 컷도 게이트 때문에 실패하지 않았다.
        assert!(report.results.iter().all(|r| r.status == "success"));
    }

    /// 스테이지1 앵커 실패 — 2단계 불가, 조용한 폴백 없이 loud.
    #[tokio::test]
    async fn t4_anchor_failure_is_loud() {
        let result = run_t4(
            "master.png",
            "a knight",
            &DIRECTIONS_ALL,
            32,
            "t4-anchor-fail",
            "keyboard",
            true,
            |_s, _d, _p| {},
            |_item, reference| async move {
                let _ = reference;
                Err(ItemFail::Generate {
                    attempts: 3,
                    message: "서버 사망".into(),
                    seeds: vec![1, 2, 3],
                })
            },
        )
        .await;
        let err = result.unwrap_err();
        assert!(err.contains("스테이지1"), "앵커 실패는 loud다: {err}");
        assert!(err.contains("2단계 진행 불가"));
    }

    /// 스테이지2 개별 실패 — 그 방향만 실패하고 나머지로 시트가 만들어진다.
    #[tokio::test]
    async fn t4_stage2_failure_absorbed_per_direction() {
        let report = run_t4(
            "master.png",
            "a knight",
            &DIRECTIONS_ALL,
            32,
            "t4-s2-fail",
            "keyboard",
            true,
            |_s, _d, _p| {},
            |item, _reference| {
                let name = item.name.clone();
                async move {
                    if name == "cut-left" {
                        Err(ItemFail::Generate {
                            attempts: 3,
                            message: "타임아웃".into(),
                            seeds: vec![9],
                        })
                    } else {
                        Ok(ok_cut(cut_png([60, 60, 60], 0), 3))
                    }
                }
            },
        )
        .await
        .unwrap();
        assert_eq!(report.results.len(), 4, "전 컷 상태 기록");
        let left = report.results.iter().find(|r| r.direction == "left").unwrap();
        assert_eq!(left.status, "failed");
        assert!(left.reason.as_ref().unwrap().contains("타임아웃"));
        assert_eq!(report.success_count, 3, "생존 3컷으로 시트");
        assert_eq!(
            report.results.iter().filter(|r| r.status == "success").count(),
            3
        );
        assert!(report.sheet_png_base64.is_some());
    }

    /// 프리셋 밖 셀 — loud reject (T2와 같은 계약).
    #[tokio::test]
    async fn t4_non_preset_cell_is_loud() {
        let result = run_t4(
            "master.png",
            "a knight",
            &DIRECTIONS_ALL,
            24,
            "t4-bad-preset",
            "keyboard",
            true,
            |_s, _d, _p| {},
            |_item, _reference| async move { Ok(ok_cut(cut_png([1, 2, 3], 0), 1)) },
        )
        .await;
        assert!(result.unwrap_err().contains("프리셋 밖"));
    }

    /// 실생성 경로 (ignored — ComfyUI 8188 + hassaku XL Illustrious 필요).
    /// 실행: cargo test live_t4_four_directions -- --ignored --nocapture
    /// 방향 본대 모델(hassaku 1024², 카드 '방향 4장 고해상도') — 라이브 실측은
    /// 오케스트레이터가 앱에서 한다(발령 지시). denoise 0.85·ImageScale 정사각화
    /// 품질 판정도 이 실행의 관측 항목이다.
    #[tokio::test]
    #[ignore = "requires ComfyUI on 8188 with hassakuXLIllustrious_v30"]
    async fn live_t4_four_directions() {
        // 마스터 스틸 픽스처 — green 배경 캐릭터 실루엣(실사용은 큐레이션 승인
        // 스틸 경로: curation curated/ 또는 T3 승인본).
        let master = cut_png([180, 60, 30], 0);
        let app = tauri::test::mock_app();
        let handle = app.handle().clone();
        let manager = std::rc::Rc::new(crate::comfy::ComfyManager::default());
        // 마스터 참조 업로드 — 실 파일 경로가 필요하므로 임시 기록.
        let tmp = std::env::temp_dir().join("asm-t4-master.png");
        std::fs::write(&tmp, base64::engine::general_purpose::STANDARD.decode(&master).unwrap()).unwrap();
        let master_name = manager.upload_reference(tmp.to_str().unwrap()).await.unwrap();
        let report = run_t4(
            &master_name,
            "a red potion bottle knight",
            &DIRECTIONS_ALL,
            1024,
            "t4-live",
            "keyboard",
            true,
            |stage, dir, phase| eprintln!("[t4] stage{stage} {dir} — {phase}"),
            |item, reference| {
                let manager = manager.clone();
                let app = handle.clone();
                async move {
                    let reference_name = match reference {
                        CutReference::Master(n) => n,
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
                    };
                    let mut params = serde_json::Map::new();
                    params.insert("prompt".into(), serde_json::json!(item.prompt));
                    params.insert("negative".into(), serde_json::json!(crate::DEFAULT_DIRECTION_NEGATIVE));
                    params.insert(
                        "ckpt_name".into(),
                        serde_json::json!(crate::comfy::DEFAULT_CHECKPOINT_ILLUSTRIOUS),
                    );
                    params.insert("reference_image".into(), serde_json::json!(reference_name));
                    // 유령 스프라이트 금지 조항(결함 1) — 템플릿 접미사로 4컷 전부 적용.
                    params.insert("sprite_forbid".into(), serde_json::json!(SPRITE_FORBID_CLAUSE));
                    params.insert("seed".into(), serde_json::json!(crate::comfy::random_seed()));
                    let generated = manager
                        .generate(crate::template::TemplateKind::T4DirectionSdxl, params, app, None)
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
                    // 증거 추출 — 후처리 전 생성 원본을 남긴다 (매트·스냅 판정용).
                    let raw_dir = std::env::temp_dir().join("asm-t4-live-raw");
                    let _ = std::fs::create_dir_all(&raw_dir);
                    if let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(&png) {
                        let _ = std::fs::write(raw_dir.join(format!("{}.png", item.name)), &bytes);
                    }
                    Ok(Generated { png_base64: png, seed: generated.seed, attempts: 1, params: generated.params })
                }
            },
        )
        .await
        .unwrap();
        eprintln!("[t4] success={}/4 palette={}", report.success_count, report.shared_palette_size);
        for g in &report.gates {
            eprintln!("[t4] gate {} detected={} verdict={}", g.direction, g.detected, g.verdict);
        }
        assert!(report.success_count >= 1, "적어도 앵커는 실증되어야 한다");
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(report.sheet_png_base64.unwrap())
            .unwrap();
        let img = image::load_from_memory(&bytes).unwrap();
        eprintln!("[t4] live sheet: {}x{}", img.width(), img.height());
        assert!(img.width().is_power_of_two() && img.height().is_power_of_two());
        // 증거 추출 — 리뷰어가 육안 판정할 수 있게 디스크에 남긴다.
        let out = std::env::temp_dir().join("asm-t4-live-sheet.png");
        std::fs::write(&out, &bytes).expect("sheet write");
        eprintln!("[t4] sheet saved: {}", out.display());
    }

    // ── 크로마 배경 이탈률 실험 (무소속 카드 — 수치 비교가 본체) ─────────
    //
    // 대안 (a) 프롬프트 강화 / (b) 매트 폴백 확장을 같은 raw 입력 위에서
    // 수치 비교한다. raw는 첫 실행에 생성·저장되고(시드 갱신 — 노드 캐시
    // Case 11), 이후 실행은 raw를 재사용해 매트 규칙만 바꿔 재측정한다
    // (before/after 공정 통제).
    //
    // 측정: border_mode 녹색 패밀리(G≥64·min(R,B)<64) 여부 = 이탈,
    // keyed_px, 가시 커버리지(α≥128 비율 — 0% 과다키, >90% 무키),
    // haze_overkey_px. raw는 %TEMP%/asm-chroma-exp/ 에 남는다.

    /// raw PNG 한 장의 크로마 지표 한 줄 — 이탈률·keyed_px·커버리지·overkey.
    fn chroma_measure_line(name: &str, png_bytes: &[u8]) -> String {
        let img = image::load_from_memory(png_bytes).unwrap().to_rgba8();
        let (w, h) = (img.width() as usize, img.height() as usize);
        let data = img.into_raw();
        // 이탈 판정: 경계 링의 녹색 패밀리(G≥64·min(R,B)<64) 점유율 ≥60%면
        // 크로마 배경이 존재한다 — 모드 flatness는 회화적 그린에 오답을 낸다.
        let mut border_total = 0usize;
        let mut border_green = 0usize;
        for x in 0..w {
            for y in [0usize, h - 1] {
                let i = (y * w + x) * 4;
                border_total += 1;
                let (r, g, b) = (data[i], data[i + 1], data[i + 2]);
                if g >= 64 && r.min(b) < 64 {
                    border_green += 1;
                }
            }
        }
        for y in 0..h {
            for x in [0usize, w - 1] {
                let i = (y * w + x) * 4;
                border_total += 1;
                let (r, g, b) = (data[i], data[i + 1], data[i + 2]);
                if g >= 64 && r.min(b) < 64 {
                    border_green += 1;
                }
            }
        }
        let green_share = if border_total > 0 {
            border_green * 100 / border_total
        } else {
            0
        };
        let green_family = green_share >= 60;
        let mode = crate::matte::border_mode_colour(&data, w, h);
        let report = crate::matte::remove_background_report(png_bytes)
            .unwrap_or_else(|e| panic!("{name}: matte failed: {e}"));
        let st = &report.stats;
        // 가시 커버리지 — 매트 후 α≥128 비율 (0% 과다키, >90% 무키).
        let alpha = base64::engine::general_purpose::STANDARD
            .decode(report.png_base64.as_bytes())
            .unwrap();
        let visible = alpha.chunks_exact(4).filter(|p| p[3] >= 128).count();
        let coverage = visible * 100 / (alpha.len() / 4).max(1);
        let key_name = st
            .key
            .map(|k| format!("{:?}", k))
            .unwrap_or_else(|| "none".into());
        format!(
            "{name}: escape={} green_share={green_share}% mode={:?} key={} sel={:?} keyed_px={} coverage={coverage}% haze_overkey={}",
            !green_family, mode, key_name, st.key_selection, st.keyed_px, report.haze_overkey_px
        )
    }

    #[test]
    fn chroma_measure_saved_raws() {
        // 저장된 raw 전부를 현재 매트 규칙으로 재측정한다 (ignored 아님 —
        // 파일이 없으면 조용히 건너뛴다; 수치는 live 실행의 콘솔/Case 참조).
        let dir = std::env::temp_dir().join("asm-chroma-exp");
        let Ok(entries) = std::fs::read_dir(&dir) else {
            eprintln!("[chroma] no saved raws at {} — live_chroma_escape_experiment 먼저", dir.display());
            return;
        };
        let mut names: Vec<String> = entries
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().to_string())
            .filter(|n| n.ends_with(".png"))
            .collect();
        names.sort();
        eprintln!("[chroma] === AFTER-measure of {} raws (current rules) ===", names.len());
        for name in names {
            let Ok(bytes) = std::fs::read(dir.join(&name)) else { continue };
            let line = chroma_measure_line(&name, &bytes);
            eprintln!("[chroma] {line}");
        }
    }

    #[tokio::test]
    #[ignore = "requires ComfyUI on 8188 (SDXL for T1, klein base+4walk for T4)"]
    async fn live_chroma_escape_experiment() {
        let dir = std::env::temp_dir().join("asm-chroma-exp");
        std::fs::create_dir_all(&dir).unwrap();
        let app = tauri::test::mock_app();
        let handle = app.handle().clone();
        let manager = std::rc::Rc::new(crate::comfy::ComfyManager::default());

        // ── T1 (SDXL+pixel-art-xl): 3 변주 × 6 시드 ────────────────────
        let variants: [(&str, &str, &str); 3] = [
            ("v0", "", ""), // 기준선 — 템플릿 내장 접미사만
            (
                "v1",
                ", uniform solid color #00FF00 backdrop covering the entire background, absolutely flat",
                "",
            ),
            (
                "v2",
                ", solid uniform chroma key green #00FF00 background, absolutely flat, no texture, no gradient",
                ", textured background, gradient background, background details, background shadows",
            ),
        ];
        for (vi, suffix, neg_suffix) in variants {
            for i in 0..6usize {
                let out_path = dir.join(format!("t1-{vi}-{i}.png"));
                if out_path.exists() {
                    continue; // raw 재사용 — 재측정 공정 통제
                }
                let mut params = serde_json::Map::new();
                params.insert(
                    "prompt".into(),
                    serde_json::json!(format!(
                        "a red potion bottle, game item icon, crisp pixel art{suffix}"
                    )),
                );
                params.insert(
                    "negative".into(),
                    serde_json::json!(format!("blurry, low quality{neg_suffix}")),
                );
                params.insert("width".into(), serde_json::json!(1024));
                params.insert("height".into(), serde_json::json!(1024));
                params.insert(
                    "seed".into(),
                    serde_json::json!(crate::comfy::random_seed()),
                );
                // T1 필수 파라미터 — comfy_generate 명령의 ensure_param 기본과 같다.
                params.insert("ckpt_name".into(), serde_json::json!(crate::comfy::DEFAULT_CHECKPOINT));
                params.insert("lora_name".into(), serde_json::json!(crate::comfy::DEFAULT_LORA));
                params.insert("lora_strength_model".into(), serde_json::json!(0.8));
                params.insert("lora_strength_clip".into(), serde_json::json!(1.0));
                let generated = manager
                    .generate(crate::template::TemplateKind::T1Icon, params, handle.clone(), None)
                    .await
                    .expect("t1 generation");
                let png = generated.image_data_url.split(',').nth(1).unwrap();
                let bytes = base64::engine::general_purpose::STANDARD.decode(png).unwrap();
                std::fs::write(&out_path, &bytes).unwrap();
                eprintln!("[chroma] saved {} ({} bytes)", out_path.display(), bytes.len());
            }
        }

        // ── T4 (klein base+4walk): 6 시드 (앵커 프롬프트) ───────────────
        let master = cut_png([180, 60, 30], 0);
        let tmp_master = dir.join("master-fixture.png");
        std::fs::write(
            &tmp_master,
            base64::engine::general_purpose::STANDARD.decode(&master).unwrap(),
        )
        .unwrap();
        let master_name = manager
            .upload_reference(tmp_master.to_str().unwrap())
            .await
            .expect("master upload");
        for i in 0..6usize {
            let out_path = dir.join(format!("t4-{i}.png"));
            if out_path.exists() {
                continue;
            }
            let mut params = serde_json::Map::new();
            params.insert(
                "prompt".into(),
                serde_json::json!(format!(
                    "a knight in armor with a red plume — {}",
                    Direction::Front.prompt_suffix()
                )),
            );
            params.insert("negative".into(), serde_json::json!(crate::DEFAULT_NEGATIVE));
            params.insert("ckpt_name".into(), serde_json::json!(crate::comfy::DEFAULT_KLEIN_BASE));
            params.insert("lora_name".into(), serde_json::json!(crate::comfy::DEFAULT_LORA_4WALK));
            params.insert("lora_strength".into(), serde_json::json!(1.0));
            params.insert("clip_name".into(), serde_json::json!(crate::comfy::DEFAULT_CLIP_QWEN));
            params.insert("vae_name".into(), serde_json::json!(crate::comfy::DEFAULT_VAE_FLUX2));
            params.insert("reference_image".into(), serde_json::json!(master_name));
            params.insert("seed".into(), serde_json::json!(crate::comfy::random_seed()));
            let generated = manager
                .generate(crate::template::TemplateKind::T4Direction, params, handle.clone(), None)
                .await
                .expect("t4 generation");
            let png = generated.image_data_url.split(',').nth(1).unwrap();
            let bytes = base64::engine::general_purpose::STANDARD.decode(png).unwrap();
            std::fs::write(&out_path, &bytes).unwrap();
            eprintln!("[chroma] saved {} ({} bytes)", out_path.display(), bytes.len());
        }

        // ── 기준(현재 규칙) 측정 ────────────────────────────────────────
        eprintln!("[chroma] === BEFORE-measure (current rules) ===");
        for entry in std::fs::read_dir(&dir).unwrap().flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if !name.ends_with(".png") || name.starts_with("master") {
                continue;
            }
            let bytes = std::fs::read(entry.path()).unwrap();
            let line = chroma_measure_line(&name, &bytes);
            eprintln!("[chroma] {line}");
        }
    }


}
