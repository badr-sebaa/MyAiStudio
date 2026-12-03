//! Étape 1 : écriture du script (scènes + métadonnées) par le modèle choisi.

use super::Ctx;
use crate::bail;
use crate::error::{AppError, AppResult};
use crate::models::{self, Metadata, Project, Scene};
use crate::prompts;
use crate::providers::{llm, LlmRequest, Part};
use crate::state::Core;
use crate::util::extract_json;
use serde_json::Value;
use std::collections::HashMap;

fn format_label(format: &str) -> &'static str {
    match format {
        "16:9" => "horizontal 16:9 (YouTube classique)",
        "1:1" => "carré 1:1",
        _ => "vertical 9:16 (TikTok, YouTube Shorts, Instagram Reels)",
    }
}

fn style_block(core: &Core, project: &Project) -> String {
    let style = project.style_id.as_deref().and_then(|id| models::get_style(&core.db, id).ok().flatten());
    match style {
        Some(s) => {
            let mut b = format!("Style « {} »", s.name);
            if !s.description.trim().is_empty() {
                b.push_str(&format!(" — {}", s.description.trim()));
            }
            if !s.analysis.trim().is_empty() {
                b.push_str(&format!("\n\nGuide de style issu de l'analyse des vidéos de référence :\n{}", s.analysis.trim()));
            }
            if !s.instructions.trim().is_empty() {
                b.push_str(&format!("\n\nConsignes permanentes du style :\n{}", s.instructions.trim()));
            }
            b
        }
        None => "Aucun style imposé : propose un format dynamique, moderne et engageant.".into(),
    }
}

/// Normalise une liste de hashtags (#, sans espaces, sans doublons).
pub fn normalize_hashtags(raw: &[String], extra: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let candidates = raw.iter().cloned().chain(extra.split_whitespace().map(String::from));
    for tag in candidates {
        let cleaned: String = tag
            .trim()
            .trim_start_matches('#')
            .chars()
            .filter(|c| c.is_alphanumeric() || *c == '_')
            .collect();
        if cleaned.is_empty() {
            continue;
        }
        let t = format!("#{cleaned}");
        if !out.iter().any(|o| o.eq_ignore_ascii_case(&t)) {
            out.push(t);
        }
    }
    out
}

fn pick<'a>(v: &'a Value, keys: &[&str]) -> &'a str {
    keys.iter().find_map(|k| v[*k].as_str()).unwrap_or("")
}

/// Lecture tolérante du JSON renvoyé par le modèle.
pub fn parse_script(v: &Value) -> AppResult<(String, Metadata, Vec<Scene>)> {
    let scenes_v = v["scenes"].as_array().or_else(|| v["script"]["scenes"].as_array()).cloned().unwrap_or_default();
    let mut scenes = Vec::new();
    for (i, s) in scenes_v.iter().enumerate() {
        let narration = pick(s, &["narration", "voiceover", "voice_over", "text", "script"]).trim().to_string();
        if narration.is_empty() {
            continue;
        }
        scenes.push(Scene {
            idx: i as i64,
            narration,
            visual_prompt: pick(s, &["visual_prompt", "visualPrompt", "visual", "image_prompt", "prompt"]).trim().to_string(),
            search_query: pick(s, &["search_query", "searchQuery", "keywords", "stock_query"]).trim().to_string(),
            on_screen_text: pick(s, &["on_screen_text", "onScreenText", "overlay", "text_overlay"]).trim().to_string(),
            status: "pending".into(),
            ..Default::default()
        });
    }
    if scenes.is_empty() {
        bail!("Le script généré ne contient aucune scène exploitable.");
    }
    let tags: Vec<String> = match &v["hashtags"] {
        Value::Array(a) => a.iter().filter_map(|x| x.as_str().map(String::from)).collect(),
        Value::String(s) => s.split_whitespace().map(String::from).collect(),
        _ => vec![],
    };
    let title = pick(v, &["title", "titre"]).trim().to_string();
    let meta = Metadata {
        title: title.clone(),
        description: pick(v, &["description"]).trim().to_string(),
        hashtags: tags,
    };
    Ok((title, meta, scenes))
}

pub async fn generate(ctx: &Ctx, project: &Project) -> AppResult<()> {
    let core = ctx.core();
    ctx.step("script", "running", 0.1, Some("Écriture du script..."));
    let (model, note) = llm::resolve(core, &project.config.script)?;
    if let Some(n) = note {
        ctx.log("warn", n);
    }
    ctx.log("info", format!("Script : {} / {}", llm::provider_label(&model.provider), model.model));
    let cfg = &project.config;
    let word_budget = (cfg.duration_sec as f64 * 2.5).round() as u32;
    let mut vars: HashMap<&str, String> = HashMap::new();
    vars.insert("language", cfg.language.clone());
    vars.insert("duration", cfg.duration_sec.to_string());
    vars.insert("word_budget", word_budget.to_string());
    vars.insert("format", format_label(&cfg.format).to_string());
    vars.insert("style", style_block(core, project));
    vars.insert(
        "instructions",
        if cfg.instructions.trim().is_empty() { "Aucune.".into() } else { cfg.instructions.trim().to_string() },
    );
    vars.insert("topic", project.topic.clone());
    let system = prompts::render(&prompts::get(&core.db, "script")?, &vars);
    let mut user = format!("Sujet / thème de la vidéo : {}\n", project.topic.trim());
    if cfg.variation_count > 1 {
        user.push_str(&format!(
            "Cette vidéo est la variante {} sur {} : choisis un angle, un hook et des exemples différents des autres variantes.\n",
            cfg.variation, cfg.variation_count
        ));
    }
    user.push_str("Réponds uniquement avec le JSON demandé.");
    let req = LlmRequest { system, parts: vec![Part::Text(user)], json: true, max_tokens: 8000 };
    let raw = tokio::select! {
        r = llm::generate(core, &model, &req) => r?,
        _ = ctx.cancel.cancelled() => return Err(AppError::Cancelled),
    };
    ctx.step("script", "running", 0.8, Some("Analyse de la réponse..."));
    let v = extract_json(&raw)?;
    let (title, mut meta, scenes) = parse_script(&v)?;
    let settings = core.settings();
    meta.hashtags = normalize_hashtags(&meta.hashtags, &settings.publishing.default_hashtags);
    let title = if title.is_empty() { project.topic.chars().take(80).collect() } else { title };
    models::replace_scenes(&core.db, &ctx.project_id, &scenes)?;
    models::set_project_script(&core.db, &ctx.project_id, &title, &v.to_string(), &meta)?;
    models::reset_steps_from(&core.db, &ctx.project_id, "voice")?;
    let words: usize = scenes.iter().map(|s| s.narration.split_whitespace().count()).sum();
    let msg = format!("{} scènes · {} mots (~{} s)", scenes.len(), words, (words as f64 / 2.5).round());
    ctx.step("script", "done", 1.0, Some(&msg));
    ctx.log("info", format!("Script prêt : « {title} » — {msg}"));
    Ok(())
}

/// Régénère titre / description / hashtags avec le modèle « métadonnées ».
pub async fn regenerate_metadata(core: &Core, project_id: &str) -> AppResult<Metadata> {
    let project = models::get_project(&core.db, project_id)?;
    let scenes = models::list_scenes(&core.db, project_id)?;
    if scenes.is_empty() {
        bail!("Génère d'abord le script.");
    }
    let (model, _) = llm::resolve(core, &core.settings().metadata)?;
    let script_text = scenes.iter().map(|s| s.narration.as_str()).collect::<Vec<_>>().join("\n");
    let mut vars: HashMap<&str, String> = HashMap::new();
    vars.insert("language", project.config.language.clone());
    vars.insert("script", script_text);
    vars.insert("topic", project.topic.clone());
    let system = prompts::render(&prompts::get(&core.db, "metadata")?, &vars);
    let req = LlmRequest {
        system,
        parts: vec![Part::Text("Génère les métadonnées en JSON.".into())],
        json: true,
        max_tokens: 2000,
    };
    let raw = llm::generate(core, &model, &req).await?;
    let v = extract_json(&raw)?;
    let tags: Vec<String> = v["hashtags"]
        .as_array()
        .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect())
        .unwrap_or_default();
    let meta = Metadata {
        title: v["title"].as_str().unwrap_or(&project.title).trim().to_string(),
        description: v["description"].as_str().unwrap_or("").trim().to_string(),
        hashtags: normalize_hashtags(&tags, &core.settings().publishing.default_hashtags),
    };
    models::set_project_metadata(&core.db, project_id, &meta)?;
    Ok(meta)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_flexible_script() {
        let v = json!({
            "title": "Les pyramides",
            "description": "desc",
            "hashtags": ["#histoire", "egypte", "#Histoire"],
            "scenes": [
                {"narration": "Saviez-vous que...", "visual_prompt": "pyramids at dawn", "search_query": "pyramids"},
                {"voiceover": "Deuxième scène", "visual": "desert", "keywords": "desert"},
                {"narration": "   "}
            ]
        });
        let (title, meta, scenes) = parse_script(&v).unwrap();
        assert_eq!(title, "Les pyramides");
        assert_eq!(scenes.len(), 2);
        assert_eq!(scenes[1].visual_prompt, "desert");
        assert_eq!(normalize_hashtags(&meta.hashtags, "#shorts histoire"), vec!["#histoire", "#egypte", "#shorts"]);
    }

    #[test]
    fn rejects_empty_script() {
        assert!(parse_script(&json!({"scenes": []})).is_err());
    }
}
