use crate::error::{AppError, AppResult};
use serde_json::Value;
use std::path::Path;

/// Horodatage Unix en secondes.
pub fn now() -> i64 {
    chrono::Utc::now().timestamp()
}

pub fn new_id() -> String {
    uuid::Uuid::new_v4().simple().to_string()
}

pub fn short(id: &str) -> &str {
    &id[..id.len().min(8)]
}

/// Transforme un texte en identifiant de dossier lisible (ASCII, minuscules, tirets).
pub fn slugify(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut last_dash = true;
    for ch in input.chars() {
        let mapped: Option<&str> = match ch {
            'à' | 'á' | 'â' | 'ä' | 'ã' | 'å' | 'À' | 'Á' | 'Â' | 'Ä' | 'Ã' => Some("a"),
            'ç' | 'Ç' => Some("c"),
            'è' | 'é' | 'ê' | 'ë' | 'È' | 'É' | 'Ê' | 'Ë' => Some("e"),
            'ì' | 'í' | 'î' | 'ï' | 'Î' | 'Ï' => Some("i"),
            'ñ' => Some("n"),
            'ò' | 'ó' | 'ô' | 'ö' | 'õ' | 'Ô' | 'Ö' => Some("o"),
            'ù' | 'ú' | 'û' | 'ü' | 'Ù' | 'Û' | 'Ü' => Some("u"),
            'ÿ' => Some("y"),
            'œ' | 'Œ' => Some("oe"),
            'æ' | 'Æ' => Some("ae"),
            _ => None,
        };
        if let Some(m) = mapped {
            out.push_str(m);
            last_dash = false;
        } else if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            last_dash = false;
        } else if !last_dash {
            out.push('-');
            last_dash = true;
        }
        if out.len() >= 48 {
            break;
        }
    }
    let trimmed = out.trim_matches('-').to_string();
    if trimmed.is_empty() {
        "video".into()
    } else {
        trimmed
    }
}

/// Extrait le premier objet JSON d'une réponse de LLM (gère les blocs ```json).
pub fn extract_json(text: &str) -> AppResult<Value> {
    let t = text.trim();
    if let Ok(v) = serde_json::from_str::<Value>(t) {
        return Ok(v);
    }
    // Retire d'éventuelles balises de code Markdown.
    let cleaned = t
        .trim_start_matches("```json")
        .trim_start_matches("```JSON")
        .trim_start_matches("```")
        .trim_end_matches("```")
        .trim();
    if let Ok(v) = serde_json::from_str::<Value>(cleaned) {
        return Ok(v);
    }
    // Cherche le plus grand bloc {...} équilibré.
    let bytes: Vec<char> = cleaned.chars().collect();
    let mut start = None;
    let mut depth = 0i32;
    let mut in_str = false;
    let mut escaped = false;
    for (i, &c) in bytes.iter().enumerate() {
        if in_str {
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == '"' {
                in_str = false;
            }
            continue;
        }
        match c {
            '"' => in_str = true,
            '{' => {
                if depth == 0 {
                    start = Some(i);
                }
                depth += 1;
            }
            '}' => {
                depth -= 1;
                if depth == 0 {
                    if let Some(s) = start {
                        let candidate: String = bytes[s..=i].iter().collect();
                        if let Ok(v) = serde_json::from_str::<Value>(&candidate) {
                            return Ok(v);
                        }
                    }
                    start = None;
                }
            }
            _ => {}
        }
    }
    Err(AppError::Msg(format!(
        "La réponse de l'IA n'est pas un JSON valide. Début de la réponse : {}",
        truncate(t, 300)
    )))
}

pub fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        let mut out: String = s.chars().take(max).collect();
        out.push('…');
        out
    }
}

/// Masque une clé API pour l'affichage (« sk-a…9f3c »).
pub fn mask_secret(s: &str) -> String {
    let chars: Vec<char> = s.chars().collect();
    if chars.len() <= 10 {
        return "••••••".into();
    }
    let head: String = chars[..4].iter().collect();
    let tail: String = chars[chars.len() - 4..].iter().collect();
    format!("{head}…{tail}")
}

/// Échappe une chaîne pour l'insérer à l'intérieur de guillemets JSON.
pub fn json_escape_inner(s: &str) -> String {
    let quoted = serde_json::to_string(s).unwrap_or_default();
    quoted[1..quoted.len().saturating_sub(1)].to_string()
}


/// Chemin relatif « propre » (séparateurs `/`) pour FFmpeg et l'interface.
pub fn rel_str(p: &Path) -> String {
    p.to_string_lossy().replace('\\', "/")
}



/// Extension en minuscules (sans le point).
pub fn ext_of(p: &Path) -> String {
    p.extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default()
}

pub fn is_video_ext(ext: &str) -> bool {
    matches!(ext, "mp4" | "mov" | "m4v" | "webm" | "mkv" | "avi")
}

pub fn is_image_ext(ext: &str) -> bool {
    matches!(ext, "png" | "jpg" | "jpeg" | "webp" | "bmp" | "gif")
}

pub fn is_audio_ext(ext: &str) -> bool {
    matches!(ext, "mp3" | "wav" | "m4a" | "aac" | "ogg" | "flac")
}

pub fn mime_for_ext(ext: &str) -> &'static str {
    match ext {
        "mp4" | "m4v" => "video/mp4",
        "mov" => "video/quicktime",
        "webm" => "video/webm",
        "mkv" => "video/x-matroska",
        "avi" => "video/x-msvideo",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "gif" => "image/gif",
        "mp3" => "audio/mpeg",
        "wav" => "audio/wav",
        "m4a" | "aac" => "audio/aac",
        "ogg" => "audio/ogg",
        "flac" => "audio/flac",
        _ => "application/octet-stream",
    }
}

/// Lit le message d'erreur le plus parlant dans une réponse JSON d'API.
pub fn api_error_message(body: &str) -> String {
    if let Ok(v) = serde_json::from_str::<Value>(body) {
        let candidates = [
            "/error/message",
            "/detail/message",
            "/error/error_user_msg",
            "/error_description",
            "/message",
            "/detail",
            "/error",
        ];
        for ptr in candidates {
            if let Some(x) = v.pointer(ptr) {
                if let Some(s) = x.as_str() {
                    if !s.is_empty() {
                        return truncate(s, 500);
                    }
                } else if x.is_object() || x.is_array() {
                    return truncate(&x.to_string(), 500);
                }
            }
        }
    }
    truncate(body.trim(), 500)
}

/// Lit le corps d'une réponse HTTP et le transforme en erreur lisible si le statut n'est pas 2xx.
pub async fn check_response(resp: reqwest::Response, ctx: &str) -> AppResult<reqwest::Response> {
    let status = resp.status();
    if status.is_success() {
        return Ok(resp);
    }
    let body = resp.text().await.unwrap_or_default();
    Err(AppError::Msg(format!(
        "{ctx} : erreur HTTP {} — {}",
        status.as_u16(),
        api_error_message(&body)
    )))
}

/// Durée « 1 min 05 s » pour les messages.
pub fn human_duration(secs: f64) -> String {
    let s = secs.round() as i64;
    if s < 60 {
        format!("{s} s")
    } else {
        format!("{} min {:02} s", s / 60, s % 60)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slug_handles_accents() {
        assert_eq!(slugify("Les secrets de l'Égypte ancienne !"), "les-secrets-de-l-egypte-ancienne");
        assert_eq!(slugify("   "), "video");
    }

    #[test]
    fn extract_json_from_markdown() {
        let v = extract_json("Voici :\n```json\n{\"a\": 1, \"b\": \"}\"}\n```\nBonne journée").unwrap();
        assert_eq!(v["a"], 1);
        assert_eq!(v["b"], "}");
    }

    #[test]
    fn extract_json_plain() {
        let v = extract_json("{\"scenes\": []}").unwrap();
        assert!(v["scenes"].is_array());
    }

    #[test]
    fn mask() {
        assert_eq!(mask_secret("sk-1234567890abcdef"), "sk-1…cdef");
    }

    #[test]
    fn api_error() {
        assert_eq!(api_error_message(r#"{"error":{"message":"bad key"}}"#), "bad key");
        assert_eq!(
            api_error_message(r#"{"detail":{"status":"quota_exceeded","message":"no credits"}}"#),
            "no credits"
        );
    }
}
