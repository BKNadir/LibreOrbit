//! `alien.py`'s abilities used by the map's aliens: summons (on hit, at an HP threshold, periodic, on death),
//! the threshold kamikaze and the low-HP flight with repair. The visual effects (red glow, swarm) are not sent yet.

use crate::Pos;
use crate::alien::{AlienEntity, AlienKind, FleeState};
use crate::state::MapState;
use lo_core::{EntityId, PlayerId};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};

fn f(v: &Value) -> f64 {
    v.as_f64().unwrap_or(0.0)
}

fn i(v: &Value) -> i64 {
    v.as_i64().unwrap_or(0)
}

/// The facts of one alien a decision needs, copied out so the state can be changed afterwards.
struct Facts {
    name: String,
    hp: i64,
    max_hp: i64,
    shield: i64,
    abilities: Value,
    ab: HashMap<String, f64>,
    children: HashSet<EntityId>,
    next_summon: f64,
    kamikaze_at: Option<f64>,
    kamikaze_approach: Option<f64>,
    flee: Option<FleeState>,
    last_hit: f64,
    engaged: Option<PlayerId>,
    summoned: bool,
    speed: f64,
    pos: Pos,
}

impl MapState {
    fn facts(&self, id: EntityId, now: f64) -> Option<Facts> {
        let a = self.aliens.get(&id)?;
        Some(Facts {
            name: a.kind.name.clone(),
            hp: a.hp,
            max_hp: a.max_hp.max(1),
            shield: a.shield,
            abilities: a.kind.abilities.clone(),
            ab: a.ab.clone(),
            children: a.children.clone(),
            next_summon: a.next_summon,
            kamikaze_at: a.kamikaze_at,
            kamikaze_approach: a.kamikaze_approach,
            flee: a.flee.clone(),
            last_hit: a.last_hit,
            engaged: a.engaged,
            summoned: a.summoned,
            speed: a.kind.speed,
            pos: a.pos(now),
        })
    }

    /// `alien.emp`: an EMP pulse to that player (`SessionMsg::Emp`).
    fn send_emp(&self, player: PlayerId, name: &str) {
        self.send_msg(
            player,
            crate::msg::SessionMsg::Emp {
                name: name.to_string(),
            },
        );
    }

    /// A player's position at `now`.
    pub(crate) fn player_pos(&self, player: PlayerId, now: f64) -> Option<Pos> {
        self.pos_of(player, now)
    }

    /// The alien was hit and survived (`alien.Abilities.on_hit`): the HP-threshold and on-hit summons, the
    /// kamikaze's trigger.
    pub(crate) fn on_alien_hit(&mut self, id: EntityId, player: PlayerId, now: f64) {
        let Some(x) = self.facts(id, now) else {
            return;
        };
        if !x.abilities.is_object() {
            return;
        }
        // emp_on_shield_down: an EMP pulse each time the shield runs out (Obscured Mimesis); critical_emp: once
        // at hp_ratio (Spookfish) — `alien.on_hit`.
        if x.abilities.get("emp_on_shield_down").is_some() && x.hp > 0 {
            if x.shield > 0 {
                if let Some(a) = self.aliens.get_mut(&id) {
                    a.ab.remove("emp_shield");
                }
            } else if !x.ab.contains_key("emp_shield") {
                if let Some(a) = self.aliens.get_mut(&id) {
                    a.ab.insert("emp_shield".into(), now);
                }
                self.send_emp(player, &x.name);
            }
        }
        if let Some(c) = x.abilities.get("critical_emp")
            && !x.ab.contains_key("emp_critical")
            && x.hp > 0
            && (x.hp as f64) <= (x.max_hp as f64) * f(&c["hp_ratio"])
        {
            if let Some(a) = self.aliens.get_mut(&id) {
                a.ab.insert("emp_critical".into(), now);
            }
            self.send_emp(player, &x.name);
        }
        let mut schedule: Vec<(f64, String, usize)> = Vec::new();
        // summon_at_hp_threshold: once per entry when the HP falls to its ratio.
        for (k, c) in x.abilities["summon_at_hp_threshold"]
            .as_array()
            .into_iter()
            .flatten()
            .enumerate()
        {
            let key = format!("esik_{k}");
            let ratio = f(&c["ratio"]);
            if !x.ab.contains_key(&key) && x.hp > 0 && (x.hp as f64) <= (x.max_hp as f64) * ratio {
                schedule.push((
                    now,
                    c["type"].as_str().unwrap_or("").to_string(),
                    i(&c["count"]).max(0) as usize,
                ));
                if let Some(a) = self.aliens.get_mut(&id) {
                    a.ab.insert(key, now);
                }
            }
        }
        // summon_on_hit: the first summon waits after a calm period; then the wave and its cooldown.
        if let Some(v) = x.abilities.get("summon_on_hit").filter(|v| v.is_object()) {
            let first = f(&v["first_cooldown_sec"]);
            let calm = f(&v["calm_sec"]);
            let last = x.ab.get("summon_hit").copied().unwrap_or(-1e18);
            let quiet = now - last > calm;
            let tip = v["type"].as_str().unwrap_or("").to_string();
            let max = i(&v["max_count"]).max(1);
            let live = self.live_children(id, &tip);
            let room = max - live;
            if first > 0.0 && quiet {
                if let Some(a) = self.aliens.get_mut(&id) {
                    a.next_summon = now + first;
                    a.ab.insert("summon_hit".into(), now);
                }
                schedule.push((now + first, tip, 1));
            } else if now >= x.next_summon && room > 0 && !tip.is_empty() {
                let count = (room as usize).min(i(&v["count"]).max(0) as usize);
                let gap = f(&v["interval_sec"]);
                let group = v["group"]
                    .as_array()
                    .filter(|g| g.len() >= 2)
                    .map(|g| (i(&g[0]).max(1), i(&g[1]).max(1)))
                    .unwrap_or((1, 1));
                let mut delays: Vec<f64> = Vec::new();
                let mut k = 0;
                while delays.len() < count {
                    let size = rand_int(&mut self.rng, group.0, group.1) as usize;
                    for _ in 0..size {
                        delays.push(k as f64 * gap);
                    }
                    k += 1;
                }
                delays.truncate(count);
                let last_delay = delays.last().copied().unwrap_or(0.0);
                for d in &delays {
                    schedule.push((now + d, tip.clone(), 1));
                }
                if let Some(a) = self.aliens.get_mut(&id) {
                    a.next_summon = now + f(&v["cooldown_sec"]).max(last_delay + gap);
                    a.ab.insert("summoned".into(), 1.0);
                    a.ab.insert("summon_hit".into(), now);
                }
            }
        }
        // kamikaze_threshold: below the ratio, it waits then runs at the player.
        if let Some(t) = x
            .abilities
            .get("kamikaze_threshold")
            .filter(|v| v.is_object())
            && x.kamikaze_at.is_none()
            && x.hp > 0
            && (x.hp as f64) <= x.max_hp as f64 * f(&t["ratio"])
            && let Some(a) = self.aliens.get_mut(&id)
        {
            a.kamikaze_at = Some(now + f(&t["wait_sec"]));
            a.engaged = Some(player);
        }
        for (due, tip, count) in schedule {
            if tip.is_empty() || count == 0 {
                continue;
            }
            if let Some(a) = self.aliens.get_mut(&id) {
                for _ in 0..count {
                    a.pending.push((due, tip.clone()));
                }
            }
        }
    }

    /// The helpers of `parent` of this tip still alive.
    fn live_children(&self, parent: EntityId, tip: &str) -> i64 {
        self.aliens
            .get(&parent)
            .map(|a| {
                a.children
                    .iter()
                    .filter(|c| {
                        self.aliens
                            .get(c)
                            .is_some_and(|x| x.kind.tip == tip && x.hp > 0)
                    })
                    .count() as i64
            })
            .unwrap_or(0)
    }

    /// `alien.spawn_on_death`.
    pub(crate) fn alien_spawn_on_death(&mut self, kind: &AlienKind, pos: Pos, now: f64) {
        for c in kind.abilities["spawn_on_death"]
            .as_array()
            .into_iter()
            .flatten()
        {
            let tip = c["type"].as_str().unwrap_or("").to_string();
            let count = i(&c["count"]).max(0);
            for _ in 0..count {
                if let Some(kind) = self.kinds.get(&tip).cloned() {
                    self.new_summon(&kind, pos, now, None);
                }
            }
        }
    }

    /// A summon around its parent (`alien.summon`): 300 units away, attacking the parent's target.
    pub(crate) fn spawn_summon(&mut self, parent: EntityId, tip: &str, now: f64) {
        let Some(x) = self.facts(parent, now) else {
            return;
        };
        let Some(kind) = self.kinds.get(tip).cloned() else {
            return;
        };
        let id = self.new_summon(&kind, x.pos, now, x.engaged);
        if let (Some(id), Some(a)) = (id, self.aliens.get_mut(&parent)) {
            a.children.insert(id);
        }
    }

    fn new_summon(
        &mut self,
        kind: &AlienKind,
        around: Pos,
        now: f64,
        player: Option<PlayerId>,
    ) -> Option<EntityId> {
        let id = EntityId(self.next_entity());
        let a = self.rng.uniform(0.0, 1.0) * std::f64::consts::TAU;
        let pos = Pos::new(around.x + a.cos() * 300.0, around.y + a.sin() * 300.0);
        let mut e = AlienEntity::new(id, kind.clone(), pos);
        e.summoned = true;
        e.engaged = player;
        e.next_think = now;
        self.aliens.insert(id, e);
        Some(id)
    }

    /// Per-tick abilities: the pending summons, the periodic summon while fighting, the kamikaze and the low-HP flight.
    pub(crate) fn abilities_step(&mut self, now: f64) {
        let ids: Vec<EntityId> = self.aliens.keys().copied().collect();
        let mut spawns: Vec<(EntityId, String)> = Vec::new();
        for id in &ids {
            let Some(x) = self.facts(*id, now) else {
                continue;
            };
            {
                let Some(a) = self.aliens.get_mut(id) else {
                    continue;
                };
                a.pending.retain(|(due, tip)| {
                    if *due <= now {
                        spawns.push((*id, tip.clone()));
                        false
                    } else {
                        true
                    }
                });
            }
            // periodic_summon: while fighting, every cooldown_sec, within each type's live limit.
            if let Some(p) = x.abilities.get("periodic_summon").filter(|v| v.is_object())
                && x.engaged.is_some()
                && now >= x.ab.get("periodic").copied().unwrap_or(0.0)
            {
                let mut due: Vec<(String, i64)> = Vec::new();
                for e in p["summons"].as_array().into_iter().flatten() {
                    let tip = e["type"].as_str().unwrap_or("").to_string();
                    let max = i(&e["max_count"]).max(0);
                    let live = x
                        .children
                        .iter()
                        .filter(|c| {
                            self.aliens
                                .get(c)
                                .is_some_and(|x| x.kind.tip == tip && x.hp > 0)
                        })
                        .count() as i64;
                    let room = max - live;
                    if room > 0 && !tip.is_empty() {
                        due.push((tip, room.min(i(&e["count"]).max(0))));
                    }
                }
                if let Some(a) = self.aliens.get_mut(id) {
                    a.ab.insert("periodic".into(), now + f(&p["cooldown_sec"]));
                    for (tip, n) in due {
                        for _ in 0..n {
                            a.pending.push((now, tip.clone()));
                        }
                    }
                }
            }
        }
        for (parent, tip) in spawns {
            self.spawn_summon(parent, &tip, now);
        }
        self.kamikaze_step(now);
        self.flee_step(now);
    }

    fn kamikaze_step(&mut self, now: f64) {
        let ids: Vec<EntityId> = self.aliens.keys().copied().collect();
        for id in ids {
            let Some(x) = self.facts(id, now) else {
                continue;
            };
            if !x
                .abilities
                .get("kamikaze_threshold")
                .is_some_and(Value::is_object)
            {
                continue;
            }
            let Some(until) = x.kamikaze_at else {
                continue;
            };
            if now < until {
                continue;
            }
            let Some(player) = x.engaged else {
                continue;
            };
            let t = x.abilities["kamikaze_threshold"].clone();
            if x.kamikaze_approach.is_none()
                && let Some(a) = self.aliens.get_mut(&id)
            {
                a.kamikaze_approach = Some(now + f(&t["approach_sec"]));
                a.next_think = now;
            }
            let Some(ppos) = self.player_pos(player, now) else {
                continue;
            };
            if x.pos.distance(ppos) <= f(&t["radius"]) {
                let damage = (x.hp as f64 * f(&t["damage_hp_ratio"])) as i64;
                self.kamikaze_explode(id, player, damage, now);
            } else if x.kamikaze_approach.is_some_and(|t| now >= t)
                && let Some(a) = self.aliens.get_mut(&id)
            {
                a.kamikaze_at = Some(now + f(&t["wait_sec"]));
                a.kamikaze_approach = None;
            }
        }
    }

    fn kamikaze_explode(&mut self, id: EntityId, player: PlayerId, damage: i64, now: f64) {
        let Some(dead) = self.aliens.remove(&id) else {
            return;
        };
        let pos = dead.pos(now);
        let ship = self.ship_id_of(player);
        let (died, hp, shield) = self.hit(player, damage, now);
        if let Some(ship) = ship {
            self.send_packets(
                player,
                vec![crate::msg::OutPacket {
                    class: "AttackHitCommand",
                    data: json!({
                        "attackType": {"_": "AttackTypeModule", "attackTypeValue": 0},
                        "attackerId": id.0, "victimId": ship.0,
                        "victimHitpoints": hp, "victimShield": shield, "victimNanoHull": 0,
                        "damage": damage, "skilled": false, "strike": false, "cannonType": 0,
                    }),
                }],
            );
            self.send_packets(
                player,
                vec![crate::msg::OutPacket {
                    class: "ShipDestroyedCommand",
                    data: json!({"destroyedUserId": id.0, "explosionTypeId": 0}),
                }],
            );
            if died {
                self.send_packets(
                    player,
                    vec![crate::msg::OutPacket {
                        class: "ShipDestroyedCommand",
                        data: json!({"destroyedUserId": ship.0, "explosionTypeId": 0}),
                    }],
                );
            }
        }
        self.forget_alien(id, player);
        if !dead.summoned {
            self.schedule_respawn(id, &dead.kind, pos, now);
        }
    }

    fn flee_step(&mut self, now: f64) {
        let low = self.low_hp.clone();
        if !low.is_object() {
            return;
        }
        let ratio = f(&low["ratio"]);
        let return_ratio = f(&low["return_ratio"]);
        let regen = &low["regeneration"];
        let hp_sec = f(&regen["hp_ratio_per_sec"]);
        let cooldown = f(&regen["cooldown_sec"]);
        let ids: Vec<EntityId> = self.aliens.keys().copied().collect();
        for id in ids {
            let Some(x) = self.facts(id, now) else {
                continue;
            };
            if x.summoned || x.speed <= 0.0 {
                continue;
            }
            if x.flee.is_none() {
                // `flee_repair` (Terror Mimesis): flees at each HP ratio, once per ratio; the others use the
                // map's low-HP ratio (`alien.flees`).
                if let Some(fr) = x.abilities.get("flee_repair") {
                    let ratios: Vec<f64> = fr["ratios"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .map(f)
                        .collect();
                    let crossed: Vec<f64> = ratios
                        .iter()
                        .copied()
                        .filter(|r| {
                            x.hp > 0
                                && (x.hp as f64) <= (x.max_hp as f64) * r
                                && !x.ab.contains_key(&format!("flee_{r}"))
                        })
                        .collect();
                    if crossed.is_empty() {
                        continue;
                    }
                    if let Some(a) = self.aliens.get_mut(&id) {
                        for r in &crossed {
                            a.ab.insert(format!("flee_{r}"), now);
                        }
                    }
                } else if x.hp <= 0 || (x.hp as f64) >= x.max_hp as f64 * ratio {
                    continue;
                }
                let Some(player) = x.engaged else {
                    continue;
                };
                let Some(ppos) = self.player_pos(player, now) else {
                    continue;
                };
                let (w, h) = self.map_size;
                let target = if w > 0.0 && h > 0.0 {
                    Pos::new(
                        if x.pos.x < ppos.x { 600.0 } else { w - 600.0 },
                        if x.pos.y < ppos.y { 600.0 } else { h - 600.0 },
                    )
                } else {
                    Pos::new(x.pos.x * 2.0 - ppos.x, x.pos.y * 2.0 - ppos.y)
                };
                let ms = self
                    .aliens
                    .get_mut(&id)
                    .map(|a| {
                        a.flee = Some(FleeState {
                            target,
                            reload: 0.0,
                            park: false,
                        });
                        a.mover.go(target.x, target.y, x.speed, now, None)
                    })
                    .unwrap_or(0);
                self.send_move_alien(id, target, ms);
                continue;
            }
            let Some(st) = x.flee.clone() else {
                continue;
            };
            if !st.park {
                if x.pos.distance(st.target) > 150.0
                    && now >= {
                        let a = self.aliens.get(&id);
                        a.map(|a| a.mover.t1).unwrap_or(0.0)
                    }
                {
                    let ms = self
                        .aliens
                        .get_mut(&id)
                        .map(|a| a.mover.go(st.target.x, st.target.y, x.speed, now, None))
                        .unwrap_or(0);
                    self.send_move_alien(id, st.target, ms);
                } else if x.pos.distance(st.target) <= 150.0
                    && let Some(a) = self.aliens.get_mut(&id)
                {
                    a.flee.as_mut().expect("flee").park = true;
                    a.engaged = None;
                }
                continue;
            }
            if x.hp as f64 >= x.max_hp as f64 * return_ratio {
                if let Some(a) = self.aliens.get_mut(&id) {
                    a.flee = None;
                    a.next_think = now;
                }
                continue;
            }
            if now >= st.reload && now - x.last_hit >= cooldown && hp_sec > 0.0 {
                let gain = (x.max_hp as f64 * hp_sec) as i64;
                if let Some(a) = self.aliens.get_mut(&id) {
                    a.hp = (a.hp + gain).min(x.max_hp);
                    if let Some(st) = a.flee.as_mut() {
                        st.reload = now + 1.0;
                    }
                }
            }
        }
    }

    fn send_move_alien(&self, id: EntityId, to: Pos, ms: i64) {
        let observers: Vec<PlayerId> = self.alien_observers(id);
        let packet = crate::msg::OutPacket {
            class: "MoveCommand",
            data: json!({"userId": id.0, "x": to.x as i64, "y": to.y as i64, "timeToTarget": ms}),
        };
        for player in observers {
            self.send_packets(player, vec![packet.clone()]);
        }
    }
}

/// `random.randint` for the summon groups.
fn rand_int(rng: &mut lo_core::Rng, a: i64, b: i64) -> i64 {
    rng.int(a, b)
}
