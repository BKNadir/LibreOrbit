//! The admin panel's web server (`panel.py`, first part): it serves the panel's interface from the local copy of
//! OpenOrbit's front (`frontend/openorbit/`) and answers `/api/ping`. The rest of the panel's API (the 148 endpoints)
//! comes next; an unknown `/api/...` path answers 404 so the interface can report it.

use bytes::Bytes;
use http_body_util::Full;
use hyper::body::Incoming;
use hyper::header::CONTENT_TYPE;
use hyper::service::service_fn;
use hyper::{Method, Request, Response, StatusCode};
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;

/// The panel's port (`panel.py`'s `PORT`).
pub const PORT: u16 = 8077;
/// The panel's version (`panel.py`'s `VERSION`).
pub const VERSION: &str = "1.0";

#[derive(Clone)]
pub struct Panel {
    front: Arc<PathBuf>,
    /// The page's token (`panel.py`'s `TOKEN`), put into `index.html` in place of `{{BELIRTEC}}`.
    token: Arc<String>,
}

fn mime(path: &Path) -> &'static str {
    match path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
        .as_str()
    {
        "html" | "htm" => "text/html; charset=utf-8",
        "js" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "json" => "application/json; charset=utf-8",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "webp" => "image/webp",
        "ico" => "image/x-icon",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "woff" => "font/woff",
        "woff2" => "font/woff2",
        "ttf" => "font/ttf",
        _ => "application/octet-stream",
    }
}

/// A request path -> the file under the front folder, or `None` for a path that climbs out of it.
fn safe_path(front: &Path, url: &str) -> Option<PathBuf> {
    let rel = url.split('?').next().unwrap_or("").trim_start_matches('/');
    let rel = if rel.is_empty() { "index.html" } else { rel };
    let p = Path::new(rel);
    if p.components().any(|c| !matches!(c, Component::Normal(_))) {
        return None;
    }
    Some(front.join(p))
}

impl Panel {
    pub fn new(front: impl Into<PathBuf>) -> Panel {
        let mut bytes = [0u8; 16];
        if getrandom::getrandom(&mut bytes).is_err() {
            // no system randomness: the time and the process id still make a token no other page knows
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0);
            bytes.copy_from_slice(&now.to_le_bytes()[..16]);
        }
        let token = bytes.iter().map(|b| format!("{b:02x}")).collect();
        Panel {
            front: Arc::new(front.into()),
            token: Arc::new(token),
        }
    }

    async fn handle(&self, req: Request<Incoming>) -> Response<Full<Bytes>> {
        let path = req.uri().path().to_string();
        let reply = |status: StatusCode, ctype: &str, body: Vec<u8>| {
            Response::builder()
                .status(status)
                .header(CONTENT_TYPE, ctype)
                .header("Cache-Control", "no-store")
                .header("Connection", "close")
                .body(Full::new(Bytes::from(body)))
                .unwrap_or_else(|_| Response::new(Full::new(Bytes::new())))
        };
        if req.method() != Method::GET && req.method() != Method::HEAD {
            return reply(StatusCode::METHOD_NOT_ALLOWED, "text/plain", Vec::new());
        }
        if path == "/api/ping" {
            // panel.py: {'panel': 'darkorbit', 'version': VERSION, 'pid': os.getpid()}
            let body = serde_json::json!({
                "panel": "darkorbit",
                "version": VERSION,
                "pid": std::process::id(),
            });
            return reply(
                StatusCode::OK,
                "application/json; charset=utf-8",
                body.to_string().into_bytes(),
            );
        }
        if path.starts_with("/api/") {
            // panel.py: every API request carries the page's token
            let token_ok = req
                .headers()
                .get("x-panel-token")
                .and_then(|v| v.to_str().ok())
                == Some(self.token.as_str());
            if !token_ok {
                return reply(
                    StatusCode::FORBIDDEN,
                    "application/json; charset=utf-8",
                    serde_json::json!({"error": "Invalid token: reopen the panel."})
                        .to_string()
                        .into_bytes(),
                );
            }
            if path == "/api/languages" {
                return reply(
                    StatusCode::OK,
                    "application/json; charset=utf-8",
                    serde_json::to_vec(&languages(&self.front)).unwrap_or_default(),
                );
            }
            // the endpoint is not ported yet: the interface sees a 404 instead of an empty answer
            return reply(
                StatusCode::NOT_FOUND,
                "application/json; charset=utf-8",
                br#"{"error":"not ported"}"#.to_vec(),
            );
        }
        let Some(file) = safe_path(&self.front, &path) else {
            return reply(StatusCode::NOT_FOUND, "text/plain", Vec::new());
        };
        match std::fs::read(&file) {
            Ok(mut body) => {
                if file.file_name().and_then(|n| n.to_str()) == Some("index.html") {
                    body = replace_token(&body, &self.token);
                }
                reply(StatusCode::OK, mime(&file), body)
            }
            Err(_) => reply(StatusCode::NOT_FOUND, "text/plain", Vec::new()),
        }
    }
}

/// The page's token in place of `{{BELIRTEC}}`.
fn replace_token(body: &[u8], token: &str) -> Vec<u8> {
    const MARK: &[u8] = b"{{BELIRTEC}}";
    let mut out = Vec::with_capacity(body.len() + token.len());
    let mut i = 0;
    while i < body.len() {
        if body[i..].starts_with(MARK) {
            out.extend_from_slice(token.as_bytes());
            i += MARK.len();
        } else {
            out.push(body[i]);
            i += 1;
        }
    }
    out
}

/// `lang.entries`: the UI's language choice, with the share of translated texts.
fn languages(front: &Path) -> serde_json::Value {
    const LANGS: [(&str, &str, &str); 8] = [
        ("tr", "Türkçe", "tr-TR"),
        ("en", "English", "en-US"),
        ("de", "Deutsch", "de-DE"),
        ("es", "Español", "es-ES"),
        ("fr", "Français", "fr-FR"),
        ("pl", "Polski", "pl-PL"),
        ("pt", "Português (Brasil)", "pt-BR"),
        ("ru", "Русский", "ru-RU"),
    ];
    let count = |code: &str| -> usize {
        std::fs::read_to_string(front.join(format!("{code}.json")))
            .ok()
            .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
            .and_then(|v| v.as_object().map(serde_json::Map::len))
            .unwrap_or(0)
    };
    let full = count("tr").max(1);
    let rows: Vec<serde_json::Value> = LANGS
        .iter()
        .map(|(code, name, local)| {
            let coverage = if *code == "tr" || *code == "en" {
                100
            } else {
                ((100.0 * count(code) as f64 / full as f64).round_ties_even() as i64).min(100)
            };
            serde_json::json!({"code": code, "name": name, "local": local, "coverage": coverage})
        })
        .collect();
    serde_json::json!({"languages": rows})
}

/// Starts the panel on `127.0.0.1:port` (0 chooses the port) -> the real port.
pub async fn start(front: impl Into<PathBuf>, port: u16) -> Option<u16> {
    use hyper::server::conn::http1;
    use hyper_util::rt::TokioIo as Io;
    let panel = Arc::new(Panel::new(front));
    let listener = match tokio::net::TcpListener::bind(("127.0.0.1", port)).await {
        Ok(l) => l,
        Err(_) => return None,
    };
    let real = listener.local_addr().ok().map(|a| a.port()).unwrap_or(port);
    tokio::spawn(async move {
        loop {
            let Ok((stream, _)) = listener.accept().await else {
                continue;
            };
            let p = panel.clone();
            tokio::spawn(async move {
                let svc = service_fn(move |req| {
                    let p = p.clone();
                    async move { Ok::<_, std::convert::Infallible>(p.handle(req).await) }
                });
                let _ = http1::Builder::new()
                    .serve_connection(Io::new(stream), svc)
                    .await;
            });
        }
    });
    Some(real)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn static_paths_stay_in_the_front_folder() {
        let front = Path::new("front");
        assert_eq!(safe_path(front, "/"), Some(front.join("index.html")));
        assert_eq!(
            safe_path(front, "/images/a.webp"),
            Some(front.join("images/a.webp"))
        );
        assert_eq!(safe_path(front, "/../secret"), None);
        assert_eq!(safe_path(front, "/a/../../b"), None);
    }

    #[test]
    fn mime_types_follow_the_extension() {
        assert_eq!(mime(Path::new("x.js")), "text/javascript; charset=utf-8");
        assert_eq!(mime(Path::new("x.css")), "text/css; charset=utf-8");
        assert_eq!(mime(Path::new("x.json")), "application/json; charset=utf-8");
        assert_eq!(mime(Path::new("x.webp")), "image/webp");
        assert_eq!(mime(Path::new("x.bin")), "application/octet-stream");
    }
}
