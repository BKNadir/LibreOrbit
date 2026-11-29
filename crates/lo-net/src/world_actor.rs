//! The session's map world (`world.py`) owned by one task: the session sends commands and waits for the answers,
//! no `Arc<Mutex<World>>` remains. The actor also runs the world's 10 Hz step and writes its packets.

use crate::Game;
use lo_game::world::World;
use serde_json::Value;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{mpsc, oneshot};

/// What the session may ask the world or tell it.
pub enum WorldCmd {
    Move {
        f: Value,
        now: f64,
    },
    /// Is a box `hash` within the harvest reach? -> its type.
    CollectCheck {
        hash: String,
        now: f64,
        reply: oneshot::Sender<Option<String>>,
    },
    /// Checks the reach and takes the box atomically -> its type.
    Take {
        hash: String,
        now: f64,
        reply: oneshot::Sender<Option<String>>,
    },
    /// Is an ore `hash` within the harvest reach? -> removed.
    Harvest {
        hash: String,
        now: f64,
        reply: oneshot::Sender<bool>,
    },
    Npc {
        id: i64,
        reply: oneshot::Sender<Option<NpcInfo>>,
    },
    /// Selects a visible alien (`ShipSelectRequest`) and returns its fields.
    Select {
        id: i64,
        reply: oneshot::Sender<Option<NpcInfo>>,
    },
    NpcNames {
        reply: oneshot::Sender<Vec<String>>,
    },
    Position {
        now: f64,
        reply: oneshot::Sender<(f64, f64)>,
    },
    Stop,
}

/// The NPC fields the session needs for hostility, selection and the autopilot.
#[derive(Clone, Debug)]
pub struct NpcInfo {
    pub alive: bool,
    pub friendly: bool,
    pub name: String,
    pub model: Value,
    pub data: Value,
}

/// The session's handle to its world actor.
#[derive(Clone)]
pub struct WorldHandle {
    tx: mpsc::Sender<WorldCmd>,
}

impl WorldHandle {
    pub fn on_move(&self, f: Value, now: f64) {
        let _ = self.tx.try_send(WorldCmd::Move { f, now });
    }

    pub async fn collect_check(&self, hash: &str, now: f64) -> Option<String> {
        let (reply, rx) = oneshot::channel();
        if self
            .tx
            .send(WorldCmd::CollectCheck {
                hash: hash.to_string(),
                now,
                reply,
            })
            .await
            .is_err()
        {
            return None;
        }
        rx.await.unwrap_or(None)
    }

    pub async fn take(&self, hash: &str, now: f64) -> Option<String> {
        let (reply, rx) = oneshot::channel();
        if self
            .tx
            .send(WorldCmd::Take {
                hash: hash.to_string(),
                now,
                reply,
            })
            .await
            .is_err()
        {
            return None;
        }
        rx.await.unwrap_or(None)
    }

    pub async fn harvest(&self, hash: &str, now: f64) -> bool {
        let (reply, rx) = oneshot::channel();
        if self
            .tx
            .send(WorldCmd::Harvest {
                hash: hash.to_string(),
                now,
                reply,
            })
            .await
            .is_err()
        {
            return false;
        }
        rx.await.unwrap_or(false)
    }

    pub async fn npc(&self, id: i64) -> Option<NpcInfo> {
        let (reply, rx) = oneshot::channel();
        if self.tx.send(WorldCmd::Npc { id, reply }).await.is_err() {
            return None;
        }
        rx.await.ok().flatten()
    }

    pub async fn select(&self, id: i64) -> Option<NpcInfo> {
        let (reply, rx) = oneshot::channel();
        if self.tx.send(WorldCmd::Select { id, reply }).await.is_err() {
            return None;
        }
        rx.await.ok().flatten()
    }

    pub async fn npc_names(&self) -> Vec<String> {
        let (reply, rx) = oneshot::channel();
        if self.tx.send(WorldCmd::NpcNames { reply }).await.is_err() {
            return Vec::new();
        }
        rx.await.unwrap_or_default()
    }

    pub async fn position(&self, now: f64) -> Option<(f64, f64)> {
        let (reply, rx) = oneshot::channel();
        if self
            .tx
            .send(WorldCmd::Position { now, reply })
            .await
            .is_err()
        {
            return None;
        }
        rx.await.ok()
    }

    pub fn stop(&self) {
        let _ = self.tx.try_send(WorldCmd::Stop);
    }
}

/// Starts the world's task: one owner, a 10 Hz step, and the session's questions.
pub fn spawn(world: World, game: Arc<Game>, tx: mpsc::UnboundedSender<Vec<u8>>) -> WorldHandle {
    let (cmd_tx, mut cmd_rx) = mpsc::channel(512);
    tokio::spawn(async move {
        let mut world = world;
        let mut tick = tokio::time::interval(Duration::from_millis(100));
        tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        loop {
            tokio::select! {
                cmd = cmd_rx.recv() => {
                    let Some(cmd) = cmd else { break };
                    if handle(&mut world, &game, cmd) {
                        break;
                    }
                }
                _ = tick.tick() => {
                    let now = lo_core::pytime::now();
                    world.step(&game.world_ctx(), now);
                    for line in std::mem::take(&mut world.log) {
                        game.log(&line);
                    }
                    let msgs = world.take(now);
                    if !msgs.is_empty() && tx.send(game.encode_msgs(msgs)).is_err() {
                        break;
                    }
                }
            }
        }
    });
    WorldHandle { tx: cmd_tx }
}

/// The fields the session reads from an NPC.
fn npc_info(n: &lo_game::world::Npc) -> NpcInfo {
    NpcInfo {
        alive: n.alive,
        friendly: n.d.get("friendly").is_some_and(lo_core::settings::truthy),
        name: n
            .d
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string(),
        model: n.model.clone(),
        data: n.d.clone(),
    }
}

/// Applies one command; `true` stops the task.
fn handle(world: &mut World, game: &Arc<Game>, cmd: WorldCmd) -> bool {
    match cmd {
        WorldCmd::Move { f, now } => world.on_move(&f, now),
        WorldCmd::CollectCheck { hash, now, reply } => {
            let kind = world.items.get(&hash).and_then(|item| {
                let (hx, hy) = world.hero.pos(now);
                ((item.x as f64 - hx).hypot(item.y as f64 - hy) <= game.combat.harvest_distance)
                    .then(|| item.tip.as_str().unwrap_or("").to_string())
            });
            let _ = reply.send(kind);
        }
        WorldCmd::Take { hash, now, reply } => {
            let kind = world.items.get(&hash).and_then(|item| {
                let (hx, hy) = world.hero.pos(now);
                ((item.x as f64 - hx).hypot(item.y as f64 - hy) <= game.combat.harvest_distance)
                    .then(|| item.tip.as_str().unwrap_or("").to_string())
            });
            if kind.is_some() {
                world.items.shift_remove(&hash);
            }
            let _ = reply.send(kind);
        }
        WorldCmd::Harvest { hash, now, reply } => {
            let ok = world.items.get(&hash).is_some_and(|item| {
                let (hx, hy) = world.hero.pos(now);
                item.ore
                    && (item.x as f64 - hx).hypot(item.y as f64 - hy)
                        <= game.combat.harvest_distance
            });
            if ok {
                world.items.shift_remove(&hash);
            }
            let _ = reply.send(ok);
        }
        WorldCmd::Npc { id, reply } => {
            let _ = reply.send(world.npcs.get(&id).map(npc_info));
        }
        WorldCmd::Select { id, reply } => {
            let info = world.npcs.get(&id).filter(|n| n.alive).map(npc_info);
            if info.is_some() {
                world.target = Some(id);
            }
            let _ = reply.send(info);
        }
        WorldCmd::NpcNames { reply } => {
            let names = world
                .npcs
                .values()
                .filter(|n| n.alive)
                .filter_map(|n| n.d.get("name").and_then(Value::as_str).map(str::to_string))
                .collect();
            let _ = reply.send(names);
        }
        WorldCmd::Position { now, reply } => {
            let _ = reply.send(world.hero.pos(now));
        }
        WorldCmd::Stop => return true,
    }
    false
}
