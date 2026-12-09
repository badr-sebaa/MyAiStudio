//! VoiceStudio : état de l'application, voix (clonage, création, voix prêtes à l'emploi),
//! essais d'écoute, et tout l'onglet VoiceStudio (synthèse libre, historique, outils, livre audio,
//! doublage). Les extraits sont renvoyés tels quels (octets) : l'interface les lit depuis la mémoire,
//! car sous Linux le lecteur audio de WebKitGTK ne sait pas ouvrir les fichiers locaux (`asset://`).

use super::St;
use crate::bail;
use crate::error::AppResult;
use crate::providers::voicestudio::dub::{self, DubRequest};
use crate::providers::voicestudio::jobs::{self, BookRequest, Job};
use crate::providers::voicestudio::tools::{self, BookImport, BookPlan, FileTranscript, Output, SfxStatus, SpeakRequest, Take, TranscribeOptions};
use crate::providers::voicestudio::app::{self, Install};
use crate::providers::voicestudio::{self, ArchetypePage, ArchetypeQuery, Catalog, DesignChoice, Status, Voice};
use crate::settings::VoiceSettings;
use std::path::Path;
use tauri::ipc::Response;

#[tauri::command]
pub async fn voicestudio_status(state: St<'_>) -> AppResult<Status> {
    Ok(voicestudio::status(&state).await)
}

/// Installe la dernière version de VoiceStudio ; l'avancement arrive par l'événement « voicestudio-install ».
#[tauri::command]
pub async fn voicestudio_install(state: St<'_>) -> AppResult<Install> {
    app::start_install(state.inner())
}

#[tauri::command]
pub async fn voicestudio_install_cancel() -> AppResult<()> {
    app::cancel_install();
    Ok(())
}

/// Installation en cours ou dernière terminée (pour une page ouverte en cours de route).
#[tauri::command]
pub async fn voicestudio_install_state() -> AppResult<Option<Install>> {
    Ok(app::install_state())
}

/// Ouvre VoiceStudio avec sa fenêtre (première configuration, réglages, problème à voir).
#[tauri::command]
pub async fn voicestudio_open() -> AppResult<()> {
    voicestudio::open_app(true)
}

/// Démarre VoiceStudio en arrière-plan tout de suite (bouton « Démarrer VoiceStudio »).
#[tauri::command]
pub async fn voicestudio_start() -> AppResult<()> {
    voicestudio::open_app(false)
}

/// État, moteurs et voix enregistrées (jamais d'erreur : l'état explique ce qui ne va pas).
#[tauri::command]
pub async fn voicestudio_catalog(state: St<'_>) -> AppResult<Catalog> {
    Ok(voicestudio::catalog(&state).await)
}

/// Clone une voix à partir d'un enregistrement audio ou d'une vidéo.
#[tauri::command]
pub async fn voicestudio_clone(state: St<'_>, name: String, path: String, transcript: String) -> AppResult<Voice> {
    voicestudio::clone_voice(&state, &name, Path::new(&path), &transcript).await
}

/// Crée une voix à partir d'une description (genre, âge, hauteur...).
#[tauri::command]
pub async fn voicestudio_design(state: St<'_>, name: String, choice: DesignChoice) -> AppResult<Voice> {
    voicestudio::design_voice(&state, &name, &choice).await
}

#[tauri::command]
pub async fn voicestudio_archetypes(state: St<'_>, query: ArchetypeQuery) -> AppResult<ArchetypePage> {
    voicestudio::archetypes(&state, &query).await
}

/// Ajoute une voix prête à l'emploi aux voix de l'utilisateur.
#[tauri::command]
pub async fn voicestudio_use_archetype(state: St<'_>, id: String, name: String) -> AppResult<Voice> {
    voicestudio::use_archetype(&state, &id, &name).await
}

/// Extrait d'écoute d'une voix prête à l'emploi (audio brut).
#[tauri::command]
pub async fn voicestudio_archetype_preview(state: St<'_>, id: String) -> AppResult<Response> {
    Ok(Response::new(voicestudio::archetype_preview(&state, &id).await?))
}

/// Essai de la voix réglée (moteur, voix, vitesse) dans la langue des vidéos (audio MP3 brut).
#[tauri::command]
pub async fn voicestudio_try(state: St<'_>, voice: VoiceSettings) -> AppResult<Response> {
    Ok(Response::new(voicestudio::try_voice(&state, &voice).await?))
}

#[tauri::command]
pub async fn voicestudio_rename(state: St<'_>, id: String, name: String) -> AppResult<()> {
    voicestudio::rename_voice(&state, &id, &name).await
}

#[tauri::command]
pub async fn voicestudio_delete(state: St<'_>, id: String) -> AppResult<()> {
    voicestudio::delete_voice(&state, &id).await
}

// ───────────────────────────── Onglet VoiceStudio ─────────────────────────────

/// Fait lire un texte ; la prise est rangée dans l'historique de VoiceStudio.
#[tauri::command]
pub async fn voicestudio_speak(state: St<'_>, request: SpeakRequest) -> AppResult<Take> {
    tools::speak(&state, &request).await
}

#[tauri::command]
pub async fn voicestudio_history(state: St<'_>) -> AppResult<Vec<Take>> {
    tools::history(&state).await
}

#[tauri::command]
pub async fn voicestudio_history_delete(state: St<'_>, id: String) -> AppResult<()> {
    tools::history_delete(&state, &id).await
}

#[tauri::command]
pub async fn voicestudio_history_star(state: St<'_>, id: String, starred: bool) -> AppResult<()> {
    tools::history_star(&state, &id, starred).await
}

#[tauri::command]
pub async fn voicestudio_history_clear(state: St<'_>) -> AppResult<()> {
    tools::history_clear(&state).await
}

/// Fichier produit par VoiceStudio (audio brut, pour l'écoute dans l'application).
#[tauri::command]
pub async fn voicestudio_media(state: St<'_>, path: String) -> AppResult<Response> {
    Ok(Response::new(tools::media(&state, &path).await?))
}

/// Enregistre un fichier produit par VoiceStudio à l'endroit choisi.
#[tauri::command]
pub async fn voicestudio_export(state: St<'_>, path: String, dest: String) -> AppResult<()> {
    tools::export_media(&state, &path, Path::new(&dest)).await
}

/// Enregistrement d'origine d'une voix (audio brut).
#[tauri::command]
pub async fn voicestudio_voice_audio(state: St<'_>, id: String) -> AppResult<Response> {
    Ok(Response::new(tools::profile_audio(&state, &id).await?))
}

/// Transcrit un fichier audio ou vidéo (texte minuté).
#[tauri::command]
pub async fn voicestudio_transcribe_file(state: St<'_>, path: String, options: TranscribeOptions) -> AppResult<FileTranscript> {
    tools::transcribe_file(&state, Path::new(&path), &options).await
}

/// Changeur de voix : un enregistrement (ou une vidéo) redit avec une voix enregistrée.
#[tauri::command]
pub async fn voicestudio_convert(state: St<'_>, path: String, profile_id: String, keep_delivery: bool) -> AppResult<Output> {
    tools::convert(&state, Path::new(&path), &profile_id, keep_delivery).await
}

#[tauri::command]
pub async fn voicestudio_sfx_status(state: St<'_>) -> AppResult<SfxStatus> {
    tools::sfx_status(&state).await
}

/// Fabrique un effet sonore à partir d'une description.
#[tauri::command]
pub async fn voicestudio_sfx(state: St<'_>, prompt: String, duration: f64, seed: Option<i64>) -> AppResult<Output> {
    tools::sfx(&state, &prompt, duration, seed).await
}

/// Nettoie un enregistrement (garde la voix, retire musique et bruit de fond).
#[tauri::command]
pub async fn voicestudio_clean(state: St<'_>, path: String) -> AppResult<Output> {
    tools::clean(&state, Path::new(&path)).await
}

/// Importe un livre (.txt, .md, .epub, .pdf), découpé en chapitres.
#[tauri::command]
pub async fn voicestudio_book_import(state: St<'_>, path: String) -> AppResult<BookImport> {
    tools::book_import(&state, Path::new(&path)).await
}

/// Chapitres que VoiceStudio va lire (aperçu).
#[tauri::command]
pub async fn voicestudio_book_plan(state: St<'_>, text: String) -> AppResult<BookPlan> {
    tools::book_plan(&state, &text).await
}

/// Lance la fabrication d'un livre audio (suivie dans la liste des travaux).
#[tauri::command]
pub async fn voicestudio_book_start(state: St<'_>, request: BookRequest) -> AppResult<Job> {
    jobs::start_book(&state, request).await
}

/// Lance le doublage d'une vidéo (suivi dans la liste des travaux).
#[tauri::command]
pub async fn voicestudio_dub_start(state: St<'_>, request: DubRequest) -> AppResult<Job> {
    dub::start_dub(&state, request).await
}

/// Travaux longs de la session (livres audio, doublages), le plus récent d'abord.
#[tauri::command]
pub fn voicestudio_jobs() -> Vec<Job> {
    jobs::list()
}

#[tauri::command]
pub fn voicestudio_job_cancel(id: String) -> bool {
    jobs::cancel(&id)
}

#[tauri::command]
pub fn voicestudio_job_dismiss(id: String) {
    jobs::dismiss(&id)
}

/// Dossier des fichiers produits par l'onglet VoiceStudio (créé au besoin).
#[tauri::command]
pub fn voicestudio_folder(state: St<'_>) -> AppResult<String> {
    let dir = state.output_dir().join("VoiceStudio");
    std::fs::create_dir_all(&dir)?;
    Ok(dir.to_string_lossy().to_string())
}

/// Enregistre un texte (transcription, sous-titres) à l'endroit choisi.
#[tauri::command]
pub fn voicestudio_save_text(dest: String, text: String) -> AppResult<()> {
    let path = Path::new(&dest);
    if !matches!(crate::util::ext_of(path).as_str(), "txt" | "srt" | "vtt" | "md") {
        bail!("Choisis un fichier texte (.txt, .srt, .vtt ou .md).");
    }
    std::fs::write(path, text)?;
    Ok(())
}
