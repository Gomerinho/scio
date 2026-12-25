use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;

use crate::config::ChampionPoolConfig;
use crate::data::types::{
    AramBalanceModifiers, ChampionArchetype, ChampionProfile, PatchDatabase, normalize_lookup,
};
use crate::engine::champ_select::{resolve_effective_opponent, resolve_lane_role};
pub use crate::engine::draft_kits::DraftNeed;
use crate::engine::draft_kits::{DraftKit, kit_fills, kit_for, missing_needs};
use crate::lcu::records::PersonalRecord;
use crate::meta::types::{
    ChampionMatchups, LaneRole, WinRateStat, bayesian_smooth_win_rate, ratio_from_counts,
};
use crate::state::{ChampSelectState, GameMode};

const NEED_BONUS: f32 = 0.015;
const FIT_BONUS: f32 = 0.02;
const PERSONAL_WEIGHT: f32 = 0.5;
const PERSONAL_PRIOR_GAMES: f32 = 20.0;
const STRONG: f32 = 0.55;
const MIN_BAN_GAMES: u32 = 100;
const BAN_THREAT_WIN_RATE: f32 = 0.49;
const MAX_BANS: usize = 3;
const ARAM_DAMAGE_WEIGHT: f32 = 0.3;

#[derive(Debug, Clone, Default)]
pub struct DraftStats {
    pub aram_win_rates: BTreeMap<u32, WinRateStat>,
    pub pool_matchups: BTreeMap<u32, ChampionMatchups>,
    pub personal: BTreeMap<u32, PersonalRecord>,
}

#[derive(Debug, Clone, Copy)]
pub struct DraftInputs<'a> {
    pub db: &'a PatchDatabase,
    pub pool: &'a ChampionPoolConfig,
    pub stats: &'a DraftStats,
    pub opponent_override: Option<&'a str>,
    pub role_override: Option<LaneRole>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct DraftThreats {
    pub known: usize,
    pub tanks: usize,
    pub assassins: usize,
    pub pokers: usize,
    pub hard_cc: usize,
    pub frontline: f32,
    pub opponent_poke: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BenchPick {
    pub champion_id: u32,
    pub champion_name: String,
    pub win_rate: Option<f32>,
    pub games: u32,
    pub modifiers: AramBalanceModifiers,
    pub score: f32,
    pub reasons: Vec<String>,
    pub is_current: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PoolPick {
    pub champion_id: u32,
    pub champion_name: String,
    pub score: f32,
    pub baseline_win_rate: Option<f32>,
    pub matchup_win_rate: Option<f32>,
    pub reasons: Vec<String>,
    pub is_current: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BanSuggestion {
    pub champion_id: u32,
    pub champion_name: String,
    pub score: f32,
    pub worst_win_rate: f32,
    pub threatened: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DraftCoach {
    pub bench: Vec<BenchPick>,
    pub pool: Vec<PoolPick>,
    pub bans: Vec<BanSuggestion>,
    pub missing: Vec<String>,
}

impl DraftThreats {
    #[must_use]
    pub fn from_draft(cs: &ChampSelectState, db: &PatchDatabase, opponent_id: Option<u32>) -> Self {
        let mut seen = BTreeSet::new();
        let kits: Vec<(u32, DraftKit)> = cs
            .enemies
            .iter()
            .filter_map(|pick| db.champion_by_name(&pick.champion))
            .chain(opponent_id.and_then(|id| db.champion_by_id(id)))
            .filter(|profile| seen.insert(profile.id))
            .map(|profile| (profile.id, kit_for(profile)))
            .collect();
        let count =
            |matches: fn(&DraftKit) -> bool| kits.iter().filter(|(_, kit)| matches(kit)).count();
        Self {
            known: kits.len(),
            tanks: count(|kit| kit.is(ChampionArchetype::Tank)),
            assassins: count(|kit| kit.is(ChampionArchetype::Assassin)),
            pokers: count(|kit| kit.poke >= STRONG),
            hard_cc: count(|kit| kit.hard_cc >= STRONG),
            frontline: kits.iter().map(|(_, kit)| kit.frontline).sum(),
            opponent_poke: kits
                .iter()
                .any(|(id, kit)| opponent_id == Some(*id) && kit.poke >= STRONG),
        }
    }

    #[must_use]
    pub fn for_draft(
        cs: &ChampSelectState,
        db: &PatchDatabase,
        opponent_override: Option<&str>,
    ) -> Self {
        let (opponent_id, _, _) = resolve_effective_opponent(cs, db, opponent_override);
        Self::from_draft(cs, db, opponent_id)
    }

    fn fit_reasons(&self, kit: &DraftKit) -> Vec<String> {
        let mut reasons = Vec::new();
        if self.tanks >= 2 && kit.is(ChampionArchetype::Marksman) {
            reasons.push(format!("DPS contre {} tanks", self.tanks));
        }
        if self.assassins >= 2 && kit.is(ChampionArchetype::Tank) {
            reasons.push(format!("Encaisse {} assassins", self.assassins));
        }
        if self.pokers >= 2 && kit.engage {
            reasons.push(String::from("Engage contre le poke"));
        }
        if self.known >= 3 && self.frontline <= 0.0 && kit.is(ChampionArchetype::Assassin) {
            reasons.push(String::from("Aucune frontline adverse"));
        }
        reasons
    }
}

fn ally_kits(cs: &ChampSelectState, db: &PatchDatabase) -> Vec<DraftKit> {
    cs.allies
        .iter()
        .filter(|ally| !ally.is_local_player)
        .filter_map(|ally| db.champion_by_name(&ally.champion))
        .map(kit_for)
        .collect()
}

fn filled_needs(kit: &DraftKit, needs: &[DraftNeed]) -> Vec<&'static str> {
    needs
        .iter()
        .filter(|&&need| kit_fills(kit, need))
        .map(|need| need.label())
        .collect()
}

fn brings(filled: &[&str]) -> Option<String> {
    (!filled.is_empty()).then(|| format!("Apporte : {}", filled.join(", ")))
}

pub(crate) fn rift_needs(cs: &ChampSelectState, db: &PatchDatabase) -> Vec<DraftNeed> {
    missing_needs(&ally_kits(cs, db), true)
}

pub(crate) fn pick_reasons(
    profile: &ChampionProfile,
    needs: &[DraftNeed],
    threats: &DraftThreats,
) -> Vec<String> {
    let kit = kit_for(profile);
    brings(&filled_needs(&kit, needs))
        .into_iter()
        .chain(threats.fit_reasons(&kit))
        .collect()
}

pub(crate) fn unavailable_champions(cs: &ChampSelectState) -> BTreeSet<String> {
    cs.bans
        .iter()
        .map(String::as_str)
        .chain(
            cs.allies
                .iter()
                .filter(|ally| !ally.is_local_player)
                .map(|ally| ally.champion.as_str()),
        )
        .chain(cs.enemies.iter().map(|enemy| enemy.champion.as_str()))
        .map(normalize_lookup)
        .collect()
}

fn count_f32(count: usize) -> f32 {
    f32::from(u16::try_from(count).unwrap_or(u16::MAX))
}

#[must_use]
pub fn build_draft_coach(
    cs: &ChampSelectState,
    mode: GameMode,
    inputs: DraftInputs<'_>,
) -> DraftCoach {
    let aram_like = matches!(mode, GameMode::Aram | GameMode::AramMayhem);
    let needs = missing_needs(&ally_kits(cs, inputs.db), !aram_like);
    let missing = needs.iter().map(|need| need.label().to_owned()).collect();
    if aram_like {
        return DraftCoach {
            bench: rank_bench(cs, inputs, &needs),
            missing,
            ..DraftCoach::default()
        };
    }
    let profile = inputs.db.champion_by_id(cs.local_champion_id);
    let (role, _) = resolve_lane_role(
        mode,
        &cs.assigned_role,
        inputs.role_override,
        (&cs.local_champion, profile, Some(inputs.pool)),
    );
    let (opponent_id, _, _) = resolve_effective_opponent(cs, inputs.db, inputs.opponent_override);
    let threats = DraftThreats::from_draft(cs, inputs.db, opponent_id);
    let table = PoolTable::new(cs, inputs, role);
    DraftCoach {
        pool: rank_pool(cs, &table, (&needs, &threats, opponent_id)),
        bans: suggest_bans(cs, &table),
        missing,
        ..DraftCoach::default()
    }
}

fn rank_bench(
    cs: &ChampSelectState,
    inputs: DraftInputs<'_>,
    needs: &[DraftNeed],
) -> Vec<BenchPick> {
    if cs.bench.is_empty() {
        return Vec::new();
    }
    let mut ids: Vec<u32> = cs.bench.clone();
    if cs.local_champion_id > 0 {
        ids.push(cs.local_champion_id);
    }
    let mut seen = BTreeSet::new();
    let mut picks: Vec<BenchPick> = ids
        .into_iter()
        .filter(|id| seen.insert(*id))
        .map(|id| bench_pick(id, cs, inputs, needs))
        .collect();
    picks.sort_by(|a, b| {
        b.win_rate
            .unwrap_or(0.0)
            .total_cmp(&a.win_rate.unwrap_or(0.0))
            .then_with(|| b.score.total_cmp(&a.score))
            .then_with(|| a.champion_id.cmp(&b.champion_id))
    });
    picks
}

fn bench_pick(
    id: u32,
    cs: &ChampSelectState,
    inputs: DraftInputs<'_>,
    needs: &[DraftNeed],
) -> BenchPick {
    let profile = inputs.db.champion_by_id(id);
    let modifiers = profile.map_or_else(AramBalanceModifiers::default, |p| p.aram_modifiers);
    let stat = inputs.stats.aram_win_rates.get(&id);
    let base = stat.map_or_else(
        || {
            ARAM_DAMAGE_WEIGHT.mul_add(
                -(modifiers.dmg_taken - 1.0),
                ARAM_DAMAGE_WEIGHT.mul_add(modifiers.dmg_dealt - 1.0, 0.5),
            )
        },
        |stat| stat.win_rate,
    );
    let filled = profile.map_or_else(Vec::new, |p| filled_needs(&kit_for(p), needs));
    BenchPick {
        champion_id: id,
        champion_name: profile.map_or_else(|| format!("Champion #{id}"), |p| p.name.clone()),
        win_rate: stat.map(|stat| stat.win_rate),
        games: stat.map_or(0, |stat| stat.games),
        modifiers,
        score: NEED_BONUS.mul_add(count_f32(filled.len()), base),
        reasons: brings(&filled).into_iter().collect(),
        is_current: id == cs.local_champion_id,
    }
}

#[must_use]
pub fn pool_champions<'a>(
    db: &'a PatchDatabase,
    pool: &ChampionPoolConfig,
    role: LaneRole,
) -> Vec<&'a ChampionProfile> {
    let mut seen = BTreeSet::new();
    pool.for_role(role.pool_key())
        .iter()
        .filter_map(|name| db.champion_by_name(name))
        .filter(|profile| seen.insert(profile.id))
        .collect()
}

struct PoolTable<'a> {
    inputs: DraftInputs<'a>,
    role: LaneRole,
    unavailable: BTreeSet<String>,
}

impl<'a> PoolTable<'a> {
    fn new(cs: &ChampSelectState, inputs: DraftInputs<'a>, role: LaneRole) -> Self {
        Self {
            inputs,
            role,
            unavailable: unavailable_champions(cs),
        }
    }

    fn pool_profiles(&self) -> Vec<&'a ChampionProfile> {
        pool_champions(self.inputs.db, self.inputs.pool, self.role)
    }

    fn is_available(&self, profile: &ChampionProfile) -> bool {
        !self.unavailable.contains(&normalize_lookup(&profile.name))
    }
}

fn rank_pool(
    cs: &ChampSelectState,
    table: &PoolTable<'_>,
    context: (&[DraftNeed], &DraftThreats, Option<u32>),
) -> Vec<PoolPick> {
    let mut picks: Vec<PoolPick> = table
        .pool_profiles()
        .into_iter()
        .filter(|profile| profile.id == cs.local_champion_id || table.is_available(profile))
        .map(|profile| pool_pick(profile, cs, table, context))
        .collect();
    picks.sort_by(|a, b| {
        b.score
            .total_cmp(&a.score)
            .then_with(|| a.champion_id.cmp(&b.champion_id))
    });
    picks
}

fn pool_pick(
    profile: &ChampionProfile,
    cs: &ChampSelectState,
    table: &PoolTable<'_>,
    context: (&[DraftNeed], &DraftThreats, Option<u32>),
) -> PoolPick {
    let (needs, threats, opponent_id) = context;
    let stats = &table.inputs.stats;
    let data = stats.pool_matchups.get(&profile.id);
    let matchup = opponent_id.and_then(|opp| {
        data.and_then(|d| d.matchups.iter().find(|entry| entry.champion_id == opp))
    });
    let baseline = data.map(|d| d.win_rate);
    let personal = stats.personal.get(&profile.id).copied();
    let kit = kit_for(profile);
    let mut reasons = Vec::new();
    if let Some(entry) = matchup {
        reasons.push(format!("Contre lui, sur {} parties", entry.games));
    }
    let filled = filled_needs(&kit, needs);
    let fit_lines = threats.fit_reasons(&kit);
    let mut score = matchup
        .map(|entry| entry.win_rate)
        .or(baseline)
        .unwrap_or(0.5);
    score = NEED_BONUS.mul_add(count_f32(filled.len()), score);
    score = FIT_BONUS.mul_add(count_f32(fit_lines.len()), score);
    reasons.extend(brings(&filled));
    reasons.extend(fit_lines);
    if let Some(record) = personal.filter(|record| record.games > 0) {
        let smoothed = bayesian_smooth_win_rate(
            ratio_from_counts(record.wins, record.games),
            record.games,
            0.5,
            PERSONAL_PRIOR_GAMES,
        );
        score = PERSONAL_WEIGHT.mul_add(smoothed - 0.5, score);
        reasons.push(format!(
            "Tes parties récentes : {}/{} victoires",
            record.wins, record.games
        ));
    }
    PoolPick {
        champion_id: profile.id,
        champion_name: profile.name.clone(),
        score,
        baseline_win_rate: baseline,
        matchup_win_rate: matchup.map(|entry| entry.win_rate),
        reasons,
        is_current: profile.id == cs.local_champion_id,
    }
}

fn suggest_bans(cs: &ChampSelectState, table: &PoolTable<'_>) -> Vec<BanSuggestion> {
    if !cs.enemies.is_empty() {
        return Vec::new();
    }
    let profiles = table.pool_profiles();
    let pool_ids: BTreeSet<u32> = profiles.iter().map(|profile| profile.id).collect();
    let with_data: Vec<(&ChampionProfile, &ChampionMatchups)> = profiles
        .iter()
        .filter_map(|&profile| {
            table
                .inputs
                .stats
                .pool_matchups
                .get(&profile.id)
                .map(|data| (profile, data))
        })
        .collect();
    if with_data.is_empty() {
        return Vec::new();
    }
    let candidates: BTreeSet<u32> = with_data
        .iter()
        .flat_map(|(_, data)| data.matchups.iter())
        .filter(|entry| entry.games >= MIN_BAN_GAMES && !pool_ids.contains(&entry.champion_id))
        .map(|entry| entry.champion_id)
        .collect();
    let mut bans: Vec<BanSuggestion> = candidates
        .into_iter()
        .filter_map(|id| table.inputs.db.champion_by_id(id))
        .filter(|profile| table.is_available(profile))
        .filter_map(|profile| ban_score(profile, &with_data))
        .filter(|ban| ban.score > 0.0)
        .collect();
    bans.sort_by(|a, b| {
        b.score
            .total_cmp(&a.score)
            .then_with(|| a.champion_id.cmp(&b.champion_id))
    });
    bans.truncate(MAX_BANS);
    bans
}

fn ban_score(
    target: &ChampionProfile,
    with_data: &[(&ChampionProfile, &ChampionMatchups)],
) -> Option<BanSuggestion> {
    let mut total = 0.0_f32;
    let mut worst = 1.0_f32;
    let mut threatened = Vec::new();
    for (profile, data) in with_data {
        let Some(entry) = data
            .matchups
            .iter()
            .find(|entry| entry.champion_id == target.id && entry.games >= MIN_BAN_GAMES)
        else {
            continue;
        };
        total = (0.5 - entry.win_rate)
            .max(0.0)
            .mul_add(entry.pick_rate, total);
        worst = worst.min(entry.win_rate);
        if entry.win_rate < BAN_THREAT_WIN_RATE {
            threatened.push(profile.name.clone());
        }
    }
    (worst < 1.0).then(|| BanSuggestion {
        champion_id: target.id,
        champion_name: target.name.clone(),
        score: total / count_f32(with_data.len()),
        worst_win_rate: worst,
        threatened,
    })
}

#[cfg(test)]
mod tests {
    use super::{DraftCoach, DraftInputs, DraftStats, DraftThreats, build_draft_coach};
    use crate::config::ChampionPoolConfig;
    use crate::data::builtin::builtin_fallback_db;
    use crate::data::types::PatchDatabase;
    use crate::engine::draft_kits::kit_for;
    use crate::lcu::records::PersonalRecord;
    use crate::meta::types::{ChampionMatchups, CounterMatchup, WinRateStat};
    use crate::state::{ChampSelectState, DraftPick, GameMode};

    fn pick(champion: &str, is_local_player: bool) -> DraftPick {
        DraftPick {
            role: String::from("MID"),
            champion: String::from(champion),
            is_local_player,
        }
    }

    fn mu(champion_id: u32, win_rate: f32, games: u32, pick_rate: f32) -> CounterMatchup {
        CounterMatchup {
            champion_id,
            win_rate,
            pick_rate,
            games,
            score: 0.0,
        }
    }

    fn mus(id: u32, wr: f32, entries: Vec<CounterMatchup>) -> (u32, ChampionMatchups) {
        (
            id,
            ChampionMatchups {
                champion_id: id,
                win_rate: wr,
                games: 10_000,
                matchups: entries,
            },
        )
    }

    fn coach(
        db: &PatchDatabase,
        cs: &ChampSelectState,
        mode: GameMode,
        pool: &ChampionPoolConfig,
        stats: &DraftStats,
    ) -> DraftCoach {
        build_draft_coach(
            cs,
            mode,
            DraftInputs {
                db,
                pool,
                stats,
                opponent_override: None,
                role_override: None,
            },
        )
    }

    fn rift_draft(enemies: &[&str], bans: &[&str]) -> ChampSelectState {
        ChampSelectState {
            assigned_role: String::from("MID"),
            detected_opponent: String::from("Zed"),
            detected_opponent_id: Some(238),
            allies: vec![
                pick("Renekton", false),
                pick("Viego", false),
                pick("Orianna", false),
                pick("Thresh", false),
                pick("En attente", true),
            ],
            enemies: enemies.iter().map(|n| pick(n, false)).collect(),
            bans: bans.iter().map(|n| String::from(*n)).collect(),
            ..ChampSelectState::default()
        }
    }

    #[test]
    fn bench_ranks_by_needs_and_win_rate_and_tracks_threats() {
        let db = builtin_fallback_db();
        let cs = ChampSelectState {
            local_champion_id: 516,
            local_champion: String::from("Ornn"),
            allies: vec![pick("Yasuo", false), pick("Zed", false), pick("Ornn", true)],
            bench: vec![516, 222, 99],
            ..ChampSelectState::default()
        };
        let pool = ChampionPoolConfig::default();
        let plain = coach(&db, &cs, GameMode::Aram, &pool, &DraftStats::default());
        assert_eq!(
            plain
                .bench
                .iter()
                .map(|b| b.champion_id)
                .collect::<Vec<_>>(),
            [516, 99, 222]
        );
        assert!(
            plain.bench[0].is_current
                && plain.bench[0]
                    .reasons
                    .contains(&String::from("Apporte : Frontline, CC durs, Engage"))
        );
        assert_eq!(
            plain.missing,
            ["Frontline", "Dégâts AP", "CC durs", "Engage"]
        );

        let mut stats = DraftStats::default();
        let _ = stats.aram_win_rates.insert(
            222,
            WinRateStat {
                win_rate: 0.7,
                games: 5000,
            },
        );
        let meas = coach(&db, &cs, GameMode::Aram, &pool, &stats);
        assert_eq!(
            (meas.bench[0].champion_id, meas.bench[0].win_rate),
            (222, Some(0.7))
        );
        let lonely = ChampSelectState {
            allies: vec![pick("Yasuo", false), pick("Ornn", true)],
            ..cs
        };
        assert_eq!(
            coach(&db, &lonely, GameMode::Aram, &pool, &stats)
                .missing
                .len(),
            0
        );

        let threats = DraftThreats::for_draft(&rift_draft(&["Ornn", "Nautilus"], &[]), &db, None);
        assert_eq!(
            (
                threats.tanks,
                db.champion_by_id(222)
                    .map(|c| threats.fit_reasons(&kit_for(c)))
            ),
            (2, Some(vec![String::from("DPS contre 2 tanks")]))
        );
    }

    #[test]
    fn pool_and_bans_score_matchups_personal_records_and_availability() {
        let db = builtin_fallback_db();
        let pool = ChampionPoolConfig {
            mid: ["Ahri", "Syndra", "Lux", "Orianna", "Viktor", "Fizz"]
                .into_iter()
                .map(String::from)
                .collect(),
            ..ChampionPoolConfig::default()
        };
        let mut st = DraftStats::default();
        st.pool_matchups.extend([
            mus(103, 0.5, vec![mu(238, 0.46, 300, 0.1)]),
            mus(112, 0.52, Vec::new()),
            mus(105, 0.5, vec![mu(238, 0.55, 300, 0.1)]),
        ]);
        let _ = st.personal.insert(
            112,
            PersonalRecord {
                games: 20,
                wins: 18,
            },
        );
        let picks = coach(
            &db,
            &rift_draft(&["Syndra"], &["Lux"]),
            GameMode::RankedSolo,
            &pool,
            &st,
        )
        .pool;
        assert_eq!(
            picks
                .iter()
                .map(|p| p.champion_name.as_str())
                .collect::<Vec<_>>(),
            ["Viktor", "Fizz", "Ahri"]
        );
        assert_eq!(
            (
                picks[0].matchup_win_rate,
                picks[0].baseline_win_rate,
                picks[1].matchup_win_rate
            ),
            (None, Some(0.52), Some(0.55))
        );
        assert!(
            picks[0]
                .reasons
                .iter()
                .any(|r| r.starts_with("Tes parties récentes"))
        );
    }

    #[test]
    fn bans_target_lane_opponents_and_stop_once_enemy_known() {
        let db = builtin_fallback_db();
        let ban_pool = ChampionPoolConfig {
            mid: vec![String::from("Ahri"), String::from("Viktor")],
            ..ChampionPoolConfig::default()
        };
        let mut bst = DraftStats::default();
        bst.pool_matchups.extend([
            mus(
                103,
                0.5,
                vec![
                    mu(238, 0.42, 500, 0.10),
                    mu(157, 0.48, 400, 0.20),
                    mu(105, 0.40, 50, 0.30),
                ],
            ),
            mus(112, 0.5, vec![mu(238, 0.46, 300, 0.10)]),
        ]);
        let bans = coach(
            &db,
            &rift_draft(&[], &[]),
            GameMode::RankedSolo,
            &ban_pool,
            &bst,
        )
        .bans;
        assert_eq!(
            bans.iter().map(|b| b.champion_id).collect::<Vec<_>>(),
            [238, 157]
        );
        assert_eq!(
            (&bans[0].threatened, bans[0].worst_win_rate),
            (&vec![String::from("Ahri"), String::from("Viktor")], 0.42)
        );
        assert_eq!(
            coach(
                &db,
                &rift_draft(&[], &["Zed"]),
                GameMode::RankedSolo,
                &ban_pool,
                &bst
            )
            .bans
            .len(),
            1
        );
        assert_eq!(
            coach(
                &db,
                &rift_draft(&["Syndra"], &[]),
                GameMode::RankedSolo,
                &ban_pool,
                &bst
            )
            .bans
            .len(),
            0
        );
    }
}
