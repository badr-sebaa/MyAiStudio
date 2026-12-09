//! VoiceStudio (https://voicestudio.sh) : voix gratuites qui tournent sur l'ordinateur de
//! l'utilisateur. C'est une application à part : MyIAStudio utilise son API locale
//! (http://127.0.0.1:3900 par défaut, aucune clé nécessaire sur le même ordinateur) pour
//! la voix off avec minutage (sous-titres synchronisés), le clonage, la création de voix,
//! les voix prêtes à l'emploi et la transcription.
//!
//! L'onglet VoiceStudio (usage seul, hors vidéo) s'appuie aussi sur `tools` (synthèse libre,
//! historique, outils), `jobs` (travaux longs suivis en direct) et `dub` (doublage d'une vidéo).
//! `app` installe l'application et la démarre toute seule, en arrière-plan, quand il le faut.

pub mod app;
pub mod dub;
pub mod jobs;
pub mod tools;

#[cfg(test)]
mod fake;

use super::elevenlabs::{self, TtsOutput};
use super::Transcript;
use crate::bail;
use crate::error::{AppError, AppResult};
use crate::settings::VoiceSettings;
use crate::state::Core;
use crate::util::{api_error_message, truncate};
use base64::Engine as _;
use reqwest::Method;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::{Duration, SystemTime};

pub const DEFAULT_URL: &str = "http://127.0.0.1:3900";
/// Clé d'accès, seulement pour un VoiceStudio installé sur un autre ordinateur.
pub const SECRET: &str = "voicestudio";
/// Nom enregistré pour chaque scène dont la voix vient de VoiceStudio.
pub const LABEL: &str = "VoiceStudio";
/// Si le port 3900 est réservé (Windows), l'application VoiceStudio prend 4900, puis 5900...
const PORTS: [u16; 4] = [3900, 4900, 5900, 6900];
/// Graine fixe pour la voix par défaut du moteur : la même voix d'une scène à l'autre.
const DEFAULT_SEED: u32 = 42;
/// Taille maximale d'un enregistrement envoyé pour un clonage.
const MAX_CLONE_BYTES: u64 = 200 * 1024 * 1024;

// ───────────────────────────── Connexion ─────────────────────────────

/// Adresse de VoiceStudio et clé d'accès éventuelle.
#[derive(Debug, Clone, PartialEq)]
pub struct Conn {
    pub base: String,
    pub key: Option<String>,
}

/// « localhost:3900 », « http://192.168.1.20:3900/ »... → adresse propre.
pub fn normalize_url(url: &str) -> String {
    let mut base = url.trim().trim_end_matches('/').to_string();
    if base.is_empty() {
        return DEFAULT_URL.into();
    }
    if !base.contains("://") {
        base = format!("http://{base}");
    }
    base
}

impl Conn {
    pub fn new(url: &str, key: Option<String>) -> Conn {
        Conn { base: normalize_url(url), key: key.map(|k| k.trim().to_string()).filter(|k| !k.is_empty()) }
    }

    /// Adresse par défaut (VoiceStudio sur cet ordinateur, port habituel).
    fn is_default(&self) -> bool {
        self.base == DEFAULT_URL || self.base == "http://localhost:3900"
    }

    /// Adresses à essayer : celle des réglages, puis, pour l'adresse par défaut, les ports de secours.
    fn candidates(&self) -> Vec<Conn> {
        let mut out = vec![self.clone()];
        if self.is_default() {
            for p in &PORTS[1..] {
                out.push(Conn { base: format!("http://127.0.0.1:{p}"), key: self.key.clone() });
            }
        }
        out
    }

    fn is_local(&self) -> bool {
        url::Url::parse(&self.base)
            .ok()
            .and_then(|u| u.host_str().map(|h| matches!(h, "127.0.0.1" | "localhost" | "[::1]")))
            .unwrap_or(false)
    }
}

/// Client HTTP. Pour l'ordinateur local, sans proxy : un proxy d'entreprise ne doit pas intercepter 127.0.0.1.
fn client(shared: &reqwest::Client, conn: &Conn) -> reqwest::Client {
    if !conn.is_local() {
        return shared.clone();
    }
    static LOCAL: OnceLock<reqwest::Client> = OnceLock::new();
    LOCAL
        .get_or_init(|| {
            reqwest::Client::builder()
                .user_agent(concat!("MyIAStudio/", env!("CARGO_PKG_VERSION")))
                .no_proxy()
                .connect_timeout(Duration::from_secs(5))
                .build()
                .unwrap_or_default()
        })
        .clone()
}

fn req(http: &reqwest::Client, conn: &Conn, method: Method, path: &str) -> reqwest::RequestBuilder {
    let r = http.request(method, format!("{}{path}", conn.base));
    match &conn.key {
        Some(k) => r.bearer_auth(k),
        None => r,
    }
}

/// Encode un identifiant pour l'insérer dans un chemin d'URL.
fn segment(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// Envoie la requête ; une application fermée donne un message clair plutôt qu'une erreur réseau.
async fn send(conn: &Conn, rb: reqwest::RequestBuilder) -> AppResult<reqwest::Response> {
    rb.send().await.map_err(|e| {
        if e.is_connect() {
            AppError::Msg(format!(
                "VoiceStudio ne répond pas ({}). Ouvre l'application VoiceStudio sur ton ordinateur, puis réessaie.",
                conn.base
            ))
        } else if e.is_timeout() {
            AppError::Msg("VoiceStudio met trop de temps à répondre. Réessaie, ou choisis un moteur plus rapide.".into())
        } else {
            AppError::Http(e)
        }
    })
}

/// Message lisible pour une réponse VoiceStudio en échec.
pub fn error_message(status: u16, body: &str) -> String {
    let v: Value = serde_json::from_str(body).unwrap_or(Value::Null);
    let slug = v.pointer("/detail/status").and_then(Value::as_str).unwrap_or("");
    match (status, slug) {
        (_, "voice_not_found") => {
            "La voix choisie n'existe plus dans VoiceStudio. Choisis-en une autre dans Paramètres → Voix.".into()
        }
        (_, "text_too_long") => "Texte trop long pour VoiceStudio (4 096 caractères au maximum par scène).".into(),
        (401 | 403, _) => "VoiceStudio refuse l'accès. Pour un VoiceStudio installé sur un autre ordinateur, \
                           ajoute sa clé d'accès dans Paramètres → Voix → VoiceStudio."
            .into(),
        (503, _) if v["status"] == "starting" => "VoiceStudio est en train de démarrer. Réessaie dans un instant.".into(),
        _ => format!("VoiceStudio (erreur {status}) : {}", api_error_message(body)),
    }
}

async fn check(resp: reqwest::Response) -> AppResult<reqwest::Response> {
    if resp.status().is_success() {
        return Ok(resp);
    }
    let status = resp.status().as_u16();
    let body = resp.text().await.unwrap_or_default();
    Err(AppError::Msg(error_message(status, &body)))
}

async fn json_of(resp: reqwest::Response) -> AppResult<Value> {
    let text = check(resp).await?.text().await?;
    serde_json::from_str(&text)
        .map_err(|_| AppError::Msg(format!("Réponse inattendue de VoiceStudio : {}", truncate(text.trim(), 200))))
}

// ───────────────────────────── État ─────────────────────────────

#[derive(Debug, Clone, Serialize, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    /// ready | starting | setup (première configuration à faire dans VoiceStudio) | offline | error
    pub state: String,
    pub url: String,
    pub version: Option<String>,
    /// Moteur de voix actif dans VoiceStudio.
    pub engine: Option<String>,
    /// Matériel utilisé (cuda, mps, cpu...).
    pub device: Option<String>,
    pub message: Option<String>,
    /// L'application sur cet ordinateur (installée, démarrage automatique…). Absent pour un VoiceStudio distant.
    pub app: Option<app::AppInfo>,
}

/// Interroge `/health` d'une adresse.
pub async fn probe(http: &reqwest::Client, conn: &Conn) -> Status {
    let mut st = Status { url: conn.base.clone(), ..Default::default() };
    match req(http, conn, Method::GET, "/health").timeout(Duration::from_secs(5)).send().await {
        Err(e) => {
            st.state = "offline".into();
            st.message = Some(if e.is_timeout() {
                "VoiceStudio ne répond pas (délai dépassé).".into()
            } else {
                "VoiceStudio n'est pas lancé sur cet ordinateur.".into()
            });
        }
        Ok(r) => {
            let code = r.status().as_u16();
            let body = r.text().await.unwrap_or_default();
            let v: Value = serde_json::from_str(&body).unwrap_or(Value::Null);
            let text = |k: &str| v[k].as_str().map(str::trim).filter(|x| !x.is_empty()).map(String::from);
            st.version = text("version");
            match (code, v["status"].as_str()) {
                (200, Some("ok")) => {
                    st.state = "ready".into();
                    st.engine = text("engine");
                    st.device = text("device");
                }
                (_, Some("starting")) => {
                    st.state = "starting".into();
                    let label = text("label").map(|l| format!(" ({l})")).unwrap_or_default();
                    st.message = Some(format!("VoiceStudio démarre…{label}"));
                }
                (401 | 403, _) => {
                    st.state = "error".into();
                    st.message = Some(error_message(code, &body));
                }
                _ if v.get("status").is_none() => {
                    st.state = "error".into();
                    st.message = Some(format!("Cette adresse ne répond pas comme VoiceStudio (erreur {code})."));
                }
                _ => {
                    st.state = "error".into();
                    st.message = Some(error_message(code, &body));
                }
            }
        }
    }
    st
}

/// État de VoiceStudio. Pour l'adresse par défaut, essaie aussi les ports de secours de l'application.
pub async fn find(shared: &reqwest::Client, conn: &Conn) -> (Conn, Status) {
    let mut first: Option<(Conn, Status)> = None;
    for c in conn.candidates() {
        let st = probe(&client(shared, &c), &c).await;
        if st.state != "offline" {
            return (c, st);
        }
        if first.is_none() {
            first = Some((c, st));
        }
    }
    first.unwrap_or_else(|| {
        (conn.clone(), Status { state: "offline".into(), url: conn.base.clone(), ..Default::default() })
    })
}

/// Adresse et clé enregistrées dans les réglages.
pub fn conn(core: &Core) -> Conn {
    Conn::new(&core.settings().voicestudio.url, core.secret(SECRET))
}

/// Adresse et état de VoiceStudio. Sur cet ordinateur : essaie d'abord l'adresse publiée par
/// l'application, et la démarre en arrière-plan si elle est installée mais pas lancée.
pub async fn locate(core: &Core) -> (Conn, Status) {
    let base = conn(core);
    if !base.is_local() {
        return find(&core.http, &base).await;
    }
    let host = app::Host::current();
    let record = app::read_discovery(&host);
    let running = app::running_stage(record.as_ref());
    // Port réellement pris par l'application (4900… si 3900 est occupé).
    let published = record
        .as_ref()
        .filter(|_| running.is_some() && base.is_default())
        .map(|d| Conn { base: normalize_url(&d.url), key: base.key.clone() })
        .filter(|c| !base.candidates().contains(c));
    let mut found = None;
    if let Some(c) = published {
        let st = probe(&client(&core.http, &c), &c).await;
        if st.state != "offline" {
            found = Some((c, st));
        }
    }
    let (c, mut st) = match found {
        Some(f) => f,
        None => find(&core.http, &base).await,
    };
    let unsupported = app::unsupported(&host.os, &host.arch);
    let installed = if unsupported.is_none() { app::find_app(&host) } else { None };
    let info = app::AppInfo {
        installed: installed.is_some(),
        unsupported,
        auto_start: core.settings().voicestudio.auto_start,
        installing: app::installing(),
    };
    if st.state == "ready" {
        app::forget_launch();
    } else {
        let verdict = app::decide(&st.state, &info, running.as_deref(), app::last_launch(), SystemTime::now());
        if let Some((state, message)) = verdict.state {
            st.state = state;
            st.message = Some(message);
        }
        if let (true, Some(path)) = (verdict.launch, installed) {
            if let Err(e) = app::launch(&host, &path, true, false) {
                st.state = "error".into();
                st.message = Some(e.to_string());
            }
        }
    }
    st.app = Some(info);
    (c, st)
}

pub async fn status(core: &Core) -> Status {
    locate(core).await.1
}

/// Ouvre l'application VoiceStudio : avec sa fenêtre (configuration, réglages), ou en arrière-plan.
pub fn open_app(window: bool) -> AppResult<()> {
    let host = app::Host::current();
    if let Some(why) = app::unsupported(&host.os, &host.arch) {
        bail!("{why}");
    }
    let Some(path) = app::find_app(&host) else {
        bail!("VoiceStudio n'est pas installé sur cet ordinateur.");
    };
    app::launch(&host, &path, !window, true)?;
    Ok(())
}

/// Message à afficher quand VoiceStudio n'est pas utilisable.
pub fn unavailable_message(st: &Status) -> String {
    let app = st.app.as_ref();
    match st.state.as_str() {
        "offline" => match app {
            Some(a) if a.unsupported.is_some() => a.unsupported.clone().unwrap_or_default(),
            Some(a) if !a.installed => {
                "VoiceStudio n'est pas installé sur cet ordinateur. Installe-le en un clic dans « Paramètres → Voix » (il est gratuit).".into()
            }
            Some(a) if !a.auto_start => {
                "VoiceStudio n'est pas lancé. Démarre-le dans « Paramètres → Voix », ou active « Démarrer VoiceStudio tout seul ».".into()
            }
            Some(_) => st.message.clone().unwrap_or_else(|| "VoiceStudio ne démarre pas.".into()),
            None => format!(
                "VoiceStudio n'est pas lancé ({}). Ouvre l'application VoiceStudio sur ton ordinateur, puis réessaie. \
                 Pas encore installé ? Il est gratuit : voicestudio.sh",
                st.url
            ),
        },
        "starting" => "VoiceStudio est encore en train de démarrer. Réessaie dans un instant.".into(),
        "setup" => "VoiceStudio n'est pas encore configuré : ouvre-le une fois (« Paramètres → Voix » → « Ouvrir VoiceStudio ») \
                    pour choisir ses options et télécharger un moteur de voix."
            .into(),
        _ => st.message.clone().unwrap_or_else(|| "VoiceStudio ne répond pas correctement.".into()),
    }
}

/// Connexion prête à l'emploi. Si VoiceStudio démarre, on patiente jusqu'à `wait`.
pub async fn connect(
    core: &Core,
    wait: Duration,
    mut on_wait: impl FnMut(&str),
) -> Result<(reqwest::Client, Conn), Status> {
    let start = std::time::Instant::now();
    loop {
        let (c, st) = locate(core).await;
        match st.state.as_str() {
            "ready" => return Ok((client(&core.http, &c), c)),
            "starting" if start.elapsed() < wait => {
                on_wait(st.message.as_deref().unwrap_or("VoiceStudio démarre…"));
                tokio::time::sleep(Duration::from_secs(3)).await;
            }
            _ => return Err(st),
        }
    }
}

/// Connexion pour les commandes de l'interface. VoiceStudio peut s'être arrêté tout seul après
/// 10 minutes sans usage : on le relance et on patiente un peu. Sinon, erreur claire.
async fn ready(core: &Core) -> AppResult<(reqwest::Client, Conn)> {
    connect(core, Duration::from_secs(90), |_| {}).await.map_err(|st| AppError::Msg(unavailable_message(&st)))
}

// ───────────────────────────── Voix off ─────────────────────────────

/// Code ISO 639-1 des langues proposées dans MyIAStudio (sinon : détection automatique).
pub fn language_code(language: &str) -> Option<&'static str> {
    Some(match language.trim().to_lowercase().as_str() {
        "français" | "francais" | "french" | "fr" => "fr",
        "anglais" | "english" | "en" => "en",
        "espagnol" | "spanish" | "es" => "es",
        "allemand" | "german" | "de" => "de",
        "italien" | "italian" | "it" => "it",
        "portugais" | "portuguese" | "pt" => "pt",
        "arabe" | "arabic" | "ar" => "ar",
        "néerlandais" | "neerlandais" | "dutch" | "nl" => "nl",
        _ => return None,
    })
}

/// Corps de la requête de synthèse (API compatible ElevenLabs de VoiceStudio).
pub fn tts_body(v: &VoiceSettings, text: &str, language: Option<&str>) -> Value {
    let mut body = json!({ "text": text, "voice_settings": { "speed": v.speed.clamp(0.5, 2.0) } });
    if !v.model_id.trim().is_empty() {
        body["model_id"] = json!(v.model_id.trim());
    }
    if let Some(l) = language {
        body["language_code"] = json!(l);
    }
    if voice_of(v) == "default" {
        body["seed"] = json!(DEFAULT_SEED);
    }
    body
}

fn voice_of(v: &VoiceSettings) -> &str {
    let id = v.voice_id.trim();
    if id.is_empty() {
        "default"
    } else {
        id
    }
}

/// Voix off avec minutage par caractère (même format qu'ElevenLabs → sous-titres synchronisés).
pub async fn tts(
    http: &reqwest::Client,
    conn: &Conn,
    v: &VoiceSettings,
    text: &str,
    language: Option<&str>,
) -> AppResult<TtsOutput> {
    let path = format!(
        "/elevenlabs/v1/text-to-speech/{}/with-timestamps?output_format=mp3_44100_128",
        segment(voice_of(v))
    );
    // Le premier appel peut charger le modèle (plusieurs minutes sur un ordinateur sans carte graphique).
    let rb = req(http, conn, Method::POST, &path).json(&tts_body(v, text, language)).timeout(Duration::from_secs(900));
    let out = json_of(send(conn, rb).await?).await?;
    let audio = base64::engine::general_purpose::STANDARD
        .decode(out["audio_base64"].as_str().unwrap_or(""))
        .map_err(|e| AppError::Msg(format!("Audio VoiceStudio illisible : {e}")))?;
    if audio.is_empty() {
        bail!("VoiceStudio a renvoyé un audio vide.");
    }
    let alignment = if out["alignment"].is_object() { out["alignment"].clone() } else { out["normalized_alignment"].clone() };
    Ok(TtsOutput { audio, alignment, account_label: LABEL.into() })
}

/// Petit essai de la voix choisie (bouton « Écouter » des réglages) → audio MP3.
pub async fn try_voice(core: &Core, v: &VoiceSettings) -> AppResult<Vec<u8>> {
    let (http, c) = ready(core).await?;
    let language = core.settings().language;
    let text = sample_text(&language);
    Ok(tts(&http, &c, v, text, language_code(&language)).await?.audio)
}

fn sample_text(language: &str) -> &'static str {
    match language_code(language) {
        Some("en") => "Hello! Here is a quick test of this voice for your next videos.",
        Some("es") => "¡Hola! Aquí tienes una prueba rápida de esta voz para tus próximos vídeos.",
        Some("de") => "Hallo! Hier ist ein kurzer Test dieser Stimme für deine nächsten Videos.",
        Some("it") => "Ciao! Ecco una breve prova di questa voce per i tuoi prossimi video.",
        Some("pt") => "Olá! Aqui está um teste rápido desta voz para os teus próximos vídeos.",
        Some("ar") => "مرحبا! هذه تجربة سريعة لهذا الصوت لفيديوهاتك القادمة.",
        Some("nl") => "Hallo! Dit is een korte test van deze stem voor je volgende video's.",
        _ => "Bonjour ! Voici un petit essai de cette voix pour tes prochaines vidéos.",
    }
}

// ───────────────────────────── Catalogue ─────────────────────────────

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Engine {
    pub id: String,
    pub name: String,
    pub available: bool,
    /// Pourquoi le moteur n'est pas utilisable (à installer dans VoiceStudio...).
    pub reason: Option<String>,
    pub cloning: bool,
    pub design: bool,
    /// Voix intégrées au moteur.
    pub presets: Vec<String>,
    pub device: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Voice {
    pub id: String,
    pub name: String,
    /// clone | design
    pub kind: String,
    pub language: Option<String>,
    /// Description d'une voix créée (« female, young adult... »).
    pub description: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Catalog {
    pub status: Status,
    pub engines: Vec<Engine>,
    pub voices: Vec<Voice>,
}

fn opt_text(v: &Value) -> Option<String> {
    v.as_str().map(str::trim).filter(|s| !s.is_empty()).map(String::from)
}

/// Moteurs de `GET /v1/audio/voices`.
pub fn parse_engines(v: &Value) -> Vec<Engine> {
    v["engines"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|e| {
                    let id = opt_text(&e["id"])?;
                    Some(Engine {
                        name: opt_text(&e["display_name"]).unwrap_or_else(|| id.clone()),
                        available: e["available"].as_bool().unwrap_or(false),
                        reason: opt_text(&e["reason"]).or_else(|| opt_text(&e["install_hint"])),
                        cloning: e["supports_cloning"].as_bool().unwrap_or(false),
                        design: e["supports_voice_design"].as_bool().unwrap_or(false),
                        presets: e["preset_voices"]
                            .as_array()
                            .map(|p| p.iter().filter_map(opt_text).collect())
                            .unwrap_or_default(),
                        device: opt_text(&e["effective_device"]),
                        id,
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Voix enregistrées (`GET /profiles`).
pub fn parse_profiles(v: &Value) -> Vec<Voice> {
    let list = v.as_array().or_else(|| v["profiles"].as_array());
    list.map(|arr| {
        arr.iter()
            .filter_map(|p| {
                let id = opt_text(&p["id"])?;
                Some(Voice {
                    name: opt_text(&p["name"]).unwrap_or_else(|| id.clone()),
                    kind: opt_text(&p["kind"]).unwrap_or_else(|| "clone".into()),
                    language: opt_text(&p["language"]).filter(|l| l != "Auto"),
                    description: opt_text(&p["instruct"]).unwrap_or_default(),
                    id,
                })
            })
            .collect()
    })
    .unwrap_or_default()
}

/// État, moteurs et voix. Ne renvoie jamais d'erreur : l'interface affiche l'état.
pub async fn catalog(core: &Core) -> Catalog {
    let (c, status) = locate(core).await;
    let mut cat = Catalog { status, engines: vec![], voices: vec![] };
    if cat.status.state != "ready" {
        return cat;
    }
    let http = client(&core.http, &c);
    let profiles = async { json_of(send(&c, req(&http, &c, Method::GET, "/profiles").timeout(Duration::from_secs(30))).await?).await };
    let voices = async {
        json_of(send(&c, req(&http, &c, Method::GET, "/v1/audio/voices").timeout(Duration::from_secs(60))).await?).await
    };
    let (profiles, voices) = tokio::join!(profiles, voices);
    match profiles {
        Ok(p) => cat.voices = parse_profiles(&p),
        Err(e) => cat.status.message = Some(e.to_string()),
    }
    match voices {
        Ok(v) => cat.engines = parse_engines(&v),
        Err(e) => cat.status.message = Some(e.to_string()),
    }
    cat
}

// ───────────────────────────── Clonage et création de voix ─────────────────────────────

fn voice_from_profile(p: &Value, fallback_name: &str) -> AppResult<Voice> {
    parse_profiles(&json!([p]))
        .into_iter()
        .next()
        .map(|mut v| {
            if v.name.is_empty() {
                v.name = fallback_name.to_string();
            }
            v
        })
        .ok_or_else(|| AppError::Msg("VoiceStudio n'a pas renvoyé la nouvelle voix.".into()))
}

/// Clone une voix à partir d'un enregistrement (audio, ou vidéo dont on extrait le son).
pub async fn clone_voice(core: &Core, name: &str, file: &Path, transcript: &str) -> AppResult<Voice> {
    let name = name.trim();
    if name.is_empty() {
        bail!("Donne un nom à la voix.");
    }
    if !file.exists() {
        bail!("Fichier introuvable : {}", file.display());
    }
    let (http, c) = ready(core).await?;
    let ext = crate::util::ext_of(file);
    // Une vidéo : on n'envoie que le son (plus léger).
    let mut temp: Option<PathBuf> = None;
    let source = if crate::util::is_video_ext(&ext) {
        let out = core.paths.tmp.join(format!("clone-{}.mp3", crate::util::short(&crate::util::new_id())));
        std::fs::create_dir_all(&core.paths.tmp)?;
        core.ffmpeg().await?.extract_audio(file, &out).await?;
        temp = Some(out.clone());
        out
    } else {
        file.to_path_buf()
    };
    let result = async {
        let size = std::fs::metadata(&source)?.len();
        if size > MAX_CLONE_BYTES {
            bail!("Enregistrement trop lourd : un extrait de 10 à 30 secondes suffit.");
        }
        let bytes = tokio::fs::read(&source).await?;
        let file_name =
            source.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "voix.wav".into());
        let mime = crate::util::mime_for_ext(&crate::util::ext_of(&source));
        let part = reqwest::multipart::Part::bytes(bytes)
            .file_name(file_name)
            .mime_str(mime)
            .map_err(|e| AppError::Msg(e.to_string()))?;
        let form = reqwest::multipart::Form::new()
            .text("name", name.to_string())
            .text("kind", "clone")
            .text("language", "Auto")
            .text("ref_text", transcript.trim().to_string())
            .part("ref_audio", part);
        let rb = req(&http, &c, Method::POST, "/profiles").multipart(form).timeout(Duration::from_secs(600));
        let p = json_of(send(&c, rb).await?).await?;
        voice_from_profile(&p, name)
    }
    .await;
    if let Some(t) = temp {
        let _ = std::fs::remove_file(t);
    }
    result
}

/// Choix pour créer une voix sans enregistrement (valeurs de VoiceStudio, en anglais).
#[derive(Debug, Clone, Deserialize, Default, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct DesignChoice {
    /// male | female
    pub gender: String,
    /// child | teenager | young adult | middle-aged | elderly
    pub age: String,
    /// very low pitch ... very high pitch
    pub pitch: String,
    pub whisper: bool,
    /// american accent, british accent... (s'entend surtout en anglais)
    pub accent: String,
    /// Graine de l'essai écouté : la voix enregistrée sonne comme cet essai.
    pub seed: Option<i64>,
}

const GENDERS: [&str; 2] = ["male", "female"];
const AGES: [&str; 5] = ["child", "teenager", "young adult", "middle-aged", "elderly"];
const PITCHES: [&str; 5] = ["very low pitch", "low pitch", "moderate pitch", "high pitch", "very high pitch"];
const ACCENTS: [&str; 10] = [
    "american accent",
    "british accent",
    "australian accent",
    "canadian accent",
    "indian accent",
    "chinese accent",
    "korean accent",
    "japanese accent",
    "portuguese accent",
    "russian accent",
];

/// États des catégories (`vd_states`) et description (`instruct`) attendus par VoiceStudio.
pub fn design_states(c: &DesignChoice) -> (Value, String) {
    let pick = |value: &str, allowed: &[&str]| -> String {
        let v = value.trim().to_lowercase();
        if allowed.contains(&v.as_str()) {
            v
        } else {
            "Auto".into()
        }
    };
    let gender = pick(&c.gender, &GENDERS);
    let age = pick(&c.age, &AGES);
    let pitch = pick(&c.pitch, &PITCHES);
    let style = if c.whisper { "whisper".to_string() } else { "Auto".into() };
    let accent = pick(&c.accent, &ACCENTS);
    let instruct = [&gender, &age, &pitch, &style, &accent]
        .iter()
        .filter(|v| v.as_str() != "Auto")
        .map(|v| v.as_str())
        .collect::<Vec<_>>()
        .join(", ");
    let states = json!({
        "Gender": gender,
        "Age": age,
        "Pitch": pitch,
        "Style": style,
        "EnglishAccent": accent,
        "ChineseDialect": "Auto",
    });
    (states, instruct)
}

/// Crée une voix à partir d'une description (genre, âge, hauteur...).
pub async fn design_voice(core: &Core, name: &str, choice: &DesignChoice) -> AppResult<Voice> {
    let name = name.trim();
    if name.is_empty() {
        bail!("Donne un nom à la voix.");
    }
    let (states, instruct) = design_states(choice);
    if instruct.is_empty() {
        bail!("Choisis au moins le genre ou l'âge de la voix.");
    }
    let (http, c) = ready(core).await?;
    let mut form = reqwest::multipart::Form::new()
        .text("name", name.to_string())
        .text("kind", "design")
        .text("language", "Auto")
        .text("vd_states", states.to_string())
        .text("instruct", instruct);
    if let Some(seed) = choice.seed {
        form = form.text("seed", seed.to_string());
    }
    let rb = req(&http, &c, Method::POST, "/profiles").multipart(form).timeout(Duration::from_secs(300));
    let p = json_of(send(&c, rb).await?).await?;
    voice_from_profile(&p, name)
}

pub async fn rename_voice(core: &Core, id: &str, name: &str) -> AppResult<()> {
    let name = name.trim();
    if name.is_empty() {
        bail!("Le nom ne peut pas être vide.");
    }
    let (http, c) = ready(core).await?;
    let rb = req(&http, &c, Method::PUT, &format!("/profiles/{}", segment(id))).json(&json!({ "name": name }));
    check(send(&c, rb.timeout(Duration::from_secs(30))).await?).await?;
    Ok(())
}

pub async fn delete_voice(core: &Core, id: &str) -> AppResult<()> {
    let (http, c) = ready(core).await?;
    let rb = req(&http, &c, Method::DELETE, &format!("/profiles/{}", segment(id)));
    check(send(&c, rb.timeout(Duration::from_secs(30))).await?).await?;
    Ok(())
}

// ───────────────────────────── Voix prêtes à l'emploi ─────────────────────────────

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Archetype {
    pub id: String,
    pub name: String,
    pub icon: String,
    pub use_case: String,
    pub gender: Option<String>,
    pub age: Option<String>,
    pub whisper: bool,
    /// Langue de l'extrait d'écoute (« English », « French »...).
    pub language: String,
    pub featured: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ArchetypePage {
    pub total: u64,
    pub items: Vec<Archetype>,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct ArchetypeQuery {
    pub q: String,
    pub gender: String,
    pub age: String,
    pub featured: bool,
    pub offset: u32,
}

pub fn parse_archetypes(v: &Value) -> ArchetypePage {
    let items: Vec<Archetype> = v["items"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|a| {
                    let id = opt_text(&a["id"])?;
                    Some(Archetype {
                        name: opt_text(&a["name"]).unwrap_or_else(|| id.clone()),
                        icon: opt_text(&a["icon"]).unwrap_or_default(),
                        use_case: opt_text(&a["use_case"]).unwrap_or_default(),
                        gender: opt_text(&a["facets"]["gender"]),
                        age: opt_text(&a["facets"]["age"]),
                        whisper: a["facets"]["whisper"].as_bool().unwrap_or(false),
                        language: opt_text(&a["language"]).unwrap_or_default(),
                        featured: a["is_featured"].as_bool().unwrap_or(false),
                        id,
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    let total = v["total"].as_u64().unwrap_or(items.len() as u64);
    ArchetypePage { total, items }
}

pub async fn archetypes(core: &Core, q: &ArchetypeQuery) -> AppResult<ArchetypePage> {
    let (http, c) = ready(core).await?;
    let mut params: Vec<(&str, String)> = vec![("limit", "48".into()), ("offset", q.offset.to_string())];
    if !q.q.trim().is_empty() {
        params.push(("q", q.q.trim().to_string()));
    }
    if GENDERS.contains(&q.gender.as_str()) {
        params.push(("gender", q.gender.clone()));
    }
    if AGES.contains(&q.age.as_str()) {
        params.push(("age", q.age.clone()));
    }
    if q.featured {
        params.push(("featured", "true".into()));
    }
    let rb = req(&http, &c, Method::GET, "/archetypes").query(&params).timeout(Duration::from_secs(30));
    Ok(parse_archetypes(&json_of(send(&c, rb).await?).await?))
}

/// Ajoute une voix prête à l'emploi aux voix de l'utilisateur.
pub async fn use_archetype(core: &Core, id: &str, name: &str) -> AppResult<Voice> {
    let (http, c) = ready(core).await?;
    let mut rb = req(&http, &c, Method::POST, &format!("/archetypes/{}/use", segment(id)));
    if !name.trim().is_empty() {
        rb = rb.query(&[("name", name.trim())]);
    }
    let v = json_of(send(&c, rb.timeout(Duration::from_secs(300))).await?).await?;
    let profile_id =
        opt_text(&v["profile_id"]).ok_or_else(|| AppError::Msg("VoiceStudio n'a pas créé la voix.".into()))?;
    Ok(Voice {
        id: profile_id,
        name: opt_text(&v["name"]).unwrap_or_else(|| name.trim().to_string()),
        kind: "design".into(),
        language: None,
        description: String::new(),
    })
}

/// Extrait d'écoute d'une voix prête à l'emploi. Il est gardé dans le dossier temporaire
/// (vidé à chaque démarrage) : la deuxième écoute est immédiate.
pub async fn archetype_preview(core: &Core, id: &str) -> AppResult<Vec<u8>> {
    let safe: String = id.chars().filter(|ch| ch.is_ascii_alphanumeric() || *ch == '-' || *ch == '_').take(40).collect();
    let cached = core.paths.tmp.join("voicestudio").join(format!("modele-{safe}"));
    if let Ok(bytes) = tokio::fs::read(&cached).await {
        if !bytes.is_empty() {
            return Ok(bytes);
        }
    }
    let (http, c) = ready(core).await?;
    // L'extrait peut être fabriqué à la demande (modèle à charger) : on laisse le temps.
    let rb = req(&http, &c, Method::GET, &format!("/archetypes/{}/preview", segment(id))).timeout(Duration::from_secs(600));
    let bytes = check(send(&c, rb).await?).await?.bytes().await?.to_vec();
    if bytes.is_empty() {
        bail!("VoiceStudio a renvoyé un extrait vide.");
    }
    if let Some(dir) = cached.parent() {
        if tokio::fs::create_dir_all(dir).await.is_ok() {
            let _ = tokio::fs::write(&cached, &bytes).await;
        }
    }
    Ok(bytes)
}

// ───────────────────────────── Transcription ─────────────────────────────

/// Transcription locale avec horodatage par mot (format Scribe d'ElevenLabs).
pub async fn transcribe_with(
    http: &reqwest::Client,
    conn: &Conn,
    path: &Path,
    language: Option<&str>,
) -> AppResult<Transcript> {
    let bytes = tokio::fs::read(path).await?;
    let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "audio.wav".into());
    let mut form = reqwest::multipart::Form::new()
        .text("model_id", "scribe_v1")
        .text("timestamps_granularity", "word")
        .part("file", reqwest::multipart::Part::bytes(bytes).file_name(name));
    if let Some(l) = language {
        form = form.text("language_code", l.to_string());
    }
    let rb = req(http, conn, Method::POST, "/elevenlabs/v1/speech-to-text").multipart(form).timeout(Duration::from_secs(900));
    Ok(elevenlabs::parse_scribe(&json_of(send(conn, rb).await?).await?))
}

pub async fn transcribe(core: &Core, path: &Path, language: Option<&str>) -> AppResult<Transcript> {
    let (http, c) = ready(core).await?;
    transcribe_with(&http, &c, path, language).await
}

#[cfg(test)]
mod tests {
    use super::fake::*;
    use super::*;
    use std::sync::Arc;

    #[test]
    fn urls_and_ports() {
        assert_eq!(normalize_url(""), DEFAULT_URL);
        assert_eq!(normalize_url(" localhost:3900/ "), "http://localhost:3900");
        assert_eq!(normalize_url("https://studio.local/"), "https://studio.local");
        let c = Conn::new(DEFAULT_URL, Some("  ".into()));
        assert_eq!(c.key, None);
        let bases: Vec<String> = c.candidates().into_iter().map(|c| c.base).collect();
        assert_eq!(bases[0], DEFAULT_URL);
        assert_eq!(bases[1], "http://127.0.0.1:4900");
        assert_eq!(bases.len(), 4);
        // Adresse personnalisée : on ne devine rien.
        assert_eq!(Conn::new("http://192.168.1.20:3900", None).candidates().len(), 1);
        assert!(Conn::new("http://localhost:3900", None).is_local());
        assert!(!Conn::new("http://192.168.1.20:3900", None).is_local());
        assert_eq!(segment("ab cd/é"), "ab%20cd%2F%C3%A9");
    }

    #[test]
    fn languages_map_to_iso_codes() {
        assert_eq!(language_code("français"), Some("fr"));
        assert_eq!(language_code(" Anglais "), Some("en"));
        assert_eq!(language_code("néerlandais"), Some("nl"));
        assert_eq!(language_code("klingon"), None);
    }

    #[test]
    fn tts_body_fields() {
        let mut v = VoiceSettings { provider: "voicestudio".into(), voice_id: "".into(), model_id: "".into(), speed: 3.0, ..Default::default() };
        let b = tts_body(&v, "Salut", Some("fr"));
        assert_eq!(b["text"], "Salut");
        assert_eq!(b["language_code"], "fr");
        assert_eq!(b["voice_settings"]["speed"], 2.0);
        assert_eq!(b["seed"], DEFAULT_SEED);
        assert!(b.get("model_id").is_none());
        v.voice_id = "a1b2c3d4".into();
        v.model_id = "voxcpm2".into();
        let b = tts_body(&v, "Salut", None);
        assert_eq!(b["model_id"], "voxcpm2");
        assert!(b.get("seed").is_none());
        assert!(b.get("language_code").is_none());
    }

    #[test]
    fn design_choices() {
        let (states, instruct) = design_states(&DesignChoice {
            gender: "Female".into(),
            age: "young adult".into(),
            pitch: "".into(),
            whisper: true,
            accent: "martian accent".into(),
            seed: None,
        });
        assert_eq!(instruct, "female, young adult, whisper");
        assert_eq!(states["Gender"], "female");
        assert_eq!(states["Pitch"], "Auto");
        assert_eq!(states["Style"], "whisper");
        assert_eq!(states["EnglishAccent"], "Auto");
        assert_eq!(states["ChineseDialect"], "Auto");
        assert_eq!(design_states(&DesignChoice::default()).1, "");
    }

    #[test]
    fn errors_are_readable() {
        let body = r#"{"detail":{"status":"voice_not_found","message":"Voice 'x' is not a VoiceStudio voice."}}"#;
        assert!(error_message(404, body).contains("n'existe plus"));
        assert!(error_message(401, r#"{"detail":"Unauthorized"}"#).contains("clé d'accès"));
        assert_eq!(error_message(500, r#"{"detail":"boom"}"#), "VoiceStudio (erreur 500) : boom");
    }

    #[test]
    fn parses_catalog_shapes() {
        let voices = json!({
            "voices": [{"voice_id": "default", "type": "openai_alias"}],
            "engines": [
                {"id": "omnivoice", "display_name": "OmniVoice", "available": true, "supports_cloning": true,
                 "supports_voice_design": true, "preset_voices": [], "effective_device": "cuda"},
                {"id": "kittentts", "display_name": "KittenTTS", "available": false, "reason": "Not installed",
                 "supports_cloning": false, "supports_voice_design": false, "preset_voices": ["expr-voice-2-f", ""]},
                {"display_name": "sans id"}
            ]
        });
        let engines = parse_engines(&voices);
        assert_eq!(engines.len(), 2);
        assert!(engines[0].cloning && engines[0].design && engines[0].available);
        assert_eq!(engines[0].device.as_deref(), Some("cuda"));
        assert_eq!(engines[1].presets, vec!["expr-voice-2-f"]);
        assert_eq!(engines[1].reason.as_deref(), Some("Not installed"));

        let profiles = json!([
            {"id": "a1b2c3d4", "name": "Ma voix", "kind": "clone", "language": "Auto", "instruct": ""},
            {"id": "e5f6a7b8", "name": "Narratrice", "kind": "design", "language": "French", "instruct": "female, elderly"}
        ]);
        let p = parse_profiles(&profiles);
        assert_eq!(p.len(), 2);
        assert_eq!(p[0].language, None);
        assert_eq!(p[1].kind, "design");
        assert_eq!(p[1].description, "female, elderly");

        let page = parse_archetypes(&json!({"total": 312, "items": [{
            "id": "narrator-f-1", "name": "Calm Narrator", "icon": "📖", "use_case": "narration",
            "facets": {"gender": "female", "age": "middle-aged", "pitch": null, "accent": null, "whisper": false, "lang": "English"},
            "language": "English", "is_featured": true
        }]}));
        assert_eq!(page.total, 312);
        assert_eq!(page.items[0].gender.as_deref(), Some("female"));
        assert!(page.items[0].featured);
    }

    #[tokio::test]
    async fn health_states() {
        let (url, _) = fake_server(Arc::new(|r: &Seen| match r.path.as_str() {
            "/health" => (200, r#"{"status":"ok","device":"cpu","engine":"omnivoice","version":"0.5.10"}"#.into()),
            _ => (404, "{}".into()),
        }))
        .await;
        let st = probe(&test_client(), &Conn::new(&url, None)).await;
        assert_eq!(st.state, "ready");
        assert_eq!(st.version.as_deref(), Some("0.5.10"));
        assert_eq!(st.engine.as_deref(), Some("omnivoice"));

        let (url, _) = fake_server(Arc::new(|_: &Seen| {
            (503, r#"{"status":"starting","step":"models","label":"Loading models","version":"0.5.10"}"#.into())
        }))
        .await;
        let st = probe(&test_client(), &Conn::new(&url, None)).await;
        assert_eq!(st.state, "starting");
        assert!(st.message.unwrap().contains("Loading models"));

        // Un autre service sur ce port.
        let (url, _) = fake_server(Arc::new(|_: &Seen| (200, "[]".into()))).await;
        assert_eq!(probe(&test_client(), &Conn::new(&url, None)).await.state, "error");

        // Rien n'écoute.
        let free = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
        let st = probe(&test_client(), &Conn::new(&format!("http://{free}"), None)).await;
        assert_eq!(st.state, "offline");
        assert!(unavailable_message(&st).contains("voicestudio.sh"));
    }

    #[tokio::test]
    async fn speech_with_timestamps() {
        let audio = base64::engine::general_purpose::STANDARD.encode(b"ID3fake-mp3");
        let reply = json!({
            "audio_base64": audio,
            "alignment": {"characters": ["S", "a"], "character_start_times_seconds": [0.0, 0.1], "character_end_times_seconds": [0.1, 0.2]},
            "normalized_alignment": {}
        })
        .to_string();
        let (url, seen) = fake_server(Arc::new(move |r: &Seen| {
            if r.method == "POST" && r.path.starts_with("/elevenlabs/v1/text-to-speech/a1b2c3d4/with-timestamps") {
                (200, reply.clone())
            } else {
                (404, r#"{"detail":{"status":"voice_not_found","message":"no"}}"#.into())
            }
        }))
        .await;
        let v = VoiceSettings { provider: "voicestudio".into(), voice_id: "a1b2c3d4".into(), model_id: "".into(), speed: 1.0, ..Default::default() };
        let out = tts(&test_client(), &Conn::new(&url, Some("cle-secrete".into())), &v, "Salut", Some("fr")).await.unwrap();
        assert_eq!(out.audio, b"ID3fake-mp3");
        assert_eq!(out.account_label, LABEL);
        assert_eq!(out.alignment["characters"][0], "S");
        let r = seen.lock().unwrap()[0].clone();
        assert!(r.path.ends_with("output_format=mp3_44100_128"));
        assert!(r.headers.contains("authorization: bearer cle-secrete"));
        let body: Value = serde_json::from_slice(&r.body).unwrap();
        assert_eq!(body["language_code"], "fr");
        assert_eq!(body["text"], "Salut");

        // Voix supprimée dans VoiceStudio : message clair, sans clé envoyée en local.
        let gone = VoiceSettings { voice_id: "zzzzzzzzzz".into(), ..v };
        let err = tts(&test_client(), &Conn::new(&url, None), &gone, "Salut", None).await.unwrap_err();
        assert!(err.to_string().contains("n'existe plus"));
        assert!(!seen.lock().unwrap()[1].headers.contains("authorization"));
    }

    #[tokio::test]
    async fn transcription_words() {
        let (url, seen) = fake_server(Arc::new(|r: &Seen| {
            if r.path == "/elevenlabs/v1/speech-to-text" {
                (200, json!({"text": "Bonjour à tous", "words": [
                    {"text": "Bonjour", "start": 0.0, "end": 0.4, "type": "word"},
                    {"text": " ", "start": 0.4, "end": 0.45, "type": "spacing"},
                    {"text": "à", "start": 0.45, "end": 0.5, "type": "word"},
                    {"text": "tous", "start": 0.5, "end": 0.9, "type": "word"}
                ]}).to_string())
            } else {
                (404, "{}".into())
            }
        }))
        .await;
        let dir = tempfile::tempdir().unwrap();
        let wav = dir.path().join("voice.wav");
        std::fs::write(&wav, b"RIFFfake").unwrap();
        let t = transcribe_with(&test_client(), &Conn::new(&url, None), &wav, Some("fr")).await.unwrap();
        assert_eq!(t.text, "Bonjour à tous");
        assert_eq!(t.words.len(), 3);
        assert_eq!(t.words[2].text, "tous");
        let body = String::from_utf8_lossy(&seen.lock().unwrap()[0].body).to_string();
        assert!(body.contains("name=\"language_code\"") && body.contains("scribe_v1"));
    }
}
