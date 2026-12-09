//! fal.ai : accès à des dizaines de modèles vidéo/image (Kling, Wan, Hailuo, Seedance, Veo, Flux...)
//! avec une seule clé. Le gabarit d'entrée JSON est modifiable dans les réglages car chaque
//! modèle a ses propres paramètres.

use crate::bail;
use crate::error::{AppError, AppResult};
use crate::state::Core;
use crate::util::{check_response, json_escape_inner};
use serde_json::Value;
use std::time::Duration;
use tokio_util::sync::CancellationToken;

const QUEUE: &str = "https://queue.fal.run";

/// Modèles suggérés dans l'interface (on peut saisir n'importe quel identifiant fal.ai).
pub const SUGGESTED: &[(&str, &str)] = &[
    ("fal-ai/kling-video/v2.1/standard/text-to-video", "Kling 2.1 Standard (vidéo, 5/10 s)"),
    ("fal-ai/bytedance/seedance/v1/lite/text-to-video", "Seedance Lite (vidéo, 5/10 s)"),
    ("fal-ai/minimax/hailuo-02/standard/text-to-video", "Hailuo 02 Standard (vidéo, 6/10 s)"),
    ("fal-ai/wan/v2.2-a14b/text-to-video", "Wan 2.2 (vidéo)"),
    ("fal-ai/veo3/fast", "Veo 3 Fast via fal (vidéo)"),
    ("fal-ai/flux/schnell", "Flux Schnell (image, très économique)"),
    ("fal-ai/flux-pro/v1.1", "Flux Pro 1.1 (image)"),
];

/// Remplit le gabarit JSON. Les valeurs sont échappées pour rester du JSON valide.
pub fn build_input(template: &str, prompt: &str, aspect: &str, duration: &str, negative: &str) -> AppResult<Value> {
    let filled = template
        .replace("{{prompt}}", &json_escape_inner(prompt))
        .replace("{{aspect_ratio}}", &json_escape_inner(aspect))
        .replace("{{duration}}", &json_escape_inner(duration))
        .replace("{{negative_prompt}}", &json_escape_inner(negative));
    serde_json::from_str(&filled)
        .map_err(|e| AppError::Msg(format!("Gabarit fal.ai invalide (JSON) : {e}. Vérifie-le dans Paramètres → Plus de réglages.")))
}

/// Cherche l'URL du média produit dans une réponse fal.ai (formats variables selon les modèles).
pub fn find_media_url(v: &Value) -> Option<String> {
    for ptr in ["/video/url", "/videos/0/url", "/image/url", "/images/0/url", "/output/url", "/url"] {
        if let Some(u) = v.pointer(ptr).and_then(|x| x.as_str()) {
            return Some(u.to_string());
        }
    }
    // Recherche générique d'une URL de média.
    fn walk(v: &Value) -> Option<String> {
        match v {
            Value::String(s) if s.starts_with("http") => {
                let l = s.to_lowercase();
                let path = l.split('?').next().unwrap_or("");
                [".mp4", ".mov", ".webm", ".png", ".jpg", ".jpeg", ".webp"]
                    .iter()
                    .any(|e| path.ends_with(e))
                    .then(|| s.clone())
            }
            Value::Array(a) => a.iter().find_map(walk),
            Value::Object(o) => o.values().find_map(walk),
            _ => None,
        }
    }
    walk(v)
}

pub async fn run(core: &Core, model: &str, input: &Value, cancel: &CancellationToken) -> AppResult<Value> {
    crate::free::guard(core, "fal.ai")?;
    let key = core.require_secret("fal", "fal.ai")?;
    let auth = format!("Key {key}");
    let model = model.trim().trim_matches('/');
    if model.is_empty() {
        bail!("Aucun modèle fal.ai choisi");
    }
    let resp = core
        .http
        .post(format!("{QUEUE}/{model}"))
        .header("Authorization", &auth)
        .json(input)
        .timeout(Duration::from_secs(120))
        .send()
        .await?;
    let sub: Value = check_response(resp, "fal.ai").await?.json().await?;
    let status_url = sub["status_url"].as_str().unwrap_or("").to_string();
    let response_url = sub["response_url"].as_str().unwrap_or("").to_string();
    if status_url.is_empty() || response_url.is_empty() {
        bail!("fal.ai : réponse de file d'attente inattendue : {sub}");
    }
    let deadline = std::time::Instant::now() + Duration::from_secs(30 * 60);
    loop {
        tokio::select! {
            _ = cancel.cancelled() => {
                if let Some(cancel_url) = sub["cancel_url"].as_str() {
                    let _ = core.http.put(cancel_url).header("Authorization", &auth).send().await;
                }
                return Err(AppError::Cancelled);
            }
            _ = tokio::time::sleep(Duration::from_secs(5)) => {}
        }
        let resp = core.http.get(&status_url).header("Authorization", &auth).send().await?;
        let st: Value = check_response(resp, "fal.ai (suivi)").await?.json().await?;
        match st["status"].as_str().unwrap_or("") {
            "COMPLETED" => break,
            "IN_QUEUE" | "IN_PROGRESS" => {}
            other => {
                if st.get("error").is_some() {
                    bail!("fal.ai : {}", st["error"]);
                }
                log::debug!("fal.ai statut {other}");
            }
        }
        if std::time::Instant::now() > deadline {
            bail!("fal.ai : délai dépassé (30 min)");
        }
    }
    let resp = core.http.get(&response_url).header("Authorization", &auth).send().await?;
    let out: Value = check_response(resp, "fal.ai (résultat)").await?.json().await?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn template_escapes_prompt() {
        let v = build_input(
            r#"{"prompt": "{{prompt}}", "aspect_ratio": "{{aspect_ratio}}", "duration": "{{duration}}"}"#,
            "un \"chat\" sur\nla lune",
            "9:16",
            "5",
            "",
        )
        .unwrap();
        assert_eq!(v["prompt"], "un \"chat\" sur\nla lune");
        assert_eq!(v["duration"], "5");
    }

    #[test]
    fn finds_urls() {
        assert_eq!(find_media_url(&json!({"video": {"url": "https://x/a.mp4"}})).unwrap(), "https://x/a.mp4");
        assert_eq!(find_media_url(&json!({"images": [{"url": "https://x/a.png"}]})).unwrap(), "https://x/a.png");
        assert_eq!(find_media_url(&json!({"data": {"files": ["https://x/b.webm?t=1"]}})).unwrap(), "https://x/b.webm?t=1");
        assert!(find_media_url(&json!({"text": "rien"})).is_none());
    }
}
