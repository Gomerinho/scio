use std::collections::BTreeSet;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::data::types::{GameMap, PatchDatabase};
use crate::engine::build_insight::build_style;
use crate::engine::items::{ItemizationContext, recommend_items};
use crate::engine::threat::compute_enemy_threat;
use crate::error::CoreError;
use crate::meta::types::{BuildVariant, ItemSlot, LaneRole, MetaBuildData};
use crate::state::{
    ChampSelectState, GameMode, InGameState, ItemSnapshot, MatchEventsSummary, PlayerSnapshot,
};

pub const SCIO_ITEM_SET_UID: &str = "scio-active-item-set";
const SCIO_ITEM_SET_PREFIX: &str = "Scio •";
const HEALTH_POTION_ID: u32 = 2003;
const CONTROL_WARD_ID: u32 = 2055;
const MAX_BOOTS: usize = 3;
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
    pub sortrank: u32,
    pub started_from: String,
    pub is_global_for_champions: bool,
    pub is_global_for_maps: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ImportItemSetRequest {
    pub variant: Option<BuildVariant>,
    pub opponent_override: Option<String>,
    pub role_override: Option<LaneRole>,
    pub expected_champion_id: Option<u32>,
}

#[derive(Debug, Clone, Copy)]
pub struct ItemSetBuildInput<'a> {
    pub cs: &'a ChampSelectState,
    pub mode: GameMode,
    pub meta: &'a MetaBuildData,
    pub variant: Option<&'a BuildVariant>,
    pub db: &'a PatchDatabase,
}

pub fn build_scio_item_set(input: &ItemSetBuildInput<'_>) -> Result<LcuItemSetPayload, CoreError> {
    if input.cs.local_champion_id == 0 {
        return Err(CoreError::InvalidItemSet {
            reason: String::from("aucun champion sélectionné"),
        });
    }
    let map = GameMap::from_game_mode(input.mode);
    let map_id = match map {
        GameMap::SummonersRift => 11,
        GameMap::HowlingAbyss => 12,
    };
    let variant = input.variant.or_else(|| input.meta.build_variants.first());
    let (starters, boots, core, core_label) = extract_variant_items(input, variant, map);
    let situationals = build_situational_ids(input, map, &core, &boots);

    let mut blocks = Vec::new();
    push_block(&mut blocks, "Départ", &starters);
    push_block(&mut blocks, "Bottes", &boots);
    push_block(&mut blocks, &core_label, &core);
    push_alternative_blocks(&mut blocks, input, variant, map);
    push_block(&mut blocks, "Situationnels", &situationals);

    if blocks.is_empty() {
        return Err(CoreError::InvalidItemSet {
            reason: String::from("aucun item valide pour ce champion et cette carte"),
        });
    }

    if map == GameMap::SummonersRift {
        let consumables = filter_valid_items(
            &[HEALTH_POTION_ID, CONTROL_WARD_ID],
            input.db,
            map,
            &BTreeSet::new(),
        );
        push_block(&mut blocks, "Consommables", &consumables);
    }

    let champ_name = input
        .db
        .champion_by_id(input.cs.local_champion_id)
        .map_or_else(|| input.cs.local_champion.clone(), |c| c.name.clone());

    Ok(LcuItemSetPayload {
        uid: String::from(SCIO_ITEM_SET_UID),
        title: format!("{SCIO_ITEM_SET_PREFIX} {champ_name}"),
        set_type: String::from("custom"),
        map: String::from("any"),
        mode: String::from("any"),
        associated_champions: vec![input.cs.local_champion_id],
        associated_maps: vec![map_id],
        blocks,
        sortrank: 0,
        started_from: String::from("blank"),
        is_global_for_champions: false,
        is_global_for_maps: false,
    })
}

fn extract_variant_items(
    input: &ItemSetBuildInput<'_>,
    variant: Option<&BuildVariant>,
    map: GameMap,
) -> (Vec<u32>, Vec<u32>, Vec<u32>, String) {
    let empty_exclude = BTreeSet::new();
    let raw_starters = variant
        .filter(|v| !v.starter_items.is_empty())
        .map_or(input.meta.starter_items.as_slice(), |v| {
            v.starter_items.as_slice()
        });
    let starters = filter_valid_items(raw_starters, input.db, map, &empty_exclude);

    let mut raw_boots = variant.map_or_default(|v| v.boots_items.clone());
    if let Some(slot_boots) = input.meta.slot_priors.get(&ItemSlot::Boots) {
        for stat in slot_boots {
            raw_boots.push(stat.item_id);
        }
    }
    let mut boots = filter_valid_items(&raw_boots, input.db, map, &empty_exclude);
    boots.truncate(MAX_BOOTS);

    let raw_core = variant
        .filter(|v| !v.core_items.is_empty())
        .map_or(input.meta.core_items.as_slice(), |v| {
            v.core_items.as_slice()
        });
    let core = filter_valid_items(raw_core, input.db, map, &empty_exclude);

    let style = build_style(&core, input.db);
    let core_label = variant
        .filter(|v| !v.label.is_empty() && v.label != "Recommandé")
        .map_or_else(
            || format!("Core Build — {style}"),
            |v| format!("Core Build ({}) — {style}", v.label),
        );
    (starters, boots, core, core_label)
}

fn push_alternative_blocks(
    blocks: &mut Vec<LcuItemSetBlock>,
    input: &ItemSetBuildInput<'_>,
    selected: Option<&BuildVariant>,
    map: GameMap,
) {
    let selected_core = selected.map_or(&[][..], |v| v.core_items.as_slice());
    for other in &input.meta.build_variants {
        if other.core_items == selected_core {
            continue;
        }
        let core = filter_valid_items(&other.core_items, input.db, map, &BTreeSet::new());
        let label = format!(
            "{} — {} · {:.1} % WR",
            other.label,
            build_style(&core, input.db),
            other.win_rate * 100.0
        )
        .replace('.', ",");
        push_block(blocks, &label, &core);
    }
}

fn build_situational_ids(
    input: &ItemSetBuildInput<'_>,
    map: GameMap,
    core: &[u32],
    boots: &[u32],
) -> Vec<u32> {
    let exclude: BTreeSet<u32> = core.iter().copied().chain(boots.iter().copied()).collect();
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
            lane_diff: 0,
            meta: input.meta,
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
    let local_name = db
        .champion_by_id(cs.local_champion_id)
        .map_or_else(|| cs.local_champion.clone(), |c| c.name.clone());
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
        game_time_sec: 900,
        active_champion: local_name,
        current_gold: 0,
        free_item_slots: 2,
        at_fountain: true,
        is_dead: false,
        team_gold_diff: 0,
        players,
        objectives: Vec::new(),
        events_summary: MatchEventsSummary::default(),
        aram_modifiers: None,
        mayhem: None,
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
    existing: Option<Value>,
    account_id: u64,
    scio_set: &LcuItemSetPayload,
    timestamp_ms: u64,
) -> Result<Value, CoreError> {
    let mut root = match existing {
        None => serde_json::Map::new(),
        Some(Value::Object(map)) => map,
        Some(_) => {
            return Err(CoreError::InvalidPayload {
                source_name: "LCU item-sets",
                reason: String::from("réponse item-sets inattendue (objet JSON requis)"),
            });
        }
    };
    let existing_sets = match root.remove("itemSets") {
        None | Some(Value::Null) => Vec::new(),
        Some(Value::Array(arr)) => arr,
        Some(_) => {
            return Err(CoreError::InvalidPayload {
                source_name: "LCU item-sets",
                reason: String::from("champ itemSets invalide (tableau JSON requis)"),
            });
        }
    };
    let mut sets: Vec<Value> = existing_sets
        .into_iter()
        .filter(|entry| !is_scio_item_set(entry))
        .collect();
    sets.push(serde_json::to_value(scio_set)?);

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
        ItemSetBuildInput, SCIO_ITEM_SET_UID, build_scio_item_set, merge_item_sets_payload,
    };
    use crate::config::EloBracket;
    use crate::data::builtin::builtin_fallback_db;
    use crate::error::CoreError;
    use crate::lcu::types::LcuCurrentSummoner;
    use crate::meta::fallback::{NoopLcuRuneProvider, build_fallback_meta};
    use crate::meta::types::{BuildVariant, LaneRole, MetaBuildData, MetaQuery};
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
        }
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
        let variant = BuildVariant {
            label: String::from("Alternative #2"),
            starter_items: vec![1056, 1056, 999_999],
            boots_items: vec![3020, 3020, 3111],
            core_items: vec![3118, 4645, 3118, 999_999],
            summoner_spells: Some([4, 14]),
            win_rate: 0.53,
            pick_rate: 0.30,
            games: 1200,
            score: 0.59,
        };

        let rift = build_scio_item_set(&ItemSetBuildInput {
            cs: &cs,
            mode: GameMode::RankedSolo,
            meta: &meta,
            variant: Some(&variant),
            db: &db,
        })?;
        assert_eq!(rift.associated_champions, vec![103]);
        assert_eq!(rift.associated_maps, vec![11]);
        assert!(rift.blocks.iter().any(|b| b.block_type == "Consommables"
            && b.items.iter().any(|it| it.id == "2055")));
        let core_items = rift
            .blocks
            .iter()
            .find(|b| b.block_type.starts_with("Core Build"))
            .map(|b| b.items.len());
        assert_eq!(core_items, Some(2));
        assert!(
            rift.blocks
                .iter()
                .any(|b| b.block_type.starts_with("Recommandé — "))
        );

        let aram = build_scio_item_set(&ItemSetBuildInput {
            cs: &cs,
            mode: GameMode::Aram,
            meta: &meta,
            variant: Some(&variant),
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
    fn merge_item_sets_replaces_only_scio_set_and_preserves_personal_sets() -> Result<(), CoreError>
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
        let scio_set = build_scio_item_set(&ItemSetBuildInput {
            cs: &cs,
            mode: GameMode::RankedSolo,
            meta: &meta,
            variant: None,
            db: &db,
        })?;
        let existing = json!({
            "accountId": 4242,
            "timestamp": 1000,
            "itemSets": [
                {"uid": "user-custom-1", "title": "Mon build perso", "customFlag": true, "blocks": []},
                {"uid": SCIO_ITEM_SET_UID, "title": "Scio • OldChamp", "blocks": []}
            ]
        });
        let merged = merge_item_sets_payload(Some(existing), 9999, &scio_set, 5555)?;
        let sets = merged
            .get("itemSets")
            .and_then(serde_json::Value::as_array)
            .ok_or(CoreError::OfflineCacheUnavailable)?;
        assert_eq!(sets.len(), 2);
        assert_eq!(sets[0]["uid"], "user-custom-1");
        assert_eq!(sets[0]["customFlag"], true);
        assert_eq!(sets[1]["uid"], SCIO_ITEM_SET_UID);
        assert_eq!(sets[1]["title"], "Scio • Ahri");
        assert_eq!(merged["accountId"], 4242);
        assert_eq!(merged["timestamp"], 5555);
        Ok(())
    }

    #[test]
    fn merge_item_sets_handles_404_and_rejects_malformed_payloads() -> Result<(), CoreError> {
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
        let scio_set = build_scio_item_set(&ItemSetBuildInput {
            cs: &cs,
            mode: GameMode::RankedSolo,
            meta: &meta,
            variant: None,
            db: &db,
        })?;

        let fresh = merge_item_sets_payload(None, 777, &scio_set, 1234)?;
        assert_eq!(fresh["accountId"], 777);
        assert_eq!(fresh["itemSets"].as_array().map(Vec::len), Some(1));

        let non_object = merge_item_sets_payload(Some(json!(["bad"])), 777, &scio_set, 1234);
        assert!(matches!(non_object, Err(CoreError::InvalidPayload { .. })));

        let bad_sets =
            merge_item_sets_payload(Some(json!({"itemSets": "oops"})), 777, &scio_set, 1234);
        assert!(matches!(bad_sets, Err(CoreError::InvalidPayload { .. })));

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
        let rift = build_scio_item_set(&ItemSetBuildInput {
            cs: &cs,
            mode: GameMode::RankedSolo,
            meta: &meta,
            variant: None,
            db: &db,
        })?;
        let sit_block = rift
            .blocks
            .iter()
            .find(|b| b.block_type == "Situationnels")
            .ok_or(CoreError::OfflineCacheUnavailable)?;
        assert!(
            sit_block
                .items
                .iter()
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
        let sup_set = build_scio_item_set(&ItemSetBuildInput {
            cs: &flex_support_cs,
            mode: GameMode::NormalDraft,
            meta: &sup_meta,
            variant: None,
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
        let res = build_scio_item_set(&ItemSetBuildInput {
            cs: &cs,
            mode: GameMode::RankedSolo,
            meta: &empty_meta,
            variant: None,
            db: &db,
        });
        assert!(matches!(res, Err(CoreError::InvalidItemSet { .. })));
    }
}
