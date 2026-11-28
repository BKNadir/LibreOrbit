//! Mail (OpenOrbit's `mail.py`, profile `mailer`): the client's messaging window.
//!
//! Ported so far: the record set up when a session starts (with the welcome message) and the unread count; the
//! window's requests come with the social stage.

use lo_core::pytime;
use lo_save::Profile;
use serde_json::{Map, Value, json};

pub const BOX_LIMIT: usize = 500;
pub const PAGE: usize = 15;
pub const NOTE_LIMIT: i64 = 10;
pub const NOTE_LIMIT_PREMIUM: i64 = 50;
pub const UNREAD: i64 = 1;
pub const READ: i64 = 3;
pub const USER: i64 = 10;
pub const CLAN: i64 = 20;
pub const SYSTEM: i64 = 50;
pub const AUCTION: i64 = 60;
pub const INFO: i64 = 70;

/// `time.strftime('%Y-%m-%d %H:%M:%S', time.localtime(t))`.
pub fn stamp(t: f64) -> String {
    pytime::from_timestamp(t.floor())
        .map(|d| d.format("%Y-%m-%d %H:%M:%S").to_string())
        .unwrap_or_default()
}

fn d(p: &mut Profile) -> &mut Map<String, Value> {
    p.d["mailer"].as_object_mut().expect("mailer")
}

/// The record when the session starts (`Mail.__init__`): missing boxes, the old greeting removed, the welcome message.
pub fn open(p: &mut Profile, now: f64) {
    let m =
        p.d.as_object_mut()
            .expect("profile")
            .entry("mailer")
            .or_insert_with(|| json!({}))
            .as_object_mut()
            .expect("mailer");
    for (k, v) in [
        ("order", json!(1)),
        ("incoming", json!([])),
        ("outgoing", json!([])),
        ("notes", json!([])),
        ("blacklist", json!([])),
    ] {
        m.entry(k).or_insert(v);
    }
    // the Turkish "Yerel sunucu" greeting in old records
    let keep: Vec<Value> = m["incoming"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|r| {
            !(r.get("sender") == Some(&json!("DarkOrbit"))
                && r.get("subject") == Some(&json!("Yerel sunucu")))
        })
        .cloned()
        .collect();
    m.insert("incoming".into(), Value::Array(keep));
    if !m.get("welcome").is_some_and(lo_core::settings::truthy) {
        m.insert("welcome".into(), json!(true));
        add(
            p,
            now,
            INFO,
            "messaging_systemMessage_1_subject",
            "messaging_systemMessage_1_body",
        );
    }
}

/// A new message without attachments in the inbox (`Mail.add`).
pub fn add(p: &mut Profile, now: f64, kind: i64, subject: &str, body: &str) -> Value {
    let m = d(p);
    let mid = m["order"].clone();
    m["order"] = match mid.as_i64() {
        Some(i) => json!(i + 1),
        None => json!(lo_save::hangar::num(&mid).unwrap_or(0.0) + 1.0),
    };
    let rec = json!({
        "id": mid, "type": kind, "state": UNREAD, "date": stamp(now), "subject": subject, "text": body,
        "sender": "", "sender_id": 0, "attachments": [], "attachment_claimed": true,
    });
    let bx = m["incoming"].as_array_mut().expect("incoming");
    bx.insert(0, rec.clone());
    if bx.len() > BOX_LIMIT {
        let tail: Vec<Value> = bx
            .split_off(BOX_LIMIT)
            .into_iter()
            .filter(|r| {
                !r.get("attachment_claimed")
                    .is_none_or(lo_core::settings::truthy)
            })
            .collect();
        bx.extend(tail);
    }
    p.mark_dirty();
    rec
}

/// The message as the client's window shows it (`Mail.info`).
pub fn info(p: &Profile, r: &Value, inbox: bool) -> Value {
    let attachments: Vec<Value> = r["attachments"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|a| {
            json!({
                "_": "LootModule", "lootId": a.get(0).cloned().unwrap_or(Value::Null),
                "amount": a.get(1).cloned().unwrap_or(Value::Null), "modifier": "",
            })
        })
        .collect();
    let claimed = r
        .get("attachment_claimed")
        .is_none_or(lo_core::settings::truthy);
    let received = if inbox && !attachments.is_empty() {
        if claimed { 2 } else { 1 }
    } else {
        0
    };
    let int = |k: &str, d: i64| r.get(k).and_then(Value::as_i64).unwrap_or(d);
    let mut base = Map::new();
    base.insert("_".into(), json!("UserMessageInfoCommand"));
    base.insert("senderId".into(), json!(int("sender_id", 0)));
    base.insert(
        "replacements".into(),
        r.get("replacements").cloned().unwrap_or(json!("")),
    );
    base.insert("insertDate".into(), r["date"].clone());
    base.insert("boxId".into(), r["id"].clone());
    base.insert("parent".into(), json!(false));
    base.insert("isReceived".into(), json!(received));
    base.insert("messageId".into(), r["id"].clone());
    base.insert("type".into(), r["type"].clone());
    base.insert("subject".into(), r["subject"].clone());
    base.insert("body".into(), r["text"].clone());
    base.insert("status".into(), r["state"].clone());
    base.insert("attachments".into(), Value::Array(attachments));
    match r["type"].as_i64().unwrap_or(0) {
        AUCTION => {
            base.insert("_".into(), json!("UserMessageAuctionInfoCommand"));
            base.insert(
                "lootId".into(),
                r.get("lootId").cloned().unwrap_or(json!("")),
            );
            base.insert(
                "auctionType".into(),
                r.get("auctionType").cloned().unwrap_or(json!("")),
            );
            base.insert("amount".into(), json!(int("amount", 0)));
            base.insert("msgType".into(), json!(int("msgType", 0)));
            base.insert("auctionId".into(), json!(int("auctionId", 0)));
        }
        CLAN => {
            base.insert("_".into(), json!("UserMessageClanInfoCommand"));
            base.insert(
                "clanTag".into(),
                r.get("clanTag").cloned().unwrap_or(json!("")),
            );
            base.insert("parentMessage".into(), Value::Null);
            base.insert(
                "senderName".into(),
                r.get("sender").cloned().unwrap_or(json!("")),
            );
        }
        SYSTEM => {
            base.insert("_".into(), json!("UserMessageSystemInfoCommand"));
            base.insert(
                "strs".into(),
                r.get("strs").cloned().unwrap_or_else(|| json!([])),
            );
        }
        INFO => {
            base.insert("_".into(), json!("UserMessageInfoInfoCommand"));
        }
        _ => {
            let name = p.d["pilot"].get("userName").cloned().unwrap_or(json!(""));
            base.insert(
                "recipients".into(),
                r.get("recipients")
                    .cloned()
                    .or_else(|| if inbox { Some(json!([name])) } else { None })
                    .unwrap_or_else(|| json!([])),
            );
            base.insert(
                "recipientIds".into(),
                r.get("recipient_ids").cloned().unwrap_or_else(|| json!([])),
            );
            base.insert("bodyParams".into(), json!(""));
            base.insert("title".into(), json!(""));
            base.insert("bodyInc".into(), json!(""));
            base.insert("parentMessage".into(), Value::Null);
            base.insert("senderAvatar".into(), json!(""));
            base.insert("versionType".into(), json!(0));
            base.insert("subjectInc".into(), json!(""));
            base.insert("subjectParams".into(), json!(""));
            base.insert(
                "senderName".into(),
                r.get("sender").cloned().unwrap_or(json!("")),
            );
        }
    }
    Value::Object(base)
}

/// `Mail.init_cmd`: the window's counters.
pub fn init_cmd(p: &Profile) -> crate::bundles::Msg {
    let inbox = p.d["mailer"]["incoming"].as_array().map_or(0, Vec::len);
    let outbox = p.d["mailer"]["outgoing"].as_array().map_or(0, Vec::len);
    (
        "UserMessageInitCommand".to_string(),
        json!({"unreadCount": unread(p), "outboxCount": outbox, "inboxCount": inbox,
               "noteLimit": NOTE_LIMIT_PREMIUM}),
    )
}

/// `Mail.box`: one page of a box.
pub fn box_cmd(p: &Profile, inbox: bool, start: Option<&Value>) -> crate::bundles::Msg {
    let start = start.and_then(lo_save::hangar::num).unwrap_or(0.0).max(0.0) as usize;
    let key = if inbox { "incoming" } else { "outgoing" };
    let rows: Vec<Value> = p.d["mailer"][key]
        .as_array()
        .into_iter()
        .flatten()
        .skip(start)
        .take(PAGE)
        .map(|r| info(p, r, inbox))
        .collect();
    let name = if inbox {
        "UserMessageInboxListCommand"
    } else {
        "UserMessageOutboxListCommand"
    };
    (
        name.to_string(),
        json!({"userMessageInfoCommandList": rows, "startIndex": start}),
    )
}

/// `UserMessageGetTargetCommand`: the sending conditions.
pub fn targets() -> crate::bundles::Msg {
    let list: Vec<Value> = [
        (3, "condition_level-seven-gap"),
        (4, "condition_no-pay-user"),
        (5, "condition_no-galaxy-gate"),
        (6, "condition_premium-extension"),
    ]
    .into_iter()
    .map(|(id, m)| json!({"_": "UserMessageTargetInfoCommand", "id": id, "message": m, "used": true}))
    .collect();
    (
        "UserMessageGetTargetCommand".to_string(),
        json!({"commandList": list}),
    )
}

/// `BlackListGetCommand`: the ids and names of the blacklist.
pub fn blacklist_get(p: &Profile) -> crate::bundles::Msg {
    let bl = p.d["mailer"]["blacklist"]
        .as_array()
        .into_iter()
        .flatten()
        .collect::<Vec<_>>();
    let ids: Vec<Value> = bl.iter().map(|x| x["id"].clone()).collect();
    let names: Vec<Value> = bl.iter().map(|x| x["name"].clone()).collect();
    (
        "BlackListGetCommand".to_string(),
        json!({"blackList": ids, "blackNameList": names}),
    )
}

/// Unread messages in the inbox (`unread`).
pub fn unread(p: &Profile) -> usize {
    p.d["mailer"]["incoming"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|r| lo_save::hangar::num(&r["state"]) == Some(UNREAD as f64))
        .count()
}
