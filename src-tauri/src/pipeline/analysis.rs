//! Analyse des références d'un style (vidéos, images, liens YouTube, textes) → guide de style.
//! Gemini « regarde » les vidéos nativement ; pour Claude et GPT, on extrait des images clés
//! et on transcrit la voix.

use crate::bail;
use crate::error::AppResult;
use crate::models::{self, Style};
use crate::prompts;
use crate::providers::{elevenlabs, gemini, llm, openai, LlmRequest, Part};
use crate::state::Core;
use crate::util::{ext_of, mime_for_ext, short};
use base64::Engine;
use std::collections::HashMap;
use std::path::Path;

async fn transcribe(core: &Core, audio: &Path, provider: &str) -> Option<String> {
    let r = match provider {
        "openai" => openai::transcribe(core, audio, None).await.map(|t| t.text),
        "elevenlabs" => elevenlabs::transcribe(core, audio).await.map(|t| t.text),
        "gemini" => gemini::transcribe_text(core, audio).await,
        _ => return None,
    };
    match r {
        Ok(t) if !t.trim().is_empty() => Some(t),
        Ok(_) => None,
        Err(e) => {
            log::warn!("Transcription impossible : {e}");
            None
        }
    }
}

async fn image_part(core: &Core, path: &Path, tmp: &Path, n: usize) -> Option<Part> {
    // On réduit l'image (limites de taille des API) si FFmpeg est disponible.
    let small = tmp.join(format!("img_{n:02}.jpg"));
    let source = match core.ffmpeg().await {
        Ok(ff) if ff.shrink_image(path, &small).await.is_ok() => small,
        _ => path.to_path_buf(),
    };
    let bytes = tokio::fs::read(&source).await.ok()?;
    if bytes.len() > 4_500_000 {
        return None;
    }
    let mime = mime_for_ext(&ext_of(&source)).to_string();
    Some(Part::Media { mime, data_b64: base64::engine::general_purpose::STANDARD.encode(bytes) })
}

pub async fn analyze(core: &Core, style: &Style) -> AppResult<String> {
    if style.references.is_empty() {
        bail!("Ajoute au moins une référence (vidéo, image, lien YouTube ou texte) avant l'analyse.");
    }
    let settings = core.settings();
    let (model, note) = llm::resolve(core, &settings.analysis)?;
    if let Some(n) = note {
        log::warn!("{n}");
    }
    let native_video = model.provider == "gemini";
    let tmp = core.paths.tmp.join(format!("analysis-{}", short(&crate::util::new_id())));
    std::fs::create_dir_all(&tmp)?;
    let mut parts: Vec<Part> = vec![Part::Text(format!(
        "Références du style « {} »{}.",
        style.name,
        if style.description.trim().is_empty() { String::new() } else { format!(" ({})", style.description.trim()) }
    ))];
    let mut skipped: Vec<String> = Vec::new();
    for (i, r) in style.references.iter().enumerate() {
        let n = i + 1;
        match r.kind.as_str() {
            "text" => parts.push(Part::Text(format!("Exemple de texte / script n°{n} :\n{}", r.value))),
            "youtube" => {
                if native_video {
                    parts.push(Part::Text(format!("Vidéo de référence n°{n} (YouTube) :")));
                    parts.push(Part::YouTube(r.value.clone()));
                } else {
                    skipped.push(format!("lien YouTube n°{n} (seul Gemini peut regarder un lien YouTube)"));
                }
            }
            "image" => {
                let p = Path::new(&r.value);
                match image_part(core, p, &tmp, n).await {
                    Some(part) => {
                        parts.push(Part::Text(format!("Image de référence n°{n} :")));
                        parts.push(part);
                    }
                    None => skipped.push(format!("image n°{n} illisible ou trop lourde")),
                }
            }
            "video" => {
                let p = Path::new(&r.value);
                if !p.exists() {
                    skipped.push(format!("vidéo n°{n} introuvable"));
                    continue;
                }
                if native_video {
                    parts.push(Part::Text(format!("Vidéo de référence n°{n} :")));
                    parts.push(Part::Video { path: p.to_path_buf(), mime: mime_for_ext(&ext_of(p)).to_string() });
                } else {
                    let ff = core.ffmpeg().await?;
                    let frames_dir = tmp.join(format!("v{n}"));
                    let frames = ff.extract_frames(p, &frames_dir, 8).await.unwrap_or_default();
                    parts.push(Part::Text(format!("Vidéo de référence n°{n} — {} images clés dans l'ordre :", frames.len())));
                    for f in frames {
                        if let Ok(bytes) = tokio::fs::read(&f).await {
                            parts.push(Part::Media {
                                mime: "image/jpeg".into(),
                                data_b64: base64::engine::general_purpose::STANDARD.encode(bytes),
                            });
                        }
                    }
                    let audio = tmp.join(format!("v{n}.mp3"));
                    if ff.extract_audio(p, &audio).await.is_ok() {
                        if let Some(t) = transcribe(core, &audio, &settings.transcription).await {
                            parts.push(Part::Text(format!("Transcription de la voix de la vidéo n°{n} :\n{t}")));
                        }
                    }
                }
            }
            "audio" => {
                if let Some(t) = transcribe(core, Path::new(&r.value), &settings.transcription).await {
                    parts.push(Part::Text(format!("Transcription de l'audio de référence n°{n} :\n{t}")));
                } else {
                    skipped.push(format!("audio n°{n} (transcription indisponible)"));
                }
            }
            other => skipped.push(format!("référence n°{n} de type inconnu « {other} »")),
        }
        if !r.note.trim().is_empty() {
            parts.push(Part::Text(format!("Note de l'utilisateur sur la référence n°{n} : {}", r.note.trim())));
        }
    }
    if !skipped.is_empty() {
        parts.push(Part::Text(format!("(Références non exploitables : {})", skipped.join(", "))));
    }
    let mut vars: HashMap<&str, String> = HashMap::new();
    vars.insert("language", settings.language.clone());
    vars.insert("style_name", style.name.clone());
    vars.insert("style_description", style.description.clone());
    let system = prompts::render(&prompts::get(&core.db, "analysis")?, &vars);
    let req = LlmRequest { system, parts, json: false, max_tokens: 6000 };
    let result = llm::generate(core, &model, &req).await;
    let _ = std::fs::remove_dir_all(&tmp);
    let text = result?;
    models::set_style_analysis(&core.db, &style.id, text.trim())?;
    Ok(text.trim().to_string())
}
