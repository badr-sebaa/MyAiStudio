//! Couche « fournisseurs » : chaque service d'IA est isolé dans son module.
//! Pour ajouter un fournisseur : créer un module, puis le brancher dans
//! `llm.rs` (texte), `visuals.rs` (visuels) ou `pipeline/steps.rs` (voix : ElevenLabs, OpenAI,
//! VoiceStudio).

pub mod anthropic;
pub mod elevenlabs;
pub mod fal;
pub mod gemini;
pub mod llm;
pub mod openai;
pub mod pexels;
pub mod visuals;
pub mod voicestudio;

use crate::error::AppResult;
use crate::util::check_response;
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use tokio::io::AsyncWriteExt;

/// Morceau de contenu envoyé à un modèle.
#[derive(Debug, Clone)]
pub enum Part {
    Text(String),
    /// Contenu binaire en ligne (image, ou audio pour Gemini).
    Media { mime: String, data_b64: String },
    /// Vidéo locale (envoyée nativement à Gemini ; ailleurs convertie en images + transcription).
    Video { path: PathBuf, mime: String },
    /// Lien YouTube public (compris nativement par Gemini).
    YouTube(String),
}

#[derive(Debug, Clone)]
pub struct LlmRequest {
    pub system: String,
    pub parts: Vec<Part>,
    pub json: bool,
    pub max_tokens: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelInfo {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct Word {
    pub text: String,
    pub start: f64,
    pub end: f64,
}

#[derive(Debug, Clone, Default)]
pub struct Transcript {
    pub text: String,
    pub words: Vec<Word>,
}

/// Télécharge une URL vers un fichier (en streaming). Retourne le Content-Type.
pub async fn download_to(
    http: &reqwest::Client,
    url: &str,
    dest: &Path,
    headers: &[(&str, &str)],
    ctx: &str,
) -> AppResult<String> {
    let mut req = http.get(url);
    for (k, v) in headers {
        req = req.header(*k, *v);
    }
    let resp = check_response(req.send().await?, ctx).await?;
    let content_type = resp
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string();
    if let Some(parent) = dest.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }
    let tmp = dest.with_extension("part");
    let mut file = tokio::fs::File::create(&tmp).await?;
    let mut stream = resp.bytes_stream();
    while let Some(chunk) = stream.next().await {
        file.write_all(&chunk?).await?;
    }
    file.flush().await?;
    drop(file);
    tokio::fs::rename(&tmp, dest).await?;
    Ok(content_type)
}

/// Extension de fichier à partir d'un Content-Type ou d'une URL.
pub fn ext_from(content_type: &str, url: &str) -> String {
    let ct = content_type.to_lowercase();
    let by_ct = if ct.contains("mp4") {
        Some("mp4")
    } else if ct.contains("quicktime") {
        Some("mov")
    } else if ct.contains("webm") {
        Some("webm")
    } else if ct.contains("png") {
        Some("png")
    } else if ct.contains("jpeg") || ct.contains("jpg") {
        Some("jpg")
    } else if ct.contains("webp") {
        Some("webp")
    } else {
        None
    };
    if let Some(e) = by_ct {
        return e.to_string();
    }
    let path = url.split('?').next().unwrap_or("");
    let ext = path.rsplit('.').next().unwrap_or("").to_lowercase();
    if ext.len() <= 4 && !ext.is_empty() && !ext.contains('/') {
        ext
    } else {
        "mp4".into()
    }
}
