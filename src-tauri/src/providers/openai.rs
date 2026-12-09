//! OpenAI — Responses API (texte), Images API, synthèse vocale, transcription Whisper.
//! Note : l'API vidéo Sora a été fermée par OpenAI le 24/09/2026, elle n'est donc pas proposée.

use super::{LlmRequest, ModelInfo, Part, Transcript, Word};
use crate::bail;
use crate::error::AppResult;
use crate::state::Core;
use crate::util::check_response;
use base64::Engine;
use serde_json::{json, Value};
use std::path::Path;
use std::time::Duration;

const API: &str = "https://api.openai.com/v1";

pub async fn generate(core: &Core, model: &str, req: &LlmRequest) -> AppResult<String> {
    crate::free::guard(core, "GPT (API OpenAI)")?;
    let key = core.require_secret("openai", "OpenAI")?;
    let mut content: Vec<Value> = Vec::new();
    for p in &req.parts {
        match p {
            Part::Text(t) => content.push(json!({ "type": "input_text", "text": t })),
            Part::Media { mime, data_b64 } if mime.starts_with("image/") => content.push(json!({
                "type": "input_image",
                "image_url": format!("data:{mime};base64,{data_b64}")
            })),
            Part::Media { .. } | Part::Video { .. } | Part::YouTube(_) => {}
        }
    }
    if content.is_empty() {
        content.push(json!({ "type": "input_text", "text": "Commence." }));
    }
    let mut body = json!({
        "model": model,
        "instructions": req.system,
        "input": [{ "role": "user", "content": content }],
        "max_output_tokens": req.max_tokens.max(8000),
    });
    if req.json {
        body["text"] = json!({ "format": { "type": "json_object" } });
    }
    let resp = core
        .http
        .post(format!("{API}/responses"))
        .bearer_auth(key)
        .json(&body)
        .timeout(Duration::from_secs(600))
        .send()
        .await?;
    let v: Value = check_response(resp, "OpenAI").await?.json().await?;
    let mut text = String::new();
    if let Some(items) = v["output"].as_array() {
        for item in items {
            if item["type"] == "message" {
                if let Some(parts) = item["content"].as_array() {
                    for c in parts {
                        if c["type"] == "output_text" {
                            text.push_str(c["text"].as_str().unwrap_or(""));
                        }
                    }
                }
            }
        }
    }
    if text.is_empty() {
        if let Some(t) = v["output_text"].as_str() {
            text = t.to_string();
        }
    }
    if text.trim().is_empty() {
        let reason = v["incomplete_details"]["reason"].as_str().unwrap_or("inconnue");
        bail!("Réponse vide d'OpenAI (statut : {}, raison : {reason})", v["status"]);
    }
    Ok(text)
}

pub async fn list_models(core: &Core, purpose: &str) -> AppResult<Vec<ModelInfo>> {
    let key = core.require_secret("openai", "OpenAI")?;
    let resp = core
        .http
        .get(format!("{API}/models"))
        .bearer_auth(key)
        .timeout(Duration::from_secs(30))
        .send()
        .await?;
    let v: Value = check_response(resp, "OpenAI").await?.json().await?;
    let mut ids: Vec<String> = v["data"]
        .as_array()
        .map(|arr| arr.iter().filter_map(|m| m["id"].as_str().map(String::from)).collect())
        .unwrap_or_default();
    ids.retain(|id| {
        let l = id.to_lowercase();
        match purpose {
            "image" => l.contains("image") || l.starts_with("dall-e"),
            "transcription" => l.contains("whisper") || l.contains("transcribe"),
            _ => {
                (l.starts_with("gpt-") || l.starts_with("o1") || l.starts_with("o3") || l.starts_with("o4") || l.starts_with("chatgpt"))
                    && !["audio", "realtime", "transcribe", "tts", "image", "search", "embedding", "instruct", "moderation"]
                        .iter()
                        .any(|bad| l.contains(bad))
            }
        }
    });
    ids.sort_by(|a, b| b.cmp(a));
    Ok(ids.into_iter().map(|id| ModelInfo { name: id.clone(), id }).collect())
}

/// Génère une image (PNG/JPEG) et retourne ses octets.
pub async fn generate_image(core: &Core, model: &str, prompt: &str, format: &str, quality: &str) -> AppResult<Vec<u8>> {
    crate::free::guard(core, "OpenAI Images")?;
    let key = core.require_secret("openai", "OpenAI")?;
    let is_dalle = model.starts_with("dall-e");
    let size = match (format, is_dalle) {
        ("16:9", false) => "1536x1024",
        ("1:1", _) => "1024x1024",
        (_, false) => "1024x1536",
        ("16:9", true) => "1792x1024",
        (_, true) => "1024x1792",
    };
    let mut body = json!({ "model": model, "prompt": prompt, "size": size, "n": 1 });
    if is_dalle {
        body["response_format"] = json!("b64_json");
    } else if !quality.is_empty() {
        body["quality"] = json!(quality);
    }
    let resp = core
        .http
        .post(format!("{API}/images/generations"))
        .bearer_auth(key)
        .json(&body)
        .timeout(Duration::from_secs(300))
        .send()
        .await?;
    let v: Value = check_response(resp, "OpenAI Images").await?.json().await?;
    let item = &v["data"][0];
    if let Some(b64) = item["b64_json"].as_str() {
        return Ok(base64::engine::general_purpose::STANDARD.decode(b64).map_err(|e| e.to_string())?);
    }
    if let Some(url) = item["url"].as_str() {
        let bytes = core.http.get(url).send().await?.bytes().await?;
        return Ok(bytes.to_vec());
    }
    bail!("OpenAI Images : aucune image renvoyée")
}

/// Voix proposées par l'API de synthèse vocale (les modèles « tts-1 » n'ont que les 9 premières).
pub const TTS_VOICES: &[&str] =
    &["alloy", "ash", "coral", "echo", "fable", "nova", "onyx", "sage", "shimmer", "ballad", "verse", "marin", "cedar"];

pub const TTS_MODELS: &[(&str, &str)] = &[
    ("gpt-4o-mini-tts", "GPT-4o mini TTS (expressif)"),
    ("tts-1-hd", "TTS-1 HD"),
    ("tts-1", "TTS-1 (rapide)"),
];

/// Synthèse vocale (MP3). `speed` n'est accepté que par les modèles « tts-1 ».
pub async fn speech(core: &Core, model: &str, voice: &str, text: &str, speed: f32) -> AppResult<Vec<u8>> {
    crate::free::guard(core, "OpenAI TTS (voix)")?;
    let key = core.require_secret("openai", "OpenAI")?;
    let model = if model.trim().is_empty() { "gpt-4o-mini-tts" } else { model.trim() };
    let voice = if voice.trim().is_empty() { "alloy" } else { voice.trim() };
    let mut body = json!({ "model": model, "voice": voice, "input": text, "response_format": "mp3" });
    if model.starts_with("tts-1") {
        body["speed"] = json!(speed.clamp(0.25, 4.0));
    } else {
        body["instructions"] = json!("Voix off naturelle et énergique pour une vidéo courte sur les réseaux sociaux.");
    }
    let resp = core
        .http
        .post(format!("{API}/audio/speech"))
        .bearer_auth(key)
        .json(&body)
        .timeout(Duration::from_secs(180))
        .send()
        .await?;
    let bytes = check_response(resp, "OpenAI (voix)").await?.bytes().await?;
    if bytes.is_empty() {
        bail!("OpenAI a renvoyé un audio vide");
    }
    Ok(bytes.to_vec())
}

/// Transcription Whisper avec horodatage par mot.
pub async fn transcribe(core: &Core, path: &Path, language_hint: Option<&str>) -> AppResult<Transcript> {
    crate::free::guard(core, "OpenAI Whisper")?;
    let key = core.require_secret("openai", "OpenAI")?;
    let bytes = tokio::fs::read(path).await?;
    let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "audio.mp3".into());
    let part = reqwest::multipart::Part::bytes(bytes).file_name(name);
    let mut form = reqwest::multipart::Form::new()
        .part("file", part)
        .text("model", "whisper-1")
        .text("response_format", "verbose_json")
        .text("timestamp_granularities[]", "word");
    if let Some(lang) = language_hint {
        form = form.text("language", lang.to_string());
    }
    let resp = core
        .http
        .post(format!("{API}/audio/transcriptions"))
        .bearer_auth(key)
        .multipart(form)
        .timeout(Duration::from_secs(600))
        .send()
        .await?;
    let v: Value = check_response(resp, "OpenAI Whisper").await?.json().await?;
    let words = v["words"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|w| {
                    Some(Word {
                        text: w["word"].as_str()?.trim().to_string(),
                        start: w["start"].as_f64()?,
                        end: w["end"].as_f64()?,
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    Ok(Transcript { text: v["text"].as_str().unwrap_or("").to_string(), words })
}
