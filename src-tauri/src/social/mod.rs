//! Publication sur YouTube, TikTok et Instagram + planificateur local.
//! Les jetons OAuth sont chiffrés dans le coffre (`social:{id_du_compte}`).

pub mod instagram;
pub mod oauth;
pub mod scheduler;
pub mod tiktok;
pub mod youtube;

use crate::error::{AppError, AppResult};
use crate::models::{self, Post, SocialAccount};
use crate::state::Core;
use crate::util::now;
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use tauri::{AppHandle, Emitter};
use tokio::io::{AsyncReadExt, AsyncSeekExt};

pub fn platform_label(p: &str) -> &'static str {
    match p {
        "youtube" => "YouTube",
        "tiktok" => "TikTok",
        "instagram" => "Instagram",
        _ => "Plateforme inconnue",
    }
}

/// Jetons OAuth d'un compte.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Tokens {
    pub access_token: String,
    pub refresh_token: Option<String>,
    /// Expiration du jeton d'accès (secondes Unix).
    pub expires_at: Option<i64>,
    pub refresh_expires_at: Option<i64>,
    pub obtained_at: i64,
    /// Jeton secondaire (ex. jeton utilisateur Facebook quand `access_token` est un jeton de Page).
    pub user_token: Option<String>,
}

fn token_key(account_id: &str) -> String {
    format!("social:{account_id}")
}

pub fn save_tokens(core: &Core, account_id: &str, t: &Tokens) -> AppResult<()> {
    core.vault.set(&core.db, &token_key(account_id), &serde_json::to_string(t)?)
}

pub fn load_tokens(core: &Core, account_id: &str) -> AppResult<Tokens> {
    let raw = core
        .vault
        .get(&core.db, &token_key(account_id))?
        .ok_or_else(|| AppError::Msg("Jetons du compte introuvables : reconnecte le compte.".into()))?;
    Ok(serde_json::from_str(&raw)?)
}

pub fn delete_tokens(core: &Core, account_id: &str) -> AppResult<()> {
    core.vault.delete(&core.db, &token_key(account_id))
}

/// Marque le compte comme expiré et retourne une erreur explicite.
pub fn auth_expired(core: &Core, account: &SocialAccount, detail: &str) -> AppError {
    let _ = models::set_social_token_state(&core.db, &account.id, account.token_expires_at, "expired");
    AppError::Msg(format!(
        "{} « {} » : connexion expirée ({detail}). Reconnecte le compte sur la page « {} ».",
        platform_label(&account.platform),
        account.display_name,
        platform_label(&account.platform)
    ))
}

/// Enregistre (ou met à jour) un compte connecté et ses jetons.
pub fn store_account(
    core: &Core,
    platform: &str,
    external_id: &str,
    display_name: &str,
    meta: serde_json::Value,
    tokens: &Tokens,
) -> AppResult<SocialAccount> {
    let existing = models::find_social(&core.db, platform, external_id)?;
    let mut tokens = tokens.clone();
    if tokens.refresh_token.is_none() {
        if let Some(old) = existing.as_ref().and_then(|a| load_tokens(core, &a.id).ok()) {
            tokens.refresh_token = old.refresh_token;
        }
    }
    let account = SocialAccount {
        id: existing.as_ref().map(|a| a.id.clone()).unwrap_or_else(crate::util::new_id),
        platform: platform.into(),
        display_name: display_name.into(),
        external_id: external_id.into(),
        meta,
        token_expires_at: tokens.expires_at,
        status: "ok".into(),
        created_at: existing.as_ref().map(|a| a.created_at).unwrap_or_else(now),
    };
    save_tokens(core, &account.id, &tokens)?;
    models::upsert_social(&core.db, &account)?;
    Ok(account)
}

/// Retourne un jeton d'accès valide, rafraîchi si nécessaire.
pub async fn access_token(core: &Core, account: &SocialAccount) -> AppResult<String> {
    let mut t = load_tokens(core, &account.id)?;
    let soon = now() + 300;
    let needs = match account.platform.as_str() {
        "instagram" => instagram::needs_refresh(account, &t),
        _ => t.expires_at.map(|e| e <= soon).unwrap_or(false),
    };
    if needs {
        let refreshed = match account.platform.as_str() {
            "youtube" => youtube::refresh(core, account, &t).await,
            "tiktok" => tiktok::refresh(core, account, &t).await,
            "instagram" => instagram::refresh(core, account, &t).await,
            other => Err(AppError::Msg(format!("Plateforme inconnue : {other}"))),
        };
        match refreshed {
            Ok(nt) => {
                t = nt;
                save_tokens(core, &account.id, &t)?;
                models::set_social_token_state(&core.db, &account.id, t.expires_at, "ok")?;
            }
            // Jeton encore valide (cas Instagram, rafraîchi à l'avance) : on continue avec.
            Err(e) if t.expires_at.map(|x| x > soon).unwrap_or(false) => {
                log::warn!("Rafraîchissement du jeton {} impossible : {e}", account.display_name);
            }
            Err(e) => return Err(e),
        }
    }
    Ok(t.access_token)
}

/// Hashtags présents dans un texte (en minuscules).
fn tags_in(text: &str) -> Vec<String> {
    text.char_indices()
        .filter(|(_, c)| *c == '#')
        .filter_map(|(i, _)| {
            let tag: String = text[i + 1..].chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
            (!tag.is_empty()).then(|| format!("#{}", tag.to_lowercase()))
        })
        .collect()
}

/// Coupe une chaîne à `max` caractères sans casser un caractère.
pub fn clip(s: &str, max: usize) -> String {
    s.chars().take(max).collect()
}

/// Texte + hashtags manquants (ceux déjà présents dans le texte ne sont pas répétés).
pub fn caption_with_tags(caption: &str, tags: &[String], max_tags: usize, max_chars: usize) -> String {
    let mut text = caption.trim().to_string();
    let present = tags_in(&text);
    let mut count = present.len();
    let mut extra: Vec<&str> = Vec::new();
    for t in tags {
        if count >= max_tags {
            break;
        }
        if !present.contains(&t.to_lowercase()) && !extra.iter().any(|e| e.eq_ignore_ascii_case(t)) {
            extra.push(t);
            count += 1;
        }
    }
    if !extra.is_empty() {
        if !text.is_empty() {
            text.push_str("\n\n");
        }
        text.push_str(&extra.join(" "));
    }
    clip(&text, max_chars)
}

// ───────────────────────────── Progression ─────────────────────────────

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PostProgress {
    pub post_id: String,
    pub progress: f64,
    pub message: String,
}

/// Émetteur de progression clonable (utilisable dans les flux d'envoi).
#[derive(Clone)]
pub struct Progress {
    app: AppHandle,
    post_id: String,
}

impl Progress {
    pub fn new(app: AppHandle, post_id: &str) -> Self {
        Progress { app, post_id: post_id.to_string() }
    }

    pub fn report(&self, progress: f64, message: &str) {
        let _ = self.app.emit(
            "post-progress",
            PostProgress { post_id: self.post_id.clone(), progress: progress.clamp(0.0, 1.0), message: message.into() },
        );
    }
}

/// Corps HTTP diffusé depuis une portion de fichier, avec progression (fraction de l'envoi total).
pub async fn file_body(path: &Path, start: u64, len: u64, total: u64, progress: Progress, label: &str) -> AppResult<reqwest::Body> {
    let mut file = tokio::fs::File::open(path).await?;
    file.seek(std::io::SeekFrom::Start(start)).await?;
    let reader = file.take(len);
    let sent = Arc::new(AtomicU64::new(start));
    let label = label.to_string();
    let last = Arc::new(AtomicU64::new(0));
    let stream = tokio_util::io::ReaderStream::with_capacity(reader, 256 * 1024).map(move |chunk| {
        if let Ok(bytes) = &chunk {
            let done = sent.fetch_add(bytes.len() as u64, Ordering::Relaxed) + bytes.len() as u64;
            let pct = if total > 0 { done * 100 / total } else { 100 };
            // Un événement par point de pourcentage au maximum.
            if last.swap(pct, Ordering::Relaxed) != pct {
                progress.report(done as f64 / total.max(1) as f64 * 0.9, &format!("{label} {pct} %"));
            }
        }
        chunk
    });
    Ok(reqwest::Body::wrap_stream(stream))
}

// ───────────────────────────── Publication ─────────────────────────────

/// Résultat d'une publication.
#[derive(Debug, Clone)]
pub struct Outcome {
    /// published | platform_scheduled | processing | draft_sent
    pub status: &'static str,
    pub external_id: Option<String>,
    pub external_url: Option<String>,
    /// Information à afficher (ex. vidéo forcée en privé).
    pub note: Option<String>,
}

pub struct PublishCtx<'a> {
    pub core: &'a Core,
    pub post: &'a Post,
    pub account: &'a SocialAccount,
    pub video: PathBuf,
    pub size: u64,
    /// 9:16 | 16:9 | 1:1
    pub format: String,
    pub duration: f64,
    pub progress: Progress,
}

pub async fn publish(core: &Core, post: &Post) -> AppResult<Outcome> {
    let project = models::get_project(&core.db, &post.project_id)?;
    let video = project
        .output_path
        .as_deref()
        .map(PathBuf::from)
        .filter(|p| p.exists())
        .ok_or_else(|| AppError::Msg("La vidéo finale est introuvable : relance le rendu du projet.".into()))?;
    let account = models::get_social(&core.db, &post.account_id)?;
    let size = std::fs::metadata(&video)?.len();
    let ctx = PublishCtx {
        core,
        post,
        account: &account,
        video,
        size,
        format: project.config.format.clone(),
        duration: project.duration.unwrap_or(0.0),
        progress: Progress::new(core.app.clone(), &post.id),
    };
    ctx.progress.report(0.0, "Préparation de l'envoi...");
    let out = match account.platform.as_str() {
        "youtube" => youtube::publish(&ctx).await?,
        "tiktok" => tiktok::publish(&ctx).await?,
        "instagram" => instagram::publish(&ctx).await?,
        other => return Err(AppError::Msg(format!("Plateforme inconnue : {other}"))),
    };
    ctx.progress.report(1.0, "Terminé");
    Ok(out)
}

/// Vérifie un compte (jeton + profil) et met à jour son état.
pub async fn check_account(core: &Core, account_id: &str) -> AppResult<SocialAccount> {
    let account = models::get_social(&core.db, account_id)?;
    let result = async {
        let token = access_token(core, &account).await?;
        match account.platform.as_str() {
            "youtube" => youtube::channel(core, &token).await.map(|_| ()),
            "tiktok" => tiktok::user_info(core, &token).await.map(|_| ()),
            "instagram" => instagram::profile(core, &account, &token).await.map(|_| ()),
            _ => Ok(()),
        }
    }
    .await;
    match result {
        Ok(()) => {
            let t = load_tokens(core, &account.id)?;
            models::set_social_token_state(&core.db, &account.id, t.expires_at, "ok")?;
        }
        Err(e) => {
            let current = models::get_social(&core.db, account_id)?;
            if current.status != "expired" {
                models::set_social_token_state(&core.db, &account.id, account.token_expires_at, "error")?;
            }
            return Err(e);
        }
    }
    models::get_social(&core.db, account_id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn caption_does_not_repeat_tags() {
        let tags = vec!["#IA".to_string(), "#histoire".to_string(), "#shorts".to_string()];
        let c = caption_with_tags("Une vidéo sur l'#histoire !", &tags, 30, 2200);
        assert_eq!(c, "Une vidéo sur l'#histoire !\n\n#IA #shorts");
        let limited = caption_with_tags("", &tags, 2, 2200);
        assert_eq!(limited, "#IA #histoire");
        assert_eq!(clip("éèà", 2), "éè");
    }
}
