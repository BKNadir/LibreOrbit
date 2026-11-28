//! The chat server against OpenOrbit's `chat.py` (`tests/fixtures/chat.json`, written by
//! `tools/chat_diff/gen_fixture.py`): two clients, the handshake, the registrations, the authentication, a room
//! message and a whisper, as normalized frames.

use lo_chat::{
    HANDSHAKE, P_INTRO, P_JSON, P_PING, T_INIT, T_MESSAGE, T_REGISTER, client_frame, start,
};
use serde_json::{Map, Value, json};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

struct Client {
    sock: TcpStream,
    ep: String,
}

impl Client {
    async fn send(&mut self, o: Map<String, Value>, handshake: bool) {
        let data = client_frame(&o);
        if handshake {
            self.sock.write_all(&HANDSHAKE).await.unwrap();
        }
        self.sock.write_all(&data).await.unwrap();
    }

    async fn read_frame(&mut self) -> Option<Value> {
        let mut head = [0u8; 5];
        self.sock.read_exact(&mut head).await.ok()?;
        let n = i32::from_be_bytes(head[1..5].try_into().unwrap()) as usize;
        let mut body = vec![0u8; n];
        self.sock.read_exact(&mut body).await.ok()?;
        if head[0] == P_JSON {
            serde_json::from_slice(&body).ok()
        } else {
            Some(Value::Null)
        }
    }

    /// The frames that arrived within the wait (the introduction and the pings left out).
    async fn drain(&mut self) -> Vec<Value> {
        let mut out = Vec::new();
        loop {
            match tokio::time::timeout(Duration::from_millis(300), self.read_frame()).await {
                Ok(Some(Value::Null)) | Err(_) => break,
                Ok(Some(v)) => out.push(v),
                Ok(None) => break,
            }
        }
        out
    }
}

async fn connect(port: u16) -> Client {
    let mut c = Client {
        sock: TcpStream::connect(("127.0.0.1", port)).await.unwrap(),
        ep: String::new(),
    };
    // the introduction
    let mut head = [0u8; 5];
    c.sock.read_exact(&mut head).await.unwrap();
    let n = i32::from_be_bytes(head[1..5].try_into().unwrap()) as usize;
    let mut body = vec![0u8; n];
    c.sock.read_exact(&mut body).await.unwrap();
    assert_eq!(head[0], P_INTRO);
    let mut o = Map::new();
    o.insert("t".into(), json!(T_INIT));
    o.insert("requestId".into(), json!(1));
    c.send(o, true).await;
    let v = c.read_frame().await.expect("init");
    c.ep = v["endpointObject"]["endpoint"]
        .as_str()
        .expect("endpoint")
        .to_string();
    c
}

fn register(path: &str, rid: i64) -> Map<String, Value> {
    let mut o = Map::new();
    o.insert("t".into(), json!(T_REGISTER));
    o.insert("path".into(), json!(path));
    o.insert("handlerType".into(), json!("Message"));
    o.insert("requestId".into(), json!(rid));
    o
}

fn norm(v: &Value, eps: &[&str]) -> Value {
    match v {
        Value::String(s) => {
            let mut out = s.clone();
            for ep in eps {
                out = out.replace(ep, "EP");
            }
            Value::String(out)
        }
        Value::Array(a) => Value::Array(a.iter().map(|x| norm(x, eps)).collect()),
        Value::Object(o) => Value::Object(
            o.iter()
                .map(|(k, x)| {
                    if k == "sentAt" {
                        (k.clone(), json!("0"))
                    } else {
                        (k.clone(), norm(x, eps))
                    }
                })
                .collect(),
        ),
        other => other.clone(),
    }
}

fn msgs_json(msgs: &[Value], eps: &[&str]) -> Value {
    Value::Array(msgs.iter().map(|m| norm(m, eps)).collect())
}

#[tokio::test]
async fn same_as_openorbit() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap();
    let fx: Value = serde_json::from_str(
        &std::fs::read_to_string(root.join("crates/lo-chat/tests/fixtures/chat.json"))
            .expect("fixture"),
    )
    .expect("json");
    let log: Arc<dyn Fn(&str) + Send + Sync> = Arc::new(|_s: &str| {});
    let (port, chat) = start("127.0.0.1", 0, log, None).await.expect("listen");
    let ua = json!({"userId": "Alice", "id": "1", "globalId": "1", "role": "chatter",
                    "clanTag": "", "factionId": "1", "instanceId": "1"});
    let ub = json!({"userId": "Bob", "id": "2", "globalId": "2", "role": "chatter",
                    "clanTag": "", "factionId": "1", "instanceId": "1"});
    let rooms = vec![(
        "global".to_string(),
        "global".to_string(),
        "local".to_string(),
    )];
    let mut a = connect(port).await;
    let mut b = connect(port).await;
    let (epa, epb) = (a.ep.clone(), b.ep.clone());
    let eps = [epa.as_str(), epb.as_str()];
    let steps = fx["steps"].as_array().unwrap();
    // register
    a.send(
        register(&format!("/endpoint/{epa}/serverStatus/"), 2),
        false,
    )
    .await;
    b.send(
        register(&format!("/endpoint/{epb}/serverStatus/"), 2),
        false,
    )
    .await;
    a.send(register("/whisper/1_Alice/", 4), false).await;
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(
        msgs_json(&a.drain().await, &eps),
        steps[0]["a"],
        "register a"
    );
    assert_eq!(
        msgs_json(&b.drain().await, &eps),
        steps[0]["b"],
        "register b"
    );
    assert!(chat.authenticate(&epa, &ua, &rooms, None).await);
    assert_eq!(msgs_json(&a.drain().await, &eps), steps[1]["a"], "auth a");
    assert!(chat.authenticate(&epb, &ub, &rooms, None).await);
    assert_eq!(msgs_json(&a.drain().await, &eps), steps[2]["a"], "auth b a");
    assert_eq!(msgs_json(&b.drain().await, &eps), steps[2]["b"], "auth b b");
    // the room, joined by the authentication
    a.send(register("/room/global/local/", 3), false).await;
    b.send(register("/room/global/local/", 3), false).await;
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(msgs_json(&a.drain().await, &eps), steps[3]["a"], "rooms a");
    assert_eq!(msgs_json(&b.drain().await, &eps), steps[3]["b"], "rooms b");
    // a room message
    let mut o = Map::new();
    o.insert("t".into(), json!(T_MESSAGE));
    o.insert("path".into(), json!("/room/global/local/"));
    o.insert("data".into(), json!({"msg": "hello"}));
    o.insert("requestId".into(), json!(10));
    a.send(o, false).await;
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(
        msgs_json(&a.drain().await, &eps),
        steps[4]["a"],
        "message a"
    );
    assert_eq!(
        msgs_json(&b.drain().await, &eps),
        steps[4]["b"],
        "message b"
    );
    // a whisper
    let mut o = Map::new();
    o.insert("t".into(), json!(T_MESSAGE));
    o.insert("path".into(), json!("/whisper/1_Alice/"));
    o.insert("data".into(), json!({"msg": "psst"}));
    o.insert("requestId".into(), json!(11));
    b.send(o, false).await;
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(
        msgs_json(&a.drain().await, &eps),
        steps[5]["a"],
        "whisper a"
    );
    assert_eq!(
        msgs_json(&b.drain().await, &eps),
        steps[5]["b"],
        "whisper b"
    );
    let _ = (P_PING,);
}
