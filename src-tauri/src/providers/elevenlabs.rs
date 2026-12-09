//! ElevenLabs : voix off (avec horodatage par caractère pour des sous-titres parfaitement
//! synchronisés), transcription Scribe, et **rotation automatique entre plusieurs comptes** :
//! quand les crédits d'un compte sont épuisés, la génération continue sur le compte suivant.

use super::{ModelInfo, Transcript, Word};
use crate::error::{AppError, AppResult};
use crate::models::{self, ElevenAccount};
use crate::settings::VoiceSettings;
use crate::state::Core;
use crate::util::{api_error_message, now, truncate};
use base64::Engine;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::Path;
use std::time::Duration;

const API: &str = "https://api.elevenlabs.io";

pub fn secret_name(account_id: &str) -> String {
    format!("elevenlabs:{account_id}")
}

/// Erreurs ElevenLabs classées pour décider de la bascule de compte.
#[derive(Debug)]
pub enum ElevenError {
    /// Crédits épuisés → compte suivant.
    Quota(String),
    /// « Unusual activity » : compte gratuit bloqué par l'anti-abus.
    Blocked(String),
    /// Clé invalide ou permissions manquantes.
    Invalid(String),
    /// Voix inaccessible depuis ce compte (voix de bibliothèque sur compte gratuit, voix clonée ailleurs...).
    Voice(String),
    /// Trop de requêtes simultanées → on patiente puis on réessaie.
    RateLimited(String),
    Other(AppError),
}

impl From<reqwest::Error> for ElevenError {
    fn from(e: reqwest::Error) -> Self {
        ElevenError::Other(e.into())
    }
}

pub fn classify(status: u16, body: &str) -> ElevenError {
    let b = body.to_lowercase();
    let msg = api_error_message(body);
    if b.contains("quota_exceeded") || b.contains("exceeds your quota") || (b.contains("insufficient") && b.contains("credit")) {
        ElevenError::Quota(msg)
    } else if b.contains("unusual_activity") || b.contains("unusual activity") {
        ElevenError::Blocked(msg)
    } else if status == 429 || b.contains("too_many_concurrent") || b.contains("system_busy") || b.contains("rate_limit") {
        ElevenError::RateLimited(msg)
    } else if status == 402
        || b.contains("voice_not_found")
        || b.contains("voice_does_not_exist")
        || b.contains("library voices")
        || (b.contains("voice") && b.contains("not found"))
    {
        ElevenError::Voice(msg)
    } else if status == 401 || b.contains("invalid_api_key") || b.contains("missing_permissions") {
        ElevenError::Invalid(msg)
    } else {
        ElevenError::Other(AppError::Msg(format!("ElevenLabs (HTTP {status}) : {msg}")))
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct Subscription {
    #[serde(default)]
    pub tier: Option<String>,
    #[serde(default)]
    pub character_count: i64,
    #[serde(default)]
    pub character_limit: i64,
    #[serde(default)]
    pub next_character_count_reset_unix: Option<i64>,
}

pub async fn subscription(http: &reqwest::Client, key: &str) -> Result<Subscription, ElevenError> {
    let resp = http
        .get(format!("{API}/v1/user/subscription"))
        .header("xi-api-key", key)
        .timeout(Duration::from_secs(30))
        .send()
        .await?;
    let status = resp.status().as_u16();
    let body = resp.text().await?;
    if !(200..300).contains(&status) {
        return Err(classify(status, &body));
    }
    serde_json::from_str(&body).map_err(|e| ElevenError::Other(e.into()))
}

/// Met à jour l'état (crédits, palier, date de recharge) d'un compte.
pub async fn refresh_account(core: &Core, acc: &ElevenAccount) -> AppResult<()> {
    let Some(key) = core.secret(&secret_name(&acc.id)) else {
        models::set_eleven_status(&core.db, &acc.id, "invalid", Some("Clé API absente"))?;
        return Ok(());
    };
    match subscription(&core.http, &key).await {
        Ok(sub) => {
            let remaining = sub.character_limit - sub.character_count;
            let status = if sub.character_limit > 0 && remaining <= 0 { "exhausted" } else { "ok" };
            models::update_eleven_usage(
                &core.db,
                &acc.id,
                status,
                sub.tier.as_deref(),
                sub.character_count,
                sub.character_limit,
                sub.next_character_count_reset_unix,
            )?;
        }
        Err(ElevenError::Invalid(m)) if m.to_lowercase().contains("permission") => {
            // Clé restreinte sans « User : Read » : la voix fonctionne, mais les crédits sont inconnus.
            models::set_eleven_status(
                &core.db,
                &acc.id,
                "ok",
                Some("Crédits inconnus : active la permission « User → Read » sur la clé API"),
            )?;
        }
        Err(ElevenError::Invalid(m)) => models::set_eleven_status(&core.db, &acc.id, "invalid", Some(&m))?,
        Err(ElevenError::Blocked(m)) => models::set_eleven_status(&core.db, &acc.id, "blocked", Some(&m))?,
        Err(ElevenError::Quota(m)) => models::set_eleven_status(&core.db, &acc.id, "exhausted", Some(&m))?,
        Err(ElevenError::RateLimited(m)) | Err(ElevenError::Voice(m)) => {
            models::set_eleven_status(&core.db, &acc.id, "error", Some(&m))?
        }
        Err(ElevenError::Other(e)) => models::set_eleven_status(&core.db, &acc.id, "error", Some(&e.to_string()))?,
    }
    Ok(())
}

pub async fn refresh_all(core: &Core) -> AppResult<Vec<ElevenAccount>> {
    for acc in models::list_eleven(&core.db)? {
        refresh_account(core, &acc).await?;
    }
    core.emit("eleven-updated", ());
    models::list_eleven(&core.db)
}

/// Résultat d'une synthèse vocale.
#[derive(Debug)]
pub struct TtsOutput {
    pub audio: Vec<u8>,
    /// JSON `{characters, character_start_times_seconds, character_end_times_seconds}`
    pub alignment: Value,
    pub account_label: String,
}

#[allow(clippy::too_many_arguments)]
async fn tts_once(
    http: &reqwest::Client,
    key: &str,
    v: &VoiceSettings,
    text: &str,
    previous: Option<&str>,
    next: Option<&str>,
) -> Result<(Vec<u8>, Value), ElevenError> {
    let is_v3 = v.model_id.contains("v3");
    let stability = if is_v3 {
        // eleven_v3 n'accepte que 0.0 (créatif), 0.5 (naturel) ou 1.0 (stable).
        [0.0f32, 0.5, 1.0]
            .into_iter()
            .min_by(|a, b| (a - v.stability).abs().total_cmp(&(b - v.stability).abs()))
            .unwrap_or(0.5)
    } else {
        v.stability
    };
    let mut body = json!({
        "text": text,
        "model_id": v.model_id,
        "voice_settings": {
            "stability": stability,
            "similarity_boost": v.similarity_boost,
            "style": v.style,
            "use_speaker_boost": v.speaker_boost,
            "speed": v.speed.clamp(0.7, 1.2),
        }
    });
    if !is_v3 {
        if let Some(p) = previous {
            body["previous_text"] = json!(p);
        }
        if let Some(n) = next {
            body["next_text"] = json!(n);
        }
    }
    let resp = http
        .post(format!("{API}/v1/text-to-speech/{}/with-timestamps?output_format=mp3_44100_128", v.voice_id))
        .header("xi-api-key", key)
        .json(&body)
        .timeout(Duration::from_secs(300))
        .send()
        .await?;
    let status = resp.status().as_u16();
    let raw = resp.text().await?;
    if !(200..300).contains(&status) {
        return Err(classify(status, &raw));
    }
    let v: Value = serde_json::from_str(&raw).map_err(|e| ElevenError::Other(e.into()))?;
    let audio_b64 = v["audio_base64"].as_str().unwrap_or("");
    let audio = base64::engine::general_purpose::STANDARD
        .decode(audio_b64)
        .map_err(|e| ElevenError::Other(AppError::Msg(format!("Audio ElevenLabs illisible : {e}"))))?;
    if audio.is_empty() {
        return Err(ElevenError::Other(AppError::Msg("ElevenLabs a renvoyé un audio vide".into())));
    }
    let alignment = if v["alignment"].is_object() { v["alignment"].clone() } else { v["normalized_alignment"].clone() };
    Ok((audio, alignment))
}

/// Un compte est-il candidat pour `needed` caractères ?
fn usable(acc: &ElevenAccount, needed: i64, ts: i64) -> bool {
    if !acc.enabled || acc.status == "blocked" || acc.status == "invalid" {
        return false;
    }
    if acc.status == "exhausted" {
        // Recharge mensuelle passée ? On retente.
        return acc.reset_at.map(|r| r <= ts).unwrap_or(false);
    }
    // Limite connue et insuffisante → on passe au suivant.
    !(acc.character_limit > 0 && acc.remaining() < needed)
}

fn fr_date(ts: i64) -> String {
    chrono::DateTime::from_timestamp(ts, 0)
        .map(|d| d.with_timezone(&chrono::Local).format("%d/%m/%Y").to_string())
        .unwrap_or_else(|| "?".into())
}

/// Mode gratuit : crédits relus juste avant la voix (jamais au-delà du forfait).
async fn refreshed(core: &Core, acc: ElevenAccount) -> ElevenAccount {
    if let Err(e) = refresh_account(core, &acc).await {
        return ElevenAccount { last_error: Some(e.to_string()), ..acc };
    }
    models::get_eleven(&core.db, &acc.id).ok().flatten().unwrap_or(acc)
}

/// Mode gratuit : un compte n'est pris que si ses crédits viennent d'être lus sans erreur.
/// Retourne la raison du refus, sinon `None`.
fn unverified(acc: &ElevenAccount) -> Option<String> {
    match &acc.last_error {
        Some(e) => Some(truncate(e, 120)),
        None if acc.character_limit <= 0 => Some("crédits inconnus".into()),
        None => None,
    }
}

/// Synthèse vocale avec rotation automatique des comptes.
/// En mode gratuit, un compte n'est jamais utilisé au-delà des crédits de son forfait.
pub async fn pool_tts(
    core: &Core,
    v: &VoiceSettings,
    text: &str,
    previous: Option<&str>,
    next: Option<&str>,
) -> AppResult<TtsOutput> {
    let _guard = core.eleven_lock.lock().await;
    let needed = text.chars().count() as i64;
    let accounts = models::list_eleven(&core.db)?;
    if accounts.is_empty() {
        return Err(AppError::Msg(
            "Aucun compte ElevenLabs configuré. Ajoute au moins une clé API dans « Paramètres » → Voix.".into(),
        ));
    }
    let free = crate::free::active(core);
    let context = [previous, next].iter().flatten().map(|t| t.chars().count() as i64).sum::<i64>();
    let mut skipped: Vec<String> = Vec::new();
    for acc in accounts {
        let ts = now();
        let acc = if free && acc.enabled { refreshed(core, acc).await } else { acc };
        if !usable(&acc, needed, ts) {
            let why = match acc.status.as_str() {
                _ if !acc.enabled => "désactivé".to_string(),
                "blocked" => "bloqué par ElevenLabs".to_string(),
                "invalid" => "clé invalide".to_string(),
                "exhausted" => format!("épuisé jusqu'au {}", acc.reset_at.map(fr_date).unwrap_or_else(|| "?".into())),
                _ => format!("{} crédits restants", acc.remaining()),
            };
            skipped.push(format!("{} ({why})", acc.label));
            continue;
        }
        if free {
            if let Some(why) = unverified(&acc) {
                skipped.push(format!("{} (mode gratuit, crédits non vérifiés : {why})", acc.label));
                continue;
            }
        }
        // Mode gratuit : les phrases voisines (meilleure intonation) seulement si le reste du forfait les couvre aussi.
        let with_context = !free || acc.remaining() >= needed + context;
        let (prev, nxt) = if with_context { (previous, next) } else { (None, None) };
        let Some(key) = core.secret(&secret_name(&acc.id)) else {
            models::set_eleven_status(&core.db, &acc.id, "invalid", Some("Clé API absente"))?;
            skipped.push(format!("{} (clé absente)", acc.label));
            continue;
        };
        let mut attempt = 0;
        loop {
            attempt += 1;
            match tts_once(&core.http, &key, v, text, prev, nxt).await {
                Ok((audio, alignment)) => {
                    models::add_eleven_usage(&core.db, &acc.id, needed)?;
                    // Mise à jour exacte des crédits (appel léger), sans bloquer en cas d'échec.
                    if let Ok(updated) = models::get_eleven(&core.db, &acc.id) {
                        if let Some(a) = updated {
                            let _ = refresh_account(core, &a).await;
                        }
                    }
                    core.emit("eleven-updated", ());
                    return Ok(TtsOutput { audio, alignment, account_label: acc.label.clone() });
                }
                Err(ElevenError::Quota(m)) => {
                    models::set_eleven_status(&core.db, &acc.id, "exhausted", Some(&m))?;
                    skipped.push(format!("{} (crédits épuisés)", acc.label));
                    log::info!("ElevenLabs : compte {} épuisé, passage au suivant", acc.label);
                    break;
                }
                Err(ElevenError::Blocked(m)) => {
                    models::set_eleven_status(&core.db, &acc.id, "blocked", Some(&m))?;
                    skipped.push(format!("{} (bloqué : activité inhabituelle détectée)", acc.label));
                    break;
                }
                Err(ElevenError::Invalid(m)) => {
                    models::set_eleven_status(&core.db, &acc.id, "invalid", Some(&m))?;
                    skipped.push(format!("{} (clé refusée)", acc.label));
                    break;
                }
                Err(ElevenError::Voice(m)) => {
                    skipped.push(format!("{} (voix indisponible sur ce compte : {})", acc.label, truncate(&m, 120)));
                    break;
                }
                Err(ElevenError::RateLimited(m)) => {
                    if attempt >= 4 {
                        skipped.push(format!("{} (surchargé : {m})", acc.label));
                        break;
                    }
                    tokio::time::sleep(Duration::from_secs(2u64.pow(attempt))).await;
                }
                Err(ElevenError::Other(e)) => {
                    if attempt >= 2 {
                        return Err(e);
                    }
                    tokio::time::sleep(Duration::from_secs(3)).await;
                }
            }
        }
    }
    core.emit("eleven-updated", ());
    Err(AppError::Msg(format!(
        "Aucun compte ElevenLabs disponible pour {needed} caractères : {}",
        skipped.join(", ")
    )))
}

/// Première clé utilisable (pour lister les voix / modèles ou transcrire).
pub fn any_key(core: &Core) -> AppResult<String> {
    let ts = now();
    let accounts = models::list_eleven(&core.db)?;
    for acc in accounts.iter().filter(|a| usable(a, 1, ts)) {
        if let Some(k) = core.secret(&secret_name(&acc.id)) {
            return Ok(k);
        }
    }
    for acc in &accounts {
        if let Some(k) = core.secret(&secret_name(&acc.id)) {
            return Ok(k);
        }
    }
    Err(AppError::Msg("Aucune clé ElevenLabs configurée.".into()))
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceInfo {
    pub voice_id: String,
    pub name: String,
    pub category: String,
    pub description: String,
    pub preview_url: Option<String>,
    pub labels: Value,
}

pub async fn list_voices(core: &Core) -> AppResult<Vec<VoiceInfo>> {
    let key = any_key(core)?;
    let parse = |v: &Value| -> Vec<VoiceInfo> {
        v["voices"]
            .as_array()
            .map(|arr| {
                arr.iter()
                    .filter_map(|x| {
                        Some(VoiceInfo {
                            voice_id: x["voice_id"].as_str()?.to_string(),
                            name: x["name"].as_str().unwrap_or("?").to_string(),
                            category: x["category"].as_str().unwrap_or("").to_string(),
                            description: x["description"]
                                .as_str()
                                .or_else(|| x["labels"]["description"].as_str())
                                .unwrap_or("")
                                .to_string(),
                            preview_url: x["preview_url"].as_str().map(String::from),
                            labels: x["labels"].clone(),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default()
    };
    let mut voices = Vec::new();
    let mut token: Option<String> = None;
    for _ in 0..10 {
        let mut url = format!("{API}/v2/voices?page_size=100");
        if let Some(t) = &token {
            url.push_str(&format!("&next_page_token={t}"));
        }
        let resp = core.http.get(url).header("xi-api-key", &key).timeout(Duration::from_secs(30)).send().await?;
        if !resp.status().is_success() {
            // Repli sur l'ancienne route v1.
            let resp = core.http.get(format!("{API}/v1/voices")).header("xi-api-key", &key).send().await?;
            let v: Value = crate::util::check_response(resp, "ElevenLabs (voix)").await?.json().await?;
            return Ok(parse(&v));
        }
        let v: Value = resp.json().await?;
        voices.extend(parse(&v));
        match (v["has_more"].as_bool(), v["next_page_token"].as_str()) {
            (Some(true), Some(t)) => token = Some(t.to_string()),
            _ => break,
        }
    }
    Ok(voices)
}

pub async fn list_models(core: &Core) -> AppResult<Vec<ModelInfo>> {
    let key = any_key(core)?;
    let resp = core.http.get(format!("{API}/v1/models")).header("xi-api-key", key).send().await?;
    let v: Value = crate::util::check_response(resp, "ElevenLabs (modèles)").await?.json().await?;
    Ok(v.as_array()
        .map(|arr| {
            arr.iter()
                .filter(|m| m["can_do_text_to_speech"].as_bool().unwrap_or(true))
                .filter_map(|m| {
                    let id = m["model_id"].as_str()?.to_string();
                    let name = m["name"].as_str().unwrap_or(&id).to_string();
                    Some(ModelInfo { id, name })
                })
                .collect()
        })
        .unwrap_or_default())
}

/// Transcription ElevenLabs Scribe (horodatage par mot).
pub async fn transcribe(core: &Core, path: &Path) -> AppResult<Transcript> {
    crate::free::guard(core, "ElevenLabs Scribe")?;
    let key = any_key(core)?;
    let bytes = tokio::fs::read(path).await?;
    let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "audio.wav".into());
    let form = reqwest::multipart::Form::new()
        .text("model_id", "scribe_v1")
        .text("timestamps_granularity", "word")
        .part("file", reqwest::multipart::Part::bytes(bytes).file_name(name));
    let resp = core
        .http
        .post(format!("{API}/v1/speech-to-text"))
        .header("xi-api-key", key)
        .multipart(form)
        .timeout(Duration::from_secs(600))
        .send()
        .await?;
    let v: Value = crate::util::check_response(resp, "ElevenLabs Scribe").await?.json().await?;
    Ok(parse_scribe(&v))
}

/// Réponse Scribe (`{text, words: [{text, start, end, type}]}`) → mots horodatés.
/// Le même format est renvoyé par la transcription locale de VoiceStudio.
pub fn parse_scribe(v: &Value) -> Transcript {
    let words = v["words"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter(|w| w["type"].as_str().unwrap_or("word") == "word")
                .filter_map(|w| {
                    Some(Word {
                        text: w["text"].as_str()?.trim().to_string(),
                        start: w["start"].as_f64()?,
                        end: w["end"].as_f64()?,
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    Transcript { text: v["text"].as_str().unwrap_or("").to_string(), words }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn acc(status: &str, count: i64, limit: i64, reset: Option<i64>) -> ElevenAccount {
        ElevenAccount {
            id: "x".into(),
            label: "x".into(),
            email: String::new(),
            priority: 0,
            enabled: true,
            status: status.into(),
            tier: None,
            character_count: count,
            character_limit: limit,
            reset_at: reset,
            last_error: None,
            last_checked_at: None,
            created_at: 0,
        }
    }

    #[test]
    fn classify_errors() {
        assert!(matches!(
            classify(401, r#"{"detail":{"status":"quota_exceeded","message":"x"}}"#),
            ElevenError::Quota(_)
        ));
        assert!(matches!(
            classify(401, r#"{"detail":{"status":"detected_unusual_activity","message":"Unusual activity detected"}}"#),
            ElevenError::Blocked(_)
        ));
        assert!(matches!(classify(429, "{}"), ElevenError::RateLimited(_)));
        assert!(matches!(classify(401, r#"{"detail":{"status":"invalid_api_key"}}"#), ElevenError::Invalid(_)));
        assert!(matches!(classify(404, r#"{"detail":{"status":"voice_not_found"}}"#), ElevenError::Voice(_)));
    }

    #[test]
    fn account_selection() {
        let ts = 1_000;
        assert!(usable(&acc("ok", 0, 10_000, None), 500, ts));
        assert!(!usable(&acc("ok", 9_800, 10_000, None), 500, ts));
        assert!(usable(&acc("unknown", 0, 0, None), 500, ts));
        assert!(!usable(&acc("exhausted", 10_000, 10_000, Some(2_000)), 500, ts));
        assert!(usable(&acc("exhausted", 10_000, 10_000, Some(500)), 500, ts));
        assert!(!usable(&acc("blocked", 0, 10_000, None), 1, ts));
    }

    #[test]
    fn free_mode_needs_fresh_credits() {
        assert_eq!(unverified(&acc("ok", 9_000, 10_000, None)), None);
        assert!(unverified(&acc("ok", 0, 0, None)).is_some());
        let restricted = ElevenAccount { last_error: Some("Crédits inconnus".into()), ..acc("ok", 0, 10_000, None) };
        assert!(unverified(&restricted).is_some());
    }
}
