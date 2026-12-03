use std::collections::BTreeSet;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::data::types::{GameMap, PatchDatabase};
use crate::engine::allies::AllyProfile;
use crate::engine::build_pages::{BuildPage, PageSlot, build_pages, find_page};
use crate::engine::items::{ItemizationContext, recommend_items};
use crate::engine::threat::compute_enemy_threat;
use crate::error::CoreError;
use crate::meta::types::{ItemSlot, LaneRole, MetaBuildData};
use crate::state::{
    ChampSelectState, GameMode, InGameState, ItemSnapshot, MatchEventsSummary, PlayerSnapshot,
};

pub const SCIO_ITEM_SET_UID: &str = "scio-active-item-set";
const SCIO_ITEM_SET_PREFIX: &str = "Scio •";
const HEALTH_POTION_ID: u32 = 2003;
const CONTROL_WARD_ID: u32 = 2055;
const MAX_SITUATIONALS: usize = 6;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LcuItemSetItem {
    pub id: String,
    pub count: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LcuItemSetBlock {
    #[serde(rename = "type")]
    pub block_type: String,
    pub items: Vec<LcuItemSetItem>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LcuItemSetPayload {
    pub uid: String,
    pub title: String,
    #[serde(rename = "type")]
    pub set_type: String,
    pub map: String,
    pub mode: String,
    pub associated_champions: Vec<u32>,
    pub associated_maps: Vec<u32>,
    pub blocks: Vec<LcuItemSetBlock>,
    pub sortrank: usize,
    pub started_from: String,
    pub is_global_for_champions: bool,
    pub is_global_for_maps: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ImportItemSetRequest {
    pub page_id: Option<String>,
    pub opponent_override: Option<String>,
    pub role_override: Option<LaneRole>,
    pub expected_champion_id: Option<u32>,
}

#[derive(Debug, Clone, Copy)]
pub struct ItemSetBuildInput<'a> {
    pub cs: &'a ChampSelectState,
    pub mode: GameMode,
    pub meta: &'a MetaBuildData,
    pub page_id: Option<&'a str>,
    pub db: &'a PatchDatabase,
}

pub fn build_scio_item_sets(
    input: &ItemSetBuildInput<'_>,
) -> Result<Vec<LcuItemSetPayload>, CoreError> {
    if input.cs.local_champion_id == 0 {
        return Err(CoreError::InvalidItemSet {
            reason: String::from("aucun champion sélectionné"),
        });
    }
    let map = GameMap::from_game_mode(input.mode);
    let mut pages = build_pages(input.meta, input.db, map);
    let selected = input
        .page_id
        .and_then(|id| find_page(&pages, id))
        .map(|page| page.id.clone());
    pages.sort_by_key(|page| selected.as_ref().is_some_and(|id| *id != page.id));

    let choices: Vec<Option<&BuildPage>> = if pages.is_empty() {
        vec![None]
    } else {
        pages.iter().map(Some).collect()
    };
    let mut sets = Vec::new();
    for (page, sortrank) in choices.iter().zip((0..choices.len()).rev()) {
        let blocks = page_blocks(*page, input, map);
        if !blocks.is_empty() {
            sets.push(item_set_payload(
                input,
                map,
                (*page, sets.len(), sortrank),
                blocks,
            ));
        }
    }
    if sets.is_empty() {
        return Err(CoreError::InvalidItemSet {
            reason: String::from("aucun item valide pour ce champion et cette carte"),
        });
    }
    Ok(sets)
}

fn item_set_payload(
    input: &ItemSetBuildInput<'_>,
    map: GameMap,
    position: (Option<&BuildPage>, usize, usize),
    blocks: Vec<LcuItemSetBlock>,
) -> LcuItemSetPayload {
    let (page, rank, sortrank) = position;
    let name = page.map_or_else(
        || champion_name(input.cs, input.db),
        |chosen| chosen.name.clone(),
    );
    LcuItemSetPayload {
        uid: if rank == 0 {
            String::from(SCIO_ITEM_SET_UID)
        } else {
            format!("{SCIO_ITEM_SET_UID}-{}", rank.saturating_add(1))
        },
        title: format!("{SCIO_ITEM_SET_PREFIX} {name}"),
        set_type: String::from("custom"),
        map: String::from("any"),
        mode: String::from("any"),
        associated_champions: vec![input.cs.local_champion_id],
        associated_maps: vec![match map {
            GameMap::SummonersRift => 11,
            GameMap::HowlingAbyss => 12,
        }],
        blocks,
        sortrank,
        started_from: String::from("blank"),
        is_global_for_champions: false,
        is_global_for_maps: false,
    }
}

fn champion_name(cs: &ChampSelectState, db: &PatchDatabase) -> String {
    db.champion_by_id(cs.local_champion_id)
        .map_or_else(|| cs.local_champion.clone(), |c| c.name.clone())
}

fn page_blocks(
    page: Option<&BuildPage>,
    input: &ItemSetBuildInput<'_>,
    map: GameMap,
) -> Vec<LcuItemSetBlock> {
    let none = BTreeSet::new();
    let valid = |ids: &[u32]| filter_valid_items(ids, input.db, map, &none);
    let mut blocks = Vec::new();
    let (mut core, mut boots) = (Vec::new(), Vec::new());
    let mut alternatives = BTreeSet::new();
    if let Some(chosen) = page {
        let starters: Vec<u32> = chosen.starter_items.iter().map(|item| item.id).collect();
        push_block(&mut blocks, "Départ", &valid(&starters));
        core = valid(&slot_ids(&chosen.items));
        boots = valid(
            &chosen
                .boots
                .as_ref()
                .map_or_default(|slot| vec![slot.item.id]),
        );
        let full: Vec<u32> = boots.iter().chain(&core).copied().collect();
        push_block(&mut blocks, "Build complet : bottes + 5 items", &full);
        for slot in chosen.boots.iter().chain(&chosen.items) {
            let ids: Vec<u32> = slot.alternatives.iter().map(|alt| alt.item.id).collect();
            push_block(&mut blocks, &alternatives_label(slot), &valid(&ids));
            alternatives.extend(ids);
        }
    }
    let situationals = build_situational_ids(input, map, (&core, &boots), alternatives);
    push_block(&mut blocks, "Situationnels", &situationals);
    if map == GameMap::SummonersRift && !blocks.is_empty() {
        let consumables = valid(&[HEALTH_POTION_ID, CONTROL_WARD_ID]);
        push_block(&mut blocks, "Consommables", &consumables);
    }
    blocks
}

fn slot_ids(slots: &[PageSlot]) -> Vec<u32> {
    slots.iter().map(|slot| slot.item.id).collect()
}

fn alternatives_label(slot: &PageSlot) -> String {
    let reasons: Vec<&str> = slot
        .alternatives
        .iter()
        .map(|alt| alt.reason.as_str())
        .collect();
    format!("Au lieu de {} : {}", slot.item.name, reasons.join(" / "))
}

fn build_situational_ids(
    input: &ItemSetBuildInput<'_>,
    map: GameMap,
    planned: (&[u32], &[u32]),
    mut exclude: BTreeSet<u32>,
) -> Vec<u32> {
    let (core, boots) = planned;
    exclude.extend(core.iter().chain(boots));
    let mut candidates = draft_adapted_candidates(input, map, core, boots);
    for slot in [ItemSlot::Slot4, ItemSlot::Slot5, ItemSlot::Slot3] {
        if let Some(stats) = input.meta.slot_priors.get(&slot) {
            for stat in stats {
                candidates.push(stat.item_id);
            }
        }
    }
    let mut valid = filter_valid_items(&candidates, input.db, map, &exclude);
    valid.truncate(MAX_SITUATIONALS);
    valid
}

fn draft_adapted_candidates(
    input: &ItemSetBuildInput<'_>,
    map: GameMap,
    core: &[u32],
    boots: &[u32],
) -> Vec<u32> {
    let resolved_role = input.meta.role.pool_key();
    let synthetic = build_synthetic_draft_game(input.cs, resolved_role, core, boots, input.db);
    let threat = compute_enemy_threat(&synthetic, input.db, map);
    let advice = recommend_items(
        &ItemizationContext {
            in_game: &synthetic,
            map,
            threat: &threat,
            allies: &AllyProfile::default(),
            combat: None,
            lane_diff: 0,
            meta: input.meta,
            page: None,
        },
        input.db,
    );
    let mut out = Vec::new();
    for sitting in advice.sitting_components.iter().take(2) {
        if let Some(upgrade) = sitting.upgrades_into {
            out.push(upgrade);
        }
        out.push(sitting.item_id);
    }
    for rec in advice.recommended_items {
        out.push(rec.item_id);
    }
    out
}

fn synthetic_player(
    champion: String,
    team: &str,
    role: String,
    items: Vec<ItemSnapshot>,
    is_local_player: bool,
) -> PlayerSnapshot {
    PlayerSnapshot {
        champion,
        team: String::from(team),
        role,
        level: 11,
        kills: 0,
        deaths: 0,
        assists: 0,
        creep_score: 0,
        summoners: [String::new(), String::new()],
        items,
        equipped_gold: 0,
        is_local_player,
        keystone_rune: None,
        secondary_rune_tree: None,
        is_dead: false,
        respawn_timer_sec: 0,
    }
}

fn build_synthetic_draft_game(
    cs: &ChampSelectState,
    resolved_role: &str,
    core: &[u32],
    boots: &[u32],
    db: &PatchDatabase,
) -> InGameState {
    let local_name = champion_name(cs, db);
    let local_items: Vec<ItemSnapshot> = core
        .iter()
        .chain(boots.first())
        .copied()
        .map(|id| ItemSnapshot {
            id,
            name: String::new(),
            total_gold: db.item(id).map_or(0, |e| e.gold.total),
        })
        .collect();
    let mut players = vec![synthetic_player(
        local_name.clone(),
        "ORDER",
        String::from(resolved_role),
        local_items,
        true,
    )];
    for enemy in &cs.enemies {
        let name = enemy.champion.trim();
        if !name.is_empty() && name != "En attente" {
            players.push(synthetic_player(
                name.to_owned(),
                "CHAOS",
                enemy.role.clone(),
                Vec::new(),
                false,
            ));
        }
    }
    InGameState {
        rune_perk_ids: Vec::new(),
        game_time_sec: 900,
        active_champion: local_name,
        current_gold: 0,
        free_item_slots: 2,
        at_fountain: true,
        in_combat: false,
        is_dead: false,
        team_gold_diff: 0,
        players,
        objectives: Vec::new(),
        events_summary: MatchEventsSummary::default(),
        aram_modifiers: None,
        mayhem: None,
        skill_ranks: None,
        active_timers: Vec::new(),
        spike_alerts: Vec::new(),
        timeline: Vec::new(),
        champion_stats: None,
    }
}

fn filter_valid_items(
    ids: &[u32],
    db: &PatchDatabase,
    map: GameMap,
    exclude: &BTreeSet<u32>,
) -> Vec<u32> {
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for &id in ids {
        if id == 0
            || exclude.contains(&id)
            || (map == GameMap::HowlingAbyss && matches!(id, HEALTH_POTION_ID | CONTROL_WARD_ID))
            || !seen.insert(id)
        {
            continue;
        }
        if db
            .item(id)
            .is_some_and(|entry| entry.gold.purchasable && entry.maps.allows(map))
        {
            out.push(id);
        }
    }
    out
}

fn push_block(blocks: &mut Vec<LcuItemSetBlock>, label: &str, item_ids: &[u32]) {
    if item_ids.is_empty() {
        return;
    }
    let items = item_ids
        .iter()
        .map(|id| LcuItemSetItem {
            id: id.to_string(),
            count: 1,
        })
        .collect();
    blocks.push(LcuItemSetBlock {
        block_type: String::from(label),
        items,
    });
}

pub fn merge_item_sets_payload(
    existing: Value,
    account_id: u64,
    scio_sets: &[LcuItemSetPayload],
    timestamp_ms: u64,
) -> Result<Value, CoreError> {
    let Value::Object(mut root) = existing else {
        return Err(CoreError::InvalidPayload {
            source_name: "LCU item-sets",
            reason: String::from("réponse item-sets inattendue (objet JSON requis)"),
        });
    };
    let Some(Value::Array(existing_sets)) = root.remove("itemSets") else {
        return Err(CoreError::InvalidPayload {
            source_name: "LCU item-sets",
            reason: String::from("champ itemSets absent ou invalide (tableau JSON requis)"),
        });
    };
    let mut sets: Vec<Value> = existing_sets
        .into_iter()
        .filter(|entry| !is_scio_item_set(entry))
        .collect();
    for scio_set in scio_sets {
        sets.push(serde_json::to_value(scio_set)?);
    }

    let resolved_account = root
        .get("accountId")
        .and_then(Value::as_u64)
        .filter(|&id| id > 0)
        .unwrap_or(account_id);
    let _ = root.insert(String::from("accountId"), json!(resolved_account));
    let _ = root.insert(String::from("itemSets"), Value::Array(sets));
    let _ = root.insert(String::from("timestamp"), json!(timestamp_ms));
    Ok(Value::Object(root))
}

fn is_scio_item_set(entry: &Value) -> bool {
    let uid_match = entry
        .get("uid")
        .and_then(Value::as_str)
        .is_some_and(|uid| uid == SCIO_ITEM_SET_UID || uid.starts_with("scio-"));
    let title_match = entry
        .get("title")
        .and_then(Value::as_str)
        .is_some_and(|title| title.starts_with(SCIO_ITEM_SET_PREFIX));
    uid_match || title_match
}

#[must_use]
pub(crate) fn now_epoch_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|dur| u64::try_from(dur.as_millis()).ok())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{
        ItemSetBuildInput, LcuItemSetPayload, SCIO_ITEM_SET_UID, build_scio_item_sets,
        merge_item_sets_payload,
    };
    use crate::config::EloBracket;
    use crate::data::builtin::builtin_fallback_db;
    use crate::error::CoreError;
    use crate::lcu::types::LcuCurrentSummoner;
    use crate::meta::fallback::{NoopLcuRuneProvider, build_fallback_meta};
    use crate::meta::types::{LaneRole, MetaBuildData, MetaQuery};
    use crate::state::{ChampSelectState, DraftPick, GameMode};

    fn sample_cs_with_healers() -> ChampSelectState {
        ChampSelectState {
            local_champion: String::from("Ahri"),
            local_champion_id: 103,
            assigned_role: String::from("MID"),
            detected_opponent: String::from("Vladimir"),
            detected_opponent_id: Some(8),
            rune_page_name: String::from("Scio • Ahri"),
            runes_imported: false,
            item_set_name: String::new(),
            item_set_imported: false,
            allies: Vec::new(),
            enemies: vec![
                DraftPick {
                    role: String::from("TOP"),
                    champion: String::from("Aatrox"),
                    is_local_player: false,
                },
                DraftPick {
                    role: String::from("MID"),
                    champion: String::from("Vladimir"),
                    is_local_player: false,
                },
                DraftPick {
                    role: String::from("UTILITY"),
                    champion: String::from("Soraka"),
                    is_local_player: false,
                },
            ],
            bans: Vec::new(),
            ..ChampSelectState::default()
        }
    }

    fn first_set(input: &ItemSetBuildInput<'_>) -> Result<LcuItemSetPayload, CoreError> {
        build_scio_item_sets(input)?
            .into_iter()
            .next()
            .ok_or(CoreError::OfflineCacheUnavailable)
    }

    #[test]
    fn item_set_builder_generates_map_specific_blocks_and_filters_invalid_items()
    -> Result<(), CoreError> {
        let db = builtin_fallback_db();
        let cs = sample_cs_with_healers();
        let query = MetaQuery {
            patch: String::from("offline"),
            champion_id: 103,
            champion_key: String::from("Ahri"),
            role: LaneRole::Mid,
            elo: EloBracket::EmeraldPlus,
            opponent_id: Some(8),
        };
        let meta = build_fallback_meta(&query, Some(&db), &NoopLcuRuneProvider);
        let rift = first_set(&ItemSetBuildInput {
            cs: &cs,
            mode: GameMode::RankedSolo,
            meta: &meta,
            page_id: None,
            db: &db,
        })?;
        assert_eq!(rift.associated_champions, vec![103]);
        assert_eq!(rift.associated_maps, vec![11]);
        assert!(rift.blocks.iter().any(|b| b.block_type == "Consommables"
            && b.items.iter().any(|it| it.id == "2055")));
        let core_items = rift
            .blocks
            .iter()
            .find(|b| b.block_type.starts_with("Build complet"))
            .map(|b| b.items.len());
        assert!(core_items.is_some_and(|count| (2..=6).contains(&count)));

        let aram = first_set(&ItemSetBuildInput {
            cs: &cs,
            mode: GameMode::Aram,
            meta: &meta,
            page_id: None,
            db: &db,
        })?;
        assert_eq!(aram.associated_maps, vec![12]);
        assert!(!aram.blocks.iter().any(|b| b.block_type == "Consommables"));
        assert!(
            !aram
                .blocks
                .iter()
                .any(|b| b.items.iter().any(|it| it.id == "1056" || it.id == "2055"))
        );
        Ok(())
    }

    #[test]
    fn merge_item_sets_replaces_only_scio_sets_and_preserves_personal_sets() -> Result<(), CoreError>
    {
        let db = builtin_fallback_db();
        let cs = sample_cs_with_healers();
        let meta = build_fallback_meta(
            &MetaQuery {
                patch: String::from("offline"),
                champion_id: 103,
                champion_key: String::from("Ahri"),
                role: LaneRole::Mid,
                elo: EloBracket::EmeraldPlus,
                opponent_id: None,
            },
            Some(&db),
            &NoopLcuRuneProvider,
        );
        let scio_sets = build_scio_item_sets(&ItemSetBuildInput {
            cs: &cs,
            mode: GameMode::RankedSolo,
            meta: &meta,
            page_id: None,
            db: &db,
        })?;
        let existing = json!({
            "accountId": 4242,
            "timestamp": 1000,
            "itemSets": [
                {"uid": "user-custom-1", "title": "Mon build perso", "customFlag": true, "blocks": []},
                {"uid": SCIO_ITEM_SET_UID, "title": "Scio • OldChamp", "blocks": []},
                {"uid": "scio-active-item-set-2", "title": "Scio • OldPage", "blocks": []}
            ]
        });
        let merged = merge_item_sets_payload(existing, 9999, &scio_sets, 5555)?;
        let sets = merged
            .get("itemSets")
            .and_then(serde_json::Value::as_array)
            .ok_or(CoreError::OfflineCacheUnavailable)?;
        assert_eq!(sets.len(), 2);
        assert_eq!(sets[0]["uid"], "user-custom-1");
        assert_eq!(sets[0]["customFlag"], true);
        assert_eq!(sets[1]["uid"], SCIO_ITEM_SET_UID);
        assert_eq!(sets[1]["title"], "Scio • BURST AP");
        assert_eq!(merged["accountId"], 4242);
        assert_eq!(merged["timestamp"], 5555);
        Ok(())
    }

    #[test]
    fn merge_item_sets_rejects_unreadable_payloads() -> Result<(), CoreError> {
        let db = builtin_fallback_db();
        let cs = sample_cs_with_healers();
        let meta = build_fallback_meta(
            &MetaQuery {
                patch: String::from("offline"),
                champion_id: 103,
                champion_key: String::from("Ahri"),
                role: LaneRole::Mid,
                elo: EloBracket::EmeraldPlus,
                opponent_id: None,
            },
            Some(&db),
            &NoopLcuRuneProvider,
        );
        let scio_sets = build_scio_item_sets(&ItemSetBuildInput {
            cs: &cs,
            mode: GameMode::RankedSolo,
            meta: &meta,
            page_id: None,
            db: &db,
        })?;

        let fresh = merge_item_sets_payload(json!({"itemSets": []}), 777, &scio_sets, 1234)?;
        assert_eq!(fresh["accountId"], 777);
        assert_eq!(fresh["itemSets"].as_array().map(Vec::len), Some(1));

        for unreadable in [
            json!(["bad"]),
            json!({}),
            json!({"itemSets": null}),
            json!({"itemSets": "oops"}),
        ] {
            let merged = merge_item_sets_payload(unreadable, 777, &scio_sets, 1234);
            assert!(matches!(merged, Err(CoreError::InvalidPayload { .. })));
        }

        let summoner: LcuCurrentSummoner =
            serde_json::from_str(r#"{"summonerId": 777, "accountId": null}"#)?;
        assert_eq!(summoner.summoner_id, Some(777));
        assert_eq!(summoner.account_id, None);
        Ok(())
    }

    #[test]
    fn item_set_builder_adapts_anti_heal_and_respects_resolved_role() -> Result<(), CoreError> {
        let db = builtin_fallback_db();
        let cs = sample_cs_with_healers();
        let query = MetaQuery {
            patch: String::from("offline"),
            champion_id: 103,
            champion_key: String::from("Ahri"),
            role: LaneRole::Mid,
            elo: EloBracket::EmeraldPlus,
            opponent_id: Some(8),
        };
        let meta = build_fallback_meta(&query, Some(&db), &NoopLcuRuneProvider);
        let rift = first_set(&ItemSetBuildInput {
            cs: &cs,
            mode: GameMode::RankedSolo,
            meta: &meta,
            page_id: None,
            db: &db,
        })?;
        assert!(
            rift.blocks
                .iter()
                .flat_map(|b| &b.items)
                .any(|it| it.id == "3165" || it.id == "3916")
        );

        let mut flex_support_cs = sample_cs_with_healers();
        flex_support_cs.local_champion = String::from("Soraka");
        flex_support_cs.local_champion_id = 16;
        flex_support_cs.assigned_role = String::from("FLEX");
        let sup_meta = build_fallback_meta(
            &MetaQuery {
                patch: String::from("offline"),
                champion_id: 16,
                champion_key: String::from("Soraka"),
                role: LaneRole::Support,
                elo: EloBracket::EmeraldPlus,
                opponent_id: None,
            },
            Some(&db),
            &NoopLcuRuneProvider,
        );
        let sup_set = first_set(&ItemSetBuildInput {
            cs: &flex_support_cs,
            mode: GameMode::NormalDraft,
            meta: &sup_meta,
            page_id: None,
            db: &db,
        })?;
        assert!(
            sup_set
                .blocks
                .iter()
                .any(|b| b.block_type == "Situationnels")
        );
        Ok(())
    }

    #[test]
    fn item_set_builder_rejects_consumables_only_set_on_rift() {
        let mut db = builtin_fallback_db();
        db.items.retain(|id, _| *id == 2003 || *id == 2055);
        let cs = sample_cs_with_healers();
        let query = MetaQuery {
            patch: String::from("offline"),
            champion_id: 103,
            champion_key: String::from("Ahri"),
            role: LaneRole::Mid,
            elo: EloBracket::EmeraldPlus,
            opponent_id: None,
        };
        let empty_meta = MetaBuildData::empty_for(&query);
        let res = build_scio_item_sets(&ItemSetBuildInput {
            cs: &cs,
            mode: GameMode::RankedSolo,
            meta: &empty_meta,
            page_id: None,
            db: &db,
        });
        assert!(matches!(res, Err(CoreError::InvalidItemSet { .. })));
    }
}
