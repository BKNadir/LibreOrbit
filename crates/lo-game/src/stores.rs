//! The event stores (`stores.py`) outside their events: the "buy now" buttons open the shop, the exchanges answer
//! "insufficient resources", the Return of Hero / A New Hope actions and the returnee claim stay silent, and the
//! Returnee Login window's menu item is hidden.

use crate::bundles::Msg;
use crate::event_calendar::EventCalendar;
use crate::login_markers::LoginMarkers;
use crate::shop::Shop;
use lo_core::GameData;
use lo_core::settings::truthy;
use lo_save::Profile;
use serde_json::{Value, json};

pub struct Stores {
    /// `stores.json`'s `returnee` (the campaign's length).
    returnee_days: i64,
}

impl Stores {
    pub fn load(data: &GameData) -> Result<Stores, String> {
        let d = data
            .raw("stores.json")
            .map_err(|e| format!("stores.json: {e}"))?;
        Ok(Stores {
            returnee_days: d["returnee"]["duration_days"].as_i64().unwrap_or(15),
        })
    }

    pub fn handles(name: &str) -> bool {
        matches!(
            name,
            "MileageMarketEventBuyRequest"
                | "MileageMarketExchangeRequest"
                | "MileageMarketPackageBuyRequest"
                | "VIPMerchantExchangeBuyRequest"
                | "VIPMerchantExchangeRequest"
                | "ReturneeLoginRewardClaimRequest"
                | "ReturneeLoginBundleBuyRequest"
                | "ReturneeLoginHideUIItemRequest"
                | "EventReturnOfHeroActionRequest"
                | "EventANewHopeActionRequest"
        )
    }

    fn open_shop(text: &str) -> Vec<Msg> {
        vec![
            (
                "ExpeditionBuyTicketCommand".to_string(),
                json!({
                    "result": false,
                    "stack": {"_": "BaseStackCommand", "type": 0, "enumBaseKey": 0,
                              "stringBasekey": "", "argsList": []},
                }),
            ),
            Shop::screen(text),
        ]
    }

    /// `stores.returnee_left`: the campaign's remaining seconds.
    fn returnee_left(&self, p: &Profile, now: f64) -> f64 {
        let start = p.d["stores"]
            .get("start")
            .and_then(Value::as_f64)
            .unwrap_or(0.0);
        0.0_f64.max(start + self.returnee_days as f64 * 86400.0 - now)
    }

    /// `stores.returnee_active`: the campaign started, is not hidden and its time is not up.
    fn returnee_active(&self, p: &Profile, now: f64) -> bool {
        let st = &p.d["stores"];
        let start = st.get("start").and_then(Value::as_f64).unwrap_or(0.0);
        start != 0.0
            && !st.get("off").is_some_and(truthy)
            && now < start + self.returnee_days as f64 * 86400.0
    }

    /// `stores.window_item`: the menu item's fields with the wanted visibility, none when the layout has no such item.
    fn window_item(
        markers: &LoginMarkers,
        cal: &EventCalendar,
        p: &Profile,
        now: f64,
        item_id: &str,
        visible: bool,
    ) -> Vec<Msg> {
        let ui = markers.ui_layout(p, cal, now, &|_| None);
        let item = ui
            .get("featureBars")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|bar| bar.get("featureBarItems").and_then(Value::as_array))
            .flatten()
            .find(|it| it.get("itemId").and_then(Value::as_str) == Some(item_id));
        let Some(item) = item else {
            return Vec::new();
        };
        let mut f = item.as_object().cloned().unwrap_or_default();
        f.remove("_");
        f.insert("visible".into(), json!(visible));
        f.insert("maximized".into(), json!(false));
        vec![("WindowItemCommand".to_string(), Value::Object(f))]
    }

    pub fn handle(
        &self,
        name: &str,
        f: &Value,
        p: &mut Profile,
        cal: &EventCalendar,
        markers: &LoginMarkers,
        now: f64,
    ) -> Vec<Msg> {
        let _ = f;
        match name {
            "MileageMarketEventBuyRequest" => {
                Self::open_shop("Mileage Packs: Shop > Extras (uridium).")
            }
            "VIPMerchantExchangeBuyRequest" => {
                Self::open_shop("VIP Merchant Packs: Shop > Extras (uridium).")
            }
            "ReturneeLoginBundleBuyRequest" => {
                Self::open_shop("Returnee Bundles: Shop > Extras (uridium).")
            }
            "MileageMarketExchangeRequest"
            | "MileageMarketPackageBuyRequest"
            | "VIPMerchantExchangeRequest" => vec![(
                "MileageMarketInsufficientResourcesCommand".to_string(),
                json!({}),
            )]
            .into_iter()
            .map(|(n, f)| {
                if name == "VIPMerchantExchangeRequest" {
                    (
                        "VIPMerchantExchangeInsufficientResourcesCommand".to_string(),
                        f,
                    )
                } else {
                    (n, f)
                }
            })
            .collect(),
            // `returnee_hide`: the campaign's window is hidden (off) once its time is up; the menu item goes hidden
            "ReturneeLoginHideUIItemRequest" => {
                if p.d.get("stores").is_none() {
                    p.d["stores"] = json!({});
                }
                let start = p.d["stores"]
                    .get("start")
                    .and_then(Value::as_f64)
                    .unwrap_or(0.0);
                if start != 0.0 && self.returnee_left(p, now) < 1.0 {
                    p.d["stores"]["off"] = json!(true);
                    p.mark_dirty();
                }
                let visible = self.returnee_active(p, now);
                Self::window_item(markers, cal, p, now, "returnee_login", visible)
            }
            _ => Vec::new(),
        }
    }
}
