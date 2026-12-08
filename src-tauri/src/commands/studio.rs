//! Studio : conversation avec l'IA, génération et aperçu de la vidéo, approbation (→ Dashboard).

use super::St;
use crate::bail;
use crate::error::AppResult;
use crate::models::{self, ChatMessage, Post, Project, Step};
use crate::pipeline::{self, chat, ProjectEvent};
use crate::settings::ProjectConfig;
use serde::Serialize;
use std::path::Path;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StudioState {
    pub project: Project,
    pub messages: Vec<ChatMessage>,
    pub steps: Vec<Step>,
    pub running: bool,
    pub scene_count: usize,
}

fn studio_state(state: &St<'_>, id: &str) -> AppResult<StudioState> {
    Ok(StudioState {
        project: models::get_project(&state.db, id)?,
        messages: models::list_chat_messages(&state.db, id)?,
        steps: models::get_steps(&state.db, id)?,
        running: pipeline::is_running(state, id),
        scene_count: models::list_scenes(&state.db, id)?.len(),
    })
}

fn changed(state: &St<'_>, id: &str) {
    state.emit("project-updated", ProjectEvent { project_id: id.to_string() });
    state.emit("projects-changed", ());
}

#[tauri::command]
pub fn studio_get(state: St<'_>, id: String) -> AppResult<StudioState> {
    studio_state(&state, &id)
}

/// Envoie un message à l'IA (le projet est créé au premier message).
#[tauri::command]
pub async fn studio_send(
    state: St<'_>,
    project_id: Option<String>,
    text: String,
    attachments: Vec<String>,
) -> AppResult<StudioState> {
    let id = chat::send(&state, project_id, text, attachments).await?;
    changed(&state, &id);
    studio_state(&state, &id)
}

/// Lance (ou relance) la fabrication de la vidéo à partir du plan validé dans le chat.
/// Les réglages actuels (voix, visuels, sous-titres) s'appliquent : ce qui a changé est refait.
#[tauri::command]
pub fn studio_generate(state: St<'_>, id: String) -> AppResult<()> {
    if pipeline::is_running(&state, &id) {
        bail!("La vidéo est déjà en cours de génération.");
    }
    let db = &state.db;
    let project = models::get_project(db, &id)?;
    let scenes = models::list_scenes(db, &id)?;
    if scenes.is_empty() {
        bail!("Décris d'abord ta vidéo dans le chat : l'IA proposera un plan, puis tu pourras la générer.");
    }
    let old = &project.config;
    let mut cfg = ProjectConfig::resolve(&state.settings(), None, None, old.instructions.clone(), false);
    cfg.format = old.format.clone();
    cfg.duration_sec = old.duration_sec;
    cfg.language = old.language.clone();
    if cfg.voice != old.voice {
        for s in &scenes {
            models::clear_scene_audio(db, &id, s.idx)?;
        }
    }
    let v = (&cfg.visuals, &old.visuals);
    if v.0.provider != v.1.provider || v.0.model != v.1.model || v.0.local_folder != v.1.local_folder {
        for s in &scenes {
            models::clear_scene_visual(db, &id, s.idx)?;
        }
    }
    models::set_project_config(db, &id, &cfg)?;
    models::set_project_approved(db, &id, true)?;
    models::set_video_approved(db, &id, false)?;
    pipeline::start(&state, &id)?;
    state.emit("projects-changed", ());
    Ok(())
}

/// Refait la voix ou les visuels de toute la vidéo, puis relance la génération.
#[tauri::command]
pub fn studio_redo(state: St<'_>, id: String, what: String) -> AppResult<()> {
    if pipeline::is_running(&state, &id) {
        bail!("La vidéo est en cours de génération : attends la fin ou annule-la.");
    }
    let db = &state.db;
    for s in models::list_scenes(db, &id)? {
        match what.as_str() {
            "voice" => models::clear_scene_audio(db, &id, s.idx)?,
            "visuals" => models::clear_scene_visual(db, &id, s.idx)?,
            other => bail!("Élément inconnu : {other}"),
        }
    }
    studio_generate(state, id)
}

/// Version de la vidéo dans une autre langue : nouvelle conversation, texte traduit par l'IA,
/// mêmes visuels ; la voix et les sous-titres sont refaits. Renvoie l'identifiant du nouveau projet.
#[tauri::command]
pub async fn studio_translate(state: St<'_>, id: String, language: String) -> AppResult<String> {
    let project = chat::translate(&state, &id, &language).await?;
    changed(&state, &project.id);
    studio_generate(state, project.id.clone())?;
    Ok(project.id)
}

/// Nouvelle description et nouveaux hashtags pour la vidéo.
#[tauri::command]
pub async fn studio_new_metadata(state: St<'_>, id: String) -> AppResult<StudioState> {
    chat::new_metadata(&state, &id).await?;
    changed(&state, &id);
    studio_state(&state, &id)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Conversation {
    pub id: String,
    pub title: String,
    pub status: String,
    pub running: bool,
    pub approved: bool,
    pub thumbnail_path: Option<String>,
    pub updated_at: i64,
}

/// Conversations récentes (les plus récentes d'abord).
#[tauri::command]
pub fn studio_recent(state: St<'_>) -> AppResult<Vec<Conversation>> {
    let mut list = models::list_projects(&state.db)?;
    list.sort_by_key(|p| -p.updated_at);
    Ok(list
        .into_iter()
        .take(40)
        .map(|p| Conversation {
            running: pipeline::is_running(&state, &p.id),
            approved: p.video_approved_at.is_some(),
            id: p.id,
            title: p.title,
            status: p.status,
            thumbnail_path: p.thumbnail_path,
            updated_at: p.updated_at,
        })
        .collect())
}

fn has_video(p: &Project) -> bool {
    p.output_path.as_ref().map(|o| Path::new(o).exists()).unwrap_or(false)
}

/// Approuve la vidéo après l'aperçu (elle apparaît dans le Dashboard), ou la retire du Dashboard.
#[tauri::command]
pub fn set_video_approved(state: St<'_>, id: String, approved: bool) -> AppResult<()> {
    let p = models::get_project(&state.db, &id)?;
    if approved && (p.status != "done" || !has_video(&p)) {
        bail!("La vidéo n'est pas encore prête : génère-la et regarde l'aperçu avant de l'approuver.");
    }
    models::set_video_approved(&state.db, &id, approved)?;
    changed(&state, &id);
    Ok(())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApprovedVideo {
    #[serde(flatten)]
    pub project: Project,
    pub posts: Vec<Post>,
}

/// Vidéos approuvées (Dashboard), les dernières approuvées d'abord.
#[tauri::command]
pub fn approved_videos(state: St<'_>) -> AppResult<Vec<ApprovedVideo>> {
    let mut list: Vec<Project> = models::list_projects(&state.db)?
        .into_iter()
        .filter(|p| p.video_approved_at.is_some() && has_video(p))
        .collect();
    list.sort_by_key(|p| -p.video_approved_at.unwrap_or(0));
    list.into_iter()
        .map(|p| Ok(ApprovedVideo { posts: models::posts_for_project(&state.db, &p.id)?, project: p }))
        .collect()
}
