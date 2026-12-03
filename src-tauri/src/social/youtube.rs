//! YouTube : OAuth Google (application de bureau, boucle locale + PKCE) et envoi « resumable »
//! par morceaux avec reprise automatique. La programmation utilise `publishAt` (natif YouTube).

use super::{access_token, auth_expired, caption_with_tags, clip, oauth, store_account, Outcome, PublishCtx, Tokens};
use crate::bail;
use crate::error::{AppError, AppResult};
use crate::models::SocialAccount;
use crate::state::Core;
use crate::util::{api_error_message, now};
use reqwest::header::{CONTENT_LENGTH, CONTENT_RANGE, LOCATION};
use serde_json::{json, Value};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncSeekExt};

const AUTH_URL: &str = "https://accounts.google.com/o/oauth2/v2/auth";
const TOKEN_URL: &str = "https://oauth2.googleapis.com/token";
const API: &str = "https://www.googleapis.com/youtube/v3";
const UPLOAD_URL: &str = "https://www.googleapis.com/upload/youtube/v3/videos?uploadType=resumable&part=snippet,status";
const SCOPES: &str = "https://www.googleapis.com/auth/youtube.upload https://www.googleapis.com/auth/youtube.readonly";
pub const CLIENT_SECRET: &str = "oauth:google_client_secret";
/// Taille des morceaux d'envoi (multiple de 256 Kio imposé par Google).
const CHUNK: u64 = 8 * 1024 * 1024;

fn client(core: &Core) -> AppResult<(String, Option<String>)> {
    let id = core.settings().oauth.google_client_id.trim().to_string();
    if id.is_empty() {
        bail!("Renseigne l'ID client OAuth Google dans « Publication » → « Applications développeur ».");
    }
    Ok((id, core.secret(CLIENT_SECRET)))
}

async fn token_request(core: &Core, form: &[(&str, &str)]) -> AppResult<Tokens> {
    let resp = core.http.post(TOKEN_URL).form(form).send().await?;
    let status = resp.status();
    let body = resp.text().await.unwrap_or_default();
    let v: Value = serde_json::from_str(&body).unwrap_or(Value::Null);
    if !status.is_success() {
        let err = v["error"].as_str().unwrap_or("");
        let desc = v["error_description"].as_str().unwrap_or("");
        bail!("Google OAuth : {err} {desc}");
    }
    let access = v["access_token"].as_str().unwrap_or("").to_string();
    if access.is_empty() {
        bail!("Google OAuth : réponse sans jeton d'accès");
    }
    Ok(Tokens {
        access_token: access,
        refresh_token: v["refresh_token"].as_str().map(String::from),
        expires_at: v["expires_in"].as_i64().map(|e| now() + e),
        obtained_at: now(),
        ..Default::default()
    })
}

pub struct Channel {
    pub id: String,
    pub title: String,
    pub avatar: Option<String>,
    pub custom_url: Option<String>,
}

pub async fn channel(core: &Core, token: &str) -> AppResult<Channel> {
    let resp = core.http.get(format!("{API}/channels?part=snippet&mine=true")).bearer_auth(token).send().await?;
    let v = check(resp, "YouTube (chaîne)").await?;
    let item = v["items"].get(0).ok_or_else(|| {
        AppError::Msg("Ce compte Google n'a pas de chaîne YouTube : crée-la sur youtube.com puis reconnecte-toi.".into())
    })?;
    Ok(Channel {
        id: item["id"].as_str().unwrap_or_default().to_string(),
        title: item["snippet"]["title"].as_str().unwrap_or("Chaîne YouTube").to_string(),
        avatar: item["snippet"]["thumbnails"]["default"]["url"].as_str().map(String::from),
        custom_url: item["snippet"]["customUrl"].as_str().map(String::from),
    })
}

/// Lit une réponse de l'API YouTube et produit une erreur lisible.
async fn check(resp: reqwest::Response, ctx: &str) -> AppResult<Value> {
    let status = resp.status();
    let body = resp.text().await.unwrap_or_default();
    if status.is_success() {
        return Ok(serde_json::from_str(&body).unwrap_or(Value::Null));
    }
    Err(AppError::Msg(format!("{ctx} : {}", explain(status.as_u16(), &body))))
}

fn explain(status: u16, body: &str) -> String {
    let v: Value = serde_json::from_str(body).unwrap_or(Value::Null);
    let reason = v["error"]["errors"][0]["reason"].as_str().unwrap_or("");
    let hint = match reason {
        "quotaExceeded" => " — quota quotidien de l'API YouTube atteint (environ 6 envois/jour par défaut). Réessaie demain.",
        "uploadLimitExceeded" => " — limite d'envois de la chaîne atteinte pour aujourd'hui.",
        "youtubeSignupRequired" => " — ce compte Google n'a pas encore de chaîne YouTube.",
        "invalidTitle" => " — titre refusé (100 caractères max, pas de < ni >).",
        "invalidDescription" => " — description refusée (5000 octets max, pas de < ni >).",
        "invalidPublishAt" => " — date de publication programmée invalide (elle doit être dans le futur).",
        "forbidden" | "insufficientPermissions" => " — autorisation insuffisante : reconnecte le compte.",
        _ => "",
    };
    format!("erreur HTTP {status} — {}{hint}", api_error_message(body))
}

pub async fn connect(core: &Core) -> AppResult<SocialAccount> {
    let (client_id, secret) = client(core)?;
    let (listener, port) = oauth::bind_loopback().await?;
    let redirect = format!("http://127.0.0.1:{port}");
    let verifier = oauth::pkce_verifier();
    let state = oauth::random_string(32);
    let mut url = url::Url::parse(AUTH_URL).map_err(|e| AppError::Msg(e.to_string()))?;
    url.query_pairs_mut()
        .append_pair("client_id", &client_id)
        .append_pair("redirect_uri", &redirect)
        .append_pair("response_type", "code")
        .append_pair("scope", SCOPES)
        .append_pair("state", &state)
        .append_pair("code_challenge", &oauth::challenge_b64url(&verifier))
        .append_pair("code_challenge_method", "S256")
        .append_pair("access_type", "offline")
        .append_pair("prompt", "consent select_account");
    oauth::open_browser(core, url.as_str())?;
    let code = oauth::wait_for_code(listener, &state, Duration::from_secs(300)).await?;
    let mut form = vec![
        ("code", code.as_str()),
        ("client_id", client_id.as_str()),
        ("redirect_uri", redirect.as_str()),
        ("grant_type", "authorization_code"),
        ("code_verifier", verifier.as_str()),
    ];
    if let Some(s) = secret.as_deref() {
        form.push(("client_secret", s));
    }
    let tokens = token_request(core, &form).await?;
    let ch = channel(core, &tokens.access_token).await?;
    let meta = json!({ "avatar": ch.avatar, "customUrl": ch.custom_url });
    store_account(core, "youtube", &ch.id, &ch.title, meta, &tokens)
}

pub async fn refresh(core: &Core, account: &SocialAccount, t: &Tokens) -> AppResult<Tokens> {
    let Some(rt) = t.refresh_token.clone() else {
        return Err(auth_expired(core, account, "pas de jeton de rafraîchissement"));
    };
    let (client_id, secret) = client(core)?;
    let mut form = vec![
        ("client_id", client_id.as_str()),
        ("grant_type", "refresh_token"),
        ("refresh_token", rt.as_str()),
    ];
    if let Some(s) = secret.as_deref() {
        form.push(("client_secret", s));
    }
    match token_request(core, &form).await {
        Ok(mut nt) => {
            if nt.refresh_token.is_none() {
                nt.refresh_token = Some(rt);
            }
            Ok(nt)
        }
        Err(e) if e.to_string().contains("invalid_grant") => Err(auth_expired(
            core,
            account,
            "accès révoqué ou expiré — une application Google en mode « Test » expire les accès après 7 jours",
        )),
        Err(e) => Err(e),
    }
}

/// Date RFC 3339 (UTC) pour `publishAt`.
fn rfc3339(ts: i64) -> String {
    chrono::DateTime::from_timestamp(ts, 0)
        .unwrap_or_default()
        .format("%Y-%m-%dT%H:%M:%S.000Z")
        .to_string()
}

/// Retire les caractères refusés par YouTube et coupe à `max_bytes` octets.
fn sanitize(s: &str, max_bytes: usize) -> String {
    let mut out = String::new();
    for c in s.chars().filter(|c| *c != '<' && *c != '>') {
        if out.len() + c.len_utf8() > max_bytes {
            break;
        }
        out.push(c);
    }
    out
}

/// Mots-clés YouTube (sans #, 500 caractères au total).
fn keywords(hashtags: &[String]) -> Vec<String> {
    let mut total = 0;
    let mut out = Vec::new();
    for t in hashtags {
        let k = t.trim_start_matches('#').to_string();
        if k.is_empty() || total + k.chars().count() + 1 > 480 {
            continue;
        }
        total += k.chars().count() + 1;
        out.push(k);
    }
    out
}

enum Resume {
    At(u64),
    Done(Value),
}

/// Interroge le serveur pour savoir combien d'octets ont été reçus.
async fn query_offset(core: &Core, url: &str, token: &str, size: u64) -> AppResult<Resume> {
    let r = core
        .http
        .put(url)
        .bearer_auth(token)
        .header(CONTENT_RANGE, format!("bytes */{size}"))
        .header(CONTENT_LENGTH, 0)
        .send()
        .await?;
    match r.status().as_u16() {
        308 => Ok(Resume::At(range_end(&r).map(|n| n + 1).unwrap_or(0))),
        200 | 201 => Ok(Resume::Done(r.json().await.unwrap_or(Value::Null))),
        s => {
            let body = r.text().await.unwrap_or_default();
            bail!("YouTube (reprise de l'envoi) : {}", explain(s, &body))
        }
    }
}

fn range_end(r: &reqwest::Response) -> Option<u64> {
    let h = r.headers().get("range")?.to_str().ok()?;
    h.rsplit('-').next()?.trim().parse().ok()
}

async fn upload(ctx: &PublishCtx<'_>, url: &str, token: &str) -> AppResult<Value> {
    let core = ctx.core;
    let size = ctx.size;
    let mut file = tokio::fs::File::open(&ctx.video).await?;
    let mut offset: u64 = 0;
    let mut failures = 0u32;
    loop {
        let end = (offset + CHUNK).min(size);
        let mut buf = vec![0u8; (end - offset) as usize];
        file.seek(std::io::SeekFrom::Start(offset)).await?;
        file.read_exact(&mut buf).await?;
        let sent = core
            .http
            .put(url)
            .bearer_auth(token)
            .header(CONTENT_LENGTH, end - offset)
            .header(CONTENT_RANGE, format!("bytes {}-{}/{}", offset, end - 1, size))
            .timeout(Duration::from_secs(600))
            .body(buf)
            .send()
            .await;
        let retry = match sent {
            Ok(r) if r.status().as_u16() == 308 => {
                offset = range_end(&r).map(|n| n + 1).unwrap_or(0);
                failures = 0;
                let pct = offset * 100 / size.max(1);
                ctx.progress.report(offset as f64 / size.max(1) as f64 * 0.95, &format!("Envoi vers YouTube {pct} %"));
                false
            }
            Ok(r) if r.status().is_success() => return Ok(r.json().await.unwrap_or(Value::Null)),
            Ok(r) if r.status().is_server_error() => true,
            Ok(r) => {
                let s = r.status().as_u16();
                let body = r.text().await.unwrap_or_default();
                bail!("YouTube (envoi) : {}", explain(s, &body));
            }
            Err(e) => {
                log::warn!("Envoi YouTube interrompu : {e}");
                true
            }
        };
        if retry {
            failures += 1;
            if failures > 6 {
                bail!("YouTube : l'envoi a échoué plusieurs fois de suite (connexion instable). Réessaie plus tard.");
            }
            tokio::time::sleep(Duration::from_secs(2u64.pow(failures.min(6)))).await;
            match query_offset(core, url, token, size).await? {
                Resume::At(o) => offset = o,
                Resume::Done(v) => return Ok(v),
            }
        }
    }
}

pub async fn publish(ctx: &PublishCtx<'_>) -> AppResult<Outcome> {
    let core = ctx.core;
    let post = ctx.post;
    let settings = core.settings().publishing;
    let token = access_token(core, ctx.account).await?;
    let o = &post.options;
    let privacy = o["privacy"].as_str().unwrap_or(&settings.youtube_privacy).to_string();
    let native = o["nativeSchedule"].as_i64() == Some(1) || o["nativeSchedule"].as_bool() == Some(true);
    let publish_at = (native && post.scheduled_at > now() + 120).then(|| rfc3339(post.scheduled_at));
    let vertical = ctx.format == "9:16";
    let mut tags = post.hashtags.clone();
    let shorts = o["shortsTag"].as_bool().unwrap_or(settings.youtube_shorts_tag) && vertical && ctx.duration <= 180.0;
    if shorts && !tags.iter().any(|t| t.eq_ignore_ascii_case("#shorts")) {
        tags.push("#Shorts".into());
    }
    let title_src = if post.title.trim().is_empty() { &post.caption } else { &post.title };
    let title = clip(&sanitize(title_src.trim(), 400), 100);
    if title.trim().is_empty() {
        bail!("YouTube : le titre est obligatoire.");
    }
    let description = sanitize(&caption_with_tags(&post.caption, &tags, 15, 5000), 4900);
    let mut status = json!({
        "privacyStatus": if publish_at.is_some() { "private" } else { privacy.as_str() },
        "selfDeclaredMadeForKids": o["madeForKids"].as_bool().unwrap_or(settings.made_for_kids),
        "containsSyntheticMedia": o["aiDisclosure"].as_bool().unwrap_or(settings.ai_disclosure),
        "embeddable": true,
    });
    if let Some(at) = &publish_at {
        status["publishAt"] = json!(at);
    }
    let body = json!({
        "snippet": {
            "title": title,
            "description": description,
            "tags": keywords(&post.hashtags),
            "categoryId": o["categoryId"].as_str().unwrap_or(&settings.youtube_category_id),
        },
        "status": status,
    });
    ctx.progress.report(0.01, "Création de l'envoi YouTube...");
    let resp = core
        .http
        .post(UPLOAD_URL)
        .bearer_auth(&token)
        .header("X-Upload-Content-Length", ctx.size)
        .header("X-Upload-Content-Type", "video/mp4")
        .json(&body)
        .send()
        .await?;
    if !resp.status().is_success() {
        let s = resp.status().as_u16();
        let b = resp.text().await.unwrap_or_default();
        if s == 401 {
            return Err(auth_expired(core, ctx.account, "jeton refusé"));
        }
        bail!("YouTube (création de l'envoi) : {}", explain(s, &b));
    }
    let upload_url = resp
        .headers()
        .get(LOCATION)
        .and_then(|h| h.to_str().ok())
        .map(String::from)
        .ok_or_else(|| AppError::Msg("YouTube : adresse d'envoi manquante dans la réponse".into()))?;
    let video = upload(ctx, &upload_url, &token).await?;
    let id = video["id"].as_str().unwrap_or_default().to_string();
    if id.is_empty() {
        bail!("YouTube : réponse inattendue après l'envoi ({})", crate::util::truncate(&video.to_string(), 300));
    }
    if video["status"]["uploadStatus"].as_str() == Some("rejected") {
        let reason = video["status"]["rejectionReason"].as_str().unwrap_or("inconnue");
        bail!("YouTube a refusé la vidéo (raison : {reason}).");
    }
    let url = if shorts { format!("https://www.youtube.com/shorts/{id}") } else { format!("https://youtu.be/{id}") };
    let final_privacy = video["status"]["privacyStatus"].as_str().unwrap_or("");
    let note = if publish_at.is_none() && privacy != "private" && final_privacy == "private" {
        Some("YouTube a gardé la vidéo en privé : les projets Google Cloud non vérifiés ne peuvent publier qu'en privé tant que l'audit de l'API n'est pas validé.".to_string())
    } else {
        None
    };
    Ok(Outcome {
        status: if publish_at.is_some() { "platform_scheduled" } else { "published" },
        external_id: Some(id),
        external_url: Some(url),
        note,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn helpers() {
        assert_eq!(rfc3339(0), "1970-01-01T00:00:00.000Z");
        assert_eq!(sanitize("a<b>c", 10), "abc");
        assert_eq!(sanitize("ééé", 4), "éé");
        assert_eq!(keywords(&["#ia".into(), "#".into(), "histoire".into()]), vec!["ia", "histoire"]);
    }
}
