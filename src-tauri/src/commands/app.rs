//! Réglages, clés API, modèles, prompts, FFmpeg, tableau de bord.

use super::St;
use crate::bail;
use crate::error::{AppError, AppResult};
use crate::free;
use crate::models::{self, Post, Project};
use crate::prompts::{self, PromptTemplate};
use crate::providers::{elevenlabs, fal, gemini, llm, openai, voicestudio, ModelInfo};
use crate::settings::{self, AppSettings};
use crate::social::{instagram, tiktok, youtube};
use crate::util::{mask_secret, now};
use serde::Serialize;
use std::path::Path;
use tauri::Manager;
use tauri_plugin_opener::OpenerExt;

// ───────────────────────────── Informations ─────────────────────────────

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FfmpegInfo {
    pub path: String,
    pub version: String,
    pub has_ass: bool,
    pub source: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    pub version: String,
    pub os: String,
    pub data_dir: String,
    pub output_dir: String,
    pub vault_storage: String,
    pub ffmpeg: Option<FfmpegInfo>,
    pub ffmpeg_error: Option<String>,
}

#[tauri::command]
pub async fn app_info(state: St<'_>) -> AppResult<AppInfo> {
    let (ffmpeg, ffmpeg_error) = match state.ffmpeg().await {
        Ok(f) => (
            Some(FfmpegInfo { path: f.path.to_string_lossy().into(), version: f.version, has_ass: f.has_ass, source: f.source }),
            None,
        ),
        Err(e) => (None, Some(e.to_string())),
    };
    Ok(AppInfo {
        version: env!("CARGO_PKG_VERSION").into(),
        os: std::env::consts::OS.into(),
        data_dir: state.paths.app_data.to_string_lossy().into(),
        output_dir: state.output_dir().to_string_lossy().into(),
        vault_storage: state.vault.storage.into(),
        ffmpeg,
        ffmpeg_error,
    })
}

#[tauri::command]
pub async fn detect_ffmpeg(state: St<'_>) -> AppResult<FfmpegInfo> {
    state.reset_ffmpeg_cache();
    let f = state.ffmpeg().await?;
    Ok(FfmpegInfo { path: f.path.to_string_lossy().into(), version: f.version, has_ass: f.has_ass, source: f.source })
}

#[tauri::command]
pub async fn download_ffmpeg(state: St<'_>) -> AppResult<FfmpegInfo> {
    let f = crate::media::ffmpeg::download(&state).await?;
    Ok(FfmpegInfo { path: f.path.to_string_lossy().into(), version: f.version, has_ass: f.has_ass, source: f.source })
}

// ───────────────────────────── Réglages ─────────────────────────────

/// Mode gratuit : les choix payants des réglages sont remplacés par des choix gratuits.
fn enforce_free(state: &crate::state::Core, s: &mut AppSettings) -> bool {
    if !s.free_only {
        return false;
    }
    let has_eleven = models::list_eleven(&state.db).map(|l| !l.is_empty()).unwrap_or(false);
    let changes = free::make_free(s, has_eleven);
    for c in &changes {
        log::info!("Mode gratuit — {c}");
    }
    !changes.is_empty()
}

#[tauri::command]
pub fn get_settings(state: St<'_>) -> AppResult<AppSettings> {
    let mut s = settings::load(&state.db)?;
    if enforce_free(&state, &mut s) {
        settings::save(&state.db, &s)?;
    }
    Ok(s)
}

#[tauri::command]
pub fn save_settings(state: St<'_>, settings: AppSettings) -> AppResult<AppSettings> {
    let old = state.settings();
    let mut s = settings;
    s.max_parallel_projects = s.max_parallel_projects.clamp(1, 4);
    s.scene_concurrency = s.scene_concurrency.clamp(1, 6);
    enforce_free(&state, &mut s);
    settings::save(&state.db, &s)?;
    let (o, n) = (old.max_parallel_projects.clamp(1, 4) as usize, s.max_parallel_projects as usize);
    if n > o {
        state.pipeline_slots.add_permits(n - o);
    } else if n < o {
        state.pipeline_slots.forget_permits(o - n);
    }
    if old.ffmpeg_path != s.ffmpeg_path {
        state.reset_ffmpeg_cache();
    }
    if old.output_dir != s.output_dir {
        // Autorise l'aperçu des fichiers du nouveau dossier de sortie dans l'interface.
        let _ = state.app.asset_protocol_scope().allow_directory(state.output_dir(), true);
    }
    Ok(s)
}

// ───────────────────────────── Clés API ─────────────────────────────

/// Secrets modifiables depuis l'interface (les jetons des comptes ne le sont pas).
const SECRETS: &[(&str, &str)] = &[
    ("anthropic", "Anthropic (Claude)"),
    ("openai", "OpenAI (GPT, images, Whisper)"),
    ("gemini", "Google Gemini (texte, images, Veo)"),
    ("fal", "fal.ai (Kling, Hailuo, Seedance...)"),
    ("pexels", "Pexels (vidéos libres de droits)"),
    (voicestudio::SECRET, "VoiceStudio — clé d'accès (seulement sur un autre ordinateur)"),
    (youtube::CLIENT_SECRET, "Google OAuth — client secret"),
    (tiktok::CLIENT_SECRET, "TikTok — client secret"),
    (instagram::APP_SECRET, "Meta — clé secrète de l'app"),
];

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SecretInfo {
    pub name: String,
    pub label: String,
    pub set: bool,
    pub masked: Option<String>,
}

#[tauri::command]
pub fn list_secrets(state: St<'_>) -> AppResult<Vec<SecretInfo>> {
    Ok(SECRETS
        .iter()
        .map(|(name, label)| {
            let v = state.secret(name);
            SecretInfo { name: (*name).into(), label: (*label).into(), set: v.is_some(), masked: v.map(|s| mask_secret(&s)) }
        })
        .collect())
}

fn check_secret_name(name: &str) -> AppResult<()> {
    if !SECRETS.iter().any(|(n, _)| *n == name) {
        bail!("Clé inconnue : {name}");
    }
    Ok(())
}

#[tauri::command]
pub fn set_secret(state: St<'_>, name: String, value: String) -> AppResult<()> {
    check_secret_name(&name)?;
    let v = value.trim();
    if v.is_empty() {
        return state.vault.delete(&state.db, &name);
    }
    state.vault.set(&state.db, &name, v)
}

#[tauri::command]
pub fn delete_secret(state: St<'_>, name: String) -> AppResult<()> {
    check_secret_name(&name)?;
    state.vault.delete(&state.db, &name)
}

/// Vérifie qu'une clé fonctionne (liste des modèles ou petite requête).
#[tauri::command]
pub async fn test_provider(state: St<'_>, provider: String) -> AppResult<String> {
    match provider.as_str() {
        "anthropic" | "openai" | "gemini" => {
            let n = llm::list_models(&state, &provider, "text").await?.len();
            Ok(format!("Clé valide ✔ — {n} modèles disponibles"))
        }
        "pexels" => {
            let key = state.require_secret("pexels", "Pexels")?;
            let resp = state
                .http
                .get("https://api.pexels.com/videos/search?query=nature&per_page=1")
                .header("Authorization", key)
                .send()
                .await?;
            crate::util::check_response(resp, "Pexels").await?;
            Ok("Clé valide ✔".into())
        }
        "fal" => {
            state.require_secret("fal", "fal.ai")?;
            Ok("Clé enregistrée — elle sera vérifiée à la première génération.".into())
        }
        "elevenlabs" => {
            let accounts = elevenlabs::refresh_all(&state).await?;
            let ok = accounts.iter().filter(|a| a.status == "ok").count();
            Ok(format!("{ok} compte(s) ElevenLabs opérationnel(s) sur {}", accounts.len()))
        }
        "voicestudio" => {
            let st = voicestudio::status(&state).await;
            if st.state != "ready" {
                bail!("{}", voicestudio::unavailable_message(&st));
            }
            let mut details: Vec<String> = Vec::new();
            if let Some(e) = &st.engine {
                details.push(format!("moteur {e}"));
            }
            if let Some(d) = &st.device {
                details.push(d.clone());
            }
            let details = if details.is_empty() { String::new() } else { format!(" ({})", details.join(", ")) };
            Ok(format!("VoiceStudio {} prêt ✔{details}", st.version.unwrap_or_default()))
        }
        other => bail!("Fournisseur inconnu : {other}"),
    }
}

/// Liste des modèles proposés pour un usage donné.
/// `kind` : text | image | video | transcription | voice | fal
#[tauri::command]
pub async fn list_models(state: St<'_>, provider: String, kind: String) -> AppResult<Vec<ModelInfo>> {
    let list = match (provider.as_str(), kind.as_str()) {
        ("anthropic" | "openai" | "gemini", "text") => llm::list_models(&state, &provider, "text").await?,
        ("gemini_image", _) | ("gemini", "image") => gemini::list_models(&state, "image").await?,
        ("veo", _) | ("gemini", "video") => gemini::list_models(&state, "video").await?,
        ("openai_image", _) | ("openai", "image") => openai::list_models(&state, "image").await?,
        ("openai", "transcription") => openai::list_models(&state, "transcription").await?,
        ("openai", "voice") => {
            openai::TTS_MODELS.iter().map(|(id, name)| ModelInfo { id: (*id).into(), name: (*name).into() }).collect()
        }
        ("fal", _) => fal::SUGGESTED.iter().map(|(id, name)| ModelInfo { id: (*id).into(), name: (*name).into() }).collect(),
        ("elevenlabs", _) => elevenlabs::list_models(&state).await?,
        ("openai_voice", _) => {
            openai::TTS_VOICES.iter().map(|v| ModelInfo { id: (*v).into(), name: (*v).into() }).collect()
        }
        _ => Vec::new(),
    };
    Ok(list)
}

/// Fournisseurs configurés (clé présente) — pour griser les choix impossibles.
#[tauri::command]
pub fn configured_providers(state: St<'_>) -> Vec<String> {
    let mut out: Vec<String> =
        ["anthropic", "openai", "gemini", "fal", "pexels"].iter().filter(|p| state.secret(p).is_some()).map(|p| p.to_string()).collect();
    if elevenlabs::any_key(&state).is_ok() {
        out.push("elevenlabs".into());
    }
    out
}

// ───────────────────────────── Prompts ─────────────────────────────

#[tauri::command]
pub fn list_prompts(state: St<'_>) -> AppResult<Vec<PromptTemplate>> {
    prompts::list(&state.db)
}

#[tauri::command]
pub fn save_prompt(state: St<'_>, kind: String, content: String) -> AppResult<()> {
    if content.trim().is_empty() {
        bail!("Le prompt ne peut pas être vide.");
    }
    prompts::save(&state.db, &kind, &content)
}

#[tauri::command]
pub fn reset_prompt(state: St<'_>, kind: String) -> AppResult<()> {
    prompts::reset(&state.db, &kind)
}

// ───────────────────────────── Fichiers ─────────────────────────────

#[tauri::command]
pub fn open_path(state: St<'_>, path: String) -> AppResult<()> {
    if !Path::new(&path).exists() {
        bail!("Fichier introuvable : {path}");
    }
    state.app.opener().open_path(&path, None::<&str>).map_err(|e| AppError::Msg(e.to_string()))
}

#[tauri::command]
pub fn reveal_path(state: St<'_>, path: String) -> AppResult<()> {
    if !Path::new(&path).exists() {
        bail!("Fichier introuvable : {path}");
    }
    state.app.opener().reveal_item_in_dir(&path).map_err(|e| AppError::Msg(e.to_string()))
}

#[tauri::command]
pub fn open_url(state: St<'_>, url: String) -> AppResult<()> {
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        bail!("Adresse invalide");
    }
    state.app.opener().open_url(&url, None::<&str>).map_err(|e| AppError::Msg(e.to_string()))
}

// ───────────────────────────── Tableau de bord ─────────────────────────────

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Dashboard {
    pub projects_total: usize,
    pub projects_running: usize,
    pub projects_done: usize,
    pub projects_review: usize,
    pub projects_error: usize,
    pub posts_scheduled: usize,
    pub posts_published: usize,
    pub posts_failed: usize,
    pub upcoming_posts: Vec<Post>,
    pub recent_posts: Vec<Post>,
    pub recent_projects: Vec<Project>,
    pub eleven_remaining: i64,
    pub eleven_usable: usize,
    pub eleven_total: usize,
    pub social_accounts: usize,
    pub providers: Vec<String>,
    pub ffmpeg_ok: bool,
}

#[tauri::command]
pub async fn dashboard(state: St<'_>) -> AppResult<Dashboard> {
    let projects = models::list_projects(&state.db)?;
    let posts = models::list_posts(&state.db)?;
    let eleven = models::list_eleven(&state.db)?;
    let count = |st: &[&str]| projects.iter().filter(|p| st.contains(&p.status.as_str())).count();
    // « À venir » : en attente chez MyIAStudio, ou déjà envoyée et programmée par YouTube.
    let t = now();
    let is_upcoming = |p: &Post| p.status == "scheduled" || (p.status == "platform_scheduled" && p.scheduled_at > t);
    let mut upcoming: Vec<Post> = posts.iter().filter(|p| is_upcoming(p)).cloned().collect();
    upcoming.sort_by_key(|p| p.scheduled_at);
    upcoming.truncate(6);
    let mut recent_posts: Vec<Post> =
        posts.iter().filter(|p| !is_upcoming(p) && p.updated_at > t - 30 * 86_400).cloned().collect();
    recent_posts.sort_by_key(|p| -p.updated_at);
    recent_posts.truncate(6);
    let usable: Vec<_> = eleven.iter().filter(|a| a.enabled && matches!(a.status.as_str(), "ok" | "unknown")).collect();
    let providers = configured_providers(state.clone());
    Ok(Dashboard {
        projects_total: projects.len(),
        projects_running: count(&["running", "queued"]),
        projects_done: count(&["done"]),
        projects_review: count(&["review"]),
        projects_error: count(&["error"]),
        posts_scheduled: posts.iter().filter(|p| is_upcoming(p)).count(),
        posts_published: posts
            .iter()
            .filter(|p| p.status == "published" || (p.status == "platform_scheduled" && p.scheduled_at <= t))
            .count(),
        posts_failed: posts.iter().filter(|p| p.status == "failed").count(),
        upcoming_posts: upcoming,
        recent_posts,
        recent_projects: projects.into_iter().take(8).collect(),
        eleven_remaining: usable.iter().map(|a| a.remaining()).sum(),
        eleven_usable: usable.len(),
        eleven_total: eleven.len(),
        social_accounts: models::list_social(&state.db)?.len(),
        providers,
        ffmpeg_ok: state.ffmpeg().await.is_ok(),
    })
}
