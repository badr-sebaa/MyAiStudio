use crate::db::Db;
use crate::error::{AppError, AppResult};
use crate::media::ffmpeg::Ffmpeg;
use crate::settings::{self, AppSettings};
use crate::vault::Vault;
use serde::Serialize;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, RwLock};
use std::time::Duration;
use tauri::{AppHandle, Emitter};
use tokio_util::sync::CancellationToken;

pub struct Paths {
    pub app_data: PathBuf,
    pub fonts: PathBuf,
    pub bin: PathBuf,
    pub styles: PathBuf,
    pub tmp: PathBuf,
    pub default_output: PathBuf,
}

pub struct Core {
    pub app: AppHandle,
    pub db: Db,
    pub vault: Vault,
    pub http: reqwest::Client,
    pub paths: Paths,
    /// Projets en cours de génération → jeton d'annulation.
    pub jobs: Mutex<HashMap<String, CancellationToken>>,
    pub ffmpeg: RwLock<Option<Ffmpeg>>,
    /// Limite le nombre de projets générés en parallèle.
    pub pipeline_slots: tokio::sync::Semaphore,
    /// Une seule publication à la fois (bande passante).
    pub publish_lock: tokio::sync::Mutex<()>,
    /// Sérialise les appels ElevenLabs (limite de requêtes simultanées des comptes gratuits).
    pub eleven_lock: tokio::sync::Mutex<()>,
    /// Réveille le planificateur de publications (nouvelle publication, « Publier maintenant »).
    pub scheduler_wake: tokio::sync::Notify,
}

pub type Shared = Arc<Core>;

pub fn build_http() -> AppResult<reqwest::Client> {
    reqwest::Client::builder()
        .user_agent(concat!("MyIAStudio/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(Duration::from_secs(30))
        .pool_idle_timeout(Duration::from_secs(60))
        .build()
        .map_err(AppError::from)
}

impl Core {
    pub fn settings(&self) -> AppSettings {
        settings::load(&self.db).unwrap_or_default()
    }

    pub fn secret(&self, name: &str) -> Option<String> {
        match self.vault.get(&self.db, name) {
            Ok(Some(v)) if !v.trim().is_empty() => Some(v.trim().to_string()),
            Ok(_) => None,
            Err(e) => {
                log::warn!("Secret {name} illisible : {e}");
                None
            }
        }
    }

    pub fn require_secret(&self, name: &str, label: &str) -> AppResult<String> {
        self.secret(name).ok_or_else(|| {
            let place = if name.starts_with("oauth:") {
                "sur la page du réseau (YouTube, TikTok ou Instagram) → Clés API"
            } else {
                "dans « Paramètres »"
            };
            AppError::Msg(format!("Clé manquante : {label}. Ajoute-la {place}."))
        })
    }

    pub fn emit<S: Serialize + Clone>(&self, event: &str, payload: S) {
        if let Err(e) = self.app.emit(event, payload) {
            log::debug!("emit {event} : {e}");
        }
    }

    /// Dossier de sortie des vidéos (réglage utilisateur ou ~/Vidéos/MyIAStudio).
    pub fn output_dir(&self) -> PathBuf {
        let s = self.settings();
        if s.output_dir.trim().is_empty() {
            self.paths.default_output.clone()
        } else {
            PathBuf::from(s.output_dir.trim())
        }
    }

    /// FFmpeg détecté (mis en cache).
    pub async fn ffmpeg(&self) -> AppResult<Ffmpeg> {
        if let Ok(guard) = self.ffmpeg.read() {
            if let Some(f) = guard.as_ref() {
                return Ok(f.clone());
            }
        }
        let found = crate::media::ffmpeg::detect(self).await?;
        if let Ok(mut guard) = self.ffmpeg.write() {
            *guard = Some(found.clone());
        }
        Ok(found)
    }

    pub fn reset_ffmpeg_cache(&self) {
        if let Ok(mut guard) = self.ffmpeg.write() {
            *guard = None;
        }
    }
}
