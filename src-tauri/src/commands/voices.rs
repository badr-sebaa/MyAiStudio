//! Comptes ElevenLabs (rotation automatique des crédits) et voix.

use super::St;
use crate::bail;
use crate::error::AppResult;
use crate::models::{self, ElevenAccount};
use crate::providers::elevenlabs::{self, VoiceInfo};
use crate::providers::ModelInfo;
use crate::util::new_id;

#[tauri::command]
pub fn list_eleven_accounts(state: St<'_>) -> AppResult<Vec<ElevenAccount>> {
    models::list_eleven(&state.db)
}

async fn refreshed(state: &St<'_>, id: &str) -> AppResult<ElevenAccount> {
    if let Some(acc) = models::get_eleven(&state.db, id)? {
        if let Err(e) = elevenlabs::refresh_account(state, &acc).await {
            log::warn!("Vérification du compte ElevenLabs {} : {e}", acc.label);
        }
    }
    state.emit("eleven-updated", ());
    models::get_eleven(&state.db, id)?.ok_or_else(|| "Compte introuvable".into())
}

#[tauri::command]
pub async fn add_eleven_account(state: St<'_>, label: String, email: String, api_key: String) -> AppResult<ElevenAccount> {
    let key = api_key.trim();
    if key.len() < 10 {
        bail!("Clé API ElevenLabs invalide.");
    }
    let id = new_id();
    let label = if label.trim().is_empty() { email.trim().to_string() } else { label.trim().to_string() };
    let label = if label.is_empty() { format!("Compte {}", models::list_eleven(&state.db)?.len() + 1) } else { label };
    models::insert_eleven(&state.db, &id, &label, email.trim())?;
    state.vault.set(&state.db, &elevenlabs::secret_name(&id), key)?;
    refreshed(&state, &id).await
}

#[tauri::command]
pub async fn update_eleven_account(
    state: St<'_>,
    id: String,
    label: String,
    email: String,
    enabled: bool,
    api_key: Option<String>,
) -> AppResult<ElevenAccount> {
    models::update_eleven_meta(&state.db, &id, label.trim(), email.trim(), enabled)?;
    if let Some(k) = api_key.as_deref().map(str::trim).filter(|k| !k.is_empty()) {
        state.vault.set(&state.db, &elevenlabs::secret_name(&id), k)?;
        models::set_eleven_status(&state.db, &id, "unknown", None)?;
        return refreshed(&state, &id).await;
    }
    state.emit("eleven-updated", ());
    models::get_eleven(&state.db, &id)?.ok_or_else(|| "Compte introuvable".into())
}

/// Revérifie un compte (ex. après la remise à zéro mensuelle des crédits ou un blocage levé).
#[tauri::command]
pub async fn recheck_eleven_account(state: St<'_>, id: String) -> AppResult<ElevenAccount> {
    models::set_eleven_status(&state.db, &id, "unknown", None)?;
    refreshed(&state, &id).await
}

#[tauri::command]
pub fn delete_eleven_account(state: St<'_>, id: String) -> AppResult<()> {
    models::delete_eleven(&state.db, &id)?;
    state.vault.delete(&state.db, &elevenlabs::secret_name(&id))?;
    state.emit("eleven-updated", ());
    Ok(())
}

#[tauri::command]
pub async fn refresh_eleven_accounts(state: St<'_>) -> AppResult<Vec<ElevenAccount>> {
    elevenlabs::refresh_all(&state).await
}

#[tauri::command]
pub fn reorder_eleven_accounts(state: St<'_>, ids: Vec<String>) -> AppResult<Vec<ElevenAccount>> {
    models::reorder_eleven(&state.db, &ids)?;
    models::list_eleven(&state.db)
}

#[tauri::command]
pub async fn list_voices(state: St<'_>) -> AppResult<Vec<VoiceInfo>> {
    elevenlabs::list_voices(&state).await
}

#[tauri::command]
pub async fn list_voice_models(state: St<'_>) -> AppResult<Vec<ModelInfo>> {
    elevenlabs::list_models(&state).await
}
