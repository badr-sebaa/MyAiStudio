//! Styles : vidéos / images / liens de référence + analyse par l'IA → guide de style réutilisable.

use super::St;
use crate::bail;
use crate::error::AppResult;
use crate::models::{self, Style};
use crate::pipeline::analysis;
use crate::util::{ext_of, is_audio_ext, is_image_ext, is_video_ext, new_id, now};
use serde::Serialize;
use std::path::Path;

#[tauri::command]
pub fn list_styles(state: St<'_>) -> AppResult<Vec<Style>> {
    models::list_styles(&state.db)
}

#[tauri::command]
pub fn save_style(state: St<'_>, style: Style) -> AppResult<Style> {
    if style.name.trim().is_empty() {
        bail!("Donne un nom au style.");
    }
    let mut s = style;
    if s.id.trim().is_empty() {
        s.id = new_id();
        s.created_at = now();
    }
    for r in s.references.iter_mut() {
        if r.id.trim().is_empty() {
            r.id = new_id();
        }
    }
    s.name = s.name.trim().to_string();
    models::upsert_style(&state.db, &s)?;
    Ok(models::get_style(&state.db, &s.id)?.unwrap_or(s))
}

#[tauri::command]
pub fn delete_style(state: St<'_>, id: String) -> AppResult<()> {
    models::delete_style(&state.db, &id)
}

#[tauri::command]
pub async fn analyze_style(state: St<'_>, id: String) -> AppResult<String> {
    let style = models::get_style(&state.db, &id)?.ok_or("Style introuvable")?;
    analysis::analyze(&state, &style).await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileKind {
    pub path: String,
    pub kind: String,
}

/// Détermine le type de référence d'après l'extension des fichiers choisis.
#[tauri::command]
pub fn classify_files(paths: Vec<String>) -> Vec<FileKind> {
    paths
        .into_iter()
        .filter_map(|p| {
            let ext = ext_of(Path::new(&p));
            let kind = if is_video_ext(&ext) {
                "video"
            } else if is_image_ext(&ext) {
                "image"
            } else if is_audio_ext(&ext) {
                "audio"
            } else if matches!(ext.as_str(), "txt" | "md") {
                "text"
            } else {
                return None;
            };
            let value = if kind == "text" { std::fs::read_to_string(&p).ok()? } else { p };
            Some(FileKind { path: value, kind: kind.into() })
        })
        .collect()
}
