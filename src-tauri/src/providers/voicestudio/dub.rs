//! Doublage d'une vidéo (ou d'un enregistrement) avec VoiceStudio : envoi, préparation (voix séparée du
//! fond), transcription, traduction (par l'IA de MyIAStudio ou par VoiceStudio), lecture avec la voix
//! d'origine de chaque personne (ou une voix enregistrée), puis enregistrement dans le dossier de sortie.

use super::jobs::{failure_text, free_path, or_cancel, output_folder, start, Job, Report, SseReader, Tracker, IDLE};
use super::tools::{download_to, file_part};
use super::{check, json_of, opt_text, ready, req, segment, send, Conn};
use crate::bail;
use crate::error::{AppError, AppResult};
use crate::providers::{llm, LlmRequest, Part};
use crate::state::{Core, Shared};
use reqwest::Method;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Répliques traduites par l'IA en une fois.
const AI_BATCH: usize = 60;

fn yes() -> bool {
    true
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct DubRequest {
    /// Vidéo ou enregistrement à doubler.
    pub path: String,
    /// Langue du doublage (code ISO).
    pub target: String,
    /// Langue parlée dans la vidéo (code ISO) ; vide : détection automatique.
    pub source: String,
    /// Voix enregistrée pour tout le doublage ; vide : la voix d'origine de chaque personne.
    pub voice_id: String,
    /// ai (IA de MyIAStudio) | voicestudio
    pub translator: String,
    /// Garder la musique et les bruits de fond.
    #[serde(default = "yes")]
    pub keep_background: bool,
    /// Nombre de personnes qui parlent ; 0 : détection automatique.
    pub speakers: u32,
}

/// Une réplique transcrite.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Line {
    pub id: String,
    pub start: f64,
    pub end: f64,
    pub text: String,
    pub speaker: Option<String>,
    /// Voix d'origine repérée par VoiceStudio (« auto:Speaker 1 »).
    pub profile_id: Option<String>,
}

/// Répliques de l'événement `final` de la transcription.
pub fn parse_lines(v: &Value) -> Vec<Line> {
    v.as_array()
        .map(|a| {
            a.iter()
                .enumerate()
                .filter_map(|(i, s)| {
                    let text = s["text"].as_str()?.trim().to_string();
                    if text.is_empty() {
                        return None;
                    }
                    Some(Line {
                        id: opt_text(&s["id"]).unwrap_or_else(|| format!("seg_{i}")),
                        start: s["start"].as_f64().unwrap_or(0.0),
                        end: s["end"].as_f64().unwrap_or(0.0),
                        text,
                        speaker: opt_text(&s["speaker_id"]).or_else(|| opt_text(&s["speaker"])),
                        profile_id: opt_text(&s["profile_id"]),
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Code de langue utilisable par VoiceStudio dans un nom de piste.
pub fn lang_token(code: &str) -> String {
    let t: String = code.trim().chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_').take(32).collect();
    if t.is_empty() {
        "und".into()
    } else {
        t.to_lowercase()
    }
}

/// Même langue (« fr » et « fr-CA » comptent pareil).
pub fn same_language(a: &str, b: &str) -> bool {
    let head = |s: &str| s.trim().to_lowercase().split(['-', '_']).next().unwrap_or("").to_string();
    !head(a).is_empty() && head(a) == head(b)
}

/// Nom de la langue, pour l'IA de traduction.
pub fn language_name(code: &str) -> String {
    let name = match code.trim().to_lowercase().split(['-', '_']).next().unwrap_or("") {
        "fr" => "français",
        "en" => "anglais",
        "es" => "espagnol",
        "de" => "allemand",
        "it" => "italien",
        "pt" => "portugais",
        "nl" => "néerlandais",
        "ar" => "arabe",
        "ru" => "russe",
        "zh" => "chinois",
        "ja" => "japonais",
        "ko" => "coréen",
        "hi" => "hindi",
        "tr" => "turc",
        "pl" => "polonais",
        "uk" => "ukrainien",
        "sv" => "suédois",
        "ro" => "roumain",
        "el" => "grec",
        "id" => "indonésien",
        "vi" => "vietnamien",
        "he" => "hébreu",
        "" => return "à détecter".into(),
        _ => return code.trim().to_string(),
    };
    name.to_string()
}

/// Corps de `POST /dub/generate/{job}` ; renvoie aussi le nombre de répliques sans voix d'origine repérée.
pub fn generate_body(lines: &[Line], texts: &[String], target: &str, voice_id: &str) -> (Value, usize) {
    let voice = voice_id.trim();
    let mut missing = 0;
    let segments: Vec<Value> = lines
        .iter()
        .zip(texts)
        .map(|(l, text)| {
            let profile = if !voice.is_empty() {
                voice.to_string()
            } else {
                l.profile_id.clone().unwrap_or_else(|| {
                    missing += 1;
                    String::new()
                })
            };
            json!({ "start": l.start, "end": l.end, "text": text, "profile_id": profile })
        })
        .collect();
    let code = lang_token(target);
    let body = json!({
        "segments": segments,
        "segment_ids": lines.iter().map(|l| l.id.clone()).collect::<Vec<_>>(),
        "language": code,
        "language_code": code,
        // Chaque réplique tient dans le temps de l'originale (comme dans l'application VoiceStudio).
        "timing_strategy": "strict_slot",
    });
    (body, missing)
}

// ───────────────────────────── Traduction ─────────────────────────────

/// Qui traduit les répliques.
pub enum Translator<'a> {
    /// Même langue : les répliques sont relues telles quelles.
    Keep,
    /// Traduction de VoiceStudio (`/dub/translate`, moteur réglé dans VoiceStudio).
    VoiceStudio,
    /// IA de MyIAStudio (modèle du script).
    Ai(&'a Core),
}

pub fn ai_prompt(source: &str, target: &str) -> String {
    format!(
        "Tu traduis les répliques d'une vidéo pour la doubler.\n\
         Langue d'origine : {}. Langue du doublage : {}.\n\
         Règles :\n\
         - garde le sens, le ton et le niveau de langue de chaque réplique ;\n\
         - chaque réplique traduite doit pouvoir se dire dans le même temps que l'originale (durée donnée en secondes) : raccourcis si besoin ;\n\
         - garde les noms propres ; ne fusionne pas et ne découpe pas les répliques ;\n\
         - écris pour être lu à voix haute (pas d'abréviations ni de symboles à prononcer).\n\
         Réponds uniquement en JSON : {{\"lines\": [{{\"id\": \"...\", \"text\": \"...\"}}]}}, avec exactement les mêmes id, dans le même ordre.",
        language_name(source),
        language_name(target)
    )
}

/// Traductions renvoyées (par l'IA ou par VoiceStudio), rangées par réplique.
pub fn translations_by_id(v: &Value, key: &str) -> HashMap<String, String> {
    v[key]
        .as_array()
        .map(|a| {
            a.iter()
                .filter(|t| t.get("error").map_or(true, Value::is_null))
                .filter_map(|t| {
                    let id = opt_text(&t["id"]).or_else(|| t["id"].as_i64().map(|n| n.to_string()))?;
                    Some((id, opt_text(&t["text"])?))
                })
                .collect()
        })
        .unwrap_or_default()
}

async fn translate_ai(core: &Core, lines: &[Line], source: &str, target: &str, report: &dyn Report) -> AppResult<HashMap<String, String>> {
    let (model, note) = llm::resolve(core, &core.settings().script)?;
    if let Some(n) = note {
        report.note(&n);
    }
    let system = ai_prompt(source, target);
    let mut out = HashMap::new();
    for (i, chunk) in lines.chunks(AI_BATCH).enumerate() {
        let items: Vec<Value> =
            chunk.iter().map(|l| json!({ "id": l.id, "text": l.text, "seconds": ((l.end - l.start).max(0.0) * 10.0).round() / 10.0 })).collect();
        let request = LlmRequest { system: system.clone(), parts: vec![Part::Text(json!({ "lines": items }).to_string())], json: true, max_tokens: 8000 };
        let raw = or_cancel(report.cancel(), llm::generate(core, &model, &request)).await?;
        out.extend(translations_by_id(&crate::util::extract_json(&raw)?, "lines"));
        report.progress(((i + 1) * AI_BATCH).min(lines.len()) as f64 / lines.len() as f64, None);
    }
    Ok(out)
}

async fn translate_vs(http: &reqwest::Client, c: &Conn, job_id: &str, lines: &[Line], source: &str, target: &str, report: &dyn Report) -> AppResult<HashMap<String, String>> {
    let segments: Vec<Value> = lines
        .iter()
        .map(|l| json!({ "id": l.id, "text": l.text, "slot_seconds": (l.end - l.start).max(0.0), "start": l.start, "end": l.end }))
        .collect();
    let mut body = json!({ "segments": segments, "target_lang": lang_token(target), "job_id": job_id });
    if !source.trim().is_empty() {
        body["source_lang"] = json!(lang_token(source));
    }
    let rb = req(http, c, Method::POST, "/dub/translate").json(&body).timeout(Duration::from_secs(3600));
    let v = or_cancel(report.cancel(), async { json_of(send(c, rb).await?).await }).await?;
    Ok(translations_by_id(&v, "translated"))
}

// ───────────────────────────── Étapes ─────────────────────────────

/// Ce qui est en cours chez VoiceStudio (pour l'arrêter si besoin).
#[derive(Default)]
struct Remote {
    job_id: Option<String>,
    tasks: Vec<String>,
}

/// Arrête tout ce qui tourne encore chez VoiceStudio pour ce doublage (sans effet si c'est déjà fini).
async fn stop_remote(http: &reqwest::Client, c: &Conn, remote: &Remote) {
    let mut paths: Vec<String> = remote.tasks.iter().map(|t| format!("/tasks/cancel/{}", segment(t))).collect();
    if let Some(job) = &remote.job_id {
        paths.push(format!("/dub/abort/{}", segment(job)));
    }
    for p in paths {
        let _ = send(c, req(http, c, Method::POST, &p).timeout(Duration::from_secs(10))).await;
    }
}

/// Suit une tâche de fond de VoiceStudio (`/tasks/stream/{id}`) ; `on_event` renvoie `true` à la fin attendue.
async fn follow_task(
    http: &reqwest::Client,
    c: &Conn,
    task_id: &str,
    report: &dyn Report,
    what: &str,
    mut on_event: impl FnMut(&str, &Value) -> bool,
) -> AppResult<()> {
    let cancel = report.cancel();
    let rb = req(http, c, Method::GET, &format!("/tasks/stream/{}", segment(task_id)));
    let resp = check(or_cancel(cancel, send(c, rb)).await?).await?;
    let mut sse = SseReader::new(resp, IDLE);
    while let Some(ev) = sse.next(cancel).await? {
        match ev.event.as_str() {
            "cancelled" => return Err(AppError::Cancelled),
            "error" => bail!("{what} : {}", failure_text(&ev.data)),
            "warning" => report.note(&failure_text(&ev.data)),
            name => {
                if on_event(name, &ev.data) {
                    return Ok(());
                }
            }
        }
    }
    bail!("{what} : VoiceStudio s'est arrêté avant la fin.")
}

async fn upload(http: &reqwest::Client, c: &Conn, r: &DubRequest, path: &Path, input: &str, report: &dyn Report) -> AppResult<(String, String)> {
    report.stage(if input == "video" { "Envoi de la vidéo à VoiceStudio" } else { "Envoi de l'enregistrement à VoiceStudio" }, None);
    let mut form = reqwest::multipart::Form::new()
        .part("video", file_part(path).await?)
        .text("input_type", input.to_string())
        // Séparer la voix du fond donne une transcription et une voix d'origine plus propres.
        .text("separate_background", "true");
    if !r.source.trim().is_empty() {
        form = form.text("source_lang", lang_token(&r.source));
    }
    let rb = req(http, c, Method::POST, "/dub/upload").multipart(form).timeout(Duration::from_secs(7200));
    let v = or_cancel(report.cancel(), async { json_of(send(c, rb).await?).await }).await?;
    let job = opt_text(&v["job_id"]).ok_or_else(|| AppError::Msg("VoiceStudio n'a pas créé le doublage.".into()))?;
    let task = opt_text(&v["task_id"]).unwrap_or_else(|| format!("prep_{job}"));
    Ok((job, task))
}

async fn prepare(http: &reqwest::Client, c: &Conn, task: &str, report: &dyn Report) -> AppResult<()> {
    report.stage("Préparation", None);
    follow_task(http, c, task, report, "Préparation impossible", |name, d| match name {
        "extract_start" => {
            report.stage("Extraction du son", None);
            false
        }
        "demucs_start" => {
            report.stage("Séparation de la voix et du fond", Some(0.0));
            false
        }
        "demucs_progress" => {
            report.progress(d["percent"].as_f64().unwrap_or(0.0) / 100.0, None);
            false
        }
        "scene_start" => {
            report.stage("Analyse des plans", None);
            false
        }
        "ready" | "done" => true,
        _ => false,
    })
    .await
}

/// Transcrit (avec repérage des voix) ; renvoie les répliques et la langue parlée.
async fn transcribe(http: &reqwest::Client, c: &Conn, job: &str, speakers: u32, report: &dyn Report) -> AppResult<(Vec<Line>, String)> {
    let cancel = report.cancel();
    report.stage("Transcription", Some(0.0));
    let mut rb = req(http, c, Method::GET, &format!("/dub/transcribe-stream/{}", segment(job)));
    if speakers > 0 {
        rb = rb.query(&[("num_speakers", speakers.min(20).to_string())]);
    }
    let resp = check(or_cancel(cancel, send(c, rb)).await?).await?;
    let mut sse = SseReader::new(resp, IDLE);
    let mut result: Option<(Vec<Line>, String)> = None;
    while let Some(ev) = sse.next(cancel).await? {
        let d = &ev.data;
        match ev.event.as_str() {
            "segments" => {
                if let Some(p) = d["progress"].as_f64() {
                    // La transcription fait l'essentiel ; le repérage des voix suit.
                    report.progress(p * 0.9, None);
                }
            }
            "warning" => report.note(&failure_text(d)),
            "error" => bail!("Transcription impossible : {}", failure_text(d)),
            "aborted" => return Err(AppError::Cancelled),
            "final" => {
                report.progress(1.0, None);
                result = Some((parse_lines(&d["segments"]), d["source_lang"].as_str().unwrap_or("").trim().to_string()));
            }
            "done" => break,
            _ => {}
        }
    }
    result.ok_or_else(|| AppError::Msg("Transcription impossible : VoiceStudio s'est arrêté avant la fin.".into()))
}

async fn translate(
    http: &reqwest::Client,
    c: &Conn,
    job: &str,
    lines: &[Line],
    source: &str,
    target: &str,
    translator: &Translator<'_>,
    report: &dyn Report,
) -> AppResult<Vec<String>> {
    let found = match translator {
        Translator::Keep => return Ok(lines.iter().map(|l| l.text.clone()).collect()),
        Translator::VoiceStudio => {
            report.stage("Traduction par VoiceStudio", None);
            translate_vs(http, c, job, lines, source, target, report).await?
        }
        Translator::Ai(core) => {
            report.stage("Traduction par l'IA", Some(0.0));
            translate_ai(core, lines, source, target, report).await?
        }
    };
    let missing = lines.iter().filter(|l| !found.contains_key(&l.id)).count();
    if missing == lines.len() {
        bail!("La traduction n'a rien donné : réessaie, ou choisis l'autre traducteur.");
    }
    if missing > 0 {
        report.note(&format!("{missing} réplique(s) n'ont pas été traduites : elles sont lues dans la langue d'origine."));
    }
    Ok(lines.iter().map(|l| found.get(&l.id).cloned().unwrap_or_else(|| l.text.clone())).collect())
}

async fn generate(http: &reqwest::Client, c: &Conn, job: &str, body: &Value, report: &dyn Report, remote: &mut Remote) -> AppResult<()> {
    report.stage("Lecture des répliques", Some(0.0));
    let rb = req(http, c, Method::POST, &format!("/dub/generate/{}", segment(job))).json(body).timeout(Duration::from_secs(600));
    let v = or_cancel(report.cancel(), async { json_of(send(c, rb).await?).await }).await?;
    let task = opt_text(&v["task_id"]).ok_or_else(|| AppError::Msg("VoiceStudio n'a pas lancé la lecture des répliques.".into()))?;
    remote.tasks.push(task.clone());
    follow_task(http, c, &task, report, "Lecture des répliques impossible", |name, d| match name {
        "progress" | "segment_ready" => {
            let total = d["total"].as_u64().unwrap_or(0);
            if total > 0 {
                let current = d["current"].as_u64().unwrap_or(0).min(total);
                report.progress(current as f64 / total as f64, Some(format!("Réplique {current} sur {total}")));
            }
            false
        }
        "assembling" => {
            report.stage("Assemblage", None);
            false
        }
        "done" => true,
        _ => false,
    })
    .await
}

/// Doublage complet ; renvoie le fichier enregistré dans `dest_dir`.
pub async fn run_with(http: &reqwest::Client, c: &Conn, r: &DubRequest, dest_dir: &Path, translator: Translator<'_>, report: &dyn Report) -> AppResult<PathBuf> {
    let path = PathBuf::from(r.path.trim());
    let input = input_type(&path)?;
    let mut remote = Remote::default();
    let result = async {
        let (job, task) = upload(http, c, r, &path, input, report).await?;
        remote.job_id = Some(job.clone());
        remote.tasks.push(task.clone());
        prepare(http, c, &task, report).await?;
        let (lines, detected) = transcribe(http, c, &job, r.speakers, report).await?;
        if lines.is_empty() {
            bail!("Aucune parole trouvée : il n'y a rien à doubler.");
        }
        let source = if r.source.trim().is_empty() { detected } else { r.source.trim().to_string() };
        let translator = if same_language(&source, &r.target) { Translator::Keep } else { translator };
        if matches!(translator, Translator::Keep) {
            report.note("Même langue : les répliques sont relues sans traduction.");
        }
        let texts = translate(http, c, &job, &lines, &source, &r.target, &translator, report).await?;
        let (body, missing) = generate_body(&lines, &texts, &r.target, &r.voice_id);
        if missing > 0 {
            report.note(&format!(
                "La voix d'origine n'a pas été reprise pour {missing} réplique(s) (passage trop court ou trop bruité) : voix par défaut à la place."
            ));
        }
        generate(http, c, &job, &body, report, &mut remote).await?;
        report.stage("Enregistrement du fichier", None);
        let code = lang_token(&r.target);
        let ext = if input == "video" { "mp4" } else { "mp3" };
        let stem = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "Doublage".into());
        let dest = free_path(dest_dir, &format!("{stem} ({})", code.to_uppercase()), ext);
        let mut query = vec![
            ("preserve_bg", r.keep_background.to_string()),
            ("include_tracks", code.clone()),
            ("default_track", code.clone()),
        ];
        if input == "audio" {
            query.push(("out_format", "mp3".into()));
        }
        or_cancel(report.cancel(), download_to(http, c, &format!("/dub/download/{}", segment(&job)), &query, &dest)).await?;
        Ok(dest)
    }
    .await;
    if result.is_err() && remote.job_id.is_some() {
        stop_remote(http, c, &remote).await;
    }
    result
}

/// video | audio, d'après l'extension du fichier.
pub fn input_type(path: &Path) -> AppResult<&'static str> {
    if !path.exists() {
        bail!("Fichier introuvable : {}", path.display());
    }
    let ext = crate::util::ext_of(path);
    if crate::util::is_video_ext(&ext) {
        Ok("video")
    } else if crate::util::is_audio_ext(&ext) {
        Ok("audio")
    } else {
        bail!("Choisis une vidéo (MP4, MOV, MKV, WEBM) ou un enregistrement (MP3, WAV, M4A, OGG, FLAC).")
    }
}

/// Traduction confiée à l'IA de MyIAStudio : langue parlée différente, ou encore inconnue (détection automatique).
fn needs_ai(r: &DubRequest) -> bool {
    r.translator != "voicestudio" && !same_language(&r.source, &r.target)
}

/// Lance un doublage (suivi dans la liste des travaux).
pub async fn start_dub(core: &Shared, r: DubRequest) -> AppResult<Job> {
    if lang_token(&r.target) == "und" {
        bail!("Choisis la langue du doublage.");
    }
    let path = PathBuf::from(r.path.trim());
    input_type(&path)?;
    // Sans clé d'IA, mieux vaut le dire tout de suite qu'après la séparation et la transcription.
    if needs_ai(&r) {
        if let Err(e) = llm::resolve(core, &core.settings().script) {
            bail!("{e} Tu peux aussi choisir la traduction « VoiceStudio », qui marche sans clé.");
        }
    }
    ready(core).await?;
    let title = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "Doublage".into());
    Ok(start(core, "dub", &format!("{title} → {}", language_name(&r.target)), move |t: Tracker| async move {
        let (http, c) = ready(t.core()).await?;
        let dest_dir = output_folder(t.core(), "Doublages");
        let translator = if r.translator == "voicestudio" { Translator::VoiceStudio } else { Translator::Ai(t.core()) };
        run_with(&http, &c, &r, &dest_dir, translator, &t).await
    }))
}

#[cfg(test)]
mod tests {
    use super::super::fake::*;
    use super::super::jobs::tests::Recorder;
    use super::*;
    use std::sync::Arc;

    #[test]
    fn lines_and_languages() {
        let lines = parse_lines(&json!([
            {"id": "s00001", "start": 0.5, "end": 2.0, "text": " Bonjour ", "speaker_id": "Speaker 1", "profile_id": "auto:Speaker 1"},
            {"id": "s00002", "start": 2.0, "end": 2.2, "text": "  "},
            {"start": 3.0, "end": 4.0, "text": "Salut"}
        ]));
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].text, "Bonjour");
        assert_eq!(lines[0].speaker.as_deref(), Some("Speaker 1"));
        assert_eq!(lines[1].id, "seg_2");
        assert_eq!(lines[1].profile_id, None);

        assert!(same_language("fr", "FR-ca") && !same_language("", "") && !same_language("en", "fr"));
        assert_eq!(lang_token(" pt-BR "), "pt-br");
        assert_eq!(lang_token("../x"), "x");
        assert_eq!(lang_token(""), "und");
        assert_eq!(language_name("es"), "espagnol");
        assert_eq!(language_name("sw"), "sw");
        assert!(ai_prompt("", "en").contains("Langue d'origine : à détecter. Langue du doublage : anglais."));

        let (body, missing) = generate_body(&lines, &["Hello".into(), "Hi".into()], "en", "");
        assert_eq!(missing, 1);
        assert_eq!(body["segments"][0]["profile_id"], "auto:Speaker 1");
        assert_eq!(body["segments"][0]["text"], "Hello");
        assert_eq!(body["segment_ids"], json!(["s00001", "seg_2"]));
        assert_eq!(body["language_code"], "en");
        let (body, missing) = generate_body(&lines, &["a".into(), "b".into()], "en", "p9");
        assert_eq!(missing, 0);
        assert_eq!(body["segments"][1]["profile_id"], "p9");

        let t = translations_by_id(&json!({"translated": [{"id": "a", "text": "Hi"}, {"id": "b", "text": "x", "error": "empty translation"}, {"id": 3, "text": "Yo"}]}), "translated");
        assert_eq!(t.get("a").map(String::as_str), Some("Hi"));
        assert!(!t.contains_key("b"));
        assert_eq!(t.get("3").map(String::as_str), Some("Yo"));
    }

    fn dub_server(fail_generation: bool) -> RawHandler {
        Arc::new(move |r: &Seen| {
            let p = r.path.as_str();
            match r.method.as_str() {
                "POST" if p == "/dub/upload" => Reply::json(202, json!({"job_id": "j1", "task_id": "prep_j1", "filename": "clip.mp4"}).to_string()),
                "GET" if p.starts_with("/tasks/stream/prep_j1") => Reply::sse(&[
                    json!({"type": "extract_start"}),
                    json!({"type": "demucs_start"}),
                    json!({"type": "demucs_progress", "percent": 50}),
                    json!({"type": "warning", "reason": "Scene detection skipped"}),
                    json!({"type": "ready", "job_id": "j1", "duration": 4.0}),
                ]),
                "GET" if p.starts_with("/dub/transcribe-stream/j1") => Reply::sse_named(&[
                    ("start", json!({"duration": 4.0, "chunks": 1})),
                    ("segments", json!({"progress": 1.0, "segments": []})),
                    ("final", json!({"source_lang": "fr", "segments": [
                        {"id": "s00001", "start": 0.0, "end": 1.5, "text": "Bonjour à tous", "speaker_id": "Speaker 1", "profile_id": "auto:Speaker 1"},
                        {"id": "s00002", "start": 2.0, "end": 3.5, "text": "On commence", "speaker_id": "Speaker 1"}
                    ]})),
                    ("done", json!({})),
                ]),
                "POST" if p == "/dub/translate" => Reply::json(200, json!({"translated": [{"id": "s00001", "text": "Hello everyone"}, {"id": "s00002", "text": "Let's start"}], "target_lang": "en"}).to_string()),
                "POST" if p == "/dub/generate/j1" => Reply::json(200, json!({"task_id": "dub_j1_x"}).to_string()),
                "GET" if p.starts_with("/tasks/stream/dub_j1_x") => {
                    if fail_generation {
                        Reply::sse(&[json!({"type": "error", "error": "CUDA out of memory", "reason": "CUDA out of memory", "hint": "Close other apps"})])
                    } else {
                        Reply::sse(&[
                            json!({"type": "progress", "current": 1, "total": 2, "text": "Hello"}),
                            json!({"type": "progress", "current": 2, "total": 2, "text": "Let's"}),
                            json!({"type": "assembling"}),
                            json!({"type": "done", "language_code": "en", "tracks": ["en"]}),
                        ])
                    }
                }
                "GET" if p.starts_with("/dub/download/j1") => Reply::bytes("video/mp4", b"MP4!"),
                "POST" => Reply::json(200, "{}"),
                _ => Reply::json(404, "{}"),
            }
        })
    }

    fn clip(dir: &Path) -> PathBuf {
        let p = dir.join("clip.mp4");
        std::fs::write(&p, b"fake video").unwrap();
        p
    }

    #[tokio::test]
    async fn full_dub_with_voicestudio_translation() {
        let (url, seen) = fake_server_raw(dub_server(false)).await;
        let dir = tempfile::tempdir().unwrap();
        let r = DubRequest { path: clip(dir.path()).to_string_lossy().to_string(), target: "en".into(), keep_background: true, ..Default::default() };
        let rec = Recorder::default();
        let out = run_with(&test_client(), &Conn::new(&url, None), &r, &dir.path().join("out"), Translator::VoiceStudio, &rec).await.unwrap();
        assert_eq!(out.file_name().unwrap(), "clip (EN).mp4");
        assert_eq!(std::fs::read(&out).unwrap(), b"MP4!");

        let stages = rec.stages.lock().unwrap().clone();
        for s in ["Envoi de la vidéo à VoiceStudio", "Séparation de la voix et du fond", "Transcription", "Traduction par VoiceStudio", "Lecture des répliques", "Assemblage"] {
            assert!(stages.contains(&s.to_string()), "{s} absent de {stages:?}");
        }
        let notes = rec.notes.lock().unwrap().clone();
        assert!(notes.iter().any(|n| n == "Scene detection skipped"), "{notes:?}");
        assert!(notes.iter().any(|n| n.contains("pour 1 réplique(s)")), "{notes:?}");

        let seen = seen.lock().unwrap().clone();
        let upload = seen.iter().find(|s| s.path == "/dub/upload").unwrap();
        assert!(upload.body_text().contains("name=\"input_type\"\r\n\r\nvideo"));
        let translate = seen.iter().find(|s| s.path == "/dub/translate").unwrap().body_text();
        assert!(translate.contains("\"target_lang\":\"en\"") && translate.contains("\"source_lang\":\"fr\""), "{translate}");
        let generate = seen.iter().find(|s| s.path == "/dub/generate/j1").unwrap().body_text();
        assert!(generate.contains("Hello everyone") && generate.contains("auto:Speaker 1") && generate.contains("strict_slot"), "{generate}");
        let download = seen.iter().find(|s| s.path.starts_with("/dub/download/j1")).unwrap();
        assert!(download.path.contains("include_tracks=en") && download.path.contains("preserve_bg=true"), "{}", download.path);
        assert!(!seen.iter().any(|s| s.path.starts_with("/dub/abort")), "pas d'arrêt quand tout va bien");
    }

    #[test]
    fn ai_translation_only_when_languages_differ() {
        let r = |translator: &str, source: &str, target: &str| DubRequest {
            translator: translator.into(),
            source: source.into(),
            target: target.into(),
            ..Default::default()
        };
        assert!(needs_ai(&r("ai", "", "en")));
        assert!(needs_ai(&r("ai", "fr", "en")));
        assert!(!needs_ai(&r("ai", "fr", "fr-CA")));
        assert!(!needs_ai(&r("voicestudio", "fr", "en")));
    }

    #[tokio::test]
    async fn same_language_skips_translation() {
        let (url, seen) = fake_server_raw(dub_server(false)).await;
        let dir = tempfile::tempdir().unwrap();
        let r = DubRequest { path: clip(dir.path()).to_string_lossy().to_string(), target: "fr".into(), voice_id: "p9".into(), ..Default::default() };
        let rec = Recorder::default();
        run_with(&test_client(), &Conn::new(&url, None), &r, dir.path(), Translator::VoiceStudio, &rec).await.unwrap();
        let seen = seen.lock().unwrap().clone();
        assert!(!seen.iter().any(|s| s.path == "/dub/translate"));
        let generate = seen.iter().find(|s| s.path == "/dub/generate/j1").unwrap().body_text();
        assert!(generate.contains("Bonjour à tous") && generate.contains("\"profile_id\":\"p9\""), "{generate}");
    }

    #[tokio::test]
    async fn failure_stops_voicestudio_work() {
        let (url, seen) = fake_server_raw(dub_server(true)).await;
        let dir = tempfile::tempdir().unwrap();
        let r = DubRequest { path: clip(dir.path()).to_string_lossy().to_string(), target: "en".into(), ..Default::default() };
        let err = run_with(&test_client(), &Conn::new(&url, None), &r, dir.path(), Translator::VoiceStudio, &Recorder::default()).await.unwrap_err();
        assert!(err.to_string().contains("CUDA out of memory (Close other apps)"), "{err}");
        let paths: Vec<String> = seen.lock().unwrap().iter().map(|s| s.path.clone()).collect();
        assert!(paths.contains(&"/dub/abort/j1".to_string()) && paths.contains(&"/tasks/cancel/dub_j1_x".to_string()), "{paths:?}");
    }

    #[tokio::test]
    async fn cancel_during_preparation() {
        let (url, seen) = fake_server_raw(dub_server(false)).await;
        let dir = tempfile::tempdir().unwrap();
        let r = DubRequest { path: clip(dir.path()).to_string_lossy().to_string(), target: "en".into(), ..Default::default() };
        let rec = Recorder { cancel_on: Some("Séparation de la voix et du fond".into()), ..Default::default() };
        let err = run_with(&test_client(), &Conn::new(&url, None), &r, dir.path(), Translator::VoiceStudio, &rec).await.unwrap_err();
        assert!(matches!(err, AppError::Cancelled), "{err}");
        let paths: Vec<String> = seen.lock().unwrap().iter().map(|s| s.path.clone()).collect();
        assert!(paths.contains(&"/tasks/cancel/prep_j1".to_string()) && paths.contains(&"/dub/abort/j1".to_string()), "{paths:?}");
        assert!(!paths.iter().any(|p| p.starts_with("/dub/transcribe")), "{paths:?}");
    }

    #[test]
    fn rejects_unknown_files() {
        let dir = tempfile::tempdir().unwrap();
        let doc = dir.path().join("notes.txt");
        std::fs::write(&doc, b"x").unwrap();
        assert!(input_type(&doc).unwrap_err().to_string().contains("Choisis une vidéo"));
        assert!(input_type(&dir.path().join("absent.mp4")).is_err());
        let song = dir.path().join("voix.wav");
        std::fs::write(&song, b"x").unwrap();
        assert_eq!(input_type(&song).unwrap(), "audio");
    }
}
