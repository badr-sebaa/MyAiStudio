//! Comptes YouTube / TikTok / Instagram et publications programmées.

use super::St;
use crate::bail;
use crate::error::AppResult;
use crate::models::{self, NewPost, Post, SocialAccount};
use crate::pipeline::script::normalize_hashtags;
use crate::social::{self, instagram, tiktok, youtube};
use crate::util::{new_id, now};
use serde::Deserialize;
use serde_json::{json, Value};
use std::path::Path;

#[tauri::command]
pub fn list_social_accounts(state: St<'_>) -> AppResult<Vec<SocialAccount>> {
    models::list_social(&state.db)
}

/// Connexion OAuth (navigateur ou fenêtre intégrée). Instagram peut renvoyer plusieurs comptes.
#[tauri::command]
pub async fn connect_social(state: St<'_>, platform: String) -> AppResult<Vec<SocialAccount>> {
    let accounts = match platform.as_str() {
        "youtube" => vec![youtube::connect(&state).await?],
        "tiktok" => vec![tiktok::connect(&state).await?],
        "instagram" => instagram::connect_facebook(&state).await?,
        other => bail!("Plateforme inconnue : {other}"),
    };
    state.emit("social-changed", ());
    Ok(accounts)
}

#[tauri::command]
pub async fn connect_instagram_token(state: St<'_>, token: String) -> AppResult<Vec<SocialAccount>> {
    let accounts = instagram::connect_token(&state, &token).await?;
    state.emit("social-changed", ());
    Ok(accounts)
}

#[tauri::command]
pub async fn check_social_account(state: St<'_>, id: String) -> AppResult<SocialAccount> {
    let r = social::check_account(&state, &id).await;
    state.emit("social-changed", ());
    r
}

#[tauri::command]
pub fn disconnect_social(state: St<'_>, id: String) -> AppResult<()> {
    let posts = models::list_posts(&state.db)?;
    if posts.iter().any(|p| p.account_id == id && p.status == "uploading") {
        bail!("Une publication est en cours d'envoi sur ce compte : attends la fin.");
    }
    social::delete_tokens(&state, &id)?;
    models::delete_social(&state.db, &id)?;
    state.emit("social-changed", ());
    state.emit("posts-changed", ());
    Ok(())
}

#[tauri::command]
pub fn list_posts(state: St<'_>) -> AppResult<Vec<Post>> {
    models::list_posts(&state.db)
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PostInput {
    pub account_id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub caption: String,
    #[serde(default)]
    pub hashtags: Vec<String>,
    #[serde(default)]
    pub options: Value,
    /// Secondes Unix ; 0 ou passé = dès que possible.
    #[serde(default)]
    pub scheduled_at: i64,
}

/// Prépare les options : programmation native YouTube si la date est assez lointaine.
fn prepare(platform: &str, input: &PostInput) -> (i64, Value) {
    let at = input.scheduled_at.max(now());
    let mut options = if input.options.is_object() { input.options.clone() } else { json!({}) };
    if platform == "youtube" {
        let native = match &options["nativeSchedule"] {
            Value::Bool(b) => *b,
            Value::Number(n) => n.as_i64() == Some(1),
            _ => options["nativeScheduleWanted"].as_bool().unwrap_or(true),
        };
        // Le choix de l'utilisateur est conservé pour pouvoir le réafficher à la modification.
        options["nativeScheduleWanted"] = json!(native);
        options["nativeSchedule"] = json!(if native && at > now() + 1800 { 1 } else { 0 });
    }
    (at, options)
}

fn check_input(account: &SocialAccount, input: &PostInput) -> AppResult<()> {
    if account.platform == "youtube" && input.title.trim().is_empty() {
        bail!("YouTube : le titre est obligatoire.");
    }
    if account.status == "expired" {
        bail!("Le compte {} « {} » doit être reconnecté.", social::platform_label(&account.platform), account.display_name);
    }
    Ok(())
}

#[tauri::command]
pub fn schedule_posts(state: St<'_>, project_id: String, posts: Vec<PostInput>) -> AppResult<Vec<Post>> {
    let project = models::get_project(&state.db, &project_id)?;
    let ready = project.output_path.as_ref().map(|p| Path::new(p).exists()).unwrap_or(false);
    if !ready {
        bail!("La vidéo n'est pas encore rendue : termine la génération avant de programmer la publication.");
    }
    if posts.is_empty() {
        bail!("Choisis au moins un compte.");
    }
    let mut ids = Vec::new();
    for input in &posts {
        let account = models::get_social(&state.db, &input.account_id)?;
        check_input(&account, input)?;
        let (at, options) = prepare(&account.platform, input);
        let tags = normalize_hashtags(&input.hashtags, "");
        let id = new_id();
        models::insert_post(
            &state.db,
            NewPost {
                id: &id,
                project_id: &project_id,
                account_id: &account.id,
                platform: &account.platform,
                title: input.title.trim(),
                caption: input.caption.trim(),
                hashtags: &tags,
                options: &options,
                scheduled_at: at,
            },
        )?;
        ids.push(id);
    }
    state.scheduler_wake.notify_one();
    state.emit("posts-changed", ());
    ids.iter().map(|id| models::get_post(&state.db, id)).collect()
}

#[tauri::command]
pub fn update_post(state: St<'_>, id: String, input: PostInput) -> AppResult<Post> {
    let post = models::get_post(&state.db, &id)?;
    if !matches!(post.status.as_str(), "scheduled" | "failed" | "cancelled") {
        bail!("Cette publication ne peut plus être modifiée (statut : {}).", post.status);
    }
    let account = models::get_social(&state.db, &post.account_id)?;
    check_input(&account, &input)?;
    let (at, options) = prepare(&account.platform, &input);
    let tags = normalize_hashtags(&input.hashtags, "");
    models::update_post_content(&state.db, &id, input.title.trim(), input.caption.trim(), &tags, &options, at)?;
    state.scheduler_wake.notify_one();
    state.emit("posts-changed", ());
    models::get_post(&state.db, &id)
}

#[tauri::command]
pub fn cancel_post(state: St<'_>, id: String) -> AppResult<()> {
    let post = models::get_post(&state.db, &id)?;
    if post.status != "scheduled" {
        bail!("Seule une publication programmée peut être annulée.");
    }
    models::set_post_status(&state.db, &id, "cancelled", None, None, None)?;
    state.emit("posts-changed", ());
    Ok(())
}

/// Publie immédiatement (programmée, échouée ou annulée).
#[tauri::command]
pub fn publish_post_now(state: St<'_>, id: String) -> AppResult<()> {
    let post = models::get_post(&state.db, &id)?;
    if !matches!(post.status.as_str(), "scheduled" | "failed" | "cancelled") {
        bail!("Cette publication est déjà {}.", post.status);
    }
    models::reschedule_post(&state.db, &id, now())?;
    state.scheduler_wake.notify_one();
    state.emit("posts-changed", ());
    Ok(())
}

#[tauri::command]
pub fn delete_post(state: St<'_>, id: String) -> AppResult<()> {
    let post = models::get_post(&state.db, &id)?;
    if post.status == "uploading" {
        bail!("Envoi en cours : attends la fin avant de supprimer.");
    }
    models::delete_post(&state.db, &id)?;
    state.emit("posts-changed", ());
    Ok(())
}
