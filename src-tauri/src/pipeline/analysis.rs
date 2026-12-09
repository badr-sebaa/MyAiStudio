//! Analyse des références d'un style (vidéos, images, liens YouTube, textes) → guide de style.
//! Gemini « regarde » les vidéos nativement ; pour Claude et GPT, on extrait des images clés
//! et on transcrit la voix.

use crate::bail;
use crate::error::AppResult;
use crate::models::{self, Style};
use crate::prompts;
use crate::providers::{elevenlabs, gemini, llm, openai, voicestudio, LlmRequest, Part};
use crate::state::Core;
use crate::util::{ext_of, mime_for_ext, short};
use base64::Engine;
use std::collections::HashMap;
use std::path::Path;

/// Service de transcription utilisable : celui des réglages s'il a une clé, sinon le premier
/// service configuré (OpenAI, Gemini, ElevenLabs, puis VoiceStudio si c'est la voix choisie).
/// En mode gratuit : Gemini ou VoiceStudio seulement. Le réglage n'est plus affiché dans l'interface.
fn transcription_provider(core: &Core, preferred: &str) -> String {
    let free = crate::free::active(core);
    let has = |p: &str| match p {
        _ if free && !crate::free::transcription_ok(p) => false,
        "elevenlabs" => elevenlabs::any_key(core).is_ok(),
        "openai" | "gemini" => core.secret(p).is_some(),
        "voicestudio" => core.settings().voice.provider == "voicestudio",
        _ => false,
    };
    if has(preferred) {
        return preferred.to_string();
    }
    let last = if free && !crate::free::transcription_ok(preferred) { "none" } else { preferred };
    ["openai", "gemini", "elevenlabs", "voicestudio"].into_iter().find(|p| has(p)).unwrap_or(last).to_string()
}

async fn transcribe(core: &Core, audio: &Path, provider: &str) -> Option<String> {
    let r = match provider {
        "openai" => openai::transcribe(core, audio, None).await.map(|t| t.text),
        "elevenlabs" => elevenlabs::transcribe(core, audio).await.map(|t| t.text),
        "gemini" => gemini::transcribe_text(core, audio).await,
        "voicestudio" => voicestudio::transcribe(core, audio, None).await.map(|t| t.text),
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

/// Référence à montrer au modèle : fichier local, lien YouTube ou texte.
pub struct RefInput<'a> {
    /// video | image | audio | text | youtube
    pub kind: &'a str,
    pub value: &'a str,
    pub note: &'a str,
}

/// Convertit des références en contenu pour le modèle. Gemini « regarde » les vidéos nativement ;
/// pour Claude et GPT, on extrait des images clés et on transcrit la voix.
/// Retourne les morceaux de contenu et la liste des références ignorées (avec la raison).
pub async fn reference_parts(
    core: &Core,
    refs: &[RefInput<'_>],
    native_video: bool,
    transcription: &str,
    tmp: &Path,
) -> AppResult<(Vec<Part>, Vec<String>)> {
    let transcription = &transcription_provider(core, transcription);
    let mut parts: Vec<Part> = Vec::new();
    let mut skipped: Vec<String> = Vec::new();
    for (i, r) in refs.iter().enumerate() {
        let n = i + 1;
        match r.kind {
            "text" => parts.push(Part::Text(format!("Exemple de texte / script n°{n} :\n{}", r.value))),
            "youtube" => {
                if native_video {
                    parts.push(Part::Text(format!("Vidéo n°{n} (YouTube) :")));
                    parts.push(Part::YouTube(r.value.to_string()));
                } else {
                    skipped.push(format!("lien YouTube n°{n} (seul Gemini peut regarder un lien YouTube)"));
                }
            }
            "image" => {
                let p = Path::new(r.value);
                match image_part(core, p, tmp, n).await {
                    Some(part) => {
                        parts.push(Part::Text(format!("Image n°{n} :")));
                        parts.push(part);
                    }
                    None => skipped.push(format!("image n°{n} illisible ou trop lourde")),
                }
            }
            "video" => {
                let p = Path::new(r.value);
                if !p.exists() {
                    skipped.push(format!("vidéo n°{n} introuvable"));
                    continue;
                }
                if native_video {
                    parts.push(Part::Text(format!("Vidéo n°{n} :")));
                    parts.push(Part::Video { path: p.to_path_buf(), mime: mime_for_ext(&ext_of(p)).to_string() });
                } else {
                    let ff = core.ffmpeg().await?;
                    let frames_dir = tmp.join(format!("v{n}"));
                    let frames = ff.extract_frames(p, &frames_dir, 8).await.unwrap_or_default();
                    parts.push(Part::Text(format!("Vidéo n°{n} — {} images clés dans l'ordre :", frames.len())));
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
                        if let Some(t) = transcribe(core, &audio, transcription).await {
                            parts.push(Part::Text(format!("Transcription de la voix de la vidéo n°{n} :\n{t}")));
                        }
                    }
                }
            }
            "audio" => {
                if let Some(t) = transcribe(core, Path::new(r.value), transcription).await {
                    parts.push(Part::Text(format!("Transcription de l'audio n°{n} :\n{t}")));
                } else {
                    skipped.push(format!("audio n°{n} (transcription indisponible)"));
                }
            }
            other => skipped.push(format!("média n°{n} de type inconnu « {other} »")),
        }
        if !r.note.trim().is_empty() {
            parts.push(Part::Text(format!("Note de l'utilisateur sur le média n°{n} : {}", r.note.trim())));
        }
    }
    Ok((parts, skipped))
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
    let refs: Vec<RefInput> =
        style.references.iter().map(|r| RefInput { kind: &r.kind, value: &r.value, note: &r.note }).collect();
    let converted = reference_parts(core, &refs, native_video, &settings.transcription, &tmp).await;
    let (ref_parts, skipped) = match converted {
        Ok(v) => v,
        Err(e) => {
            let _ = std::fs::remove_dir_all(&tmp);
            return Err(e);
        }
    };
    parts.extend(ref_parts);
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
