use serde::Serialize;

use crate::config::FlashKey;
use crate::data::types::{AramBalanceModifiers, GameMap, PatchDatabase};
use crate::engine::build_pages::{BuildPage, build_pages};
use crate::engine::champ_select::ResolvedCounter;
use crate::engine::draft::DraftThreats;
use crate::engine::rune_adapt::{AdaptedRunePage, adapt_rune_page};
use crate::lcu::spells::arrange_spells;
use crate::meta::types::{
    AugmentSynergy, ChampionMatchups, CounterMatchup, MetaBuildData, MetaSource, SkillKey,
};
use crate::state::ChampSelectState;

const MIN_MATCHUP_GAMES: u32 = 40;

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
                && !matches!(
                    meta.source,
                    MetaSource::LocalPreset | MetaSource::LcuFallback
                )
                && build_pages(meta, input.db, input.map)
                    .first()
                    .is_some_and(|page| page.games >= MIN_MATCHUP_GAMES)
        })
}

fn resolve_matchups(input: &ExploreInputs<'_>) -> Vec<ResolvedCounter> {
    let source: &[CounterMatchup] = input.matchups.map_or(&input.base.counters, |m| &m.matchups);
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
            in_pool: false,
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
        win_rate: input.base.baseline_win_rate,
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
    use super::{ExploreInputs, build_explore_sheet};
    use crate::config::FlashKey;
    use crate::data::builtin::builtin_fallback_db;
    use crate::data::types::GameMap;
    use crate::meta::fallback::{NoopLcuRuneProvider, build_fallback_meta};
    use crate::meta::types::LaneRole;
    use crate::meta::types::{ChampionMatchups, CounterMatchup, MetaQuery};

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
            elo: crate::config::EloBracket::EmeraldPlus,
            opponent_id: None,
        };
        let mut base = build_fallback_meta(&query, Some(&db), &NoopLcuRuneProvider);
        base.counters = vec![counter(1, 0.40)];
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
            elo: crate::config::EloBracket::EmeraldPlus,
            opponent_id: Some(7),
        };
        let meta = build_fallback_meta(&query, Some(&db), &NoopLcuRuneProvider);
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
