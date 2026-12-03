//! Orchestration de la génération : script → voix → visuels → sous-titres → rendu.
//! Chaque étape est persistée : en cas d'erreur, on corrige puis on relance, et seules
//! les parties manquantes sont régénérées.

pub mod analysis;
pub mod script;
pub mod steps;

use crate::bail;
use crate::error::{AppError, AppResult};
use crate::models;
use crate::state::{Core, Shared};
use crate::util::now;
use serde::Serialize;
use tokio_util::sync::CancellationToken;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectEvent {
    pub project_id: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LogEvent {
    pub project_id: String,
    pub level: String,
    pub message: String,
    pub ts: i64,
}

/// Contexte d'exécution d'un projet.
pub struct Ctx {
    pub core: Shared,
    pub project_id: String,
    pub cancel: CancellationToken,
}

impl Ctx {
    pub fn log(&self, level: &str, message: impl AsRef<str>) {
        let msg = message.as_ref();
        match level {
            "error" => log::error!("[{}] {msg}", crate::util::short(&self.project_id)),
            "warn" => log::warn!("[{}] {msg}", crate::util::short(&self.project_id)),
            _ => log::info!("[{}] {msg}", crate::util::short(&self.project_id)),
        }
        let _ = models::add_log(&self.core.db, &self.project_id, level, msg);
        self.core.emit(
            "project-log",
            LogEvent { project_id: self.project_id.clone(), level: level.into(), message: msg.into(), ts: now() },
        );
    }

    pub fn step(&self, step: &str, status: &str, progress: f64, message: Option<&str>) {
        let _ = models::set_step(&self.core.db, &self.project_id, step, status, progress, message);
        self.changed();
    }

    pub fn changed(&self) {
        self.core.emit("project-updated", ProjectEvent { project_id: self.project_id.clone() });
    }

    pub fn check(&self) -> AppResult<()> {
        if self.cancel.is_cancelled() {
            Err(AppError::Cancelled)
        } else {
            Ok(())
        }
    }

    pub fn core(&self) -> &Core {
        &self.core
    }
}

enum Outcome {
    Done,
    Review,
}

pub fn is_running(core: &Core, project_id: &str) -> bool {
    core.jobs.lock().map(|j| j.contains_key(project_id)).unwrap_or(false)
}

/// Lance (ou reprend) la génération d'un projet en arrière-plan.
pub fn start(core: &Shared, project_id: &str) -> AppResult<()> {
    let token = CancellationToken::new();
    {
        let mut jobs = core.jobs.lock().map_err(|_| AppError::Msg("verrou".into()))?;
        if jobs.contains_key(project_id) {
            bail!("Ce projet est déjà en cours de génération.");
        }
        jobs.insert(project_id.to_string(), token.clone());
    }
    models::set_project_status(&core.db, project_id, "queued", None)?;
    let ctx = Ctx { core: core.clone(), project_id: project_id.to_string(), cancel: token };
    ctx.changed();
    tauri::async_runtime::spawn(async move {
        let permit = tokio::select! {
            p = ctx.core.pipeline_slots.acquire() => p.ok(),
            _ = ctx.cancel.cancelled() => None,
        };
        let result = match permit {
            Some(_permit) => run(&ctx).await,
            None => Err(AppError::Cancelled),
        };
        let db = &ctx.core.db;
        match result {
            Ok(Outcome::Done) => {
                let _ = models::set_project_status(db, &ctx.project_id, "done", None);
                ctx.log("success", "Vidéo terminée ✔");
            }
            Ok(Outcome::Review) => {
                let _ = models::set_project_status(db, &ctx.project_id, "review", None);
                ctx.log("info", "Script prêt : relis-le puis clique sur « Valider et générer ».");
            }
            Err(AppError::Cancelled) => {
                let _ = models::set_project_status(db, &ctx.project_id, "cancelled", None);
                mark_running_steps(&ctx, "pending", Some("Annulé"));
                ctx.log("warn", "Génération annulée.");
            }
            Err(e) => {
                let msg = e.to_string();
                let _ = models::set_project_status(db, &ctx.project_id, "error", Some(&msg));
                mark_running_steps(&ctx, "error", Some(&msg));
                ctx.log("error", &msg);
            }
        }
        if let Ok(mut jobs) = ctx.core.jobs.lock() {
            jobs.remove(&ctx.project_id);
        }
        ctx.changed();
        ctx.core.emit("projects-changed", ());
    });
    Ok(())
}

fn mark_running_steps(ctx: &Ctx, status: &str, message: Option<&str>) {
    if let Ok(steps) = models::get_steps(&ctx.core.db, &ctx.project_id) {
        for s in steps.into_iter().filter(|s| s.status == "running") {
            ctx.step(&s.step, status, s.progress, message);
        }
    }
}

pub fn cancel(core: &Core, project_id: &str) -> bool {
    if let Ok(jobs) = core.jobs.lock() {
        if let Some(t) = jobs.get(project_id) {
            t.cancel();
            return true;
        }
    }
    false
}

async fn run(ctx: &Ctx) -> AppResult<Outcome> {
    let db = &ctx.core.db;
    models::set_project_status(db, &ctx.project_id, "running", None)?;
    ctx.changed();
    let project = models::get_project(db, &ctx.project_id)?;
    std::fs::create_dir_all(std::path::Path::new(&project.dir).join("scenes"))?;

    let scenes = models::list_scenes(db, &ctx.project_id)?;
    if models::step_status(db, &ctx.project_id, "script")? != "done" || scenes.is_empty() {
        script::generate(ctx, &project).await?;
    }
    let project = models::get_project(db, &ctx.project_id)?;
    if project.config.review_script && !project.approved {
        return Ok(Outcome::Review);
    }
    ctx.check()?;
    steps::voice(ctx, &project).await?;
    ctx.check()?;
    steps::visuals(ctx, &project).await?;
    ctx.check()?;
    steps::subtitles(ctx, &project).await?;
    ctx.check()?;
    steps::render(ctx, &project).await?;
    Ok(Outcome::Done)
}
