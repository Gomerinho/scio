use std::cmp::Reverse;

use serde::Serialize;

use crate::config::{EloBracket, FlashKey};
use crate::data::types::{AramBalanceModifiers, GameMap, PatchDatabase};
use crate::engine::build_pages::{BuildPage, build_pages};
use crate::engine::champ_select::{ResolvedCounter, infer_primary_role};
use crate::engine::draft::DraftThreats;
use crate::engine::rune_adapt::{AdaptedRunePage, adapt_rune_page};
use crate::lcu::spells::arrange_spells;
use crate::meta::snapshot::{MetaSnapshot, snapshot_key};
use crate::meta::types::{
    AugmentSynergy, ChampionMatchups, CounterMatchup, LaneRole, MetaBuildData, MetaSource, SkillKey,
};
use crate::state::ChampSelectState;

const MIN_MATCHUP_GAMES: u32 = 40;
const INDEXED_ROLES: [LaneRole; 6] = [
    LaneRole::Top,
    LaneRole::Jungle,
    LaneRole::Mid,
    LaneRole::Bottom,
    LaneRole::Support,
    LaneRole::Aram,
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RoleStanding {
    pub role: LaneRole,
    pub tier: Option<char>,
    pub rank: Option<u16>,
    pub games: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IndexedChampion {
    pub name: String,
    pub standings: Vec<RoleStanding>,
}

#[must_use]
pub fn champion_index(
    db: &PatchDatabase,
    snapshot: Option<&MetaSnapshot>,
    elo: EloBracket,
) -> Vec<IndexedChampion> {
    let standing = |champion_id: u32, role: LaneRole| {
        let key = snapshot_key(champion_id, role, elo);
        let ranking = snapshot?.entries.get(&key)?.ranking?;
        Some(RoleStanding {
            role,
            tier: tier_letter(ranking.tier),
            rank: Some(ranking.rank),
            games: ranking.games,
        })
    };
    let mut out: Vec<IndexedChampion> = db
        .champions
        .values()
        .map(|champ| {
            let mut standings: Vec<RoleStanding> = INDEXED_ROLES
                .into_iter()
                .filter_map(|role| standing(champ.id, role))
                .collect();
            if standings.iter().all(|entry| entry.role.is_aram_like()) {
                standings.push(RoleStanding {
                    role: infer_primary_role(&champ.name, Some(champ), None),
                    tier: None,
                    rank: None,
                    games: 0,
                });
            }
            standings.sort_by_key(|entry| (entry.role.is_aram_like(), Reverse(entry.games)));
            IndexedChampion {
                name: champ.name.clone(),
                standings,
            }
        })
        .collect();
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

#[must_use]
pub const fn tier_letter(op_gg_tier: u8) -> Option<char> {
    match op_gg_tier {
        0 | 1 => Some('S'),
        2 => Some('A'),
        3 => Some('B'),
        4 => Some('C'),
        5 => Some('D'),
        _ => None,
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ExploreInputs<'a> {
    pub db: &'a PatchDatabase,
    pub map: GameMap,
    pub base: &'a MetaBuildData,
    pub matchup_meta: Option<&'a MetaBuildData>,
    pub opponent_id: Option<u32>,
    pub matchups: Option<&'a ChampionMatchups>,
    pub aram_modifiers: Option<AramBalanceModifiers>,
    pub flash_key: FlashKey,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExploreSheet {
    pub measured: bool,
    pub win_rate: f32,
    pub games: u32,
    pub tier: Option<char>,
    pub tier_rank: Option<u16>,
    pub matchup_build: bool,
    pub build_pages: Vec<BuildPage>,
    pub base_spells: Option<[u32; 2]>,
    pub rune_pages: Vec<AdaptedRunePage>,
    pub skill_priority: Vec<SkillKey>,
    pub skill_order: Vec<SkillKey>,
    pub matchups: Vec<ResolvedCounter>,
    pub augments: Vec<AugmentSynergy>,
    pub aram_modifiers: Option<AramBalanceModifiers>,
}

fn is_matchup_build(input: &ExploreInputs<'_>) -> bool {
    input.opponent_id.is_some()
        && input.matchup_meta.is_some_and(|meta| {
            meta.opponent_id == input.opponent_id
                && meta.source != MetaSource::LocalPreset
                && build_pages(meta, input.db, input.map)
                    .first()
                    .is_some_and(|page| page.games >= MIN_MATCHUP_GAMES)
        })
}

fn resolve_matchups(input: &ExploreInputs<'_>) -> Vec<ResolvedCounter> {
    let source: &[CounterMatchup] = match input.matchups {
        Some(full) => &full.matchups,
        None if input.base.source == MetaSource::LocalPreset => &[],
        None => &input.base.counters,
    };
    let mut out: Vec<ResolvedCounter> = source
        .iter()
        .map(|entry| ResolvedCounter {
            champion_id: entry.champion_id,
            champion_name: input.db.champion_by_id(entry.champion_id).map_or_else(
                || format!("Champion #{}", entry.champion_id),
                |c| c.name.clone(),
            ),
            win_rate: entry.win_rate,
            pick_rate: entry.pick_rate,
            games: entry.games,
            score: entry.score,
            reasons: Vec::new(),
        })
        .collect();
    out.sort_by(|a, b| a.win_rate.total_cmp(&b.win_rate));
    out
}

#[must_use]
pub fn build_explore_sheet(input: &ExploreInputs<'_>) -> ExploreSheet {
    let matchup_build = is_matchup_build(input);
    let source = match input.matchup_meta {
        Some(meta) if matchup_build => meta,
        _ => input.base,
    };
    let mut pages = build_pages(source, input.db, input.map);
    for page in &mut pages {
        page.summoner_spells = page
            .summoner_spells
            .map(|spells| arrange_spells(spells, input.flash_key));
    }
    let threats =
        DraftThreats::from_draft(&ChampSelectState::default(), input.db, input.opponent_id);
    let rune_source = if source.rune_pages.is_empty() {
        source.rune_page.as_slice()
    } else {
        source.rune_pages.as_slice()
    };
    let ranking = input.base.ranking;
    ExploreSheet {
        measured: input.base.source != MetaSource::LocalPreset,
        win_rate: ranking
            .and_then(|r| r.win_rate)
            .unwrap_or(input.base.baseline_win_rate),
        games: ranking
            .map(|r| r.games)
            .or_else(|| input.matchups.map(|m| m.games))
            .unwrap_or(0),
        tier: ranking.and_then(|r| tier_letter(r.tier)),
        tier_rank: ranking.map(|r| r.rank),
        matchup_build,
        build_pages: pages,
        base_spells: input
            .base
            .summoner_spells
            .map(|spells| arrange_spells(spells, input.flash_key)),
        rune_pages: rune_source
            .iter()
            .map(|page| adapt_rune_page(page, &threats))
            .collect(),
        skill_priority: source.skill_priority.clone(),
        skill_order: source.skill_order.clone(),
        matchups: resolve_matchups(input),
        augments: input.base.augment_synergies.clone(),
        aram_modifiers: input.aram_modifiers,
    }
}

#[cfg(test)]
mod tests {
    use super::{ExploreInputs, build_explore_sheet, champion_index};
    use crate::config::{EloBracket, FlashKey};
    use crate::data::builtin::builtin_fallback_db;
    use crate::data::types::GameMap;
    use crate::meta::fallback::build_fallback_meta;
    use crate::meta::snapshot::{MetaSnapshot, SNAPSHOT_SCHEMA_VERSION, snapshot_key};
    use crate::meta::types::{
        ChampionMatchups, ChampionRanking, CounterMatchup, LaneRole, MetaBuildData, MetaQuery,
        MetaSource,
    };

    fn counter(id: u32, win_rate: f32) -> CounterMatchup {
        CounterMatchup {
            champion_id: id,
            win_rate,
            pick_rate: 0.0,
            games: 100,
            score: 0.0,
        }
    }

    #[test]
    fn matchups_prefer_full_list_and_sort_worst_first() {
        let db = builtin_fallback_db();
        let champ = db.champions.values().next().map_or(1, |c| c.id);
        let query = MetaQuery {
            patch: String::from("16.23.1"),
            champion_id: champ,
            champion_key: String::new(),
            role: LaneRole::Mid,
            elo: EloBracket::EmeraldPlus,
            opponent_id: None,
        };
        let mut base = build_fallback_meta(&query, Some(&db));
        base.counters = vec![counter(1, 0.40)];
        base.source = MetaSource::OpGg;
        let full = ChampionMatchups {
            champion_id: champ,
            win_rate: 0.5,
            games: 900,
            matchups: vec![counter(2, 0.55), counter(3, 0.45)],
        };
        let mut input = ExploreInputs {
            db: &db,
            map: GameMap::SummonersRift,
            base: &base,
            matchup_meta: None,
            opponent_id: None,
            matchups: Some(&full),
            aram_modifiers: None,
            flash_key: FlashKey::D,
        };
        let sheet = build_explore_sheet(&input);
        let ids: Vec<u32> = sheet.matchups.iter().map(|m| m.champion_id).collect();
        assert_eq!(ids, [3, 2]);
        assert_eq!(sheet.games, 900);
        assert!(!sheet.matchup_build);
        input.matchups = None;
        let fallback = build_explore_sheet(&input);
        assert_eq!(fallback.matchups.len(), 1);
        assert_eq!(fallback.matchups[0].champion_id, 1);
        assert!(fallback.measured);
        let mut preset = base.clone();
        preset.source = MetaSource::LocalPreset;
        input.base = &preset;
        let guessed = build_explore_sheet(&input);
        assert!(!guessed.measured);
        assert_eq!(guessed.matchups.len(), 0);
    }

    #[test]
    fn champion_index_lists_every_ranked_role_and_guesses_one_without_snapshot() {
        let db = builtin_fallback_db();
        let elo = EloBracket::EmeraldPlus;
        let ranked = |role, rank, games| {
            let data = MetaBuildData {
                ranking: Some(ChampionRanking {
                    tier: 1,
                    rank,
                    games,
                    win_rate: None,
                }),
                ..MetaBuildData::default()
            };
            (snapshot_key(103, role, elo), data)
        };
        let snapshot = MetaSnapshot {
            schema_version: SNAPSHOT_SCHEMA_VERSION,
            patch: String::new(),
            generated_at: 0,
            entries: [
                ranked(LaneRole::Top, 90, 10),
                ranked(LaneRole::Mid, 4, 500),
                ranked(LaneRole::Aram, 2, 9_000),
            ]
            .into(),
            matchups: [].into(),
            aram_win_rates: [].into(),
        };
        let roles = |source| -> Vec<(LaneRole, Option<char>)> {
            champion_index(&db, source, elo)
                .into_iter()
                .filter(|entry| entry.name == "Ahri")
                .flat_map(|entry| entry.standings)
                .map(|entry| (entry.role, entry.tier))
                .collect()
        };
        assert_eq!(
            roles(Some(&snapshot)),
            [
                (LaneRole::Mid, Some('S')),
                (LaneRole::Top, Some('S')),
                (LaneRole::Aram, Some('S')),
            ]
        );
        assert_eq!(roles(None), [(LaneRole::Mid, None)]);
    }

    #[test]
    fn local_preset_matchup_meta_is_not_a_matchup_build() {
        let db = builtin_fallback_db();
        let champ = db.champions.values().next().map_or(1, |c| c.id);
        let query = MetaQuery {
            patch: String::from("16.23.1"),
            champion_id: champ,
            champion_key: String::new(),
            role: LaneRole::Mid,
            elo: EloBracket::EmeraldPlus,
            opponent_id: Some(7),
        };
        let meta = build_fallback_meta(&query, Some(&db));
        let input = ExploreInputs {
            db: &db,
            map: GameMap::SummonersRift,
            base: &meta,
            matchup_meta: Some(&meta),
            opponent_id: Some(7),
            matchups: None,
            aram_modifiers: None,
            flash_key: FlashKey::D,
        };
        assert!(!build_explore_sheet(&input).matchup_build);
    }
}
