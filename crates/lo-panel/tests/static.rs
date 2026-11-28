//! The panel serves the local copy of the front: the index page, a static file and `/api/ping`.

use std::io::{Read, Write};
use std::net::TcpStream;

fn get(port: u16, path: &str) -> (u16, String, Vec<u8>) {
    let mut s = TcpStream::connect(("127.0.0.1", port)).expect("connect");
    write!(
        s,
        "GET {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n"
    )
    .unwrap();
    let mut out = Vec::new();
    s.read_to_end(&mut out).unwrap();
    let head_end = out
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .expect("headers")
        + 4;
    let head = String::from_utf8_lossy(&out[..head_end]).to_string();
    let status: u16 = head
        .split(' ')
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    (status, head, out[head_end..].to_vec())
}

async fn blocking<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> T {
    tokio::task::spawn_blocking(f)
        .await
        .expect("blocking request")
}

#[tokio::test]
async fn serves_the_front_and_ping() {
    let dir = std::env::temp_dir().join(format!("lo_panel_test_{}", std::process::id()));
    std::fs::create_dir_all(dir.join("images")).unwrap();
    std::fs::write(dir.join("index.html"), b"<!doctype html><title>x</title>").unwrap();
    std::fs::write(dir.join("panel.js"), b"console.log(1);").unwrap();
    std::fs::write(dir.join("images/a.webp"), b"WEBP").unwrap();
    let port = lo_panel::start(dir.clone(), 0).await.expect("listen");

    let (status, head, body) = blocking(move || get(port, "/")).await;
    assert_eq!(status, 200, "{head}");
    assert!(head.contains("text/html"));
    assert_eq!(body, b"<!doctype html><title>x</title>");

    let (status, head, body) = blocking(move || get(port, "/panel.js")).await;
    assert_eq!(status, 200);
    assert!(head.contains("text/javascript"));
    assert_eq!(body, b"console.log(1);");

    let (status, head, body) = blocking(move || get(port, "/images/a.webp")).await;
    assert_eq!(status, 200);
    assert!(head.contains("image/webp"));
    assert_eq!(body, b"WEBP");

    let (status, head, body) = blocking(move || get(port, "/api/ping")).await;
    assert_eq!(status, 200, "{head}");
    let v: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(v["panel"], "darkorbit");
    assert_eq!(v["version"], "1.0");
    assert!(v["pid"].as_u64().is_some());

    let (status, _, _) = blocking(move || get(port, "/../Cargo.toml")).await;
    assert_eq!(status, 404);
}
