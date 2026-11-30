//! The reference solo scenario over the real network (the Rust port of the former `tools/scenario/run.py`):
//! connect, fly to an alien, kill it, collect an item, check the reward, jump through a portal and come back
//! to the station. Each session draws a new world, so a hunt with nothing in reach is retried.
//!
//! It drives the same binaries as the game (`libreorbit`) and the scripted client (`lo-probe`), so it needs
//! `cargo build -p libreorbit -p lo-probe` first (the test target does not build other binaries).

use std::io::Read;
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("workspace root")
        .to_path_buf()
}

fn bin(name: &str) -> PathBuf {
    root().join("target").join("debug").join(name)
}

/// The server child killed when the test unwinds: a failed attempt used to leave it on port 8081, and the next
/// run connected to that stale server instead of its own.
struct KillOnDrop(Child);

impl std::ops::Deref for KillOnDrop {
    type Target = Child;
    fn deref(&self) -> &Child {
        &self.0
    }
}

impl std::ops::DerefMut for KillOnDrop {
    fn deref_mut(&mut self) -> &mut Child {
        &mut self.0
    }
}

impl Drop for KillOnDrop {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn probe(steps: &str, out: &Path) {
    let status = Command::new(bin("lo-probe"))
        .arg("127.0.0.1:8081")
        .arg(out)
        .arg(format!("--steps={steps}"))
        .arg(format!(
            "--spec={}",
            root().join("data/protocol_read.json").display()
        ))
        .stdout(Stdio::null())
        .status()
        .expect("lo-probe");
    assert!(status.success(), "lo-probe failed: {steps}");
}

fn messages(path: &Path) -> Vec<serde_json::Value> {
    std::fs::read_to_string(path)
        .unwrap_or_default()
        .lines()
        .filter_map(|l| serde_json::from_str(l).ok())
        .collect()
}

fn wait_port(proc: &mut Child, port: u16) {
    let end = Instant::now() + Duration::from_secs(30);
    while Instant::now() < end {
        if let Some(code) = proc.try_wait().expect("server") {
            panic!("server exited: {:?}", code);
        }
        if TcpStream::connect(("127.0.0.1", port)).is_ok() {
            return;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    panic!("port {port} did not open");
}

#[test]
#[ignore = "real server, 2-4 min, random world; run with --ignored"]
fn solo_scenario_over_the_network() {
    let dir = std::env::temp_dir().join(format!("lo_rust_scenario_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("logs")).expect("logs");
    std::fs::create_dir_all(dir.join("save")).expect("save");
    let profile = dir.join("save").join("profile.json");
    assert!(
        TcpStream::connect(("127.0.0.1", 8081)).is_err(),
        "port 8081 is already open: a previous LibreOrbit server is still running (pkill -x libreorbit)"
    );
    let mut server = KillOnDrop(
        Command::new(bin("libreorbit"))
            .arg("game")
            .arg(dir.join("logs"))
            .arg(format!("--profile={}", profile.display()))
            .env("LO_ROOT", root())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("libreorbit"),
    );
    wait_port(&mut server, 8081);

    // 1-4: connection, flight, alien killed, collection and reward.
    let mut got = Vec::new();
    let mut killed = false;
    for attempt in 0..3 {
        let out = dir.join(format!("first{attempt}.jsonl"));
        probe("version,login,ready,hunt:120,loot:40", &out);
        got = messages(&out);
        killed = got.iter().any(|m| {
            m["name"] == "ShipDestroyedCommand"
                && m["fields"]["destroyedUserId"].as_i64() != Some(1)
        });
        if killed {
            break;
        }
    }
    let init = got
        .iter()
        .find(|m| m["name"] == "ShipInitializationCommand")
        .map(|m| m["fields"].clone())
        .expect("ShipInitializationCommand");
    assert!(killed, "no alien killed");
    let hits = got
        .iter()
        .filter(|m| {
            m["name"] == "AttackHitCommand"
                && m["fields"]["attackerId"].as_i64() == init["userId"].as_i64()
        })
        .count();
    assert!(hits > 0, "no AttackHitCommand");
    let collected = got
        .iter()
        .filter(|m| m["name"] == "RemoveCollectableCommand" && m["fields"]["collected"] == true)
        .count();
    assert!(collected > 0, "nothing collected");
    std::thread::sleep(Duration::from_millis(1500));
    let mut text = String::new();
    std::fs::File::open(&profile)
        .and_then(|mut f| f.read_to_string(&mut text))
        .expect("profile saved");
    let saved: serde_json::Value = serde_json::from_str(&text).expect("profile json");
    let pilot = &saved["pilot"];
    assert!(
        pilot["credits"].as_i64().unwrap_or(0) > 0
            || pilot["uridium"].as_i64().unwrap_or(0) > 0
            || pilot["ep"].as_i64().unwrap_or(0) > 0,
        "no reward in the profile: {pilot}"
    );
    // The progression bus ran on the kill (`GameEvent::Kill` → `ranks.event` counters).
    let counted: i64 = saved["counters"]["npc"]
        .as_object()
        .into_iter()
        .flatten()
        .filter_map(|(_, v)| v.as_i64())
        .sum();
    assert!(
        counted > 0,
        "the kill was not counted in the profile: {}",
        saved["counters"]
    );

    // 5-10: portal, map change and back to the station.
    let out = dir.join("jump.jsonl");
    probe("version,login,ready,jump,wait:4,exp_back,wait:3", &out);
    let maps: Vec<i64> = messages(&out)
        .iter()
        .filter(|m| m["name"] == "ShipInitializationCommand")
        .filter_map(|m| m["fields"]["mapId"].as_i64())
        .collect();
    assert!(
        maps.len() >= 3 && maps[0] != maps[1] && maps[1] != maps[2],
        "map change failed: {maps:?}"
    );
    let errors = std::fs::read_to_string(dir.join("logs").join("gs.log"))
        .unwrap_or_default()
        .matches("could not encode")
        .count();
    assert_eq!(errors, 0, "encoding errors in gs.log");

    println!(
        "scénario réseau : connexion map {}, {} tirs, {} objet(s), {} crédits, cartes {:?}",
        init["mapId"], hits, collected, pilot["credits"], maps
    );
    let _ = server.kill();
    let _ = server.wait();
    let _ = std::fs::remove_dir_all(&dir);
}

/// The keyed boxes (`LOOT.spawns`) and the green key's automatic purchase: a profile with uridium and
/// `autoBuyGreenBootyKeys` on collects a green-key box, the shop is charged, and the loot is granted.
#[test]
#[ignore = "real server, ~2 min; run with --ignored"]
fn green_key_is_bought_and_a_keyed_box_collected() {
    let dir = std::env::temp_dir().join(format!("lo_green_key_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("logs")).expect("logs");
    std::fs::create_dir_all(dir.join("save")).expect("save");
    let profile = dir.join("save").join("profile.json");
    let template: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(root().join("data/defaults/login.json")).expect("login template"),
    )
    .expect("template json");
    let mut d = lo_save::from_seed(template.get("seed").unwrap_or(&serde_json::Value::Null));
    if let Some(pilot) = d["pilot"].as_object_mut() {
        pilot.insert("uridium".into(), serde_json::json!(100_000));
    }
    std::fs::write(&profile, serde_json::to_string(&d).expect("profile json")).expect("profile");
    assert!(
        TcpStream::connect(("127.0.0.1", 8081)).is_err(),
        "port 8081 is already open: pkill -x libreorbit"
    );
    let mut server = KillOnDrop(
        Command::new(bin("libreorbit"))
            .arg("game")
            .arg(dir.join("logs"))
            .arg(format!("--profile={}", profile.display()))
            .env("LO_ROOT", root())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("libreorbit"),
    );
    wait_port(&mut server, 8081);
    let out = dir.join("key.jsonl");
    // Map 5 (2-1) has no keyed box; its portal leads to map 6 (2-2), which does.
    probe(
        // After `JumpToServerCommand` the client reloads and sends `ReadyRequest`; the new map's world starts then.
        "version,login,ready,jump,wait:4,ready,wait:1,settings:Gameplay,loot_key:90",
        &out,
    );
    let got = messages(&out);
    let collected = got
        .iter()
        .any(|m| m["name"] == "RemoveCollectableCommand" && m["fields"]["collected"] == true);
    assert!(collected, "no keyed box collected");
    let loot_line = got.iter().any(|m| {
        m["name"] == "LegacyModule"
            && m["fields"]["message"]
                .as_str()
                .is_some_and(|s| s.contains("0|LM|ST|LOT|"))
    });
    assert!(loot_line, "no loot line");
    std::thread::sleep(Duration::from_millis(1500));
    let saved: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&profile).expect("profile saved"))
            .expect("profile json");
    let uridium = saved["pilot"]["uridium"].as_i64().unwrap_or(0);
    assert!(
        uridium < 100_000,
        "the key was not charged: {uridium} uridium"
    );
    println!("clé verte : boîte collectée, uridium restant {uridium}");
    let _ = server.kill();
    let _ = server.wait();
    let _ = std::fs::remove_dir_all(&dir);
}
