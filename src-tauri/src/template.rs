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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TemplateKind {
    /// T1 — 아이콘 단건 (SDXL, 정사각 1장)
    T1Icon,
    /// T3 — 캐릭터 마스터 스틸 (SDXL, 세로 1장, 승인 단계용 원본)
    T3MasterStill,
}

impl TemplateKind {
    pub const ALL: [TemplateKind; 2] = [TemplateKind::T1Icon, TemplateKind::T3MasterStill];

    pub fn id(self) -> &'static str {
        match self {
            TemplateKind::T1Icon => "t1_icon",
            TemplateKind::T3MasterStill => "t3_master_still",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            TemplateKind::T1Icon => "T1 · 아이콘 (단건)",
            TemplateKind::T3MasterStill => "T3 · 캐릭터 마스터 스틸",
        }
    }

    pub fn json(self) -> &'static str {
        match self {
            TemplateKind::T1Icon => T1_JSON,
            TemplateKind::T3MasterStill => T3_JSON,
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
    TemplateKind::ALL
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
        assert!(t1.iter().any(|p| !t3.contains(p)), "surfaces diverged as designed");
    }

    #[test]
    fn from_id_rejects_unknown() {
        assert!(TemplateKind::from_id("t1_icon").is_some());
        assert!(TemplateKind::from_id("nope").is_none());
    }

    // AC#2 live acceptance — ignored by default; requires ComfyUI serving on
    // 127.0.0.1:8188. Run: cargo test -- --ignored --nocapture
    #[tokio::test]
    #[ignore = "requires a running ComfyUI on 127.0.0.1:8188"]
    async fn live_prompt_accepts_t1_and_t3_without_node_errors() {
        let client = reqwest::Client::new();
        for (kind, w, h) in [
            (TemplateKind::T1Icon, 1024u32, 1024u32),
            (TemplateKind::T3MasterStill, 832, 1216),
        ] {
            let prompt = format!("{} smoke test asset", kind.id());
            let params = match kind {
                TemplateKind::T1Icon => t1_params(&prompt, w, h),
                TemplateKind::T3MasterStill => full_params(&prompt, w, h),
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
