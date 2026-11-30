//! The quest engine's accept/progress/complete paths against the real data (`quest.py`): accepting a quest next to
//! the giver, completing it with the giver event, its rewards and its period, and cancelling.

use lo_core::settings::Settings;
use lo_data::GameData;
use lo_game::event_calendar::EventCalendar;
use lo_game::map_links::MapLinks;
use lo_game::quest::{QuestCtx, Quests};
use lo_save::Profile;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::Arc;

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
}

fn fixture() -> (
    GameData,
    lo_game::quest::QuestData,
    MapLinks,
    EventCalendar,
    Arc<Settings>,
) {
    let data = GameData::from_env(root().join("data"));
    let quests = lo_game::quest::QuestData::load(&data).expect("quests");
    let links = MapLinks::load(&data).expect("links");
    let settings = Arc::new(Settings::unbound());
    let cal = EventCalendar::load(&data, settings.clone()).expect("event calendar");
    (data, quests, links, cal, settings)
}

fn profile() -> Profile {
    let template: Value = serde_json::from_str(
        &std::fs::read_to_string(root().join("data/defaults/login.json")).expect("template"),
    )
    .expect("template json");
    let d = lo_save::from_seed(template.get("seed").unwrap_or(&Value::Null));
    Profile::from_value(PathBuf::from("/tmp/quest-engine-test.json"), d)
}

#[test]
fn a_quest_is_accepted_completed_and_paid() {
    let (_data, quests, links, cal, settings) = fixture();
    let ctx = QuestCtx {
        data: &quests,
        links: &links,
        cal: &cal,
        settings: settings.as_ref(),
        now: 1_800_000_000.0,
    };
    let mut p = profile();
    let mut quest = Quests {
        map_id: Some(1),
        ..Quests::default()
    };
    let mut paid: Vec<(String, i64)> = Vec::new();
    let mut grant = |_p: &mut Profile, loot: &str, n: i64| {
        paid.push((loot.to_string(), n));
        Vec::new()
    };
    let msgs = quest.accept(&ctx, &mut p, 20000, 1.0, &mut grant, &|_| {});
    assert!(
        msgs.iter().any(|(n, _)| n == "QuestInitializationCommand"),
        "no initialization message: {msgs:?}"
    );
    assert!(
        p.d["quests"]["active"].get("20000").is_some(),
        "quest not active: {}",
        p.d["quests"]
    );

    // the giver event completes it (VISIT_QUEST_GIVER, target 1)
    let res = quest.event(
        &ctx,
        &mut p,
        "giver",
        &serde_json::Map::new(),
        1.0,
        &mut grant,
        &|_| {},
    );
    assert_eq!(res.completed, vec![20000]);
    assert!(
        res.msgs.iter().any(|(n, _)| n == "QuestCompletedCommand"),
        "no completion message: {:?}",
        res.msgs
    );
    assert!(
        p.d["quests"]["done"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|q| q.as_i64() == Some(20000)),
        "quest not recorded as done: {}",
        p.d["quests"]
    );
    assert_eq!(
        paid,
        vec![("ammunition_laser_lcb-10".to_string(), 500)],
        "rewards not paid"
    );
}

#[test]
fn cancelling_a_running_quest_removes_it() {
    let (_data, quests, links, cal, settings) = fixture();
    let ctx = QuestCtx {
        data: &quests,
        links: &links,
        cal: &cal,
        settings: settings.as_ref(),
        now: 1_800_000_000.0,
    };
    let mut p = profile();
    let mut quest = Quests {
        map_id: Some(1),
        ..Quests::default()
    };
    let mut grant = |_p: &mut Profile, _l: &str, _n: i64| Vec::new();
    quest.accept(&ctx, &mut p, 20000, 1.0, &mut grant, &|_| {});
    let msgs = quest.cancel(&ctx, &mut p, 20000, &|_| {});
    assert!(
        msgs.iter().any(|(n, _)| n == "QuestCancelledCommand"),
        "no cancellation message: {msgs:?}"
    );
    assert!(p.d["quests"]["active"].get("20000").is_none());
    // cancelling again sends nothing, like the fork
    assert!(quest.cancel(&ctx, &mut p, 20000, &|_| {}).is_empty());
    // and the quest can be taken again
    quest.accept(&ctx, &mut p, 20000, 1.0, &mut grant, &|_| {});
    assert!(p.d["quests"]["active"].get("20000").is_some());
}

#[test]
fn dying_fails_a_quest_with_a_death_restriction() {
    let (_data, quests, links, cal, settings) = fixture();
    let ctx = QuestCtx {
        data: &quests,
        links: &links,
        cal: &cal,
        settings: settings.as_ref(),
        now: 1_800_000_000.0,
    };
    let mut p = profile();
    p.d["pilot"]["level"] = json!(21);
    let mut quest = Quests {
        map_id: Some(1),
        ..Quests::default()
    };
    let mut grant = |_p: &mut Profile, _l: &str, _n: i64| Vec::new();
    quest.accept(&ctx, &mut p, 121012, 1.0, &mut grant, &|_| {});
    assert!(
        p.d["quests"]["active"].get("121012").is_some(),
        "quest not accepted: {}",
        p.d["quests"]
    );
    let res = quest.event(
        &ctx,
        &mut p,
        "death",
        &serde_json::Map::new(),
        1.0,
        &mut grant,
        &|_| {},
    );
    assert!(
        res.msgs.iter().any(|(n, _)| n == "QuestFailedCommand"),
        "no failure message: {:?}",
        res.msgs
    );
    assert!(p.d["quests"]["active"].get("121012").is_none());
}

#[test]
fn accepting_an_unknown_quest_only_sends_the_list() {
    let (_data, quests, links, cal, settings) = fixture();
    let ctx = QuestCtx {
        data: &quests,
        links: &links,
        cal: &cal,
        settings: settings.as_ref(),
        now: 1_800_000_000.0,
    };
    let mut p = profile();
    let mut quest = Quests::default();
    let mut grant = |_p: &mut Profile, _l: &str, _n: i64| Vec::new();
    let msgs = quest.accept(&ctx, &mut p, 999_999_999, 1.0, &mut grant, &|_| {});
    assert_eq!(msgs.len(), 1);
    assert_eq!(msgs[0].0, "QuestListCommand");
    let _ = json!(null);
}
