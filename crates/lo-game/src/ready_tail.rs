//! The tail of the ready bundle that OpenOrbit sends for the reference save on map 5 (recorded values:
//! portals, station assets, beacons, event quests). Generated from ; regenerate it when the
//! fork changes.

use serde_json::Value;

/// The recorded tail split around the notices OpenOrbit produces itself: the event systems' idle state right after
/// `check_gates`, and the station's map assets after the notices.
///
/// The middle of the recording is produced at runtime: the extra portals (arena, Echoes, events) by the world's start,
/// the `BeaconCommand`, `EquipReadyCommand` and `msg_equip_ready` line by `check_gates`, then the `ACG` line, the
/// Season/Unity quest conditions and the Unity reward list by `achievement.sync`, `pass_event` and `event_tips`.
///
/// The recording is from 1-1: its station assets must not appear on another map.
#[allow(clippy::type_complexity)]
pub fn ready_tail_parts(map_id: i64) -> (Vec<(String, Value)>, Vec<(String, Value)>) {
    if map_id != RECORDED_MAP {
        return (Vec::new(), Vec::new());
    }
    let mut tail = ready_tail();
    let assets = tail.split_off(ASSETS);
    // The notices (`ACG`, Season/Unity quest conditions) are produced by `achievement.sync`, `pass_event` and
    // `event_tips`; only the event systems' state before them is kept here.
    tail.truncate(REST);
    let rest = tail.split_off(REST_START);
    (rest, assets)
}

/// The map of the recording (1-1).
const RECORDED_MAP: i64 = 1;

/// Where the event state, the notices and the station's map assets start in the recording.
const REST_START: usize = 7;
const REST: usize = 11;
const ASSETS: usize = 18;

/// The messages sent after the event systems' idle state, in OpenOrbit's order.
pub fn ready_tail() -> Vec<(String, Value)> {
    vec![
        (
            "JumpgateCreateCommand".to_string(),
            serde_json::from_str::<Value>(r#"{"gateId": 153900001, "factionId": 0, "designId": 306, "x": 3700, "y": 6900, "isVisibleOnMinimap": true, "showBubble": true, "decoratorAssetTypes": []}"#).expect("tail json"),
        ),
        (
            "JumpgateCreateCommand".to_string(),
            serde_json::from_str::<Value>(r#"{"gateId": 153900002, "factionId": 0, "designId": 304, "x": 10700, "y": 3000, "isVisibleOnMinimap": true, "showBubble": true, "decoratorAssetTypes": []}"#).expect("tail json"),
        ),
        (
            "JumpgateCreateCommand".to_string(),
            serde_json::from_str::<Value>(r#"{"gateId": 155900000, "factionId": 0, "designId": 300, "x": 11210, "y": 6310, "isVisibleOnMinimap": true, "showBubble": true, "decoratorAssetTypes": []}"#).expect("tail json"),
        ),
        (
            "JumpgateCreateCommand".to_string(),
            serde_json::from_str::<Value>(r#"{"gateId": 151900092, "factionId": 0, "designId": 1, "x": 5825, "y": 3147, "isVisibleOnMinimap": true, "showBubble": true, "decoratorAssetTypes": []}"#).expect("tail json"),
        ),
        (
            "BeaconCommand".to_string(),
            serde_json::from_str::<Value>(r#"{"positionAheadY": 2000, "nearJumpGate": false, "inRadiationZone": false, "positionAheadX": 2000, "inStation": true, "positionY": 2000, "positionX": 2000, "inPeaceArea": true, "repairBotSkilled": false, "isAlarmEffectActive": false, "repairRobotLootId": "equipment_extra_repbot_rep-2", "repairRobotActive": false}"#).expect("tail json"),
        ),
        (
            "EquipReadyCommand".to_string(),
            serde_json::from_str::<Value>(r#"{"ready": true}"#).expect("tail json"),
        ),
        (
            "LegacyModule".to_string(),
            serde_json::from_str::<Value>(r#"{"message": "0|n|MSG|3|2|msg_equip_ready|"}"#).expect("tail json"),
        ),
        (
            "UpdateEventSummaryScoreCommand".to_string(),
            serde_json::from_str::<Value>(r#"{"scoreCommandList": [{"_": "EventSummaryScoreCommand", "score": 0, "factionModule": {"_": "FactionModule", "faction": 1}}, {"_": "EventSummaryScoreCommand", "score": 0, "factionModule": {"_": "FactionModule", "faction": 2}}, {"_": "EventSummaryScoreCommand", "score": 0, "factionModule": {"_": "FactionModule", "faction": 3}}], "eventEnd": false, "eventType": "Infiltration"}"#).expect("tail json"),
        ),
        (
            "AssetCreateCommand".to_string(),
            serde_json::from_str::<Value>(r#"{"posY": 2707, "clanRelation": {"_": "ClanRelationModule", "type": 0}, "factionId": 0, "designId": 0, "clanId": 0, "expansionStage": 0, "assetId": 158800001, "clanTag": "", "showBubble": true, "modifier": [], "posX": 3322, "detectedByWarnRadar": false, "userName": "Team Deathmatch", "invisible": false, "type": {"_": "AssetTypeModule", "typeValue": 43}, "visibleOnWarnRadar": false}"#).expect("tail json"),
        ),
        (
            "AssetCreateCommand".to_string(),
            serde_json::from_str::<Value>(r#"{"posY": 6550, "clanRelation": {"_": "ClanRelationModule", "type": 0}, "factionId": 0, "designId": 0, "clanId": 0, "expansionStage": 0, "assetId": 158900001, "clanTag": "", "showBubble": true, "modifier": [], "posX": 9300, "detectedByWarnRadar": false, "userName": "Sector Control", "invisible": false, "type": {"_": "AssetTypeModule", "typeValue": 42}, "visibleOnWarnRadar": false}"#).expect("tail json"),
        ),
        (
            "CTBScoreUpdateCommand".to_string(),
            serde_json::from_str::<Value>(r#"{"score_MMO": 0, "score_EIC": 0, "score_VRU": 0}"#).expect("tail json"),
        ),
        (
            "LegacyModule".to_string(),
            serde_json::from_str::<Value>(r#"{"message": "0|A|ACG|achievement_misc_3d_1|0"}"#).expect("tail json"),
        ),
        (
            "QuestConditionUpdateCommand".to_string(),
            serde_json::from_str::<Value>(r#"{"questConditionId": 70316101, "state": {"_": "QuestConditionStateModule", "currentValue": 1, "active": true, "completed": false}}"#).expect("tail json"),
        ),
        (
            "QuestConditionUpdateCommand".to_string(),
            serde_json::from_str::<Value>(r#"{"questConditionId": 50100001, "state": {"_": "QuestConditionStateModule", "currentValue": 1, "active": true, "completed": false}}"#).expect("tail json"),
        ),
        (
            "QuestConditionUpdateCommand".to_string(),
            serde_json::from_str::<Value>(r#"{"questConditionId": 50100001, "state": {"_": "QuestConditionStateModule", "currentValue": 1, "active": false, "completed": true}}"#).expect("tail json"),
        ),
        (
            "EventQuestCompletedCommand".to_string(),
            serde_json::from_str::<Value>(r#"{"repeatableType": "DAILY", "eventType": "UnityClientReward"}"#).expect("tail json"),
        ),
        (
            "EventUnityClientRewardQuestCommand".to_string(),
            serde_json::from_str::<Value>(r#"{"nowQuests": {"_": "EventQuestListCommand", "quests": [{"_": "EventQuestDefinitionModule", "module": {"_": "QuestDefinitionModule", "id": 501000, "types": [{"_": "QuestTypeModule", "type": 3}], "rootCase": {"_": "QuestCaseModule", "id": 50100000, "active": false, "mandatory": true, "ordered": false, "mandatoryCount": 1, "modifier": [{"_": "QuestElementModule", "questCase": {"_": "QuestCaseModule", "id": 0, "active": false, "mandatory": false, "ordered": false, "mandatoryCount": 0, "modifier": []}, "condition": {"_": "QuestConditionModule", "id": 50100001, "matches": [], "type": 1, "displayType": 96, "targetValue": 1, "mandatory": true, "state": {"_": "QuestConditionStateModule", "currentValue": 1, "active": false, "completed": true}, "subConditions": []}}]}, "rewards": [{"_": "LootModule", "lootId": "currency_uridium", "amount": 5000, "modifier": ""}], "icons": [{"_": "QuestIconModule", "icon": 0}, {"_": "QuestIconModule", "icon": 1}], "textKeyFoundation": "", "portraitId": "", "star": 0}, "claimed": false, "completed": true}, {"_": "EventQuestDefinitionModule", "module": {"_": "QuestDefinitionModule", "id": 501002, "types": [{"_": "QuestTypeModule", "type": 3}], "rootCase": {"_": "QuestCaseModule", "id": 50100200, "active": false, "mandatory": true, "ordered": false, "mandatoryCount": 1, "modifier": [{"_": "QuestElementModule", "questCase": {"_": "QuestCaseModule", "id": 0, "active": false, "mandatory": false, "ordered": false, "mandatoryCount": 0, "modifier": []}, "condition": {"_": "QuestConditionModule", "id": 50100201, "matches": [], "type": 100, "displayType": 100, "targetValue": 1, "mandatory": true, "state": {"_": "QuestConditionStateModule", "currentValue": 0, "active": true, "completed": false}, "subConditions": []}}]}, "rewards": [{"_": "LootModule", "lootId": "equipment_generator_shield_sg3n-b02", "amount": 1, "modifier": ""}, {"_": "LootModule", "lootId": "ammunition_rocket_plt-2021", "amount": 4000, "modifier": ""}], "icons": [{"_": "QuestIconModule", "icon": 0}, {"_": "QuestIconModule", "icon": 1}], "textKeyFoundation": "", "portraitId": "", "star": 0}, "claimed": false, "completed": false}, {"_": "EventQuestDefinitionModule", "module": {"_": "QuestDefinitionModule", "id": 501001, "types": [{"_": "QuestTypeModule", "type": 3}], "rootCase": {"_": "QuestCaseModule", "id": 50100100, "active": false, "mandatory": true, "ordered": false, "mandatoryCount": 1, "modifier": [{"_": "QuestElementModule", "questCase": {"_": "QuestCaseModule", "id": 0, "active": false, "mandatory": false, "ordered": false, "mandatoryCount": 0, "modifier": []}, "condition": {"_": "QuestConditionModule", "id": 50100101, "matches": [], "type": 53, "displayType": 53, "targetValue": 6, "mandatory": true, "state": {"_": "QuestConditionStateModule", "currentValue": 0, "active": true, "completed": false}, "subConditions": []}}]}, "rewards": [{"_": "LootModule", "lootId": "equipment_weapon_laser_lf-4", "amount": 1, "modifier": ""}, {"_": "LootModule", "lootId": "ammunition_laser_mcb-50", "amount": 5000, "modifier": ""}], "icons": [{"_": "QuestIconModule", "icon": 0}, {"_": "QuestIconModule", "icon": 1}], "textKeyFoundation": "", "portraitId": "", "star": 0}, "claimed": false, "completed": false}]}, "beforeQuests": [], "afterQuests": [{"_": "EventQuestListCommand", "quests": [{"_": "EventQuestDefinitionModule", "module": {"_": "QuestDefinitionModule", "id": 501005, "types": [{"_": "QuestTypeModule", "type": 3}], "rootCase": {"_": "QuestCaseModule", "id": 50100500, "active": false, "mandatory": true, "ordered": false, "mandatoryCount": 1, "modifier": [{"_": "QuestElementModule", "questCase": {"_": "QuestCaseModule", "id": 0, "active": false, "mandatory": false, "ordered": false, "mandatoryCount": 0, "modifier": []}, "condition": {"_": "QuestConditionModule", "id": 50100501, "matches": [], "type": 100, "displayType": 100, "targetValue": 1, "mandatory": true, "state": {"_": "QuestConditionStateModule", "currentValue": 0, "active": true, "completed": false}, "subConditions": []}}]}, "rewards": [{"_": "LootModule", "lootId": "resource_booty-key", "amount": 10, "modifier": ""}, {"_": "LootModule", "lootId": "ammunition_laser_ucb-100", "amount": 4000, "modifier": ""}], "icons": [{"_": "QuestIconModule", "icon": 0}, {"_": "QuestIconModule", "icon": 1}], "textKeyFoundation": "", "portraitId": "", "star": 0}, "claimed": false, "completed": false}, {"_": "EventQuestDefinitionModule", "module": {"_": "QuestDefinitionModule", "id": 501004, "types": [{"_": "QuestTypeModule", "type": 3}], "rootCase": {"_": "QuestCaseModule", "id": 50100400, "active": false, "mandatory": true, "ordered": false, "mandatoryCount": 1, "modifier": [{"_": "QuestElementModule", "questCase": {"_": "QuestCaseModule", "id": 0, "active": false, "mandatory": false, "ordered": false, "mandatoryCount": 0, "modifier": []}, "condition": {"_": "QuestConditionModule", "id": 50100401, "matches": ["0", "0"], "type": 29, "displayType": 29, "targetValue": 250000, "mandatory": true, "state": {"_": "QuestConditionStateModule", "currentValue": 0, "active": true, "completed": false}, "subConditions": []}}]}, "rewards": [{"_": "LootModule", "lootId": "equipment_extra_repbot_rep-3", "amount": 1, "modifier": ""}, {"_": "LootModule", "lootId": "equipment_generator_speed_g3n-7900", "amount": 2, "modifier": ""}], "icons": [{"_": "QuestIconModule", "icon": 0}, {"_": "QuestIconModule", "icon": 1}], "textKeyFoundation": "", "portraitId": "", "star": 0}, "claimed": false, "completed": false}, {"_": "EventQuestDefinitionModule", "module": {"_": "QuestDefinitionModule", "id": 501003, "types": [{"_": "QuestTypeModule", "type": 3}], "rootCase": {"_": "QuestCaseModule", "id": 50100300, "active": false, "mandatory": true, "ordered": false, "mandatoryCount": 1, "modifier": [{"_": "QuestElementModule", "questCase": {"_": "QuestCaseModule", "id": 0, "active": false, "mandatory": false, "ordered": false, "mandatoryCount": 0, "modifier": []}, "condition": {"_": "QuestConditionModule", "id": 50100301, "matches": [], "type": 1, "displayType": 96, "targetValue": 1, "mandatory": true, "state": {"_": "QuestConditionStateModule", "currentValue": 0, "active": true, "completed": false}, "subConditions": []}}]}, "rewards": [{"_": "LootModule", "lootId": "resource_logfile", "amount": 20, "modifier": ""}], "icons": [{"_": "QuestIconModule", "icon": 0}, {"_": "QuestIconModule", "icon": 1}], "textKeyFoundation": "", "portraitId": "", "star": 0}, "claimed": false, "completed": false}]}, {"_": "EventQuestListCommand", "quests": [{"_": "EventQuestDefinitionModule", "module": {"_": "QuestDefinitionModule", "id": 501008, "types": [{"_": "QuestTypeModule", "type": 3}], "rootCase": {"_": "QuestCaseModule", "id": 50100800, "active": false, "mandatory": true, "ordered": false, "mandatoryCount": 1, "modifier": [{"_": "QuestElementModule", "questCase": {"_": "QuestCaseModule", "id": 0, "active": false, "mandatory": false, "ordered": false, "mandatoryCount": 0, "modifier": []}, "condition": {"_": "QuestConditionModule", "id": 50100801, "matches": [], "type": 100, "displayType": 100, "targetValue": 1, "mandatory": true, "state": {"_": "QuestConditionStateModule", "currentValue": 0, "active": true, "completed": false}, "subConditions": []}}]}, "rewards": [{"_": "LootModule", "lootId": "resource_collectable_axion-beam-regulator", "amount": 30, "modifier": ""}, {"_": "LootModule", "lootId": "resource_collectable_polychromium", "amount": 500, "modifier": ""}], "icons": [{"_": "QuestIconModule", "icon": 0}, {"_": "QuestIconModule", "icon": 1}], "textKeyFoundation": "", "portraitId": "", "star": 0}, "claimed": false, "completed": false}, {"_": "EventQuestDefinitionModule", "module": {"_": "QuestDefinitionModule", "id": 501007, "types": [{"_": "QuestTypeModule", "type": 3}], "rootCase": {"_": "QuestCaseModule", "id": 50100700, "active": false, "mandatory": true, "ordered": false, "mandatoryCount": 1, "modifier": [{"_": "QuestElementModule", "questCase": {"_": "QuestCaseModule", "id": 0, "active": false, "mandatory": false, "ordered": false, "mandatoryCount": 0, "modifier": []}, "condition": {"_": "QuestConditionModule", "id": 50100701, "matches": [], "type": 1, "displayType": 3, "targetValue": 3600000, "mandatory": true, "state": {"_": "QuestConditionStateModule", "currentValue": 0, "active": true, "completed": false}, "subConditions": []}}]}, "rewards": [{"_": "LootModule", "lootId": "resource_ore_seprom", "amount": 1000, "modifier": ""}, {"_": "LootModule", "lootId": "ammunition_rocket_plt-3030", "amount": 1500, "modifier": ""}], "icons": [{"_": "QuestIconModule", "icon": 0}, {"_": "QuestIconModule", "icon": 1}], "textKeyFoundation": "", "portraitId": "", "star": 0}, "claimed": false, "completed": false}, {"_": "EventQuestDefinitionModule", "module": {"_": "QuestDefinitionModule", "id": 501006, "types": [{"_": "QuestTypeModule", "type": 3}], "rootCase": {"_": "QuestCaseModule", "id": 50100600, "active": false, "mandatory": true, "ordered": false, "mandatoryCount": 1, "modifier": [{"_": "QuestElementModule", "questCase": {"_": "QuestCaseModule", "id": 0, "active": false, "mandatory": false, "ordered": false, "mandatoryCount": 0, "modifier": []}, "condition": {"_": "QuestConditionModule", "id": 50100601, "matches": [], "type": 1, "displayType": 96, "targetValue": 1, "mandatory": true, "state": {"_": "QuestConditionStateModule", "currentValue": 0, "active": true, "completed": false}, "subConditions": []}}]}, "rewards": [{"_": "LootModule", "lootId": "equipment_extra_cpu_jp-02", "amount": 1, "modifier": ""}], "icons": [{"_": "QuestIconModule", "icon": 0}, {"_": "QuestIconModule", "icon": 1}], "textKeyFoundation": "", "portraitId": "", "star": 0}, "claimed": false, "completed": false}]}, {"_": "EventQuestListCommand", "quests": [{"_": "EventQuestDefinitionModule", "module": {"_": "QuestDefinitionModule", "id": 501011, "types": [{"_": "QuestTypeModule", "type": 3}], "rootCase": {"_": "QuestCaseModule", "id": 50101100, "active": false, "mandatory": true, "ordered": false, "mandatoryCount": 1, "modifier": [{"_": "QuestElementModule", "questCase": {"_": "QuestCaseModule", "id": 0, "active": false, "mandatory": false, "ordered": false, "mandatoryCount": 0, "modifier": []}, "condition": {"_": "QuestConditionModule", "id": 50101101, "matches": [], "type": 100, "displayType": 100, "targetValue": 1, "mandatory": true, "state": {"_": "QuestConditionStateModule", "currentValue": 0, "active": true, "completed": false}, "subConditions": []}}]}, "rewards": [{"_": "LootModule", "lootId": "equipment_generator_shield_fs-03", "amount": 1, "modifier": ""}, {"_": "LootModule", "lootId": "currency_uridium", "amount": 15000, "modifier": ""}], "icons": [{"_": "QuestIconModule", "icon": 0}, {"_": "QuestIconModule", "icon": 1}], "textKeyFoundation": "", "portraitId": "", "star": 0}, "claimed": false, "completed": false}, {"_": "EventQuestDefinitionModule", "module": {"_": "QuestDefinitionModule", "id": 501010, "types": [{"_": "QuestTypeModule", "type": 3}], "rootCase": {"_": "QuestCaseModule", "id": 50101000, "active": false, "mandatory": true, "ordered": false, "mandatoryCount": 1, "modifier": [{"_": "QuestElementModule", "questCase": {"_": "QuestCaseModule", "id": 0, "active": false, "mandatory": false, "ordered": false, "mandatoryCount": 0, "modifier": []}, "condition": {"_": "QuestConditionModule", "id": 50101001, "matches": [], "type": 85, "displayType": 85, "targetValue": 3, "mandatory": true, "state": {"_": "QuestConditionStateModule", "currentValue": 0, "active": true, "completed": false}, "subConditions": []}}]}, "rewards": [{"_": "LootModule", "lootId": "equipment_extra_cpu_cl04k-m", "amount": 1, "modifier": ""}, {"_": "LootModule", "lootId": "booster_ep-b02", "amount": 1, "modifier": ""}], "icons": [{"_": "QuestIconModule", "icon": 0}, {"_": "QuestIconModule", "icon": 1}], "textKeyFoundation": "", "portraitId": "", "star": 0}, "claimed": false, "completed": false}, {"_": "EventQuestDefinitionModule", "module": {"_": "QuestDefinitionModule", "id": 501009, "types": [{"_": "QuestTypeModule", "type": 3}], "rootCase": {"_": "QuestCaseModule", "id": 50100900, "active": false, "mandatory": true, "ordered": false, "mandatoryCount": 1, "modifier": [{"_": "QuestElementModule", "questCase": {"_": "QuestCaseModule", "id": 0, "active": false, "mandatory": false, "ordered": false, "mandatoryCount": 0, "modifier": []}, "condition": {"_": "QuestConditionModule", "id": 50100901, "matches": [], "type": 1, "displayType": 96, "targetValue": 1, "mandatory": true, "state": {"_": "QuestConditionStateModule", "currentValue": 0, "active": true, "completed": false}, "subConditions": []}}]}, "rewards": [{"_": "LootModule", "lootId": "ammunition_laser_rsb-75", "amount": 2500, "modifier": ""}], "icons": [{"_": "QuestIconModule", "icon": 0}, {"_": "QuestIconModule", "icon": 1}], "textKeyFoundation": "", "portraitId": "", "star": 0}, "claimed": false, "completed": false}]}, {"_": "EventQuestListCommand", "quests": [{"_": "EventQuestDefinitionModule", "module": {"_": "QuestDefinitionModule", "id": 501014, "types": [{"_": "QuestTypeModule", "type": 3}], "rootCase": {"_": "QuestCaseModule", "id": 50101400, "active": false, "mandatory": true, "ordered": false, "mandatoryCount": 1, "modifier": [{"_": "QuestElementModule", "questCase": {"_": "QuestCaseModule", "id": 0, "active": false, "mandatory": false, "ordered": false, "mandatoryCount": 0, "modifier": []}, "condition": {"_": "QuestConditionModule", "id": 50101401, "matches": [], "type": 100, "displayType": 100, "targetValue": 1, "mandatory": true, "state": {"_": "QuestConditionStateModule", "currentValue": 0, "active": true, "completed": false}, "subConditions": []}}]}, "rewards": [{"_": "LootModule", "lootId": "resource_collectable_indoctrineoil", "amount": 3, "modifier": ""}, {"_": "LootModule", "lootId": "resource_collectable_schism", "amount": 5, "modifier": ""}], "icons": [{"_": "QuestIconModule", "icon": 0}, {"_": "QuestIconModule", "icon": 1}], "textKeyFoundation": "", "portraitId": "", "star": 0}, "claimed": false, "completed": false}, {"_": "EventQuestDefinitionModule", "module": {"_": "QuestDefinitionModule", "id": 501013, "types": [{"_": "QuestTypeModule", "type": 3}], "rootCase": {"_": "QuestCaseModule", "id": 50101300, "active": false, "mandatory": true, "ordered": false, "mandatoryCount": 1, "modifier": [{"_": "QuestElementModule", "questCase": {"_": "QuestCaseModule", "id": 0, "active": false, "mandatory": false, "ordered": false, "mandatoryCount": 0, "modifier": []}, "condition": {"_": "QuestConditionModule", "id": 50101301, "matches": [], "type": 51, "displayType": 51, "targetValue": 20, "mandatory": true, "state": {"_": "QuestConditionStateModule", "currentValue": 0, "active": true, "completed": false}, "subConditions": []}}]}, "rewards": [{"_": "LootModule", "lootId": "equipment_weapon_rocketlauncher_hst-2", "amount": 1, "modifier": ""}, {"_": "LootModule", "lootId": "ammunition_rocketlauncher_hstrm-01", "amount": 400, "modifier": ""}], "icons": [{"_": "QuestIconModule", "icon": 0}, {"_": "QuestIconModule", "icon": 1}], "textKeyFoundation": "", "portraitId": "", "star": 0}, "claimed": false, "completed": false}, {"_": "EventQuestDefinitionModule", "module": {"_": "QuestDefinitionModule", "id": 501012, "types": [{"_": "QuestTypeModule", "type": 3}], "rootCase": {"_": "QuestCaseModule", "id": 50101200, "active": false, "mandatory": true, "ordered": false, "mandatoryCount": 1, "modifier": [{"_": "QuestElementModule", "questCase": {"_": "QuestCaseModule", "id": 0, "active": false, "mandatory": false, "ordered": false, "mandatoryCount": 0, "modifier": []}, "condition": {"_": "QuestConditionModule", "id": 50101201, "matches": [], "type": 1, "displayType": 96, "targetValue": 1, "mandatory": true, "state": {"_": "QuestConditionStateModule", "currentValue": 0, "active": true, "completed": false}, "subConditions": []}}]}, "rewards": [{"_": "LootModule", "lootId": "resource_collectable_indoctrine-accelerator", "amount": 3, "modifier": ""}], "icons": [{"_": "QuestIconModule", "icon": 0}, {"_": "QuestIconModule", "icon": 1}], "textKeyFoundation": "", "portraitId": "", "star": 0}, "claimed": false, "completed": false}]}, {"_": "EventQuestListCommand", "quests": [{"_": "EventQuestDefinitionModule", "module": {"_": "QuestDefinitionModule", "id": 501016, "types": [{"_": "QuestTypeModule", "type": 3}], "rootCase": {"_": "QuestCaseModule", "id": 50101600, "active": false, "mandatory": true, "ordered": false, "mandatoryCount": 1, "modifier": [{"_": "QuestElementModule", "questCase": {"_": "QuestCaseModule", "id": 0, "active": false, "mandatory": false, "ordered": false, "mandatoryCount": 0, "modifier": []}, "condition": {"_": "QuestConditionModule", "id": 50101601, "matches": ["0", "0"], "type": 29, "displayType": 29, "targetValue": 400000, "mandatory": true, "state": {"_": "QuestConditionStateModule", "currentValue": 0, "active": true, "completed": false}, "subConditions": []}}]}, "rewards": [{"_": "LootModule", "lootId": "resource_collectable_axion-beam-regulator", "amount": 30, "modifier": ""}, {"_": "LootModule", "lootId": "ammunition_rocketlauncher_ubr-100", "amount": 400, "modifier": ""}], "icons": [{"_": "QuestIconModule", "icon": 0}, {"_": "QuestIconModule", "icon": 1}], "textKeyFoundation": "", "portraitId": "", "star": 0}, "claimed": false, "completed": false}, {"_": "EventQuestDefinitionModule", "module": {"_": "QuestDefinitionModule", "id": 501015, "types": [{"_": "QuestTypeModule", "type": 3}], "rootCase": {"_": "QuestCaseModule", "id": 50101500, "active": false, "mandatory": true, "ordered": false, "mandatoryCount": 1, "modifier": [{"_": "QuestElementModule", "questCase": {"_": "QuestCaseModule", "id": 0, "active": false, "mandatory": false, "ordered": false, "mandatoryCount": 0, "modifier": []}, "condition": {"_": "QuestConditionModule", "id": 50101501, "matches": [], "type": 1, "displayType": 96, "targetValue": 1, "mandatory": true, "state": {"_": "QuestConditionStateModule", "currentValue": 0, "active": true, "completed": false}, "subConditions": []}}]}, "rewards": [{"_": "LootModule", "lootId": "resource_collectable_scrapium", "amount": 150, "modifier": ""}], "icons": [{"_": "QuestIconModule", "icon": 0}, {"_": "QuestIconModule", "icon": 1}], "textKeyFoundation": "", "portraitId": "", "star": 0}, "claimed": false, "completed": false}, {"_": "EventQuestDefinitionModule", "module": {"_": "QuestDefinitionModule", "id": 501017, "types": [{"_": "QuestTypeModule", "type": 3}], "rootCase": {"_": "QuestCaseModule", "id": 50101700, "active": false, "mandatory": true, "ordered": false, "mandatoryCount": 1, "modifier": [{"_": "QuestElementModule", "questCase": {"_": "QuestCaseModule", "id": 0, "active": false, "mandatory": false, "ordered": false, "mandatoryCount": 0, "modifier": []}, "condition": {"_": "QuestConditionModule", "id": 50101701, "matches": [], "type": 100, "displayType": 100, "targetValue": 1, "mandatory": true, "state": {"_": "QuestConditionStateModule", "currentValue": 0, "active": true, "completed": false}, "subConditions": []}}]}, "rewards": [{"_": "LootModule", "lootId": "resource_collectable_rinusk", "amount": 150, "modifier": ""}, {"_": "LootModule", "lootId": "resource_collectable_salvage-core", "amount": 10, "modifier": ""}], "icons": [{"_": "QuestIconModule", "icon": 0}, {"_": "QuestIconModule", "icon": 1}], "textKeyFoundation": "", "portraitId": "", "star": 0}, "claimed": false, "completed": false}]}, {"_": "EventQuestListCommand", "quests": [{"_": "EventQuestDefinitionModule", "module": {"_": "QuestDefinitionModule", "id": 501020, "types": [{"_": "QuestTypeModule", "type": 3}], "rootCase": {"_": "QuestCaseModule", "id": 50102000, "active": false, "mandatory": true, "ordered": false, "mandatoryCount": 1, "modifier": [{"_": "QuestElementModule", "questCase": {"_": "QuestCaseModule", "id": 0, "active": false, "mandatory": false, "ordered": false, "mandatoryCount": 0, "modifier": []}, "condition": {"_": "QuestConditionModule", "id": 50102001, "matches": [], "type": 100, "displayType": 100, "targetValue": 1, "mandatory": true, "state": {"_": "QuestConditionStateModule", "currentValue": 0, "active": true, "completed": false}, "subConditions": []}}]}, "rewards": [{"_": "LootModule", "lootId": "equipment_weapon_laser_lf-4", "amount": 1, "modifier": ""}, {"_": "LootModule", "lootId": "ammunition_specialammo_dcr-250", "amount": 25, "modifier": ""}], "icons": [{"_": "QuestIconModule", "icon": 0}, {"_": "QuestIconModule", "icon": 1}], "textKeyFoundation": "", "portraitId": "", "star": 0}, "claimed": false, "completed": false}, {"_": "EventQuestDefinitionModule", "module": {"_": "QuestDefinitionModule", "id": 501019, "types": [{"_": "QuestTypeModule", "type": 3}], "rootCase": {"_": "QuestCaseModule", "id": 50101900, "active": false, "mandatory": true, "ordered": false, "mandatoryCount": 1, "modifier": [{"_": "QuestElementModule", "questCase": {"_": "QuestCaseModule", "id": 0, "active": false, "mandatory": false, "ordered": false, "mandatoryCount": 0, "modifier": []}, "condition": {"_": "QuestConditionModule", "id": 50101901, "matches": ["1", "0"], "type": 20, "displayType": 22, "targetValue": 10000, "mandatory": true, "state": {"_": "QuestConditionStateModule", "currentValue": 0, "active": true, "completed": false}, "subConditions": []}}]}, "rewards": [{"_": "LootModule", "lootId": "captain_captain-generic", "amount": 1, "modifier": ""}, {"_": "LootModule", "lootId": "resource_collectable_evocation-chip", "amount": 100, "modifier": ""}], "icons": [{"_": "QuestIconModule", "icon": 0}, {"_": "QuestIconModule", "icon": 1}], "textKeyFoundation": "", "portraitId": "", "star": 0}, "claimed": false, "completed": false}, {"_": "EventQuestDefinitionModule", "module": {"_": "QuestDefinitionModule", "id": 501018, "types": [{"_": "QuestTypeModule", "type": 3}], "rootCase": {"_": "QuestCaseModule", "id": 50101800, "active": false, "mandatory": true, "ordered": false, "mandatoryCount": 1, "modifier": [{"_": "QuestElementModule", "questCase": {"_": "QuestCaseModule", "id": 0, "active": false, "mandatory": false, "ordered": false, "mandatoryCount": 0, "modifier": []}, "condition": {"_": "QuestConditionModule", "id": 50101801, "matches": [], "type": 1, "displayType": 96, "targetValue": 1, "mandatory": true, "state": {"_": "QuestConditionStateModule", "currentValue": 0, "active": true, "completed": false}, "subConditions": []}}]}, "rewards": [{"_": "LootModule", "lootId": "resource_collectable_diametrion", "amount": 5, "modifier": ""}], "icons": [{"_": "QuestIconModule", "icon": 0}, {"_": "QuestIconModule", "icon": 1}], "textKeyFoundation": "", "portraitId": "", "star": 0}, "claimed": false, "completed": false}]}]}"#).expect("tail json"),
        ),
        (
            "QuestConditionUpdateCommand".to_string(),
            serde_json::from_str::<Value>(r#"{"questConditionId": 50100101, "state": {"_": "QuestConditionStateModule", "currentValue": 1, "active": true, "completed": false}}"#).expect("tail json"),
        ),
        (
            "MapAssetActionAvailableCommand".to_string(),
            serde_json::from_str::<Value>(r#"{"mapAssetId": 151000111, "state": 0, "activatable": true, "toolTip": {"_": "MessageKeyListWildcardCommand", "commandList": [{"_": "MessageKeyListWildcardModule", "baseKeyType": {"_": "ReplacementTypeModule", "typeValue": 5}, "wildCardReplacements": [], "baseKey": "ttip_company_hq", "textStyle": 0}]}, "additionalInformation": {"_": "AssetInformationModule"}}"#).expect("tail json"),
        ),
        (
            "MapAssetActionAvailableCommand".to_string(),
            serde_json::from_str::<Value>(r#"{"mapAssetId": 151000112, "state": 1, "activatable": false, "toolTip": {"_": "MessageKeyListWildcardCommand", "commandList": []}, "additionalInformation": {"_": "AssetInformationModule"}}"#).expect("tail json"),
        ),
        (
            "MapAssetActionAvailableCommand".to_string(),
            serde_json::from_str::<Value>(r#"{"mapAssetId": 151000113, "state": 1, "activatable": false, "toolTip": {"_": "MessageKeyListWildcardCommand", "commandList": []}, "additionalInformation": {"_": "AssetInformationModule"}}"#).expect("tail json"),
        ),
        (
            "MapAssetActionAvailableCommand".to_string(),
            serde_json::from_str::<Value>(r#"{"mapAssetId": 151000114, "state": 1, "activatable": false, "toolTip": {"_": "MessageKeyListWildcardCommand", "commandList": []}, "additionalInformation": {"_": "AssetInformationModule"}}"#).expect("tail json"),
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_dynamic_notices_are_the_recorded_middle() {
        let tail = ready_tail();
        let (rest, assets) = ready_tail_parts(1);
        let empty = ready_tail_parts(6);
        assert!(empty.0.is_empty() && empty.1.is_empty());
        assert_eq!(tail.len(), 22);
        assert_eq!(rest.len(), 4);
        assert_eq!(assets.len(), 4);
        assert_eq!(rest[..], tail[7..11]);
        assert_eq!(rest[0].0, "UpdateEventSummaryScoreCommand");
        assert_eq!(rest[3].0, "CTBScoreUpdateCommand");
        // The beacon, the equipment state and the notices are produced at runtime.
        assert_eq!(tail[4].0, "BeaconCommand");
        assert_eq!(tail[5].0, "EquipReadyCommand");
        assert_eq!(
            tail[6].1["message"],
            serde_json::json!("0|n|MSG|3|2|msg_equip_ready|")
        );
        assert_eq!(tail[11].0, "LegacyModule");
        assert_eq!(
            tail[11].1["message"],
            serde_json::json!("0|A|ACG|achievement_misc_3d_1|0")
        );
        assert_eq!(assets[..], tail[18..]);
        assert!(
            assets
                .iter()
                .all(|(n, _)| n == "MapAssetActionAvailableCommand")
        );
    }
}
