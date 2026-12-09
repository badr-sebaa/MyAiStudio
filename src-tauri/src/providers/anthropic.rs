//! Anthropic (Claude) — Messages API.

use super::{LlmRequest, ModelInfo, Part};
use crate::bail;
use crate::error::AppResult;
use crate::state::Core;
use crate::util::check_response;
use serde_json::{json, Value};
use std::time::Duration;

const API: &str = "https://api.anthropic.com/v1";
const VERSION: &str = "2023-06-01";

pub async fn generate(core: &Core, model: &str, req: &LlmRequest) -> AppResult<String> {
    crate::free::guard(core, "Claude (API Anthropic)")?;
    let key = core.require_secret("anthropic", "Anthropic (Claude)")?;
    let mut content: Vec<Value> = Vec::new();
    for p in &req.parts {
        match p {
            Part::Text(t) => content.push(json!({ "type": "text", "text": t })),
            Part::Media { mime, data_b64 } if mime.starts_with("image/") => content.push(json!({
                "type": "image",
                "source": { "type": "base64", "media_type": mime, "data": data_b64 }
            })),
            // Les vidéos sont converties en images + transcription en amont.
            Part::Media { .. } | Part::Video { .. } | Part::YouTube(_) => {}
        }
    }
    if content.is_empty() {
        content.push(json!({ "type": "text", "text": "Commence." }));
    }
    let body = json!({
        "model": model,
        "max_tokens": req.max_tokens.max(1024),
        "system": req.system,
        "messages": [{ "role": "user", "content": content }]
    });
    let resp = core
        .http
        .post(format!("{API}/messages"))
        .header("x-api-key", key)
        .header("anthropic-version", VERSION)
        .json(&body)
        .timeout(Duration::from_secs(600))
        .send()
        .await?;
    let v: Value = check_response(resp, "Claude").await?.json().await?;
    let text: String = v["content"]
        .as_array()
        .map(|blocks| {
            blocks
                .iter()
                .filter(|b| b["type"] == "text")
                .filter_map(|b| b["text"].as_str())
                .collect::<Vec<_>>()
                .join("")
        })
        .unwrap_or_default();
    if text.trim().is_empty() {
        bail!("Réponse vide de Claude (stop_reason : {})", v["stop_reason"]);
    }
    if v["stop_reason"] == "max_tokens" {
        log::warn!("Claude : réponse tronquée (max_tokens atteint)");
    }
    Ok(text)
}

pub async fn list_models(core: &Core) -> AppResult<Vec<ModelInfo>> {
    let key = core.require_secret("anthropic", "Anthropic (Claude)")?;
    let resp = core
        .http
        .get(format!("{API}/models?limit=100"))
        .header("x-api-key", key)
        .header("anthropic-version", VERSION)
        .timeout(Duration::from_secs(30))
        .send()
        .await?;
    let v: Value = check_response(resp, "Claude").await?.json().await?;
    Ok(v["data"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|m| {
                    let id = m["id"].as_str()?.to_string();
                    let name = m["display_name"].as_str().unwrap_or(&id).to_string();
                    Some(ModelInfo { id, name })
                })
                .collect()
        })
        .unwrap_or_default())
}
