//! Point d'entrée unique pour les modèles de texte (Claude, GPT, Gemini).

use super::{anthropic, gemini, openai, LlmRequest, ModelInfo};
use crate::bail;
use crate::error::AppResult;
use crate::settings::{default_model_for, ModelRef};
use crate::state::Core;

pub const TEXT_PROVIDERS: &[&str] = &["anthropic", "openai", "gemini"];

pub fn provider_label(p: &str) -> &'static str {
    match p {
        "anthropic" => "Claude (Anthropic)",
        "openai" => "GPT (OpenAI)",
        "gemini" => "Gemini (Google)",
        _ => "inconnu",
    }
}

/// Si la clé du fournisseur choisi manque, bascule sur un fournisseur configuré.
pub fn resolve(core: &Core, wanted: &ModelRef) -> AppResult<(ModelRef, Option<String>)> {
    if core.secret(&wanted.provider).is_some() && !wanted.model.trim().is_empty() {
        return Ok((wanted.clone(), None));
    }
    for p in TEXT_PROVIDERS {
        if core.secret(p).is_some() {
            let m = ModelRef::new(p, default_model_for(p));
            let note = format!(
                "Pas de clé pour {} : utilisation de {} ({}) à la place.",
                provider_label(&wanted.provider),
                provider_label(p),
                m.model
            );
            return Ok((m, Some(note)));
        }
    }
    bail!("Aucune clé d'IA configurée. Ajoute une clé Claude, OpenAI ou Gemini dans « Paramètres » → Script et idée de vidéo.")
}

pub async fn generate(core: &Core, m: &ModelRef, req: &LlmRequest) -> AppResult<String> {
    match m.provider.as_str() {
        "anthropic" => anthropic::generate(core, &m.model, req).await,
        "openai" => openai::generate(core, &m.model, req).await,
        "gemini" => gemini::generate(core, &m.model, req).await,
        other => bail!("Fournisseur de texte inconnu : {other}"),
    }
}

/// Liste dynamique des modèles d'un fournisseur (texte, image ou vidéo).
pub async fn list_models(core: &Core, provider: &str, purpose: &str) -> AppResult<Vec<ModelInfo>> {
    match provider {
        "anthropic" => anthropic::list_models(core).await,
        "openai" => openai::list_models(core, purpose).await,
        "gemini" => gemini::list_models(core, purpose).await,
        other => bail!("Fournisseur inconnu : {other}"),
    }
}
