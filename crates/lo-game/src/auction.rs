//! The auction (OpenOrbit's `auction.py`): the lots, their periods and the player's bids. Ported so far: the list
//! (with virtual rivals off, as the default setting) and the confirmation-mail flag. Bidding, instant buy and the
//! settlement of ended periods come with the shop's payment paths.

use crate::bundles::Msg;
use crate::items::ItemData;
use crate::shop::Shop;
use lo_core::GameData;
use lo_save::Profile;
use lo_save::hangar::num;
use serde_json::{Value, json};

pub struct Auction {
    /// `social.json` `auction`: lots, periods, minimum bid, increase.
    pub d: Value,
}

impl Auction {
    pub fn load(data: &GameData) -> Result<Auction, String> {
        let social = data
            .raw("social.json")
            .map_err(|e| format!("social.json: {e}"))?;
        Ok(Auction {
            d: social["auction"].clone(),
        })
    }

    fn lots(&self) -> Vec<(String, String, String, i64, bool, i64)> {
        // loot, group, type, count, instant, price
        self.d["lots"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|l| {
                let a = l.as_array()?;
                Some((
                    a.first()?.as_str()?.to_string(),
                    a.get(1)?.as_str()?.to_string(),
                    a.get(2)?.as_str()?.to_string(),
                    a.get(3)?.as_i64()?,
                    a.get(4)?.as_bool()?,
                    a.get(5)?.as_i64()?,
                ))
            })
            .collect()
    }

    /// `period_end`: the end of the hour, day or week period (UTC seconds).
    pub fn period_end(&self, kind: &str, now: f64) -> i64 {
        let b = &self.d["end_time"];
        let t = now as i64;
        if kind == "hour" {
            let end = t - t % 3600 + b["hour_min"].as_i64().unwrap_or(0) * 60;
            return if end > t { end } else { end + 3600 };
        }
        let mut end = t - t % 86400 + b["day_sec"].as_i64().unwrap_or(0);
        if end <= t {
            end += 86400;
        }
        if kind == "day" {
            return end;
        }
        let weekday = b["weekday"].as_i64().unwrap_or(0);
        use chrono::Datelike;
        let wd = |u: i64| {
            chrono::DateTime::from_timestamp(u, 0)
                .map(|d| i64::from(d.weekday().num_days_from_monday()))
                .unwrap_or(0)
        };
        while wd(end) != weekday {
            end += 86400;
        }
        end
    }

    /// `unit_price`: the instant-buy price (a drone's rises with the ones owned).
    fn unit_price(
        &self,
        shop: &Shop,
        items: &ItemData,
        p: &Profile,
        loot: &str,
        price: i64,
    ) -> Value {
        if items.e["drones"].get(loot).is_some()
            && let Some((cur, v)) = shop.drone_price(items, p, loot)
            && cur == "uridium"
        {
            return v;
        }
        json!(price)
    }

    /// `owned`: a unique lot the player has, or a drone with no room left.
    fn owned(
        &self,
        shop: &Shop,
        items: &ItemData,
        settings: &lo_core::settings::Settings,
        p: &Profile,
        loot: &str,
    ) -> bool {
        shop.owned_unique(items, settings, p, loot)
            || (items.e["drones"].get(loot).is_some() && shop.drone_slots(items, p, loot) <= 0)
    }

    fn data(
        &self,
        shop: &Shop,
        items: &ItemData,
        p: &Profile,
        lot: &(String, String, String, i64, bool, i64),
        now: f64,
    ) -> Value {
        let (loot, group, kind, count, instant, price) = lot;
        let mine = self.bid_of(p, kind, loot, now);
        let lead = mine > 0;
        let name = if lead {
            p.d["pilot"].get("userName").cloned().unwrap_or(json!(""))
        } else {
            json!("")
        };
        let uid = if lead {
            json!(p.user_id().unwrap_or(0))
        } else {
            json!(0)
        };
        json!({
            "_": "AuctionDataCommand", "instantBuy": instant,
            "price": self.unit_price(shop, items, p, loot, *price),
            "highestBid": mine, "highestBidderName": name, "id": loot, "myBid": mine,
            "type": kind, "highestBidderId": uid, "group": group, "amount": count,
        })
    }

    fn bid_time(&self, p: &Profile, kind: &str, loot: &str, now: f64) -> Option<(i64, i64)> {
        let key = format!("{kind}|{loot}");
        let b = &p.d["auction"]["bids"][&key];
        if b.get("end_time").and_then(num) == Some(self.period_end(kind, now) as f64) {
            Some((
                b.get("bid").and_then(Value::as_i64).unwrap_or(0),
                b.get("time").and_then(Value::as_i64).unwrap_or(0),
            ))
        } else {
            None
        }
    }

    /// `quick`: `AuctionQuickBuyRequest`, the lot at once with uridium.
    #[allow(clippy::too_many_arguments)]
    pub fn quick(
        &self,
        shop: &Shop,
        items: &ItemData,
        settings: &lo_core::settings::Settings,
        modules: &crate::ship_module::ShipModules,
        skills: &crate::skill_tree::SkillTree,
        cal: Option<&crate::event_calendar::EventCalendar>,
        p: &mut Profile,
        rng: &mut lo_core::pyrandom::Random,
        menu: &serde_json::Map<String, Value>,
        f: &Value,
        now: f64,
        log: &dyn Fn(&str),
    ) -> Vec<Msg> {
        let kind = f.get("type").and_then(Value::as_str).unwrap_or("");
        let loot = f.get("lootId").and_then(Value::as_str).unwrap_or("");
        let lot = self
            .lots()
            .into_iter()
            .find(|(l, _, t, _, _, _)| l == loot && t == kind);
        let fail = |key: &str| {
            vec![(
                "AuctionQuickBuyCommand".to_string(),
                json!({"success": false, "stack": shop.stack_msg(key)}),
            )]
        };
        let Some(lot) = lot else {
            return fail("auction_buy_instant_invalid");
        };
        if !lot.4 || lot.5 == 0 {
            return fail("auction_buy_instant_invalid");
        }
        if self.owned(shop, items, settings, p, loot) {
            return fail(if items.e["drones"].get(loot).is_some() {
                "drone_have_max"
            } else {
                "items_shop_error_ship_contains_ship"
            });
        }
        let price = self
            .unit_price(shop, items, p, loot, lot.5)
            .as_i64()
            .unwrap_or(0);
        let need = [("currency_uridium".to_string(), price)];
        if crate::inventory::spend(items, p, &need, "buy_SPECIAL", loot).is_none() {
            return fail("not_enough_uridium");
        }
        log(&format!(
            "   auction instant buy: {loot} x{} ({price} U)",
            lot.3
        ));
        if let Some(old) = self.bid_time(p, kind, loot, now)
            && old.0 > 0
        {
            if let Some(b) = p.d["auction"]["bids"].as_object_mut() {
                b.shift_remove(&format!("{kind}|{loot}"));
                p.mark_dirty();
            }
            crate::ranks::gain_currency(p, "credits", old.0, Some("auction_bookMoneyBack"), loot);
        }
        let mut msgs: Vec<Msg> = vec![(
            "AuctionQuickBuyCommand".to_string(),
            json!({"success": true, "stack": shop.stack_msg("empty")}),
        )];
        // the quick-buy reply carries the lot list only (Auction.list_cmd, not the flag)
        msgs.extend(
            self.list_cmd(shop, items, settings, p, now)
                .into_iter()
                .take(1),
        );
        msgs.extend(shop.money_msgs(items, p));
        msgs.extend(
            shop.reward(
                items, modules, skills, settings, cal, p, rng, menu, loot, lot.3, 1, now, log,
            )
            .unwrap_or_default(),
        );
        msgs
    }

    /// `bid`: `AuctionBidRequest` (virtual rivals off: the lot's top is the player's own bid).
    #[allow(clippy::too_many_arguments)]
    pub fn bid(
        &self,
        shop: &Shop,
        items: &ItemData,
        settings: &lo_core::settings::Settings,
        p: &mut Profile,
        f: &Value,
        now: f64,
        log: &dyn Fn(&str),
    ) -> Vec<Msg> {
        let kind = f.get("type").and_then(Value::as_str).unwrap_or("");
        let loot = f.get("lootId").and_then(Value::as_str).unwrap_or("");
        let lot = self
            .lots()
            .into_iter()
            .find(|(l, _, t, _, _, _)| l == loot && t == kind);
        let empty = json!({
            "_": "AuctionDataCommand", "instantBuy": false, "price": 0, "highestBid": 0,
            "highestBidderName": "", "id": "", "myBid": 0, "type": "", "highestBidderId": 0,
            "group": "", "amount": 0,
        });
        let fail = |stack: Value, p: &Profile| -> Vec<Msg> {
            let mut out = vec![(
                "AuctionBidCommand".to_string(),
                json!({"success": false, "myBid": empty, "curBid": empty, "stack": stack}),
            )];
            out.extend(self.list_cmd(shop, items, settings, p, now));
            out
        };
        let Some(lot) = lot else {
            return fail(shop.stack_msg("auction_error_generic"), p);
        };
        let rec = self.bid_time(p, kind, loot, now);
        if self.owned(shop, items, settings, p, loot) && rec.is_none() {
            let key = if items.e["drones"].get(loot).is_some() {
                "drone_have_max"
            } else {
                "items_shop_error_ship_contains_ship"
            };
            return fail(shop.stack_msg(key), p);
        }
        let price = f.get("price").and_then(num).unwrap_or(0.0) as i64;
        let mine = rec.map_or(0, |r| r.0);
        let min_bid = self.d["min_bid"].as_i64().unwrap_or(0);
        let increase = self.d["increase"].as_i64().unwrap_or(0);
        let top = mine;
        if price < min_bid || price <= top || (mine > 0 && price < mine + increase) {
            let shown = thousands(increase);
            let stack = shop.stack_msg_args(
                "auction_bid_minBid_not_reached",
                &[("_MINIMUM_BID_", &shown)],
            );
            return fail(stack, p);
        }
        let need = [("currency_credits".to_string(), price - mine)];
        if crate::inventory::spend(items, p, &need, "buy_SPECIAL", loot).is_none() {
            return fail(shop.stack_msg("auction_bid_credits_to_little"), p);
        }
        {
            if !p.d["auction"].is_object() {
                p.d["auction"] = json!({});
            }
            if !p.d["auction"]["bids"].is_object() {
                p.d["auction"]["bids"] = json!({});
            }
            p.d["auction"]["bids"][format!("{kind}|{loot}")] = json!({
                "bid": price, "end_time": self.period_end(kind, now), "time": now as i64,
            });
            p.mark_dirty();
        }
        log(&format!("   auction bid: {kind} {loot} {price} credits"));
        let cur = self.data(shop, items, p, &lot, now);
        let mut out = vec![(
            "AuctionBidCommand".to_string(),
            json!({"success": true, "myBid": cur, "curBid": cur,
                   "stack": shop.stack_msg("auction_bid_saved")}),
        )];
        out.extend(self.list_cmd(shop, items, settings, p, now));
        out.extend(shop.money_msgs(items, p));
        out
    }

    /// `list_cmd`: `AuctionListCommand`, then the confirmation-mail flag.
    pub fn list_cmd(
        &self,
        shop: &Shop,
        items: &ItemData,
        settings: &lo_core::settings::Settings,
        p: &Profile,
        now: f64,
    ) -> Vec<Msg> {
        let lots = self.lots();
        let list: Vec<Value> = lots
            .iter()
            .filter(|l| !self.owned(shop, items, settings, p, &l.0))
            .map(|l| self.data(shop, items, p, l, now))
            .collect();
        let my_bids: Vec<Value> = lots
            .iter()
            .filter(|l| self.bid_of(p, &l.2, &l.0, now) > 0)
            .map(|l| self.data(shop, items, p, l, now))
            .collect();
        let flag = p.d["auction"]
            .get("confirm_mail")
            .is_some_and(lo_core::settings::truthy);
        vec![
            (
                "AuctionListCommand".to_string(),
                json!({
                    "weekSubSec": self.period_end("week", now) - now as i64,
                    "hourSubSec": self.period_end("hour", now) - now as i64,
                    "daySubSec": self.period_end("day", now) - now as i64,
                    "historyList": [],
                    "myBidList": my_bids,
                    "auctionList": list,
                }),
            ),
            ("GetNamFlagCommand".to_string(), json!({"open": flag})),
        ]
    }

    /// `bid_rec`/`bid_of`: the player's bid in this period (0 when none).
    pub fn bid_of(&self, p: &Profile, kind: &str, loot: &str, now: f64) -> i64 {
        let key = format!("{kind}|{loot}");
        let b = &p.d["auction"]["bids"][&key];
        if b.get("end_time").and_then(num) == Some(self.period_end(kind, now) as f64) {
            b.get("bid").and_then(Value::as_i64).unwrap_or(0)
        } else {
            0
        }
    }
}

/// `'{:,}'.format(n)`: thousands separators.
fn thousands(n: i64) -> String {
    let digits = n.abs().to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    if n < 0 { format!("-{out}") } else { out }
}
