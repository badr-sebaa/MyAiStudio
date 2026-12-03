//! Outils OAuth pour une application de bureau sans serveur :
//! - boucle locale (http://127.0.0.1:PORT) pour Google et TikTok, navigateur système ;
//! - fenêtre intégrée qui intercepte la redirection pour Meta (Facebook/Instagram).

use crate::bail;
use crate::error::{AppError, AppResult};
use crate::state::Core;
use base64::Engine;
use sha2::{Digest, Sha256};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::{WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_opener::OpenerExt;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

const CHARSET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-._~";

pub fn random_string(len: usize) -> String {
    (0..len)
        .map(|_| {
            let i = rand::random::<u32>() as usize % CHARSET.len();
            CHARSET[i] as char
        })
        .collect()
}

pub fn pkce_verifier() -> String {
    random_string(64)
}

/// PKCE standard (Google) : base64url(SHA-256).
pub fn challenge_b64url(verifier: &str) -> String {
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()))
}

/// PKCE version TikTok bureau : SHA-256 encodé en hexadécimal.
pub fn challenge_hex(verifier: &str) -> String {
    hex::encode(Sha256::digest(verifier.as_bytes()))
}

pub async fn bind_loopback() -> AppResult<(TcpListener, u16)> {
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let port = listener.local_addr()?.port();
    Ok((listener, port))
}

const PAGE_OK: &str = "<!doctype html><html lang=fr><meta charset=utf-8><title>MyIAStudio</title>\
<body style=\"font-family:system-ui;background:#0b0b12;color:#fff;display:grid;place-items:center;height:100vh;margin:0\">\
<div style=text-align:center><h1>Connexion réussie ✔</h1><p>Tu peux fermer cet onglet et revenir dans MyIAStudio.</p></div>";

const PAGE_ERR: &str = "<!doctype html><html lang=fr><meta charset=utf-8><title>MyIAStudio</title>\
<body style=\"font-family:system-ui;background:#0b0b12;color:#fff;display:grid;place-items:center;height:100vh;margin:0\">\
<div style=text-align:center><h1>Connexion refusée</h1><p>Retourne dans MyIAStudio pour voir le détail.</p></div>";

async fn respond(stream: &mut tokio::net::TcpStream, status: &str, body: &str) {
    let resp = format!(
        "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let _ = stream.write_all(resp.as_bytes()).await;
    let _ = stream.shutdown().await;
}

/// Attend la redirection OAuth sur la boucle locale et retourne le paramètre `code`.
pub async fn wait_for_code(listener: TcpListener, expected_state: &str, timeout: Duration) -> AppResult<String> {
    let fut = async {
        loop {
            let (mut stream, _) = listener.accept().await?;
            let mut buf = vec![0u8; 16 * 1024];
            let mut read = 0;
            loop {
                let n = stream.read(&mut buf[read..]).await?;
                if n == 0 {
                    break;
                }
                read += n;
                if buf[..read].windows(4).any(|w| w == b"\r\n\r\n") || read == buf.len() {
                    break;
                }
            }
            let req = String::from_utf8_lossy(&buf[..read]).to_string();
            let path = req.lines().next().and_then(|l| l.split_whitespace().nth(1)).unwrap_or("/").to_string();
            let url = url::Url::parse(&format!("http://127.0.0.1{path}")).map_err(|e| AppError::Msg(e.to_string()))?;
            let get = |k: &str| url.query_pairs().find(|(kk, _)| kk == k).map(|(_, v)| v.to_string());
            if let Some(err) = get("error") {
                respond(&mut stream, "200 OK", PAGE_ERR).await;
                let desc = get("error_description").unwrap_or_default();
                return Err(AppError::Msg(format!("Autorisation refusée : {err} {desc}")));
            }
            match (get("code"), get("state")) {
                (Some(code), Some(state)) if state == expected_state => {
                    respond(&mut stream, "200 OK", PAGE_OK).await;
                    return Ok::<String, AppError>(code);
                }
                (Some(_), _) => {
                    respond(&mut stream, "400 Bad Request", PAGE_ERR).await;
                    return Err(AppError::Msg("Réponse OAuth invalide (state différent)".into()));
                }
                _ => respond(&mut stream, "404 Not Found", "").await,
            }
        }
    };
    match tokio::time::timeout(timeout, fut).await {
        Ok(r) => r,
        Err(_) => bail!("Délai de connexion dépassé : recommence et valide l'autorisation dans le navigateur."),
    }
}

pub fn open_browser(core: &Core, url: &str) -> AppResult<()> {
    core.app
        .opener()
        .open_url(url, None::<&str>)
        .map_err(|e| AppError::Msg(format!("Impossible d'ouvrir le navigateur : {e}")))
}

/// Ouvre une fenêtre de connexion intégrée et retourne l'URL de redirection finale
/// (sans jamais la charger). Utilisé pour Facebook Login, qui documente ce mode pour le bureau.
pub async fn embedded_login(core: &Core, auth_url: &str, redirect_prefix: &str, title: &str) -> AppResult<url::Url> {
    let (tx, rx) = tokio::sync::oneshot::channel::<Result<url::Url, String>>();
    let tx = Arc::new(Mutex::new(Some(tx)));
    let prefix = redirect_prefix.to_string();
    let tx_nav = tx.clone();
    let parsed: url::Url = auth_url.parse().map_err(|e: url::ParseError| AppError::Msg(e.to_string()))?;
    let label = format!("oauth-{}", random_string(8).replace(['.', '~', '-'], "x"));
    let window = WebviewWindowBuilder::new(&core.app, &label, WebviewUrl::External(parsed))
        .title(title)
        .inner_size(560.0, 760.0)
        .center()
        .on_navigation(move |url| {
            if url.as_str().starts_with(&prefix) {
                if let Ok(mut guard) = tx_nav.lock() {
                    if let Some(sender) = guard.take() {
                        let _ = sender.send(Ok(url.clone()));
                    }
                }
                return false;
            }
            true
        })
        .build()?;
    let tx_close = tx.clone();
    window.on_window_event(move |e| {
        if let tauri::WindowEvent::Destroyed = e {
            if let Ok(mut guard) = tx_close.lock() {
                if let Some(sender) = guard.take() {
                    let _ = sender.send(Err("Fenêtre de connexion fermée".into()));
                }
            }
        }
    });
    let result = tokio::time::timeout(Duration::from_secs(600), rx).await;
    let _ = window.close();
    match result {
        Ok(Ok(Ok(url))) => Ok(url),
        Ok(Ok(Err(e))) => bail!("{e}"),
        _ => bail!("Délai de connexion dépassé"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pkce_rfc7636_vector() {
        // Vecteur de test de la RFC 7636.
        let v = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
        assert_eq!(challenge_b64url(v), "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM");
        assert_eq!(challenge_hex(v).len(), 64);
        assert_eq!(pkce_verifier().len(), 64);
    }

    #[tokio::test]
    async fn loopback_receives_code() {
        let (listener, port) = bind_loopback().await.unwrap();
        let waiter = tokio::spawn(async move { wait_for_code(listener, "xyz", Duration::from_secs(5)).await });
        let mut s = tokio::net::TcpStream::connect(("127.0.0.1", port)).await.unwrap();
        s.write_all(b"GET /callback/?code=abc123&state=xyz HTTP/1.1\r\nHost: x\r\n\r\n").await.unwrap();
        let mut resp = String::new();
        let _ = s.read_to_string(&mut resp).await;
        assert!(resp.contains("200 OK"));
        assert_eq!(waiter.await.unwrap().unwrap(), "abc123");
    }
}
