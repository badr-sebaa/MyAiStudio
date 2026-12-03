//! Génération du visuel brut d'une scène selon le fournisseur choisi.
//!
//! | fournisseur    | résultat | coût indicatif            |
//! |----------------|----------|---------------------------|
//! | gemini_image   | image    | €   (image IA animée)     |
//! | openai_image   | image    | €   (image IA animée)     |
//! | veo            | vidéo    | €€€ (vidéo IA, Google)    |
//! | fal            | vidéo/img| €€  (Kling, Wan, Seedance)|
//! | pexels         | vidéo    | gratuit (banque d'images) |
//! | local          | vidéo/img| gratuit (tes assets)      |

use super::{download_to, ext_from, fal, gemini, openai, pexels};
use crate::bail;
use crate::error::AppResult;
use crate::models::Scene;
use crate::settings::ProjectConfig;
use crate::state::Core;
use crate::util::{ext_of, is_image_ext, is_video_ext};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use tokio::sync::Mutex;
use tokio_util::sync::CancellationToken;

pub const PROVIDERS: &[(&str, &str)] = &[
    ("gemini_image", "Images IA animées — Gemini / Imagen"),
    ("openai_image", "Images IA animées — OpenAI"),
    ("veo", "Vidéo IA — Google Veo"),
    ("fal", "Vidéo/Image IA — fal.ai (Kling, Wan, Seedance...)"),
    ("pexels", "Banque vidéo gratuite — Pexels"),
    ("local", "Mes propres vidéos / images"),
];

pub struct VisualJob<'a> {
    pub scene: &'a Scene,
    pub duration: f64,
    pub cfg: &'a ProjectConfig,
    pub dir: &'a Path,
    pub cancel: &'a CancellationToken,
}

fn aspect(format: &str) -> &'static str {
    match format {
        "16:9" => "16:9",
        "1:1" => "1:1",
        _ => "9:16",
    }
}

/// Prompt final : prompt de la scène + direction artistique commune.
pub fn compose_prompt(scene: &Scene, cfg: &ProjectConfig) -> String {
    let base = if scene.visual_prompt.trim().is_empty() {
        scene.narration.trim()
    } else {
        scene.visual_prompt.trim()
    };
    let suffix = cfg.visuals.style_suffix.trim();
    if suffix.is_empty() {
        base.to_string()
    } else {
        format!("{}. {}", base.trim_end_matches('.'), suffix)
    }
}

/// Plus petite durée disponible ≥ besoin (sinon la plus longue).
pub fn snap_duration(needed: f64, allowed: &[u32]) -> u32 {
    let mut sorted: Vec<u32> = allowed.iter().copied().filter(|d| *d > 0).collect();
    sorted.sort_unstable();
    sorted
        .iter()
        .copied()
        .find(|d| *d as f64 + 0.05 >= needed)
        .or_else(|| sorted.last().copied())
        .unwrap_or(5)
}

fn search_query(scene: &Scene) -> String {
    if !scene.search_query.trim().is_empty() {
        return scene.search_query.trim().to_string();
    }
    scene.visual_prompt.split_whitespace().take(4).collect::<Vec<_>>().join(" ")
}

/// Produit le visuel brut et retourne (chemin, "video" | "image").
pub async fn generate(core: &Core, job: VisualJob<'_>, used: &Mutex<HashSet<String>>) -> AppResult<(PathBuf, &'static str)> {
    let v = &job.cfg.visuals;
    let idx = job.scene.idx;
    let stem = job.dir.join(format!("scene_{idx:03}_raw"));
    let prompt = compose_prompt(job.scene, job.cfg);
    let ar = aspect(&job.cfg.format);
    match v.provider.as_str() {
        "gemini_image" => {
            let model = if v.model.is_empty() { "gemini-2.5-flash-image" } else { &v.model };
            let full = if v.negative_prompt.trim().is_empty() {
                prompt.clone()
            } else {
                format!("{prompt}. Avoid: {}", v.negative_prompt)
            };
            let bytes = gemini::generate_image(core, model, &full, ar).await?;
            let path = stem.with_extension("png");
            tokio::fs::write(&path, bytes).await?;
            Ok((path, "image"))
        }
        "openai_image" => {
            let model = if v.model.is_empty() { "gpt-image-1" } else { &v.model };
            let bytes = openai::generate_image(core, model, &prompt, &job.cfg.format, &v.image_quality).await?;
            let path = stem.with_extension("png");
            tokio::fs::write(&path, bytes).await?;
            Ok((path, "image"))
        }
        "veo" => {
            let model = if v.model.is_empty() { "veo-3.1-fast-generate-preview" } else { &v.model };
            // Veo ne gère que 16:9 et 9:16 ; le carré est recadré ensuite.
            let veo_ar = if ar == "16:9" { "16:9" } else { "9:16" };
            let mut secs = snap_duration(job.duration, &[4, 6, 8]);
            if v.veo_resolution != "720p" {
                secs = 8; // 1080p / 4K : 8 s uniquement
            }
            let path = stem.with_extension("mp4");
            gemini::veo_generate(core, model, &prompt, &v.negative_prompt, veo_ar, secs, &v.veo_resolution, &path, job.cancel).await?;
            Ok((path, "video"))
        }
        "fal" => {
            let allowed: Vec<u32> = v.fal_durations.split(',').filter_map(|s| s.trim().parse().ok()).collect();
            let secs = snap_duration(job.duration, if allowed.is_empty() { &[5, 10] } else { &allowed });
            let input = fal::build_input(&v.fal_input_template, &prompt, ar, &secs.to_string(), &v.negative_prompt)?;
            let out = fal::run(core, &v.model, &input, job.cancel).await?;
            let Some(url) = fal::find_media_url(&out) else {
                bail!("fal.ai : aucun média dans la réponse ({})", crate::util::truncate(&out.to_string(), 300));
            };
            let tmp = stem.with_extension("download");
            let ct = download_to(&core.http, &url, &tmp, &[], "fal.ai (téléchargement)").await?;
            let ext = ext_from(&ct, &url);
            let path = stem.with_extension(&ext);
            tokio::fs::rename(&tmp, &path).await?;
            Ok((path, if is_image_ext(&ext) { "image" } else { "video" }))
        }
        "pexels" => {
            let q = search_query(job.scene);
            let used_now = used.lock().await.clone();
            if let Some((url, id)) = pexels::find_video(core, &q, &job.cfg.format, job.duration, &used_now).await? {
                used.lock().await.insert(id);
                let path = stem.with_extension("mp4");
                download_to(&core.http, &url, &path, &[], "Pexels (téléchargement)").await?;
                return Ok((path, "video"));
            }
            if let Some((url, id)) = pexels::find_photo(core, &q, &job.cfg.format, &used_now).await? {
                used.lock().await.insert(id);
                let path = stem.with_extension("jpg");
                download_to(&core.http, &url, &path, &[], "Pexels (téléchargement)").await?;
                return Ok((path, "image"));
            }
            bail!("Pexels : aucun résultat pour « {q} ». Modifie les mots-clés de la scène.")
        }
        "local" => {
            let folder = v.local_folder.trim();
            if folder.is_empty() {
                bail!("Choisis un dossier d'assets dans les réglages visuels (fournisseur « Mes propres vidéos / images »).");
            }
            let mut files: Vec<PathBuf> = std::fs::read_dir(folder)?
                .filter_map(|e| e.ok().map(|e| e.path()))
                .filter(|p| {
                    let e = ext_of(p);
                    is_video_ext(&e) || is_image_ext(&e)
                })
                .collect();
            files.sort();
            if files.is_empty() {
                bail!("Le dossier {folder} ne contient aucune vidéo ni image.");
            }
            // Répartition déterministe : on évite de reprendre le même fichier tant que possible.
            let mut guard = used.lock().await;
            let start = idx as usize % files.len();
            let pick = (0..files.len())
                .map(|k| &files[(start + k) % files.len()])
                .find(|p| !guard.contains(&p.to_string_lossy().to_string()))
                .unwrap_or(&files[start])
                .clone();
            guard.insert(pick.to_string_lossy().to_string());
            let kind = if is_image_ext(&ext_of(&pick)) { "image" } else { "video" };
            Ok((pick, kind))
        }
        other => bail!("Fournisseur visuel inconnu : {other}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snapping() {
        assert_eq!(snap_duration(3.2, &[4, 6, 8]), 4);
        assert_eq!(snap_duration(6.0, &[4, 6, 8]), 6);
        assert_eq!(snap_duration(7.1, &[4, 6, 8]), 8);
        assert_eq!(snap_duration(12.0, &[4, 6, 8]), 8);
        assert_eq!(snap_duration(5.5, &[10, 5]), 10);
    }
}
