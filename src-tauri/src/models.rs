//! Modèles de données + accès SQLite.

use crate::db::Db;
use crate::error::{AppError, AppResult};
use crate::settings::{Overrides, ProjectConfig};
use crate::util::now;
use rusqlite::{params, OptionalExtension, Row};
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const STEPS: &[&str] = &["script", "voice", "visuals", "subtitles", "render"];

// ───────────────────────────── Styles ─────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StyleReference {
    pub id: String,
    /// video | image | audio | text | youtube
    pub kind: String,
    /// chemin du fichier, URL ou texte
    pub value: String,
    #[serde(default)]
    pub note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Style {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub instructions: String,
    #[serde(default)]
    pub analysis: String,
    #[serde(default)]
    pub references: Vec<StyleReference>,
    #[serde(default)]
    pub overrides: Overrides,
    #[serde(default)]
    pub created_at: i64,
    #[serde(default)]
    pub updated_at: i64,
}

fn row_style(r: &Row) -> rusqlite::Result<Style> {
    let refs: String = r.get("references_json")?;
    let ov: String = r.get("overrides_json")?;
    Ok(Style {
        id: r.get("id")?,
        name: r.get("name")?,
        description: r.get("description")?,
        instructions: r.get("instructions")?,
        analysis: r.get("analysis")?,
        references: serde_json::from_str(&refs).unwrap_or_default(),
        overrides: serde_json::from_str(&ov).unwrap_or_default(),
        created_at: r.get("created_at")?,
        updated_at: r.get("updated_at")?,
    })
}

pub fn list_styles(db: &Db) -> AppResult<Vec<Style>> {
    db.with(|c| {
        let mut st = c.prepare("SELECT * FROM styles ORDER BY updated_at DESC")?;
        let rows = st.query_map([], row_style)?;
        rows.collect()
    })
}

pub fn get_style(db: &Db, id: &str) -> AppResult<Option<Style>> {
    db.with(|c| c.query_row("SELECT * FROM styles WHERE id = ?1", params![id], row_style).optional())
}

pub fn upsert_style(db: &Db, s: &Style) -> AppResult<()> {
    let refs = serde_json::to_string(&s.references)?;
    let ov = serde_json::to_string(&s.overrides)?;
    let ts = now();
    db.with(|c| {
        c.execute(
            "INSERT INTO styles (id, name, description, instructions, analysis, references_json, overrides_json, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?8)
             ON CONFLICT(id) DO UPDATE SET name = excluded.name, description = excluded.description,
               instructions = excluded.instructions, analysis = excluded.analysis,
               references_json = excluded.references_json, overrides_json = excluded.overrides_json,
               updated_at = excluded.updated_at",
            params![s.id, s.name, s.description, s.instructions, s.analysis, refs, ov, ts],
        )
    })?;
    Ok(())
}

pub fn set_style_analysis(db: &Db, id: &str, analysis: &str) -> AppResult<()> {
    db.with(|c| {
        c.execute(
            "UPDATE styles SET analysis = ?2, updated_at = ?3 WHERE id = ?1",
            params![id, analysis, now()],
        )
    })?;
    Ok(())
}

pub fn delete_style(db: &Db, id: &str) -> AppResult<()> {
    db.with(|c| c.execute("DELETE FROM styles WHERE id = ?1", params![id]))?;
    Ok(())
}

// ───────────────────────────── Projets ─────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Metadata {
    pub title: String,
    pub description: String,
    pub hashtags: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Project {
    pub id: String,
    pub style_id: Option<String>,
    pub title: String,
    pub topic: String,
    /// draft | queued | running | review | done | error | cancelled
    pub status: String,
    /// Script validé (la génération peut aller jusqu'au bout).
    pub approved: bool,
    /// Vidéo approuvée après l'aperçu (présente dans le Dashboard).
    pub video_approved_at: Option<i64>,
    pub config: ProjectConfig,
    pub metadata: Option<Metadata>,
    pub dir: String,
    pub output_path: Option<String>,
    pub thumbnail_path: Option<String>,
    pub duration: Option<f64>,
    pub error: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
}

fn row_project(r: &Row) -> rusqlite::Result<Project> {
    let cfg: String = r.get("config_json")?;
    let meta: Option<String> = r.get("metadata_json")?;
    Ok(Project {
        id: r.get("id")?,
        style_id: r.get("style_id")?,
        title: r.get("title")?,
        topic: r.get("topic")?,
        status: r.get("status")?,
        approved: r.get::<_, i64>("approved")? != 0,
        video_approved_at: r.get("video_approved_at")?,
        config: serde_json::from_str(&cfg).unwrap_or_default(),
        metadata: meta.and_then(|m| serde_json::from_str(&m).ok()),
        dir: r.get("dir")?,
        output_path: r.get("output_path")?,
        thumbnail_path: r.get("thumbnail_path")?,
        duration: r.get("duration")?,
        error: r.get("error")?,
        created_at: r.get("created_at")?,
        updated_at: r.get("updated_at")?,
    })
}

pub struct NewProject<'a> {
    pub id: &'a str,
    pub style_id: Option<&'a str>,
    pub title: &'a str,
    pub topic: &'a str,
    pub config: &'a ProjectConfig,
    pub dir: &'a str,
}

pub fn insert_project(db: &Db, p: NewProject) -> AppResult<()> {
    let cfg = serde_json::to_string(p.config)?;
    let ts = now();
    db.with(|c| {
        c.execute(
            "INSERT INTO projects (id, style_id, title, topic, status, approved, config_json, dir, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, 'draft', 0, ?5, ?6, ?7, ?7)",
            params![p.id, p.style_id, p.title, p.topic, cfg, p.dir, ts],
        )?;
        for step in STEPS {
            c.execute(
                "INSERT INTO project_steps (project_id, step, status, progress, updated_at) VALUES (?1, ?2, 'pending', 0, ?3)",
                params![p.id, step, ts],
            )?;
        }
        Ok(())
    })
}

pub fn get_project(db: &Db, id: &str) -> AppResult<Project> {
    db.with(|c| c.query_row("SELECT * FROM projects WHERE id = ?1", params![id], row_project).optional())?
        .ok_or_else(|| AppError::Msg("Projet introuvable".into()))
}

pub fn list_projects(db: &Db) -> AppResult<Vec<Project>> {
    db.with(|c| {
        let mut st = c.prepare("SELECT * FROM projects ORDER BY created_at DESC")?;
        let rows = st.query_map([], row_project)?;
        rows.collect()
    })
}

pub fn set_project_status(db: &Db, id: &str, status: &str, error: Option<&str>) -> AppResult<()> {
    db.with(|c| {
        c.execute(
            "UPDATE projects SET status = ?2, error = ?3, updated_at = ?4 WHERE id = ?1",
            params![id, status, error, now()],
        )
    })?;
    Ok(())
}

pub fn set_project_approved(db: &Db, id: &str, approved: bool) -> AppResult<()> {
    db.with(|c| {
        c.execute(
            "UPDATE projects SET approved = ?2, updated_at = ?3 WHERE id = ?1",
            params![id, approved as i64, now()],
        )
    })?;
    Ok(())
}

/// Approuve (ou retire du Dashboard) la vidéo finale.
pub fn set_video_approved(db: &Db, id: &str, approved: bool) -> AppResult<()> {
    db.with(|c| {
        c.execute(
            "UPDATE projects SET video_approved_at = CASE WHEN ?2 THEN ?3 ELSE NULL END, updated_at = ?3 WHERE id = ?1",
            params![id, approved, now()],
        )
    })?;
    Ok(())
}

pub fn set_project_script(db: &Db, id: &str, title: &str, script_json: &str, meta: &Metadata) -> AppResult<()> {
    let m = serde_json::to_string(meta)?;
    db.with(|c| {
        c.execute(
            "UPDATE projects SET title = ?2, script_json = ?3, metadata_json = ?4, updated_at = ?5 WHERE id = ?1",
            params![id, title, script_json, m, now()],
        )
    })?;
    Ok(())
}

pub fn set_project_metadata(db: &Db, id: &str, meta: &Metadata) -> AppResult<()> {
    let m = serde_json::to_string(meta)?;
    db.with(|c| {
        c.execute(
            "UPDATE projects SET metadata_json = ?2, title = CASE WHEN ?3 = '' THEN title ELSE ?3 END, updated_at = ?4 WHERE id = ?1",
            params![id, m, meta.title, now()],
        )
    })?;
    Ok(())
}

pub fn set_project_config(db: &Db, id: &str, cfg: &ProjectConfig) -> AppResult<()> {
    let c_json = serde_json::to_string(cfg)?;
    db.with(|c| {
        c.execute(
            "UPDATE projects SET config_json = ?2, updated_at = ?3 WHERE id = ?1",
            params![id, c_json, now()],
        )
    })?;
    Ok(())
}

pub fn set_project_output(db: &Db, id: &str, output: Option<&str>, thumb: Option<&str>, duration: Option<f64>) -> AppResult<()> {
    db.with(|c| {
        c.execute(
            "UPDATE projects SET output_path = ?2, thumbnail_path = ?3, duration = ?4, updated_at = ?5 WHERE id = ?1",
            params![id, output, thumb, duration, now()],
        )
    })?;
    Ok(())
}

pub fn delete_project(db: &Db, id: &str) -> AppResult<()> {
    db.with(|c| c.execute("DELETE FROM projects WHERE id = ?1", params![id]))?;
    Ok(())
}

// ───────────────────────────── Chat du Studio ─────────────────────────────

/// Média joint à un message (vidéo ou image d'exemple, audio, texte).
#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Attachment {
    pub path: String,
    /// video | image | audio | text
    pub kind: String,
    pub name: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatMessage {
    pub id: i64,
    pub project_id: String,
    /// user | assistant
    pub role: String,
    pub content: String,
    pub attachments: Vec<Attachment>,
    /// Plan de vidéo proposé par l'IA (titre, scènes, description, hashtags...).
    pub plan: Option<Value>,
    pub created_at: i64,
}

fn row_chat(r: &Row) -> rusqlite::Result<ChatMessage> {
    let att: String = r.get("attachments_json")?;
    let plan: Option<String> = r.get("plan_json")?;
    Ok(ChatMessage {
        id: r.get("id")?,
        project_id: r.get("project_id")?,
        role: r.get("role")?,
        content: r.get("content")?,
        attachments: serde_json::from_str(&att).unwrap_or_default(),
        plan: plan.and_then(|p| serde_json::from_str(&p).ok()),
        created_at: r.get("created_at")?,
    })
}

pub fn add_chat_message(
    db: &Db,
    project_id: &str,
    role: &str,
    content: &str,
    attachments: &[Attachment],
    plan: Option<&Value>,
) -> AppResult<i64> {
    let att = serde_json::to_string(attachments)?;
    let plan = plan.map(|p| p.to_string());
    db.with(|c| {
        c.execute(
            "INSERT INTO chat_messages (project_id, role, content, attachments_json, plan_json, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![project_id, role, content, att, plan, now()],
        )?;
        Ok(c.last_insert_rowid())
    })
}

pub fn list_chat_messages(db: &Db, project_id: &str) -> AppResult<Vec<ChatMessage>> {
    db.with(|c| {
        let mut st = c.prepare("SELECT * FROM chat_messages WHERE project_id = ?1 ORDER BY id")?;
        let rows = st.query_map(params![project_id], row_chat)?;
        rows.collect()
    })
}

/// Met à jour le plan affiché dans un message (ex. nouvelle description / nouveaux hashtags).
pub fn set_chat_plan(db: &Db, message_id: i64, plan: &Value) -> AppResult<()> {
    db.with(|c| {
        c.execute("UPDATE chat_messages SET plan_json = ?2 WHERE id = ?1", params![message_id, plan.to_string()])
    })?;
    Ok(())
}

// ───────────────────────────── Étapes ─────────────────────────────

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Step {
    pub step: String,
    /// pending | running | done | error | skipped
    pub status: String,
    pub progress: f64,
    pub message: Option<String>,
    pub updated_at: i64,
}

pub fn get_steps(db: &Db, project_id: &str) -> AppResult<Vec<Step>> {
    let mut steps: Vec<Step> = db.with(|c| {
        let mut st = c.prepare("SELECT step, status, progress, message, updated_at FROM project_steps WHERE project_id = ?1")?;
        let rows = st.query_map(params![project_id], |r| {
            Ok(Step {
                step: r.get(0)?,
                status: r.get(1)?,
                progress: r.get(2)?,
                message: r.get(3)?,
                updated_at: r.get(4)?,
            })
        })?;
        rows.collect()
    })?;
    steps.sort_by_key(|s| STEPS.iter().position(|x| *x == s.step).unwrap_or(99));
    Ok(steps)
}

pub fn step_status(db: &Db, project_id: &str, step: &str) -> AppResult<String> {
    Ok(db
        .with(|c| {
            c.query_row(
                "SELECT status FROM project_steps WHERE project_id = ?1 AND step = ?2",
                params![project_id, step],
                |r| r.get::<_, String>(0),
            )
            .optional()
        })?
        .unwrap_or_else(|| "pending".into()))
}

pub fn set_step(db: &Db, project_id: &str, step: &str, status: &str, progress: f64, message: Option<&str>) -> AppResult<()> {
    db.with(|c| {
        c.execute(
            "INSERT INTO project_steps (project_id, step, status, progress, message, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(project_id, step) DO UPDATE SET status = excluded.status, progress = excluded.progress,
               message = excluded.message, updated_at = excluded.updated_at",
            params![project_id, step, status, progress, message, now()],
        )
    })?;
    Ok(())
}

/// Remet à « pending » l'étape donnée et toutes les suivantes.
pub fn reset_steps_from(db: &Db, project_id: &str, from: &str) -> AppResult<()> {
    let start = STEPS.iter().position(|s| *s == from).unwrap_or(0);
    for step in &STEPS[start..] {
        set_step(db, project_id, step, "pending", 0.0, None)?;
    }
    Ok(())
}

// ───────────────────────────── Scènes ─────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Scene {
    pub idx: i64,
    pub narration: String,
    pub visual_prompt: String,
    pub search_query: String,
    pub on_screen_text: String,
    pub audio_path: Option<String>,
    pub audio_duration: Option<f64>,
    #[serde(skip_serializing)]
    pub alignment_json: Option<String>,
    pub visual_path: Option<String>,
    pub visual_kind: Option<String>,
    pub voice_account: Option<String>,
    pub status: String,
    pub error: Option<String>,
}

fn row_scene(r: &Row) -> rusqlite::Result<Scene> {
    Ok(Scene {
        idx: r.get("idx")?,
        narration: r.get("narration")?,
        visual_prompt: r.get("visual_prompt")?,
        search_query: r.get("search_query")?,
        on_screen_text: r.get("on_screen_text")?,
        audio_path: r.get("audio_path")?,
        audio_duration: r.get("audio_duration")?,
        alignment_json: r.get("alignment_json")?,
        visual_path: r.get("visual_path")?,
        visual_kind: r.get("visual_kind")?,
        voice_account: r.get("voice_account")?,
        status: r.get("status")?,
        error: r.get("error")?,
    })
}

pub fn list_scenes(db: &Db, project_id: &str) -> AppResult<Vec<Scene>> {
    db.with(|c| {
        let mut st = c.prepare("SELECT * FROM scenes WHERE project_id = ?1 ORDER BY idx")?;
        let rows = st.query_map(params![project_id], row_scene)?;
        rows.collect()
    })
}

/// Remplace toutes les scènes (nouveau script). Les médias existants sont conservés si le texte n'a pas changé.
pub fn replace_scenes(db: &Db, project_id: &str, scenes: &[Scene]) -> AppResult<()> {
    let old = list_scenes(db, project_id)?;
    db.with(|c| {
        c.execute("DELETE FROM scenes WHERE project_id = ?1", params![project_id])?;
        for (i, s) in scenes.iter().enumerate() {
            let prev = old.get(i);
            let keep_audio = prev.map(|p| p.narration.trim() == s.narration.trim()).unwrap_or(false);
            let keep_visual = prev
                .map(|p| p.visual_prompt.trim() == s.visual_prompt.trim() && p.search_query.trim() == s.search_query.trim())
                .unwrap_or(false);
            let (audio_path, audio_duration, alignment, account) = match (keep_audio, prev) {
                (true, Some(p)) => (p.audio_path.clone(), p.audio_duration, p.alignment_json.clone(), p.voice_account.clone()),
                _ => (None, None, None, None),
            };
            let (visual_path, visual_kind) = match (keep_visual, prev) {
                (true, Some(p)) => (p.visual_path.clone(), p.visual_kind.clone()),
                _ => (None, None),
            };
            c.execute(
                "INSERT INTO scenes (project_id, idx, narration, visual_prompt, search_query, on_screen_text,
                   audio_path, audio_duration, alignment_json, visual_path, visual_kind, voice_account, status)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, 'pending')",
                params![
                    project_id,
                    i as i64,
                    s.narration.trim(),
                    s.visual_prompt.trim(),
                    s.search_query.trim(),
                    s.on_screen_text.trim(),
                    audio_path,
                    audio_duration,
                    alignment,
                    visual_path,
                    visual_kind,
                    account
                ],
            )?;
        }
        Ok(())
    })
}

pub fn set_scene_voice(
    db: &Db,
    project_id: &str,
    idx: i64,
    audio_path: &str,
    duration: f64,
    alignment_json: &str,
    account: &str,
) -> AppResult<()> {
    db.with(|c| {
        c.execute(
            "UPDATE scenes SET audio_path = ?3, audio_duration = ?4, alignment_json = ?5, voice_account = ?6, error = NULL
             WHERE project_id = ?1 AND idx = ?2",
            params![project_id, idx, audio_path, duration, alignment_json, account],
        )
    })?;
    Ok(())
}

pub fn set_scene_visual(db: &Db, project_id: &str, idx: i64, path: &str, kind: &str) -> AppResult<()> {
    db.with(|c| {
        c.execute(
            "UPDATE scenes SET visual_path = ?3, visual_kind = ?4, error = NULL WHERE project_id = ?1 AND idx = ?2",
            params![project_id, idx, path, kind],
        )
    })?;
    Ok(())
}

pub fn set_scene_state(db: &Db, project_id: &str, idx: i64, status: &str, error: Option<&str>) -> AppResult<()> {
    db.with(|c| {
        c.execute(
            "UPDATE scenes SET status = ?3, error = ?4 WHERE project_id = ?1 AND idx = ?2",
            params![project_id, idx, status, error],
        )
    })?;
    Ok(())
}

pub fn clear_scene_audio(db: &Db, project_id: &str, idx: i64) -> AppResult<()> {
    db.with(|c| {
        c.execute(
            "UPDATE scenes SET audio_path = NULL, audio_duration = NULL, alignment_json = NULL, voice_account = NULL
             WHERE project_id = ?1 AND idx = ?2",
            params![project_id, idx],
        )
    })?;
    Ok(())
}

pub fn clear_scene_visual(db: &Db, project_id: &str, idx: i64) -> AppResult<()> {
    db.with(|c| {
        c.execute(
            "UPDATE scenes SET visual_path = NULL, visual_kind = NULL WHERE project_id = ?1 AND idx = ?2",
            params![project_id, idx],
        )
    })?;
    Ok(())
}

// ───────────────────────────── Journal ─────────────────────────────

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LogLine {
    pub id: i64,
    pub ts: i64,
    pub level: String,
    pub message: String,
}

pub fn add_log(db: &Db, project_id: &str, level: &str, message: &str) -> AppResult<()> {
    db.with(|c| {
        c.execute(
            "INSERT INTO project_logs (project_id, ts, level, message) VALUES (?1, ?2, ?3, ?4)",
            params![project_id, now(), level, message],
        )
    })?;
    Ok(())
}

pub fn list_logs(db: &Db, project_id: &str, limit: i64) -> AppResult<Vec<LogLine>> {
    let mut lines: Vec<LogLine> = db.with(|c| {
        let mut st = c.prepare(
            "SELECT id, ts, level, message FROM project_logs WHERE project_id = ?1 ORDER BY id DESC LIMIT ?2",
        )?;
        let rows = st.query_map(params![project_id, limit], |r| {
            Ok(LogLine { id: r.get(0)?, ts: r.get(1)?, level: r.get(2)?, message: r.get(3)? })
        })?;
        rows.collect()
    })?;
    lines.reverse();
    Ok(lines)
}

// ───────────────────────────── ElevenLabs ─────────────────────────────

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ElevenAccount {
    pub id: String,
    pub label: String,
    pub email: String,
    pub priority: i64,
    pub enabled: bool,
    /// unknown | ok | exhausted | blocked | invalid | error
    pub status: String,
    pub tier: Option<String>,
    pub character_count: i64,
    pub character_limit: i64,
    pub reset_at: Option<i64>,
    pub last_error: Option<String>,
    pub last_checked_at: Option<i64>,
    pub created_at: i64,
}

impl ElevenAccount {
    pub fn remaining(&self) -> i64 {
        (self.character_limit - self.character_count).max(0)
    }
}

fn row_eleven(r: &Row) -> rusqlite::Result<ElevenAccount> {
    Ok(ElevenAccount {
        id: r.get("id")?,
        label: r.get("label")?,
        email: r.get("email")?,
        priority: r.get("priority")?,
        enabled: r.get::<_, i64>("enabled")? != 0,
        status: r.get("status")?,
        tier: r.get("tier")?,
        character_count: r.get("character_count")?,
        character_limit: r.get("character_limit")?,
        reset_at: r.get("reset_at")?,
        last_error: r.get("last_error")?,
        last_checked_at: r.get("last_checked_at")?,
        created_at: r.get("created_at")?,
    })
}

pub fn list_eleven(db: &Db) -> AppResult<Vec<ElevenAccount>> {
    db.with(|c| {
        let mut st = c.prepare("SELECT * FROM eleven_accounts ORDER BY priority, created_at")?;
        let rows = st.query_map([], row_eleven)?;
        rows.collect()
    })
}

pub fn get_eleven(db: &Db, id: &str) -> AppResult<Option<ElevenAccount>> {
    db.with(|c| c.query_row("SELECT * FROM eleven_accounts WHERE id = ?1", params![id], row_eleven).optional())
}

pub fn insert_eleven(db: &Db, id: &str, label: &str, email: &str) -> AppResult<()> {
    db.with(|c| {
        let next: i64 = c.query_row("SELECT COALESCE(MAX(priority), -1) + 1 FROM eleven_accounts", [], |r| r.get(0))?;
        c.execute(
            "INSERT INTO eleven_accounts (id, label, email, priority, enabled, status, created_at) VALUES (?1, ?2, ?3, ?4, 1, 'unknown', ?5)",
            params![id, label, email, next, now()],
        )
    })?;
    Ok(())
}

pub fn update_eleven_meta(db: &Db, id: &str, label: &str, email: &str, enabled: bool) -> AppResult<()> {
    db.with(|c| {
        c.execute(
            "UPDATE eleven_accounts SET label = ?2, email = ?3, enabled = ?4 WHERE id = ?1",
            params![id, label, email, enabled as i64],
        )
    })?;
    Ok(())
}

pub fn update_eleven_usage(
    db: &Db,
    id: &str,
    status: &str,
    tier: Option<&str>,
    count: i64,
    limit: i64,
    reset_at: Option<i64>,
) -> AppResult<()> {
    db.with(|c| {
        c.execute(
            "UPDATE eleven_accounts SET status = ?2, tier = ?3, character_count = ?4, character_limit = ?5,
               reset_at = ?6, last_error = NULL, last_checked_at = ?7 WHERE id = ?1",
            params![id, status, tier, count, limit, reset_at, now()],
        )
    })?;
    Ok(())
}

pub fn set_eleven_status(db: &Db, id: &str, status: &str, error: Option<&str>) -> AppResult<()> {
    db.with(|c| {
        c.execute(
            "UPDATE eleven_accounts SET status = ?2, last_error = ?3, last_checked_at = ?4 WHERE id = ?1",
            params![id, status, error, now()],
        )
    })?;
    Ok(())
}

pub fn add_eleven_usage(db: &Db, id: &str, chars: i64) -> AppResult<()> {
    db.with(|c| {
        c.execute(
            "UPDATE eleven_accounts SET character_count = character_count + ?2, status = 'ok' WHERE id = ?1",
            params![id, chars],
        )
    })?;
    Ok(())
}

pub fn reorder_eleven(db: &Db, ids: &[String]) -> AppResult<()> {
    db.with(|c| {
        for (i, id) in ids.iter().enumerate() {
            c.execute("UPDATE eleven_accounts SET priority = ?2 WHERE id = ?1", params![id, i as i64])?;
        }
        Ok(())
    })
}

pub fn delete_eleven(db: &Db, id: &str) -> AppResult<()> {
    db.with(|c| c.execute("DELETE FROM eleven_accounts WHERE id = ?1", params![id]))?;
    Ok(())
}

// ───────────────────────────── Comptes sociaux ─────────────────────────────

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SocialAccount {
    pub id: String,
    /// youtube | tiktok | instagram
    pub platform: String,
    pub display_name: String,
    pub external_id: String,
    pub meta: Value,
    pub token_expires_at: Option<i64>,
    /// ok | expired | error
    pub status: String,
    pub created_at: i64,
}

fn row_social(r: &Row) -> rusqlite::Result<SocialAccount> {
    let meta: String = r.get("meta_json")?;
    Ok(SocialAccount {
        id: r.get("id")?,
        platform: r.get("platform")?,
        display_name: r.get("display_name")?,
        external_id: r.get("external_id")?,
        meta: serde_json::from_str(&meta).unwrap_or(Value::Null),
        token_expires_at: r.get("token_expires_at")?,
        status: r.get("status")?,
        created_at: r.get("created_at")?,
    })
}

pub fn list_social(db: &Db) -> AppResult<Vec<SocialAccount>> {
    db.with(|c| {
        let mut st = c.prepare("SELECT * FROM social_accounts ORDER BY platform, created_at")?;
        let rows = st.query_map([], row_social)?;
        rows.collect()
    })
}

pub fn get_social(db: &Db, id: &str) -> AppResult<SocialAccount> {
    db.with(|c| c.query_row("SELECT * FROM social_accounts WHERE id = ?1", params![id], row_social).optional())?
        .ok_or_else(|| AppError::Msg("Compte social introuvable".into()))
}

pub fn find_social(db: &Db, platform: &str, external_id: &str) -> AppResult<Option<SocialAccount>> {
    db.with(|c| {
        c.query_row(
            "SELECT * FROM social_accounts WHERE platform = ?1 AND external_id = ?2",
            params![platform, external_id],
            row_social,
        )
        .optional()
    })
}

pub fn upsert_social(db: &Db, a: &SocialAccount) -> AppResult<()> {
    let meta = serde_json::to_string(&a.meta)?;
    db.with(|c| {
        c.execute(
            "INSERT INTO social_accounts (id, platform, display_name, external_id, meta_json, token_expires_at, status, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
             ON CONFLICT(id) DO UPDATE SET display_name = excluded.display_name, external_id = excluded.external_id,
               meta_json = excluded.meta_json, token_expires_at = excluded.token_expires_at, status = excluded.status",
            params![a.id, a.platform, a.display_name, a.external_id, meta, a.token_expires_at, a.status, a.created_at],
        )
    })?;
    Ok(())
}

pub fn set_social_token_state(db: &Db, id: &str, expires_at: Option<i64>, status: &str) -> AppResult<()> {
    db.with(|c| {
        c.execute(
            "UPDATE social_accounts SET token_expires_at = ?2, status = ?3 WHERE id = ?1",
            params![id, expires_at, status],
        )
    })?;
    Ok(())
}

pub fn delete_social(db: &Db, id: &str) -> AppResult<()> {
    db.with(|c| c.execute("DELETE FROM social_accounts WHERE id = ?1", params![id]))?;
    Ok(())
}

// ───────────────────────────── Publications ─────────────────────────────

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Post {
    pub id: String,
    pub project_id: String,
    pub project_title: String,
    pub thumbnail_path: Option<String>,
    pub account_id: String,
    pub account_name: String,
    pub platform: String,
    pub title: String,
    pub caption: String,
    pub hashtags: Vec<String>,
    pub options: Value,
    pub scheduled_at: i64,
    /// scheduled | uploading | processing | published | platform_scheduled | failed | cancelled
    pub status: String,
    pub external_id: Option<String>,
    pub external_url: Option<String>,
    pub error: Option<String>,
    pub attempts: i64,
    pub created_at: i64,
    pub updated_at: i64,
}

const POST_SELECT: &str = "SELECT p.*, pr.title AS project_title, pr.thumbnail_path AS thumbnail_path,
    COALESCE(a.display_name, '?') AS account_name
    FROM posts p
    LEFT JOIN projects pr ON pr.id = p.project_id
    LEFT JOIN social_accounts a ON a.id = p.account_id";

fn row_post(r: &Row) -> rusqlite::Result<Post> {
    let tags: String = r.get("hashtags_json")?;
    let opts: String = r.get("options_json")?;
    Ok(Post {
        id: r.get("id")?,
        project_id: r.get("project_id")?,
        project_title: r.get::<_, Option<String>>("project_title")?.unwrap_or_default(),
        thumbnail_path: r.get("thumbnail_path")?,
        account_id: r.get("account_id")?,
        account_name: r.get("account_name")?,
        platform: r.get("platform")?,
        title: r.get("title")?,
        caption: r.get("caption")?,
        hashtags: serde_json::from_str(&tags).unwrap_or_default(),
        options: serde_json::from_str(&opts).unwrap_or(Value::Null),
        scheduled_at: r.get("scheduled_at")?,
        status: r.get("status")?,
        external_id: r.get("external_id")?,
        external_url: r.get("external_url")?,
        error: r.get("error")?,
        attempts: r.get("attempts")?,
        created_at: r.get("created_at")?,
        updated_at: r.get("updated_at")?,
    })
}

pub struct NewPost<'a> {
    pub id: &'a str,
    pub project_id: &'a str,
    pub account_id: &'a str,
    pub platform: &'a str,
    pub title: &'a str,
    pub caption: &'a str,
    pub hashtags: &'a [String],
    pub options: &'a Value,
    pub scheduled_at: i64,
}

pub fn insert_post(db: &Db, p: NewPost) -> AppResult<()> {
    let tags = serde_json::to_string(p.hashtags)?;
    let opts = serde_json::to_string(p.options)?;
    let ts = now();
    db.with(|c| {
        c.execute(
            "INSERT INTO posts (id, project_id, account_id, platform, title, caption, hashtags_json, options_json,
               scheduled_at, status, attempts, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, 'scheduled', 0, ?10, ?10)",
            params![p.id, p.project_id, p.account_id, p.platform, p.title, p.caption, tags, opts, p.scheduled_at, ts],
        )
    })?;
    Ok(())
}

pub fn list_posts(db: &Db) -> AppResult<Vec<Post>> {
    db.with(|c| {
        let mut st = c.prepare(&format!("{POST_SELECT} ORDER BY p.scheduled_at DESC LIMIT 500"))?;
        let rows = st.query_map([], row_post)?;
        rows.collect()
    })
}

pub fn posts_for_project(db: &Db, project_id: &str) -> AppResult<Vec<Post>> {
    db.with(|c| {
        let mut st = c.prepare(&format!("{POST_SELECT} WHERE p.project_id = ?1 ORDER BY p.scheduled_at DESC"))?;
        let rows = st.query_map(params![project_id], row_post)?;
        rows.collect()
    })
}

pub fn get_post(db: &Db, id: &str) -> AppResult<Post> {
    db.with(|c| c.query_row(&format!("{POST_SELECT} WHERE p.id = ?1"), params![id], row_post).optional())?
        .ok_or_else(|| AppError::Msg("Publication introuvable".into()))
}

/// Publications prêtes à partir : date atteinte, ou YouTube avec programmation native (envoi immédiat).
pub fn due_posts(db: &Db, ts: i64) -> AppResult<Vec<Post>> {
    db.with(|c| {
        let mut st = c.prepare(&format!(
            "{POST_SELECT} WHERE p.status = 'scheduled' AND (p.scheduled_at <= ?1 OR
               (p.platform = 'youtube' AND json_extract(p.options_json, '$.nativeSchedule') = 1))
             ORDER BY p.scheduled_at ASC"
        ))?;
        let rows = st.query_map(params![ts], row_post)?;
        rows.collect()
    })
}

pub fn set_post_status(
    db: &Db,
    id: &str,
    status: &str,
    error: Option<&str>,
    external_id: Option<&str>,
    external_url: Option<&str>,
) -> AppResult<()> {
    db.with(|c| {
        c.execute(
            "UPDATE posts SET status = ?2, error = ?3, external_id = COALESCE(?4, external_id),
               external_url = COALESCE(?5, external_url), updated_at = ?6 WHERE id = ?1",
            params![id, status, error, external_id, external_url, now()],
        )
    })?;
    Ok(())
}

pub fn bump_post_attempts(db: &Db, id: &str) -> AppResult<()> {
    db.with(|c| c.execute("UPDATE posts SET attempts = attempts + 1 WHERE id = ?1", params![id]))?;
    Ok(())
}

pub fn reschedule_post(db: &Db, id: &str, ts: i64) -> AppResult<()> {
    db.with(|c| {
        c.execute(
            "UPDATE posts SET status = 'scheduled', scheduled_at = ?2, error = NULL, updated_at = ?3 WHERE id = ?1",
            params![id, ts, now()],
        )
    })?;
    Ok(())
}

pub fn delete_post(db: &Db, id: &str) -> AppResult<()> {
    db.with(|c| c.execute("DELETE FROM posts WHERE id = ?1", params![id]))?;
    Ok(())
}

/// Au démarrage : une publication restée « en cours » (application fermée pendant l'envoi) repasse en échec.
pub fn recover_interrupted_posts(db: &Db) -> AppResult<()> {
    db.with(|c| {
        c.execute(
            "UPDATE posts SET status = 'failed', error = 'Envoi interrompu (application fermée). Clique sur « Réessayer ».'
             WHERE status = 'uploading'",
            [],
        )
    })?;
    Ok(())
}

/// Publications envoyées mais encore en traitement chez la plateforme (vérifiées périodiquement).
pub fn processing_posts(db: &Db) -> AppResult<Vec<Post>> {
    db.with(|c| {
        let mut st = c.prepare(&format!("{POST_SELECT} WHERE p.status = 'processing' ORDER BY p.updated_at ASC"))?;
        let rows = st.query_map([], row_post)?;
        rows.collect()
    })
}

pub fn update_post_content(
    db: &Db,
    id: &str,
    title: &str,
    caption: &str,
    hashtags: &[String],
    options: &Value,
    scheduled_at: i64,
) -> AppResult<()> {
    let tags = serde_json::to_string(hashtags)?;
    let opts = serde_json::to_string(options)?;
    db.with(|c| {
        c.execute(
            "UPDATE posts SET title = ?2, caption = ?3, hashtags_json = ?4, options_json = ?5, scheduled_at = ?6,
               status = 'scheduled', error = NULL, updated_at = ?7 WHERE id = ?1",
            params![id, title, caption, tags, opts, scheduled_at, now()],
        )
    })?;
    Ok(())
}

pub fn recover_interrupted_projects(db: &Db) -> AppResult<()> {
    db.with(|c| {
        c.execute(
            "UPDATE projects SET status = 'error', error = 'Génération interrompue (application fermée). Relance-la.'
             WHERE status IN ('running', 'queued')",
            [],
        )?;
        c.execute("UPDATE project_steps SET status = 'error', message = 'Interrompu' WHERE status = 'running'", [])
    })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn project_lifecycle_and_scene_reuse() {
        let db = Db::memory().unwrap();
        let cfg = ProjectConfig::default();
        insert_project(&db, NewProject { id: "p1", style_id: None, title: "T", topic: "sujet", config: &cfg, dir: "/tmp/x" }).unwrap();
        assert_eq!(get_steps(&db, "p1").unwrap().len(), STEPS.len());
        let scenes = vec![
            Scene { narration: "Bonjour".into(), visual_prompt: "a cat".into(), ..Default::default() },
            Scene { narration: "Salut".into(), visual_prompt: "a dog".into(), ..Default::default() },
        ];
        replace_scenes(&db, "p1", &scenes).unwrap();
        set_scene_voice(&db, "p1", 0, "a.wav", 1.5, "{}", "acc").unwrap();
        set_scene_visual(&db, "p1", 0, "a.png", "image").unwrap();
        // On modifie seulement le visuel de la scène 0 : l'audio doit être conservé.
        let edited = vec![
            Scene { narration: "Bonjour".into(), visual_prompt: "a tiger".into(), ..Default::default() },
            scenes[1].clone(),
        ];
        replace_scenes(&db, "p1", &edited).unwrap();
        let s = list_scenes(&db, "p1").unwrap();
        assert_eq!(s[0].audio_path.as_deref(), Some("a.wav"));
        assert!(s[0].visual_path.is_none());
        delete_project(&db, "p1").unwrap();
        assert!(list_scenes(&db, "p1").unwrap().is_empty());
    }

    #[test]
    fn chat_messages_and_video_approval() {
        let db = Db::memory().unwrap();
        let cfg = ProjectConfig::default();
        insert_project(&db, NewProject { id: "p1", style_id: None, title: "T", topic: "sujet", config: &cfg, dir: "/tmp/x" }).unwrap();
        let att = vec![Attachment { path: "/a.png".into(), kind: "image".into(), name: "a.png".into() }];
        add_chat_message(&db, "p1", "user", "Une vidéo sur les chats", &att, None).unwrap();
        let plan = serde_json::json!({"title": "Chats"});
        let id = add_chat_message(&db, "p1", "assistant", "Voici un plan", &[], Some(&plan)).unwrap();
        set_chat_plan(&db, id, &serde_json::json!({"title": "Chats !"})).unwrap();
        let msgs = list_chat_messages(&db, "p1").unwrap();
        assert_eq!(msgs.len(), 2);
        assert_eq!(msgs[0].attachments, att);
        assert_eq!(msgs[1].plan.as_ref().unwrap()["title"], "Chats !");
        assert!(get_project(&db, "p1").unwrap().video_approved_at.is_none());
        set_video_approved(&db, "p1", true).unwrap();
        assert!(get_project(&db, "p1").unwrap().video_approved_at.is_some());
        set_video_approved(&db, "p1", false).unwrap();
        assert!(get_project(&db, "p1").unwrap().video_approved_at.is_none());
        delete_project(&db, "p1").unwrap();
        assert!(list_chat_messages(&db, "p1").unwrap().is_empty());
    }

    #[test]
    fn eleven_accounts_order() {
        let db = Db::memory().unwrap();
        insert_eleven(&db, "a", "A", "").unwrap();
        insert_eleven(&db, "b", "B", "").unwrap();
        reorder_eleven(&db, &["b".into(), "a".into()]).unwrap();
        let l = list_eleven(&db).unwrap();
        assert_eq!(l[0].id, "b");
    }
}
