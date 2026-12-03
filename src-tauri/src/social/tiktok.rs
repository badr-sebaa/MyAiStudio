//! TikTok : Login Kit pour ordinateur (boucle locale + PKCE en hexadécimal) et Content Posting API
//! (publication directe ou envoi en brouillon dans la boîte de réception TikTok).

use super::{access_token, auth_expired, caption_with_tags, file_body, oauth, store_account, Outcome, PublishCtx, Tokens};
use crate::bail;
use crate::error::{AppError, AppResult};
use crate::models::{self, Post, SocialAccount};
use crate::state::Core;
use crate::util::now;
use reqwest::header::{CONTENT_LENGTH, CONTENT_RANGE, CONTENT_TYPE};
use serde_json::{json, Value};
use std::time::Duration;
use tokio::net::TcpListener;

const AUTH_URL: &str = "https://www.tiktok.com/v2/auth/authorize/";
const TOKEN_URL: &str = "https://open.tiktokapis.com/v2/oauth/token/";
const API: &str = "https://open.tiktokapis.com/v2";
const SCOPES: &str = "user.info.basic,video.publish,video.upload";
pub const CLIENT_SECRET: &str = "oauth:tiktok_client_secret";
/// Port de redirection à déclarer chez TikTok : http://127.0.0.1:3455/callback/
pub const REDIRECT_PORT: u16 = 3455;

fn client(core: &Core) -> AppResult<(String, String)> {
    let key = core.settings().oauth.tiktok_client_key.trim().to_string();
    if key.is_empty() {
        bail!("Renseigne la « Client key » TikTok dans « Publication » → « Applications développeur ».");
    }
    let secret = core.require_secret(CLIENT_SECRET, "Client secret TikTok")?;
    Ok((key, secret))
}

async fn token_request(core: &Core, form: &[(&str, &str)]) -> AppResult<Tokens> {
    let resp = core.http.post(TOKEN_URL).form(form).send().await?;
    let body = resp.text().await.unwrap_or_default();
    let v: Value = serde_json::from_str(&body).unwrap_or(Value::Null);
    let access = v["access_token"].as_str().unwrap_or("").to_string();
    if access.is_empty() {
        let err = v["error"].as_str().unwrap_or("erreur");
        let desc = v["error_description"].as_str().unwrap_or(&body);
        bail!("TikTok OAuth : {err} — {desc}");
    }
    Ok(Tokens {
        access_token: access,
        refresh_token: v["refresh_token"].as_str().map(String::from),
        expires_at: v["expires_in"].as_i64().map(|e| now() + e),
        refresh_expires_at: v["refresh_expires_in"].as_i64().map(|e| now() + e),
        obtained_at: now(),
        user_token: None,
    })
}

/// Lit l'enveloppe `{data, error:{code,message}}` de l'API TikTok.
async fn check(resp: reqwest::Response, ctx: &str) -> AppResult<Value> {
    let status = resp.status().as_u16();
    let body = resp.text().await.unwrap_or_default();
    let v: Value = serde_json::from_str(&body).unwrap_or(Value::Null);
    let code = v["error"]["code"].as_str().unwrap_or(if (200..300).contains(&status) { "ok" } else { "http_error" });
    if code == "ok" {
        return Ok(v["data"].clone());
    }
    let msg = v["error"]["message"].as_str().unwrap_or("").to_string();
    let hint = match code {
        "access_token_invalid" | "access_token_expired" => "jeton expiré : reconnecte le compte TikTok",
        "scope_not_authorized" | "scope_permission_missed" => {
            "autorisation manquante : active « Content Posting API » (video.publish / video.upload) dans ton application TikTok puis reconnecte le compte"
        }
        "unaudited_client_can_only_post_to_private_accounts" => {
            "application TikTok non auditée : seules les publications privées (« Moi uniquement ») sont autorisées"
        }
        "spam_risk_too_many_posts" => "limite quotidienne de publications atteinte pour ce compte",
        "spam_risk_user_banned_from_posting" => "ce compte n'est pas autorisé à publier pour le moment",
        "privacy_level_option_mismatch" => "niveau de confidentialité non disponible pour ce compte",
        "rate_limit_exceeded" => "trop de requêtes, réessaie dans quelques minutes",
        "reached_active_user_cap" => "limite d'utilisateurs de l'application TikTok atteinte",
        _ => "",
    };
    let detail = if hint.is_empty() { msg } else if msg.is_empty() { hint.to_string() } else { format!("{hint} ({msg})") };
    Err(AppError::Msg(format!("{ctx} : {code} — {detail}")))
}

pub struct UserInfo {
    pub open_id: String,
    pub display_name: String,
    pub avatar: Option<String>,
}

pub async fn user_info(core: &Core, token: &str) -> AppResult<UserInfo> {
    let resp = core
        .http
        .get(format!("{API}/user/info/?fields=open_id,avatar_url,display_name"))
        .bearer_auth(token)
        .send()
        .await?;
    let data = check(resp, "TikTok (profil)").await?;
    let u = &data["user"];
    Ok(UserInfo {
        open_id: u["open_id"].as_str().unwrap_or_default().to_string(),
        display_name: u["display_name"].as_str().unwrap_or("Compte TikTok").to_string(),
        avatar: u["avatar_url"].as_str().map(String::from),
    })
}

/// Nom d'utilisateur (@) si le scope `user.info.profile` est autorisé ; sinon `None`.
async fn username(core: &Core, token: &str) -> Option<String> {
    let resp = core.http.get(format!("{API}/user/info/?fields=username")).bearer_auth(token).send().await.ok()?;
    let data = check(resp, "TikTok").await.ok()?;
    data["user"]["username"].as_str().filter(|s| !s.is_empty()).map(String::from)
}

pub async fn connect(core: &Core) -> AppResult<SocialAccount> {
    let (key, secret) = client(core)?;
    let (listener, port) = match TcpListener::bind(("127.0.0.1", REDIRECT_PORT)).await {
        Ok(l) => (l, REDIRECT_PORT),
        // Port occupé : port libre (nécessite un port joker « * » déclaré chez TikTok).
        Err(_) => oauth::bind_loopback().await?,
    };
    let redirect = format!("http://127.0.0.1:{port}/callback/");
    let verifier = oauth::pkce_verifier();
    let state = oauth::random_string(32);
    let mut url = url::Url::parse(AUTH_URL).map_err(|e| AppError::Msg(e.to_string()))?;
    url.query_pairs_mut()
        .append_pair("client_key", &key)
        .append_pair("scope", SCOPES)
        .append_pair("response_type", "code")
        .append_pair("redirect_uri", &redirect)
        .append_pair("state", &state)
        .append_pair("code_challenge", &oauth::challenge_hex(&verifier))
        .append_pair("code_challenge_method", "S256");
    oauth::open_browser(core, url.as_str())?;
    let code = oauth::wait_for_code(listener, &state, Duration::from_secs(300)).await?;
    let tokens = token_request(
        core,
        &[
            ("client_key", key.as_str()),
            ("client_secret", secret.as_str()),
            ("code", code.as_str()),
            ("grant_type", "authorization_code"),
            ("redirect_uri", redirect.as_str()),
            ("code_verifier", verifier.as_str()),
        ],
    )
    .await?;
    let user = user_info(core, &tokens.access_token).await?;
    let handle = username(core, &tokens.access_token).await;
    let meta = json!({ "avatar": user.avatar, "username": handle });
    store_account(core, "tiktok", &user.open_id, &user.display_name, meta, &tokens)
}

pub async fn refresh(core: &Core, account: &SocialAccount, t: &Tokens) -> AppResult<Tokens> {
    let Some(rt) = t.refresh_token.clone() else {
        return Err(auth_expired(core, account, "pas de jeton de rafraîchissement"));
    };
    if t.refresh_expires_at.map(|e| e <= now()).unwrap_or(false) {
        return Err(auth_expired(core, account, "autorisation expirée après 1 an"));
    }
    let (key, secret) = client(core)?;
    let form = [
        ("client_key", key.as_str()),
        ("client_secret", secret.as_str()),
        ("grant_type", "refresh_token"),
        ("refresh_token", rt.as_str()),
    ];
    match token_request(core, &form).await {
        Ok(nt) => Ok(nt),
        Err(e) if e.to_string().contains("invalid_grant") => Err(auth_expired(core, account, "autorisation révoquée")),
        Err(e) => Err(e),
    }
}

/// Découpage imposé par TikTok : un seul morceau jusqu'à 64 Mo, sinon morceaux de 10 Mo
/// (le dernier absorbe le reste).
pub fn chunk_plan(size: u64) -> (u64, u64) {
    const SINGLE_MAX: u64 = 64 * 1024 * 1024;
    const CHUNK: u64 = 10 * 1024 * 1024;
    if size <= SINGLE_MAX {
        (size, 1)
    } else {
        (CHUNK, size / CHUNK)
    }
}

async fn post_json(core: &Core, token: &str, path: &str, body: &Value, ctx: &str) -> AppResult<Value> {
    let resp = core
        .http
        .post(format!("{API}{path}"))
        .bearer_auth(token)
        .header(CONTENT_TYPE, "application/json; charset=UTF-8")
        .body(body.to_string())
        .send()
        .await?;
    check(resp, ctx).await
}

async fn init_direct(ctx: &PublishCtx<'_>, token: &str, source: &Value, privacy: &str, creator: &Value) -> AppResult<Value> {
    let o = &ctx.post.options;
    let settings = ctx.core.settings().publishing;
    let caption = caption_with_tags(&ctx.post.caption, &ctx.post.hashtags, 30, 2200);
    let body = json!({
        "post_info": {
            "title": caption,
            "privacy_level": privacy,
            "disable_comment": o["disableComment"].as_bool().unwrap_or(false) || creator["comment_disabled"].as_bool().unwrap_or(false),
            "disable_duet": o["disableDuet"].as_bool().unwrap_or(false) || creator["duet_disabled"].as_bool().unwrap_or(false),
            "disable_stitch": o["disableStitch"].as_bool().unwrap_or(false) || creator["stitch_disabled"].as_bool().unwrap_or(false),
            "video_cover_timestamp_ms": 1000,
            "is_aigc": o["aiDisclosure"].as_bool().unwrap_or(settings.ai_disclosure),
            "brand_content_toggle": o["brandContent"].as_bool().unwrap_or(false),
            "brand_organic_toggle": o["brandOrganic"].as_bool().unwrap_or(false),
        },
        "source_info": source,
    });
    post_json(ctx.core, token, "/post/publish/video/init/", &body, "TikTok (initialisation)").await
}

async fn upload(ctx: &PublishCtx<'_>, upload_url: &str, chunk_size: u64, count: u64) -> AppResult<()> {
    let size = ctx.size;
    for i in 0..count {
        let start = i * chunk_size;
        let end = if i == count - 1 { size } else { start + chunk_size };
        let mut attempt = 0;
        loop {
            attempt += 1;
            let body = file_body(&ctx.video, start, end - start, size, ctx.progress.clone(), "Envoi vers TikTok").await?;
            let resp = ctx
                .core
                .http
                .put(upload_url)
                .header(CONTENT_TYPE, "video/mp4")
                .header(CONTENT_LENGTH, end - start)
                .header(CONTENT_RANGE, format!("bytes {}-{}/{}", start, end - 1, size))
                .timeout(Duration::from_secs(900))
                .body(body)
                .send()
                .await;
            match resp {
                Ok(r) if r.status().is_success() => break,
                Ok(r) if attempt < 3 && r.status().is_server_error() => {}
                Ok(r) => {
                    let s = r.status().as_u16();
                    let b = r.text().await.unwrap_or_default();
                    bail!("TikTok (envoi du fichier) : erreur HTTP {s} — {}", crate::util::api_error_message(&b));
                }
                Err(e) if attempt < 3 => log::warn!("Envoi TikTok interrompu : {e}"),
                Err(e) => return Err(e.into()),
            }
            tokio::time::sleep(Duration::from_secs(5 * attempt)).await;
        }
    }
    Ok(())
}

enum Status {
    Pending,
    Done { post_id: Option<String> },
    Inbox,
    Failed(String),
}

async fn fetch_status(core: &Core, token: &str, publish_id: &str) -> AppResult<Status> {
    let data = post_json(core, token, "/post/publish/status/fetch/", &json!({ "publish_id": publish_id }), "TikTok (statut)").await?;
    let status = data["status"].as_str().unwrap_or("").to_string();
    Ok(match status.as_str() {
        "PUBLISH_COMPLETE" => Status::Done {
            post_id: data["publicaly_available_post_id"]
                .get(0)
                .or_else(|| data["publicly_available_post_id"].get(0))
                .map(|v| v.as_str().map(String::from).unwrap_or_else(|| v.to_string())),
        },
        "SEND_TO_USER_INBOX" => Status::Inbox,
        "FAILED" => Status::Failed(data["fail_reason"].as_str().unwrap_or("raison inconnue").to_string()),
        _ => Status::Pending,
    })
}

fn video_url(account: &SocialAccount, post_id: &str) -> Option<String> {
    account.meta["username"].as_str().map(|u| format!("https://www.tiktok.com/@{u}/video/{post_id}"))
}

fn outcome_for(account: &SocialAccount, publish_id: &str, status: Status, note: Option<String>) -> AppResult<Outcome> {
    match status {
        Status::Done { post_id } => Ok(Outcome {
            status: "published",
            external_url: post_id.as_deref().and_then(|p| video_url(account, p)),
            external_id: Some(post_id.unwrap_or_else(|| publish_id.to_string())),
            note,
        }),
        Status::Inbox => Ok(Outcome {
            status: "draft_sent",
            external_id: Some(publish_id.to_string()),
            external_url: None,
            note: Some("Vidéo envoyée dans ta boîte de réception TikTok : ouvre l'app TikTok pour la finaliser et la publier.".into()),
        }),
        Status::Failed(reason) => bail!("TikTok a refusé la vidéo : {reason}"),
        Status::Pending => Ok(Outcome {
            status: "processing",
            external_id: Some(publish_id.to_string()),
            external_url: None,
            note,
        }),
    }
}

pub async fn publish(ctx: &PublishCtx<'_>) -> AppResult<Outcome> {
    let core = ctx.core;
    let settings = core.settings().publishing;
    let token = access_token(core, ctx.account).await?;
    let o = &ctx.post.options;
    let mode = o["mode"].as_str().unwrap_or(&settings.tiktok_mode).to_string();
    let (chunk_size, count) = chunk_plan(ctx.size);
    let source = json!({
        "source": "FILE_UPLOAD",
        "video_size": ctx.size,
        "chunk_size": chunk_size,
        "total_chunk_count": count,
    });
    let mut note = None;
    ctx.progress.report(0.01, "Préparation TikTok...");
    let init = if mode == "inbox" {
        post_json(core, &token, "/post/publish/inbox/video/init/", &json!({ "source_info": source }), "TikTok (initialisation)").await?
    } else {
        let creator = post_json(core, &token, "/post/publish/creator_info/query/", &json!({}), "TikTok (infos créateur)").await?;
        let max = creator["max_video_post_duration_sec"].as_f64().unwrap_or(600.0);
        if ctx.duration > max + 0.5 {
            bail!("TikTok : la vidéo dure {:.0} s mais ce compte est limité à {:.0} s.", ctx.duration, max);
        }
        let options: Vec<String> = creator["privacy_level_options"]
            .as_array()
            .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect())
            .unwrap_or_default();
        let wanted = o["privacy"].as_str().unwrap_or("PUBLIC_TO_EVERYONE").to_string();
        let privacy = if options.is_empty() || options.contains(&wanted) {
            wanted
        } else {
            options[0].clone()
        };
        match init_direct(ctx, &token, &source, &privacy, &creator).await {
            Ok(v) => v,
            Err(e) if e.to_string().contains("unaudited_client") && privacy != "SELF_ONLY" => {
                note = Some(
                    "Application TikTok non auditée : la vidéo a été publiée en privé (« Moi uniquement »). Passe-la en public depuis l'app TikTok, ou fais auditer ton application.".to_string(),
                );
                init_direct(ctx, &token, &source, "SELF_ONLY", &creator).await?
            }
            Err(e) => return Err(e),
        }
    };
    let publish_id = init["publish_id"].as_str().unwrap_or_default().to_string();
    let upload_url = init["upload_url"].as_str().unwrap_or_default().to_string();
    if publish_id.is_empty() || upload_url.is_empty() {
        bail!("TikTok : réponse d'initialisation inattendue ({})", crate::util::truncate(&init.to_string(), 300));
    }
    upload(ctx, &upload_url, chunk_size, count).await?;
    ctx.progress.report(0.92, "Traitement par TikTok...");
    // Attente du traitement (jusqu'à 5 min, ensuite le planificateur continue de vérifier).
    let deadline = now() + 300;
    loop {
        tokio::time::sleep(Duration::from_secs(5)).await;
        let status = fetch_status(core, &token, &publish_id).await?;
        let pending = matches!(status, Status::Pending);
        if !pending || now() > deadline {
            return outcome_for(ctx.account, &publish_id, status, note);
        }
    }
}

/// Vérifie une publication restée « en traitement ».
pub async fn check_processing(core: &Core, post: &Post) -> AppResult<()> {
    let Some(publish_id) = post.external_id.clone() else {
        return Ok(());
    };
    let account = models::get_social(&core.db, &post.account_id)?;
    let token = access_token(core, &account).await?;
    let status = fetch_status(core, &token, &publish_id).await;
    let db = &core.db;
    match status {
        Ok(Status::Pending) if now() - post.updated_at > 2 * 3600 => {
            models::set_post_status(db, &post.id, "failed", Some("TikTok n'a pas terminé le traitement après 2 heures."), None, None)?
        }
        Ok(Status::Pending) => {}
        Ok(s) => match outcome_for(&account, &publish_id, s, post.error.clone()) {
            Ok(out) => models::set_post_status(
                db,
                &post.id,
                out.status,
                out.note.as_deref(),
                out.external_id.as_deref(),
                out.external_url.as_deref(),
            )?,
            Err(e) => models::set_post_status(db, &post.id, "failed", Some(&e.to_string()), None, None)?,
        },
        Err(e) => log::warn!("Statut TikTok indisponible : {e}"),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chunking_rules() {
        assert_eq!(chunk_plan(3_000_000), (3_000_000, 1));
        assert_eq!(chunk_plan(60 * 1024 * 1024), (60 * 1024 * 1024, 1));
        let (c, n) = chunk_plan(100 * 1024 * 1024);
        assert_eq!(c, 10 * 1024 * 1024);
        assert_eq!(n, 10);
        let (c, n) = chunk_plan(105 * 1024 * 1024);
        assert_eq!(n, 10);
        // le dernier morceau absorbe le reste (15 Mo)
        assert_eq!(105 * 1024 * 1024 - (n - 1) * c, 15 * 1024 * 1024);
    }
}
