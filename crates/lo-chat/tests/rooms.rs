//! Rooms and messages over real sockets: two players join the global room, one sends, both receive; the system
//! announcement reaches them too (`chat.py`'s relay and announcement).

use lo_chat::{HANDSHAKE, T_INIT, T_REGISTER, client_frame, start};
use serde_json::{Map, Value, json};
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

struct Client {
    sock: TcpStream,
    ep: String,
}

impl Client {
    async fn send(&mut self, o: Map<String, Value>) {
        let data = client_frame(&o);
        self.sock.write_all(&data).await.unwrap();
    }

    async fn read(&mut self) -> Value {
        loop {
            let mut head = [0u8; 5];
            tokio::time::timeout(Duration::from_secs(3), self.sock.read_exact(&mut head))
                .await
                .expect("a frame")
                .unwrap();
            let n = i32::from_be_bytes(head[1..5].try_into().unwrap()) as usize;
            let mut body = vec![0u8; n];
            tokio::time::timeout(Duration::from_secs(3), self.sock.read_exact(&mut body))
                .await
                .expect("a frame body")
                .unwrap();
            if head[0] == lo_chat::P_JSON {
                return serde_json::from_slice(&body).unwrap_or(Value::Null);
            }
        }
    }

    async fn till(&mut self, path_ends: &str) -> Value {
        for _ in 0..20 {
            let v = self.read().await;
            if v["path"].as_str().is_some_and(|p| p.ends_with(path_ends)) {
                return v;
            }
        }
        Value::Null
    }
}

async fn connect(port: u16) -> Client {
    let mut sock = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
    let mut head = [0u8; 5];
    sock.read_exact(&mut head).await.unwrap();
    let n = i32::from_be_bytes(head[1..5].try_into().unwrap()) as usize;
    let mut body = vec![0u8; n];
    sock.read_exact(&mut body).await.unwrap();
    let mut o = Map::new();
    o.insert("t".into(), json!(T_INIT));
    o.insert("requestId".into(), json!(1));
    let mut data = HANDSHAKE.to_vec();
    data.extend(client_frame(&o));
    sock.write_all(&data).await.unwrap();
    let mut c = Client {
        sock,
        ep: String::new(),
    };
    let v = c.read().await;
    c.ep = match v["endpointObject"]["endpoint"].as_str() {
        Some(e) => e.to_string(),
        None => panic!("init answer: {v}"),
    };
    c
}

#[tokio::test]
async fn two_players_talk_in_the_global_room() {
    let log: Arc<dyn Fn(&str) + Send + Sync> = Arc::new(|s: &str| eprintln!("LOG {s}"));
    let (port, chat) = start("127.0.0.1", 0, log).await.expect("listen");
    let mut a = connect(port).await;
    let mut b = connect(port).await;
    let ua = json!({"userId": "Alice", "id": "1", "globalId": "1", "role": "chatter", "clanTag": "", "factionId": "1", "instanceId": "1"});
    let ub = json!({"userId": "Bob", "id": "2", "globalId": "2", "role": "chatter", "clanTag": "", "factionId": "1", "instanceId": "1"});
    let rooms = vec![
        (
            "global".to_string(),
            "global".to_string(),
            "local".to_string(),
        ),
        (
            "faction".to_string(),
            "faction".to_string(),
            "1".to_string(),
        ),
    ];
    assert!(chat.authenticate(&a.ep, &ua, &rooms, None).await);
    assert!(chat.authenticate(&b.ep, &ub, &rooms, None).await);
    a.till("serverStatus/").await;
    b.till("serverStatus/").await;
    // the room handler, then a message
    let mut o = Map::new();
    o.insert("t".into(), json!(T_REGISTER));
    o.insert("path".into(), json!("/room/global/local/"));
    o.insert("handlerType".into(), json!("Message"));
    o.insert("requestId".into(), json!(2));
    a.send(o.clone()).await;
    b.send(o).await;
    // the server registers the handlers in order: let it before talking
    tokio::time::sleep(Duration::from_millis(300)).await;
    let mut o = Map::new();
    o.insert("t".into(), json!(8));
    o.insert("path".into(), json!("/room/global/local/"));
    o.insert("data".into(), json!({"msg": "hello"}));
    a.send(o).await;
    let got_a = a.till("/room/global/local/").await;
    let got_b = b.till("/room/global/local/").await;
    assert_eq!(got_a["data"]["msg"], "hello", "{got_a}");
    assert_eq!(got_b["data"]["msg"], "hello", "{got_b}");
    assert_eq!(got_b["endpointObject"]["data"]["userId"], "Alice");
    // the announcement
    chat.announcement("welcome|", "global", Some("1")).await;
    let sys = a.till("/room/global/local/").await;
    assert_eq!(sys["endpointObject"]["data"]["role"], "system", "{sys}");
}
