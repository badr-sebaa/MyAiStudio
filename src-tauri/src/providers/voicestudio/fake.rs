//! Faux serveur VoiceStudio pour les tests (mêmes formes de réponse que la v0.5.10).

use std::sync::{Arc, Mutex};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

/// Requête reçue par le faux serveur.
#[derive(Debug, Clone)]
pub struct Seen {
    pub method: String,
    pub path: String,
    /// En-têtes, en minuscules.
    pub headers: String,
    pub body: Vec<u8>,
}

impl Seen {
    pub fn body_text(&self) -> String {
        String::from_utf8_lossy(&self.body).to_string()
    }
}

/// Réponse du faux serveur.
pub struct Reply {
    pub code: u16,
    pub content_type: &'static str,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl Reply {
    pub fn json(code: u16, body: impl Into<String>) -> Reply {
        Reply { code, content_type: "application/json", headers: vec![], body: body.into().into_bytes() }
    }

    pub fn bytes(content_type: &'static str, body: &[u8]) -> Reply {
        Reply { code: 200, content_type, headers: vec![], body: body.to_vec() }
    }

    /// Flux d'événements (Server-Sent Events), comme les suivis de tâches de VoiceStudio.
    pub fn sse(events: &[serde_json::Value]) -> Reply {
        let mut body = String::from(": keepalive\n\n");
        for e in events {
            body.push_str(&format!("data: {e}\n\n"));
        }
        Reply { code: 200, content_type: "text/event-stream", headers: vec![], body: body.into_bytes() }
    }

    /// Flux d'événements nommés (`event: x`), comme la transcription des doublages.
    pub fn sse_named(events: &[(&str, serde_json::Value)]) -> Reply {
        let mut body = String::from(": open\n\n");
        for (name, data) in events {
            body.push_str(&format!("event: {name}\ndata: {data}\n\n"));
        }
        Reply { code: 200, content_type: "text/event-stream", headers: vec![], body: body.into_bytes() }
    }

    pub fn header(mut self, name: &str, value: &str) -> Reply {
        self.headers.push((name.into(), value.into()));
        self
    }
}

pub type Handler = Arc<dyn Fn(&Seen) -> (u16, String) + Send + Sync>;
pub type RawHandler = Arc<dyn Fn(&Seen) -> Reply + Send + Sync>;

async fn read_request(sock: &mut tokio::net::TcpStream) -> Option<Seen> {
    let mut buf = Vec::new();
    let mut chunk = [0u8; 8192];
    let head_end = loop {
        let n = sock.read(&mut chunk).await.ok()?;
        if n == 0 {
            return None;
        }
        buf.extend_from_slice(&chunk[..n]);
        if let Some(p) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            break p + 4;
        }
    };
    let head = String::from_utf8_lossy(&buf[..head_end]).to_string();
    let mut lines = head.lines();
    let first: Vec<&str> = lines.next()?.split(' ').collect();
    let lower = head.to_lowercase();
    let len: usize = lower
        .lines()
        .find_map(|l| l.strip_prefix("content-length:").map(|v| v.trim().parse().unwrap_or(0)))
        .unwrap_or(0);
    let mut body = buf[head_end..].to_vec();
    while body.len() < len {
        let n = sock.read(&mut chunk).await.ok()?;
        if n == 0 {
            break;
        }
        body.extend_from_slice(&chunk[..n]);
    }
    Some(Seen { method: first[0].into(), path: first.get(1)?.to_string(), headers: lower, body })
}

/// Serveur qui répond en JSON.
pub async fn fake_server(handler: Handler) -> (String, Arc<Mutex<Vec<Seen>>>) {
    fake_server_raw(Arc::new(move |r: &Seen| {
        let (code, body) = handler(r);
        Reply::json(code, body)
    }))
    .await
}

/// Serveur aux réponses libres (audio, flux d'événements, en-têtes).
pub async fn fake_server_raw(handler: RawHandler) -> (String, Arc<Mutex<Vec<Seen>>>) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let seen: Arc<Mutex<Vec<Seen>>> = Arc::default();
    let log = seen.clone();
    tokio::spawn(async move {
        loop {
            let Ok((mut sock, _)) = listener.accept().await else { break };
            let handler = handler.clone();
            let log = log.clone();
            tokio::spawn(async move {
                if let Some(r) = read_request(&mut sock).await {
                    let reply = handler(&r);
                    log.lock().unwrap().push(r);
                    let mut head = format!(
                        "HTTP/1.1 {} X\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\n",
                        reply.code,
                        reply.content_type,
                        reply.body.len()
                    );
                    for (k, v) in &reply.headers {
                        head.push_str(&format!("{k}: {v}\r\n"));
                    }
                    head.push_str("\r\n");
                    let _ = sock.write_all(head.as_bytes()).await;
                    let _ = sock.write_all(&reply.body).await;
                }
            });
        }
    });
    (format!("http://{addr}"), seen)
}

pub fn test_client() -> reqwest::Client {
    reqwest::Client::builder().no_proxy().build().unwrap()
}
