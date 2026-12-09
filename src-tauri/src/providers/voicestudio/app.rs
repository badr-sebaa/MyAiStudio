//! L'application VoiceStudio sur cet ordinateur : MyIAStudio sait l'installer et la démarrer
//! tout seul, en arrière-plan et sans fenêtre, quand il en a besoin.
//!
//! VoiceStudio reste une application à part (licence AGPL) : rien n'est embarqué dans MyIAStudio.
//! L'installation télécharge le dernier installateur publié par VoiceStudio sur GitHub, vérifie son
//! empreinte (`SHA256SUMS.txt` de la même version), puis l'installe aux endroits où le script officiel
//! le met : macOS → `VoiceStudio.app` dans Applications ; Windows → installateur en mode silencieux,
//! pour l'utilisateur seul (pas de droits administrateur) ; Linux → AppImage dans `~/.local/bin`.
//!
//! Démarrage : l'application est lancée avec `--voicestudio-background`, le mode prévu par VoiceStudio
//! pour son terminal : pas de fenêtre, une icône dans la barre des menus, arrêt tout seul après
//! 10 minutes sans utilisation. Elle publie l'adresse de son moteur et son étape de démarrage dans
//! `backend.json`, dans son dossier de données. Sa toute première configuration (consentement,
//! moteur de voix à télécharger) se fait une fois dans sa fenêtre : MyIAStudio l'ouvre pour ça.

use crate::bail;
use crate::error::{AppError, AppResult};
use crate::state::Shared;
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime};
use tokio::io::AsyncWriteExt;
use tokio_util::sync::CancellationToken;

/// Dernière version publiée de VoiceStudio (les préversions n'y figurent jamais).
const RELEASES_API: &str = "https://api.github.com/repos/VoiceStudio-Labs/VoiceStudio/releases/latest";
/// Seuls les fichiers publiés sur GitHub par VoiceStudio sont téléchargés.
const DOWNLOADS: &str = "https://github.com/VoiceStudio-Labs/VoiceStudio/releases/download/";
/// Empreintes SHA-256 de tous les fichiers d'une version.
const SUMS: &str = "SHA256SUMS.txt";
/// Démarrage sans fenêtre, géré par l'application VoiceStudio elle-même.
pub const BACKGROUND_FLAG: &str = "--voicestudio-background";
/// Événement de suivi de l'installation.
pub const INSTALL_EVENT: &str = "voicestudio-install";

// ───────────────────────────── Ordinateur ─────────────────────────────

/// Système, dossier personnel et variables d'environnement (remplaçables dans les tests).
#[derive(Debug, Clone)]
pub struct Host {
    /// macos | windows | linux
    pub os: String,
    /// aarch64 | x86_64
    pub arch: String,
    pub home: PathBuf,
    /// Variables d'environnement, noms en majuscules (Windows ne distingue pas la casse).
    vars: HashMap<String, String>,
}

impl Host {
    pub fn current() -> Host {
        Host::new(std::env::consts::OS, std::env::consts::ARCH, std::env::vars())
    }

    pub fn new(os: &str, arch: &str, vars: impl IntoIterator<Item = (String, String)>) -> Host {
        let vars: HashMap<String, String> = vars.into_iter().map(|(k, v)| (k.to_uppercase(), v)).collect();
        let home = ["HOME", "USERPROFILE"]
            .iter()
            .find_map(|k| vars.get(*k).filter(|v| !v.is_empty()))
            .map(PathBuf::from)
            .unwrap_or_default();
        Host { os: os.into(), arch: arch.into(), home, vars }
    }

    fn var(&self, name: &str) -> Option<&str> {
        self.vars.get(name).map(String::as_str).filter(|v| !v.trim().is_empty())
    }
}

/// Pourquoi VoiceStudio ne peut pas tourner sur cet ordinateur (`None` : il le peut).
pub fn unsupported(os: &str, arch: &str) -> Option<String> {
    match (os, arch) {
        ("macos", "aarch64") | ("windows", "x86_64") | ("windows", "aarch64") | ("linux", "x86_64") => None,
        ("macos", _) => Some(
            "VoiceStudio demande un Mac avec puce Apple (M1 ou plus récent) : sur un Mac Intel, il ne sait pas fabriquer les voix. \
             Garde ElevenLabs ou OpenAI pour la voix."
                .into(),
        ),
        _ => Some("VoiceStudio n'existe pas pour ce système. Garde ElevenLabs ou OpenAI pour la voix.".into()),
    }
}

/// Noms possibles de l'installateur d'une version, par ordre de préférence.
pub fn package_names(os: &str, arch: &str, version: &str) -> Vec<String> {
    let v = version;
    match (os, arch) {
        ("macos", "aarch64") => vec![format!("VoiceStudio-{v}-mac-arm64.dmg")],
        ("windows", "x86_64") => vec![format!("VoiceStudio-{v}-win-x64.exe")],
        // Windows sur ARM : l'application native si elle existe, sinon la version x64 (émulée).
        ("windows", "aarch64") => vec![format!("VoiceStudio-{v}-win-arm64.exe"), format!("VoiceStudio-{v}-win-x64.exe")],
        ("linux", "x86_64") => vec![format!("VoiceStudio-{v}-linux-x64.AppImage")],
        _ => vec![],
    }
}

// ───────────────────────────── Application installée ─────────────────────────────

/// Endroits où les installateurs de VoiceStudio mettent l'application.
fn candidates(host: &Host) -> Vec<PathBuf> {
    match host.os.as_str() {
        "macos" => vec![host.home.join("Applications/VoiceStudio.app"), PathBuf::from("/Applications/VoiceStudio.app")],
        "windows" => {
            let mut out = Vec::new();
            for root in ["LOCALAPPDATA", "PROGRAMFILES", "PROGRAMFILES(X86)"].iter().filter_map(|k| host.var(k)) {
                for sub in ["Programs\\VoiceStudio", "VoiceStudio", "voicestudio-electron"] {
                    out.push(Path::new(root).join(sub).join("VoiceStudio.exe"));
                }
            }
            out
        }
        _ => {
            let mut out = vec![host.home.join(".local/bin/VoiceStudio")];
            for root in ["/opt/VoiceStudio", "/opt/voicestudio-electron"] {
                for name in ["voicestudio-desktop", "voicestudio-electron"] {
                    out.push(Path::new(root).join(name));
                }
            }
            // Paquets (.deb, AUR, Snap) : leur commande publique transmet les options à l'application.
            for name in ["VoiceStudio", "voicestudio"] {
                for dir in host.var("PATH").unwrap_or("").split(':').filter(|d| !d.is_empty()) {
                    out.push(Path::new(dir).join(name));
                }
            }
            out.push(PathBuf::from("/snap/bin/voicestudio"));
            out
        }
    }
}

/// Exécutable à l'intérieur d'un paquet macOS (`CFBundleExecutable`, « VoiceStudio » par défaut).
pub fn bundle_exe(app: &Path) -> PathBuf {
    static RE: OnceLock<regex::Regex> = OnceLock::new();
    let re = RE.get_or_init(|| regex::Regex::new(r"<key>CFBundleExecutable</key>\s*<string>([^<]+)</string>").unwrap());
    let plist = std::fs::read_to_string(app.join("Contents/Info.plist")).unwrap_or_default();
    let name = re
        .captures(&plist)
        .map(|c| c[1].trim().to_string())
        .filter(|n| !n.is_empty() && !n.contains('/') && n != "..")
        .unwrap_or_else(|| "VoiceStudio".into());
    app.join("Contents/MacOS").join(name)
}

fn executable(path: &Path) -> bool {
    let Ok(meta) = std::fs::metadata(path) else { return false };
    if !meta.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        meta.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    {
        true
    }
}

fn launchable(host: &Host, path: &Path) -> bool {
    match host.os.as_str() {
        "macos" => path.is_dir() && bundle_exe(path).is_file(),
        "windows" => path.is_file(),
        _ => executable(path),
    }
}

/// L'application VoiceStudio installée sur cet ordinateur, s'il y en a une.
pub fn find_app(host: &Host) -> Option<PathBuf> {
    if let Some(p) = candidates(host).into_iter().find(|p| launchable(host, p)) {
        return Some(p);
    }
    // Windows : dossier choisi à l'installation, lu dans la liste des programmes installés.
    if host.os == "windows" {
        return registry_locations().into_iter().map(|d| d.join("VoiceStudio.exe")).find(|p| p.is_file());
    }
    None
}

/// Dossiers d'installation de VoiceStudio d'après le registre (mis en cache une minute).
fn registry_locations() -> Vec<PathBuf> {
    static CACHE: OnceLock<Mutex<Option<(Instant, Vec<PathBuf>)>>> = OnceLock::new();
    let cache = CACHE.get_or_init(Mutex::default);
    if let Some((at, found)) = cache.lock().unwrap().as_ref() {
        if at.elapsed() < Duration::from_secs(60) {
            return found.clone();
        }
    }
    let mut found = Vec::new();
    for root in [
        r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall",
        r"HKLM\Software\Microsoft\Windows\CurrentVersion\Uninstall",
        r"HKLM\Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall",
    ] {
        let mut cmd = std::process::Command::new("reg");
        cmd.args(["query", root, "/s"]).stdin(Stdio::null()).stderr(Stdio::null());
        hide_console(&mut cmd);
        if let Ok(out) = cmd.output() {
            found.extend(parse_uninstall(&String::from_utf8_lossy(&out.stdout)));
        }
    }
    *cache.lock().unwrap() = Some((Instant::now(), found.clone()));
    found
}

/// Dossiers d'installation trouvés dans la sortie de `reg query …\Uninstall /s`.
pub fn parse_uninstall(text: &str) -> Vec<PathBuf> {
    fn value(line: &str) -> Option<(&str, &str)> {
        // « DisplayName    REG_SZ    VoiceStudio 0.5.10 »
        let i = line.find("    REG_")?;
        let rest = line[i..].trim_start();
        let j = rest.find("    ")?;
        Some((line[..i].trim(), rest[j..].trim()))
    }
    fn is_voicestudio(name: &str) -> bool {
        name == "VoiceStudio" || name.strip_prefix("VoiceStudio ").is_some_and(|v| v.starts_with(|c: char| c.is_ascii_digit()))
    }
    let mut out = Vec::new();
    let mut entry: (Option<String>, Option<String>) = (None, None);
    let flush = |entry: &mut (Option<String>, Option<String>), out: &mut Vec<PathBuf>| {
        if let (Some(name), Some(dir)) = entry.clone() {
            if is_voicestudio(&name) && !dir.is_empty() {
                out.push(PathBuf::from(dir.trim_matches('"')));
            }
        }
        *entry = (None, None);
    };
    for line in text.lines() {
        if line.starts_with("HKEY_") {
            flush(&mut entry, &mut out);
            continue;
        }
        match value(line) {
            Some(("DisplayName", v)) => entry.0 = Some(v.to_string()),
            Some(("InstallLocation", v)) => entry.1 = Some(v.to_string()),
            _ => {}
        }
    }
    flush(&mut entry, &mut out);
    out
}

/// Pas de fenêtre de console qui clignote sous Windows.
fn hide_console(cmd: &mut std::process::Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    #[cfg(not(windows))]
    let _ = cmd;
}

// ───────────────────────────── Application lancée ─────────────────────────────

/// Dossier de données de VoiceStudio (là où il publie `backend.json`).
pub fn user_data(host: &Host) -> PathBuf {
    match host.os.as_str() {
        "macos" => host.home.join("Library/Application Support/VoiceStudio"),
        "windows" => host.var("APPDATA").map(PathBuf::from).unwrap_or_else(|| host.home.join("AppData/Roaming")).join("VoiceStudio"),
        _ => host.var("XDG_CONFIG_HOME").map(PathBuf::from).unwrap_or_else(|| host.home.join(".config")).join("VoiceStudio"),
    }
}

/// Fiche publiée par l'application lancée : adresse de son moteur et étape de démarrage.
#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct Discovery {
    pub schema: u32,
    /// setup_required | installing | idle | attaching | starting | ready | unresponsive | crashed | port_in_use | failed
    #[serde(default)]
    pub stage: String,
    pub url: String,
    /// Processus de l'application (la fiche peut rester après un arrêt brutal).
    #[serde(default)]
    pub pid: Option<u32>,
    #[serde(default)]
    pub window: bool,
    #[serde(default)]
    pub remote: bool,
}

/// Lit `backend.json`. Seule une adresse de cet ordinateur est acceptée.
pub fn read_discovery(host: &Host) -> Option<Discovery> {
    let d: Discovery = serde_json::from_str(&std::fs::read_to_string(user_data(host).join("backend.json")).ok()?).ok()?;
    if d.schema != 1 || d.remote {
        return None;
    }
    let u = url::Url::parse(&d.url).ok()?;
    if u.scheme() != "http" || !matches!(u.host_str(), Some("127.0.0.1" | "localhost" | "[::1]")) {
        return None;
    }
    Some(d)
}

/// Le processus existe-t-il encore ?
pub fn alive(pid: u32) -> bool {
    if pid == 0 {
        return false;
    }
    match std::env::consts::OS {
        "linux" => Path::new(&format!("/proc/{pid}")).exists(),
        "windows" => {
            let mut cmd = std::process::Command::new("tasklist");
            cmd.args(["/FI", &format!("PID eq {pid}"), "/FO", "CSV", "/NH"]).stdin(Stdio::null()).stderr(Stdio::null());
            hide_console(&mut cmd);
            cmd.output().is_ok_and(|o| String::from_utf8_lossy(&o.stdout).contains(&format!("\"{pid}\"")))
        }
        _ => std::process::Command::new("/bin/ps")
            .args(["-p", &pid.to_string()])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success()),
    }
}

/// Étape de l'application si elle tourne (fiche publiée par un processus encore en vie).
pub fn running_stage(record: Option<&Discovery>) -> Option<String> {
    record.filter(|d| d.pid.is_some_and(alive)).map(|d| d.stage.clone())
}

/// Programme et arguments pour lancer VoiceStudio, en arrière-plan ou avec sa fenêtre.
pub fn launch_command(host: &Host, app: &Path, background: bool) -> (PathBuf, Vec<String>) {
    let flags = if background { vec![BACKGROUND_FLAG.to_string()] } else { vec![] };
    if host.os == "macos" && app.extension().is_some_and(|e| e == "app") {
        if background {
            // « open » ne transmet pas les options à une application déjà ouverte : exécutable direct.
            return (bundle_exe(app), flags);
        }
        return (PathBuf::from("/usr/bin/open"), vec!["-a".into(), app.to_string_lossy().to_string()]);
    }
    (app.to_path_buf(), flags)
}

/// Variables à retirer (`None`) ou corriger avant de lancer VoiceStudio. Lancé depuis l'AppImage de
/// MyIAStudio, il hériterait de chemins vers son image montée, qui disparaît à sa fermeture.
pub fn env_fixes(vars: &[(String, String)]) -> Vec<(String, Option<String>)> {
    let mut out = vec![("ELECTRON_RUN_AS_NODE".to_string(), None)];
    let Some(appdir) = vars.iter().find(|(k, v)| k == "APPDIR" && v.len() > 1).map(|(_, v)| v.clone()) else {
        return out;
    };
    for (k, v) in vars {
        if matches!(k.as_str(), "APPDIR" | "APPIMAGE" | "ARGV0" | "OWD") {
            out.push((k.clone(), None));
        } else if v.contains(&appdir) {
            let kept: Vec<&str> = v.split(':').filter(|p| !p.is_empty() && !p.starts_with(&appdir)).collect();
            out.push((k.clone(), (!kept.is_empty()).then(|| kept.join(":"))));
        }
    }
    out
}

/// Délai avant de relancer VoiceStudio s'il n'a toujours rien publié (ni répondu).
pub const RELAUNCH_AFTER: Duration = Duration::from_secs(60);
/// Lancements automatiques d'affilée sans succès avant d'abandonner (jusqu'au prochain clic).
const MAX_ATTEMPTS: u32 = 2;

/// Dernier lancement fait par MyIAStudio.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Launch {
    pub at: SystemTime,
    /// Code de sortie, si le programme lancé s'est arrêté en erreur.
    pub failed: Option<i32>,
    /// Lancements automatiques depuis le dernier succès (ou le dernier clic).
    pub attempts: u32,
}

fn launches() -> &'static Mutex<Option<Launch>> {
    static LAST: OnceLock<Mutex<Option<Launch>>> = OnceLock::new();
    LAST.get_or_init(Mutex::default)
}

pub fn last_launch() -> Option<Launch> {
    *launches().lock().unwrap()
}

/// VoiceStudio répond : s'il s'arrête plus tard (inactivité), on pourra le relancer tout de suite.
pub fn forget_launch() {
    *launches().lock().unwrap() = None;
}

/// Lance VoiceStudio sans attendre : en arrière-plan, ou avec sa fenêtre. Un lancement automatique
/// (`manual` faux) n'a lieu qu'une fois par minute, même si plusieurs vérifications arrivent ensemble.
pub fn launch(host: &Host, app: &Path, background: bool, manual: bool) -> AppResult<bool> {
    let now = SystemTime::now();
    {
        let mut last = launches().lock().unwrap();
        let attempts = match *last {
            _ if manual => 0,
            Some(l) if now.duration_since(l.at).unwrap_or_default() < RELAUNCH_AFTER => return Ok(false),
            Some(l) => l.attempts + 1,
            None => 1,
        };
        *last = Some(Launch { at: now, failed: None, attempts });
    }
    let (program, args) = launch_command(host, app, background);
    let mut cmd = std::process::Command::new(&program);
    cmd.args(&args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    let vars: Vec<(String, String)> = std::env::vars().collect();
    for (k, v) in env_fixes(&vars) {
        match v {
            Some(v) => cmd.env(k, v),
            None => cmd.env_remove(k),
        };
    }
    // Détaché : VoiceStudio continue si MyIAStudio se ferme (il s'arrête seul après 10 min sans usage).
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0000_0008 | 0x0000_0200); // DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP
    }
    let fail = move |code: i32| {
        let mut last = launches().lock().unwrap();
        if let Some(l) = last.as_mut().filter(|l| l.at == now) {
            l.failed = Some(code);
        }
    };
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            fail(-1);
            bail!("Impossible de lancer VoiceStudio ({}) : {e}", program.display());
        }
    };
    log::info!("VoiceStudio lancé{} : {}", if background { " en arrière-plan" } else { "" }, program.display());
    std::thread::spawn(move || {
        if let Ok(status) = child.wait() {
            if !status.success() {
                log::warn!("VoiceStudio s'est arrêté (code {:?})", status.code());
                fail(status.code().unwrap_or(-1));
            }
        }
    });
    Ok(true)
}

/// Ce que MyIAStudio sait de l'application sur cet ordinateur (adresse locale seulement).
#[derive(Debug, Clone, Serialize, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    pub installed: bool,
    /// Pourquoi VoiceStudio ne peut pas tourner ici (Mac Intel…).
    pub unsupported: Option<String>,
    /// Réglage « Démarrer VoiceStudio tout seul ».
    pub auto_start: bool,
    /// Une installation est en cours.
    pub installing: bool,
}

/// Que faire d'une adresse locale qui ne répond pas (ou qui démarre).
#[derive(Debug, Clone, PartialEq)]
pub struct Verdict {
    /// Démarrer VoiceStudio en arrière-plan maintenant.
    pub launch: bool,
    /// Nouvel état (starting | setup | error | offline) et message, s'ils changent.
    pub state: Option<(String, String)>,
}

pub const SETUP_MESSAGE: &str = "VoiceStudio est installé, mais sa configuration n'est pas terminée. Ouvre-le une fois pour choisir tes options \
                                 et télécharger un moteur de voix : ensuite, MyIAStudio le démarre tout seul.";

/// Décide d'après l'état mesuré, l'application, son étape si elle tourne et le dernier lancement.
pub fn decide(state: &str, info: &AppInfo, running: Option<&str>, launch: Option<Launch>, now: SystemTime) -> Verdict {
    let keep = Verdict { launch: false, state: None };
    let set = |s: &str, m: &str| Verdict { launch: false, state: Some((s.to_string(), m.to_string())) };
    if state == "ready" || state == "error" {
        return keep;
    }
    // L'application tourne : son étape dit ce qui se passe.
    if let Some(stage) = running {
        return match stage {
            "setup_required" => set("setup", SETUP_MESSAGE),
            "port_in_use" => set("error", "Un autre programme utilise le port de VoiceStudio. Ouvre VoiceStudio pour voir lequel."),
            "failed" | "crashed" => set("error", "VoiceStudio n'a pas pu démarrer son moteur de voix. Ouvre-le pour voir ce qui bloque."),
            "installing" => set("starting", "VoiceStudio prépare ses composants…"),
            _ if state == "starting" => keep,
            _ => set("starting", "VoiceStudio démarre…"),
        };
    }
    if state == "starting" {
        return keep;
    }
    if !info.installed {
        return set("offline", "VoiceStudio n'est pas installé sur cet ordinateur.");
    }
    if let Some(code) = launch.and_then(|l| l.failed) {
        return set("error", &format!("VoiceStudio s'est arrêté pendant son démarrage (code {code}). Ouvre-le pour voir ce qui bloque."));
    }
    if launch.is_some_and(|l| now.duration_since(l.at).unwrap_or_default() < RELAUNCH_AFTER) {
        return set("starting", "VoiceStudio démarre en arrière-plan…");
    }
    if !info.auto_start {
        return set("offline", "VoiceStudio est installé, mais pas lancé.");
    }
    if launch.is_some_and(|l| l.attempts >= MAX_ATTEMPTS) {
        return set("offline", "VoiceStudio ne démarre pas tout seul. Ouvre-le une fois pour voir ce qui bloque.");
    }
    Verdict { launch: true, state: Some(("starting".into(), "Démarrage de VoiceStudio en arrière-plan…".into())) }
}

// ───────────────────────────── Installation ─────────────────────────────

/// Avancement de l'installation, envoyé à l'interface.
#[derive(Debug, Clone, Serialize, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Install {
    /// download | install | done | error | cancelled
    pub stage: String,
    pub version: String,
    pub received: u64,
    pub total: u64,
    pub message: Option<String>,
}

impl Install {
    pub fn running(&self) -> bool {
        matches!(self.stage.as_str(), "download" | "install")
    }
}

/// Fichier publié avec une version.
#[derive(Debug, Clone, PartialEq)]
pub struct Asset {
    pub name: String,
    pub url: String,
    pub size: u64,
}

/// Installateur choisi pour cet ordinateur, et le fichier d'empreintes de la même version.
#[derive(Debug, Clone, PartialEq)]
pub struct Package {
    pub version: String,
    pub file: Asset,
    pub sums: Asset,
}

/// Choisit l'installateur dans la réponse de GitHub (`releases/latest`).
pub fn pick_package(release: &Value, os: &str, arch: &str) -> AppResult<Package> {
    if let Some(why) = unsupported(os, arch) {
        bail!("{why}");
    }
    let tag = release["tag_name"].as_str().unwrap_or("").trim();
    let version = tag.strip_prefix('v').unwrap_or(tag);
    if version.is_empty() || !version.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-') {
        bail!("Impossible de lire la dernière version de VoiceStudio sur GitHub.");
    }
    let assets: Vec<Asset> = release["assets"]
        .as_array()
        .map(|list| {
            list.iter()
                .filter_map(|a| {
                    Some(Asset {
                        name: a["name"].as_str()?.to_string(),
                        url: a["browser_download_url"].as_str()?.to_string(),
                        size: a["size"].as_u64().unwrap_or(0),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    let find = |name: &str| assets.iter().find(|a| a.name == name).cloned();
    let Some(file) = package_names(os, arch, version).iter().find_map(|n| find(n)) else {
        bail!("La version {version} de VoiceStudio n'a pas d'installateur pour cet ordinateur. Télécharge-le sur voicestudio.sh.");
    };
    let Some(sums) = find(SUMS) else {
        bail!("VoiceStudio ne publie pas d'empreintes pour la version {version} : installation arrêtée par sécurité. Télécharge-le sur voicestudio.sh.");
    };
    Ok(Package { version: version.to_string(), file, sums })
}

/// Empreinte attendue d'un fichier dans `SHA256SUMS.txt` (absente, invalide ou en double : `None`).
pub fn expected_sum(sums: &str, name: &str) -> Option<String> {
    let mut found: Option<String> = None;
    for line in sums.lines() {
        let mut parts = line.split_whitespace();
        let (Some(hash), Some(file), None) = (parts.next(), parts.next(), parts.next()) else { continue };
        if file.trim_start_matches('*') != name {
            continue;
        }
        if hash.len() != 64 || !hash.chars().all(|c| c.is_ascii_hexdigit()) {
            return None;
        }
        let hash = hash.to_ascii_lowercase();
        if found.as_ref().is_some_and(|f| *f != hash) {
            return None;
        }
        found = Some(hash);
    }
    found
}

/// D'où viennent la version et les fichiers (GitHub ; un faux serveur dans les tests).
pub struct Source {
    pub api: String,
    pub downloads: String,
}

impl Default for Source {
    fn default() -> Self {
        Source { api: RELEASES_API.into(), downloads: DOWNLOADS.into() }
    }
}

/// Télécharge vers `dest` et renvoie l'empreinte SHA-256 de ce qui a été reçu.
async fn fetch(
    http: &reqwest::Client,
    url: &str,
    dest: &Path,
    cancel: &CancellationToken,
    mut progress: impl FnMut(u64, u64),
) -> AppResult<String> {
    let resp = tokio::select! {
        r = http.get(url).send() => r?,
        _ = cancel.cancelled() => return Err(AppError::Cancelled),
    };
    if !resp.status().is_success() {
        bail!("Téléchargement de VoiceStudio impossible (erreur {}). Réessaie plus tard.", resp.status().as_u16());
    }
    let total = resp.content_length().unwrap_or(0);
    let mut file = tokio::fs::File::create(dest).await?;
    let mut hasher = Sha256::new();
    let mut received = 0u64;
    let mut stream = resp.bytes_stream();
    loop {
        let next = tokio::select! {
            c = stream.next() => c,
            _ = cancel.cancelled() => return Err(AppError::Cancelled),
        };
        let Some(chunk) = next else { break };
        let chunk = chunk.map_err(|e| AppError::Msg(format!("Téléchargement de VoiceStudio interrompu ({e}). Réessaie.")))?;
        hasher.update(&chunk);
        file.write_all(&chunk).await?;
        received += chunk.len() as u64;
        progress(received, total);
    }
    file.flush().await?;
    if total > 0 && received != total {
        bail!("Téléchargement de VoiceStudio incomplet. Réessaie.");
    }
    Ok(hex::encode(hasher.finalize()))
}

/// Exécute une commande système et attend sa fin (message d'erreur lisible sinon).
async fn run(program: &str, args: &[&OsStr]) -> AppResult<()> {
    let mut cmd = tokio::process::Command::new(program);
    cmd.args(args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::piped());
    #[cfg(windows)]
    cmd.creation_flags(0x0800_0000);
    let out = cmd.output().await.map_err(|e| AppError::Msg(format!("{program} : {e}")))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        bail!("{program} : {}", crate::util::truncate(err.trim(), 300));
    }
    Ok(())
}

/// Dossier des applications : /Applications si on peut y écrire, sinon ~/Applications.
fn applications_dir(host: &Host) -> PathBuf {
    let shared = PathBuf::from("/Applications");
    let probe = shared.join(format!(".myiastudio-{}", std::process::id()));
    if std::fs::File::create(&probe).is_ok() {
        let _ = std::fs::remove_file(&probe);
        return shared;
    }
    host.home.join("Applications")
}

/// macOS : copie VoiceStudio.app depuis l'image disque, comme le script officiel de VoiceStudio.
async fn install_dmg(host: &Host, dmg: &Path, work: &Path) -> AppResult<PathBuf> {
    let mount = work.join("montage");
    tokio::fs::create_dir_all(&mount).await?;
    let o = OsStr::new;
    let attach = [o("attach"), o("-readonly"), o("-nobrowse"), o("-noautoopen"), o("-mountpoint"), mount.as_os_str(), dmg.as_os_str()];
    if let Err(e) = run("hdiutil", &attach).await {
        bail!("Impossible d'ouvrir l'image disque de VoiceStudio ({e}). Libère de la place sur le disque, puis réessaie.");
    }
    let copied = async {
        let source = mount.join("VoiceStudio.app");
        if !source.is_dir() {
            bail!("VoiceStudio.app est absent de l'image disque téléchargée.");
        }
        let apps = applications_dir(host);
        tokio::fs::create_dir_all(&apps).await?;
        let dest = apps.join("VoiceStudio.app");
        let staged = apps.join(".VoiceStudio.app.myiastudio");
        let _ = tokio::fs::remove_dir_all(&staged).await;
        run("ditto", &[source.as_os_str(), staged.as_os_str()]).await?;
        if dest.exists() {
            tokio::fs::remove_dir_all(&dest).await?;
        }
        tokio::fs::rename(&staged, &dest).await?;
        Ok(dest)
    }
    .await;
    if run("hdiutil", &[o("detach"), mount.as_os_str(), o("-quiet")]).await.is_err() {
        let _ = run("hdiutil", &[o("detach"), mount.as_os_str(), o("-force"), o("-quiet")]).await;
    }
    let app = copied?;
    // Application téléchargée hors du navigateur : on retire quand même une éventuelle quarantaine,
    // et on la signe localement si sa signature ne tient pas (sinon macOS refuse de l'ouvrir).
    let _ = run("xattr", &[o("-dr"), o("com.apple.quarantine"), app.as_os_str()]).await;
    if run("codesign", &[o("--verify"), o("--deep"), o("--strict"), app.as_os_str()]).await.is_err() {
        if let Err(e) = run("codesign", &[o("--force"), o("--deep"), o("--sign"), o("-"), app.as_os_str()]).await {
            log::warn!("VoiceStudio : signature locale impossible ({e})");
        }
    }
    Ok(app)
}

/// Windows : installateur en mode silencieux (pour l'utilisateur seul, sans droits administrateur).
async fn install_exe(host: &Host, exe: &Path) -> AppResult<PathBuf> {
    let mut cmd = tokio::process::Command::new(exe);
    cmd.arg("/S").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    let status = cmd.status().await.map_err(|e| AppError::Msg(format!("Impossible de lancer l'installateur de VoiceStudio : {e}")))?;
    if !status.success() {
        bail!("L'installateur de VoiceStudio s'est arrêté (code {}).", status.code().unwrap_or(-1));
    }
    for _ in 0..30 {
        if let Some(app) = find_app(host) {
            return Ok(app);
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
    bail!("L'installateur de VoiceStudio s'est terminé sans installer l'application. Télécharge-le sur voicestudio.sh.")
}

/// Linux : l'AppImage devient `~/.local/bin/VoiceStudio`, là où la met le script officiel.
async fn install_appimage(host: &Host, image: &Path) -> AppResult<PathBuf> {
    let dir = host.home.join(".local/bin");
    tokio::fs::create_dir_all(&dir).await?;
    let dest = dir.join("VoiceStudio");
    let staged = dir.join(".VoiceStudio.myiastudio");
    tokio::fs::copy(image, &staged).await?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        tokio::fs::set_permissions(&staged, std::fs::Permissions::from_mode(0o755)).await?;
    }
    tokio::fs::rename(&staged, &dest).await?;
    Ok(dest)
}

/// Télécharge, vérifie et installe la dernière version. `report` reçoit l'avancement.
pub async fn install_from(
    http: &reqwest::Client,
    source: &Source,
    host: &Host,
    work: &Path,
    cancel: &CancellationToken,
    mut report: impl FnMut(Install),
) -> AppResult<(String, PathBuf)> {
    let resp = tokio::select! {
        r = http.get(&source.api).header("Accept", "application/vnd.github+json").send() => r,
        _ = cancel.cancelled() => return Err(AppError::Cancelled),
    };
    let resp = resp.map_err(|e| AppError::Msg(format!("GitHub ne répond pas ({e}). Vérifie ta connexion à Internet, puis réessaie.")))?;
    if !resp.status().is_success() {
        bail!("Impossible de trouver la dernière version de VoiceStudio sur GitHub (erreur {}). Réessaie plus tard.", resp.status().as_u16());
    }
    let release: Value = resp.json().await?;
    let pkg = pick_package(&release, &host.os, &host.arch)?;
    for a in [&pkg.file, &pkg.sums] {
        if !a.url.to_ascii_lowercase().starts_with(&source.downloads.to_ascii_lowercase()) {
            bail!("Adresse de téléchargement inattendue pour VoiceStudio : installation arrêtée par sécurité.");
        }
    }
    let mut state = Install { stage: "download".into(), version: pkg.version.clone(), total: pkg.file.size, ..Default::default() };
    report(state.clone());

    tokio::fs::create_dir_all(work).await?;
    let sums = http.get(&pkg.sums.url).send().await?;
    if !sums.status().is_success() {
        bail!("Impossible de lire les empreintes de VoiceStudio (erreur {}). Réessaie plus tard.", sums.status().as_u16());
    }
    let Some(expected) = expected_sum(&sums.text().await?, &pkg.file.name) else {
        bail!("Empreinte de {} absente ou illisible : installation arrêtée par sécurité.", pkg.file.name);
    };

    let package = work.join(&pkg.file.name);
    let mut last = Instant::now();
    let actual = fetch(http, &pkg.file.url, &package, cancel, |received, total| {
        if last.elapsed() >= Duration::from_millis(250) || (total > 0 && received >= total) {
            last = Instant::now();
            state.received = received;
            if total > 0 {
                state.total = total;
            }
            report(state.clone());
        }
    })
    .await?;
    if actual != expected {
        bail!("Le fichier téléchargé ne correspond pas à celui publié par VoiceStudio : installation arrêtée par sécurité. Réessaie.");
    }
    if cancel.is_cancelled() {
        return Err(AppError::Cancelled);
    }

    state.stage = "install".into();
    report(state.clone());
    let app = match host.os.as_str() {
        "macos" => install_dmg(host, &package, work).await?,
        "windows" => install_exe(host, &package).await?,
        _ => install_appimage(host, &package).await?,
    };
    Ok((pkg.version, app))
}

struct Slot {
    state: Option<Install>,
    cancel: Option<CancellationToken>,
}

fn slot() -> &'static Mutex<Slot> {
    static SLOT: OnceLock<Mutex<Slot>> = OnceLock::new();
    SLOT.get_or_init(|| Mutex::new(Slot { state: None, cancel: None }))
}

/// Dernier état de l'installation (pour l'interface qui s'ouvre en cours de route).
pub fn install_state() -> Option<Install> {
    slot().lock().unwrap().state.clone()
}

pub fn installing() -> bool {
    install_state().is_some_and(|s| s.running())
}

pub fn cancel_install() {
    if let Some(c) = slot().lock().unwrap().cancel.as_ref() {
        c.cancel();
    }
}

fn publish(core: &Shared, state: Install) {
    slot().lock().unwrap().state = Some(state.clone());
    core.emit(INSTALL_EVENT, state);
}

/// Lance l'installation en arrière-plan ; l'avancement arrive par l'événement `voicestudio-install`.
pub fn start_install(core: &Shared) -> AppResult<Install> {
    let host = Host::current();
    if let Some(why) = unsupported(&host.os, &host.arch) {
        bail!("{why}");
    }
    let cancel = CancellationToken::new();
    let first = Install { stage: "download".into(), ..Default::default() };
    {
        let mut s = slot().lock().unwrap();
        if s.state.as_ref().is_some_and(Install::running) {
            bail!("VoiceStudio est déjà en cours d'installation.");
        }
        s.state = Some(first.clone());
        s.cancel = Some(cancel.clone());
    }
    let core = core.clone();
    tauri::async_runtime::spawn(async move {
        let work = core.paths.tmp.join("voicestudio-installation");
        let _ = tokio::fs::remove_dir_all(&work).await;
        let reporter = core.clone();
        let result = install_from(&core.http, &Source::default(), &host, &work, &cancel, |s| publish(&reporter, s)).await;
        let _ = tokio::fs::remove_dir_all(&work).await;
        let mut last = install_state().unwrap_or_default();
        last.received = last.total.max(last.received);
        match result {
            Ok((version, app)) => {
                log::info!("VoiceStudio {version} installé : {}", app.display());
                last.stage = "done".into();
                last.version = version;
                // Première ouverture avec sa fenêtre : sa configuration se fait une seule fois, là.
                last.message = Some(match launch(&host, &app, false, true) {
                    Ok(_) => "VoiceStudio est installé. Sa fenêtre s'ouvre : termine sa configuration (une seule fois). Ensuite, MyIAStudio le démarre tout seul.".into(),
                    Err(e) => format!("VoiceStudio est installé, mais il ne s'est pas ouvert : {e}"),
                });
            }
            Err(AppError::Cancelled) => {
                last.stage = "cancelled".into();
                last.message = Some("Installation annulée.".into());
            }
            Err(e) => {
                log::warn!("Installation de VoiceStudio : {e}");
                last.stage = "error".into();
                last.message = Some(e.to_string());
            }
        }
        slot().lock().unwrap().cancel = None;
        publish(&core, last);
    });
    Ok(first)
}

#[cfg(test)]
mod tests {
    use super::super::fake::*;
    use super::*;
    use serde_json::json;
    use std::sync::Arc;

    fn host(os: &str, arch: &str, home: &Path, extra: &[(&str, &str)]) -> Host {
        let mut vars = vec![("HOME".to_string(), home.to_string_lossy().to_string())];
        vars.extend(extra.iter().map(|(k, v)| (k.to_string(), v.to_string())));
        Host::new(os, arch, vars)
    }

    #[test]
    fn supported_systems_and_package_names() {
        assert_eq!(unsupported("macos", "aarch64"), None);
        assert!(unsupported("macos", "x86_64").unwrap().contains("Mac Intel"));
        assert!(unsupported("linux", "aarch64").is_some());
        assert_eq!(package_names("macos", "aarch64", "0.5.10"), ["VoiceStudio-0.5.10-mac-arm64.dmg"]);
        assert_eq!(package_names("linux", "x86_64", "0.5.10"), ["VoiceStudio-0.5.10-linux-x64.AppImage"]);
        assert_eq!(package_names("windows", "x86_64", "0.5.10"), ["VoiceStudio-0.5.10-win-x64.exe"]);
        assert_eq!(package_names("windows", "aarch64", "1.0.0"), ["VoiceStudio-1.0.0-win-arm64.exe", "VoiceStudio-1.0.0-win-x64.exe"]);
    }

    fn release(names: &[&str]) -> Value {
        json!({
            "tag_name": "v0.5.10",
            "assets": names.iter().map(|n| json!({
                "name": n,
                "size": 1234,
                "browser_download_url": format!("{DOWNLOADS}v0.5.10/{n}"),
            })).collect::<Vec<_>>(),
        })
    }

    #[test]
    fn package_choice() {
        let r = release(&["VoiceStudio-0.5.10-win-x64.exe", "VoiceStudio-0.5.10-mac-arm64.dmg", "VoiceStudio-0.5.10-mac-arm64.zip", SUMS]);
        let p = pick_package(&r, "macos", "aarch64").unwrap();
        assert_eq!(p.version, "0.5.10");
        assert_eq!(p.file.name, "VoiceStudio-0.5.10-mac-arm64.dmg");
        assert_eq!(p.file.size, 1234);
        assert_eq!(p.sums.name, SUMS);
        // Windows ARM sans version native : la version x64.
        assert_eq!(pick_package(&r, "windows", "aarch64").unwrap().file.name, "VoiceStudio-0.5.10-win-x64.exe");
        // Pas d'AppImage dans cette version.
        assert!(pick_package(&r, "linux", "x86_64").unwrap_err().to_string().contains("pas d'installateur"));
        // Mac Intel : refusé avant tout téléchargement.
        assert!(pick_package(&r, "macos", "x86_64").unwrap_err().to_string().contains("Mac Intel"));
        // Pas d'empreintes : on n'installe pas.
        let r = release(&["VoiceStudio-0.5.10-mac-arm64.dmg"]);
        assert!(pick_package(&r, "macos", "aarch64").unwrap_err().to_string().contains("empreintes"));
        // Version illisible.
        let mut r = release(&["VoiceStudio-0.5.10-mac-arm64.dmg", SUMS]);
        r["tag_name"] = json!("v1/../x");
        assert!(pick_package(&r, "macos", "aarch64").is_err());
    }

    #[test]
    fn checksums() {
        let a = "a".repeat(64);
        let b = "B".repeat(64);
        let sums = format!("{a}  VoiceStudio-0.5.10-linux-x64.AppImage\n{b} *VoiceStudio-0.5.10-win-x64.exe\nnot a line\n");
        assert_eq!(expected_sum(&sums, "VoiceStudio-0.5.10-linux-x64.AppImage"), Some(a.clone()));
        assert_eq!(expected_sum(&sums, "VoiceStudio-0.5.10-win-x64.exe"), Some("b".repeat(64)));
        assert_eq!(expected_sum(&sums, "VoiceStudio-0.5.10-mac-arm64.dmg"), None);
        // Deux empreintes différentes pour le même fichier : refusé.
        let twice = format!("{a}  x.dmg\n{}  x.dmg\n", "c".repeat(64));
        assert_eq!(expected_sum(&twice, "x.dmg"), None);
        assert_eq!(expected_sum("1234  x.dmg", "x.dmg"), None);
    }

    #[test]
    fn registry_output() {
        let out = "\r\nHKEY_CURRENT_USER\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\Other\r\n    DisplayName    REG_SZ    Other app\r\n    InstallLocation    REG_SZ    C:\\Other\r\n\r\n\
                   HKEY_CURRENT_USER\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\5f1a-uuid\r\n    InstallLocation    REG_SZ    D:\\Apps\\VoiceStudio\r\n    DisplayName    REG_SZ    VoiceStudio 0.5.10\r\n    NoModify    REG_DWORD    0x1\r\n\r\n\
                   HKEY_CURRENT_USER\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\VoiceStudio Tools\r\n    DisplayName    REG_SZ    VoiceStudio Tools\r\n    InstallLocation    REG_SZ    C:\\Tools\r\n";
        assert_eq!(parse_uninstall(out), [PathBuf::from("D:\\Apps\\VoiceStudio")]);
    }

    #[test]
    fn installed_app_is_found_where_installers_put_it() {
        let dir = tempfile::tempdir().unwrap();
        let h = host("linux", "x86_64", dir.path(), &[("PATH", "/nonexistent")]);
        assert_eq!(find_app(&h), None);
        let bin = dir.path().join(".local/bin");
        std::fs::create_dir_all(&bin).unwrap();
        std::fs::write(bin.join("VoiceStudio"), b"#!/bin/sh\n").unwrap();
        // Pas exécutable : ignoré.
        #[cfg(unix)]
        {
            assert_eq!(find_app(&h), None);
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(bin.join("VoiceStudio"), std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        assert_eq!(find_app(&h), Some(bin.join("VoiceStudio")));

        // macOS : le paquet compte s'il contient son exécutable (nom lu dans Info.plist).
        let h = host("macos", "aarch64", dir.path(), &[]);
        let app = dir.path().join("Applications/VoiceStudio.app");
        std::fs::create_dir_all(app.join("Contents/MacOS")).unwrap();
        assert_eq!(find_app(&h), None);
        std::fs::write(
            app.join("Contents/Info.plist"),
            "<plist><dict><key>CFBundleExecutable</key>\n\t<string>VoiceStudio Helper</string></dict></plist>",
        )
        .unwrap();
        std::fs::write(app.join("Contents/MacOS/VoiceStudio Helper"), b"").unwrap();
        assert_eq!(find_app(&h), Some(app.clone()));
        let (program, args) = launch_command(&h, &app, true);
        assert_eq!(program, app.join("Contents/MacOS/VoiceStudio Helper"));
        assert_eq!(args, [BACKGROUND_FLAG]);
        let (program, args) = launch_command(&h, &app, false);
        assert_eq!(program, PathBuf::from("/usr/bin/open"));
        assert_eq!(args, ["-a".to_string(), app.to_string_lossy().to_string()]);

        // Windows : dossier par défaut de l'installateur (pour l'utilisateur).
        let local = dir.path().join("Local");
        let h = host("windows", "x86_64", dir.path(), &[("LocalAppData", local.to_str().unwrap())]);
        let exe = local.join("Programs\\VoiceStudio").join("VoiceStudio.exe");
        assert!(candidates(&h).contains(&exe));
    }

    #[test]
    fn data_folder_per_system() {
        let home = Path::new("/home/ana");
        assert_eq!(user_data(&host("linux", "x86_64", home, &[])), home.join(".config/VoiceStudio"));
        assert_eq!(user_data(&host("linux", "x86_64", home, &[("XDG_CONFIG_HOME", "/cfg")])), Path::new("/cfg/VoiceStudio"));
        assert_eq!(user_data(&host("macos", "aarch64", home, &[])), home.join("Library/Application Support/VoiceStudio"));
        assert_eq!(user_data(&host("windows", "x86_64", home, &[("APPDATA", "C:\\Roaming")])), Path::new("C:\\Roaming").join("VoiceStudio"));
    }

    #[test]
    fn discovery_record() {
        let dir = tempfile::tempdir().unwrap();
        let h = host("linux", "x86_64", dir.path(), &[]);
        assert_eq!(read_discovery(&h), None);
        let folder = dir.path().join(".config/VoiceStudio");
        std::fs::create_dir_all(&folder).unwrap();
        let write = |v: Value| std::fs::write(folder.join("backend.json"), v.to_string()).unwrap();
        let me = std::process::id();
        write(json!({"schema": 1, "stage": "setup_required", "url": "http://127.0.0.1:4900", "pid": me, "version": "0.5.10", "headless": true, "window": false, "remote": false}));
        let d = read_discovery(&h).unwrap();
        assert_eq!(d.url, "http://127.0.0.1:4900");
        assert_eq!(d.pid, Some(me));
        // Processus en vie (ce test) : l'étape compte. Processus disparu : la fiche est ignorée.
        #[cfg(target_os = "linux")]
        {
            assert_eq!(running_stage(Some(&d)).as_deref(), Some("setup_required"));
            let gone = Discovery { pid: Some(u32::MAX - 1), ..d.clone() };
            assert_eq!(running_stage(Some(&gone)), None);
        }
        assert_eq!(running_stage(Some(&Discovery { pid: None, ..d })), None);
        // Jamais une adresse hors de cet ordinateur, ni une fiche de connexion à distance.
        write(json!({"schema": 1, "stage": "ready", "url": "http://192.168.1.5:3900"}));
        assert_eq!(read_discovery(&h), None);
        write(json!({"schema": 1, "stage": "ready", "url": "http://127.0.0.1:3900", "remote": true}));
        assert_eq!(read_discovery(&h), None);
        write(json!({"schema": 2, "stage": "ready", "url": "http://127.0.0.1:3900"}));
        assert_eq!(read_discovery(&h), None);
    }

    #[test]
    fn appimage_variables_are_cleaned() {
        let vars: Vec<(String, String)> = [
            ("APPDIR", "/tmp/.mount_MyIAS1"),
            ("APPIMAGE", "/home/a/MyIAStudio.AppImage"),
            ("PATH", "/tmp/.mount_MyIAS1/usr/bin:/usr/bin:/bin"),
            ("GTK_PATH", "/tmp/.mount_MyIAS1/usr/lib/gtk-3.0"),
            ("XDG_DATA_DIRS", "/tmp/.mount_MyIAS1/usr/share:/usr/share"),
            ("HOME", "/home/a"),
        ]
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
        let fixes: HashMap<String, Option<String>> = env_fixes(&vars).into_iter().collect();
        assert_eq!(fixes["ELECTRON_RUN_AS_NODE"], None);
        assert_eq!(fixes["APPDIR"], None);
        assert_eq!(fixes["APPIMAGE"], None);
        assert_eq!(fixes["PATH"].as_deref(), Some("/usr/bin:/bin"));
        assert_eq!(fixes["GTK_PATH"], None);
        assert_eq!(fixes["XDG_DATA_DIRS"].as_deref(), Some("/usr/share"));
        assert!(!fixes.contains_key("HOME"));
        // Hors AppImage : rien d'autre à corriger.
        assert_eq!(env_fixes(&[("PATH".into(), "/usr/bin".into())]).len(), 1);
    }

    #[test]
    fn what_to_do_when_voicestudio_does_not_answer() {
        let now = SystemTime::now();
        let installed = AppInfo { installed: true, auto_start: true, ..Default::default() };
        let state = |v: &Verdict| v.state.as_ref().map(|(s, _)| s.clone()).unwrap_or_default();
        let ago = |s: u64| now - Duration::from_secs(s);

        // Installé, pas lancé : on le démarre.
        let v = decide("offline", &installed, None, None, now);
        assert!(v.launch);
        assert_eq!(state(&v), "starting");
        // Démarrage automatique coupé : on le dit, sans lancer.
        let v = decide("offline", &AppInfo { auto_start: false, ..installed.clone() }, None, None, now);
        assert!(!v.launch);
        assert_eq!(state(&v), "offline");
        // Pas installé.
        let v = decide("offline", &AppInfo { auto_start: true, ..Default::default() }, None, None, now);
        assert!(!v.launch);
        assert!(v.state.unwrap().1.contains("pas installé"));
        // Lancé il y a peu : on patiente, sans relancer.
        let v = decide("offline", &installed, None, Some(Launch { at: ago(20), failed: None, attempts: 1 }), now);
        assert!(!v.launch);
        assert_eq!(state(&v), "starting");
        // Toujours rien une minute après (ou arrêté depuis, après inactivité) : on relance.
        assert!(decide("offline", &installed, None, Some(Launch { at: ago(61), failed: None, attempts: 1 }), now).launch);
        // Deux lancements sans succès : on arrête de le relancer tout seul.
        let v = decide("offline", &installed, None, Some(Launch { at: ago(61), failed: None, attempts: 2 }), now);
        assert!(!v.launch);
        assert!(v.state.unwrap().1.contains("Ouvre-le"));
        // Arrêté en erreur juste après le lancement : pas de relance en boucle.
        let v = decide("offline", &installed, None, Some(Launch { at: ago(600), failed: Some(1), attempts: 1 }), now);
        assert!(!v.launch);
        assert!(v.state.unwrap().1.contains("code 1"));

        // L'application tourne : son étape publiée dit ce qui se passe, sans relance.
        let launched = Some(Launch { at: ago(90), failed: None, attempts: 1 });
        let v = decide("offline", &installed, Some("setup_required"), launched, now);
        assert_eq!((v.launch, state(&v)), (false, "setup".to_string()));
        assert_eq!(state(&decide("offline", &installed, Some("installing"), launched, now)), "starting");
        assert_eq!(state(&decide("offline", &installed, Some("starting"), None, now)), "starting");
        assert_eq!(state(&decide("offline", &installed, Some("crashed"), launched, now)), "error");
        assert_eq!(state(&decide("offline", &installed, Some("port_in_use"), None, now)), "error");
        // Prêt, ou le moteur répond qu'il démarre : rien à changer.
        assert_eq!(decide("ready", &installed, Some("ready"), launched, now), Verdict { launch: false, state: None });
        assert_eq!(decide("starting", &installed, Some("starting"), launched, now), Verdict { launch: false, state: None });
        assert_eq!(decide("starting", &installed, None, None, now), Verdict { launch: false, state: None });
    }

    /// Faux VoiceStudio (script) : lancé en arrière-plan, il publie sa fiche puis s'arrête.
    #[cfg(target_os = "linux")]
    #[test]
    fn background_launch_and_published_stage() {
        use std::os::unix::fs::PermissionsExt;
        let home = tempfile::tempdir().unwrap();
        let h = host("linux", "x86_64", home.path(), &[("PATH", "/nonexistent")]);
        let bin = home.path().join(".local/bin");
        std::fs::create_dir_all(&bin).unwrap();
        let script = "#!/bin/sh\nroot=\"$(dirname \"$0\")/../..\"\necho \"$@\" > \"$root/arguments\"\nmkdir -p \"$root/.config/VoiceStudio\"\n\
                      printf '{\"schema\":1,\"stage\":\"setup_required\",\"url\":\"http://127.0.0.1:3900\",\"pid\":%s}' $$ > \"$root/.config/VoiceStudio/backend.json\"\n\
                      sleep 2\n";
        std::fs::write(bin.join("VoiceStudio"), script).unwrap();
        std::fs::set_permissions(bin.join("VoiceStudio"), std::fs::Permissions::from_mode(0o755)).unwrap();
        let app = find_app(&h).unwrap();

        assert!(launch(&h, &app, true, true).unwrap());
        // Un lancement automatique juste après ne relance pas.
        assert!(!launch(&h, &app, true, false).unwrap());
        let wait = Instant::now();
        while running_stage(read_discovery(&h).as_ref()).is_none() && wait.elapsed() < Duration::from_secs(5) {
            std::thread::sleep(Duration::from_millis(50));
        }
        assert_eq!(running_stage(read_discovery(&h).as_ref()).as_deref(), Some("setup_required"));
        assert_eq!(std::fs::read_to_string(home.path().join("arguments")).unwrap().trim(), BACKGROUND_FLAG);
        let l = last_launch().unwrap();
        assert_eq!((l.failed, l.attempts), (None, 0));

        // Arrêté : la fiche reste, mais son processus n'existe plus.
        let wait = Instant::now();
        while running_stage(read_discovery(&h).as_ref()).is_some() && wait.elapsed() < Duration::from_secs(10) {
            std::thread::sleep(Duration::from_millis(100));
        }
        assert!(read_discovery(&h).is_some());
        assert_eq!(running_stage(read_discovery(&h).as_ref()), None);
        assert_eq!(last_launch().unwrap().failed, None);
        forget_launch();
    }

    fn sha(bytes: &[u8]) -> String {
        hex::encode(Sha256::digest(bytes))
    }

    /// Faux GitHub : la dernière version, l'AppImage et ses empreintes.
    async fn fake_github(image: &'static [u8], sum: String) -> (Source, Arc<std::sync::Mutex<Vec<Seen>>>) {
        let base: Arc<Mutex<String>> = Arc::default();
        let b = base.clone();
        let (url, seen) = fake_server_raw(Arc::new(move |r: &Seen| {
            let base = b.lock().unwrap().clone();
            match r.path.as_str() {
                "/latest" => Reply::json(
                    200,
                    json!({
                        "tag_name": "v0.5.10",
                        "assets": [
                            {"name": "VoiceStudio-0.5.10-linux-x64.AppImage", "size": image.len(), "browser_download_url": format!("{base}/dl/VoiceStudio-0.5.10-linux-x64.AppImage")},
                            {"name": "SHA256SUMS.txt", "size": 100, "browser_download_url": format!("{base}/dl/SHA256SUMS.txt")},
                        ]
                    })
                    .to_string(),
                ),
                "/dl/VoiceStudio-0.5.10-linux-x64.AppImage" => Reply::bytes("application/octet-stream", image),
                "/dl/SHA256SUMS.txt" => Reply::bytes("text/plain", format!("{sum}  VoiceStudio-0.5.10-linux-x64.AppImage\n").as_bytes()),
                _ => Reply::json(404, "{}"),
            }
        }))
        .await;
        *base.lock().unwrap() = url.clone();
        (Source { api: format!("{url}/latest"), downloads: format!("{url}/dl/") }, seen)
    }

    #[tokio::test]
    async fn install_downloads_checks_and_installs() {
        const IMAGE: &[u8] = b"\x7fELF fausse AppImage de VoiceStudio";
        let (source, _) = fake_github(IMAGE, sha(IMAGE)).await;
        let home = tempfile::tempdir().unwrap();
        let h = host("linux", "x86_64", home.path(), &[]);
        let work = home.path().join("travail");
        let mut steps: Vec<Install> = Vec::new();
        let (version, app) = install_from(&test_client(), &source, &h, &work, &CancellationToken::new(), |s| steps.push(s)).await.unwrap();
        assert_eq!(version, "0.5.10");
        assert_eq!(app, home.path().join(".local/bin/VoiceStudio"));
        assert_eq!(std::fs::read(&app).unwrap(), IMAGE);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(&app).unwrap().permissions().mode() & 0o777, 0o755);
        }
        assert_eq!(find_app(&h), Some(app));
        assert_eq!(steps.first().unwrap().stage, "download");
        assert_eq!(steps.first().unwrap().version, "0.5.10");
        assert!(steps.iter().any(|s| s.stage == "download" && s.received == IMAGE.len() as u64));
        assert_eq!(steps.last().unwrap().stage, "install");
    }

    #[tokio::test]
    async fn install_refuses_a_file_that_does_not_match() {
        let (source, _) = fake_github(b"fichier modifie", sha(b"autre chose")).await;
        let home = tempfile::tempdir().unwrap();
        let h = host("linux", "x86_64", home.path(), &[]);
        let err = install_from(&test_client(), &source, &h, &home.path().join("travail"), &CancellationToken::new(), |_| {}).await.unwrap_err();
        assert!(err.to_string().contains("ne correspond pas"), "{err}");
        assert_eq!(find_app(&h), None);

        // Téléchargement hors du dépôt de VoiceStudio : refusé avant tout téléchargement.
        let (mut source, seen) = fake_github(b"x", sha(b"x")).await;
        source.downloads = "https://github.com/VoiceStudio-Labs/VoiceStudio/releases/download/".into();
        let err = install_from(&test_client(), &source, &h, &home.path().join("travail"), &CancellationToken::new(), |_| {}).await.unwrap_err();
        assert!(err.to_string().contains("inattendue"), "{err}");
        assert_eq!(seen.lock().unwrap().len(), 1);

        // Annulée.
        let (source, _) = fake_github(b"x", sha(b"x")).await;
        let cancel = CancellationToken::new();
        cancel.cancel();
        let err = install_from(&test_client(), &source, &h, &home.path().join("travail"), &cancel, |_| {}).await.unwrap_err();
        assert!(matches!(err, AppError::Cancelled));
    }
}
