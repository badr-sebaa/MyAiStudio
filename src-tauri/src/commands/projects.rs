//! Projets vidéo : création (assistant), suivi, édition du script, régénérations ciblées.

use super::St;
use crate::bail;
use crate::error::AppResult;
use crate::models::{self, LogLine, Metadata, NewProject, Post, Project, Scene, Step};
use crate::pipeline::{self, script};
use crate::settings::{Overrides, ProjectConfig};
use crate::util::{new_id, now, short, slugify};
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewVideoInput {
    pub style_id: Option<String>,
    /// Un sujet par ligne → une vidéo par sujet.
    pub topics: Vec<String>,
    #[serde(default)]
    pub instructions: String,
    /// Nombre de variantes par sujet.
    #[serde(default = "one")]
    pub count: u32,
    pub review_script: Option<bool>,
    #[serde(default)]
    pub overrides: Overrides,
    #[serde(default)]
    pub start: bool,
}

fn one() -> u32 {
    1
}

fn project_dir(state: &St<'_>, topic: &str, id: &str) -> AppResult<String> {
    let date = chrono::Local::now().format("%Y-%m-%d");
    let mut slug = slugify(topic);
    if slug.is_empty() {
        slug = "video".into();
    }
    let dir = state.output_dir().join(format!("{date}_{slug}_{}", short(id)));
    std::fs::create_dir_all(dir.join("scenes"))?;
    Ok(dir.to_string_lossy().into())
}

#[tauri::command]
pub fn create_projects(state: St<'_>, input: NewVideoInput) -> AppResult<Vec<String>> {
    let topics: Vec<String> = input.topics.iter().map(|t| t.trim().to_string()).filter(|t| !t.is_empty()).collect();
    if topics.is_empty() {
        bail!("Indique au moins un sujet.");
    }
    let count = input.count.clamp(1, 20);
    if topics.len() * count as usize > 50 {
        bail!("50 vidéos maximum par lot.");
    }
    let settings = state.settings();
    let style = match input.style_id.as_deref().filter(|s| !s.is_empty()) {
        Some(id) => models::get_style(&state.db, id)?,
        None => None,
    };
    let review = input.review_script.unwrap_or(settings.review_script);
    let mut ids = Vec::new();
    for topic in &topics {
        for v in 1..=count {
            let mut cfg = ProjectConfig::resolve(
                &settings,
                style.as_ref().map(|s| &s.overrides),
                Some(&input.overrides),
                input.instructions.trim().to_string(),
                review,
            );
            cfg.variation = v;
            cfg.variation_count = count;
            let id = new_id();
            let dir = project_dir(&state, topic, &id)?;
            let title: String = if count > 1 { format!("{topic} (variante {v})") } else { topic.clone() };
            models::insert_project(
                &state.db,
                NewProject {
                    id: &id,
                    style_id: style.as_ref().map(|s| s.id.as_str()),
                    title: &title.chars().take(120).collect::<String>(),
                    topic,
                    config: &cfg,
                    dir: &dir,
                },
            )?;
            ids.push(id);
        }
    }
    if input.start {
        for id in &ids {
            pipeline::start(&state, id)?;
        }
    }
    state.emit("projects-changed", ());
    Ok(ids)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectSummary {
    #[serde(flatten)]
    pub project: Project,
    pub style_name: Option<String>,
    pub running: bool,
    pub steps: Vec<Step>,
}

#[tauri::command]
pub fn list_projects(state: St<'_>) -> AppResult<Vec<ProjectSummary>> {
    let styles = models::list_styles(&state.db)?;
    models::list_projects(&state.db)?
        .into_iter()
        .map(|p| {
            let style_name = p.style_id.as_ref().and_then(|id| styles.iter().find(|s| &s.id == id)).map(|s| s.name.clone());
            Ok(ProjectSummary {
                running: pipeline::is_running(&state, &p.id),
                steps: models::get_steps(&state.db, &p.id)?,
                style_name,
                project: p,
            })
        })
        .collect()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectDetail {
    pub project: Project,
    pub style_name: Option<String>,
    pub running: bool,
    pub steps: Vec<Step>,
    pub scenes: Vec<Scene>,
    pub logs: Vec<LogLine>,
    pub posts: Vec<Post>,
}

#[tauri::command]
pub fn get_project_detail(state: St<'_>, id: String) -> AppResult<ProjectDetail> {
    let project = models::get_project(&state.db, &id)?;
    let style_name = match project.style_id.as_deref() {
        Some(sid) => models::get_style(&state.db, sid)?.map(|s| s.name),
        None => None,
    };
    Ok(ProjectDetail {
        running: pipeline::is_running(&state, &id),
        steps: models::get_steps(&state.db, &id)?,
        scenes: models::list_scenes(&state.db, &id)?,
        logs: models::list_logs(&state.db, &id, 300)?,
        posts: models::posts_for_project(&state.db, &id)?,
        style_name,
        project,
    })
}

#[tauri::command]
pub fn start_project(state: St<'_>, id: String) -> AppResult<()> {
    pipeline::start(&state, &id)
}

#[tauri::command]
pub fn cancel_project(state: St<'_>, id: String) -> AppResult<bool> {
    Ok(pipeline::cancel(&state, &id))
}

fn ensure_idle(state: &St<'_>, id: &str) -> AppResult<()> {
    if pipeline::is_running(state, id) {
        bail!("Le projet est en cours de génération : annule-le ou attends la fin.");
    }
    Ok(())
}

/// Valide le script (après relecture) et lance la suite de la génération.
#[tauri::command]
pub fn approve_script(state: St<'_>, id: String) -> AppResult<()> {
    ensure_idle(&state, &id)?;
    if models::list_scenes(&state.db, &id)?.is_empty() {
        bail!("Le script n'est pas encore écrit.");
    }
    models::set_project_approved(&state.db, &id, true)?;
    pipeline::start(&state, &id)
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SceneInput {
    pub narration: String,
    #[serde(default)]
    pub visual_prompt: String,
    #[serde(default)]
    pub search_query: String,
    #[serde(default)]
    pub on_screen_text: String,
}

/// Enregistre le script modifié à la main. Les voix / visuels des scènes inchangées sont conservés.
#[tauri::command]
pub fn update_scenes(state: St<'_>, id: String, scenes: Vec<SceneInput>) -> AppResult<Vec<Scene>> {
    ensure_idle(&state, &id)?;
    let list: Vec<Scene> = scenes
        .into_iter()
        .filter(|s| !s.narration.trim().is_empty())
        .enumerate()
        .map(|(i, s)| Scene {
            idx: i as i64,
            narration: s.narration.trim().to_string(),
            visual_prompt: s.visual_prompt.trim().to_string(),
            search_query: s.search_query.trim().to_string(),
            on_screen_text: s.on_screen_text.trim().to_string(),
            status: "pending".into(),
            ..Default::default()
        })
        .collect();
    if list.is_empty() {
        bail!("Le script doit contenir au moins une scène.");
    }
    models::replace_scenes(&state.db, &id, &list)?;
    models::set_step(&state.db, &id, "script", "done", 1.0, Some("Modifié à la main"))?;
    models::reset_steps_from(&state.db, &id, "voice")?;
    state.emit("project-updated", pipeline::ProjectEvent { project_id: id.clone() });
    models::list_scenes(&state.db, &id)
}

#[tauri::command]
pub fn update_project_metadata(state: St<'_>, id: String, metadata: Metadata) -> AppResult<()> {
    let tags = script::normalize_hashtags(&metadata.hashtags, "");
    let meta = Metadata { hashtags: tags, ..metadata };
    models::set_project_metadata(&state.db, &id, &meta)
}

#[tauri::command]
pub async fn regenerate_metadata(state: St<'_>, id: String) -> AppResult<Metadata> {
    script::regenerate_metadata(&state, &id).await
}

#[tauri::command]
pub fn update_project_config(state: St<'_>, id: String, config: ProjectConfig) -> AppResult<()> {
    ensure_idle(&state, &id)?;
    models::set_project_config(&state.db, &id, &config)
}

/// Régénère une partie d'une scène : `what` = voice | visual.
#[tauri::command]
pub fn regenerate_scene(state: St<'_>, id: String, idx: i64, what: String, start: bool) -> AppResult<()> {
    ensure_idle(&state, &id)?;
    match what.as_str() {
        "voice" => {
            models::clear_scene_audio(&state.db, &id, idx)?;
            models::reset_steps_from(&state.db, &id, "voice")?;
        }
        "visual" => {
            models::clear_scene_visual(&state.db, &id, idx)?;
            models::reset_steps_from(&state.db, &id, "visuals")?;
        }
        other => bail!("Élément inconnu : {other}"),
    }
    state.emit("project-updated", pipeline::ProjectEvent { project_id: id.clone() });
    if start {
        pipeline::start(&state, &id)?;
    }
    Ok(())
}

/// Recommence à partir d'une étape (script | voice | visuals | subtitles | render).
#[tauri::command]
pub fn regenerate_step(state: St<'_>, id: String, step: String, start: bool) -> AppResult<()> {
    ensure_idle(&state, &id)?;
    let db = &state.db;
    let scenes = models::list_scenes(db, &id)?;
    match step.as_str() {
        "script" => {
            models::set_project_approved(db, &id, false)?;
            models::reset_steps_from(db, &id, "script")?;
        }
        "voice" => {
            for s in &scenes {
                models::clear_scene_audio(db, &id, s.idx)?;
            }
            models::reset_steps_from(db, &id, "voice")?;
        }
        "visuals" => {
            for s in &scenes {
                models::clear_scene_visual(db, &id, s.idx)?;
            }
            models::reset_steps_from(db, &id, "visuals")?;
        }
        "subtitles" | "render" => models::reset_steps_from(db, &id, &step)?,
        other => bail!("Étape inconnue : {other}"),
    }
    state.emit("project-updated", pipeline::ProjectEvent { project_id: id.clone() });
    if start {
        pipeline::start(&state, &id)?;
    }
    Ok(())
}

/// Crée une nouvelle variante du même sujet avec la même configuration.
#[tauri::command]
pub fn duplicate_project(state: St<'_>, id: String, start: bool) -> AppResult<String> {
    let p = models::get_project(&state.db, &id)?;
    let mut cfg = p.config.clone();
    cfg.variation_count = cfg.variation_count.max(1) + 1;
    cfg.variation = cfg.variation_count;
    let new = new_id();
    let dir = project_dir(&state, &p.topic, &new)?;
    let title = format!("{} (variante)", p.topic.chars().take(100).collect::<String>());
    models::insert_project(
        &state.db,
        NewProject { id: &new, style_id: p.style_id.as_deref(), title: &title, topic: &p.topic, config: &cfg, dir: &dir },
    )?;
    if start {
        pipeline::start(&state, &new)?;
    }
    state.emit("projects-changed", ());
    Ok(new)
}

#[tauri::command]
pub fn delete_project(state: St<'_>, id: String, delete_files: bool) -> AppResult<()> {
    pipeline::cancel(&state, &id);
    let p = models::get_project(&state.db, &id)?;
    if models::posts_for_project(&state.db, &id)?.iter().any(|x| x.status == "uploading") {
        bail!("Une publication de cette vidéo est en cours d'envoi : attends la fin.");
    }
    models::delete_project(&state.db, &id)?;
    if delete_files {
        let dir = Path::new(&p.dir);
        // Sécurité : on ne supprime qu'un dossier de projet créé par MyIAStudio.
        let is_ours = dir.file_name().map(|n| n.to_string_lossy().ends_with(short(&id))).unwrap_or(false);
        if is_ours && dir.exists() {
            std::fs::remove_dir_all(dir)?;
        }
    }
    state.emit("projects-changed", ());
    Ok(())
}

/// Projets prêts à publier (vidéo finale présente).
#[tauri::command]
pub fn publishable_projects(state: St<'_>) -> AppResult<Vec<Project>> {
    Ok(models::list_projects(&state.db)?
        .into_iter()
        .filter(|p| p.status == "done" && p.output_path.as_ref().map(|o| Path::new(o).exists()).unwrap_or(false))
        .collect())
}

#[tauri::command]
pub fn now_ts() -> i64 {
    now()
}
