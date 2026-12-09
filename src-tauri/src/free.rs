//! Mode gratuit : MyIAStudio n'utilise que des services gratuits ou inclus dans un forfait,
//! jamais un service facturé à l'usage (crédits d'API).
//!
//! | service                                     | en mode gratuit                                          |
//! |---------------------------------------------|----------------------------------------------------------|
//! | Gemini (script, analyse, transcription)     | oui : rien n'est facturé avec une clé sans facturation   |
//! | Pexels, mes médias, VoiceStudio, FFmpeg     | oui : gratuits                                           |
//! | ElevenLabs (voix)                           | oui, sans jamais dépasser les crédits du forfait         |
//! | Claude, GPT (clé API)                       | non : crédits d'API, facturés à part des abonnements     |
//! | voix, Whisper et images OpenAI              | non : facturés à l'usage                                 |
//! | images Gemini / Imagen, Veo, fal.ai         | non : facturés à l'usage                                 |
//! | ElevenLabs Scribe                           | non : consommation impossible à vérifier à l'avance      |
//!
//! Les réglages sont ramenés sur des choix gratuits (`make_free`), le pipeline remplace ce qui
//! resterait payant (anciens projets, styles), et chaque appel payant commence par `guard`.

use crate::bail;
use crate::error::AppResult;
use crate::settings::{default_model_for, AppSettings, ModelRef, VisualSettings, VoiceSettings};
use crate::state::Core;

pub fn text_ok(provider: &str) -> bool {
    provider == "gemini"
}

pub fn visual_ok(provider: &str) -> bool {
    matches!(provider, "pexels" | "local")
}

pub fn voice_ok(provider: &str) -> bool {
    matches!(provider, "elevenlabs" | "voicestudio")
}

/// Sous-titres : minutage de la voix ou transcription locale de VoiceStudio.
pub fn subtitles_ok(source: &str) -> bool {
    matches!(source, "alignment" | "voicestudio")
}

/// Transcription des références (analyse d'un style, médias joints au chat).
pub fn transcription_ok(provider: &str) -> bool {
    matches!(provider, "gemini" | "voicestudio" | "none")
}

pub fn active(core: &Core) -> bool {
    core.settings().free_only
}

/// Dernier rempart, au début de chaque appel facturé à l'usage.
pub fn guard(core: &Core, service: &str) -> AppResult<()> {
    if active(core) {
        bail!(
            "Mode gratuit : {service} est un service payant à l'usage, MyIAStudio ne l'appelle pas. \
             Choisis une option gratuite, ou coupe le mode gratuit dans « Paramètres »."
        );
    }
    Ok(())
}

fn gemini() -> ModelRef {
    ModelRef::new("gemini", default_model_for("gemini"))
}

/// Remplace chaque choix payant des réglages par son équivalent gratuit.
/// Retourne ce qui a changé, en phrases courtes.
pub fn make_free(s: &mut AppSettings, has_eleven: bool) -> Vec<String> {
    let mut changes = Vec::new();
    if !text_ok(&s.script.provider) {
        changes.push(format!("Script : Gemini remplace {}", crate::providers::llm::provider_label(&s.script.provider)));
        s.script = gemini();
    }
    for m in [&mut s.metadata, &mut s.analysis] {
        if !text_ok(&m.provider) {
            *m = gemini();
        }
    }
    if !transcription_ok(&s.transcription) {
        s.transcription = "gemini".into();
    }
    if !visual_ok(&s.visuals.provider) {
        changes.push("Vidéo : vidéos Pexels (gratuites) à la place de l'IA payante".into());
        s.visuals = VisualSettings { provider: "pexels".into(), model: String::new(), ..s.visuals.clone() };
    }
    if !voice_ok(&s.voice.provider) {
        s.voice = if has_eleven {
            changes.push("Voix : ElevenLabs (crédits de ton forfait) remplace la voix OpenAI".into());
            VoiceSettings::default()
        } else {
            changes.push("Voix : VoiceStudio (gratuit) remplace la voix OpenAI".into());
            VoiceSettings {
                provider: "voicestudio".into(),
                voice_id: "default".into(),
                voice_name: "Voix par défaut".into(),
                model_id: String::new(),
                speed: 1.0,
                ..VoiceSettings::default()
            }
        };
    }
    if !subtitles_ok(&s.subtitles.source) {
        if s.subtitles.enabled {
            changes.push("Sous-titres : synchronisés sur la voix (gratuit)".into());
        }
        s.subtitles.source = "alignment".into();
    }
    changes
}

/// Visuels d'un projet : un fournisseur payant cède la place à Pexels (clé gratuite)
/// ou au dossier de médias. `None` : rien à changer.
pub fn visuals_for(core: &Core, v: &VisualSettings, label: &str) -> AppResult<Option<VisualSettings>> {
    if visual_ok(&v.provider) || !active(core) {
        return Ok(None);
    }
    let provider = if core.secret("pexels").is_some() {
        "pexels"
    } else if !v.local_folder.trim().is_empty() {
        "local"
    } else {
        bail!(
            "Mode gratuit : « {label} » est payant à l'usage. Ajoute une clé Pexels (gratuite) ou choisis \
             « Mes propres vidéos et images » dans « Paramètres » → Vidéo."
        );
    };
    Ok(Some(VisualSettings { provider: provider.into(), model: String::new(), ..v.clone() }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paid_choices_become_free() {
        let mut s = AppSettings {
            script: ModelRef::new("anthropic", "claude-sonnet-5-5"),
            metadata: ModelRef::new("openai", "gpt-5"),
            transcription: "openai".into(),
            ..AppSettings::default()
        };
        s.visuals.provider = "veo".into();
        s.visuals.model = "veo-3.0-fast-generate-001".into();
        s.voice.provider = "openai".into();
        s.subtitles.source = "whisper".into();
        let changes = make_free(&mut s, false);
        assert_eq!(changes.len(), 4);
        assert_eq!(s.script, ModelRef::new("gemini", "gemini-flash-latest"));
        assert_eq!(s.metadata.provider, "gemini");
        assert_eq!(s.analysis.provider, "gemini");
        assert_eq!(s.transcription, "gemini");
        assert_eq!((s.visuals.provider.as_str(), s.visuals.model.as_str()), ("pexels", ""));
        assert_eq!(s.voice.provider, "voicestudio");
        assert_eq!(s.subtitles.source, "alignment");
    }

    #[test]
    fn free_choices_are_kept() {
        let mut s = AppSettings::default();
        s.visuals.provider = "local".into();
        s.visuals.local_folder = "/videos".into();
        s.voice.provider = "voicestudio".into();
        s.subtitles.source = "voicestudio".into();
        let before = s.clone();
        assert!(make_free(&mut s, true).is_empty());
        assert_eq!(s, before);
    }

    #[test]
    fn openai_voice_goes_to_elevenlabs_when_an_account_exists() {
        let mut s = AppSettings::default();
        s.voice.provider = "openai".into();
        make_free(&mut s, true);
        assert_eq!(s.voice, VoiceSettings::default());
    }
}
