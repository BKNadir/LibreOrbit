//! Daily reward windows (`daily_rewards.py`), first part: the Monthly Deluxe claim without a subscription answers the
//! day info with no day (-1) and nothing claimed.

use crate::bundles::Msg;
use lo_save::Profile;
use serde_json::json;

#[derive(Default)]
pub struct DailyRewards;

impl DailyRewards {
    pub fn new() -> DailyRewards {
        DailyRewards
    }

    pub fn handles(name: &str) -> bool {
        name == "MonthlyDeluxeClaimRequest"
    }

    pub fn handle(&self, name: &str, p: &mut Profile) -> Vec<Msg> {
        let _ = (name, p);
        // no `monthly_deluxe` in the profile: `deluxe_day` is -1, so the day info says nothing is claimable
        vec![(
            "MonthlyDeluxeDayInfoCommand".to_string(),
            json!({"today": -1, "daysClaimed": [], "isClaimable": false}),
        )]
    }
}
