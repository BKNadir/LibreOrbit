//! The chat server (`chat.py`): the client's "AChat" over TCP 7771 — the APlay frame, the binary JSON, the
//! introduction, the Infinicast handshake (`InitConnector`), handler registration and the responses the client waits
//! for. The rooms, whispers and the authentication from the game server come next: until then a connection is
//! answered as if it were not logged in.

use serde_json::{Map, Value, json};
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::sync::Mutex;

pub const PORT: u16 = 7771;
pub const P_JSON: u8 = 0x50;
pub const P_BIN: u8 = 0x53;
pub const P_INTRO: u8 = 0x10;
pub const P_PING: u8 = 0x11;
pub const P_PONG: u8 = 0x12;
pub const T_REQUEST: i64 = 1;
pub const T_RESPONSE: i64 = 2;
pub const T_INIT: i64 = 3;
pub const T_MESSAGE: i64 = 8;
pub const T_REMOVE: i64 = 14;
pub const T_REGISTER: i64 = 15;
pub const T_LISTENING_LIST: i64 = 30;
pub const PING_SEC: u64 = 15;
/// The client's bytes at the start of a connection (protocol marker + version).
pub const HANDSHAKE: [u8; 2] = [b'*', 0x01];

// ---------------------------------------------------------------- binary JSON

fn put_text(out: &mut Vec<u8>, s: &str) {
    out.extend((s.len() as i32).to_be_bytes());
    out.extend(s.as_bytes());
}

fn value_bytes(v: &Value, out: &mut Vec<u8>) {
    match v {
        Value::Null => out.push(0),
        Value::Bool(b) => {
            out.push(1);
            out.push(if *b { 2 } else { 1 });
        }
        Value::Number(n) => {
            if let Some(i) = n.as_i64()
                && i32::try_from(i).is_ok()
            {
                out.push(3);
                out.extend((i as i32).to_be_bytes());
            } else {
                out.push(8);
                out.extend((n.as_f64().unwrap_or(0.0) as f32).to_be_bytes());
            }
        }
        Value::String(s) => {
            out.push(5);
            put_text(out, s);
        }
        Value::Array(a) => {
            out.push(2);
            out.extend((a.len() as i32).to_be_bytes());
            for x in a {
                value_bytes(x, out);
            }
        }
        Value::Object(o) => {
            out.push(4);
            object_bytes(o, out);
        }
    }
}

fn object_bytes(o: &Map<String, Value>, out: &mut Vec<u8>) {
    out.extend((o.len() as i32).to_be_bytes());
    for (k, v) in o {
        put_text(out, k);
        value_bytes(v, out);
    }
}

/// `write_object`: the client's binary JSON (`'S'` frames).
pub fn write_object(o: &Map<String, Value>) -> Vec<u8> {
    let mut out = Vec::new();
    object_bytes(o, &mut out);
    out
}

fn take_text(b: &[u8], i: &mut usize) -> Option<String> {
    let n = i32::from_be_bytes(b.get(*i..*i + 4)?.try_into().ok()?) as usize;
    *i += 4;
    let s = std::str::from_utf8(b.get(*i..*i + n)?).ok()?.to_string();
    *i += n;
    Some(s)
}

fn read_value(b: &[u8], i: &mut usize) -> Option<Value> {
    let t = *b.get(*i)?;
    *i += 1;
    Some(match t {
        0 => Value::Null,
        1 => {
            let v = *b.get(*i)? == 2;
            *i += 1;
            Value::Bool(v)
        }
        2 => {
            let n = i32::from_be_bytes(b.get(*i..*i + 4)?.try_into().ok()?) as usize;
            *i += 4;
            let mut a = Vec::with_capacity(n);
            for _ in 0..n {
                a.push(read_value(b, i)?);
            }
            Value::Array(a)
        }
        3 => {
            let v = i32::from_be_bytes(b.get(*i..*i + 4)?.try_into().ok()?);
            *i += 4;
            json!(v)
        }
        4 => read_object(b, i)?,
        5 => Value::String(take_text(b, i)?),
        6 => {
            let v = *b.get(*i)?;
            *i += 1;
            json!(v)
        }
        7 => {
            let v = i64::from_be_bytes(b.get(*i..*i + 8)?.try_into().ok()?);
            *i += 8;
            json!(v)
        }
        8 => {
            let v = f32::from_be_bytes(b.get(*i..*i + 4)?.try_into().ok()?);
            *i += 4;
            json!(v)
        }
        _ => return None,
    })
}

/// `read_object`.
pub fn read_object(b: &[u8], i: &mut usize) -> Option<Value> {
    let n = i32::from_be_bytes(b.get(*i..*i + 4)?.try_into().ok()?) as usize;
    *i += 4;
    let mut o = Map::new();
    for _ in 0..n {
        let k = take_text(b, i)?;
        let v = read_value(b, i)?;
        o.insert(k, v);
    }
    Some(Value::Object(o))
}

/// `frame`: a server → client JSON frame.
pub fn frame(obj: &Value) -> Vec<u8> {
    let data = serde_json::to_string(obj).unwrap_or_default();
    let mut out = vec![P_JSON];
    out.extend((data.len() as i32).to_be_bytes());
    out.extend(data.as_bytes());
    out
}

/// `client_frame`: a client → server frame (`'S'` + binary JSON).
pub fn client_frame(o: &Map<String, Value>) -> Vec<u8> {
    let data = write_object(o);
    let mut out = vec![P_BIN];
    out.extend((data.len() as i32).to_be_bytes());
    out.extend(data);
    out
}

/// `intro_frame`: the introduction the client waits for before `InitConnector`.
pub fn intro_frame(address: &str) -> Vec<u8> {
    let mut out = vec![P_INTRO];
    out.extend((address.len() as i32).to_be_bytes());
    out.extend(address.as_bytes());
    out
}

/// `ping_frame`.
pub fn ping_frame(ms: i64) -> Vec<u8> {
    let mut out = vec![P_PING];
    out.extend(12i32.to_be_bytes());
    out.extend(ms.to_be_bytes());
    out.extend(0i32.to_be_bytes());
    out
}

/// The frames read from the stream (`FrameDecoder`): `(type, payload)`.
pub struct FrameDecoder {
    buf: Vec<u8>,
    wait_handshake: bool,
}

impl FrameDecoder {
    pub fn new(handshake: bool) -> FrameDecoder {
        FrameDecoder {
            buf: Vec::new(),
            wait_handshake: handshake,
        }
    }

    pub fn feed(&mut self, data: &[u8]) -> Vec<(u8, Value)> {
        self.buf.extend_from_slice(data);
        let mut out = Vec::new();
        if self.wait_handshake {
            if self.buf.len() < HANDSHAKE.len() {
                return out;
            }
            if self.buf.starts_with(&HANDSHAKE) {
                self.buf.drain(..HANDSHAKE.len());
            }
            self.wait_handshake = false;
        }
        while self.buf.len() >= 5 {
            let kind = self.buf[0];
            let n = i32::from_be_bytes(self.buf[1..5].try_into().unwrap());
            if n < 0 || self.buf.len() < 5 + n as usize {
                break;
            }
            let body: Vec<u8> = self.buf[5..5 + n as usize].to_vec();
            self.buf.drain(..5 + n as usize);
            let v = match kind {
                P_BIN => {
                    let mut i = 0;
                    read_object(&body, &mut i).unwrap_or(Value::Null)
                }
                P_JSON => serde_json::from_slice(&body).unwrap_or(Value::Null),
                _ => Value::Null,
            };
            out.push((kind, v));
        }
        out
    }
}

// ---------------------------------------------------------------- server

struct Conn {
    tx: tokio::sync::mpsc::UnboundedSender<Vec<u8>>,
    handlers: std::collections::HashSet<String>,
}

type Log = Arc<dyn Fn(&str) + Send + Sync>;

struct Server {
    conns: Mutex<std::collections::HashMap<String, Conn>>,
    seq: AtomicI64,
    log: Log,
}

impl Server {
    fn log(&self, text: &str) {
        (self.log)(text);
    }
}

/// Starts the chat server on `address:port` (0 chooses the port) -> the port, or `None` if it cannot listen.
pub async fn serve(address: &str, port: u16, log: Arc<dyn Fn(&str) + Send + Sync>) -> Option<u16> {
    let listener = match TcpListener::bind((address, port)).await {
        Ok(l) => l,
        Err(e) => {
            log(&format!("chat: {port} could not listen ({e})"));
            return None;
        }
    };
    let real = listener.local_addr().ok().map(|a| a.port()).unwrap_or(port);
    let server = Arc::new(Server {
        conns: Mutex::new(std::collections::HashMap::new()),
        seq: AtomicI64::new(0),
        log: log.clone(),
    });
    log(&format!("chat listening {real}"));
    let pinger = server.clone();
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(std::time::Duration::from_secs(PING_SEC));
        loop {
            tick.tick().await;
            let ms = lo_core::pytime::now() as i64 * 1000;
            let conns = pinger.conns.lock().await;
            for c in conns.values() {
                let _ = c.tx.send(ping_frame(ms));
            }
        }
    });
    let s = server.clone();
    tokio::spawn(async move {
        loop {
            let Ok((sock, addr)) = listener.accept().await else {
                break;
            };
            let seq = s.seq.fetch_add(1, Ordering::SeqCst) + 1;
            let ep = format!(
                "yerel_sohbet_{}_{seq}",
                lo_core::pytime::now() as i64 % 100_000
            );
            s.log(&format!("chat: connection {ep}"));
            let (rd, wr) = sock.into_split();
            let (tx, rx) = tokio::sync::mpsc::unbounded_channel::<Vec<u8>>();
            {
                let mut conns = s.conns.lock().await;
                conns.insert(
                    ep.clone(),
                    Conn {
                        tx: tx.clone(),
                        handlers: std::collections::HashSet::new(),
                    },
                );
            }
            let _ = tx.send(intro_frame(&addr.to_string()));
            tokio::spawn(writer(wr, rx));
            let s2 = s.clone();
            tokio::spawn(reader(s2, rd, ep, tx));
        }
    });
    Some(real)
}

async fn writer(
    mut wr: tokio::net::tcp::OwnedWriteHalf,
    mut rx: tokio::sync::mpsc::UnboundedReceiver<Vec<u8>>,
) {
    while let Some(data) = rx.recv().await {
        if wr.write_all(&data).await.is_err() {
            break;
        }
    }
}

async fn reader(
    s: Arc<Server>,
    mut rd: tokio::net::tcp::OwnedReadHalf,
    ep: String,
    tx: tokio::sync::mpsc::UnboundedSender<Vec<u8>>,
) {
    let mut dec = FrameDecoder::new(true);
    let mut buf = vec![0u8; 65536];
    loop {
        let n = match rd.read(&mut buf).await {
            Ok(0) => break,
            Ok(n) => n,
            Err(_) => break,
        };
        for (kind, m) in dec.feed(&buf[..n]) {
            if kind == P_BIN || kind == P_JSON {
                on_message(&s, &ep, &tx, m).await;
            } else if kind != P_PONG {
                s.log(&format!("chat: unknown frame 0x{kind:02x}"));
            }
        }
    }
    s.conns.lock().await.remove(&ep);
    s.log(&format!("chat: connection closed {ep}"));
}

async fn on_message(
    s: &Server,
    ep: &str,
    tx: &tokio::sync::mpsc::UnboundedSender<Vec<u8>>,
    m: Value,
) {
    let t = m["t"].as_i64().unwrap_or(0);
    let rid = m.get("requestId").cloned();
    let path = m["path"].as_str().unwrap_or("").to_string();
    let _ = ep;
    match t {
        T_INIT => {
            let _ = tx.send(frame(&json!({
                "t": T_INIT,
                "endpointObject": {"path": format!("/endpoint/{ep}/"), "endpoint": ep},
                "requestId": rid.unwrap_or(json!(0)),
            })));
            return;
        }
        T_REGISTER => {
            let mut conns = s.conns.lock().await;
            if let Some(c) = conns.get_mut(ep)
                && m.get("handlerType")
                    .and_then(Value::as_str)
                    .unwrap_or("Message")
                    == "Message"
                && !path.is_empty()
            {
                c.handlers.insert(path.clone());
            }
            drop(conns);
            if path.starts_with("/room/") && rid.is_some() {
                let _ = tx.send(frame(&json!({"t": T_RESPONSE, "requestId": rid})));
                return;
            }
        }
        T_REMOVE => {
            let mut conns = s.conns.lock().await;
            if let Some(c) = conns.get_mut(ep) {
                c.handlers.remove(&path);
            }
        }
        T_MESSAGE => {
            // relaying needs the sender's user info (the game server's authentication): not ported yet
            s.log(&format!("chat: message without a logged-in user ({path})"));
        }
        T_REQUEST => {
            let rid = rid.unwrap_or(json!(0));
            let _ = tx.send(frame(&json!({
                "t": T_RESPONSE,
                "requestId": rid,
                "errorReason": "invalid",
                "errorMsg": "user no longer logged in",
                "errorPath": path,
            })));
            return;
        }
        T_LISTENING_LIST if rid.is_some() => {
            let _ = tx.send(frame(&json!({
                "t": T_RESPONSE,
                "requestId": rid,
                "data": {"list": []},
            })));
            return;
        }
        _ => {}
    }
    if let Some(rid) = rid {
        let _ = tx.send(frame(&json!({"t": T_RESPONSE, "requestId": rid})));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn binary_json_matches_python() {
        let o: Map<String, Value> =
            serde_json::from_str(r#"{"t":15,"requestId":7,"path":"/endpoint/a/"}"#).unwrap();
        assert_eq!(
            hex(&write_object(&o)),
            "000000030000000174030000000f0000000972657175657374496403000000070000000470617468050000000c2f656e64706f696e742f612f"
        );
        let o: Map<String, Value> =
            serde_json::from_str(r#"{"a":1,"b":true,"c":null,"d":[1,"x",false],"e":2.5}"#).unwrap();
        assert_eq!(
            hex(&write_object(&o)),
            "000000050000000161030000000100000001620102000000016300000000016402000000030300000001050000000178010100000001650840200000"
        );
    }

    #[test]
    fn frames_match_python() {
        assert_eq!(
            hex(&frame(&json!({"t":3,"requestId":0}))),
            "50000000157b2274223a332c22726571756573744964223a307d"
        );
        assert_eq!(
            hex(&intro_frame("127.0.0.1:1")),
            "100000000b3132372e302e302e313a31"
        );
        assert_eq!(
            hex(&ping_frame(123456)),
            "110000000c000000000001e24000000000"
        );
    }

    #[test]
    fn decoder_reads_the_handshake_and_a_client_frame() {
        let mut o = Map::new();
        o.insert("t".into(), json!(T_INIT));
        o.insert("requestId".into(), json!(1));
        let mut data = HANDSHAKE.to_vec();
        data.extend(client_frame(&o));
        let mut dec = FrameDecoder::new(true);
        let out = dec.feed(&data);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].0, P_BIN);
        assert_eq!(out[0].1["t"], 3);
    }

    fn hex(b: &[u8]) -> String {
        b.iter().map(|x| format!("{x:02x}")).collect()
    }
}
