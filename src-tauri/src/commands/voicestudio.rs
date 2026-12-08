//! VoiceStudio : état de l'application, voix (clonage, création, voix prêtes à l'emploi),
//! essais d'écoute. Les extraits sont renvoyés tels quels (octets) : l'interface les lit depuis la mémoire,
//! car sous Linux le lecteur audio de WebKitGTK ne sait pas ouvrir les fichiers locaux (`asset://`).

use super::St;
use crate::error::AppResult;
use crate::providers::voicestudio::{self, ArchetypePage, ArchetypeQuery, Catalog, DesignChoice, Status, Voice};
use crate::settings::VoiceSettings;
use std::path::Path;
use tauri::ipc::Response;

#[tauri::command]
pub async fn voicestudio_status(state: St<'_>) -> AppResult<Status> {
    Ok(voicestudio::status(&state).await)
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
