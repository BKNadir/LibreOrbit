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
    ) -> Value {
        let (loot, group, kind, count, instant, price) = lot;
        json!({
            "_": "AuctionDataCommand", "instantBuy": instant,
            "price": self.unit_price(shop, items, p, loot, *price),
            "highestBid": 0, "highestBidderName": "", "id": loot, "myBid": 0,
            "type": kind, "highestBidderId": 0, "group": group, "amount": count,
        })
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
            .map(|l| self.data(shop, items, p, l))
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
                    "myBidList": [],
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
