//! Clan (`clan.py`) without a clan: the searches and lists are empty, the member requests answer the client's "not in
//! a clan" texts (or nothing), and a clan's info cannot be shown. Creating, joining and the clan itself come with the
//! friend server.

use crate::bundles::Msg;
use crate::items::ItemData;
use crate::shop::Shop;
use lo_core::settings::{Settings, truthy};
use lo_save::Profile;
use serde_json::{Value, json};

#[derive(Default)]
pub struct Clan;

impl Clan {
    pub fn new() -> Clan {
        Clan
    }

    fn err(shop: &Shop, key: &str) -> Value {
        shop.stack_msg(key)
    }

    /// Whether the request belongs to the clan window (so it goes to [`Clan::handle`]).
    pub fn is_handled(name: &str) -> bool {
        is_clan_request(name)
    }

    /// `handle`: the clanless replies of `clan.handle`/`no_clan_reply`.
    #[allow(clippy::too_many_arguments)]
    pub fn handle(
        &self,
        name: &str,
        f: &Value,
        shop: &Shop,
        items: &ItemData,
        settings: &Settings,
        now: f64,
        p: &mut Profile,
        log: &dyn Fn(&str),
    ) -> Option<Vec<Msg>> {
        match name {
            "FoundClanRequest" => self.found(f, settings, shop, p, now),
            "LoginInitClanRequest" => {
                let pl = &p.d["pilot"];
                let counters = p.d.get("counters").cloned().unwrap_or_else(|| json!({}));
                let sum = |k: &str| -> i64 {
                    counters
                        .get(k)
                        .and_then(Value::as_object)
                        .into_iter()
                        .flatten()
                        .filter_map(|(_, v)| v.as_f64())
                        .sum::<f64>() as i64
                };
                Some(vec![(
                    "LoginInitMyApplyCommand".to_string(),
                    json!({
                        "applyClanList": [],
                        "foundCost": 300000,
                        "companyDateInfoCommand": {
                            "_": "CompanyDateInfoCommand",
                            "members": 1,
                            "ships": sum("player"),
                            "EP": pl.get("ep").and_then(Value::as_f64).unwrap_or(0.0) as i64,
                            "aliens": sum("npc"),
                            "hounr": pl.get("honourPoints").and_then(Value::as_f64).unwrap_or(0.0) as i64,
                            "ranking": crate::ranks::user_score(p),
                        },
                        "rejectApplyClanList": [],
                    }),
                )])
            }
            "ChangeClanFirmaRequest" => {
                let pl = &p.d["pilot"];
                let old = pl.get("factionId").and_then(Value::as_i64).unwrap_or(0);
                let firm = f.get("firma").and_then(Value::as_i64).unwrap_or(0);
                let company = |p: &Profile| {
                    let pl = &p.d["pilot"];
                    json!({
                        "_": "CompanyDateInfoCommand", "members": 1, "ships": 0,
                        "EP": pl.get("ep").and_then(Value::as_f64).unwrap_or(0.0) as i64,
                        "aliens": 0,
                        "hounr": pl.get("honourPoints").and_then(Value::as_f64).unwrap_or(0.0) as i64,
                        "ranking": crate::ranks::user_score(p),
                    })
                };
                let reply = |p: &Profile, ok: bool, key: &str| {
                    vec![(
                        "ChangeClanFirmaCommand".to_string(),
                        json!({"success": ok, "firm": p.d["pilot"].get("factionId").and_then(Value::as_i64).unwrap_or(0),
                               "companyDateInfoCommand": company(p),
                               "errorMsg": Self::err(shop, key)}),
                    )]
                };
                if !(1..=3).contains(&firm) || firm == old {
                    return Some(reply(p, false, "firmChange_notavailable"));
                }
                let map_id = p.d["position"]
                    .get("mapId")
                    .and_then(Value::as_i64)
                    .unwrap_or(0);
                if ![1, 5, 9].contains(&map_id) {
                    return Some(reply(p, false, "err_changing_company_tips"));
                }
                if p.d
                    .get("quests")
                    .and_then(|q| q.get("active"))
                    .is_some_and(lo_core::settings::truthy)
                {
                    return Some(reply(p, false, "err_clan_firmchange_closeQuest"));
                }
                let uri = p.d["pilot"]
                    .get("uridium")
                    .and_then(Value::as_f64)
                    .unwrap_or(0.0);
                if uri < 5000.0 {
                    return Some(reply(p, false, "not_enough_uridium"));
                }
                None
            }
            "ClanFilterSearchRequest" => Some(vec![(
                "ClanFilterSearchInfoCommand".to_string(),
                json!({"list": [], "count": 0}),
            )]),
            "ClanSearchNameTagRequest" => Some(vec![(
                "ClanSearchNameTagCommand".to_string(),
                json!({"lookup": f.get("lookup").cloned().unwrap_or(json!("")), "infoCommandList": []}),
            )]),
            "ClanListRequest" => Some(vec![(
                "ClanListCommand".to_string(),
                json!({"type": f.get("type").and_then(Value::as_i64).unwrap_or(0),
                       "infoCommandList": []}),
            )]),
            "ShowClanInfoRequest" => Some(vec![(
                "ShowClanInfoCommand".to_string(),
                json!({"success": false, "errorMsg": Self::err(shop, "err_clan_noClanID"),
                       "clanInfoCommand": null}),
            )]),
            "ClanApplyInfoListRequest" => Some(vec![(
                "ClanApplyInfoListCommand".to_string(),
                json!({"applyClanInfoCommandList": []}),
            )]),
            "ClanBattleStationInfoRequest" => Some(vec![(
                "ClanBattleStationInfoCommand".to_string(),
                json!({"battleStationOverviewInfoCommands": [], "stationOwnedLongestTime": "0",
                       "maxStationAtOnce": 0, "destroyedStations": 0, "stations": 0, "allStations": 0}),
            )]),
            "BattleStationHistoryListRequest" => Some(vec![(
                "BattleStationHistoryListCommand".to_string(),
                json!({"commandList": [],
                       "startIndex": f.get("startIndex").and_then(Value::as_i64).unwrap_or(0),
                       "total": 0}),
            )]),
            "CompanyHierarchyRequest" => {
                let fac = p.d["pilot"]
                    .get("factionId")
                    .and_then(Value::as_i64)
                    .unwrap_or(0);
                Some(vec![(
                    "CompanyHierarchyInitializationCommand".to_string(),
                    json!({
                        "mmoRanking": [], "eicRanking": [], "vruRanking": [],
                        "ownRanking": {
                            "_": "CompanyHierarchyRankingModule", "clanId": -1, "rank": 0,
                            "clanName": "", "leaderName": "", "cbsNamesAndLocations": "",
                            "rankingPoints": 0,
                        },
                        "ownFaction": {"_": "FactionModule", "faction": fac},
                    }),
                )])
            }
            "ApplyClanRequest" => Some(vec![(
                "ApplyClanCommand".to_string(),
                json!({"applyId": 0, "credits": 0, "errorMsg": Self::err(shop, "err_select_clan"),
                       "clanId": f.get("clanId").and_then(Value::as_i64).unwrap_or(0),
                       "success": false}),
            )]),
            "DeleteClanApplyRequest" => {
                let aid = f.get("applyId").and_then(Value::as_i64).unwrap_or(0);
                let mut out: Vec<Msg> = vec![(
                    "DeleteClanApplyCommand".to_string(),
                    json!({"success": false, "applyId": aid, "errorMsg": Self::err(shop, "err_clan_apply")}),
                )];
                out.extend(shop.money_msgs(items, p));
                Some(out)
            }
            "LeaveClanRequest"
            | "DeleteClanRequest"
            | "DelClanRequest"
            | "ApplyAcceptRequest"
            | "ApplyDeclineRequest" => {
                let e = Self::err(shop, "err_clan_user_not_in_clan");
                let aid = f.get("applyId").and_then(Value::as_i64).unwrap_or(0);
                let msg = match name {
                    "LeaveClanRequest" => (
                        "LeaveClanCommand".to_string(),
                        json!({"errorMsg": e, "success": false}),
                    ),
                    "DeleteClanRequest" => (
                        "DeleteClanCommand".to_string(),
                        json!({"success": false, "errorMsg": e}),
                    ),
                    "DelClanRequest" => (
                        "DelClanCommand".to_string(),
                        json!({"success": false, "errorMsg": e}),
                    ),
                    "ApplyAcceptRequest" => (
                        "ApplyAcceptCommand".to_string(),
                        json!({"command": null, "errorMsg": e, "success": false, "applyId": aid}),
                    ),
                    _ => (
                        "ApplyDeclineCommand".to_string(),
                        json!({"errorMsg": e, "success": false, "applyId": aid}),
                    ),
                };
                log(&format!("   clan request while clanless: {name}"));
                Some(vec![msg])
            }
            // the remaining member requests answer nothing while clanless (the fork logs each one)
            _ if is_clan_request(name)
                && !matches!(
                    name,
                    "FoundClanRequest" | "LoginInitClanRequest" | "ChangeClanFirmaRequest"
                ) =>
            {
                log(&format!("   clan request while clanless: {name}"));
                Some(Vec::new())
            }
            _ => None,
        }
    }

    /// `found`: the refusals of a clan's creation (the clan itself comes with the friend server).
    fn found(
        &self,
        f: &Value,
        settings: &Settings,
        shop: &Shop,
        p: &mut Profile,
        now: f64,
    ) -> Option<Vec<Msg>> {
        let text = |k: &str| {
            f.get(k)
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim()
                .to_string()
        };
        let tag = text("clanTag");
        let cname = text("clanName");
        let desc = f
            .get("clanDescription")
            .and_then(Value::as_str)
            .unwrap_or("");
        let reply = |key: &str| {
            vec![(
                "FoundClanCommand".to_string(),
                json!({"success": false, "clanId": 0, "errorMsg": shop.stack_msg(key)}),
            )]
        };
        let in_clan = p.d.get("clan").is_some_and(|v| !v.is_null())
            || p.d["pilot"]
                .get("clanId")
                .and_then(Value::as_i64)
                .unwrap_or(0)
                != 0;
        if in_clan {
            return Some(reply("err_user_in_clan"));
        }
        let left =
            p.d.get("clan_left_at")
                .and_then(Value::as_f64)
                .unwrap_or(0.0);
        if truthy(&settings.get("clan_cooldown")) && now < left + 48.0 * 3600.0 {
            return Some(reply("clan_user_2dayblock"));
        }
        if tag.is_empty() || cname.is_empty() {
            let key = if cname.is_empty() {
                "clan_name"
            } else {
                "clan_tag"
            };
            let msg = shop.stack_msg_args(
                "clan_errmsg_required",
                &[("_NAME_", &format!(":res:{key}"))],
            );
            return Some(vec![(
                "FoundClanCommand".to_string(),
                json!({"success": false, "clanId": 0, "errorMsg": msg}),
            )]);
        }
        if cname.chars().count() > 50 {
            return Some(reply("clan_errmsg_to_long"));
        }
        if desc.chars().count() > 2000 {
            return Some(reply("clan_errmsg_desc_to_long"));
        }
        if !valid_tag(&tag) {
            return Some(reply("clan_errmsg_clantag_not_allowed"));
        }
        if crate::name_banned(&cname)
            || crate::name_banned(&tag)
            || cname.chars().any(char::is_control)
        {
            return Some(reply("clan_name_not_allowed"));
        }
        // no other clan on this server (`taken`)
        let credits = p.d["pilot"]
            .get("credits")
            .and_then(Value::as_f64)
            .unwrap_or(0.0);
        if credits < 300000.0 {
            return Some(reply("clan_errmsg_user_not_enough_money"));
        }
        None
    }
}

/// The clan window's requests (`clan.REQUESTS` and the company/battle station extras).
/// `valid_tag`: 1-4 letters/digits or `-_.!?*+`, not the reserved chat moderators' tag.
fn valid_tag(tag: &str) -> bool {
    let n = tag.chars().count();
    (1..=4).contains(&n)
        && tag
            .chars()
            .all(|c| c.is_alphanumeric() || "-_.!?*+".contains(c))
        && !is_reserved(tag)
}

/// `is_reserved`: `[CM]` including the Greek/Cyrillic lookalikes (`_similar`).
fn is_reserved(tag: &str) -> bool {
    let t: String = tag
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect::<String>()
        .to_lowercase();
    let mapped: String = t
        .chars()
        .map(|c| match c {
            'ϲ' | 'σ' | 'ς' | 'с' | 'ᴄ' => 'c',
            'μ' | 'м' | 'ᴍ' => 'm',
            other => other,
        })
        .collect();
    t == "cm" || mapped == "cm"
}

fn is_clan_request(name: &str) -> bool {
    const EXTRA: [&str; 8] = [
        "CompanyHierarchyRequest",
        "ChangeClanFirmaRequest",
        "BattleStationHistoryListRequest",
        "ClanBattleStationInfoRequest",
        "FoundClanRequest",
        "ShowClanInfoRequest",
        "LoginInitClanRequest",
        "DeleteMyRankRequest",
    ];
    name.starts_with("Clan")
        || name.starts_with("Apply")
        || name.starts_with("EditClan")
        || name.starts_with("ChangeClan")
        || name.starts_with("DeleteClan")
        || name.starts_with("DelClan")
        || name.starts_with("LeaveClan")
        || name.starts_with("PayoutClan")
        || EXTRA.contains(&name)
}
