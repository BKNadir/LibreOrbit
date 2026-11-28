//! The client's settings requests (`Profile.apply`'s `SETTINGS_REQUESTS`): each module is written into
//! `profile.settings`, the window one renames `minimapScale` to `minmapScale` (the module's spelling) and clears
//! `notSet`. `DisplaySettingsRequest` (an achievement and the shortcut bars' `MenuInitializationCommand`) and
//! `ResetSettingsRequest` (the seed's key bindings) are not ported yet.

use lo_save::Profile;
use serde_json::Value;

/// The module of `UserSettingsCommand` a request writes (`SETTINGS_REQUESTS`).
pub fn module_of(name: &str) -> Option<&'static str> {
    match name {
        "GameplaySettingsRequest" => Some("gameplaySettingsModule"),
        "DisplaySettingsRequest" => Some("displaySettingsModule"),
        "AudioSettingsRequest" => Some("audioSettingsModule"),
        "QualitySettingsRequest" => Some("qualitySettingsModule"),
        "QuestSettingsRequest" => Some("questSettingsModule"),
        "WindowSettingsRequest" => Some("windowSettingsModule"),
        _ => None,
    }
}

/// The window fields a `UIWindowUpdateRequest` writes (`WINDOW_KEYS`).
pub const WINDOW_KEYS: [&str; 5] = ["posX", "posY", "width", "height", "maximized"];

/// `Profile.apply`: writes the request into the profile; false for a request it does not handle.
pub fn apply(p: &mut Profile, name: &str, f: &Value) -> bool {
    if name == "UIWindowUpdateRequest" {
        let item = f.get("itemId").and_then(Value::as_str);
        for bar in p.d["ui"]["featureBars"]
            .as_array_mut()
            .into_iter()
            .flatten()
        {
            for it in bar["featureBarItems"].as_array_mut().into_iter().flatten() {
                if it.get("itemId").and_then(Value::as_str) == item {
                    for k in WINDOW_KEYS {
                        if let Some(v) = f.get(k) {
                            it[k] = v.clone();
                        }
                    }
                }
            }
        }
        p.mark_dirty();
        return true;
    }
    let Some(key) = module_of(name) else {
        return false;
    };
    if !p.d["settings"].is_object() {
        p.d["settings"] = serde_json::json!({});
    }
    let mods = p.d["settings"].as_object_mut().expect("settings");
    let modv = mods
        .entry(key.to_string())
        .or_insert_with(|| serde_json::json!({}));
    if !modv.is_object() {
        *modv = serde_json::json!({});
    }
    let modv = modv.as_object_mut().expect("module");
    if let Some(o) = f.as_object() {
        for (k, v) in o {
            if !k.starts_with('_') {
                modv.insert(k.clone(), v.clone());
            }
        }
    }
    if name == "WindowSettingsRequest"
        && let Some(scale) = f.get("minimapScale")
    {
        // the module's key is misspelt in the client
        modv.insert("minmapScale".into(), scale.clone());
    }
    if modv.contains_key("notSet") {
        modv.insert("notSet".into(), Value::Bool(false));
    }
    p.mark_dirty();
    true
}
