// ComfyUI WebSocket progress streaming (M1).
//
// ComfyUI pushes JSON events over ws://127.0.0.1:{port}/ws?clientId=<id>.
// Events are filtered by client_id, which MUST equal the `client_id` sent
// with POST /prompt — generate() allocates a fresh uuid per generation for
// exactly that purpose.
//
// The stream is UI sugar only: completion/failure is still judged by
// /history polling (source of truth), and a broken socket never fails a
// generation — it only degrades the progress display.

use serde::Serialize;
use serde_json::Value;
use tauri::{AppHandle, Emitter};

pub const EVENT_NAME: &str = "comfy-progress";

#[derive(Debug, Clone, Serialize)]
pub struct ProgressEvent {
    /// execution_start | executing | progress | execution_success | execution_error | ws_closed
    pub kind: String,
    pub node: Option<String>,
    pub value: Option<u64>,
    pub max: Option<u64>,
    pub prompt_id: Option<String>,
    /// execution_error's exception_message, or socket diagnostics for ws_closed.
    pub message: Option<String>,
}

/// Subscribe to ComfyUI's WS stream and forward this session's events to the
/// frontend until the job succeeds/fails or the socket drops. Spawned per
/// generation; the caller aborts it once /history has decided the outcome.
pub async fn stream_until_done<R: tauri::Runtime>(app: AppHandle<R>, port: u16, client_id: String) {
    use futures_util::StreamExt;
    use tokio_tungstenite::tungstenite::Message;

    let url = format!("ws://127.0.0.1:{port}/ws?clientId={client_id}");
    let mut ws = None;
    for _ in 0..5 {
        match tokio_tungstenite::connect_async(&url).await {
            Ok((stream, _resp)) => {
                ws = Some(stream);
                break;
            }
            Err(_) => tokio::time::sleep(std::time::Duration::from_millis(300)).await,
        }
    }
    let Some(mut ws) = ws else {
        emit(
            &app,
            ProgressEvent {
                kind: "ws_closed".into(),
                node: None,
                value: None,
                max: None,
                prompt_id: None,
                message: Some(format!("cannot connect: {url}")),
            },
        );
        return;
    };

    while let Some(msg) = ws.next().await {
        match msg {
            Ok(Message::Text(text)) => {
                let Some(ev) = parse_ws_event(text.as_str(), &client_id) else {
                    continue;
                };
                let done = matches!(ev.kind.as_str(), "execution_success" | "execution_error");
                emit(&app, ev);
                if done {
                    return;
                }
            }
            Ok(Message::Close(_)) | Err(_) => break,
            _ => {} // binary preview frames / ping-pong
        }
    }
    emit(
        &app,
        ProgressEvent {
            kind: "ws_closed".into(),
            node: None,
            value: None,
            max: None,
            prompt_id: None,
            message: Some("socket closed before completion".into()),
        },
    );
}

fn emit<R: tauri::Runtime>(app: &AppHandle<R>, ev: ProgressEvent) {
    let _ = app.emit(EVENT_NAME, ev);
}

/// Pure parser: raw WS text + owning client_id -> filtered progress event.
/// None = not for this session or not interesting (global `status`
/// broadcasts, `execution_cached`, garbage, binary).
///
/// Routing reality: ComfyUI sends per-session events to the socket
/// registered under the matching `clientId` (sid) — the payload data does
/// NOT carry client_id. Some forks broadcast instead; when client_id is
/// present in data we require it to match, otherwise we trust the socket
/// routing that the ws?clientId= subscription established.
pub(crate) fn parse_ws_event(raw: &str, client_id: &str) -> Option<ProgressEvent> {
    let v: Value = serde_json::from_str(raw).ok()?;
    let kind = v.get("type")?.as_str()?;
    let data = v.get("data")?;
    match kind {
        "progress" | "executing" | "execution_start" | "execution_success" | "execution_error" => {}
        _ => return None,
    }
    if let Some(cid) = data.get("client_id").and_then(|x| x.as_str()) {
        if cid != client_id {
            return None;
        }
    }
    let node = data
        .get("node")
        .and_then(|x| x.as_str())
        .map(|s| s.to_string());
    let value = data.get("value").and_then(|x| x.as_u64());
    let max = data.get("max").and_then(|x| x.as_u64());
    let prompt_id = data
        .get("prompt_id")
        .and_then(|x| x.as_str())
        .map(|s| s.to_string());
    let message = data
        .get("exception_message")
        .and_then(|x| x.as_str())
        .map(|s| s.to_string());
    Some(ProgressEvent {
        kind: kind.to_string(),
        node,
        value,
        max,
        prompt_id,
        message,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const CID: &str = "assetsmith-abc";

    #[test]
    fn progress_parsed_with_numeric_fields() {
        let raw = format!(
            r#"{{"type":"progress","data":{{"value":3,"max":20,"prompt_id":"p1","node":"3","client_id":"{CID}"}}}}"#
        );
        let ev = parse_ws_event(&raw, CID).expect("own progress must parse");
        assert_eq!(ev.kind, "progress");
        assert_eq!(ev.value, Some(3));
        assert_eq!(ev.max, Some(20));
        assert_eq!(ev.node, Some("3".into()));
        assert_eq!(ev.prompt_id, Some("p1".into()));
    }

    #[test]
    fn foreign_client_id_filtered_out() {
        let raw = format!(r#"{{"type":"progress","data":{{"value":1,"max":20,"client_id":"someone-else"}}}}"#);
        assert!(parse_ws_event(&raw, CID).is_none(), "other sessions' events must not surface");
    }

    #[test]
    fn sid_routed_events_without_client_id_accepted() {
        // Upstream ComfyUI routes per-session events by socket sid — the
        // data payload has no client_id field. These must parse.
        let raw = r#"{"type":"progress","data":{"value":3,"max":20,"prompt_id":"p1","node":"3"}}"#;
        let ev = parse_ws_event(raw, CID).expect("sid-routed progress must parse");
        assert_eq!(ev.value, Some(3));
        assert_eq!(ev.max, Some(20));
        let start = r#"{"type":"execution_start","data":{"prompt_id":"p1"}}"#;
        let ev = parse_ws_event(start, CID).expect("sid-routed execution_start must parse");
        assert_eq!(ev.prompt_id, Some("p1".into()));
    }

    #[test]
    fn status_broadcasts_and_cached_skipped() {
        let status = r#"{"type":"status","data":{"status":{"exec_info":{"queue_remaining":1}},"sid":null}}"#;
        let cached = format!(r#"{{"type":"execution_cached","data":{{"nodes":["4"],"prompt_id":"p1","client_id":"{CID}"}}}}"#);
        assert!(parse_ws_event(status, CID).is_none());
        assert!(parse_ws_event(&cached, CID).is_none());
    }

    #[test]
    fn executing_null_node_means_finished_scheduling() {
        let raw = format!(r#"{{"type":"executing","data":{{"node":null,"display_node":null,"prompt_id":"p1","client_id":"{CID}"}}}}"#);
        let ev = parse_ws_event(&raw, CID).expect("executing(null) must parse");
        assert_eq!(ev.kind, "executing");
        assert_eq!(ev.node, None);
    }

    #[test]
    fn execution_error_carries_exception_message() {
        let raw = format!(
            r#"{{"type":"execution_error","data":{{"prompt_id":"p1","client_id":"{CID}","node_id":"3","node_type":"KSampler","exception_message":"boom"}}}}"#
        );
        let ev = parse_ws_event(&raw, CID).expect("error event must parse");
        assert_eq!(ev.kind, "execution_error");
        assert_eq!(ev.message, Some("boom".into()));
    }

    #[test]
    fn garbage_is_none() {
        assert!(parse_ws_event("not json", CID).is_none());
        assert!(parse_ws_event(r#"{"type":"progress"}"#, CID).is_none(), "missing data must not panic");
    }

    // Live acceptance (card AC#1/#2) — requires ComfyUI on 127.0.0.1:8188.
    // Run: cargo test -- --ignored --nocapture
    #[tokio::test]
    #[ignore = "requires a running ComfyUI on 127.0.0.1:8188"]
    async fn live_ws_stream_tracks_generation_and_matches_history() {
        use futures_util::StreamExt;
        use tokio_tungstenite::tungstenite::Message;

        // Render T1 with a complete parameter set (same surface as the app).
        // Fresh seed per run: an identical prompt+seed is fully node-cached
        // by ComfyUI on re-run — it completes instantly with zero progress
        // events, which would defeat this test's purpose.
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos() as u64
            % 4_294_967_295;
        let mut m = serde_json::Map::new();
        m.insert("prompt".into(), serde_json::json!("ws progress smoke test icon"));
        m.insert("negative".into(), serde_json::json!("blurry"));
        m.insert("seed".into(), serde_json::json!(seed));
        m.insert("width".into(), serde_json::json!(1024u32));
        m.insert("height".into(), serde_json::json!(1024u32));
        m.insert("ckpt_name".into(), serde_json::json!("sd_xl_base_1.0.safetensors"));
        m.insert("lora_name".into(), serde_json::json!("pixel-art-xl.safetensors"));
        m.insert("lora_strength_model".into(), serde_json::json!(0.8));
        m.insert("lora_strength_clip".into(), serde_json::json!(1.0));
        let wf = crate::template::TemplateKind::T1Icon
            .render(&m)
            .expect("render must succeed");

        // The client_id pairing is the whole point: WS subscribe first, then
        // POST with the same id (same pairing generate() uses).
        let client_id = format!("assetsmith-{}", uuid::Uuid::new_v4());
        let (mut ws, _) = tokio_tungstenite::connect_async(&format!(
            "ws://127.0.0.1:8188/ws?clientId={client_id}"
        ))
        .await
        .expect("ws connect");

        let client = reqwest::Client::new();
        let resp = client
            .post("http://127.0.0.1:8188/prompt")
            .json(&serde_json::json!({"prompt": wf, "client_id": client_id}))
            .send()
            .await
            .expect("POST /prompt");
        let body: Value = resp.json().await.expect("/prompt json");
        assert_eq!(body["node_errors"], serde_json::json!({}));
        let prompt_id = body["prompt_id"].as_str().expect("prompt_id").to_string();

        let mut progress_events = 0usize;
        let mut last_kind = String::new();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(240);
        loop {
            assert!(
                std::time::Instant::now() < deadline,
                "timed out without a terminal event (got {last_kind})"
            );
            let next = tokio::time::timeout(std::time::Duration::from_secs(30), ws.next()).await;
            let Ok(Some(Ok(Message::Text(text)))) = next else {
                continue; // idle timeout / binary preview / ping
            };
            if std::env::var("WS_RAW_LOG").is_ok() {
                println!("[raw] {}", &text.as_str()[..text.as_str().len().min(160)]);
            }
            let Some(ev) = parse_ws_event(text.as_str(), &client_id) else {
                continue;
            };
            println!(
                "[ws] kind={} node={:?} value={:?}/max={:?} pid={}",
                ev.kind, ev.node, ev.value, ev.max, prompt_id
            );
            if ev.kind == "progress" {
                progress_events += 1;
                assert!(ev.max.unwrap_or(0) > 0, "progress events must carry max");
            }
            last_kind = ev.kind;
            if matches!(last_kind.as_str(), "execution_success" | "execution_error") {
                break;
            }
        }
        assert!(progress_events > 0, "must observe at least one progress event");

        // AC#2: the terminal WS event must agree with /history's verdict.
        let hist: Value = client
            .get(format!("http://127.0.0.1:8188/history/{prompt_id}"))
            .send()
            .await
            .expect("history reachable")
            .json()
            .await
            .expect("history json");
        let entry = hist.get(&prompt_id).expect("history entry for our prompt");
        let status_str = entry["status"]["status_str"].as_str().expect("status_str");
        match last_kind.as_str() {
            "execution_success" => assert_eq!(status_str, "success"),
            "execution_error" => assert_eq!(status_str, "error"),
            other => panic!("unexpected terminal kind: {other}"),
        }
        println!("[ws] terminal event {last_kind} matches history status_str={status_str}");
    }
}
