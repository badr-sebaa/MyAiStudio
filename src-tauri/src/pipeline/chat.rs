//! Chat du Studio : l'utilisateur décrit sa vidéo (texte + médias d'exemple), l'IA répond et
//! propose un plan complet (scènes, titre, description, hashtags) qui devient le script du projet.
//! La description et les hashtags sont donc générés automatiquement à chaque plan.

use super::analysis::{reference_parts, RefInput};
use super::script::{normalize_hashtags, parse_script};
use crate::bail;
use crate::error::{AppError, AppResult};
use crate::models::{self, Attachment, Metadata, NewProject, Project, Scene};
use crate::prompts;
use crate::providers::{llm, LlmRequest, Part};
use crate::settings::ProjectConfig;
use crate::state::Core;
use crate::util::{ext_of, extract_json, is_audio_ext, is_image_ext, is_video_ext, new_id, short, slugify, truncate};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub const FORMATS: &[&str] = &["9:16", "16:9", "1:1"];

/// Au-delà, un média joint est utilisé à son emplacement d'origine au lieu d'être copié.
const MAX_COPY_BYTES: u64 = 500 * 1024 * 1024;
/// Nombre de messages précédents redonnés à l'IA.
const HISTORY: usize = 16;

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct PlanScene {
    pub narration: String,
    pub visual_prompt: String,
    pub search_query: String,
    pub on_screen_text: String,
}

/// Plan de vidéo proposé par l'IA, tel qu'il est affiché dans le chat.
#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Plan {
    pub title: String,
    pub description: String,
    pub hashtags: Vec<String>,
    pub format: String,
    pub duration: u32,
    pub language: String,
    /// Résumé du style des médias d'exemple (redonné à l'IA aux messages suivants).
    pub style: String,
    pub scenes: Vec<PlanScene>,
}

pub fn format_label(format: &str) -> &'static str {
    match format {
        "16:9" => "horizontal 16:9 (YouTube classique)",
        "1:1" => "carré 1:1",
        _ => "vertical 9:16 (TikTok, YouTube Shorts, Instagram Reels)",
    }
}

/// Dossier d'un nouveau projet : <sortie>/<date>_<sujet>_<id court>.
pub fn project_dir(core: &Core, topic: &str, id: &str) -> AppResult<String> {
    let date = chrono::Local::now().format("%Y-%m-%d");
    let mut slug = slugify(topic);
    if slug.is_empty() {
        slug = "video".into();
    }
    let dir = core.output_dir().join(format!("{date}_{slug}_{}", short(id)));
    std::fs::create_dir_all(dir.join("scenes"))?;
    Ok(dir.to_string_lossy().into())
}

/// Nouveau projet vide pour une conversation (réglages actuels, sans relecture du script).
pub fn create_project(core: &Core, first_message: &str) -> AppResult<Project> {
    let settings = core.settings();
    let cfg = ProjectConfig::resolve(&settings, None, None, String::new(), false);
    let id = new_id();
    let first_line = first_message.lines().find(|l| !l.trim().is_empty()).unwrap_or("").trim();
    let topic = if first_line.is_empty() { "Nouvelle vidéo".to_string() } else { truncate(first_line, 200) };
    let dir = project_dir(core, &topic, &id)?;
    models::insert_project(
        &core.db,
        NewProject { id: &id, style_id: None, title: "Nouvelle vidéo", topic: &topic, config: &cfg, dir: &dir },
    )?;
    models::get_project(&core.db, &id)
}

/// Type de média d'après l'extension.
pub fn media_kind(path: &Path) -> Option<&'static str> {
    let ext = ext_of(path);
    if is_video_ext(&ext) {
        Some("video")
    } else if is_image_ext(&ext) {
        Some("image")
    } else if is_audio_ext(&ext) {
        Some("audio")
    } else if matches!(ext.as_str(), "txt" | "md") {
        Some("text")
    } else {
        None
    }
}

/// Vérifie les fichiers joints (avant tout appel à l'IA).
pub fn check_attachments(paths: &[String]) -> AppResult<()> {
    for p in paths {
        let path = Path::new(p);
        if !path.is_file() {
            bail!("Fichier introuvable : {p}");
        }
        if media_kind(path).is_none() {
            bail!(
                "Format non pris en charge : {}. Joins des vidéos, des images, de l'audio ou du texte (.txt, .md).",
                path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| p.clone())
            );
        }
    }
    Ok(())
}

/// Copie les médias joints dans le dossier du projet (aperçu garanti même si l'original est déplacé).
fn import_attachments(project: &Project, paths: &[String]) -> AppResult<Vec<Attachment>> {
    let dir = Path::new(&project.dir).join("medias");
    let mut out = Vec::new();
    for p in paths {
        let src = Path::new(p);
        let kind = media_kind(src).ok_or_else(|| AppError::Msg(format!("Format non pris en charge : {p}")))?;
        let name = src.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "media".into());
        let size = std::fs::metadata(src).map(|m| m.len()).unwrap_or(0);
        let path = if size <= MAX_COPY_BYTES {
            std::fs::create_dir_all(&dir)?;
            let dest = unique_path(&dir, &name);
            std::fs::copy(src, &dest)?;
            dest
        } else {
            src.to_path_buf()
        };
        out.push(Attachment { path: path.to_string_lossy().into(), kind: kind.into(), name });
    }
    Ok(out)
}

fn unique_path(dir: &Path, name: &str) -> PathBuf {
    let first = dir.join(name);
    if !first.exists() {
        return first;
    }
    let stem = Path::new(name).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "media".into());
    let ext = Path::new(name).extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
    (2..).map(|i| dir.join(format!("{stem}-{i}{ext}"))).find(|p| !p.exists()).unwrap_or(first)
}

/// Plan courant du projet (source de vérité : scènes et métadonnées enregistrées).
pub fn current_plan(core: &Core, project: &Project) -> AppResult<Option<Plan>> {
    let scenes = models::list_scenes(&core.db, &project.id)?;
    if scenes.is_empty() {
        return Ok(None);
    }
    let meta = project.metadata.clone().unwrap_or_default();
    let cfg = &project.config;
    Ok(Some(Plan {
        title: if meta.title.is_empty() { project.title.clone() } else { meta.title },
        description: meta.description,
        hashtags: meta.hashtags,
        format: cfg.format.clone(),
        duration: cfg.duration_sec,
        language: cfg.language.clone(),
        style: cfg.instructions.clone(),
        scenes: scenes
            .into_iter()
            .map(|s| PlanScene {
                narration: s.narration,
                visual_prompt: s.visual_prompt,
                search_query: s.search_query,
                on_screen_text: s.on_screen_text,
            })
            .collect(),
    }))
}

fn as_u32(v: &Value) -> Option<u32> {
    v.as_u64()
        .map(|n| n as u32)
        .or_else(|| v.as_f64().map(|f| f.round() as u32))
        .or_else(|| v.as_str().and_then(|s| s.trim().trim_end_matches('s').trim().parse().ok()))
}

/// Lecture tolérante de la réponse de l'IA : message + plan éventuel.
pub fn parse_reply(v: &Value, cfg: &ProjectConfig, default_tags: &str) -> AppResult<(String, Option<Plan>)> {
    let reply = ["reply", "message", "answer", "response"]
        .iter()
        .find_map(|k| v[*k].as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    // Plan sous "plan", ou directement à la racine si le modèle l'a « aplati ».
    let plan_v = if v["plan"].is_object() {
        Some(&v["plan"])
    } else if v["scenes"].is_array() {
        Some(v)
    } else {
        None
    };
    let plan = match plan_v {
        Some(p) => match parse_script(p) {
            Ok((title, meta, scenes)) => {
                let format = p["format"].as_str().map(str::trim).filter(|f| FORMATS.contains(f)).unwrap_or(&cfg.format);
                let duration = as_u32(&p["duration"]).map(|d| d.clamp(10, 600)).unwrap_or(cfg.duration_sec);
                let language = p["language"].as_str().map(str::trim).filter(|l| !l.is_empty()).unwrap_or(&cfg.language);
                Some(Plan {
                    title: if title.is_empty() { "Vidéo sans titre".into() } else { truncate(&title, 100) },
                    description: meta.description,
                    hashtags: normalize_hashtags(&meta.hashtags, default_tags),
                    format: format.to_string(),
                    duration,
                    language: language.to_string(),
                    style: p["style"].as_str().unwrap_or("").trim().to_string(),
                    scenes: scenes
                        .into_iter()
                        .map(|s| PlanScene {
                            narration: s.narration,
                            visual_prompt: s.visual_prompt,
                            search_query: s.search_query,
                            on_screen_text: s.on_screen_text,
                        })
                        .collect(),
                })
            }
            Err(_) => None,
        },
        None => None,
    };
    let reply = match (reply.is_empty(), &plan) {
        (false, _) => reply,
        (true, Some(_)) => "Voici ma proposition. Dis-moi ce que tu veux changer, ou lance la vidéo.".into(),
        (true, None) => bail!("L'IA n'a rien répondu d'exploitable. Réessaie ou reformule ta demande."),
    };
    Ok((reply, plan))
}

/// Applique un plan au projet : configuration, scènes (médias conservés si inchangés), titre et métadonnées.
pub fn apply_plan(core: &Core, project: &Project, plan: &Plan) -> AppResult<()> {
    let db = &core.db;
    let mut cfg = project.config.clone();
    let format_changed = cfg.format != plan.format;
    cfg.format = plan.format.clone();
    cfg.duration_sec = plan.duration;
    cfg.language = plan.language.clone();
    if !plan.style.trim().is_empty() {
        cfg.instructions = plan.style.trim().to_string();
    }
    models::set_project_config(db, &project.id, &cfg)?;
    let scenes: Vec<Scene> = plan
        .scenes
        .iter()
        .enumerate()
        .map(|(i, s)| Scene {
            idx: i as i64,
            narration: s.narration.clone(),
            visual_prompt: s.visual_prompt.clone(),
            search_query: s.search_query.clone(),
            on_screen_text: s.on_screen_text.clone(),
            status: "pending".into(),
            ..Default::default()
        })
        .collect();
    models::replace_scenes(db, &project.id, &scenes)?;
    if format_changed {
        // Les visuels déjà générés ont le mauvais cadrage.
        for s in &scenes {
            models::clear_scene_visual(db, &project.id, s.idx)?;
        }
    }
    let meta = Metadata { title: plan.title.clone(), description: plan.description.clone(), hashtags: plan.hashtags.clone() };
    models::set_project_script(db, &project.id, &plan.title, &serde_json::to_string(plan)?, &meta)?;
    models::set_step(db, &project.id, "script", "done", 1.0, Some("Écrit dans le chat"))?;
    models::reset_steps_from(db, &project.id, "voice")?;
    // La vidéo existante ne correspond plus au plan : elle sera refaite puis approuvée à nouveau.
    models::set_project_approved(db, &project.id, false)?;
    if project.video_approved_at.is_some() {
        models::set_video_approved(db, &project.id, false)?;
    }
    if matches!(project.status.as_str(), "done" | "error" | "cancelled" | "review") {
        models::set_project_status(db, &project.id, "draft", None)?;
    }
    Ok(())
}

fn transcript(history: &[models::ChatMessage]) -> String {
    let start = history.len().saturating_sub(HISTORY);
    let mut out = String::new();
    for m in &history[start..] {
        let who = if m.role == "user" { "Utilisateur" } else { "Toi" };
        out.push_str(&format!("{who} : {}", truncate(m.content.trim(), 1500)));
        if !m.attachments.is_empty() {
            let names: Vec<&str> = m.attachments.iter().map(|a| a.name.as_str()).collect();
            out.push_str(&format!(" (médias joints : {})", names.join(", ")));
        }
        if let Some(title) = m.plan.as_ref().and_then(|p| p["title"].as_str()) {
            let n = m.plan.as_ref().and_then(|p| p["scenes"].as_array()).map(|a| a.len()).unwrap_or(0);
            out.push_str(&format!(" [plan proposé : « {title} », {n} scènes]"));
        }
        out.push_str("\n\n");
    }
    out
}

/// Demande à l'IA de répondre au message (avec l'historique, le plan actuel et les médias joints).
async fn ask(core: &Core, project: &Project, text: &str, attachments: &[Attachment]) -> AppResult<(String, Option<Plan>)> {
    let settings = core.settings();
    let (model, note) = llm::resolve(core, &settings.script)?;
    if let Some(n) = note {
        log::warn!("{n}");
    }
    let cfg = &project.config;
    let mut vars: HashMap<&str, String> = HashMap::new();
    vars.insert("language", cfg.language.clone());
    vars.insert("duration", cfg.duration_sec.to_string());
    vars.insert("word_budget", ((cfg.duration_sec as f64 * 2.5).round() as u32).to_string());
    vars.insert("format", format_label(&cfg.format).to_string());
    let system = prompts::render(&prompts::get(&core.db, "chat")?, &vars);

    let mut parts: Vec<Part> = Vec::new();
    let history = models::list_chat_messages(&core.db, &project.id)?;
    if !history.is_empty() {
        parts.push(Part::Text(format!("Conversation jusqu'ici :\n\n{}", transcript(&history))));
    }
    if let Some(plan) = current_plan(core, project)? {
        parts.push(Part::Text(format!("Plan actuel de la vidéo (JSON) :\n{}", serde_json::to_string_pretty(&plan)?)));
    } else if !cfg.instructions.trim().is_empty() {
        parts.push(Part::Text(format!("Style retenu jusqu'ici :\n{}", cfg.instructions.trim())));
    }
    let tmp = core.paths.tmp.join(format!("chat-{}", short(&new_id())));
    if !attachments.is_empty() {
        std::fs::create_dir_all(&tmp)?;
        // Les fichiers texte sont transmis par leur contenu, les autres médias par leur chemin.
        let values: Vec<String> = attachments
            .iter()
            .map(|a| match a.kind.as_str() {
                "text" => std::fs::read_to_string(&a.path).map(|t| truncate(&t, 20_000)).unwrap_or_default(),
                _ => a.path.clone(),
            })
            .collect();
        let refs: Vec<RefInput> =
            attachments.iter().zip(&values).map(|(a, v)| RefInput { kind: &a.kind, value: v, note: "" }).collect();
        let converted = reference_parts(core, &refs, model.provider == "gemini", &settings.transcription, &tmp).await;
        let (media, skipped) = match converted {
            Ok(v) => v,
            Err(e) => {
                let _ = std::fs::remove_dir_all(&tmp);
                return Err(e);
            }
        };
        parts.push(Part::Text("L'utilisateur joint ces médias d'exemple à son message :".into()));
        parts.extend(media);
        if !skipped.is_empty() {
            parts.push(Part::Text(format!("(Médias non exploitables : {})", skipped.join(", "))));
        }
    }
    let message = if text.trim().is_empty() { "(aucun texte : inspire-toi des médias joints)" } else { text.trim() };
    parts.push(Part::Text(format!("Nouveau message de l'utilisateur :\n{message}\n\nRéponds uniquement avec le JSON demandé.")));
    let req = LlmRequest { system, parts, json: true, max_tokens: 8000 };
    let raw = llm::generate(core, &model, &req).await;
    let _ = std::fs::remove_dir_all(&tmp);
    let v = extract_json(&raw?)?;
    parse_reply(&v, cfg, &settings.publishing.default_hashtags)
}

/// Envoie un message dans la conversation d'un projet (créé au premier message).
/// Rien n'est enregistré si l'IA échoue : le message peut être renvoyé tel quel.
pub async fn send(core: &Core, project_id: Option<String>, text: String, files: Vec<String>) -> AppResult<String> {
    let text = text.trim().to_string();
    if text.is_empty() && files.is_empty() {
        bail!("Écris un message ou joins un média.");
    }
    check_attachments(&files)?;
    let (project, created) = match project_id.filter(|id| !id.is_empty()) {
        Some(id) => (models::get_project(&core.db, &id)?, false),
        None => (create_project(core, &text)?, true),
    };
    if super::is_running(core, &project.id) {
        bail!("La vidéo est en cours de génération : attends la fin (ou annule-la) avant de modifier le plan.");
    }
    let result = async {
        let attachments = import_attachments(&project, &files)?;
        let (reply, plan) = ask(core, &project, &text, &attachments).await?;
        Ok::<_, AppError>((attachments, reply, plan))
    }
    .await;
    let (attachments, reply, plan) = match result {
        Ok(v) => v,
        Err(e) => {
            if created {
                let _ = models::delete_project(&core.db, &project.id);
                let _ = std::fs::remove_dir_all(&project.dir);
            }
            return Err(e);
        }
    };
    models::add_chat_message(&core.db, &project.id, "user", &text, &attachments, None)?;
    let plan_json = match &plan {
        Some(p) => {
            apply_plan(core, &project, p)?;
            Some(serde_json::to_value(p)?)
        }
        None => None,
    };
    models::add_chat_message(&core.db, &project.id, "assistant", &reply, &[], plan_json.as_ref())?;
    Ok(project.id)
}

// ───────────────────────────── Autre langue ─────────────────────────────

fn translate_prompt(from: &str, to: &str) -> String {
    format!(
        "Tu traduis le texte d'une vidéo courte pour les réseaux sociaux, de « {from} » vers « {to} ».\n\
         Tu reçois un JSON : titre, description, hashtags et, pour chaque scène, la narration (lue par une voix off) \
         et le texte affiché à l'écran.\n\
         Règles :\n\
         - Traduis naturellement, comme un créateur natif qui parle à son public : même ton, même énergie, \
           mêmes accroches. Adapte les expressions plutôt que de traduire mot à mot.\n\
         - Chaque narration doit durer à peu près le même temps à l'oral que l'original.\n\
         - Garde exactement le même nombre de scènes, dans le même ordre.\n\
         - Un texte à l'écran vide reste vide.\n\
         - Hashtags adaptés au public de cette langue (sans espace, avec #).\n\
         - Pas de Markdown, pas d'emojis ajoutés dans les narrations.\n\
         Réponds uniquement avec ce JSON :\n\
         {{\"title\": \"...\", \"description\": \"...\", \"hashtags\": [\"#...\"], \
         \"scenes\": [{{\"narration\": \"...\", \"on_screen_text\": \"...\"}}]}}"
    )
}

/// Traduction renvoyée par l'IA → plan de la nouvelle vidéo (mêmes scènes, mêmes visuels).
pub fn parse_translation(v: &Value, plan: &Plan, language: &str) -> AppResult<Plan> {
    let scenes = v["scenes"]
        .as_array()
        .ok_or_else(|| AppError::Msg("La traduction de l'IA est incomplète (scènes manquantes). Réessaie.".into()))?;
    if scenes.len() != plan.scenes.len() {
        bail!(
            "La traduction de l'IA n'a pas le même nombre de scènes ({} au lieu de {}). Réessaie.",
            scenes.len(),
            plan.scenes.len()
        );
    }
    let mut out = plan.clone();
    out.language = language.to_string();
    for (dst, src) in out.scenes.iter_mut().zip(scenes) {
        let narration = src["narration"].as_str().or_else(|| src.as_str()).unwrap_or("").trim();
        if narration.is_empty() {
            bail!("La traduction de l'IA a laissé une scène vide. Réessaie.");
        }
        dst.narration = narration.to_string();
        let on_screen = src["on_screen_text"].as_str().or_else(|| src["onScreenText"].as_str()).unwrap_or("").trim();
        if !dst.on_screen_text.trim().is_empty() && !on_screen.is_empty() {
            dst.on_screen_text = on_screen.to_string();
        }
    }
    if let Some(t) = v["title"].as_str().map(str::trim).filter(|t| !t.is_empty()) {
        out.title = truncate(t, 100);
    }
    if let Some(d) = v["description"].as_str().map(str::trim).filter(|d| !d.is_empty()) {
        out.description = d.to_string();
    }
    let tags: Vec<String> =
        v["hashtags"].as_array().map(|a| a.iter().filter_map(|t| t.as_str().map(String::from)).collect()).unwrap_or_default();
    if !tags.is_empty() {
        out.hashtags = normalize_hashtags(&tags, "");
    }
    Ok(out)
}

/// Version d'une vidéo dans une autre langue (nouvelle conversation) : l'IA traduit le texte,
/// les visuels sont repris, la voix et les sous-titres seront refaits dans la nouvelle langue.
pub async fn translate(core: &Core, source_id: &str, language: &str) -> AppResult<Project> {
    let language = language.trim();
    if language.is_empty() {
        bail!("Choisis une langue.");
    }
    let source = models::get_project(&core.db, source_id)?;
    let plan = current_plan(core, &source)?
        .ok_or_else(|| AppError::Msg("Cette vidéo n'a pas de texte à traduire.".into()))?;
    if plan.language.trim().eq_ignore_ascii_case(language) {
        bail!("Cette vidéo est déjà en {language}.");
    }
    let settings = core.settings();
    let (model, note) = llm::resolve(core, &settings.script)?;
    if let Some(n) = note {
        log::warn!("{n}");
    }
    let input = serde_json::json!({
        "title": plan.title,
        "description": plan.description,
        "hashtags": plan.hashtags,
        "scenes": plan.scenes.iter().map(|s| serde_json::json!({
            "narration": s.narration,
            "on_screen_text": s.on_screen_text,
        })).collect::<Vec<_>>(),
    });
    let req = LlmRequest {
        system: translate_prompt(&plan.language, language),
        parts: vec![Part::Text(serde_json::to_string_pretty(&input)?)],
        json: true,
        max_tokens: 8000,
    };
    let raw = llm::generate(core, &model, &req).await?;
    let translated = parse_translation(&extract_json(&raw)?, &plan, language)?;

    let db = &core.db;
    let id = new_id();
    let dir = project_dir(core, &translated.title, &id)?;
    let mut cfg = ProjectConfig::resolve(&settings, None, None, source.config.instructions.clone(), false);
    cfg.format = source.config.format.clone();
    cfg.duration_sec = source.config.duration_sec;
    cfg.language = language.to_string();
    models::insert_project(
        db,
        NewProject {
            id: &id,
            style_id: source.style_id.as_deref(),
            title: &translated.title,
            topic: &translated.title,
            config: &cfg,
            dir: &dir,
        },
    )?;
    let project = models::get_project(db, &id)?;
    models::add_chat_message(db, &id, "user", &format!("Version en {language} de « {} »", plan.title), &[], None)?;
    let reply = format!(
        "Voici la version en {language} : le texte est traduit et les visuels sont repris. \
         La voix et les sous-titres sont refaits dans cette langue."
    );
    models::add_chat_message(db, &id, "assistant", &reply, &[], Some(&serde_json::to_value(&translated)?))?;
    apply_plan(core, &project, &translated)?;
    // Les visuels sont copiés : chaque vidéo garde ses propres fichiers.
    let scenes_dir = Path::new(&dir).join("scenes");
    for s in models::list_scenes(db, source_id)? {
        let (Some(path), Some(kind)) = (s.visual_path.as_deref(), s.visual_kind.as_deref()) else { continue };
        let src = Path::new(path);
        if !src.is_file() {
            continue;
        }
        let dest = src.file_name().map(|n| scenes_dir.join(n)).filter(|d| std::fs::copy(src, d).is_ok());
        let used = dest.unwrap_or_else(|| src.to_path_buf());
        models::set_scene_visual(db, &id, s.idx, &used.to_string_lossy(), kind)?;
    }
    models::get_project(db, &id)
}

/// Nouvelle description et nouveaux hashtags ; le dernier plan affiché dans le chat est mis à jour.
pub async fn new_metadata(core: &Core, project_id: &str) -> AppResult<()> {
    let meta = super::script::regenerate_metadata(core, project_id).await?;
    let messages = models::list_chat_messages(&core.db, project_id)?;
    if let Some(m) = messages.iter().rev().find(|m| m.plan.is_some()) {
        let mut plan = m.plan.clone().unwrap_or_default();
        plan["description"] = Value::String(meta.description.clone());
        plan["hashtags"] = serde_json::to_value(&meta.hashtags)?;
        if !meta.title.is_empty() {
            plan["title"] = Value::String(meta.title.clone());
        }
        models::set_chat_plan(&core.db, m.id, &plan)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_reply_with_plan() {
        let cfg = ProjectConfig::default();
        let v = json!({
            "reply": "Voici un plan.",
            "plan": {
                "title": "Les chats",
                "description": "Tout sur les chats.",
                "hashtags": ["chats", "#Animaux"],
                "format": "16:9",
                "duration": "30 s",
                "language": "anglais",
                "style": "rythme rapide",
                "scenes": [{"narration": "Hello", "visual_prompt": "a cat"}, {"narration": "  "}]
            }
        });
        let (reply, plan) = parse_reply(&v, &cfg, "#shorts").unwrap();
        let plan = plan.unwrap();
        assert_eq!(reply, "Voici un plan.");
        assert_eq!(plan.format, "16:9");
        assert_eq!(plan.duration, 30);
        assert_eq!(plan.language, "anglais");
        assert_eq!(plan.scenes.len(), 1);
        assert_eq!(plan.hashtags, vec!["#chats", "#Animaux", "#shorts"]);
        assert_eq!(plan.style, "rythme rapide");
    }

    #[test]
    fn translation_keeps_scenes_and_visual_prompts() {
        let plan = Plan {
            title: "Les chats".into(),
            description: "Tout sur les chats.".into(),
            hashtags: vec!["#chats".into()],
            format: "9:16".into(),
            duration: 30,
            language: "français".into(),
            style: "rapide".into(),
            scenes: vec![
                PlanScene { narration: "Bonjour".into(), visual_prompt: "a cat".into(), on_screen_text: "Salut !".into(), ..Default::default() },
                PlanScene { narration: "Au revoir".into(), visual_prompt: "a dog".into(), ..Default::default() },
            ],
        };
        let v = json!({
            "title": "Cats",
            "hashtags": ["cats", "#CatLovers"],
            "scenes": [
                {"narration": " Hello ", "on_screen_text": "Hi!"},
                {"narration": "Goodbye", "on_screen_text": "Bye"}
            ]
        });
        let t = parse_translation(&v, &plan, "anglais").unwrap();
        assert_eq!(t.language, "anglais");
        assert_eq!(t.title, "Cats");
        // Description absente : on garde l'originale plutôt que rien.
        assert_eq!(t.description, "Tout sur les chats.");
        assert_eq!(t.hashtags, vec!["#cats", "#CatLovers"]);
        assert_eq!(t.scenes[0].narration, "Hello");
        assert_eq!(t.scenes[0].on_screen_text, "Hi!");
        assert_eq!(t.scenes[0].visual_prompt, "a cat");
        // Pas de texte à l'écran dans l'original : il reste vide.
        assert_eq!(t.scenes[1].on_screen_text, "");
        assert_eq!(t.format, "9:16");

        let short = json!({"scenes": [{"narration": "Hello"}]});
        assert!(parse_translation(&short, &plan, "anglais").unwrap_err().to_string().contains("même nombre"));
        let empty = json!({"scenes": [{"narration": "Hello"}, {"narration": "  "}]});
        assert!(parse_translation(&empty, &plan, "anglais").is_err());
    }

    #[test]
    fn question_without_plan_and_bad_values() {
        let cfg = ProjectConfig::default();
        let (reply, plan) = parse_reply(&json!({"reply": "Pour quel réseau ?", "plan": null}), &cfg, "").unwrap();
        assert_eq!(reply, "Pour quel réseau ?");
        assert!(plan.is_none());
        // Format inconnu et durée absente : on garde la configuration du projet.
        let v = json!({"scenes": [{"narration": "Salut"}], "format": "4:3"});
        let (reply, plan) = parse_reply(&v, &cfg, "").unwrap();
        let plan = plan.unwrap();
        assert!(!reply.is_empty());
        assert_eq!(plan.format, cfg.format);
        assert_eq!(plan.duration, cfg.duration_sec);
        assert!(parse_reply(&json!({}), &cfg, "").is_err());
    }

    #[test]
    fn transcript_mentions_media_and_plans() {
        let msgs = vec![
            models::ChatMessage {
                id: 1,
                project_id: "p".into(),
                role: "user".into(),
                content: "Une vidéo comme celle-ci".into(),
                attachments: vec![Attachment { path: "/x/a.mp4".into(), kind: "video".into(), name: "a.mp4".into() }],
                plan: None,
                created_at: 0,
            },
            models::ChatMessage {
                id: 2,
                project_id: "p".into(),
                role: "assistant".into(),
                content: "Voici".into(),
                attachments: vec![],
                plan: Some(json!({"title": "T", "scenes": [{}, {}]})),
                created_at: 0,
            },
        ];
        let t = transcript(&msgs);
        assert!(t.contains("médias joints : a.mp4"));
        assert!(t.contains("plan proposé : « T », 2 scènes"));
    }

    #[test]
    fn media_kinds() {
        assert_eq!(media_kind(Path::new("a.MP4")), Some("video"));
        assert_eq!(media_kind(Path::new("b.jpeg")), Some("image"));
        assert_eq!(media_kind(Path::new("c.md")), Some("text"));
        assert_eq!(media_kind(Path::new("d.pdf")), None);
    }
}
