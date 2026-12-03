//! Instagram (Reels) via l'API Graph de Meta.
//! Deux modes de connexion :
//! - « facebook » : Facebook Login (fenêtre intégrée) → compte Instagram professionnel relié à une Page ;
//! - « instagram » : jeton « Instagram Login » collé depuis le tableau de bord Meta (rafraîchi automatiquement).
//! L'envoi du fichier local utilise le protocole « resumable » (rupload.facebook.com) : aucun hébergement requis.

use super::{access_token, auth_expired, caption_with_tags, file_body, oauth, store_account, Outcome, PublishCtx, Tokens};
use crate::bail;
use crate::error::{AppError, AppResult};
use crate::models::{self, Post, SocialAccount};
use crate::state::Core;
use crate::util::{api_error_message, now};
use reqwest::header::{AUTHORIZATION, CONTENT_LENGTH};
use serde_json::{json, Value};
use std::time::Duration;

pub const APP_SECRET: &str = "oauth:meta_app_secret";
const FB_REDIRECT: &str = "https://www.facebook.com/connect/login_success.html";
const FB_SCOPES: &str =
    "instagram_basic,instagram_content_publish,pages_show_list,pages_read_engagement,business_management";
const FB_GRAPH: &str = "https://graph.facebook.com";
const IG_GRAPH: &str = "https://graph.instagram.com";
const DAY: i64 = 86_400;

fn version(core: &Core) -> String {
    let v = core.settings().publishing.graph_api_version.trim().to_string();
    if v.is_empty() {
        "v24.0".into()
    } else if v.starts_with('v') {
        v
    } else {
        format!("v{v}")
    }
}

fn mode(account: &SocialAccount) -> &str {
    account.meta["mode"].as_str().unwrap_or("facebook")
}

fn host(account: &SocialAccount) -> &'static str {
    if mode(account) == "instagram" {
        IG_GRAPH
    } else {
        FB_GRAPH
    }
}

fn ig_user_id(account: &SocialAccount) -> String {
    account.meta["igUserId"].as_str().map(String::from).unwrap_or_else(|| account.external_id.clone())
}

fn id_of(v: &Value) -> Option<String> {
    match v {
        Value::String(s) if !s.is_empty() => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

/// Lit une réponse de l'API Graph ; le code d'erreur Meta est inclus dans le message « (code N) ».
async fn graph(resp: reqwest::Response, ctx: &str) -> AppResult<Value> {
    let status = resp.status();
    let body = resp.text().await.unwrap_or_default();
    let v: Value = serde_json::from_str(&body).unwrap_or(Value::Null);
    if status.is_success() && v.get("error").is_none() {
        return Ok(v);
    }
    let e = &v["error"];
    let code = e["code"].as_i64().unwrap_or(0);
    let msg = e["error_user_msg"]
        .as_str()
        .filter(|s| !s.is_empty())
        .or_else(|| e["message"].as_str())
        .map(String::from)
        .unwrap_or_else(|| api_error_message(&body));
    let hint = match code {
        190 => " — jeton expiré ou révoqué : reconnecte le compte Instagram.",
        10 | 200 => " — permission manquante (instagram_content_publish) : vérifie l'app Meta puis reconnecte le compte.",
        4 | 17 | 32 | 613 => " — limite de requêtes Meta atteinte, réessaie plus tard.",
        9 => " — limite de publications Instagram atteinte (fenêtre de 24 h).",
        _ => "",
    };
    Err(AppError::Msg(format!("{ctx} : {msg} (code {code}){hint}")))
}

fn on_err(core: &Core, account: &SocialAccount, e: AppError) -> AppError {
    if e.to_string().contains("(code 190)") {
        let _ = models::set_social_token_state(&core.db, &account.id, account.token_expires_at, "expired");
    }
    e
}

async fn get(core: &Core, url: &str, query: &[(&str, &str)], ctx: &str) -> AppResult<Value> {
    let resp = core.http.get(url).query(query).send().await?;
    graph(resp, ctx).await
}

// ───────────────────────────── Connexion ─────────────────────────────

/// Facebook Login dans une fenêtre intégrée (flux documenté par Meta pour les applications de bureau).
pub async fn connect_facebook(core: &Core) -> AppResult<Vec<SocialAccount>> {
    let s = core.settings();
    let app_id = s.oauth.meta_app_id.trim().to_string();
    if app_id.is_empty() {
        bail!("Renseigne l'ID de ton app Meta dans « Publication » → « Applications développeur ».");
    }
    let secret = core.require_secret(APP_SECRET, "Clé secrète de l'app Meta")?;
    let v = version(core);
    let state = oauth::random_string(32);
    let mut url = url::Url::parse(&format!("https://www.facebook.com/{v}/dialog/oauth"))
        .map_err(|e| AppError::Msg(e.to_string()))?;
    {
        let mut q = url.query_pairs_mut();
        q.append_pair("client_id", &app_id)
            .append_pair("redirect_uri", FB_REDIRECT)
            .append_pair("state", &state)
            .append_pair("response_type", "code");
        let config_id = s.oauth.meta_config_id.trim();
        if config_id.is_empty() {
            q.append_pair("scope", FB_SCOPES);
        } else {
            q.append_pair("config_id", config_id);
        }
    }
    let back = oauth::embedded_login(core, url.as_str(), FB_REDIRECT, "Connexion Facebook / Instagram").await?;
    let param = |k: &str| back.query_pairs().find(|(kk, _)| kk == k).map(|(_, v)| v.to_string());
    if let Some(err) = param("error").or_else(|| param("error_reason")) {
        bail!("Connexion Facebook refusée : {err} {}", param("error_description").unwrap_or_default());
    }
    if param("state").as_deref() != Some(state.as_str()) {
        bail!("Réponse Facebook invalide (state différent), recommence.");
    }
    let code = param("code").ok_or_else(|| AppError::Msg("Facebook n'a pas renvoyé de code d'autorisation.".into()))?;
    let token_url = format!("{FB_GRAPH}/{v}/oauth/access_token");
    let short = get(
        core,
        &token_url,
        &[("client_id", &app_id), ("redirect_uri", FB_REDIRECT), ("client_secret", &secret), ("code", &code)],
        "Facebook (jeton)",
    )
    .await?;
    let short_token = short["access_token"].as_str().unwrap_or_default().to_string();
    // Jeton longue durée (60 jours) → les jetons de Page qui en dérivent n'expirent pas.
    let long = get(
        core,
        &token_url,
        &[
            ("grant_type", "fb_exchange_token"),
            ("client_id", &app_id),
            ("client_secret", &secret),
            ("fb_exchange_token", &short_token),
        ],
        "Facebook (jeton longue durée)",
    )
    .await?;
    let user_token = long["access_token"].as_str().map(String::from).unwrap_or(short_token);
    let user_exp = long["expires_in"].as_i64().map(|e| now() + e);
    accounts_from_user_token(core, &v, &user_token, user_exp).await
}

async fn accounts_from_user_token(
    core: &Core,
    v: &str,
    user_token: &str,
    user_exp: Option<i64>,
) -> AppResult<Vec<SocialAccount>> {
    let pages = get(
        core,
        &format!("{FB_GRAPH}/{v}/me/accounts"),
        &[
            ("fields", "id,name,access_token,instagram_business_account{id,username,profile_picture_url}"),
            ("limit", "100"),
            ("access_token", user_token),
        ],
        "Facebook (Pages)",
    )
    .await?;
    let mut out = Vec::new();
    for p in pages["data"].as_array().cloned().unwrap_or_default() {
        let ig = &p["instagram_business_account"];
        let Some(ig_id) = id_of(&ig["id"]) else { continue };
        let page_token = p["access_token"].as_str().filter(|s| !s.is_empty());
        let tokens = Tokens {
            access_token: page_token.unwrap_or(user_token).to_string(),
            expires_at: if page_token.is_some() { None } else { user_exp },
            user_token: Some(user_token.to_string()),
            obtained_at: now(),
            ..Default::default()
        };
        let username = ig["username"].as_str().unwrap_or_default();
        let name = if username.is_empty() { p["name"].as_str().unwrap_or("Instagram").to_string() } else { format!("@{username}") };
        let meta = json!({
            "mode": "facebook",
            "igUserId": ig_id,
            "pageId": id_of(&p["id"]),
            "pageName": p["name"],
            "username": username,
            "avatar": ig["profile_picture_url"],
        });
        out.push(store_account(core, "instagram", &ig_id, &name, meta, &tokens)?);
    }
    if out.is_empty() {
        bail!(
            "Aucun compte Instagram professionnel relié à une Page Facebook n'a été trouvé. Vérifie que ton compte Instagram est \
             « Professionnel » (Créateur ou Entreprise), relié à une Page Facebook, et que cette Page est cochée pendant la connexion."
        );
    }
    Ok(out)
}

async fn refresh_ig(core: &Core, token: &str) -> AppResult<Tokens> {
    let v = get(
        core,
        &format!("{IG_GRAPH}/refresh_access_token"),
        &[("grant_type", "ig_refresh_token"), ("access_token", token)],
        "Instagram (rafraîchissement du jeton)",
    )
    .await?;
    let access = v["access_token"].as_str().unwrap_or_default().to_string();
    if access.is_empty() {
        bail!("Instagram : rafraîchissement du jeton sans résultat");
    }
    Ok(Tokens {
        access_token: access,
        expires_at: Some(now() + v["expires_in"].as_i64().unwrap_or(60 * DAY)),
        obtained_at: now(),
        ..Default::default()
    })
}

/// Connexion par jeton collé : jeton « Instagram Login » (IG…) ou jeton Facebook (EAA…, utilisateur ou Page).
pub async fn connect_token(core: &Core, token: &str) -> AppResult<Vec<SocialAccount>> {
    let token = token.trim();
    if token.len() < 20 {
        bail!("Jeton Instagram invalide.");
    }
    let v = version(core);
    if token.starts_with("EAA") {
        return match accounts_from_user_token(core, &v, token, None).await {
            Ok(list) => Ok(list),
            Err(first) => {
                // Peut-être un jeton de Page : on lit directement son compte Instagram relié.
                let me = get(
                    core,
                    &format!("{FB_GRAPH}/{v}/me"),
                    &[("fields", "id,name,instagram_business_account{id,username,profile_picture_url}"), ("access_token", token)],
                    "Facebook (Page)",
                )
                .await
                .map_err(|_| first)?;
                let ig = &me["instagram_business_account"];
                let ig_id = id_of(&ig["id"]).ok_or_else(|| {
                    AppError::Msg("Cette Page Facebook n'est reliée à aucun compte Instagram professionnel.".into())
                })?;
                let username = ig["username"].as_str().unwrap_or_default();
                let tokens = Tokens { access_token: token.into(), obtained_at: now(), ..Default::default() };
                let meta = json!({
                    "mode": "facebook", "igUserId": ig_id, "pageId": id_of(&me["id"]), "pageName": me["name"],
                    "username": username, "avatar": ig["profile_picture_url"],
                });
                Ok(vec![store_account(core, "instagram", &ig_id, &format!("@{username}"), meta, &tokens)?])
            }
        };
    }
    let me = get(
        core,
        &format!("{IG_GRAPH}/{v}/me"),
        &[("fields", "user_id,username,name,profile_picture_url,account_type"), ("access_token", token)],
        "Instagram (profil)",
    )
    .await?;
    let ig_id = id_of(&me["user_id"])
        .or_else(|| id_of(&me["id"]))
        .ok_or_else(|| AppError::Msg("Instagram : identifiant du compte introuvable.".into()))?;
    // Les jetons générés depuis le tableau de bord Meta sont valables 60 jours.
    let mut tokens = Tokens { access_token: token.into(), expires_at: Some(now() + 60 * DAY), obtained_at: now(), ..Default::default() };
    if let Ok(nt) = refresh_ig(core, token).await {
        tokens = nt;
    }
    let username = me["username"].as_str().unwrap_or_default();
    let meta = json!({
        "mode": "instagram", "igUserId": ig_id, "username": username,
        "avatar": me["profile_picture_url"], "accountType": me["account_type"],
    });
    Ok(vec![store_account(core, "instagram", &ig_id, &format!("@{username}"), meta, &tokens)?])
}

/// Jeton « Instagram Login » : on le prolonge régulièrement (possible dès qu'il a 24 h).
pub fn needs_refresh(account: &SocialAccount, t: &Tokens) -> bool {
    if mode(account) != "instagram" {
        return false;
    }
    let age = now() - t.obtained_at;
    let expiring = t.expires_at.map(|e| e - now() < 7 * DAY).unwrap_or(true);
    age > DAY && (expiring || age > 7 * DAY)
}

pub async fn refresh(core: &Core, account: &SocialAccount, t: &Tokens) -> AppResult<Tokens> {
    if mode(account) != "instagram" {
        return Err(auth_expired(core, account, "jeton Facebook expiré"));
    }
    match refresh_ig(core, &t.access_token).await {
        Ok(nt) => Ok(nt),
        Err(e) if e.to_string().contains("(code 190)") => Err(auth_expired(core, account, "jeton Instagram expiré")),
        Err(e) => Err(e),
    }
}

pub async fn profile(core: &Core, account: &SocialAccount, token: &str) -> AppResult<Value> {
    let v = version(core);
    let r = if mode(account) == "instagram" {
        get(core, &format!("{IG_GRAPH}/{v}/me"), &[("fields", "user_id,username"), ("access_token", token)], "Instagram (profil)").await
    } else {
        get(
            core,
            &format!("{FB_GRAPH}/{v}/{}", ig_user_id(account)),
            &[("fields", "username,profile_picture_url"), ("access_token", token)],
            "Instagram (profil)",
        )
        .await
    };
    r.map_err(|e| on_err(core, account, e))
}

// ───────────────────────────── Publication ─────────────────────────────

async fn container_status(core: &Core, host: &str, v: &str, container: &str, token: &str) -> AppResult<(String, String)> {
    let st = get(
        core,
        &format!("{host}/{v}/{container}"),
        &[("fields", "status_code,status"), ("access_token", token)],
        "Instagram (statut)",
    )
    .await?;
    Ok((
        st["status_code"].as_str().unwrap_or("").to_string(),
        st["status"].as_str().unwrap_or("").to_string(),
    ))
}

async fn finish(core: &Core, account: &SocialAccount, container: &str, token: &str) -> AppResult<Outcome> {
    let host = host(account);
    let v = version(core);
    let ig = ig_user_id(account);
    let resp = core
        .http
        .post(format!("{host}/{v}/{ig}/media_publish"))
        .form(&[("creation_id", container), ("access_token", token)])
        .send()
        .await?;
    let published = graph(resp, "Instagram (publication)").await.map_err(|e| on_err(core, account, e))?;
    let media_id = id_of(&published["id"]).unwrap_or_default();
    let permalink = get(
        core,
        &format!("{host}/{v}/{media_id}"),
        &[("fields", "permalink"), ("access_token", token)],
        "Instagram (lien)",
    )
    .await
    .ok()
    .and_then(|p| p["permalink"].as_str().map(String::from));
    Ok(Outcome { status: "published", external_id: Some(media_id), external_url: permalink, note: None })
}

pub async fn publish(ctx: &PublishCtx<'_>) -> AppResult<Outcome> {
    let core = ctx.core;
    let account = ctx.account;
    let token = access_token(core, account).await?;
    let v = version(core);
    let host = host(account);
    let ig = ig_user_id(account);
    let settings = core.settings().publishing;
    let o = &ctx.post.options;
    if ctx.duration > 0.0 && !(3.0..=900.0).contains(&ctx.duration) {
        bail!("Instagram : un Reel doit durer entre 3 secondes et 15 minutes.");
    }
    if ctx.size > 300 * 1024 * 1024 {
        bail!("Instagram : la vidéo dépasse 300 Mo.");
    }
    let caption = caption_with_tags(&ctx.post.caption, &ctx.post.hashtags, 30, 2200);
    let share = o["shareToFeed"].as_bool().unwrap_or(settings.instagram_share_to_feed);
    ctx.progress.report(0.01, "Création du Reel Instagram...");
    let mut form: Vec<(&str, String)> = vec![
        ("media_type", "REELS".into()),
        ("upload_type", "resumable".into()),
        ("caption", caption),
        ("share_to_feed", share.to_string()),
        ("access_token", token.clone()),
    ];
    if let Some(ms) = o["thumbOffsetMs"].as_i64() {
        form.push(("thumb_offset", ms.to_string()));
    }
    let resp = core.http.post(format!("{host}/{v}/{ig}/media")).form(&form).send().await?;
    let container = graph(resp, "Instagram (création du Reel)").await.map_err(|e| {
        let e = on_err(core, account, e);
        if mode(account) == "instagram" && e.to_string().contains("upload_type") {
            AppError::Msg(format!(
                "{e} — l'envoi direct de fichier n'est pas accepté avec ce type de jeton : connecte plutôt Instagram via « Facebook »."
            ))
        } else {
            e
        }
    })?;
    let container_id = id_of(&container["id"]).ok_or_else(|| AppError::Msg("Instagram : conteneur non créé.".into()))?;
    let upload_uri = container["uri"]
        .as_str()
        .map(String::from)
        .unwrap_or_else(|| format!("https://rupload.facebook.com/ig-api-upload/{v}/{container_id}"));
    let body = file_body(&ctx.video, 0, ctx.size, ctx.size, ctx.progress.clone(), "Envoi vers Instagram").await?;
    let resp = core
        .http
        .post(&upload_uri)
        .header(AUTHORIZATION, format!("OAuth {token}"))
        .header("offset", "0")
        .header("file_size", ctx.size.to_string())
        .header(CONTENT_LENGTH, ctx.size)
        .timeout(Duration::from_secs(900))
        .body(body)
        .send()
        .await?;
    let up_status = resp.status();
    let up_body = resp.text().await.unwrap_or_default();
    if !up_status.is_success() {
        bail!("Instagram (envoi du fichier) : erreur HTTP {} — {}", up_status.as_u16(), api_error_message(&up_body));
    }
    ctx.progress.report(0.92, "Traitement par Instagram...");
    let deadline = now() + 900;
    loop {
        tokio::time::sleep(Duration::from_secs(5)).await;
        let (code, detail) = container_status(core, host, &v, &container_id, &token).await?;
        match code.as_str() {
            "FINISHED" => break,
            "PUBLISHED" => {
                return Ok(Outcome { status: "published", external_id: Some(container_id), external_url: None, note: None })
            }
            "ERROR" => bail!("Instagram a refusé la vidéo : {}", if detail.is_empty() { "erreur de traitement" } else { &detail }),
            "EXPIRED" => bail!("Instagram : le conteneur a expiré avant la publication, réessaie."),
            _ if now() > deadline => {
                return Ok(Outcome {
                    status: "processing",
                    external_id: Some(container_id),
                    external_url: None,
                    note: Some("Instagram traite encore la vidéo : elle sera publiée automatiquement dès qu'elle sera prête.".into()),
                })
            }
            _ => {}
        }
    }
    ctx.progress.report(0.97, "Publication du Reel...");
    finish(core, account, &container_id, &token).await
}

/// Termine une publication restée « en traitement » (conteneur prêt → publication).
pub async fn check_processing(core: &Core, post: &Post) -> AppResult<()> {
    let Some(container) = post.external_id.clone() else {
        return Ok(());
    };
    let account = models::get_social(&core.db, &post.account_id)?;
    let token = access_token(core, &account).await?;
    let db = &core.db;
    let (code, detail) = match container_status(core, host(&account), &version(core), &container, &token).await {
        Ok(s) => s,
        Err(e) => {
            log::warn!("Statut Instagram indisponible : {e}");
            return Ok(());
        }
    };
    match code.as_str() {
        "FINISHED" => match finish(core, &account, &container, &token).await {
            Ok(out) => models::set_post_status(db, &post.id, out.status, None, out.external_id.as_deref(), out.external_url.as_deref())?,
            Err(e) => models::set_post_status(db, &post.id, "failed", Some(&e.to_string()), None, None)?,
        },
        "PUBLISHED" => models::set_post_status(db, &post.id, "published", None, None, None)?,
        "ERROR" | "EXPIRED" => {
            let msg = format!("Instagram a refusé la vidéo : {detail}");
            models::set_post_status(db, &post.id, "failed", Some(&msg), None, None)?
        }
        _ if now() - post.updated_at > 2 * 3600 => {
            models::set_post_status(db, &post.id, "failed", Some("Instagram n'a pas terminé le traitement après 2 heures."), None, None)?
        }
        _ => {}
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn acc(mode: &str) -> SocialAccount {
        SocialAccount {
            id: "a".into(),
            platform: "instagram".into(),
            display_name: "@x".into(),
            external_id: "17841400000000000".into(),
            meta: json!({ "mode": mode }),
            token_expires_at: None,
            status: "ok".into(),
            created_at: 0,
        }
    }

    #[test]
    fn refresh_policy() {
        let fresh = Tokens { obtained_at: now(), expires_at: Some(now() + 60 * DAY), ..Default::default() };
        let old = Tokens { obtained_at: now() - 8 * DAY, expires_at: Some(now() + 52 * DAY), ..Default::default() };
        assert!(!needs_refresh(&acc("instagram"), &fresh));
        assert!(needs_refresh(&acc("instagram"), &old));
        assert!(!needs_refresh(&acc("facebook"), &old));
        assert_eq!(ig_user_id(&acc("facebook")), "17841400000000000");
        assert_eq!(id_of(&json!(123)), Some("123".into()));
    }
}
