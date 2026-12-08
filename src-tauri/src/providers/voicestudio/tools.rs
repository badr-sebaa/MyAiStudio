//! Onglet VoiceStudio : synthèse libre (rangée dans l'historique de VoiceStudio), écoute et
//! export des fichiers produits, transcription d'un fichier, changeur de voix, effets sonores,
//! nettoyage d'un enregistrement, import et découpage d'un livre.

use super::{check, json_of, opt_text, ready, req, segment, send, Conn, DEFAULT_SEED};
use crate::bail;
use crate::error::{AppError, AppResult};
use crate::state::Core;
use futures_util::StreamExt;
use reqwest::header::HeaderMap;
use reqwest::Method;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::time::Duration;
use tokio::io::AsyncWriteExt;

/// Texte maximal d'une synthèse (au-delà : « Livre audio », qui découpe en chapitres).
pub const MAX_SPEAK_CHARS: usize = 20_000;

// ───────────────────────────── Fichiers ─────────────────────────────

/// Morceau de formulaire lu au fil de l'envoi (une vidéo peut peser plusieurs centaines de Mo).
pub(super) async fn file_part(path: &Path) -> AppResult<reqwest::multipart::Part> {
    let file = tokio::fs::File::open(path)
        .await
        .map_err(|e| AppError::Msg(format!("Impossible d'ouvrir {} : {e}", path.display())))?;
    let len = file.metadata().await?.len();
    if len == 0 {
        bail!("Le fichier {} est vide.", path.display());
    }
    let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "fichier".into());
    let mime = crate::util::mime_for_ext(&crate::util::ext_of(path));
    let body = reqwest::Body::wrap_stream(tokio_util::io::ReaderStream::new(file));
    reqwest::multipart::Part::stream_with_length(body, len)
        .file_name(name)
        .mime_str(mime)
        .map_err(|e| AppError::Msg(e.to_string()))
}

/// Son d'un fichier : une vidéo est d'abord convertie en MP3 (envoi plus léger).
/// Renvoie le fichier à envoyer et, s'il a été créé, le fichier temporaire à supprimer.
pub(super) async fn sound_only(core: &Core, path: &Path) -> AppResult<(PathBuf, Option<PathBuf>)> {
    if !path.exists() {
        bail!("Fichier introuvable : {}", path.display());
    }
    if !crate::util::is_video_ext(&crate::util::ext_of(path)) {
        return Ok((path.to_path_buf(), None));
    }
    std::fs::create_dir_all(&core.paths.tmp)?;
    let out = core.paths.tmp.join(format!("voicestudio-{}.mp3", crate::util::short(&crate::util::new_id())));
    core.ffmpeg().await?.extract_audio(path, &out).await?;
    Ok((out.clone(), Some(out)))
}

/// Chemin d'un fichier servi par VoiceStudio : « take.wav », « /audio/take.wav », « history/x.wav ».
pub fn media_path(path: &str) -> AppResult<String> {
    let p = path.trim().split(['?', '#']).next().unwrap_or("");
    let rest = p.strip_prefix("/audio/").or_else(|| p.strip_prefix("audio/")).unwrap_or(p).trim_start_matches('/');
    if rest.is_empty() || rest.contains('\\') || rest.split('/').any(|s| s.is_empty() || s == "." || s == "..") {
        bail!("Fichier VoiceStudio invalide.");
    }
    Ok(format!("/audio/{}", rest.split('/').map(segment).collect::<Vec<_>>().join("/")))
}

/// Télécharge un fichier de VoiceStudio vers `dest` (par morceaux : un livre audio est gros).
/// Renvoie le type du fichier annoncé par VoiceStudio.
pub(super) async fn download_to(
    http: &reqwest::Client,
    c: &Conn,
    path: &str,
    query: &[(&str, String)],
    dest: &Path,
) -> AppResult<String> {
    let rb = req(http, c, Method::GET, path).query(query).timeout(Duration::from_secs(3600));
    let resp = check(send(c, rb).await?).await?;
    let kind = resp
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string();
    if let Some(dir) = dest.parent() {
        tokio::fs::create_dir_all(dir).await?;
    }
    let part = dest.with_extension("part");
    let mut file = tokio::fs::File::create(&part).await?;
    let mut stream = resp.bytes_stream();
    let mut written = 0u64;
    while let Some(chunk) = stream.next().await {
        let chunk = chunk?;
        written += chunk.len() as u64;
        file.write_all(&chunk).await?;
    }
    file.flush().await?;
    drop(file);
    if written == 0 {
        let _ = tokio::fs::remove_file(&part).await;
        bail!("VoiceStudio a renvoyé un fichier vide.");
    }
    tokio::fs::rename(&part, dest).await?;
    Ok(kind)
}

/// Contenu d'un fichier produit par VoiceStudio (écoute dans l'application).
pub async fn media(core: &Core, path: &str) -> AppResult<Vec<u8>> {
    let path = media_path(path)?;
    let (http, c) = ready(core).await?;
    let rb = req(&http, &c, Method::GET, &path).timeout(Duration::from_secs(600));
    let bytes = check(send(&c, rb).await?).await?.bytes().await?.to_vec();
    if bytes.is_empty() {
        bail!("VoiceStudio a renvoyé un fichier vide.");
    }
    Ok(bytes)
}

/// Enregistre un fichier produit par VoiceStudio à l'endroit choisi.
pub async fn export_media(core: &Core, path: &str, dest: &Path) -> AppResult<()> {
    let path = media_path(path)?;
    let (http, c) = ready(core).await?;
    download_to(&http, &c, &path, &[], dest).await?;
    Ok(())
}

/// Enregistrement d'origine d'une voix (clonée) ou son extrait de référence.
pub async fn profile_audio(core: &Core, id: &str) -> AppResult<Vec<u8>> {
    let (http, c) = ready(core).await?;
    let rb = req(&http, &c, Method::GET, &format!("/profiles/{}/audio", segment(id))).timeout(Duration::from_secs(120));
    let bytes = check(send(&c, rb).await?).await?.bytes().await?.to_vec();
    if bytes.is_empty() {
        bail!("Cette voix n'a pas d'enregistrement d'origine.");
    }
    Ok(bytes)
}

// ───────────────────────────── Synthèse et historique ─────────────────────────────

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct SpeakRequest {
    pub text: String,
    /// default (voix par défaut du moteur) | profile (voix enregistrée) | preset (voix intégrée au moteur)
    pub voice_kind: String,
    pub voice_id: String,
    /// Moteur ; vide : moteur actif de VoiceStudio.
    pub engine: String,
    /// Code ISO de la langue ; vide : détection automatique.
    pub language: String,
    pub speed: f32,
    pub seed: Option<i64>,
    /// Description d'une voix à créer (essais de « Concevoir »).
    pub instruct: String,
}

/// Un enregistrement de l'historique de VoiceStudio.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Take {
    pub id: String,
    pub text: String,
    /// clone | design | convert | sfx...
    pub mode: String,
    pub language: Option<String>,
    pub profile_id: Option<String>,
    pub instruct: Option<String>,
    /// Fichier dans VoiceStudio (servi sous /audio/).
    pub audio_path: String,
    pub duration: Option<f64>,
    pub seed: Option<i64>,
    pub starred: bool,
    /// Horodatage Unix (secondes).
    pub created_at: Option<i64>,
}

fn uses_engine_voice(r: &SpeakRequest) -> bool {
    !matches!(r.voice_kind.as_str(), "profile" | "preset") || r.voice_id.trim().is_empty()
}

/// Champs du formulaire `POST /generate`.
pub fn speak_fields(r: &SpeakRequest) -> AppResult<Vec<(&'static str, String)>> {
    let text = r.text.trim();
    if text.is_empty() {
        bail!("Écris le texte à faire lire.");
    }
    if text.chars().count() > MAX_SPEAK_CHARS {
        bail!("Texte trop long ({MAX_SPEAK_CHARS} caractères au maximum). Pour un texte plus long, utilise « Livre audio ».");
    }
    let mut f = vec![("text", text.to_string())];
    let lang = r.language.trim();
    // « Auto » doit être explicite : sinon VoiceStudio reprend la langue enregistrée avec la voix.
    f.push(("language", if lang.is_empty() { "Auto".into() } else { lang.to_string() }));
    let speed = if r.speed > 0.0 { r.speed.clamp(0.5, 2.0) } else { 1.0 };
    f.push(("speed", format!("{speed}")));
    if !r.engine.trim().is_empty() {
        f.push(("engine", r.engine.trim().to_string()));
    }
    let id = r.voice_id.trim();
    match r.voice_kind.as_str() {
        "profile" if !id.is_empty() => f.push(("profile_id", id.to_string())),
        "preset" if !id.is_empty() => f.push(("preset_voice", id.to_string())),
        _ => {}
    }
    let engine_voice = uses_engine_voice(r);
    let instruct = r.instruct.trim();
    if engine_voice && !instruct.is_empty() {
        f.push(("instruct", instruct.to_string()));
    }
    // Voix par défaut : graine fixe, la même voix d'un essai à l'autre (comme pour les vidéos).
    let seed = r.seed.or((engine_voice && instruct.is_empty()).then_some(DEFAULT_SEED as i64));
    if let Some(s) = seed {
        f.push(("seed", s.to_string()));
    }
    Ok(f)
}

/// Ce que `POST /generate` annonce dans ses en-têtes.
pub fn take_from_headers(h: &HeaderMap, r: &SpeakRequest) -> AppResult<Take> {
    let get = |k: &str| h.get(k).and_then(|v| v.to_str().ok()).map(str::trim).filter(|s| !s.is_empty()).map(String::from);
    let audio_path = get("x-audio-path").ok_or_else(|| AppError::Msg("VoiceStudio n'a pas renvoyé le fichier audio.".into()))?;
    let instruct = r.instruct.trim();
    Ok(Take {
        id: get("x-audio-id").unwrap_or_else(|| audio_path.clone()),
        text: r.text.trim().to_string(),
        mode: if uses_engine_voice(r) && !instruct.is_empty() { "design" } else { "clone" }.into(),
        language: Some(r.language.trim().to_string()).filter(|l| !l.is_empty()),
        profile_id: (r.voice_kind == "profile").then(|| r.voice_id.trim().to_string()).filter(|s| !s.is_empty()),
        instruct: Some(instruct.to_string()).filter(|s| !s.is_empty()),
        audio_path,
        duration: get("x-audio-duration").and_then(|s| s.parse().ok()),
        seed: get("x-seed").and_then(|s| s.parse().ok()),
        starred: false,
        created_at: Some(crate::util::now()),
    })
}

pub async fn speak_with(http: &reqwest::Client, c: &Conn, r: &SpeakRequest) -> AppResult<Take> {
    let mut form = reqwest::multipart::Form::new();
    for (k, v) in speak_fields(r)? {
        form = form.text(k, v);
    }
    // Le premier appel peut charger le modèle ; un long texte est lu morceau par morceau.
    let rb = req(http, c, Method::POST, "/generate").multipart(form).timeout(Duration::from_secs(3600));
    let resp = check(send(c, rb).await?).await?;
    let take = take_from_headers(resp.headers(), r)?;
    // L'audio arrive aussi dans la réponse ; l'interface le relit depuis /audio au besoin.
    let _ = resp.bytes().await;
    Ok(take)
}

/// Fait lire un texte (rangé ensuite dans l'historique de VoiceStudio).
pub async fn speak(core: &Core, r: &SpeakRequest) -> AppResult<Take> {
    speak_fields(r)?;
    let (http, c) = ready(core).await?;
    speak_with(&http, &c, r).await
}

fn epoch(v: &Value) -> Option<i64> {
    if let Some(f) = v.as_f64() {
        return Some(f as i64);
    }
    let s = v.as_str()?.trim();
    chrono::DateTime::parse_from_rfc3339(s)
        .map(|d| d.timestamp())
        .ok()
        .or_else(|| chrono::NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M:%S").ok().map(|d| d.and_utc().timestamp()))
        .or_else(|| chrono::NaiveDateTime::parse_from_str(s, "%Y-%m-%dT%H:%M:%S%.f").ok().map(|d| d.and_utc().timestamp()))
}

pub fn parse_take(v: &Value) -> Option<Take> {
    let audio_path = opt_text(&v["audio_path"])?;
    Some(Take {
        id: opt_text(&v["id"]).or_else(|| v["id"].as_i64().map(|n| n.to_string())).unwrap_or_else(|| audio_path.clone()),
        text: v["text"].as_str().unwrap_or("").trim().to_string(),
        mode: opt_text(&v["mode"]).unwrap_or_else(|| "clone".into()),
        language: opt_text(&v["language"]).filter(|l| !l.eq_ignore_ascii_case("auto")),
        profile_id: opt_text(&v["profile_id"]),
        instruct: opt_text(&v["instruct"]),
        audio_path,
        duration: v["duration_seconds"].as_f64(),
        seed: v["seed"].as_i64(),
        starred: match &v["starred"] {
            Value::Bool(b) => *b,
            Value::Number(n) => n.as_f64().unwrap_or(0.0) != 0.0,
            _ => false,
        },
        created_at: epoch(&v["created_at"]),
    })
}

/// Historique (`GET /history`), le plus récent d'abord.
pub fn parse_history(v: &Value) -> Vec<Take> {
    let list = v.as_array().or_else(|| v["items"].as_array()).or_else(|| v["history"].as_array());
    let mut takes: Vec<Take> = list.map(|a| a.iter().filter_map(parse_take).collect()).unwrap_or_default();
    takes.sort_by(|a, b| b.created_at.cmp(&a.created_at));
    takes
}

pub async fn history(core: &Core) -> AppResult<Vec<Take>> {
    let (http, c) = ready(core).await?;
    let rb = req(&http, &c, Method::GET, "/history").query(&[("text_limit", "2000")]).timeout(Duration::from_secs(30));
    Ok(parse_history(&json_of(send(&c, rb).await?).await?))
}

pub async fn history_delete(core: &Core, id: &str) -> AppResult<()> {
    let (http, c) = ready(core).await?;
    let rb = req(&http, &c, Method::DELETE, &format!("/history/{}", segment(id))).timeout(Duration::from_secs(30));
    check(send(&c, rb).await?).await?;
    Ok(())
}

pub async fn history_star(core: &Core, id: &str, starred: bool) -> AppResult<()> {
    let (http, c) = ready(core).await?;
    let rb = req(&http, &c, Method::PUT, &format!("/history/{}/starred", segment(id)))
        .json(&json!({ "starred": starred }))
        .timeout(Duration::from_secs(30));
    check(send(&c, rb).await?).await?;
    Ok(())
}

pub async fn history_clear(core: &Core) -> AppResult<()> {
    let (http, c) = ready(core).await?;
    check(send(&c, req(&http, &c, Method::DELETE, "/history").timeout(Duration::from_secs(60))).await?).await?;
    Ok(())
}

// ───────────────────────────── Transcription d'un fichier ─────────────────────────────

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct TranscribeOptions {
    /// Code ISO ; vide : détection automatique.
    pub language: String,
    /// Distinguer les personnes qui parlent.
    pub speakers: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TranscriptLine {
    pub start: f64,
    pub end: f64,
    pub text: String,
    pub speaker: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FileTranscript {
    pub text: String,
    pub lines: Vec<TranscriptLine>,
    pub language: Option<String>,
    pub duration: Option<f64>,
    pub engine: Option<String>,
    pub warning: Option<String>,
}

pub fn parse_file_transcript(v: &Value) -> FileTranscript {
    let lines: Vec<TranscriptLine> = v["segments"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|s| {
                    let text = s["text"].as_str()?.trim().to_string();
                    if text.is_empty() {
                        return None;
                    }
                    Some(TranscriptLine {
                        start: s["start"].as_f64().unwrap_or(0.0),
                        end: s["end"].as_f64().unwrap_or(0.0),
                        speaker: opt_text(&s["speaker"]),
                        text,
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    let text = opt_text(&v["text"]).unwrap_or_else(|| lines.iter().map(|l| l.text.as_str()).collect::<Vec<_>>().join(" "));
    FileTranscript {
        text,
        lines,
        language: opt_text(&v["language"]),
        duration: v["duration_s"].as_f64(),
        engine: opt_text(&v["engine"]),
        warning: v
            .get("diarization_error")
            .filter(|e| !e.is_null())
            .map(|_| "Les personnes qui parlent n'ont pas pu être distinguées (modèle absent de VoiceStudio).".to_string()),
    }
}

/// Transcrit un fichier audio ou vidéo (texte minuté, personnes qui parlent en option).
pub async fn transcribe_file(core: &Core, path: &Path, opts: &TranscribeOptions) -> AppResult<FileTranscript> {
    let (source, temp) = sound_only(core, path).await?;
    let result = async {
        let (http, c) = ready(core).await?;
        let mut form = reqwest::multipart::Form::new().text("mode", "accurate").part("audio", file_part(&source).await?);
        if !opts.language.trim().is_empty() {
            form = form.text("language", opts.language.trim().to_string());
        }
        if opts.speakers {
            form = form.text("diarize", "true");
        }
        let rb = req(&http, &c, Method::POST, "/transcribe").multipart(form).timeout(Duration::from_secs(7200));
        Ok(parse_file_transcript(&json_of(send(&c, rb).await?).await?))
    }
    .await;
    if let Some(t) = temp {
        let _ = std::fs::remove_file(t);
    }
    result
}

// ───────────────────────────── Outils ─────────────────────────────

/// Fichier produit par un outil (changeur de voix, effet sonore, nettoyage).
#[derive(Debug, Clone, Serialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct Output {
    pub id: Option<String>,
    /// Fichier dans VoiceStudio (servi sous /audio/).
    pub audio_path: String,
    /// Vidéo avec la nouvelle voix (changeur de voix appliqué à une vidéo).
    pub video_path: Option<String>,
    pub text: Option<String>,
    pub duration: Option<f64>,
    pub note: Option<String>,
}

fn served_name(url: &Value) -> Option<String> {
    let u = opt_text(url)?;
    let rest = u.split(['?', '#']).next().unwrap_or("").trim_start_matches("/audio/").trim_start_matches('/').to_string();
    (!rest.is_empty()).then_some(rest)
}

/// Réponse du changeur de voix ou des effets sonores (`{audio_url, video_url, text, duration_s...}`).
pub fn parse_output(v: &Value) -> AppResult<Output> {
    let audio_path = served_name(&v["audio_url"])
        .or_else(|| opt_text(&v["audio_path"]))
        .ok_or_else(|| AppError::Msg("VoiceStudio n'a pas renvoyé de fichier.".into()))?;
    Ok(Output {
        id: opt_text(&v["id"]),
        audio_path,
        video_path: served_name(&v["video_url"]),
        text: opt_text(&v["text"]),
        duration: v["duration_s"].as_f64(),
        note: opt_text(&v["message"]).or_else(|| {
            v["notes"].as_array().map(|n| n.iter().filter_map(opt_text).collect::<Vec<_>>().join(" ")).filter(|s| !s.is_empty())
        }),
    })
}

/// Vidéos acceptées par le changeur de voix (la vidéo revient avec la nouvelle voix).
const CONVERT_VIDEOS: [&str; 4] = ["mp4", "mov", "m4v", "mkv"];

/// Changeur de voix : un enregistrement (ou une vidéo) redit avec une voix enregistrée.
pub async fn convert(core: &Core, path: &Path, profile_id: &str, keep_delivery: bool) -> AppResult<Output> {
    if profile_id.trim().is_empty() {
        bail!("Choisis la voix à appliquer.");
    }
    if !path.exists() {
        bail!("Fichier introuvable : {}", path.display());
    }
    let ext = crate::util::ext_of(path);
    if crate::util::is_video_ext(&ext) && !CONVERT_VIDEOS.contains(&ext.as_str()) {
        bail!("Vidéo non prise en charge : choisis un fichier MP4, MOV, M4V ou MKV.");
    }
    let (http, c) = ready(core).await?;
    let form = reqwest::multipart::Form::new()
        .part("audio", file_part(path).await?)
        .text("profile_id", profile_id.trim().to_string())
        .text("match_duration", "true")
        .text("keep_delivery", keep_delivery.to_string());
    let rb = req(&http, &c, Method::POST, "/convert").multipart(form).timeout(Duration::from_secs(7200));
    parse_output(&json_of(send(&c, rb).await?).await?)
}

#[derive(Debug, Clone, Serialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct SfxStatus {
    pub available: bool,
    pub installed: bool,
    pub supported: bool,
    /// Pourquoi la fabrication est bloquée (en anglais, venant de VoiceStudio).
    pub reason: Option<String>,
    pub reason_code: Option<String>,
    pub min_seconds: f64,
    pub max_seconds: f64,
    pub default_seconds: f64,
    pub download_bytes: Option<u64>,
}

pub fn parse_sfx_status(v: &Value) -> SfxStatus {
    SfxStatus {
        available: v["available"].as_bool().unwrap_or(false),
        installed: v["installed"].as_bool().unwrap_or(false),
        supported: v["supported"].as_bool().unwrap_or(true),
        reason: opt_text(&v["reason"]),
        reason_code: opt_text(&v["reason_code"]),
        min_seconds: v["min_seconds"].as_f64().unwrap_or(1.0),
        max_seconds: v["max_seconds"].as_f64().unwrap_or(30.0),
        default_seconds: v["default_seconds"].as_f64().unwrap_or(10.0),
        download_bytes: v["download_bytes"].as_u64(),
    }
}

/// État du modèle d'effets sonores (à installer dans VoiceStudio).
pub async fn sfx_status(core: &Core) -> AppResult<SfxStatus> {
    let (http, c) = ready(core).await?;
    let resp = send(&c, req(&http, &c, Method::GET, "/api/sfx/status").timeout(Duration::from_secs(30))).await?;
    if resp.status() == reqwest::StatusCode::NOT_FOUND {
        return Ok(SfxStatus {
            supported: false,
            reason_code: Some("old_version".into()),
            max_seconds: 30.0,
            min_seconds: 1.0,
            default_seconds: 10.0,
            ..Default::default()
        });
    }
    Ok(parse_sfx_status(&json_of(resp).await?))
}

/// Fabrique un effet sonore à partir d'une description (en anglais, de préférence).
pub async fn sfx(core: &Core, prompt: &str, duration: f64, seed: Option<i64>) -> AppResult<Output> {
    let prompt = prompt.trim();
    if prompt.is_empty() {
        bail!("Décris le son à fabriquer.");
    }
    let (http, c) = ready(core).await?;
    let mut body = json!({ "prompt": prompt, "duration": duration.clamp(1.0, 60.0) });
    if let Some(s) = seed {
        body["seed"] = json!(s);
    }
    let rb = req(&http, &c, Method::POST, "/api/sfx/generate").json(&body).timeout(Duration::from_secs(1800));
    parse_output(&json_of(send(&c, rb).await?).await?)
}

/// Nettoie un enregistrement : garde la voix, retire la musique et le bruit de fond.
pub async fn clean(core: &Core, path: &Path) -> AppResult<Output> {
    let (source, temp) = sound_only(core, path).await?;
    let result = async {
        let (http, c) = ready(core).await?;
        let form = reqwest::multipart::Form::new().part("audio", file_part(&source).await?);
        let rb = req(&http, &c, Method::POST, "/clean-audio").multipart(form).timeout(Duration::from_secs(3600));
        let resp = check(send(&c, rb).await?).await?;
        let name = resp
            .headers()
            .get("x-clean-filename")
            .and_then(|v| v.to_str().ok())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(String::from)
            .ok_or_else(|| AppError::Msg("VoiceStudio n'a pas renvoyé l'enregistrement nettoyé.".into()))?;
        let _ = resp.bytes().await;
        Ok(Output { audio_path: name, ..Default::default() })
    }
    .await;
    if let Some(t) = temp {
        let _ = std::fs::remove_file(t);
    }
    result
}

// ───────────────────────────── Livre audio : import et chapitres ─────────────────────────────

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct BookImport {
    /// Texte avec un titre « # » devant chaque chapitre.
    pub text: String,
    pub chapters: u64,
}

/// Importe un livre (.txt, .md, .epub, .pdf) : texte découpé en chapitres.
pub async fn book_import(core: &Core, path: &Path) -> AppResult<BookImport> {
    if !path.exists() {
        bail!("Fichier introuvable : {}", path.display());
    }
    let (http, c) = ready(core).await?;
    let form = reqwest::multipart::Form::new().part("file", file_part(path).await?);
    let rb = req(&http, &c, Method::POST, "/audiobook/import").multipart(form).timeout(Duration::from_secs(600));
    let v = json_of(send(&c, rb).await?).await?;
    let text = opt_text(&v["text"]).ok_or_else(|| AppError::Msg("Aucun texte trouvé dans ce fichier.".into()))?;
    Ok(BookImport { text, chapters: v["chapters"].as_u64().unwrap_or(0) })
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct BookChapter {
    pub title: String,
    pub chars: u64,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct BookPlan {
    pub chapters: Vec<BookChapter>,
    pub chars: u64,
}

pub fn parse_book_plan(v: &Value) -> BookPlan {
    let chapters: Vec<BookChapter> = v["chapters"]
        .as_array()
        .map(|a| {
            a.iter()
                .map(|ch| BookChapter {
                    title: opt_text(&ch["title"]).unwrap_or_default(),
                    chars: ch["char_count"].as_u64().unwrap_or(0),
                })
                .collect()
        })
        .unwrap_or_default();
    let chars = v["char_count"].as_u64().unwrap_or_else(|| chapters.iter().map(|c| c.chars).sum());
    BookPlan { chapters, chars }
}

/// Chapitres que VoiceStudio va lire (aperçu, sans rien fabriquer).
pub async fn book_plan(core: &Core, text: &str) -> AppResult<BookPlan> {
    if text.trim().is_empty() {
        return Ok(BookPlan { chapters: vec![], chars: 0 });
    }
    let (http, c) = ready(core).await?;
    let rb = req(&http, &c, Method::POST, "/audiobook/plan").json(&json!({ "text": text })).timeout(Duration::from_secs(60));
    Ok(parse_book_plan(&json_of(send(&c, rb).await?).await?))
}

#[cfg(test)]
mod tests {
    use super::super::fake::*;
    use super::*;
    use std::sync::Arc;

    fn field<'a>(f: &'a [(&str, String)], k: &str) -> Option<&'a str> {
        f.iter().find(|(n, _)| *n == k).map(|(_, v)| v.as_str())
    }

    #[test]
    fn speak_form_fields() {
        let mut r = SpeakRequest { text: "  Salut  ".into(), speed: 3.0, ..Default::default() };
        let f = speak_fields(&r).unwrap();
        assert_eq!(field(&f, "text"), Some("Salut"));
        assert_eq!(field(&f, "language"), Some("Auto"));
        assert_eq!(field(&f, "speed"), Some("2"));
        assert_eq!(field(&f, "seed"), Some("42"));
        assert!(field(&f, "profile_id").is_none() && field(&f, "engine").is_none());

        r.voice_kind = "profile".into();
        r.voice_id = "a1b2".into();
        r.language = "fr".into();
        r.engine = "voxcpm2".into();
        r.instruct = "female".into();
        let f = speak_fields(&r).unwrap();
        assert_eq!(field(&f, "profile_id"), Some("a1b2"));
        assert_eq!(field(&f, "language"), Some("fr"));
        assert_eq!(field(&f, "engine"), Some("voxcpm2"));
        // Une voix enregistrée garde sa propre description et sa graine.
        assert!(field(&f, "instruct").is_none() && field(&f, "seed").is_none());

        let design = SpeakRequest { text: "Essai".into(), instruct: "female, elderly".into(), seed: Some(7), ..Default::default() };
        let f = speak_fields(&design).unwrap();
        assert_eq!(field(&f, "instruct"), Some("female, elderly"));
        assert_eq!(field(&f, "seed"), Some("7"));

        let preset = SpeakRequest { text: "x".into(), voice_kind: "preset".into(), voice_id: "expr-voice-2-f".into(), ..Default::default() };
        assert_eq!(field(&speak_fields(&preset).unwrap(), "preset_voice"), Some("expr-voice-2-f"));

        assert!(speak_fields(&SpeakRequest::default()).is_err());
        let long = SpeakRequest { text: "a".repeat(MAX_SPEAK_CHARS + 1), ..Default::default() };
        assert!(speak_fields(&long).unwrap_err().to_string().contains("Livre audio"));
    }

    #[test]
    fn media_paths() {
        assert_eq!(media_path("take 1.wav").unwrap(), "/audio/take%201.wav");
        assert_eq!(media_path("/audio/history/x.wav?v=2").unwrap(), "/audio/history/x.wav");
        assert!(media_path("../secret").is_err());
        assert!(media_path("/audio/").is_err());
        assert!(media_path("a\\b.wav").is_err());
    }

    #[test]
    fn history_shapes() {
        let v = json!([
            {"id": "a1", "text": "Bonjour", "mode": "clone", "language": "Auto", "profile_id": null, "audio_path": "a1.wav",
             "duration_seconds": 1.5, "generation_time": 0.4, "seed": 42, "starred": 1, "created_at": 1765000000.5},
            {"id": "b2", "text": "Salut", "mode": "design", "language": "French", "instruct": "female", "audio_path": "b2.wav",
             "starred": false, "created_at": "2026-12-08T10:00:00"},
            {"id": "c3", "text": "sans fichier"}
        ]);
        let h = parse_history(&v);
        assert_eq!(h.len(), 2);
        assert_eq!(h[0].id, "b2");
        assert_eq!(h[0].language.as_deref(), Some("French"));
        assert_eq!(h[0].instruct.as_deref(), Some("female"));
        assert!(h[1].starred);
        assert_eq!(h[1].language, None);
        assert_eq!(h[1].created_at, Some(1765000000));
        assert_eq!(h[1].duration, Some(1.5));
    }

    #[test]
    fn tool_outputs() {
        let o = parse_output(&json!({"audio_url": "/audio/conv_1.wav", "video_url": "/audio/conv_1.mp4", "text": "Salut",
            "duration_s": 2.0, "id": "conv_1", "notes": ["background kept"]}))
        .unwrap();
        assert_eq!(o.audio_path, "conv_1.wav");
        assert_eq!(o.video_path.as_deref(), Some("conv_1.mp4"));
        assert_eq!(o.note.as_deref(), Some("background kept"));
        assert!(parse_output(&json!({"video_url": null})).is_err());

        let st = parse_sfx_status(&json!({"installed": false, "available": false, "supported": true, "reason": "Not installed",
            "reason_code": "not_installed", "min_seconds": 1, "max_seconds": 30, "default_seconds": 10, "download_bytes": 4800000000u64}));
        assert!(!st.available && st.supported);
        assert_eq!(st.reason_code.as_deref(), Some("not_installed"));
        assert_eq!(st.max_seconds, 30.0);

        let t = parse_file_transcript(&json!({"text": "Bonjour à tous", "segments": [
            {"start": 0.0, "end": 1.2, "text": " Bonjour ", "speaker": "SPEAKER_00"}, {"start": 1.2, "end": 1.3, "text": " "}
        ], "language": "fr", "duration_s": 4.2, "engine": "whisper", "diarization_error": "model_missing"}));
        assert_eq!(t.lines.len(), 1);
        assert_eq!(t.lines[0].text, "Bonjour");
        assert_eq!(t.lines[0].speaker.as_deref(), Some("SPEAKER_00"));
        assert!(t.warning.is_some());

        let plan = parse_book_plan(&json!({"chapters": [{"title": "Un", "char_count": 120, "spans": []},
            {"title": "Deux", "char_count": 80, "spans": []}], "chapter_count": 2, "char_count": 200}));
        assert_eq!(plan.chapters.len(), 2);
        assert_eq!(plan.chapters[1].title, "Deux");
        assert_eq!(plan.chars, 200);
    }

    #[tokio::test]
    async fn speak_reads_headers_and_history() {
        let (url, seen) = fake_server_raw(Arc::new(|r: &Seen| match (r.method.as_str(), r.path.as_str()) {
            ("POST", "/generate") => Reply::bytes("audio/wav", b"RIFFfake")
                .header("X-Audio-Id", "take-7")
                .header("X-Audio-Path", "take-7.wav")
                .header("X-Audio-Duration", "2.5")
                .header("X-Seed", "42"),
            ("GET", "/audio/take-7.wav") => Reply::bytes("audio/wav", b"RIFFfake"),
            _ => Reply::json(404, "{}"),
        }))
        .await;
        let c = Conn::new(&url, None);
        let r = SpeakRequest { text: "Bonjour".into(), voice_kind: "profile".into(), voice_id: "p1".into(), language: "fr".into(), ..Default::default() };
        let take = speak_with(&test_client(), &c, &r).await.unwrap();
        assert_eq!(take.id, "take-7");
        assert_eq!(take.audio_path, "take-7.wav");
        assert_eq!(take.duration, Some(2.5));
        assert_eq!(take.profile_id.as_deref(), Some("p1"));
        let body = seen.lock().unwrap()[0].body_text();
        assert!(body.contains("name=\"profile_id\"") && body.contains("p1"));
        assert!(body.contains("name=\"language\"\r\n\r\nfr"));

        let dir = tempfile::tempdir().unwrap();
        let dest = dir.path().join("sous-dossier").join("essai.wav");
        let kind = download_to(&test_client(), &c, &media_path("take-7.wav").unwrap(), &[], &dest).await.unwrap();
        assert_eq!(kind, "audio/wav");
        assert_eq!(std::fs::read(&dest).unwrap(), b"RIFFfake");
        assert!(!dest.with_extension("part").exists());
    }
}
