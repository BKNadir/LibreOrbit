//! The chat handshake over a real socket: the introduction, the client's `InitConnector` and its answer
//! (`chat.py`'s flow for a connection that is not logged in yet).

use lo_chat::{HANDSHAKE, P_INTRO, P_JSON, T_INIT, client_frame, start};
use serde_json::{Map, Value, json};
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

async fn read_frame(s: &mut TcpStream) -> (u8, Value) {
    let mut head = [0u8; 5];
    s.read_exact(&mut head).await.expect("frame head");
    let n = i32::from_be_bytes(head[1..5].try_into().unwrap()) as usize;
    let mut body = vec![0u8; n];
    s.read_exact(&mut body).await.expect("frame body");
    let v = serde_json::from_slice(&body).unwrap_or(Value::Null);
    (head[0], v)
}

#[tokio::test]
async fn the_client_gets_an_endpoint() {
    let log: Arc<dyn Fn(&str) + Send + Sync> = Arc::new(|_: &str| {});
    let (port, _chat) = start("127.0.0.1", 0, log, None).await.expect("listen");
    let mut s = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
    let mut head = [0u8; 5];
    s.read_exact(&mut head).await.expect("intro head");
    assert_eq!(head[0], P_INTRO);
    let n = i32::from_be_bytes(head[1..5].try_into().unwrap()) as usize;
    let mut body = vec![0u8; n];
    s.read_exact(&mut body).await.expect("intro body");
    let addr = String::from_utf8(body).expect("address");
    assert!(addr.contains(':'), "{addr:?}");

    let mut o = Map::new();
    o.insert("t".into(), json!(T_INIT));
    o.insert("requestId".into(), json!(1));
    let mut data = HANDSHAKE.to_vec();
    data.extend(client_frame(&o));
    s.write_all(&data).await.unwrap();

    let (kind, v) = read_frame(&mut s).await;
    assert_eq!(kind, P_JSON);
    assert_eq!(v["t"], T_INIT);
    assert_eq!(v["requestId"], 1);
    let ep = v["endpointObject"]["endpoint"].as_str().expect("endpoint");
    assert!(ep.starts_with("yerel_sohbet_"), "{ep}");
    assert_eq!(
        v["endpointObject"]["path"],
        json!(format!("/endpoint/{ep}/"))
    );
}
