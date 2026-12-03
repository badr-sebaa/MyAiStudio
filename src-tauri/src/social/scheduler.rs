//! Planificateur local : publie les vidéos à l'heure prévue tant que MyIAStudio tourne
//! (fenêtre ouverte ou réduite dans la zone de notification). Une publication manquée
//! pendant que l'application était fermée part dès le démarrage suivant.

use super::{instagram, tiktok};
use crate::error::{AppError, AppResult};
use crate::models::{self, Post};
use crate::state::{Core, Shared};
use crate::util::now;
use serde::Serialize;
use std::time::Duration;

const TICK: Duration = Duration::from_secs(30);
const MAX_ATTEMPTS: i64 = 3;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PostEvent {
    pub post_id: String,
    pub status: String,
    pub message: Option<String>,
    pub url: Option<String>,
}

pub fn spawn(core: Shared) {
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_secs(5)).await;
        let mut last_keepalive = 0i64;
        let mut last_processing_check = 0i64;
        loop {
            if let Err(e) = run_due(&core).await {
                log::error!("Planificateur : {e}");
            }
            if now() - last_processing_check >= 120 {
                last_processing_check = now();
                check_processing(&core).await;
            }
            if now() - last_keepalive >= 6 * 3600 {
                last_keepalive = now();
                keepalive(&core).await;
            }
            tokio::select! {
                _ = tokio::time::sleep(TICK) => {}
                _ = core.scheduler_wake.notified() => {}
            }
        }
    });
}

async fn run_due(core: &Core) -> AppResult<()> {
    for post in models::due_posts(&core.db, now())? {
        run_post(core, post).await;
    }
    Ok(())
}

/// Erreur passagère (réseau, serveur) : on retente automatiquement.
fn is_transient(e: &AppError) -> bool {
    match e {
        AppError::Http(err) => err.is_timeout() || err.is_connect() || err.is_request() || err.is_body(),
        AppError::Msg(m) => {
            m.contains("erreur HTTP 5") || m.contains("rate_limit") || m.contains("limite de requêtes") || m.contains("(code 2)")
        }
        _ => false,
    }
}

pub async fn run_post(core: &Core, post: Post) {
    let _guard = core.publish_lock.lock().await;
    // La publication a pu être annulée ou modifiée entre-temps.
    let post = match models::get_post(&core.db, &post.id) {
        Ok(p) if p.status == "scheduled" => p,
        _ => return,
    };
    let db = &core.db;
    let _ = models::set_post_status(db, &post.id, "uploading", None, None, None);
    let _ = models::bump_post_attempts(db, &post.id);
    core.emit("posts-changed", ());
    log::info!("Publication {} sur {} ({})", post.id, post.platform, post.account_name);
    let event = match super::publish(core, &post).await {
        Ok(out) => {
            let _ = models::set_post_status(
                db,
                &post.id,
                out.status,
                out.note.as_deref(),
                out.external_id.as_deref(),
                out.external_url.as_deref(),
            );
            PostEvent { post_id: post.id.clone(), status: out.status.into(), message: out.note, url: out.external_url }
        }
        Err(e) => {
            let msg = e.to_string();
            log::warn!("Publication {} échouée : {msg}", post.id);
            if is_transient(&e) && post.attempts + 1 < MAX_ATTEMPTS {
                let delay = 300 * (post.attempts + 1);
                let _ = models::reschedule_post(db, &post.id, now() + delay);
                let note = format!("Nouvel essai automatique dans {} min : {msg}", delay / 60);
                let _ = models::set_post_status(db, &post.id, "scheduled", Some(&note), None, None);
                PostEvent { post_id: post.id.clone(), status: "scheduled".into(), message: Some(note), url: None }
            } else {
                let _ = models::set_post_status(db, &post.id, "failed", Some(&msg), None, None);
                PostEvent { post_id: post.id.clone(), status: "failed".into(), message: Some(msg), url: None }
            }
        }
    };
    core.emit("post-finished", event);
    core.emit("posts-changed", ());
}

async fn check_processing(core: &Core) {
    let Ok(posts) = models::processing_posts(&core.db) else { return };
    for post in posts {
        let r = match post.platform.as_str() {
            "tiktok" => tiktok::check_processing(core, &post).await,
            "instagram" => instagram::check_processing(core, &post).await,
            _ => Ok(()),
        };
        if let Err(e) = r {
            log::warn!("Vérification de la publication {} : {e}", post.id);
        }
        core.emit("posts-changed", ());
    }
}

/// Prolonge les jetons Instagram (valables 60 jours) même si rien n'est publié.
async fn keepalive(core: &Core) {
    let Ok(accounts) = models::list_social(&core.db) else { return };
    for a in accounts.iter().filter(|a| a.platform == "instagram" && a.status == "ok") {
        if let Err(e) = super::access_token(core, a).await {
            log::warn!("Jeton Instagram {} : {e}", a.display_name);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transient_detection() {
        assert!(is_transient(&AppError::Msg("YouTube (envoi) : erreur HTTP 503 — backend".into())));
        assert!(!is_transient(&AppError::Msg("TikTok a refusé la vidéo".into())));
    }
}
