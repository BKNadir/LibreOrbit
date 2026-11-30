//! The portals the systems add to a map (`world.extra_gates`): their placement (`fit_gate`) and the shared sizes.
//! The systems' own rules live in their modules (`arena.rs`, `expedition.rs`, `vortex.rs`).

use serde_json::Value;

/// `galaxy_gates.MAP_W/MAP_H`: the standard map size.
pub const MAP_W: i64 = 21000;
pub const MAP_H: i64 = 13100;
/// `world.PORTAL_MARGIN` / `world.PORTAL_GAP`.
pub const PORTAL_MARGIN: i64 = 800;
pub const PORTAL_GAP: f64 = 700.0;
/// `galaxy_gates.HOME_MAP`: company -> X-1.
pub const HOME_MAP: [(i64, i64); 3] = [(1, 1), (2, 5), (3, 9)];

pub fn home_map(faction: Option<i64>) -> i64 {
    faction
        .and_then(|f| HOME_MAP.iter().find(|(k, _)| *k == f).map(|(_, m)| *m))
        .unwrap_or(5)
}

fn num(v: &Value) -> f64 {
    v.as_f64().unwrap_or(0.0)
}

/// `world.fit_gate`: the portal is within the map bounds and not on top of another portal; `design_pos` is the
/// design's recorded position (`map_layout.design_spot`), which wins. The portals deliberately lined up side by side
/// (`in_place`, Echoes Command Hall) are not shifted.
pub fn fit_gate(
    design_pos: Option<(f64, f64)>,
    map_w: i64,
    map_h: i64,
    gates: &[Value],
    g: Value,
) -> Value {
    let m = PORTAL_MARGIN as f64;
    let (px, py) = design_pos.unwrap_or((num(&g["x"]), num(&g["y"])));
    let mut x = px.clamp(m, map_w as f64 - m);
    let mut y = py.clamp(m, map_h as f64 - m);
    let in_place = g.get("in_place").is_some_and(lo_core::settings::truthy);
    for _ in 0..if in_place { 0 } else { 12 } {
        let hit = gates.iter().any(|o| {
            o["gateId"].as_i64() != g["gateId"].as_i64()
                && (num(&o["x"]) - x).hypot(num(&o["y"]) - y) < PORTAL_GAP
        });
        if !hit {
            break;
        }
        if x == m || x == map_w as f64 - m {
            y = (y + if y < map_h as f64 / 2.0 {
                PORTAL_GAP
            } else {
                -PORTAL_GAP
            })
            .clamp(m, map_h as f64 - m);
        } else if y == m || y == map_h as f64 - m {
            x = (x + if x < map_w as f64 / 2.0 {
                PORTAL_GAP
            } else {
                -PORTAL_GAP
            })
            .clamp(m, map_w as f64 - m);
        } else {
            x += if x < map_w as f64 / 2.0 {
                PORTAL_GAP
            } else {
                -PORTAL_GAP
            };
        }
    }
    let mut out = g;
    if let Some(o) = out.as_object_mut() {
        o.insert("x".into(), serde_json::json!(x.trunc() as i64));
        o.insert("y".into(), serde_json::json!(y.trunc() as i64));
    }
    out
}

/// `map_links.jumpgate_create`: the `JumpgateCreateCommand` of an extra portal (design-less portals are not drawn).
pub fn jumpgate_create(g: &Value) -> Option<(String, Value)> {
    g.get("designId")?;
    Some((
        "JumpgateCreateCommand".to_string(),
        serde_json::json!({
            "gateId": g["gateId"],
            "factionId": g.get("factionId").cloned().unwrap_or(serde_json::json!(0)),
            "designId": g.get("designId").cloned().unwrap_or(serde_json::json!(1)),
            "x": g["x"], "y": g["y"],
            "isVisibleOnMinimap": true, "showBubble": true, "decoratorAssetTypes": [],
        }),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_portal_is_kept_inside_the_map() {
        let g = fit_gate(
            None,
            MAP_W,
            MAP_H,
            &[],
            json!({"gateId": 2, "x": 0, "y": 0}),
        );
        assert_eq!(g["x"].as_i64(), Some(PORTAL_MARGIN));
        assert_eq!(g["y"].as_i64(), Some(PORTAL_MARGIN));
    }

    #[test]
    fn the_design_position_wins_and_collisions_shift() {
        let gates = vec![json!({"gateId": 1, "x": 5000, "y": 5000})];
        let g = fit_gate(
            Some((5000.0, 5000.0)),
            MAP_W,
            MAP_H,
            &gates,
            json!({"gateId": 2, "x": 0, "y": 0}),
        );
        assert_ne!(g["x"].as_i64(), Some(5000));
        assert_eq!(g["y"].as_i64(), Some(5000));
    }

    #[test]
    fn an_in_place_portal_is_not_shifted() {
        let gates = vec![json!({"gateId": 1, "x": 5000, "y": 5000})];
        let g = fit_gate(
            None,
            MAP_W,
            MAP_H,
            &gates,
            json!({"gateId": 2, "x": 5000, "y": 5000, "in_place": true}),
        );
        assert_eq!(g["x"].as_i64(), Some(5000));
        assert_eq!(g["y"].as_i64(), Some(5000));
    }
}
