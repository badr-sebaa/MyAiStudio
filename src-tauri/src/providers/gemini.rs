//! Google Gemini API — texte (compréhension vidéo native), images (Gemini Image / Imagen)
//! et vidéo (Veo 3.x, opérations longues).

use super::{LlmRequest, ModelInfo, Part};
use crate::bail;
use crate::error::{AppError, AppResult};
use crate::state::Core;
use crate::util::check_response;
use base64::Engine;
use serde_json::{json, Value};
use std::path::Path;
use std::time::Duration;
use tokio_util::sync::CancellationToken;

const BASE: &str = "https://generativelanguage.googleapis.com/v1beta";
const UPLOAD: &str = "https://generativelanguage.googleapis.com/upload/v1beta/files";

fn model_path(model: &str) -> String {
    model.trim().trim_start_matches("models/").to_string()
}

fn key(core: &Core) -> AppResult<String> {
    core.require_secret("gemini", "Google Gemini")
}

pub async fn generate(core: &Core, model: &str, req: &LlmRequest) -> AppResult<String> {
    let key = key(core)?;
    let mut parts: Vec<Value> = Vec::new();
    for p in &req.parts {
        match p {
            Part::Text(t) => parts.push(json!({ "text": t })),
            Part::Media { mime, data_b64 } => parts.push(json!({ "inlineData": { "mimeType": mime, "data": data_b64 } })),
            Part::Video { path, mime } => {
                let uri = upload_file(core, &key, path, mime).await?;
                parts.push(json!({ "fileData": { "mimeType": mime, "fileUri": uri } }));
            }
            Part::YouTube(url) => parts.push(json!({ "fileData": { "fileUri": url } })),
        }
    }
    if parts.is_empty() {
        parts.push(json!({ "text": "Commence." }));
    }
    let mut gen = json!({ "maxOutputTokens": req.max_tokens.max(4096) });
    if req.json {
        gen["responseMimeType"] = json!("application/json");
    }
    let body = json!({
        "systemInstruction": { "parts": [{ "text": req.system }] },
        "contents": [{ "role": "user", "parts": parts }],
        "generationConfig": gen
    });
    let resp = core
        .http
        .post(format!("{BASE}/models/{}:generateContent", model_path(model)))
        .header("x-goog-api-key", &key)
        .json(&body)
        .timeout(Duration::from_secs(600))
        .send()
        .await?;
    let v: Value = check_response(resp, "Gemini").await?.json().await?;
    let mut text = String::new();
    if let Some(ps) = v["candidates"][0]["content"]["parts"].as_array() {
        for p in ps {
            if p["thought"].as_bool() == Some(true) {
                continue;
            }
            if let Some(t) = p["text"].as_str() {
                text.push_str(t);
            }
        }
    }
    if text.trim().is_empty() {
        let reason = v["promptFeedback"]["blockReason"]
            .as_str()
            .or_else(|| v["candidates"][0]["finishReason"].as_str())
            .unwrap_or("inconnue");
        bail!("Réponse vide de Gemini (raison : {reason})");
    }
    Ok(text)
}

/// Envoie un fichier via la File API (protocole « resumable ») et attend qu'il soit prêt.
pub async fn upload_file(core: &Core, key: &str, path: &Path, mime: &str) -> AppResult<String> {
    let size = tokio::fs::metadata(path).await?.len();
    let display = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "reference".into());
    let start = core
        .http
        .post(UPLOAD)
        .header("x-goog-api-key", key)
        .header("X-Goog-Upload-Protocol", "resumable")
        .header("X-Goog-Upload-Command", "start")
        .header("X-Goog-Upload-Header-Content-Length", size.to_string())
        .header("X-Goog-Upload-Header-Content-Type", mime)
        .json(&json!({ "file": { "display_name": display } }))
        .send()
        .await?;
    let start = check_response(start, "Gemini (envoi de fichier)").await?;
    let upload_url = start
        .headers()
        .get("x-goog-upload-url")
        .and_then(|v| v.to_str().ok())
        .ok_or_else(|| AppError::Msg("Gemini : URL d'envoi manquante".into()))?
        .to_string();
    let file = tokio::fs::File::open(path).await?;
    let body = reqwest::Body::wrap_stream(tokio_util::io::ReaderStream::new(file));
    let resp = core
        .http
        .post(&upload_url)
        .header("Content-Length", size.to_string())
        .header("X-Goog-Upload-Offset", "0")
        .header("X-Goog-Upload-Command", "upload, finalize")
        .body(body)
        .timeout(Duration::from_secs(1800))
        .send()
        .await?;
    let v: Value = check_response(resp, "Gemini (envoi de fichier)").await?.json().await?;
    let name = v["file"]["name"].as_str().unwrap_or("").to_string();
    let uri = v["file"]["uri"].as_str().unwrap_or("").to_string();
    if name.is_empty() || uri.is_empty() {
        bail!("Gemini : réponse d'envoi inattendue");
    }
    // Les vidéos passent par un état PROCESSING avant d'être utilisables.
    for _ in 0..120 {
        let resp = core.http.get(format!("{BASE}/{name}")).header("x-goog-api-key", key).send().await?;
        let f: Value = check_response(resp, "Gemini (fichier)").await?.json().await?;
        match f["state"].as_str().unwrap_or("ACTIVE") {
            "ACTIVE" => return Ok(uri),
            "FAILED" => bail!("Gemini n'a pas pu traiter le fichier {display}"),
            _ => tokio::time::sleep(Duration::from_secs(3)).await,
        }
    }
    bail!("Gemini : délai dépassé pendant le traitement du fichier {display}")
}

pub async fn list_models(core: &Core, purpose: &str) -> AppResult<Vec<ModelInfo>> {
    let key = key(core)?;
    let resp = core
        .http
        .get(format!("{BASE}/models?pageSize=1000"))
        .header("x-goog-api-key", key)
        .timeout(Duration::from_secs(30))
        .send()
        .await?;
    let v: Value = check_response(resp, "Gemini").await?.json().await?;
    let mut out = Vec::new();
    for m in v["models"].as_array().cloned().unwrap_or_default() {
        let id = model_path(m["name"].as_str().unwrap_or(""));
        let methods: Vec<String> = m["supportedGenerationMethods"]
            .as_array()
            .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect())
            .unwrap_or_default();
        let has = |x: &str| methods.iter().any(|mm| mm == x);
        let l = id.to_lowercase();
        let keep = match purpose {
            "image" => (has("generateContent") && l.contains("image")) || (has("predict") && l.contains("imagen")),
            "video" => has("predictLongRunning") && l.contains("veo"),
            _ => {
                has("generateContent")
                    && l.starts_with("gemini")
                    && !["image", "tts", "embedding", "live", "audio", "robotics", "computer"].iter().any(|b| l.contains(b))
            }
        };
        if keep {
            let name = m["displayName"].as_str().unwrap_or(&id).to_string();
            out.push(ModelInfo { id, name });
        }
    }
    out.sort_by(|a, b| b.id.cmp(&a.id));
    Ok(out)
}

/// Image via Gemini Image (generateContent) ou Imagen (predict).
pub async fn generate_image(core: &Core, model: &str, prompt: &str, aspect: &str) -> AppResult<Vec<u8>> {
    crate::free::guard(core, "Gemini Image / Imagen")?;
    let key = key(core)?;
    let m = model_path(model);
    let b64 = if m.starts_with("imagen") {
        let body = json!({
            "instances": [{ "prompt": prompt }],
            "parameters": { "sampleCount": 1, "aspectRatio": aspect }
        });
        let resp = core
            .http
            .post(format!("{BASE}/models/{m}:predict"))
            .header("x-goog-api-key", &key)
            .json(&body)
            .timeout(Duration::from_secs(300))
            .send()
            .await?;
        let v: Value = check_response(resp, "Imagen").await?.json().await?;
        v["predictions"][0]["bytesBase64Encoded"].as_str().unwrap_or("").to_string()
    } else {
        let body = json!({
            "contents": [{ "role": "user", "parts": [{ "text": prompt }] }],
            "generationConfig": {
                "responseModalities": ["TEXT", "IMAGE"],
                "imageConfig": { "aspectRatio": aspect }
            }
        });
        let resp = core
            .http
            .post(format!("{BASE}/models/{m}:generateContent"))
            .header("x-goog-api-key", &key)
            .json(&body)
            .timeout(Duration::from_secs(300))
            .send()
            .await?;
        let v: Value = check_response(resp, "Gemini Image").await?.json().await?;
        let mut found = String::new();
        if let Some(ps) = v["candidates"][0]["content"]["parts"].as_array() {
            for p in ps {
                let inline = if p["inlineData"].is_object() { &p["inlineData"] } else { &p["inline_data"] };
                if let Some(d) = inline["data"].as_str() {
                    found = d.to_string();
                    break;
                }
            }
        }
        if found.is_empty() {
            let reason = v["candidates"][0]["finishReason"].as_str().unwrap_or("aucune image renvoyée");
            bail!("Gemini Image : {reason}");
        }
        found
    };
    if b64.is_empty() {
        bail!("Image vide renvoyée par {m}");
    }
    base64::engine::general_purpose::STANDARD
        .decode(b64)
        .map_err(|e| AppError::Msg(format!("Image illisible : {e}")))
}

/// Génère un clip vidéo avec Veo et l'enregistre dans `dest`.
#[allow(clippy::too_many_arguments)]
pub async fn veo_generate(
    core: &Core,
    model: &str,
    prompt: &str,
    negative_prompt: &str,
    aspect: &str,
    seconds: u32,
    resolution: &str,
    dest: &Path,
    cancel: &CancellationToken,
) -> AppResult<()> {
    crate::free::guard(core, "Google Veo")?;
    let key = key(core)?;
    let m = model_path(model);
    let mut params = json!({
        "aspectRatio": aspect,
        "durationSeconds": seconds,
    });
    if !resolution.is_empty() {
        params["resolution"] = json!(resolution);
    }
    if !negative_prompt.trim().is_empty() {
        params["negativePrompt"] = json!(negative_prompt);
    }
    let body = json!({ "instances": [{ "prompt": prompt }], "parameters": params });
    let resp = core
        .http
        .post(format!("{BASE}/models/{m}:predictLongRunning"))
        .header("x-goog-api-key", &key)
        .json(&body)
        .timeout(Duration::from_secs(120))
        .send()
        .await?;
    let op: Value = check_response(resp, "Veo").await?.json().await?;
    let name = op["name"].as_str().ok_or_else(|| AppError::Msg("Veo : opération sans nom".into()))?.to_string();

    // Une génération prend en général 1 à 6 minutes.
    let deadline = std::time::Instant::now() + Duration::from_secs(20 * 60);
    let result = loop {
        tokio::select! {
            _ = cancel.cancelled() => return Err(AppError::Cancelled),
            _ = tokio::time::sleep(Duration::from_secs(10)) => {}
        }
        let resp = core.http.get(format!("{BASE}/{name}")).header("x-goog-api-key", &key).send().await?;
        let v: Value = check_response(resp, "Veo (suivi)").await?.json().await?;
        if v["done"].as_bool() == Some(true) {
            break v;
        }
        if std::time::Instant::now() > deadline {
            bail!("Veo : délai de génération dépassé (20 min)");
        }
    };
    if let Some(err) = result.get("error") {
        bail!("Veo : {}", err["message"].as_str().unwrap_or("échec de génération"));
    }
    let response = &result["response"]["generateVideoResponse"];
    let uri = response["generatedSamples"][0]["video"]["uri"].as_str().unwrap_or("");
    if uri.is_empty() {
        let reasons = response["raiMediaFilteredReasons"].to_string();
        bail!("Veo n'a renvoyé aucune vidéo (filtrage de sécurité ? {reasons}). Reformule le prompt visuel de la scène.");
    }
    super::download_to(&core.http, uri, dest, &[("x-goog-api-key", key.as_str())], "Veo (téléchargement)").await?;
    Ok(())
}

/// Transcription simple (sans horodatage) pour l'analyse de références.
pub async fn transcribe_text(core: &Core, audio: &Path) -> AppResult<String> {
    let bytes = tokio::fs::read(audio).await?;
    if bytes.len() > 18 * 1024 * 1024 {
        bail!("Audio trop long pour la transcription Gemini en ligne");
    }
    let req = LlmRequest {
        system: "Tu transcris fidèlement l'audio fourni, mot pour mot, sans commentaire.".into(),
        parts: vec![
            Part::Media {
                mime: "audio/mpeg".into(),
                data_b64: base64::engine::general_purpose::STANDARD.encode(bytes),
            },
            Part::Text("Transcris cet audio.".into()),
        ],
        json: false,
        max_tokens: 8000,
    };
    generate(core, "gemini-flash-latest", &req).await
}
