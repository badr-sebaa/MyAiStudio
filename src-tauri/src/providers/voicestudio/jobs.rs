//! Travaux longs de l'onglet VoiceStudio (livre audio, doublage) : suivis en direct, annulables, toujours
//! visibles après un changement de page. Le fichier produit est rangé dans le dossier de sortie, sous
//! « VoiceStudio ».

use super::tools::download_to;
use super::{ready, req, send, Conn, DEFAULT_SEED};
use crate::bail;
use crate::error::{AppError, AppResult};
use crate::state::{Core, Shared};
use reqwest::Method;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;
use tokio_util::sync::CancellationToken;

/// Événement envoyé à l'interface à chaque changement d'un travail.
pub const EVENT: &str = "voicestudio-job";
/// Travaux gardés dans la liste (les plus anciens terminés disparaissent).
const KEEP: usize = 30;
/// Sans nouvelles de VoiceStudio pendant ce temps, le suivi s'arrête.
pub const IDLE: Duration = Duration::from_secs(30 * 60);

// ───────────────────────────── Registre ─────────────────────────────

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Job {
    pub id: String,
    /// book | dub
    pub kind: String,
    pub title: String,
    /// running | done | error | cancelled
    pub status: String,
    /// Étape en cours, en clair.
    pub stage: String,
    /// Avancement de l'étape (0 à 1) ; absent quand la durée est inconnue.
    pub progress: Option<f64>,
    /// Précision sur l'étape (chapitre, réplique, temps restant...).
    pub detail: Option<String>,
    /// Fichier produit, sur l'ordinateur.
    pub output: Option<String>,
    pub error: Option<String>,
    /// Remarques en cours de route.
    pub notes: Vec<String>,
    pub started_at: i64,
    pub finished_at: Option<i64>,
}

struct Entry {
    job: Job,
    cancel: CancellationToken,
}

fn registry() -> &'static Mutex<Vec<Entry>> {
    static JOBS: OnceLock<Mutex<Vec<Entry>>> = OnceLock::new();
    JOBS.get_or_init(Default::default)
}

/// Travaux de la session, le plus récent d'abord.
pub fn list() -> Vec<Job> {
    let mut jobs: Vec<Job> = registry().lock().map(|r| r.iter().map(|e| e.job.clone()).collect()).unwrap_or_default();
    jobs.sort_by(|a, b| b.started_at.cmp(&a.started_at));
    jobs
}

/// Demande l'arrêt d'un travail (il s'arrête proprement, VoiceStudio compris).
pub fn cancel(id: &str) -> bool {
    let Ok(r) = registry().lock() else { return false };
    match r.iter().find(|e| e.job.id == id && e.job.status == "running") {
        Some(e) => {
            e.cancel.cancel();
            true
        }
        None => false,
    }
}

/// Retire de la liste un travail terminé (le fichier produit reste sur l'ordinateur).
pub fn dismiss(id: &str) {
    if let Ok(mut r) = registry().lock() {
        r.retain(|e| e.job.id != id || e.job.status == "running");
    }
}

fn register(job: Job, cancel: CancellationToken) {
    if let Ok(mut r) = registry().lock() {
        r.push(Entry { job, cancel });
        // Les plus anciens travaux terminés laissent la place.
        while r.len() > KEEP {
            match r.iter().position(|e| e.job.status != "running") {
                Some(i) => {
                    r.remove(i);
                }
                None => break,
            }
        }
    }
}

fn update(id: &str, f: impl FnOnce(&mut Job)) -> Option<Job> {
    let mut r = registry().lock().ok()?;
    let e = r.iter_mut().find(|e| e.job.id == id)?;
    f(&mut e.job);
    Some(e.job.clone())
}

// ───────────────────────────── Suivi ─────────────────────────────

/// Ce qu'un travail raconte en cours de route (l'interface, ou un relevé dans les tests).
pub trait Report: Send + Sync {
    /// Nouvelle étape (l'avancement repart de zéro, ou est inconnu).
    fn stage(&self, stage: &str, progress: Option<f64>);
    /// Avancement dans l'étape en cours.
    fn progress(&self, progress: f64, detail: Option<String>);
    /// Remarque à garder (affichée avec le résultat).
    fn note(&self, note: &str);
    /// Jeton d'annulation du travail.
    fn cancel(&self) -> &CancellationToken;
}

/// Suivi d'un travail lancé depuis l'interface : chaque changement est envoyé à l'écran.
#[derive(Clone)]
pub struct Tracker {
    core: Shared,
    id: String,
    cancel: CancellationToken,
}

impl Tracker {
    fn send(&self, f: impl FnOnce(&mut Job)) {
        if let Some(job) = update(&self.id, f) {
            self.core.emit(EVENT, job);
        }
    }

    pub fn core(&self) -> &Core {
        &self.core
    }
}

impl Report for Tracker {
    fn stage(&self, stage: &str, progress: Option<f64>) {
        self.send(|j| {
            j.stage = stage.to_string();
            j.progress = progress.map(|p| p.clamp(0.0, 1.0));
            j.detail = None;
        });
    }

    fn progress(&self, progress: f64, detail: Option<String>) {
        self.send(|j| {
            j.progress = Some(progress.clamp(0.0, 1.0));
            if detail.is_some() {
                j.detail = detail;
            }
        });
    }

    fn note(&self, note: &str) {
        self.send(|j| {
            if !j.notes.iter().any(|n| n == note) {
                j.notes.push(note.to_string());
            }
        });
    }

    fn cancel(&self) -> &CancellationToken {
        &self.cancel
    }
}

/// Lance un travail en arrière-plan ; `run` renvoie le fichier produit.
pub fn start<F, Fut>(core: &Shared, kind: &str, title: &str, run: F) -> Job
where
    F: FnOnce(Tracker) -> Fut + Send + 'static,
    Fut: Future<Output = AppResult<PathBuf>> + Send + 'static,
{
    let cancel = CancellationToken::new();
    let job = Job {
        id: crate::util::new_id(),
        kind: kind.to_string(),
        title: title.trim().to_string(),
        status: "running".into(),
        stage: "Connexion à VoiceStudio".into(),
        progress: None,
        detail: None,
        output: None,
        error: None,
        notes: vec![],
        started_at: crate::util::now(),
        finished_at: None,
    };
    register(job.clone(), cancel.clone());
    core.emit(EVENT, job.clone());
    let tracker = Tracker { core: core.clone(), id: job.id.clone(), cancel };
    tauri::async_runtime::spawn(async move {
        let result = run(tracker.clone()).await;
        let now = crate::util::now();
        tracker.send(|j| {
            j.finished_at = Some(now);
            j.detail = None;
            match result {
                Ok(path) => {
                    j.status = "done".into();
                    j.stage = "Terminé".into();
                    j.progress = Some(1.0);
                    j.output = Some(path.to_string_lossy().to_string());
                }
                Err(AppError::Cancelled) => {
                    j.status = "cancelled".into();
                    j.stage = "Arrêté".into();
                    j.progress = None;
                }
                Err(e) => {
                    j.status = "error".into();
                    j.progress = None;
                    j.error = Some(e.to_string());
                }
            }
        });
    });
    job
}

/// Attend `fut`, ou s'arrête aussitôt si le travail est annulé (la requête en cours est abandonnée).
pub(super) async fn or_cancel<T>(cancel: &CancellationToken, fut: impl Future<Output = AppResult<T>>) -> AppResult<T> {
    tokio::select! {
        biased;
        _ = cancel.cancelled() => Err(AppError::Cancelled),
        r = fut => r,
    }
}

// ───────────────────────────── Flux d'événements (SSE) ─────────────────────────────

/// Un événement envoyé par VoiceStudio pendant un travail.
#[derive(Debug, Clone, PartialEq)]
pub struct Sse {
    /// Nom de l'événement (`event:`), sinon le champ `type` des données.
    pub event: String,
    pub data: Value,
}

/// Lit un bloc d'événement (`event: x` / `data: {...}` ; les lignes `:` sont des signes de vie).
pub fn parse_frame(frame: &str) -> Option<Sse> {
    let mut name: Option<String> = None;
    let mut data: Vec<&str> = vec![];
    for line in frame.lines() {
        if line.starts_with(':') {
            continue;
        }
        if let Some(v) = line.strip_prefix("event:") {
            name = Some(v.trim().to_string()).filter(|s| !s.is_empty());
        } else if let Some(v) = line.strip_prefix("data:") {
            data.push(v.strip_prefix(' ').unwrap_or(v));
        }
    }
    if data.is_empty() {
        return None;
    }
    let data: Value = serde_json::from_str(&data.join("\n")).ok()?;
    let event = name.or_else(|| data["type"].as_str().map(String::from)).unwrap_or_else(|| "message".into());
    Some(Sse { event, data })
}

pub struct SseReader {
    resp: reqwest::Response,
    buf: Vec<u8>,
    idle: Duration,
    ended: bool,
}

impl SseReader {
    pub fn new(resp: reqwest::Response, idle: Duration) -> SseReader {
        SseReader { resp, buf: Vec::new(), idle, ended: false }
    }

    fn pop_frame(&mut self) -> Option<String> {
        let end = self.buf.windows(2).position(|w| w == b"\n\n")?;
        let frame = String::from_utf8_lossy(&self.buf[..end]).to_string();
        self.buf.drain(..end + 2);
        Some(frame)
    }

    /// Événement suivant ; `None` à la fin du flux. S'arrête aussitôt si le travail est annulé.
    pub async fn next(&mut self, cancel: &CancellationToken) -> AppResult<Option<Sse>> {
        loop {
            if cancel.is_cancelled() {
                return Err(AppError::Cancelled);
            }
            while let Some(frame) = self.pop_frame() {
                if let Some(ev) = parse_frame(&frame) {
                    return Ok(Some(ev));
                }
            }
            if self.ended {
                let rest = String::from_utf8_lossy(&std::mem::take(&mut self.buf)).to_string();
                return Ok(parse_frame(&rest));
            }
            let chunk = tokio::select! {
                biased;
                _ = cancel.cancelled() => return Err(AppError::Cancelled),
                r = tokio::time::timeout(self.idle, self.resp.chunk()) => match r {
                    Err(_) => bail!(
                        "VoiceStudio ne donne plus de nouvelles depuis {} minutes : vérifie qu'il est toujours ouvert.",
                        self.idle.as_secs() / 60
                    ),
                    Ok(Err(e)) => return Err(AppError::Msg(format!("Liaison avec VoiceStudio interrompue : {e}"))),
                    Ok(Ok(None)) => None,
                    Ok(Ok(Some(bytes))) => Some(bytes),
                },
            };
            match chunk {
                // Fins de ligne Windows : on ne garde que \n.
                Some(bytes) => self.buf.extend(bytes.iter().copied().filter(|b| *b != b'\r')),
                None => self.ended = true,
            }
        }
    }
}

/// Message d'un événement d'échec de VoiceStudio (`reason`, `error`, `detail`, avec le conseil `hint`).
pub fn failure_text(data: &Value) -> String {
    let pick = |v: &Value| -> Option<String> {
        match v {
            Value::String(s) if !s.trim().is_empty() => Some(s.trim().to_string()),
            Value::Object(_) => v["message"].as_str().or_else(|| v["reason"].as_str()).map(|s| s.trim().to_string()),
            _ => None,
        }
    };
    let main = pick(&data["reason"])
        .or_else(|| pick(&data["error"]))
        .or_else(|| pick(&data["detail"]))
        .or_else(|| pick(&data["message"]))
        .unwrap_or_else(|| "erreur inconnue".into());
    match data["hint"].as_str().map(str::trim).filter(|h| !h.is_empty() && !main.contains(*h)) {
        Some(h) => format!("{main} ({h})"),
        None => main,
    }
}

// ───────────────────────────── Fichiers produits ─────────────────────────────

/// Nom de fichier sans caractères interdits (Windows compris).
pub fn safe_file_name(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| if matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') || c.is_control() { ' ' } else { c })
        .collect();
    let cleaned = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    let cleaned = cleaned.trim_matches(|c: char| c == '.' || c == ' ').to_string();
    let short: String = cleaned.chars().take(120).collect();
    if short.is_empty() {
        "VoiceStudio".into()
    } else {
        short
    }
}

/// Chemin libre dans `dir` : « nom.ext », sinon « nom (2).ext »...
pub fn free_path(dir: &Path, name: &str, ext: &str) -> PathBuf {
    let base = safe_file_name(name);
    let first = dir.join(format!("{base}.{ext}"));
    if !first.exists() {
        return first;
    }
    (2..10_000).map(|i| dir.join(format!("{base} ({i}).{ext}"))).find(|p| !p.exists()).unwrap_or(first)
}

/// Dossier des fichiers produits par l'onglet VoiceStudio (`<sortie>/VoiceStudio/<sous-dossier>`).
pub fn output_folder(core: &Core, sub: &str) -> PathBuf {
    core.output_dir().join("VoiceStudio").join(sub)
}

// ───────────────────────────── Livre audio ─────────────────────────────

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct BookRequest {
    pub title: String,
    pub author: String,
    /// Texte du livre : un titre « # » devant chaque chapitre.
    pub text: String,
    /// Voix enregistrée ; vide : voix par défaut du moteur.
    pub voice_id: String,
    /// Code ISO ; vide : détection automatique.
    pub language: String,
    /// m4b (chapitres, lecteurs de livres audio) | mp3
    pub format: String,
    /// Volume calibré pour l'écoute (norme des livres audio).
    pub master: bool,
}

pub fn book_format(r: &BookRequest) -> &'static str {
    if r.format.trim().eq_ignore_ascii_case("mp3") {
        "mp3"
    } else {
        "m4b"
    }
}

/// Corps de `POST /audiobook`.
pub fn book_body(r: &BookRequest) -> AppResult<Value> {
    if r.text.trim().is_empty() {
        bail!("Ajoute le texte du livre (ou importe un fichier).");
    }
    let mut body = json!({ "text": r.text, "format": book_format(r), "bitrate": "128k" });
    let voice = r.voice_id.trim();
    if voice.is_empty() {
        // Voix par défaut : graine fixe, la même voix d'un chapitre à l'autre.
        body["seed"] = json!(DEFAULT_SEED);
    } else {
        body["default_voice"] = json!(voice);
    }
    if !r.language.trim().is_empty() {
        body["language"] = json!(r.language.trim());
    }
    if r.master {
        body["loudness"] = json!("acx");
    }
    let mut meta = serde_json::Map::new();
    if !r.title.trim().is_empty() {
        meta.insert("title".into(), json!(r.title.trim()));
    }
    if !r.author.trim().is_empty() {
        meta.insert("author".into(), json!(r.author.trim()));
    }
    if !meta.is_empty() {
        body["metadata"] = Value::Object(meta);
    }
    Ok(body)
}

fn minutes_left(eta: f64) -> String {
    let m = (eta / 60.0).ceil().max(1.0) as u64;
    if m >= 60 {
        format!("environ {} h {:02} restantes", m / 60, m % 60)
    } else {
        format!("environ {m} min restante{}", if m > 1 { "s" } else { "" })
    }
}

/// Fabrique le livre audio et l'enregistre dans `dest_dir`.
pub async fn book_with(http: &reqwest::Client, c: &Conn, r: &BookRequest, dest_dir: &Path, report: &dyn Report) -> AppResult<PathBuf> {
    let body = book_body(r)?;
    let cancel = report.cancel().clone();
    report.stage("Préparation du livre", None);
    // Pas de délai global : le flux dure le temps de la lecture. Fermer la liaison arrête VoiceStudio.
    let rb = req(http, c, Method::POST, "/audiobook").json(&body);
    let resp = super::check(or_cancel(&cancel, send(c, rb)).await?).await?;
    let mut sse = SseReader::new(resp, IDLE);
    let mut total = 0u64;
    let mut output: Option<String> = None;
    while let Some(ev) = sse.next(&cancel).await? {
        let d = &ev.data;
        match ev.event.as_str() {
            "started" => {
                total = d["chapters"].as_u64().unwrap_or(0);
                report.stage("Lecture des chapitres", Some(0.0));
            }
            "progress" => {
                let index = d["index"].as_u64().unwrap_or(0);
                total = d["total"].as_u64().unwrap_or(total);
                let fraction = d["fraction"].as_f64().unwrap_or(if total > 0 { index as f64 / total as f64 } else { 0.0 });
                let mut detail = if total > 0 { format!("Chapitre {} sur {total}", (index + 1).min(total)) } else { String::new() };
                if let Some(eta) = d["eta_s"].as_f64().filter(|e| *e > 0.0) {
                    detail = format!("{detail} · {}", minutes_left(eta)).trim_start_matches(" · ").to_string();
                }
                report.progress(fraction, Some(detail).filter(|s| !s.is_empty()));
            }
            "chapter" => {
                let index = d["index"].as_u64().unwrap_or(0);
                total = d["total"].as_u64().unwrap_or(total);
                if total > 0 {
                    let title = d["title"].as_str().unwrap_or("").trim();
                    report.progress((index + 1) as f64 / total as f64, Some(format!("Chapitre {} sur {total} lu{}", index + 1, if title.is_empty() { String::new() } else { format!(" : {title}") })));
                }
            }
            "chapter_error" => {
                let index = d["index"].as_u64().unwrap_or(0);
                report.note(&format!("Le chapitre {} n'a pas pu être lu : {}", index + 1, failure_text(d)));
            }
            "assembling" => report.stage("Assemblage du livre", None),
            "mastering" => report.stage("Réglage du volume", None),
            "stopped" => return Err(AppError::Cancelled),
            "error" => bail!("VoiceStudio n'a pas pu fabriquer le livre : {}", failure_text(d)),
            "done" => {
                if let Some(n) = d["failed_chapters"].as_array().map(|a| a.len()).filter(|n| *n > 0) {
                    report.note(&format!("{n} chapitre(s) manquent dans le livre : VoiceStudio n'a pas pu les lire."));
                }
                output = d["output"].as_str().map(String::from);
                break;
            }
            _ => {}
        }
    }
    drop(sse);
    let name = output.ok_or_else(|| AppError::Msg("VoiceStudio s'est arrêté avant la fin du livre.".into()))?;
    report.stage("Enregistrement du fichier", None);
    let title = if r.title.trim().is_empty() { "Livre audio" } else { r.title.trim() };
    let dest = free_path(dest_dir, title, book_format(r));
    or_cancel(&cancel, download_to(http, c, &super::tools::media_path(&name)?, &[], &dest)).await?;
    Ok(dest)
}

/// Lance la fabrication d'un livre audio (suivie dans la liste des travaux).
pub async fn start_book(core: &Shared, r: BookRequest) -> AppResult<Job> {
    book_body(&r)?;
    // Vérifie tout de suite que VoiceStudio répond (message clair plutôt qu'un travail en erreur).
    ready(core).await?;
    let title = if r.title.trim().is_empty() { "Livre audio".to_string() } else { r.title.trim().to_string() };
    Ok(start(core, "book", &title, move |t: Tracker| async move {
        let (http, c) = ready(t.core()).await?;
        let dest_dir = output_folder(t.core(), "Livres audio");
        book_with(&http, &c, &r, &dest_dir, &t).await
    }))
}

#[cfg(test)]
pub mod tests {
    use super::super::fake::*;
    use super::*;
    use std::sync::Arc;

    /// Relevé des étapes d'un travail (sans interface).
    #[derive(Default)]
    pub struct Recorder {
        pub stages: Mutex<Vec<String>>,
        pub notes: Mutex<Vec<String>>,
        pub last: Mutex<Option<f64>>,
        pub token: CancellationToken,
        /// Annule le travail quand cette étape commence.
        pub cancel_on: Option<String>,
    }

    impl Report for Recorder {
        fn stage(&self, stage: &str, _progress: Option<f64>) {
            self.stages.lock().unwrap().push(stage.to_string());
            if self.cancel_on.as_deref() == Some(stage) {
                self.token.cancel();
            }
        }
        fn progress(&self, progress: f64, _detail: Option<String>) {
            *self.last.lock().unwrap() = Some(progress);
        }
        fn note(&self, note: &str) {
            self.notes.lock().unwrap().push(note.to_string());
        }
        fn cancel(&self) -> &CancellationToken {
            &self.token
        }
    }

    #[test]
    fn frames() {
        assert_eq!(parse_frame(": keepalive"), None);
        let ev = parse_frame("data: {\"type\": \"ready\", \"duration\": 12.5}").unwrap();
        assert_eq!(ev.event, "ready");
        assert_eq!(ev.data["duration"], 12.5);
        let ev = parse_frame("event: final\ndata: {\"segments\": []}").unwrap();
        assert_eq!(ev.event, "final");
        assert_eq!(parse_frame("event: done\ndata: {}").unwrap().event, "done");
        assert_eq!(parse_frame("data: pas du json"), None);
    }

    #[test]
    fn failure_messages() {
        assert_eq!(failure_text(&json!({"type": "error", "error": "all chapters failed", "reason": "all chapters failed"})), "all chapters failed");
        assert_eq!(failure_text(&json!({"reason": "Out of memory", "hint": "Close other apps"})), "Out of memory (Close other apps)");
        assert_eq!(failure_text(&json!({"detail": {"message": "No ASR model"}})), "No ASR model");
        assert_eq!(failure_text(&json!({})), "erreur inconnue");
    }

    #[test]
    fn file_names() {
        assert_eq!(safe_file_name("Mon livre: tome 1/2 ?"), "Mon livre tome 1 2");
        assert_eq!(safe_file_name(" ..."), "VoiceStudio");
        let dir = tempfile::tempdir().unwrap();
        let first = free_path(dir.path(), "Essai", "mp3");
        assert_eq!(first.file_name().unwrap(), "Essai.mp3");
        std::fs::write(&first, b"x").unwrap();
        assert_eq!(free_path(dir.path(), "Essai", "mp3").file_name().unwrap(), "Essai (2).mp3");
    }

    #[test]
    fn book_request_body() {
        let r = BookRequest { text: "# Un\nBonjour".into(), title: "Mon livre".into(), master: true, ..Default::default() };
        let b = book_body(&r).unwrap();
        assert_eq!(b["format"], "m4b");
        assert_eq!(b["seed"], 42);
        assert_eq!(b["loudness"], "acx");
        assert_eq!(b["metadata"]["title"], "Mon livre");
        assert!(b.get("default_voice").is_none() && b.get("language").is_none());
        let r = BookRequest { text: "x".into(), voice_id: "p1".into(), language: "fr".into(), format: "MP3".into(), ..Default::default() };
        let b = book_body(&r).unwrap();
        assert_eq!(b["default_voice"], "p1");
        assert_eq!(b["format"], "mp3");
        assert!(b.get("seed").is_none() && b.get("metadata").is_none());
        assert!(book_body(&BookRequest::default()).is_err());
    }

    #[test]
    fn registry_lifecycle() {
        let token = CancellationToken::new();
        let job = Job {
            id: "test-registry".into(),
            kind: "book".into(),
            title: "t".into(),
            status: "running".into(),
            stage: "x".into(),
            progress: None,
            detail: None,
            output: None,
            error: None,
            notes: vec![],
            started_at: 1,
            finished_at: None,
        };
        register(job.clone(), token.clone());
        dismiss("test-registry");
        assert!(list().iter().any(|j| j.id == "test-registry"), "un travail en cours reste dans la liste");
        assert!(cancel("test-registry"));
        assert!(token.is_cancelled());
        update("test-registry", |j| j.status = "cancelled".into());
        assert!(!cancel("test-registry"));
        dismiss("test-registry");
        assert!(!list().iter().any(|j| j.id == "test-registry"));
    }

    #[tokio::test]
    async fn book_follows_events_and_saves_file() {
        let (url, seen) = fake_server_raw(Arc::new(|r: &Seen| match (r.method.as_str(), r.path.as_str()) {
            ("POST", "/audiobook") => Reply::sse(&[
                json!({"type": "started", "job_id": "ab1", "chapters": 2}),
                json!({"type": "progress", "index": 0, "total": 2, "fraction": 0.25, "eta_s": 90.0}),
                json!({"type": "chapter", "index": 0, "total": 2, "title": "Un", "duration_s": 3.0}),
                json!({"type": "chapter_error", "index": 1, "total": 2, "error": "engine crashed"}),
                json!({"type": "assembling"}),
                json!({"type": "done", "output": "audiobook_ab1.m4b", "chapters": 1, "duration_s": 3.0, "failed_chapters": [1]}),
            ]),
            ("GET", "/audio/audiobook_ab1.m4b") => Reply::bytes("audio/mp4", b"M4B!"),
            _ => Reply::json(404, "{}"),
        }))
        .await;
        let c = Conn::new(&url, None);
        let dir = tempfile::tempdir().unwrap();
        let rec = Recorder::default();
        let r = BookRequest { title: "Mon livre".into(), text: "# Un\nBonjour\n# Deux\nSalut".into(), ..Default::default() };
        let out = book_with(&test_client(), &c, &r, dir.path(), &rec).await.unwrap();
        assert_eq!(out.file_name().unwrap(), "Mon livre.m4b");
        assert_eq!(std::fs::read(&out).unwrap(), b"M4B!");
        let stages = rec.stages.lock().unwrap().clone();
        assert!(stages.contains(&"Lecture des chapitres".to_string()) && stages.contains(&"Assemblage du livre".to_string()));
        let notes = rec.notes.lock().unwrap().clone();
        assert!(notes.iter().any(|n| n.contains("chapitre 2")), "{notes:?}");
        assert!(notes.iter().any(|n| n.contains("1 chapitre(s) manquent")), "{notes:?}");
        let body = seen.lock().unwrap()[0].body_text();
        assert!(body.contains("\"seed\":42"), "{body}");
    }

    #[tokio::test]
    async fn book_error_event_is_reported() {
        let (url, _) = fake_server_raw(Arc::new(|_: &Seen| {
            Reply::sse(&[json!({"type": "error", "error": "all chapters failed to render", "reason": "all 2 chapters failed — no voice", "hint": "Pick a voice"})])
        }))
        .await;
        let rec = Recorder::default();
        let r = BookRequest { text: "x".into(), ..Default::default() };
        let err = book_with(&test_client(), &Conn::new(&url, None), &r, Path::new("/nonexistent"), &rec).await.unwrap_err();
        assert!(err.to_string().contains("no voice (Pick a voice)"), "{err}");
    }

    #[tokio::test]
    async fn cancelled_book_stops_reading() {
        let (url, _) = fake_server_raw(Arc::new(|_: &Seen| Reply::sse(&[json!({"type": "started", "chapters": 3})]))).await;
        let rec = Recorder::default();
        rec.token.cancel();
        let r = BookRequest { text: "x".into(), ..Default::default() };
        let err = book_with(&test_client(), &Conn::new(&url, None), &r, Path::new("/nonexistent"), &rec).await.unwrap_err();
        assert!(matches!(err, AppError::Cancelled));
    }
}
