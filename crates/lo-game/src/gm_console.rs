//! GM console (`gm_console.py`), with the panel's setting off: both requests log the refusal and answer nothing, as
//! the fork does. The enabled console (commands and their init list) comes next.

use crate::bundles::Msg;
use lo_core::settings::Settings;

#[derive(Default)]
pub struct GmConsole;

impl GmConsole {
    pub fn new() -> GmConsole {
        GmConsole
    }

    pub fn handle(&self, name: &str, settings: &Settings, log: &dyn Fn(&str)) -> Option<Vec<Msg>> {
        if !matches!(name, "CCInitRequest" | "CCommandRequest") {
            return None;
        }
        if settings.switch("gm_console") {
            return None;
        }
        log(&format!(
            "   GM console off (panel: Developer > GM console): {name}"
        ));
        Some(Vec::new())
    }
}
