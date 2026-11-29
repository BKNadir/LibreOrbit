//! Map events (`event_maps.py`), first part: the active events' map sections. The aliens, quotas, drops and
//! indicators they drive come with `world.py`; the event notice only needs [`specs`].

use crate::event_calendar::EventCalendar;
use serde_json::Value;

/// The currently open map sections of the active events -> `[(event, section)]` (`event_maps.py: specs`). A forced
/// event has all of its sections open.
pub fn specs(cal: &EventCalendar, now: f64) -> Vec<(String, Value)> {
    let mut out = Vec::new();
    for key in cal.active(now) {
        let Some(event) = cal.event(&key) else {
            continue;
        };
        let raw: Vec<&Value> = event
            .data
            .get("map")
            .filter(|m| m.is_object())
            .into_iter()
            .chain(
                event
                    .data
                    .get("map_extra")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten(),
            )
            .collect();
        for (i, section) in raw.into_iter().enumerate() {
            let Some(parsed) = event.sections.get(i) else {
                continue;
            };
            if cal.forced(&key) || cal.window(parsed, now) {
                out.push((key.clone(), section.clone()));
            }
        }
    }
    out
}
