//! Contacts (OpenOrbit's `contacts.py`): the contacts window's list, filters, "block all invitations" and the
//! friend requests. In single player only the player exists, so the requests touch the profile's lists only.

use crate::bundles::Msg;
use crate::items::ItemData;
use lo_save::Profile;
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

pub const FRIEND: i64 = 0;
pub const CLAN: i64 = 1;
pub const INCOMING: i64 = 2;
pub const OUTGOING: i64 = 3;
pub const REJECTED: i64 = 4;
pub const BLOCKED: i64 = 5;

pub const CREATE: i64 = 0;
pub const ACCEPT: i64 = 1;
pub const REJECT: i64 = 2;
pub const DELETE_REQUEST: i64 = 3;
pub const REMOVE_FRIEND: i64 = 4;
pub const BLOCK: i64 = 5;
pub const UNBLOCK: i64 = 6;

const LISTS: [(&str, i64); 5] = [
    ("friend", FRIEND),
    ("incoming", INCOMING),
    ("outgoing", OUTGOING),
    ("declined", REJECTED),
    ("blocked", BLOCKED),
];

pub const FILTER: [(&str, bool); 4] = [
    ("showClanMembers", true),
    ("showRequests", true),
    ("showFriends", true),
    ("showBlacklistPlayers", false),
];

/// What the client saw last (player id -> rows), by session.
pub type Rows = BTreeMap<i64, (String, Value)>;

/// `fake_id`: the row id of a person not on the server.
pub fn fake_id(name: &str) -> i64 {
    2_150_000_000
        + i64::from(lo_save::mutate::pycrc::crc32(
            name.to_lowercase().as_bytes(),
        )) % 100_000_000
}

fn registry(p: &mut Profile) -> &mut Map<String, Value> {
    if !p.d["contacts"].is_object() {
        p.d["contacts"] = json!({});
    }
    let r = p.d["contacts"].as_object_mut().expect("contacts");
    for (k, _) in LISTS {
        r.entry(k.to_string()).or_insert_with(|| json!([]));
    }
    r.entry("invite_block".to_string()).or_insert(json!(false));
    if !r.get("filters").is_some_and(Value::is_object) {
        let mut f = Map::new();
        for (k, v) in FILTER {
            f.insert(k.to_string(), json!(v));
        }
        r.insert("filters".into(), Value::Object(f));
    }
    r
}

fn var(lst: &Value, name: &str) -> bool {
    lst.as_array()
        .into_iter()
        .flatten()
        .any(|x| x.as_str().is_some_and(|s| s.eq_ignore_ascii_case(name)))
}

fn add(p: &mut Profile, list: &str, name: &str) {
    let r = registry(p);
    let is_var = var(&r[list], name);
    if !is_var {
        if let Some(a) = r[list].as_array_mut() {
            a.push(json!(name));
            p.mark_dirty();
        }
    }
}

fn remove(p: &mut Profile, list: &str, name: &str) {
    let r = registry(p);
    let before = r[list].as_array().map_or(0, Vec::len);
    if let Some(a) = r[list].as_array_mut() {
        a.retain(|x| !x.as_str().is_some_and(|s| s.eq_ignore_ascii_case(name)));
        if a.len() != before {
            p.mark_dirty();
        }
    }
}

/// `lines`: the contacts' rows (id -> (name, `ContactListEntryModule`)).
pub fn lines(p: &mut Profile) -> Rows {
    let mut names: BTreeMap<String, (String, Vec<i64>)> = BTreeMap::new();
    {
        let r = registry(p);
        for (entries, kind) in LISTS {
            for target in r[entries].as_array().into_iter().flatten() {
                let Some(t) = target.as_str() else { continue };
                let e = names
                    .entry(t.to_lowercase())
                    .or_insert_with(|| (t.to_string(), Vec::new()));
                e.1.push(kind);
            }
        }
    }
    let mut out = Rows::new();
    for (_, (target_name, mut kinds)) in names {
        kinds.sort_unstable();
        let uid = fake_id(&target_name);
        let types: Vec<Value> = kinds
            .iter()
            .map(|t| json!({"_": "ContactListEntryTypeModule", "entryType": t}))
            .collect();
        let attrs = vec![
            json!({"_": "ContactListEntryAttributeNameModule", "userName": target_name}),
            json!({"_": "ContactListEntryAttributeOnlineModule", "online": false}),
        ];
        let entry = json!({
            "_": "ContactListEntryModule",
            "typeCommand": {"_": "ContactListEntryTypeCommand", "userId": uid, "contactEntryTypes": types},
            "attributeCommand": {"_": "ContactListEntryAttributeCommand", "userId": uid, "attributes": attrs},
        });
        out.insert(uid, (target_name, entry));
    }
    out
}

/// `login_cmd`: `ContactListInitializationCommand` from the profile (in place of the recorded empty list).
pub fn login_cmd(p: &mut Profile) -> Msg {
    let cur = lines(p);
    let (block, filters) = {
        let r = registry(p);
        let mut f = Map::new();
        for (k, v) in FILTER {
            f.insert(
                k.to_string(),
                r["filters"]
                    .get(k)
                    .and_then(Value::as_bool)
                    .map_or(json!(v), |b| json!(b)),
            );
        }
        (
            r.get("invite_block").is_some_and(lo_core::settings::truthy),
            Value::Object(f),
        )
    };
    let mut filter = filters;
    filter["_"] = json!("ContactListSettingsModule");
    (
        "ContactListInitializationCommand".to_string(),
        json!({
            "blockInvitations": {"_": "ContactListBlockInvitationsModule", "blockAllInvitations": block},
            "filterSettings": filter,
            "contactsCommand": {
                "_": "ContactListUpdateContactsCommand",
                "contacts": cur.into_iter().map(|(_, (_, e))| e).collect::<Vec<_>>(),
            },
        }),
    )
}

/// `refresh`: the messages that bring the client's list to the profile's (empty when nothing changed).
pub fn refresh(last: &mut Option<Rows>, cur: Rows) -> Vec<Msg> {
    let old = match last {
        None => {
            *last = Some(cur);
            return Vec::new();
        }
        Some(o) => o.clone(),
    };
    *last = Some(cur.clone());
    let mut msgs = Vec::new();
    let mut gone: Vec<i64> = old
        .keys()
        .filter(|k| !cur.contains_key(k))
        .copied()
        .collect();
    gone.sort_unstable();
    if !gone.is_empty() {
        msgs.push((
            "ContactListRemoveContactsCommand".to_string(),
            json!({"contactUserIds": gone}),
        ));
    }
    let changed: Vec<Value> = cur
        .iter()
        .filter(|(uid, (_, e))| old.get(uid).map(|(_, o)| o) != Some(e))
        .map(|(_, (_, e))| e.clone())
        .collect();
    if !changed.is_empty() {
        msgs.push((
            "ContactListUpdateContactsCommand".to_string(),
            json!({"contacts": changed}),
        ));
    }
    msgs
}

/// `ContactListRequest`: the mail window's contacts tab (pending requests and friends).
pub fn list_cmd(p: &mut Profile, f: &Value, last: &mut Option<Rows>) -> Msg {
    // `LAST.get(uid) or lines(p)`: an empty seen-list falls back to the profile's rows
    let cur = match last.as_ref() {
        Some(r) if !r.is_empty() => r.clone(),
        _ => lines(p),
    };
    let mut rows: Vec<(i64, (String, Value))> = cur.into_iter().collect();
    rows.sort_by_key(|(_, (n, _))| n.to_lowercase());
    let has = |e: &Value, t: i64| {
        e["typeCommand"]["contactEntryTypes"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|x| x["entryType"].as_i64() == Some(t))
    };
    let mut lst = Vec::new();
    for (uid, (name, e)) in &rows {
        if has(e, INCOMING) {
            lst.push(json!({
                "_": "ContactInvitationInfoCommand", "type": 1, "userId": uid, "userName": name,
                "avatarURL": "",
            }));
        }
    }
    for (uid, (name, e)) in &rows {
        if has(e, FRIEND) {
            lst.push(json!({
                "_": "ContactFriendInfoCommand", "type": 0, "userId": uid, "userName": name,
                "avatarURL": "",
            }));
        }
    }
    let start = f
        .get("startIndex")
        .and_then(lo_save::hangar::num)
        .unwrap_or(0.0)
        .max(0.0) as usize;
    let total = lst.len();
    let page: Vec<Value> = lst.into_iter().skip(start).take(15).collect();
    (
        "ContactListCommand".to_string(),
        json!({"contactList": page, "total": total, "startIndex": start}),
    )
}

fn stm(items: &ItemData, key: &str, name: Option<&str>) -> Msg {
    let text = match name {
        Some(n) => format!("0|A|STM|{key}|%NAME%|{n}"),
        None => format!("0|A|STM|{key}"),
    };
    let (n, m) = items.legacy(&text);
    (n.to_string(), m)
}

/// `ContactRequest`: the friend request actions (single player: the profile's lists only).
pub fn request(items: &ItemData, p: &mut Profile, f: &Value, last: &mut Option<Rows>) -> Vec<Msg> {
    let kind = f
        .get("contactRequestType")
        .and_then(lo_save::hangar::num)
        .unwrap_or(-1.0) as i64;
    let mut target = f
        .get("userName")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_string();
    if last.is_none() {
        *last = Some(Rows::new());
    }
    if target.is_empty() {
        let uid = f
            .get("userId")
            .and_then(lo_save::hangar::num)
            .unwrap_or(0.0) as i64;
        target = last
            .as_ref()
            .and_then(|l| l.get(&uid))
            .map_or_else(String::new, |(n, _)| n.clone());
    }
    let own = p.d["pilot"]["userName"].as_str().unwrap_or("").to_string();
    let mut out: Vec<Msg> = Vec::new();
    let (incoming, friend, blocked) = {
        let r = registry(p);
        (
            var(&r["incoming"], &target),
            var(&r["friend"], &target),
            var(&r["blocked"], &target),
        )
    };
    if kind == CREATE {
        // nobody else on the server
        out.push(stm(items, "msg_grp_inv_err_candidate_nonexistant", None));
    } else if kind == ACCEPT && incoming {
        remove(p, "incoming", &target);
        add(p, "friend", &target);
        out.push(stm(items, "log_msg_contact_added", Some(&target)));
        out.push(("ContactFriendAcceptTipsCommand".to_string(), json!({})));
    } else if kind == REJECT && incoming {
        remove(p, "incoming", &target);
    } else if kind == DELETE_REQUEST {
        remove(p, "outgoing", &target);
        remove(p, "declined", &target);
    } else if kind == REMOVE_FRIEND && friend {
        remove(p, "friend", &target);
        out.push(stm(items, "log_msg_contact_removed", Some(&target)));
    } else if kind == BLOCK && !target.is_empty() && !target.eq_ignore_ascii_case(&own) {
        for l in ["friend", "incoming", "outgoing", "declined"] {
            remove(p, l, &target);
        }
        add(p, "blocked", &target);
        out.push(stm(items, "log_msg_contact_blocked", Some(&target)));
    } else if kind == UNBLOCK && blocked {
        remove(p, "blocked", &target);
        out.push(stm(items, "log_msg_contact_unblocked", Some(&target)));
    }
    let cur = lines(p);
    out.extend(refresh(last, cur));
    out.push(("ContactUiUnblockCommand".to_string(), json!({})));
    out
}
