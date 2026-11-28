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
    /// The save folder (`OO_SAVE_DIR`, otherwise `<root>/save`) and the installation root.
    save: Arc<PathBuf>,
    root: Arc<PathBuf>,
    /// The real port, once bound (`/api/about`).
    port: Arc<std::sync::atomic::AtomicU16>,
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
        let front = front.into();
        let root = std::env::var_os("LO_ROOT")
            .map(PathBuf::from)
            .or_else(|| front.parent().and_then(|p| p.parent()).map(PathBuf::from))
            .unwrap_or_else(|| front.clone());
        let save = std::env::var_os("OO_SAVE_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| root.join("save"));
        Panel {
            front: Arc::new(front),
            save: Arc::new(save),
            root: Arc::new(root),
            port: Arc::new(std::sync::atomic::AtomicU16::new(0)),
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
            if path == "/api/panel_settings" {
                return reply(
                    StatusCode::OK,
                    "application/json; charset=utf-8",
                    serde_json::to_vec(&panel_settings(&self.save)).unwrap_or_default(),
                );
            }
            if path == "/api/about" {
                return reply(
                    StatusCode::OK,
                    "application/json; charset=utf-8",
                    serde_json::to_vec(&about(self)).unwrap_or_default(),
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

/// `config.DEFAULTS` (`panel.py`'s `config.py`).
fn defaults() -> serde_json::Map<String, serde_json::Value> {
    let v = serde_json::json!({
        "lang": null, "setup_done": false, "active_save": null, "client_folder": null,
        "window_mode": "windowed", "width": 1440, "height": 900, "monitor": 0,
        "extra_args": "", "backup_on_launch": true, "backup_count": 10,
        "backup_interval_min": 30, "when_client_closes": "close", "rotate_logs": true,
        "when_window_closes": "wait", "update": "auto", "fast_download": false,
        "friend_password": "", "friend_max": 4, "friend_world": "",
        "friend_last_address": "", "multi_client": true, "multi_client_max": 3,
        "runner": "auto", "runner_path": "", "wine_prefix": "", "discord_rp": true,
        "rp_pilot": false, "rp_clan": true, "rp_ship": true, "rp_level": true,
        "rp_map": true, "rp_state": true, "rp_company": true, "rp_duration": true,
        "rp_group": true, "rp_buttons": true, "rp_in_panel": true
    });
    v.as_object().cloned().unwrap_or_default()
}

/// `config.clean`: a value of the panel settings.
fn clean(key: &str, v: &serde_json::Value) -> serde_json::Value {
    const LANGS: [&str; 8] = ["tr", "en", "de", "es", "fr", "pl", "pt", "ru"];
    const LIMITS: [(&str, i64, i64); 7] = [
        ("width", 640, 7680),
        ("height", 480, 4320),
        ("monitor", 0, 8),
        ("backup_count", 1, 200),
        ("backup_interval_min", 0, 600),
        ("friend_max", 1, 16),
        ("multi_client_max", 1, 8),
    ];
    let choices = |k: &str| -> Option<&'static [&'static str]> {
        Some(match k {
            "window_mode" => &["windowed", "fullscreen", "borderless"],
            "when_client_closes" => &["close", "on"],
            "when_window_closes" => &["wait", "close"],
            "update" => &["auto", "notify", "off"],
            "runner" => &["auto", "engine", "wine", "proton", "special"],
            _ => return None,
        })
    };
    if key == "lang" {
        return match v.as_str() {
            Some(s) if LANGS.contains(&s) => v.clone(),
            _ => serde_json::Value::Null,
        };
    }
    if let Some(list) = choices(key) {
        return match v.as_str() {
            Some(s) if list.contains(&s) => v.clone(),
            _ => v.clone(),
        };
    }
    if key == "active_save" || key == "client_folder" {
        return match v.as_str() {
            Some(s) if !s.is_empty() => v.clone(),
            _ => serde_json::Value::Null,
        };
    }
    let default = defaults()
        .get(key)
        .cloned()
        .unwrap_or(serde_json::Value::Null);
    match default {
        serde_json::Value::Bool(_) => serde_json::json!(match v {
            serde_json::Value::Bool(b) => *b,
            serde_json::Value::Number(n) => n.as_f64().unwrap_or(0.0) != 0.0,
            serde_json::Value::String(s) => !s.is_empty(),
            _ => false,
        }),
        serde_json::Value::Number(_) => {
            let n = v
                .as_i64()
                .or_else(|| v.as_str().and_then(|s| s.parse().ok()))
                .unwrap_or_else(|| default.as_i64().unwrap_or(0));
            let (lo, hi) = LIMITS
                .iter()
                .find(|(k, _, _)| *k == key)
                .map(|(_, a, b)| (*a, *b))
                .unwrap_or((n, n));
            serde_json::json!(hi.min(lo.max(n)))
        }
        serde_json::Value::String(_) => serde_json::json!(match v {
            serde_json::Value::String(s) => s.clone(),
            serde_json::Value::Null => String::new(),
            other => other.to_string(),
        }),
        _ => v.clone(),
    }
}

/// `config.PanelConfig.all`: the defaults and the save's `panel.json`.
fn panel_settings(save: &Path) -> serde_json::Value {
    let file = std::fs::read_to_string(save.join("panel.json"))
        .ok()
        .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
        .unwrap_or(serde_json::Value::Null);
    let file = file.as_object().cloned().unwrap_or_default();
    let out: serde_json::Map<String, serde_json::Value> = defaults()
        .iter()
        .map(|(k, d)| {
            let v = file.get(k).unwrap_or(d);
            (k.clone(), clean(k, v))
        })
        .collect();
    serde_json::Value::Object(out)
}

/// `h_get('/api/about')`: this installation's paths and version.
fn about(p: &Panel) -> serde_json::Value {
    let s = |v: &serde_json::Value| v.as_str().unwrap_or("").to_string();
    let cfg = panel_settings(&p.save);
    let lang = {
        let l = s(cfg.get("lang").unwrap_or(&serde_json::Value::Null));
        if l.is_empty() { "tr".to_string() } else { l }
    };
    serde_json::json!({
        "version": VERSION,
        "python": format!("rust {}", env!("CARGO_PKG_VERSION")),
        "root": p.root.display().to_string(),
        "server": p.root.display().to_string(),
        "saves": p.save.display().to_string(),
        "logs": std::env::var("OO_LOG_DIR").unwrap_or_else(|_| p.root.join("logs").display().to_string()),
        "settings": p.save.join("settings.json").display().to_string(),
        "panel": p.save.join("panel.json").display().to_string(),
        "port": p.port.load(std::sync::atomic::Ordering::SeqCst),
        "lang": lang,
        "discord": "https://discord.com/invite/openorbit",
        "old_shortcut": false,
    })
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
    panel.port.store(real, std::sync::atomic::Ordering::SeqCst);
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
