//! Pexels : banque de vidéos et photos libres de droits (clé API gratuite).

use crate::error::AppResult;
use crate::state::Core;
use crate::util::check_response;
use serde_json::Value;
use std::collections::HashSet;
use std::time::Duration;

const API: &str = "https://api.pexels.com";

pub fn orientation(format: &str) -> &'static str {
    match format {
        "16:9" => "landscape",
        "1:1" => "square",
        _ => "portrait",
    }
}

/// Meilleure vidéo pour la requête : durée suffisante, résolution proche de la cible, jamais réutilisée.
pub async fn find_video(
    core: &Core,
    query: &str,
    format: &str,
    min_duration: f64,
    used: &HashSet<String>,
) -> AppResult<Option<(String, String)>> {
    let key = core.require_secret("pexels", "Pexels")?;
    let url = format!(
        "{API}/videos/search?query={}&orientation={}&per_page=30&size=medium",
        urlencode(query),
        orientation(format)
    );
    let resp = core.http.get(url).header("Authorization", key).timeout(Duration::from_secs(30)).send().await?;
    let v: Value = check_response(resp, "Pexels").await?.json().await?;
    let target_h = if format == "16:9" { 1080 } else { 1920 };
    let mut best: Option<(i64, String, String)> = None;
    for video in v["videos"].as_array().cloned().unwrap_or_default() {
        let id = format!("pexels-video-{}", video["id"]);
        if used.contains(&id) {
            continue;
        }
        let duration = video["duration"].as_f64().unwrap_or(0.0);
        for f in video["video_files"].as_array().cloned().unwrap_or_default() {
            if f["file_type"].as_str() != Some("video/mp4") {
                continue;
            }
            let (w, h) = (f["width"].as_i64().unwrap_or(0), f["height"].as_i64().unwrap_or(0));
            if w == 0 || h == 0 {
                continue;
            }
            let long_side = if format == "16:9" { w } else { h };
            let mut score = (long_side - target_h).abs();
            if long_side < 720 {
                score += 5_000;
            }
            if duration + 0.01 < min_duration {
                score += 2_000; // sera ralentie ou bouclée
            }
            if let Some(link) = f["link"].as_str() {
                if best.as_ref().map(|b| score < b.0).unwrap_or(true) {
                    best = Some((score, link.to_string(), id.clone()));
                }
            }
        }
    }
    Ok(best.map(|(_, link, id)| (link, id)))
}

pub async fn find_photo(core: &Core, query: &str, format: &str, used: &HashSet<String>) -> AppResult<Option<(String, String)>> {
    let key = core.require_secret("pexels", "Pexels")?;
    let url = format!("{API}/v1/search?query={}&orientation={}&per_page=30", urlencode(query), orientation(format));
    let resp = core.http.get(url).header("Authorization", key).timeout(Duration::from_secs(30)).send().await?;
    let v: Value = check_response(resp, "Pexels").await?.json().await?;
    for p in v["photos"].as_array().cloned().unwrap_or_default() {
        let id = format!("pexels-photo-{}", p["id"]);
        if used.contains(&id) {
            continue;
        }
        if let Some(src) = p["src"]["large2x"].as_str().or_else(|| p["src"]["original"].as_str()) {
            return Ok(Some((src.to_string(), id)));
        }
    }
    Ok(None)
}

fn urlencode(s: &str) -> String {
    url::form_urlencoded::byte_serialize(s.as_bytes()).collect()
}
