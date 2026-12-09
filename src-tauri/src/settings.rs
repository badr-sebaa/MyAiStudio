//! Réglages globaux (modèles par étape, voix, sous-titres, publication...).
//! Tout est sérialisé en camelCase pour l'interface React.

use crate::db::Db;
use crate::error::AppResult;
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct ModelRef {
    /// anthropic | openai | gemini
    pub provider: String,
    pub model: String,
}

impl Default for ModelRef {
    fn default() -> Self {
        ModelRef { provider: "gemini".into(), model: "gemini-flash-latest".into() }
    }
}

impl ModelRef {
    pub fn new(provider: &str, model: &str) -> Self {
        ModelRef { provider: provider.into(), model: model.into() }
    }
}

/// Modèle proposé par défaut quand on choisit un fournisseur.
pub fn default_model_for(provider: &str) -> &'static str {
    match provider {
        "anthropic" => "claude-sonnet-5-5",
        "openai" => "gpt-5",
        "gemini" => "gemini-flash-latest",
        _ => "",
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct VisualSettings {
    /// gemini_image | openai_image | veo | fal | pexels | local
    pub provider: String,
    pub model: String,
    /// Ajouté à la fin de chaque prompt visuel (direction artistique commune).
    pub style_suffix: String,
    pub negative_prompt: String,
    /// Veo : 720p | 1080p
    pub veo_resolution: String,
    /// fal.ai : gabarit JSON d'entrée avec {{prompt}}, {{aspect_ratio}}, {{duration}}, {{negative_prompt}}
    pub fal_input_template: String,
    /// fal.ai : durées acceptées par le modèle (ex. "5,10")
    pub fal_durations: String,
    /// OpenAI images : low | medium | high
    pub image_quality: String,
    /// Dossier d'assets personnels (fournisseur « local »)
    pub local_folder: String,
    /// Effet de mouvement (zoom/panoramique) sur les images fixes
    pub motion: bool,
}

impl Default for VisualSettings {
    fn default() -> Self {
        VisualSettings {
            provider: "pexels".into(),
            model: String::new(),
            style_suffix: "cinematic lighting, highly detailed, vertical composition".into(),
            negative_prompt: "text, watermark, logo, subtitles, blurry, distorted".into(),
            veo_resolution: "720p".into(),
            fal_input_template:
                r#"{"prompt": "{{prompt}}", "aspect_ratio": "{{aspect_ratio}}", "duration": "{{duration}}"}"#.into(),
            fal_durations: "5,10".into(),
            image_quality: "medium".into(),
            local_folder: String::new(),
            motion: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct VoiceSettings {
    /// elevenlabs | openai | voicestudio
    pub provider: String,
    /// VoiceStudio : identifiant d'une voix enregistrée, « default » ou voix intégrée au moteur.
    pub voice_id: String,
    pub voice_name: String,
    /// VoiceStudio : moteur (vide = moteur actif dans VoiceStudio).
    pub model_id: String,
    pub stability: f32,
    pub similarity_boost: f32,
    pub style: f32,
    pub speed: f32,
    pub speaker_boost: bool,
}

impl Default for VoiceSettings {
    fn default() -> Self {
        VoiceSettings {
            provider: "elevenlabs".into(),
            // « George » : voix par défaut d'ElevenLabs, disponible sur tous les comptes.
            voice_id: "JBFqnCBsd6RMkjVDRZzb".into(),
            voice_name: "George".into(),
            model_id: "eleven_multilingual_v2".into(),
            stability: 0.45,
            similarity_boost: 0.8,
            style: 0.15,
            speed: 1.05,
            speaker_boost: true,
        }
    }
}

/// VoiceStudio : application de voix gratuite installée sur l'ordinateur (réglages globaux).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct VoiceStudioSettings {
    /// Adresse de VoiceStudio (sur cet ordinateur par défaut).
    pub url: String,
    /// Si VoiceStudio n'est pas lancé : voix de secours ElevenLabs (si un compte est configuré).
    pub fallback: bool,
    pub fallback_voice_id: String,
    pub fallback_voice_name: String,
    /// Démarre l'application VoiceStudio en arrière-plan quand MyIAStudio en a besoin.
    pub auto_start: bool,
}

impl Default for VoiceStudioSettings {
    fn default() -> Self {
        VoiceStudioSettings {
            url: crate::providers::voicestudio::DEFAULT_URL.into(),
            fallback: true,
            fallback_voice_id: "JBFqnCBsd6RMkjVDRZzb".into(),
            fallback_voice_name: "George".into(),
            auto_start: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct SubtitleSettings {
    pub enabled: bool,
    /// alignment (horodatage de la voix, gratuit) | whisper (OpenAI) | scribe (ElevenLabs STT)
    /// | voicestudio (transcription locale gratuite)
    pub source: String,
    pub font: String,
    /// Taille en pixels pour une vidéo de 1080 px de large
    pub font_size: u32,
    pub primary_color: String,
    pub highlight_color: String,
    pub outline_color: String,
    pub outline: f32,
    pub shadow: f32,
    /// bottom | middle | top
    pub position: String,
    /// Marge verticale en % de la hauteur
    pub margin_percent: f32,
    pub max_words: u32,
    pub max_chars: u32,
    pub uppercase: bool,
    /// Mot prononcé surligné (style TikTok)
    pub karaoke: bool,
    /// Affiche le « texte à l'écran » proposé par le script en haut de la vidéo
    pub show_on_screen_text: bool,
}

impl Default for SubtitleSettings {
    fn default() -> Self {
        SubtitleSettings {
            enabled: true,
            source: "alignment".into(),
            font: "Poppins ExtraBold".into(),
            font_size: 78,
            primary_color: "#FFFFFF".into(),
            highlight_color: "#FFE135".into(),
            outline_color: "#000000".into(),
            outline: 5.0,
            shadow: 1.0,
            position: "bottom".into(),
            margin_percent: 24.0,
            max_words: 3,
            max_chars: 24,
            uppercase: true,
            karaoke: true,
            show_on_screen_text: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct PublishingSettings {
    /// Hashtags ajoutés par défaut (séparés par des espaces)
    pub default_hashtags: String,
    pub youtube_category_id: String,
    pub youtube_privacy: String,
    pub youtube_shorts_tag: bool,
    /// Déclare le contenu comme généré par IA (YouTube / TikTok)
    pub ai_disclosure: bool,
    pub made_for_kids: bool,
    /// direct | inbox
    pub tiktok_mode: String,
    pub instagram_share_to_feed: bool,
    pub graph_api_version: String,
}

impl Default for PublishingSettings {
    fn default() -> Self {
        PublishingSettings {
            default_hashtags: String::new(),
            youtube_category_id: "22".into(),
            youtube_privacy: "public".into(),
            youtube_shorts_tag: true,
            ai_disclosure: true,
            made_for_kids: false,
            tiktok_mode: "direct".into(),
            instagram_share_to_feed: true,
            graph_api_version: "v24.0".into(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct OAuthApps {
    pub google_client_id: String,
    pub tiktok_client_key: String,
    pub meta_app_id: String,
    /// Facebook Login for Business : identifiant de configuration (optionnel, remplace `scope`).
    pub meta_config_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct AppSettings {
    pub output_dir: String,
    pub ffmpeg_path: String,
    pub language: String,
    /// 9:16 | 16:9 | 1:1
    pub format: String,
    pub duration_sec: u32,
    pub fps: u32,
    pub analysis: ModelRef,
    pub script: ModelRef,
    pub metadata: ModelRef,
    /// Transcription des références : openai | elevenlabs | gemini | none
    pub transcription: String,
    pub visuals: VisualSettings,
    pub voice: VoiceSettings,
    pub voicestudio: VoiceStudioSettings,
    pub subtitles: SubtitleSettings,
    pub music_path: String,
    pub music_volume: f32,
    pub scene_concurrency: u32,
    pub max_parallel_projects: u32,
    /// Met le projet en pause après le script pour relecture
    pub review_script: bool,
    pub publishing: PublishingSettings,
    pub oauth: OAuthApps,
    pub minimize_to_tray: bool,
    /// Mode gratuit : uniquement des services gratuits ou inclus dans un forfait (voir `free.rs`).
    pub free_only: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        AppSettings {
            output_dir: String::new(),
            ffmpeg_path: String::new(),
            language: "français".into(),
            format: "9:16".into(),
            duration_sec: 45,
            fps: 30,
            analysis: ModelRef::new("gemini", "gemini-flash-latest"),
            script: ModelRef::new("gemini", "gemini-flash-latest"),
            metadata: ModelRef::new("gemini", "gemini-flash-latest"),
            transcription: "gemini".into(),
            visuals: VisualSettings::default(),
            voice: VoiceSettings::default(),
            voicestudio: VoiceStudioSettings::default(),
            subtitles: SubtitleSettings::default(),
            music_path: String::new(),
            music_volume: 0.12,
            scene_concurrency: 2,
            max_parallel_projects: 1,
            review_script: true,
            publishing: PublishingSettings::default(),
            oauth: OAuthApps::default(),
            minimize_to_tray: true,
            free_only: true,
        }
    }
}

/// Surcharges appliquées par un style ou par l'assistant « Nouvelle vidéo ».
#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Overrides {
    pub language: Option<String>,
    pub format: Option<String>,
    pub duration_sec: Option<u32>,
    pub script: Option<ModelRef>,
    pub visuals: Option<VisualSettings>,
    pub voice: Option<VoiceSettings>,
    pub subtitles: Option<SubtitleSettings>,
    pub music_path: Option<String>,
    pub music_volume: Option<f32>,
}

/// Configuration figée d'un projet (copie des réglages au moment de la création).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ProjectConfig {
    pub language: String,
    pub format: String,
    pub duration_sec: u32,
    pub fps: u32,
    pub script: ModelRef,
    pub metadata: ModelRef,
    pub visuals: VisualSettings,
    pub voice: VoiceSettings,
    pub subtitles: SubtitleSettings,
    pub music_path: String,
    pub music_volume: f32,
    pub review_script: bool,
    pub instructions: String,
    pub variation: u32,
    pub variation_count: u32,
}

impl Default for ProjectConfig {
    fn default() -> Self {
        ProjectConfig::resolve(&AppSettings::default(), None, None, String::new(), true)
    }
}

impl ProjectConfig {
    pub fn resolve(
        s: &AppSettings,
        style: Option<&Overrides>,
        wizard: Option<&Overrides>,
        instructions: String,
        review_script: bool,
    ) -> Self {
        let mut c = ProjectConfig {
            language: s.language.clone(),
            format: s.format.clone(),
            duration_sec: s.duration_sec,
            fps: s.fps.clamp(24, 60),
            script: s.script.clone(),
            metadata: s.metadata.clone(),
            visuals: s.visuals.clone(),
            voice: s.voice.clone(),
            subtitles: s.subtitles.clone(),
            music_path: s.music_path.clone(),
            music_volume: s.music_volume,
            review_script,
            instructions,
            variation: 1,
            variation_count: 1,
        };
        for o in [style, wizard].into_iter().flatten() {
            if let Some(v) = &o.language {
                if !v.is_empty() {
                    c.language = v.clone();
                }
            }
            if let Some(v) = &o.format {
                if !v.is_empty() {
                    c.format = v.clone();
                }
            }
            if let Some(v) = o.duration_sec {
                c.duration_sec = v.clamp(10, 600);
            }
            if let Some(v) = &o.script {
                if !v.model.is_empty() {
                    c.script = v.clone();
                }
            }
            if let Some(v) = &o.visuals {
                c.visuals = v.clone();
            }
            if let Some(v) = &o.voice {
                c.voice = v.clone();
            }
            if let Some(v) = &o.subtitles {
                c.subtitles = v.clone();
            }
            if let Some(v) = &o.music_path {
                c.music_path = v.clone();
            }
            if let Some(v) = o.music_volume {
                c.music_volume = v.clamp(0.0, 1.0);
            }
        }
        c
    }

    /// Dimensions de sortie selon le format.
    pub fn dimensions(&self) -> (u32, u32) {
        match self.format.as_str() {
            "16:9" => (1920, 1080),
            "1:1" => (1080, 1080),
            _ => (1080, 1920),
        }
    }
}

const KEY: &str = "app";

pub fn load(db: &Db) -> AppResult<AppSettings> {
    let raw: Option<String> = db.with(|c| {
        c.query_row("SELECT value FROM settings WHERE key = ?1", params![KEY], |r| r.get(0))
            .optional()
    })?;
    Ok(match raw {
        Some(json) => serde_json::from_str(&json).unwrap_or_default(),
        None => AppSettings::default(),
    })
}

pub fn save(db: &Db, s: &AppSettings) -> AppResult<()> {
    let json = serde_json::to_string(s)?;
    db.with(|c| {
        c.execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![KEY, json],
        )
    })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overrides_apply_in_order() {
        let s = AppSettings::default();
        let style = Overrides { format: Some("16:9".into()), duration_sec: Some(60), ..Default::default() };
        let wizard = Overrides { duration_sec: Some(30), ..Default::default() };
        let c = ProjectConfig::resolve(&s, Some(&style), Some(&wizard), "x".into(), false);
        assert_eq!(c.format, "16:9");
        assert_eq!(c.duration_sec, 30);
        assert_eq!(c.dimensions(), (1920, 1080));
    }

    #[test]
    fn settings_roundtrip_with_missing_fields() {
        let partial = r#"{"language":"english","voice":{"voiceId":"abc"}}"#;
        let s: AppSettings = serde_json::from_str(partial).unwrap();
        assert_eq!(s.language, "english");
        assert_eq!(s.voice.voice_id, "abc");
        assert_eq!(s.voice.model_id, "eleven_multilingual_v2");
        assert_eq!(s.voice.provider, "elevenlabs");
        assert_eq!(s.fps, 30);
        // Réglages d'avant VoiceStudio : valeurs par défaut.
        assert_eq!(s.voicestudio.url, "http://127.0.0.1:3900");
        assert!(s.voicestudio.fallback);
        // Réglages d'avant le mode gratuit : il est activé.
        assert!(s.free_only);
    }
}
