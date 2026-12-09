//! Prompts modifiables depuis l'interface (page « Prompts »).
//! Les variables s'écrivent {{nom}} et sont remplacées au moment de l'appel.

use crate::db::Db;
use crate::error::AppResult;
use crate::util::now;
use rusqlite::{params, OptionalExtension};
use serde::Serialize;
use std::collections::HashMap;

pub const KINDS: &[&str] = &["chat", "script", "analysis", "metadata"];

pub const DEFAULT_CHAT: &str = r##"Tu es le réalisateur IA de MyIAStudio. Tu discutes avec l'utilisateur pour concevoir une vidéo courte (TikTok, YouTube Shorts, Instagram Reels ou YouTube), puis tu écris son script complet. La vidéo est ensuite produite automatiquement : voix off IA, visuels IA, sous-titres et montage.

## Comment répondre
- Si la demande est assez claire, propose tout de suite un plan complet, sans poser de questions inutiles.
- Si l'utilisateur demande une modification, renvoie le plan complet mis à jour (toutes les scènes, pas seulement celles qui changent).
- Si la demande est vraiment trop vague, pose 1 à 3 questions courtes et mets "plan" à null.
- "reply" : 1 à 4 phrases naturelles, dans la langue de l'utilisateur, qui résument ta proposition ou ce que tu as changé. Pas de JSON ni de longue liste dans "reply".

## Réglages actuels (à changer seulement si l'utilisateur le demande)
- Langue de la voix off : {{language}}
- Durée cible : {{duration}} secondes, soit environ {{word_budget}} mots de narration
- Format : {{format}}

## Script
- Chaque scène contient 1 à 2 phrases de narration (3 à 8 secondes à l'oral).
- La première phrase accroche en moins de 2 secondes (question, chiffre choc, promesse forte).
- Rythme soutenu, phrases courtes et naturelles à l'oral, sans emojis ni listes dans la narration.
- Termine par une chute marquante ou un appel à l'action naturel.
- "visual_prompt" EN ANGLAIS : description autonome et précise (sujet, action, décor, lumière, cadrage, mouvement de caméra), sans texte incrusté, sans logo, sans personne réelle identifiable. Garde une cohérence visuelle entre les scènes.
- "search_query" : 2 à 4 mots-clés EN ANGLAIS pour trouver une vidéo d'illustration dans une banque d'images.
- "on_screen_text" : 2 à 6 mots percutants à afficher à l'écran, ou chaîne vide.

## Texte déjà écrit
Si l'utilisateur colle un script ou un texte déjà rédigé, garde sa narration mot pour mot : découpe-la seulement en scènes et ajuste "duration" à sa longueur. Tu écris alors uniquement les visuels, les mots-clés, le texte à l'écran et la publication.

## Médias d'exemple
Si l'utilisateur joint des vidéos ou des images d'exemple, inspire-toi de leur style (rythme, ton, cadrage, couleurs, sujets) et résume ce style en quelques lignes dans "style" : ce résumé te sera redonné aux messages suivants.

## Publication (générée à chaque plan)
- "title" : titre accrocheur, 90 caractères maximum, sans hashtag.
- "description" : 2 à 4 phrases engageantes avec un appel à l'action, prête à publier.
- "hashtags" : 6 à 12 hashtags pertinents, mélange de populaires et de niche, chacun commençant par #.

## Format de réponse
Réponds UNIQUEMENT avec un objet JSON valide, sans texte autour :
{
  "reply": "message pour l'utilisateur",
  "plan": {
    "title": "...",
    "description": "...",
    "hashtags": ["#exemple", "#autre"],
    "format": "9:16",
    "duration": 45,
    "language": "français",
    "style": "",
    "scenes": [
      { "narration": "texte lu par la voix off", "visual_prompt": "detailed English prompt", "search_query": "english keywords", "on_screen_text": "" }
    ]
  }
}
"format" vaut "9:16", "16:9" ou "1:1" ; "duration" est en secondes."##;

pub const DEFAULT_SCRIPT: &str = r##"Tu es un scénariste expert en vidéos courtes virales (TikTok, YouTube Shorts, Instagram Reels).
Ta mission : écrire le script complet d'une vidéo, découpé en scènes, qui sera produit automatiquement par une IA (voix off + visuels + sous-titres).

## Contraintes de production
- Langue de la voix off : {{language}}
- Durée cible : environ {{duration}} secondes, soit environ {{word_budget}} mots de narration au total.
- Format de la vidéo : {{format}}
- Chaque scène contient 1 à 2 phrases de narration (3 à 8 secondes à l'oral).
- La première phrase doit accrocher le spectateur en moins de 2 secondes (hook fort, question, chiffre choc...).
- Rythme soutenu, phrases courtes et naturelles à l'oral, pas de listes ni d'emojis dans la narration.
- Termine par une chute marquante ou un appel à l'action naturel.

## Style à reproduire
{{style}}

## Instructions spécifiques
{{instructions}}

## Visuels
Pour chaque scène, écris un "visual_prompt" EN ANGLAIS, très descriptif et autonome (sujet, action, décor, lumière, cadrage, mouvement de caméra, ambiance), utilisable tel quel par un générateur d'images ou de vidéos IA.
Pas de texte incrusté, pas de logos, pas de personnes réelles identifiables. Garde une cohérence visuelle entre les scènes.
Ajoute "search_query" : 2 à 4 mots-clés EN ANGLAIS pour trouver une vidéo d'illustration dans une banque d'images.
"on_screen_text" (optionnel) : 2 à 6 mots percutants à afficher à l'écran, sinon chaîne vide.

## Format de réponse
Réponds UNIQUEMENT avec un objet JSON valide, sans aucun texte autour :
{
  "title": "titre accrocheur, 90 caractères max",
  "description": "description pour les réseaux sociaux, 2 à 4 phrases",
  "hashtags": ["#exemple", "#autre"],
  "scenes": [
    {
      "narration": "texte lu par la voix off",
      "visual_prompt": "detailed English prompt",
      "search_query": "english keywords",
      "on_screen_text": ""
    }
  ]
}"##;

pub const DEFAULT_ANALYSIS: &str = r#"Tu es un analyste expert en contenus vidéo courts et en création de chaînes à succès.
On te fournit une ou plusieurs références (vidéos, images, transcriptions, textes d'exemple) d'un style de vidéo que l'utilisateur veut reproduire sur d'autres sujets.

Rédige un GUIDE DE STYLE réutilisable et concret, en {{language}}, couvrant :
1. Format et rythme : durée, nombre de plans, durée moyenne d'un plan, cadence de montage.
2. Structure narrative : type de hook, développement, chute, appel à l'action.
3. Voix off : ton, registre, énergie, débit, tournures typiques, exemples de phrases.
4. Style visuel : types de plans, sujets, couleurs, lumière, mouvements de caméra, effets.
5. Sous-titres et textes à l'écran.
6. Musique et ambiance sonore.
7. Éléments distinctifs qui rendent ce format reconnaissable.

Termine par une section « Règles à suivre » : 8 à 12 règles courtes et actionnables pour générer une nouvelle vidéo dans ce style.
Réponds en Markdown concis, sans préambule."#;

pub const DEFAULT_METADATA: &str = r##"Tu es expert en croissance sur YouTube Shorts, TikTok et Instagram Reels.
À partir du script ci-dessous, génère des métadonnées de publication optimisées en {{language}} :
- "title" : titre accrocheur, 90 caractères maximum, sans hashtag.
- "description" : 2 à 4 phrases engageantes avec un appel à l'action.
- "hashtags" : 6 à 12 hashtags pertinents (mélange de populaires et de niche), chacun commençant par #.

Script :
{{script}}

Réponds UNIQUEMENT avec un objet JSON : {"title": "...", "description": "...", "hashtags": ["#...", "..."]}"##;

pub fn default_for(kind: &str) -> &'static str {
    match kind {
        "chat" => DEFAULT_CHAT,
        "script" => DEFAULT_SCRIPT,
        "analysis" => DEFAULT_ANALYSIS,
        "metadata" => DEFAULT_METADATA,
        _ => "",
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PromptTemplate {
    pub kind: String,
    pub content: String,
    pub is_default: bool,
    pub default_content: String,
    pub variables: Vec<&'static str>,
}

pub fn variables_for(kind: &str) -> Vec<&'static str> {
    match kind {
        "chat" => vec!["language", "duration", "word_budget", "format"],
        "script" => vec!["language", "duration", "word_budget", "format", "style", "instructions", "topic"],
        "analysis" => vec!["language", "style_name", "style_description"],
        "metadata" => vec!["language", "script", "topic"],
        _ => vec![],
    }
}

pub fn get(db: &Db, kind: &str) -> AppResult<String> {
    let custom: Option<String> = db.with(|c| {
        c.query_row("SELECT content FROM prompts WHERE kind = ?1", params![kind], |r| r.get(0))
            .optional()
    })?;
    Ok(custom.unwrap_or_else(|| default_for(kind).to_string()))
}

pub fn list(db: &Db) -> AppResult<Vec<PromptTemplate>> {
    let mut out = Vec::new();
    for kind in KINDS {
        let custom: Option<String> = db.with(|c| {
            c.query_row("SELECT content FROM prompts WHERE kind = ?1", params![kind], |r| r.get(0))
                .optional()
        })?;
        out.push(PromptTemplate {
            kind: kind.to_string(),
            is_default: custom.is_none(),
            content: custom.unwrap_or_else(|| default_for(kind).to_string()),
            default_content: default_for(kind).to_string(),
            variables: variables_for(kind),
        });
    }
    Ok(out)
}

pub fn save(db: &Db, kind: &str, content: &str) -> AppResult<()> {
    db.with(|c| {
        c.execute(
            "INSERT INTO prompts (kind, content, updated_at) VALUES (?1, ?2, ?3)
             ON CONFLICT(kind) DO UPDATE SET content = excluded.content, updated_at = excluded.updated_at",
            params![kind, content, now()],
        )
    })?;
    Ok(())
}

pub fn reset(db: &Db, kind: &str) -> AppResult<()> {
    db.with(|c| c.execute("DELETE FROM prompts WHERE kind = ?1", params![kind]))?;
    Ok(())
}

/// Remplace les {{variables}} ; les variables inconnues sont laissées telles quelles.
pub fn render(template: &str, vars: &HashMap<&str, String>) -> String {
    let mut out = String::with_capacity(template.len() + 256);
    let mut rest = template;
    while let Some(start) = rest.find("{{") {
        out.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        match after.find("}}") {
            Some(end) => {
                let name = after[..end].trim();
                match vars.get(name) {
                    Some(v) => out.push_str(v),
                    None => {
                        out.push_str("{{");
                        out.push_str(&after[..end]);
                        out.push_str("}}");
                    }
                }
                rest = &after[end + 2..];
            }
            None => {
                out.push_str(&rest[start..]);
                rest = "";
            }
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn render_vars() {
        let mut v = HashMap::new();
        v.insert("language", "français".to_string());
        v.insert("duration", "45".to_string());
        assert_eq!(render("Langue {{language}}, {{ duration }}s, {{inconnu}}", &v), "Langue français, 45s, {{inconnu}}");
        assert_eq!(render("fin {{ouvert", &v), "fin {{ouvert");
    }

    #[test]
    fn custom_prompt_overrides_default() {
        let db = Db::memory().unwrap();
        assert_eq!(get(&db, "script").unwrap(), DEFAULT_SCRIPT);
        save(&db, "script", "perso").unwrap();
        assert_eq!(get(&db, "script").unwrap(), "perso");
        reset(&db, "script").unwrap();
        assert_eq!(get(&db, "script").unwrap(), DEFAULT_SCRIPT);
    }
}
