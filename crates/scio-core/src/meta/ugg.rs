use std::collections::BTreeMap;
use std::sync::Arc;

use serde_json::Value;

use crate::config::EloBracket;
use crate::error::CoreError;
use crate::http::{BoxFuture, HttpClient};
use crate::meta::MetaProvider;
use crate::meta::types::{
    BuildVariant, CorePath, DEFAULT_BAYESIAN_PRIOR_WEIGHT, ItemSlot, LaneRole,
    META_CACHE_SCHEMA_VERSION, MetaBuildData, MetaQuery, MetaSource, RunePageRecommendation,
    SkillKey, SlotItemStat, bayesian_smooth_win_rate, is_valid_rune_setup, ratio_from_counts,
    weighted_meta_score,
};

const WORLD_REGION: &str = "12";
const BOOTS: [u32; 9] = [1001, 2422, 3006, 3009, 3020, 3047, 3111, 3117, 3158];
const SLOTS: [ItemSlot; 5] = [
    ItemSlot::Slot1,
    ItemSlot::Slot2,
    ItemSlot::Slot3,
    ItemSlot::Slot4,
    ItemSlot::Slot5,
];
const SITUATIONAL_LISTS: usize = 3;

#[derive(Debug, Clone)]
pub struct UggProvider {
    http: Arc<dyn HttpClient>,
}

fn invalid(reason: &str) -> CoreError {
    CoreError::InvalidPayload {
        source_name: "U.GG",
        reason: reason.to_owned(),
    }
}

fn number(value: &Value) -> Option<u32> {
    value
        .as_u64()
        .and_then(|n| u32::try_from(n).ok())
        .or_else(|| value.as_str().and_then(|s| s.parse().ok()))
}

fn counted(value: Option<&Value>) -> Option<(u32, u32, &Value)> {
    let row = value?.as_array()?;
    Some((number(row.first()?)?, number(row.get(1)?)?, row.get(2)?))
}

fn id_list(value: &Value) -> Vec<u32> {
    value
        .as_array()
        .map_or_default(|ids| ids.iter().filter_map(number).collect())
}

fn patch_slug(patch: &str) -> Option<String> {
    let mut parts = patch.split('.');
    let major: u32 = parts.next()?.parse().ok()?;
    let minor: u32 = parts.next()?.parse().ok()?;
    Some(format!("{major}_{minor}"))
}

const fn role_key(role: LaneRole) -> &'static str {
    match role {
        LaneRole::Jungle => "1",
        LaneRole::Support => "2",
        LaneRole::Bottom => "3",
        LaneRole::Top => "4",
        LaneRole::Mid => "5",
        LaneRole::Aram | LaneRole::AramMayhem => "6",
    }
}

const fn rank_key(query: &MetaQuery) -> &'static str {
    if query.role.is_aram_like() {
        return "8";
    }
    match query.elo {
        EloBracket::EmeraldPlus => "17",
        EloBracket::Gold => "5",
        EloBracket::AllRanks => "8",
    }
}

fn item_stat(id: u32, wins: u32, games: u32, total: u32, baseline: f32) -> SlotItemStat {
    let raw_win_rate = ratio_from_counts(wins, games);
    let pick_rate = ratio_from_counts(games, total);
    SlotItemStat {
        item_id: id,
        raw_win_rate,
        smoothed_win_rate: bayesian_smooth_win_rate(
            raw_win_rate,
            games,
            baseline,
            DEFAULT_BAYESIAN_PRIOR_WEIGHT,
        ),
        pick_rate,
        games,
        score: weighted_meta_score(raw_win_rate, pick_rate, games, baseline),
    }
}

fn situational_stats(list: &Value, baseline: f32) -> Vec<SlotItemStat> {
    let rows: Vec<(u32, u32, u32)> = list.as_array().map_or_default(|rows| {
        rows.iter()
            .filter_map(Value::as_array)
            .filter_map(|row| {
                let id = number(row.first()?)?;
                (!BOOTS.contains(&id)).then_some((id, number(row.get(1)?)?, number(row.get(2)?)?))
            })
            .filter(|&(_, _, games)| games > 0)
            .collect()
    });
    let total = rows
        .iter()
        .fold(0_u32, |acc, row| acc.saturating_add(row.2));
    let mut stats: Vec<SlotItemStat> = rows
        .into_iter()
        .map(|(id, wins, games)| item_stat(id, wins, games, total, baseline))
        .collect();
    stats.sort_by(|a, b| {
        b.score
            .total_cmp(&a.score)
            .then_with(|| b.games.cmp(&a.games))
    });
    stats
}

struct ParsedItems {
    slot_priors: BTreeMap<ItemSlot, Vec<SlotItemStat>>,
    core_items: Vec<u32>,
    boots: Vec<u32>,
    core_path: CorePath,
}

fn parse_items(entry: &[Value], baseline: f32) -> Result<ParsedItems, CoreError> {
    let (games, wins, ids) =
        counted(entry.get(3)).ok_or_else(|| invalid("items de base absents"))?;
    let (boots, core): (Vec<u32>, Vec<u32>) =
        id_list(ids).into_iter().partition(|id| BOOTS.contains(id));
    if core.is_empty() {
        return Err(invalid("aucun item de base"));
    }
    let mut positions: Vec<Vec<SlotItemStat>> = core
        .iter()
        .map(|&id| vec![item_stat(id, wins, games, games, baseline)])
        .collect();
    let situational = entry.get(5).and_then(Value::as_array);
    for list in situational.into_iter().flatten().take(SITUATIONAL_LISTS) {
        positions.push(situational_stats(list, baseline));
    }
    let mut slot_priors: BTreeMap<ItemSlot, Vec<SlotItemStat>> = SLOTS
        .into_iter()
        .zip(positions.iter().cloned())
        .filter(|(_, stats)| !stats.is_empty())
        .collect();
    if !boots.is_empty() {
        let stats = boots
            .iter()
            .map(|&id| item_stat(id, wins, games, games, baseline))
            .collect();
        let _ = slot_priors.insert(ItemSlot::Boots, stats);
    }
    let core_items = positions
        .iter()
        .take(3)
        .filter_map(|stats| stats.first().map(|stat| stat.item_id))
        .collect();
    Ok(ParsedItems {
        slot_priors,
        core_items,
        boots,
        core_path: CorePath {
            items: id_list(ids),
            games,
            wins,
        },
    })
}

fn parse_rune_page(
    entry: &[Value],
    query: &MetaQuery,
    total_games: u32,
    baseline: f32,
) -> Option<RunePageRecommendation> {
    let row = entry.first()?.as_array()?;
    let games = number(row.first()?)?;
    let wins = number(row.get(1)?)?;
    let primary = number(row.get(2)?)?;
    let sub = number(row.get(3)?)?;
    let perks = id_list(row.get(4)?);
    let (_, _, shards) = counted(entry.get(8))?;
    let shards = id_list(shards);
    if games == 0 || !is_valid_rune_setup(primary, sub, &perks, &shards) {
        return None;
    }
    let win_rate = ratio_from_counts(wins, games);
    let pick_rate = ratio_from_counts(games, total_games);
    Some(RunePageRecommendation {
        name: format!("U.GG {} ({})", query.champion_key, query.role.cache_slug()),
        primary_style_id: primary,
        sub_style_id: sub,
        selected_perk_ids: perks,
        stat_shard_ids: shards,
        win_rate,
        pick_rate,
        games,
        score: weighted_meta_score(win_rate, pick_rate, games, baseline),
        matchup_specific: false,
    })
}

fn parse_skills(entry: &[Value]) -> (Vec<SkillKey>, Vec<SkillKey>) {
    let Some(row) = entry.get(4).and_then(Value::as_array) else {
        return (Vec::new(), Vec::new());
    };
    let order = row.get(2).and_then(Value::as_array).map_or_default(|keys| {
        keys.iter()
            .filter_map(|key| key.as_str().and_then(SkillKey::parse))
            .collect()
    });
    let priority = row.get(3).and_then(Value::as_str).map_or_default(|keys| {
        keys.chars()
            .filter_map(|key| SkillKey::parse(&key.to_string()))
            .collect()
    });
    (priority, order)
}

impl UggProvider {
    #[must_use]
    pub const fn new(http: Arc<dyn HttpClient>) -> Self {
        Self { http }
    }

    pub fn build_url(query: &MetaQuery) -> Result<String, CoreError> {
        let patch = patch_slug(&query.patch).ok_or_else(|| invalid("patch inconnu"))?;
        let queue = if query.role.is_aram_like() {
            "normal_aram"
        } else {
            "ranked_solo_5x5"
        };
        Ok(format!(
            "https://stats2.u.gg/lol/1.5/overview/{patch}/{queue}/{}/1.5.0.json",
            query.champion_id
        ))
    }

    pub fn parse_response(raw: &str, query: &MetaQuery) -> Result<MetaBuildData, CoreError> {
        let root: Value = serde_json::from_str(raw)?;
        let entry = root
            .get(WORLD_REGION)
            .and_then(|region| region.get(rank_key(query)))
            .and_then(|rank| rank.get(role_key(query.role)))
            .and_then(|role| role.get(0))
            .and_then(Value::as_array)
            .ok_or_else(|| invalid("entrée région/rang/rôle absente"))?;
        let (total_wins, total_games) =
            entry
                .get(6)
                .and_then(Value::as_array)
                .map_or((0, 0), |row| {
                    let count = |idx: usize| row.get(idx).and_then(number).unwrap_or(0);
                    (count(0), count(1))
                });
        let baseline = if total_games == 0 {
            0.5
        } else {
            ratio_from_counts(total_wins, total_games).clamp(0.3, 0.7)
        };
        let items = parse_items(entry, baseline)?;
        let rune_pages: Vec<RunePageRecommendation> =
            parse_rune_page(entry, query, total_games, baseline)
                .into_iter()
                .collect();
        let (summoner_spells, starter_items) = parse_spells_and_starters(entry);
        let (skill_priority, skill_order) = parse_skills(entry);
        let variant = build_variant(
            &items,
            (starter_items.clone(), summoner_spells),
            (total_games, baseline),
        );
        Ok(MetaBuildData {
            schema_version: META_CACHE_SCHEMA_VERSION,
            source: MetaSource::Ugg,
            patch: query.patch.clone(),
            champion_id: query.champion_id,
            role: query.role,
            elo: query.elo,
            opponent_id: None,
            baseline_win_rate: baseline,
            starter_options: vec![starter_items.clone()],
            starter_items,
            core_items: items.core_items,
            slot_priors: items.slot_priors,
            rune_page: rune_pages.first().cloned(),
            rune_pages,
            build_variants: vec![variant],
            core_paths: vec![items.core_path],
            skill_priority,
            skill_order,
            summoner_spells,
            counters: Vec::new(),
            augment_synergies: Vec::new(),
            ranking: None,
        })
    }
}

fn build_variant(
    items: &ParsedItems,
    (starter_items, summoner_spells): (Vec<u32>, Option<[u32; 2]>),
    (total_games, baseline): (u32, f32),
) -> BuildVariant {
    let path = &items.core_path;
    let win_rate = ratio_from_counts(path.wins, path.games);
    let pick_rate = ratio_from_counts(path.games, total_games);
    BuildVariant {
        label: String::from("Recommandé"),
        starter_items,
        boots_items: items.boots.clone(),
        core_items: items.core_items.clone(),
        summoner_spells,
        win_rate,
        pick_rate,
        games: path.games,
        score: weighted_meta_score(win_rate, pick_rate, path.games, baseline),
    }
}

fn parse_spells_and_starters(entry: &[Value]) -> (Option<[u32; 2]>, Vec<u32>) {
    let spells = counted(entry.get(1)).and_then(|(_, _, ids)| match id_list(ids)[..] {
        [a, b] => Some([a, b]),
        _ => None,
    });
    let starters = counted(entry.get(2)).map_or_default(|(_, _, ids)| id_list(ids));
    (spells, starters)
}

impl MetaProvider for UggProvider {
    fn fetch_meta<'a>(
        &'a self,
        query: &'a MetaQuery,
    ) -> BoxFuture<'a, Result<MetaBuildData, CoreError>> {
        Box::pin(async move {
            let url = Self::build_url(query)?;
            let raw = self.http.get_text(&url).await?;
            Self::parse_response(&raw, query)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"{"12":{"17":{"5":[[
        [100,55,8100,8200,[8112,8139,8140,8106,8210,8226]],
        [90,50,[4,14]],
        [80,44,[1056,2003]],
        [70,40,[3118,3158,3100]],
        [60,35,["W","Q","E","Q","Q","R"],"QWE"],
        [[[3157,10,18],[4645,5,8]],[[3089,4,6]],[],[[2055,3,5]],[],[]],
        [40,80],false,[95,50,["5005","5008","5001"]],[],[],[],[]],"2026-12-01T00:00:00Z"]}}}"#;

    fn query(role: LaneRole, patch: &str) -> MetaQuery {
        MetaQuery {
            patch: patch.to_owned(),
            champion_id: 103,
            champion_key: String::from("Ahri"),
            role,
            elo: EloBracket::EmeraldPlus,
            opponent_id: None,
        }
    }

    #[test]
    fn builds_urls_from_patch_and_queue() -> Result<(), CoreError> {
        assert_eq!(
            UggProvider::build_url(&query(LaneRole::Mid, "16.23.1"))?,
            "https://stats2.u.gg/lol/1.5/overview/16_23/ranked_solo_5x5/103/1.5.0.json"
        );
        assert!(UggProvider::build_url(&query(LaneRole::Aram, "16.23.1"))?.contains("normal_aram"));
        assert!(UggProvider::build_url(&query(LaneRole::Mid, "latest")).is_err());
        Ok(())
    }

    #[test]
    fn parses_rift_entry() -> Result<(), CoreError> {
        let data = UggProvider::parse_response(SAMPLE, &query(LaneRole::Mid, "16.23.1"))?;
        assert_eq!(data.source, MetaSource::Ugg);
        assert_eq!(data.core_items, vec![3118, 3100, 3157]);
        assert_eq!(data.slot_priors[&ItemSlot::Boots][0].item_id, 3158);
        assert_eq!(data.slot_priors[&ItemSlot::Slot3][0].item_id, 3157);
        assert_eq!(data.slot_priors[&ItemSlot::Slot4][0].item_id, 3089);
        assert!(!data.slot_priors.contains_key(&ItemSlot::Slot5));
        assert_eq!(data.summoner_spells, Some([4, 14]));
        assert_eq!(data.starter_items, vec![1056, 2003]);
        assert_eq!(data.rune_pages.len(), 1);
        assert_eq!(data.rune_pages[0].stat_shard_ids, vec![5005, 5008, 5001]);
        assert_eq!(data.skill_order.len(), 6);
        assert_eq!(data.build_variants[0].boots_items, vec![3158]);
        Ok(())
    }

    #[test]
    fn rejects_missing_entry_and_garbage() {
        assert!(UggProvider::parse_response(SAMPLE, &query(LaneRole::Top, "16.23.1")).is_err());
        assert!(UggProvider::parse_response("{}", &query(LaneRole::Mid, "16.23.1")).is_err());
        assert!(UggProvider::parse_response("<html>", &query(LaneRole::Mid, "16.23.1")).is_err());
    }
}
