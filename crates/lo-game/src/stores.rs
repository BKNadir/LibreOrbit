//! The event stores (`stores.py`) outside their events: the "buy now" buttons open the shop, the exchanges answer
//! "insufficient resources", and the Return of Hero / A New Hope actions and the returnee claim stay silent.

use crate::bundles::Msg;
use crate::shop::Shop;
use lo_save::Profile;
use serde_json::Value;

#[derive(Default)]
pub struct Stores;

impl Stores {
    pub fn new() -> Stores {
        Stores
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
                | "EventReturnOfHeroActionRequest"
                | "EventANewHopeActionRequest"
        )
    }

    fn open_shop(text: &str) -> Vec<Msg> {
        vec![
            (
                "ExpeditionBuyTicketCommand".to_string(),
                serde_json::json!({
                    "result": false,
                    "stack": {"_": "BaseStackCommand", "type": 0, "enumBaseKey": 0,
                              "stringBasekey": "", "argsList": []},
                }),
            ),
            Shop::screen(text),
        ]
    }

    pub fn handle(&self, name: &str, f: &Value, p: &mut Profile) -> Vec<Msg> {
        let _ = (f, p);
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
                serde_json::json!({}),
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
            _ => Vec::new(),
        }
    }
}
