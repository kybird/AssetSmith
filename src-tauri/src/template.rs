// Workflow template engine (M1).
//
// Templates are ComfyUI `/prompt` API workflow JSON files embedded into the
// binary via include_str!. Placeholders use `{{name}}` inside string values.
//
// Substitution rules:
// - A string value that is exactly one placeholder is replaced by the
//   parameter's typed JSON value (numbers stay numbers — seed/width/height).
// - A placeholder embedded in a longer string is interpolated as text
//   (strings verbatim, other types via their JSON representation).
//
// Strictness (card AC#3 — reject before submission):
// - a placeholder whose parameter is missing (or JSON null) -> Err
// - a supplied parameter the template never references -> Err (catches typos)
// - malformed placeholders (unclosed/empty) -> Err at render/scan time

use serde_json::{Map, Value};
use std::collections::BTreeSet;

pub const T1_JSON: &str = include_str!("../templates/t1_icon.json");
pub const T3_JSON: &str = include_str!("../templates/t3_master_still.json");
pub const T3_REF_JSON: &str = include_str!("../templates/t3_master_still_ref.json");
pub const T4_JSON: &str = include_str!("../templates/t4_direction.json");
pub const T4_1024_JSON: &str = include_str!("../templates/t4_direction_1024.json");
/// T4 SDXL 변형 — hassaku(Illustrious, SDXL 계열) 체크포인트로 1024² 정사각을
/// 방향별로 굽는다(카드 '방향 4장 고해상도', 2026-12-12). img2img 참조는
/// t3_master_still_ref 체인(LoadImage→ImageScale 1024²→VAEEncode→KSampler)과
/// 같고, 샘플러 값은 rigpose 실증 문서 §2(28 steps·cfg 6.0·dpmpp_2m/karras)를
/// 따른다. denoise 0.85 고정 — 참조가 시드로 살아남으려면 1.0이면 안 된다
/// (denoise 1.0 img2img는 참조 내용을 완전히 삼킨다 — latent 크기만 남는다).
/// {{sprite_forbid}}는 유령 스프라이트 금지 조항(t4::SPRITE_FORBID_CLAUSE —
/// 결함 1, 라이브 실측 정정)을 받고, 음수 접미사에도 sprite icon·inset
/// thumbnail 금지 태그가 있다(프롬프트층 두 겹 + 후처리 프루닝 안전망).
pub const T4_SDXL_JSON: &str = include_str!("../templates/t4_direction_sdxl.json");
pub const T6_JSON: &str = include_str!("../templates/t6_tile.json");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TemplateKind {
    /// T1 — 아이콘 단건 (SDXL+pixel-art-xl, 정사각 1장)
    T1Icon,
    /// T3 — 캐릭터 마스터 스틸, 텍스트 전용 (SDXL, 세로 1장, 승인 단계용 원본)
    T3MasterStill,
    /// T3 변주 — 레퍼런스 img2img (LoadImage→VAEEncode→KSampler, denoise<1).
    /// `t3_master_still`에 reference_image가 공급되면 커맨드 계층이 자동 라우팅.
    T3MasterStillRef,
    /// T4 — 방향 정지 1컷 (klein base 4B + 4walk LoRA, 512², 레퍼런스 edit).
    /// 4컷은 t4.rs 2단계 앵커 드라이버가 이 템플릿을 방향별로 4번 구동한다 —
    /// 스테이지1은 마스터 스틸 참조, 스테이지2는 앵커 참조(base 재부착 금지).
    /// [폴백 존치] t5 걷기 경로가 이 klein 템플릿을 그대로 쓴다(lib.rs
    /// t5_generate_walksheet) — 방향 정지 본대는 T4DirectionSdxl로 교체됐다
    /// (카드 '방향 4장 고해상도', 2026-12-12).
    T4Direction,
    /// T4 SDXL — 방향 정지 1컷 (hassaku Illustrious, 1024² 정사각, img2img 참조).
    /// 방향 정지 본대 템플릿 — t4_generate_sheet가 구동한다. 2단계 앵커 구조는
    /// 드라이버(t4.rs CutReference)가 소유하고 이 템플릿은 참조를 img2img로
    /// 받는다. UI 갤러리에는 노출하지 않는다(T4Direction1024와 같은 규칙).
    T4DirectionSdxl,
    /// T6 — 시밀러 타일 단건 (SDXL+pixel-art-xl, 접미사 없음 — 타일 프롬프트는
    /// 파라미터가 온전히 소유한다: centered 접미사는 타일에 독이다).
    T6Tile,
    /// T4 1024² 변형 — 같은 klein base+4walk 워크플로를 1024² 랜텐트로 굽는다.
    /// 실전 투입 카드의 칸 점유율 실험(안2)용 — UI 갤러리에는 노출하지 않는다.
    T4Direction1024,
}

impl TemplateKind {
    pub const ALL: [TemplateKind; 7] = [
        TemplateKind::T1Icon,
        TemplateKind::T3MasterStill,
        TemplateKind::T3MasterStillRef,
        TemplateKind::T4Direction,
        TemplateKind::T6Tile,
        TemplateKind::T4Direction1024,
        TemplateKind::T4DirectionSdxl,
    ];

    /// UI 갤러리에 노출할 템플릿만 — 변주는 레퍼런스 입력 유무로 자동 선택된다.
    pub fn user_facing() -> [TemplateKind; 4] {
        [
            TemplateKind::T1Icon,
            TemplateKind::T3MasterStill,
            TemplateKind::T4Direction,
            TemplateKind::T6Tile,
        ]
    }

    pub fn id(self) -> &'static str {
        match self {
            TemplateKind::T1Icon => "t1_icon",
            TemplateKind::T3MasterStill => "t3_master_still",
            TemplateKind::T3MasterStillRef => "t3_master_still_ref",
            TemplateKind::T4Direction => "t4_direction",
            TemplateKind::T6Tile => "t6_tile",
            TemplateKind::T4Direction1024 => "t4_direction_1024",
            TemplateKind::T4DirectionSdxl => "t4_direction_sdxl",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            TemplateKind::T1Icon => "T1 · 아이콘 (단건)",
            TemplateKind::T3MasterStill => "T3 · 캐릭터 마스터 스틸",
            TemplateKind::T3MasterStillRef => "T3 · 캐릭터 마스터 스틸 (레퍼런스)",
            TemplateKind::T4Direction => "T4 · 방향 정지 1컷 (klein base)",
            TemplateKind::T6Tile => "T6 · 시밀러 타일 (SDXL)",
            TemplateKind::T4Direction1024 => "T4 · 방향 정지 1컷 (klein base, 1024²)",
            TemplateKind::T4DirectionSdxl => "T4 · 방향 정지 1컷 (기본 모델, 1024²)",
        }
    }

    pub fn json(self) -> &'static str {
        match self {
            TemplateKind::T1Icon => T1_JSON,
            TemplateKind::T3MasterStill => T3_JSON,
            TemplateKind::T3MasterStillRef => T3_REF_JSON,
            TemplateKind::T4Direction => T4_JSON,
            TemplateKind::T6Tile => T6_JSON,
            TemplateKind::T4Direction1024 => T4_1024_JSON,
            TemplateKind::T4DirectionSdxl => T4_SDXL_JSON,
        }
    }

    pub fn from_id(s: &str) -> Option<Self> {
        TemplateKind::ALL.into_iter().find(|k| k.id() == s)
    }

    /// Render this template into a /prompt-ready workflow value.
    pub fn render(self, params: &Map<String, Value>) -> Result<Value, String> {
        render(self.id(), self.json(), params)
    }
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct TemplateInfo {
    pub id: String,
    pub label: String,
    pub required_params: Vec<String>,
}

/// Introspection for the UI (template gallery / parameter forms).
pub fn templates_list() -> Result<Vec<TemplateInfo>, String> {
    TemplateKind::user_facing()
        .iter()
        .map(|k| {
            Ok(TemplateInfo {
                id: k.id().to_string(),
                label: k.label().to_string(),
                required_params: required_params(k.json())?,
            })
        })
        .collect()
}

/// Render a template string with parameters. Pure — no network, no I/O —
/// so rejection of un-substitutable parameters happens before submission.
pub fn render(
    template_id: &str,
    template_json: &str,
    params: &Map<String, Value>,
) -> Result<Value, String> {
    let mut value: Value = serde_json::from_str(template_json)
        .map_err(|e| format!("template {template_id} is not valid JSON: {e}"))?;
    let mut used = BTreeSet::new();
    substitute(&mut value, params, &mut used).map_err(|e| format!("template {template_id}: {e}"))?;

    let unused: Vec<&str> = params
        .keys()
        .filter(|k| !used.contains(k.as_str()))
        .map(|k| k.as_str())
        .collect();
    if !unused.is_empty() {
        return Err(format!(
            "template {template_id}: parameters not used by template: {}",
            unused.join(", ")
        ));
    }
    Ok(value)
}

/// Sorted unique placeholder names a template requires.
pub fn required_params(template_json: &str) -> Result<Vec<String>, String> {
    let value: Value = serde_json::from_str(template_json)
        .map_err(|e| format!("template is not valid JSON: {e}"))?;
    let mut names = BTreeSet::new();
    collect_placeholders(&value, &mut names)?;
    Ok(names.into_iter().collect())
}

fn collect_placeholders(node: &Value, names: &mut BTreeSet<String>) -> Result<(), String> {
    match node {
        Value::String(s) => {
            for name in extract_placeholders(s)? {
                names.insert(name);
            }
            Ok(())
        }
        Value::Array(arr) => arr.iter().try_for_each(|v| collect_placeholders(v, names)),
        Value::Object(map) => map.values().try_for_each(|v| collect_placeholders(v, names)),
        _ => Ok(()),
    }
}

fn substitute(
    node: &mut Value,
    params: &Map<String, Value>,
    used: &mut BTreeSet<String>,
) -> Result<(), String> {
    match node {
        Value::String(s) => {
            let original = s.clone();
            let names = extract_placeholders(&original)?;
            if names.is_empty() {
                return Ok(());
            }
            if is_single_placeholder(&original, &names) {
                let name = &names[0];
                let value = fetch_param(params, name, &original)?;
                used.insert(name.clone());
                *node = value;
            } else {
                let mut out = original.clone();
                for name in &names {
                    let value = fetch_param(params, name, &original)?;
                    used.insert(name.clone());
                    let text = match &value {
                        Value::String(t) => t.clone(),
                        other => other.to_string(),
                    };
                    out = out.replace(&format!("{{{{{name}}}}}"), &text);
                }
                *s = out;
            }
            Ok(())
        }
        Value::Array(arr) => arr.iter_mut().try_for_each(|v| substitute(v, params, used)),
        Value::Object(map) => map
            .values_mut()
            .try_for_each(|v| substitute(v, params, used)),
        _ => Ok(()),
    }
}

fn fetch_param(params: &Map<String, Value>, name: &str, at: &str) -> Result<Value, String> {
    match params.get(name) {
        None => Err(format!("missing required parameter `{name}` (needed by {at:?})")),
        Some(v) if v.is_null() => {
            Err(format!("missing required parameter `{name}` (null supplied)"))
        }
        Some(v) => Ok(v.clone()),
    }
}

fn is_single_placeholder(s: &str, names: &[String]) -> bool {
    names.len() == 1 && s.trim() == format!("{{{{{}}}}}", names[0])
}

fn extract_placeholders(s: &str) -> Result<Vec<String>, String> {
    let mut names = Vec::new();
    let mut rest = s;
    while let Some(start) = rest.find("{{") {
        let after = &rest[start + 2..];
        match after.find("}}") {
            Some(end) => {
                let name = after[..end].trim();
                if name.is_empty() || name.contains("{{") {
                    return Err(format!("malformed placeholder in {s:?}"));
                }
                names.push(name.to_string());
                rest = &after[end + 2..];
            }
            None => return Err(format!("unclosed placeholder in {s:?}")),
        }
    }
    Ok(names)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn full_params(prompt: &str, w: u32, h: u32) -> Map<String, Value> {
        let mut m = Map::new();
        m.insert("prompt".into(), json!(prompt));
        m.insert("negative".into(), json!("blurry, low quality, text"));
        m.insert("seed".into(), json!(42u64));
        m.insert("width".into(), json!(w));
        m.insert("height".into(), json!(h));
        m.insert("ckpt_name".into(), json!("sd_xl_base_1.0.safetensors"));
        m
    }

    /// T1 additionally requires the LoRA chain parameters.
    fn t1_params(prompt: &str, w: u32, h: u32) -> Map<String, Value> {
        let mut m = full_params(prompt, w, h);
        m.insert("lora_name".into(), json!("pixel-art-xl.safetensors"));
        m.insert("lora_strength_model".into(), json!(0.8));
        m.insert("lora_strength_clip".into(), json!(1.0));
        m
    }

    #[test]
    fn t1_renders_typed_values() {
        let wf = TemplateKind::T1Icon
            .render(&t1_params("iron key icon, pixel art", 1024, 1024))
            .expect("t1 must render");
        assert_eq!(wf["3"]["inputs"]["seed"], json!(42u64), "seed stays a number");
        assert_eq!(wf["5"]["inputs"]["width"], json!(1024u32));
        assert_eq!(wf["4"]["inputs"]["ckpt_name"], json!("sd_xl_base_1.0.safetensors"));
        assert_eq!(wf["9"]["inputs"]["filename_prefix"], json!("assetsmith/t1-icon"));
        // LoraLoader chain: model/clip flow through node 10.
        assert_eq!(wf["10"]["class_type"], json!("LoraLoader"));
        assert_eq!(wf["10"]["inputs"]["lora_name"], json!("pixel-art-xl.safetensors"));
        assert_eq!(wf["10"]["inputs"]["strength_model"], json!(0.8), "strength stays a number");
        assert_eq!(wf["10"]["inputs"]["model"], json!(["4", 0]));
        assert_eq!(wf["3"]["inputs"]["model"], json!(["10", 0]), "KSampler consumes LoRA model");
        assert_eq!(wf["6"]["inputs"]["clip"], json!(["10", 1]), "positive uses LoRA clip");
        assert_eq!(wf["7"]["inputs"]["clip"], json!(["10", 1]), "negative uses LoRA clip");
        assert_eq!(wf["8"]["inputs"]["vae"], json!(["4", 2]), "VAE stays on checkpoint");
        assert!(wf["6"]["inputs"]["text"].as_str().unwrap().contains("pixelartstyle"));
        assert!(!wf.to_string().contains("{{"), "no placeholder may remain");
    }

    #[test]
    fn t3_renders() {
        let wf = TemplateKind::T3MasterStill.render(&full_params("hero character master still", 832, 1216))
            .expect("t3 must render");
        assert_eq!(wf["5"]["inputs"]["height"], json!(1216u32));
        assert_eq!(wf["3"]["inputs"]["steps"], json!(28));
        assert!(!wf.to_string().contains("{{"));
    }

    /// T3 ref variant: NO width/height — img2img latent size comes from the
    /// reference image itself (VAEEncode), the engine must not be handed
    /// dimensions it cannot substitute anywhere.
    fn t3_ref_params(prompt: &str) -> Map<String, Value> {
        let mut m = Map::new();
        m.insert("prompt".into(), json!(prompt));
        m.insert("negative".into(), json!("blurry, low quality, text"));
        m.insert("seed".into(), json!(42u64));
        m.insert("ckpt_name".into(), json!("sd_xl_base_1.0.safetensors"));
        m.insert("reference_image".into(), json!("assetsmith-ref-abc.png"));
        m.insert("denoise".into(), json!(0.55));
        m
    }

    #[test]
    fn t3_ref_renders_img2img_chain() {
        let wf = TemplateKind::T3MasterStillRef
            .render(&t3_ref_params("hero master still"))
            .expect("t3 ref must render");
        assert_eq!(wf["11"]["class_type"], json!("LoadImage"));
        assert_eq!(wf["11"]["inputs"]["image"], json!("assetsmith-ref-abc.png"));
        assert_eq!(wf["12"]["class_type"], json!("VAEEncode"));
        assert_eq!(wf["12"]["inputs"]["pixels"], json!(["11", 0]));
        assert_eq!(wf["12"]["inputs"]["vae"], json!(["4", 2]));
        assert_eq!(wf["3"]["inputs"]["latent_image"], json!(["12", 0]), "KSampler eats encoded reference latent");
        assert_eq!(wf["3"]["inputs"]["denoise"], json!(0.55), "denoise stays a number");
        assert_eq!(wf["9"]["inputs"]["filename_prefix"], json!("assetsmith/t3-master"));
        assert!(!wf.to_string().contains("{{"));
    }

    #[test]
    fn t3_ref_rejects_missing_reference_and_denoise() {
        let mut p = t3_ref_params("hero master still");
        p.remove("reference_image");
        let err = TemplateKind::T3MasterStillRef.render(&p).unwrap_err();
        assert!(err.contains("reference_image"), "ref variant without reference must fail: {err}");

        let mut p = t3_ref_params("hero master still");
        p.remove("denoise");
        let err = TemplateKind::T3MasterStillRef.render(&p).unwrap_err();
        assert!(err.contains("denoise"), "ref variant needs denoise: {err}");
    }

    #[test]
    fn t3_ref_rejects_dimensions_it_cannot_use() {
        // The frontend always sends width/height; the img2img variant gets
        // its size from the reference, so the routing layer must strip them
        // before the strict engine sees dead parameters.
        let mut p = t3_ref_params("hero master still");
        p.insert("width".into(), json!(832u32));
        p.insert("height".into(), json!(1216u32));
        let err = TemplateKind::T3MasterStillRef.render(&p).unwrap_err();
        assert!(
            err.contains("width") || err.contains("height"),
            "dead dimensions must be rejected: {err}"
        );
    }

    #[test]
    fn t3_ref_variant_rejects_lora_params() {
        let mut p = t3_ref_params("hero master still");
        p.insert("lora_name".into(), json!("pixel-art-xl.safetensors"));
        let err = TemplateKind::T3MasterStillRef.render(&p).unwrap_err();
        assert!(err.contains("lora_name"), "ref variant is LoRA-less: {err}");
    }

    #[test]
    fn t3_rejects_lora_params_it_does_not_reference() {
        // The strict engine must keep poison defaults out of LoRA-less
        // templates — this is why lib.rs injects defaults per required_params.
        let mut p = full_params("hero", 832, 1216);
        p.insert("lora_name".into(), json!("pixel-art-xl.safetensors"));
        let err = TemplateKind::T3MasterStill.render(&p).unwrap_err();
        assert!(err.contains("lora_name"), "unused param must be named: {err}");
    }

    #[test]
    fn missing_param_rejected_before_submission() {
        let mut p = t1_params("icon", 1024, 1024);
        p.remove("seed");
        let err = TemplateKind::T1Icon.render(&p).unwrap_err();
        assert!(err.contains("seed"), "error must name the missing param: {err}");
    }

    #[test]
    fn null_param_rejected() {
        let mut p = t1_params("icon", 1024, 1024);
        p.insert("seed".into(), Value::Null);
        let err = TemplateKind::T1Icon.render(&p).unwrap_err();
        assert!(err.contains("seed"), "null counts as missing: {err}");
    }

    #[test]
    fn unknown_param_rejected() {
        let mut p = t1_params("icon", 1024, 1024);
        p.insert("seedd".into(), json!(1)); // typo — template never references it
        let err = TemplateKind::T1Icon.render(&p).unwrap_err();
        assert!(err.contains("seedd"), "typo param must be named: {err}");
    }

    #[test]
    fn whole_placeholder_takes_typed_value() {
        let mut params = Map::new();
        params.insert("n".into(), json!(7));
        params.insert("s".into(), json!("hello"));
        let tpl = r#"{"a": "{{n}}", "b": "{{s}}"}"#;
        let out = render("test", tpl, &params).unwrap();
        assert_eq!(out["a"], json!(7));
        assert_eq!(out["b"], json!("hello"));
    }

    #[test]
    fn embedded_placeholder_interpolates_as_text() {
        let mut params = Map::new();
        params.insert("n".into(), json!(7));
        params.insert("s".into(), json!("mid"));
        let tpl = r#"{"a": "x{{s}}y-{{n}}"}"#;
        let out = render("test", tpl, &params).unwrap();
        assert_eq!(out["a"], json!("xmidy-7"));
    }

    #[test]
    fn malformed_placeholder_rejected() {
        let params = Map::new();
        assert!(render("test", r#"{"a": "x{{unclosed"}"#, &params).is_err());
        assert!(render("test", r#"{"a": "{{}}" }"#, &params).is_err());
    }

    #[test]
    fn required_params_lists_all_template_holes() {
        let t1 = required_params(T1_JSON).unwrap();
        assert_eq!(
            t1,
            vec![
                "ckpt_name",
                "height",
                "lora_name",
                "lora_strength_clip",
                "lora_strength_model",
                "negative",
                "prompt",
                "seed",
                "width"
            ],
            "T1 must expose the LoRA chain in introspection"
        );
        let t3 = required_params(T3_JSON).unwrap();
        assert_eq!(
            t3,
            vec!["ckpt_name", "height", "negative", "prompt", "seed", "width"],
            "T3 stays LoRA-less"
        );
        let t3_ref = required_params(T3_REF_JSON).unwrap();
        assert_eq!(
            t3_ref,
            vec!["ckpt_name", "denoise", "negative", "prompt", "reference_image", "seed"],
            "T3 ref swaps LoRA+dims for reference+denoise (img2img size = reference size)"
        );
        assert!(t1.iter().any(|p| !t3.contains(p)), "surfaces diverged as designed");
        let t4_sdxl = required_params(T4_SDXL_JSON).unwrap();
        assert_eq!(
            t4_sdxl,
            vec![
                "ckpt_name",
                "negative",
                "prompt",
                "reference_image",
                "seed",
                "sprite_forbid"
            ],
            "T4 SDXL exposes the img2img reference surface + sprite forbid clause (no LoRA — checkpoint carries style)"
        );
    }

    /// T4 SDXL 방향 템플릿 — img2img 체인이 1024² 정사각 latent로 렌더된다.
    /// 참조(ImageScale로 강제 정사각) → VAEEncode → KSampler denoise 0.85.
    #[test]
    fn t4_sdxl_renders_square_img2img_chain() {
        let mut m = Map::new();
        m.insert("prompt".into(), json!("a knight, standing still, front view"));
        m.insert("negative".into(), json!("blurry, low quality"));
        m.insert("seed".into(), json!(7u64));
        m.insert("ckpt_name".into(), json!("hassakuXLIllustrious_v30.safetensors"));
        m.insert("reference_image".into(), json!("assetsmith-ref-master.png"));
        m.insert("sprite_forbid".into(), json!("Do not draw miniature copies"));
        let wf = TemplateKind::T4DirectionSdxl.render(&m).expect("t4 sdxl must render");
        assert_eq!(wf["4"]["class_type"], json!("CheckpointLoaderSimple"));
        assert_eq!(wf["11"]["inputs"]["image"], json!("assetsmith-ref-master.png"));
        assert_eq!(wf["80"]["class_type"], json!("ImageScale"));
        assert_eq!(wf["80"]["inputs"]["width"], json!(1024u32), "참조는 1024²로 강제 — 시트 정사각 계약");
        assert_eq!(wf["80"]["inputs"]["height"], json!(1024u32));
        assert_eq!(wf["78"]["inputs"]["pixels"], json!(["80", 0]), "KSampler eats the scaled reference latent");
        assert_eq!(wf["3"]["inputs"]["latent_image"], json!(["78", 0]));
        assert_eq!(wf["3"]["inputs"]["denoise"], json!(0.85), "참조가 살아남는 denoise — 1.0은 참조를 삼킨다");
        assert_eq!(wf["3"]["inputs"]["sampler_name"], json!("dpmpp_2m"));
        assert_eq!(wf["3"]["inputs"]["scheduler"], json!("karras"));
        assert_eq!(wf["3"]["inputs"]["cfg"], json!(6.0), "rigpose 실증 문서 §2 샘플러 값");
        let positive = wf["6"]["inputs"]["text"].as_str().unwrap();
        assert!(
            positive.contains("pure green background"),
            "매트 계약 — 초록 스크린 접미사가 템플릿에 남는다"
        );
        assert!(
            positive.contains("Do not draw miniature copies"),
            "유령 스프라이트 금지 조항(결함 1)이 긍성 프롬프트에 들어간다"
        );
        let negative = wf["7"]["inputs"]["text"].as_str().unwrap();
        assert!(
            negative.contains("sprite icon") && negative.contains("inset thumbnail"),
            "음수 접미사에도 스프라이트·썸네일 금지 태그가 있다 (결함 1 두 번째 프롬프트층)"
        );
        assert_eq!(wf["9"]["inputs"]["filename_prefix"], json!("assetsmith/t4-direction"));
        assert!(!wf.to_string().contains("{{"), "no placeholder may remain");
    }

    #[test]
    fn from_id_rejects_unknown() {
        assert!(TemplateKind::from_id("t1_icon").is_some());
        assert!(TemplateKind::from_id("t3_master_still_ref").is_some());
        assert!(TemplateKind::from_id("nope").is_none());
    }

    #[test]
    fn user_facing_hides_internal_variant() {
        let ids: Vec<&str> = TemplateKind::user_facing().iter().map(|k| k.id()).collect();
        assert_eq!(ids, vec!["t1_icon", "t3_master_still", "t4_direction", "t6_tile"]);
        assert!(
            !ids.contains(&"t3_master_still_ref"),
            "variant must be auto-routed, not user-pickable"
        );
    }

    // AC#2 live acceptance — ignored by default; requires ComfyUI serving on
    // 127.0.0.1:8188. Run: cargo test -- --ignored --nocapture
    #[tokio::test]
    #[ignore = "requires a running ComfyUI on 127.0.0.1:8188"]
    async fn live_prompt_accepts_t1_and_t3_without_node_errors() {
        let client = reqwest::Client::new();

        // Reference for the img2img variant: upload one of ComfyUI's own
        // outputs under a FIXED name so repeated runs overwrite instead of
        // accumulating garbage in the input dir.
        let ref_path =
            r"D:\Project\ComfyUI\ComfyUI-Easy-Install\ComfyUI\output\assetsmith\t1-icon_00001_.png";
        let ref_bytes = std::fs::read(ref_path).expect("reference png exists on disk");
        let upload = reqwest::multipart::Form::new()
            .text("overwrite", "true")
            .text("type", "input")
            .part(
                "image",
                reqwest::multipart::Part::bytes(ref_bytes)
                    .file_name("assetsmith-ref-live.png".to_string()),
            );
        let up: Value = client
            .post("http://127.0.0.1:8188/upload/image")
            .multipart(upload)
            .send()
            .await
            .expect("upload endpoint reachable")
            .json()
            .await
            .expect("upload returns json");
        assert_eq!(up["type"], json!("input"), "upload must land in input");
        let ref_name = crate::comfy::loadimage_name(
            up["name"].as_str().expect("upload name"),
            up["subfolder"].as_str().unwrap_or(""),
        );
        println!("[upload] reference registered as {ref_name:?}");

        for (kind, w, h) in [
            (TemplateKind::T1Icon, 1024u32, 1024u32),
            (TemplateKind::T3MasterStill, 832, 1216),
            (TemplateKind::T3MasterStillRef, 0, 0), // img2img: size = reference
        ] {
            let prompt = format!("{} smoke test asset", kind.id());
            let params = match kind {
                TemplateKind::T1Icon => t1_params(&prompt, w, h),
                TemplateKind::T3MasterStill => full_params(&prompt, w, h),
                TemplateKind::T3MasterStillRef => {
                    let mut p = t3_ref_params(&prompt);
                    p.insert("reference_image".into(), json!(ref_name));
                    p
                }
                TemplateKind::T4Direction => {
                    let mut p = t3_ref_params(&prompt);
                    p.insert("reference_image".into(), json!(ref_name));
                    p.insert("ckpt_name".into(), json!("flux-2-klein-base-4b.safetensors"));
                    p.insert("lora_name".into(), json!("pixel_4walk_small_flux2_klein_base_4b_v1.safetensors"));
                    p.insert("lora_strength".into(), json!(1.0));
                    p.insert("clip_name".into(), json!("qwen_3_4b.safetensors"));
                    p.insert("vae_name".into(), json!("flux2-vae.safetensors"));
                    p
                }
                TemplateKind::T6Tile => {
                    let mut p = t1_params(&prompt, 1024, 1024);
                    p.insert("negative".into(), json!("borders, frame, centered subject"));
                    p
                }
                TemplateKind::T4Direction1024 => {
                    let mut p = t3_ref_params(&prompt);
                    p.insert("reference_image".into(), json!(ref_name));
                    p.insert("ckpt_name".into(), json!("flux-2-klein-base-4b.safetensors"));
                    p.insert("lora_name".into(), json!("pixel_4walk_small_flux2_klein_base_4b_v1.safetensors"));
                    p.insert("lora_strength".into(), json!(1.0));
                    p.insert("clip_name".into(), json!("qwen_3_4b.safetensors"));
                    p.insert("vae_name".into(), json!("flux2-vae.safetensors"));
                    p
                }
                TemplateKind::T4DirectionSdxl => {
                    let mut p = t3_ref_params(&prompt);
                    p.insert("reference_image".into(), json!(ref_name));
                    p.insert("ckpt_name".into(), json!("hassakuXLIllustrious_v30.safetensors"));
                    p.insert("sprite_forbid".into(), json!(crate::t4::SPRITE_FORBID_CLAUSE));
                    p
                }
            };
            let wf = kind.render(&params).expect("render must succeed");
            let resp = client
                .post("http://127.0.0.1:8188/prompt")
                .json(&serde_json::json!({
                    "prompt": wf,
                    "client_id": format!("assetsmith-ac2-{}", kind.id())
                }))
                .send()
                .await
                .expect("POST /prompt reachable");
            let status = resp.status();
            let body: Value = resp.json().await.expect("/prompt returns JSON");
            assert!(
                status.is_success(),
                "{kind:?}: POST /prompt failed: HTTP {status} body {body}"
            );
            assert_eq!(
                body["node_errors"],
                json!({}),
                "{kind:?}: node_errors must be empty, got {}",
                body["node_errors"]
            );
            assert!(
                body["prompt_id"].is_string(),
                "{kind:?}: prompt_id missing in {body}"
            );
            println!("{} accepted, prompt_id={}", kind.id(), body["prompt_id"]);
        }
    }
}
