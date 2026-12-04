use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::sync::Arc;

use serde::Deserialize;
use serde::de::DeserializeOwned;

use crate::config::EloBracket;
use crate::error::CoreError;
use crate::http::{BoxFuture, HttpClient};
use crate::meta::MetaProvider;
use crate::meta::types::{
    BuildVariant, ChampionMatchups, ChampionRanking, CorePath, CounterMatchup,
    DEFAULT_BAYESIAN_PRIOR_WEIGHT, ItemSlot, LaneRole, META_CACHE_SCHEMA_VERSION, MetaBuildData,
    MetaQuery, MetaSource, RunePageRecommendation, SkillKey, SlotItemStat, WinRateStat,
    bayesian_smooth_win_rate, dedup_ranked_rune_pages, elo_tier_slug, is_valid_rune_setup,
    pick_rate_from_fraction, ratio_from_counts, weighted_meta_score,
};

const MAX_VARIANTS: usize = 3;
const MAX_COUNTERS: usize = 12;
const ARAM_WIN_RATES_URL: &str =
    "https://lol-api-champion.op.gg/api/global/champions/aram?tier=all";
const NEXT_FLIGHT_PUSH: &str = "self.__next_f.push([1,";

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct OpGgAugment {
    pub id: u32,
    pub performance: f32,
    pub popular: f32,
}

#[derive(Debug, Deserialize)]
struct OpGgEnvelope {
    data: OpGgData,
}

#[derive(Debug, Default, Deserialize)]
struct OpGgData {
    #[serde(default)]
    summary: Option<OpGgSummary>,
    #[serde(default)]
    summoner_spells: Vec<OpGgItemCombo>,
    #[serde(default)]
    core_items: Vec<OpGgItemCombo>,
    #[serde(default)]
    boots: Vec<OpGgItemCombo>,
    #[serde(default)]
    starter_items: Vec<OpGgItemCombo>,
    #[serde(default)]
    last_items: Vec<OpGgItemCombo>,
    #[serde(default)]
    rune_pages: Vec<OpGgRunePage>,
    #[serde(default)]
    runes: Vec<OpGgRuneBuild>,
    #[serde(default)]
    skill_masteries: Vec<OpGgSkillMastery>,
    #[serde(default)]
    skills: Vec<OpGgSkillOrder>,
    #[serde(default)]
    counters: Vec<OpGgCounter>,
}

#[derive(Debug, Deserialize)]
struct OpGgSummary {
    average_stats: Option<OpGgAverageStats>,
    #[serde(default)]
    positions: Option<Vec<OpGgPosition>>,
}

#[derive(Debug, Deserialize)]
struct OpGgPosition {
    name: String,
}

#[derive(Debug, Deserialize)]
struct OpGgAverageStats {
    #[serde(default)]
    win_rate: Option<f32>,
    #[serde(default)]
    play: Option<u32>,
    #[serde(default)]
    tier: Option<u8>,
    #[serde(default)]
    rank: Option<u16>,
}

#[derive(Debug, Deserialize)]
struct OpGgAramEnvelope {
    data: Vec<OpGgAramChampion>,
}

#[derive(Debug, Deserialize)]
struct OpGgAramChampion {
    id: u32,
    #[serde(default)]
    average_stats: Option<OpGgAverageStats>,
}

#[derive(Debug, Deserialize)]
struct OpGgItemCombo {
    #[serde(default)]
    ids: Vec<u32>,
    #[serde(default)]
    play: u32,
    #[serde(default)]
    win: u32,
    #[serde(default)]
    pick_rate: f32,
}

#[derive(Debug, Deserialize)]
struct OpGgRunePage {
    #[serde(default)]
    builds: Vec<OpGgRuneBuild>,
}

#[derive(Debug, Deserialize)]
struct OpGgRuneBuild {
    primary_page_id: u32,
    secondary_page_id: u32,
    #[serde(default)]
    primary_rune_ids: Vec<u32>,
    #[serde(default)]
    secondary_rune_ids: Vec<u32>,
    #[serde(default)]
    stat_mod_ids: Vec<u32>,
    #[serde(default)]
    play: u32,
    #[serde(default)]
    win: u32,
    #[serde(default)]
    pick_rate: f32,
}

#[derive(Debug, Deserialize)]
struct OpGgSkillMastery {
    #[serde(default)]
    ids: Vec<String>,
    #[serde(default)]
    builds: Vec<OpGgSkillOrder>,
}

#[derive(Debug, Deserialize)]
struct OpGgSkillOrder {
    #[serde(default)]
    order: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct OpGgCounter {
    champion_id: u32,
    #[serde(default)]
    play: u32,
    #[serde(default)]
    win: u32,
}

struct RankedCombo<'a> {
    combo: &'a OpGgItemCombo,
    win_rate: f32,
    pick_rate: f32,
    score: f32,
}

#[derive(Debug, Clone)]
pub struct OpGgProvider {
    http: Arc<dyn HttpClient>,
}

impl OpGgProvider {
    #[must_use]
    pub const fn new(http: Arc<dyn HttpClient>) -> Self {
        Self { http }
    }

    #[must_use]
    pub fn build_url(query: &MetaQuery) -> String {
        if query.role.is_aram_like() {
            return format!(
                "https://lol-api-champion.op.gg/api/global/champions/aram/{}/none",
                query.champion_id
            );
        }
        let lane = query.role.opgg_segment();
        let tier = elo_tier_slug(query.elo);
        let mut url = format!(
            "https://lol-api-champion.op.gg/api/global/champions/ranked/{}/{lane}?tier={tier}",
            query.champion_id
        );
        if let Some(opponent) = query.opponent_id {
            let _ = write!(url, "&target_champion={opponent}");
        }
        url
    }

    #[must_use]
    pub fn mayhem_augments_url(champion_key: &str) -> String {
        format!(
            "https://op.gg/lol/modes/aram-mayhem/{}/augments",
            champion_key.to_lowercase()
        )
    }

    pub async fn fetch_meta_with_matchups(
        &self,
        query: &MetaQuery,
    ) -> Result<(MetaBuildData, Option<ChampionMatchups>), CoreError> {
        let url = Self::build_url(query);
        let raw = self.http.get_text(&url).await?;
        let meta = Self::parse_response(&raw, query)?;
        let matchups = (!query.role.is_aram_like())
            .then(|| Self::parse_matchups(&raw, query.champion_id).ok())
            .flatten()
            .filter(|found| !found.matchups.is_empty());
        Ok((meta, matchups))
    }

    pub async fn fetch_matchups(
        &self,
        champion_id: u32,
        role: LaneRole,
        elo: EloBracket,
    ) -> Result<ChampionMatchups, CoreError> {
        let query = MetaQuery {
            patch: String::new(),
            champion_id,
            champion_key: String::new(),
            role,
            elo,
            opponent_id: None,
        };
        let raw = self.http.get_text(&Self::build_url(&query)).await?;
        Self::parse_matchups(&raw, champion_id)
    }

    pub fn parse_matchups(raw: &str, champion_id: u32) -> Result<ChampionMatchups, CoreError> {
        let data = serde_json::from_str::<OpGgEnvelope>(raw)?.data;
        let average = data
            .summary
            .as_ref()
            .and_then(|summary| summary.average_stats.as_ref());
        let win_rate = average
            .and_then(|avg| avg.win_rate)
            .filter(|wr| *wr > 0.0 && *wr <= 1.0)
            .unwrap_or(0.5);
        Ok(ChampionMatchups {
            champion_id,
            win_rate,
            games: average.and_then(|avg| avg.play).unwrap_or(0),
            matchups: rank_counters(&data.counters, win_rate),
        })
    }

    pub async fn fetch_aram_win_rates(&self) -> Result<BTreeMap<u32, WinRateStat>, CoreError> {
        let raw = self.http.get_text(ARAM_WIN_RATES_URL).await?;
        Self::parse_aram_win_rates(&raw)
    }

    pub fn parse_aram_win_rates(raw: &str) -> Result<BTreeMap<u32, WinRateStat>, CoreError> {
        let envelope: OpGgAramEnvelope = serde_json::from_str(raw)?;
        Ok(envelope
            .data
            .into_iter()
            .filter_map(|champion| {
                let stats = champion.average_stats?;
                let win_rate = stats.win_rate.filter(|wr| *wr > 0.0 && *wr <= 1.0)?;
                Some((
                    champion.id,
                    WinRateStat {
                        win_rate,
                        games: stats.play.unwrap_or(0),
                    },
                ))
            })
            .collect())
    }

    pub async fn fetch_mayhem_augments(
        &self,
        champion_key: &str,
    ) -> Result<Vec<OpGgAugment>, CoreError> {
        let url = Self::mayhem_augments_url(champion_key);
        let raw = self.http.get_text(&url).await?;
        parse_mayhem_augments(&raw)
    }

    pub fn parse_response(raw: &str, query: &MetaQuery) -> Result<MetaBuildData, CoreError> {
        let envelope: OpGgEnvelope = serde_json::from_str(raw)?;
        let data = envelope.data;
        let baseline_wr = data
            .summary
            .as_ref()
            .and_then(|s| s.average_stats.as_ref())
            .and_then(|avg| avg.win_rate)
            .filter(|wr| *wr > 0.0 && *wr <= 1.0)
            .unwrap_or(0.5);

        let mut ranked_starters = rank_combos(&data.starter_items, baseline_wr);
        ranked_starters.sort_by_key(|entry| std::cmp::Reverse(entry.combo.play));
        let starter_options = unique_starter_combos(&ranked_starters);
        let ranked_summoners = rank_combos(&data.summoner_spells, baseline_wr);
        let build_variants =
            extract_build_variants(&data, &ranked_starters, &ranked_summoners, baseline_wr);
        let starter_items = build_variants.first().map_or_else(
            || {
                ranked_starters
                    .first()
                    .map_or_default(|entry| entry.combo.ids.clone())
            },
            |variant| variant.starter_items.clone(),
        );
        let core_items = build_variants
            .first()
            .map_or_default(|variant| variant.core_items.clone());
        let summoner_spells = build_variants
            .first()
            .and_then(|variant| variant.summoner_spells)
            .or_else(|| ranked_summoners.first().and_then(|s| spell_pair(s.combo)));
        let slot_priors =
            build_opgg_slot_priors(&data.boots, &data.core_items, &data.last_items, baseline_wr);
        let rune_pages = extract_rune_pages(&data.rune_pages, &data.runes, query, baseline_wr);
        let rune_page = rune_pages.first().cloned();
        let (skill_priority, skill_order) = extract_skills(&data.skill_masteries, &data.skills);
        let counters = extract_counters(&data.counters, baseline_wr);

        Ok(MetaBuildData {
            schema_version: META_CACHE_SCHEMA_VERSION,
            source: MetaSource::OpGg,
            patch: query.patch.clone(),
            champion_id: query.champion_id,
            role: query.role,
            elo: query.elo,
            opponent_id: query.opponent_id,
            baseline_win_rate: baseline_wr,
            starter_items,
            starter_options,
            core_items,
            slot_priors,
            rune_page,
            rune_pages,
            build_variants,
            core_paths: extract_core_paths(&data.core_items),
            skill_priority,
            skill_order,
            summoner_spells,
            counters,
            augment_synergies: Vec::new(),
            ranking: extract_ranking(data.summary.as_ref(), query),
        })
    }
}

impl MetaProvider for OpGgProvider {
    fn fetch_meta<'a>(
        &'a self,
        query: &'a MetaQuery,
    ) -> BoxFuture<'a, Result<MetaBuildData, CoreError>> {
        Box::pin(async move {
            let url = Self::build_url(query);
            let raw = self.http.get_text(&url).await?;
            Self::parse_response(&raw, query)
        })
    }
}

fn first_json<T: DeserializeOwned>(raw: &str) -> Option<T> {
    serde_json::Deserializer::from_str(raw)
        .into_iter()
        .next()?
        .ok()
}

fn parse_mayhem_augments(raw: &str) -> Result<Vec<OpGgAugment>, CoreError> {
    let flight: String = raw
        .split(NEXT_FLIGHT_PUSH)
        .skip(1)
        .filter_map(first_json::<String>)
        .collect();
    flight
        .split(r#""data":"#)
        .skip(1)
        .filter_map(first_json::<Vec<OpGgAugment>>)
        .find(|augments| !augments.is_empty())
        .ok_or_else(|| CoreError::InvalidPayload {
            source_name: "OP.GG",
            reason: String::from("statistiques d'augments Mayhem introuvables"),
        })
}

fn extract_core_paths(combos: &[OpGgItemCombo]) -> Vec<CorePath> {
    combos
        .iter()
        .filter(|combo| combo.play > 0)
        .map(|combo| CorePath {
            items: combo.ids.clone(),
            games: combo.play,
            wins: combo.win,
        })
        .collect()
}

fn rank_combos(combos: &[OpGgItemCombo], baseline_wr: f32) -> Vec<RankedCombo<'_>> {
    let total_play = combos
        .iter()
        .map(|entry| entry.play)
        .fold(0_u32, u32::saturating_add);
    let mut ranked: Vec<RankedCombo<'_>> = combos
        .iter()
        .filter(|entry| !entry.ids.is_empty() && (entry.play > 0 || entry.pick_rate > 0.0))
        .map(|combo| {
            let win_rate = ratio_from_counts(combo.win, combo.play);
            let pick_rate = pick_rate_from_fraction(combo.pick_rate, combo.play, total_play);
            let score = weighted_meta_score(win_rate, pick_rate, combo.play, baseline_wr);
            RankedCombo {
                combo,
                win_rate,
                pick_rate,
                score,
            }
        })
        .collect();
    ranked.sort_by(|a, b| {
        b.score
            .total_cmp(&a.score)
            .then_with(|| b.combo.play.cmp(&a.combo.play))
    });
    ranked
}

fn extract_ranking(summary: Option<&OpGgSummary>, query: &MetaQuery) -> Option<ChampionRanking> {
    let summary = summary?;
    let segment = query.role.opgg_segment();
    let positions = summary.positions.as_deref().unwrap_or_default();
    if !positions.is_empty()
        && !positions
            .iter()
            .any(|position| position.name.eq_ignore_ascii_case(segment))
    {
        return None;
    }
    let avg = summary.average_stats.as_ref()?;
    Some(ChampionRanking {
        tier: avg.tier?,
        rank: avg.rank?,
        games: avg.play.unwrap_or(0),
    })
}

fn spell_pair(combo: &OpGgItemCombo) -> Option<[u32; 2]> {
    (combo.ids.len() >= 2).then(|| [combo.ids[0], combo.ids[1]])
}

fn variant_label(index: usize) -> String {
    match index {
        0 => String::from("Recommandé"),
        n => format!("Alternative #{}", n + 1),
    }
}

fn unique_starter_combos(starters: &[RankedCombo<'_>]) -> Vec<Vec<u32>> {
    let mut seen = BTreeSet::new();
    starters
        .iter()
        .filter(|entry| seen.insert(&entry.combo.ids))
        .map(|entry| entry.combo.ids.clone())
        .collect()
}

fn pick_variant_starters(starters: &[RankedCombo<'_>], idx: usize) -> Vec<u32> {
    starters
        .get(idx)
        .filter(|entry| entry.pick_rate >= 0.12 && entry.combo.play >= 100)
        .or_else(|| starters.first())
        .map_or_default(|entry| entry.combo.ids.clone())
}

fn pick_variant_summoners(summoners: &[RankedCombo<'_>], idx: usize) -> Option<[u32; 2]> {
    summoners
        .get(idx)
        .filter(|entry| entry.pick_rate >= 0.15 && entry.combo.play >= 100)
        .or_else(|| summoners.first())
        .and_then(|entry| spell_pair(entry.combo))
}

fn extract_build_variants(
    data: &OpGgData,
    ranked_starters: &[RankedCombo<'_>],
    ranked_summoners: &[RankedCombo<'_>],
    baseline_wr: f32,
) -> Vec<BuildVariant> {
    let ranked_cores = rank_combos(&data.core_items, baseline_wr);
    let ranked_boots = rank_combos(&data.boots, baseline_wr);
    let top_boots: Vec<u32> = ranked_boots
        .iter()
        .filter_map(|entry| entry.combo.ids.first().copied())
        .fold(Vec::new(), |mut acc, id| {
            if !acc.contains(&id) && acc.len() < 2 {
                acc.push(id);
            }
            acc
        });

    let mut seen_cores: BTreeSet<Vec<u32>> = BTreeSet::new();
    let mut variants = Vec::new();
    for entry in ranked_cores {
        let core_items: Vec<u32> = entry.combo.ids.iter().copied().take(3).collect();
        if core_items.is_empty() || !seen_cores.insert(core_items.clone()) {
            continue;
        }
        let idx = variants.len();
        variants.push(BuildVariant {
            label: variant_label(idx),
            starter_items: pick_variant_starters(ranked_starters, idx),
            boots_items: top_boots.clone(),
            core_items,
            summoner_spells: pick_variant_summoners(ranked_summoners, idx),
            win_rate: entry.win_rate,
            pick_rate: entry.pick_rate,
            games: entry.combo.play,
            score: entry.score,
        });
        if variants.len() >= MAX_VARIANTS {
            break;
        }
    }
    variants
}

fn build_opgg_slot_priors(
    boots: &[OpGgItemCombo],
    cores: &[OpGgItemCombo],
    last_items: &[OpGgItemCombo],
    baseline_wr: f32,
) -> BTreeMap<ItemSlot, Vec<SlotItemStat>> {
    let mut priors = BTreeMap::new();
    let boot_stats = combos_to_single_slot(boots, 0, baseline_wr);
    if !boot_stats.is_empty() {
        let _ = priors.insert(ItemSlot::Boots, boot_stats);
    }

    let slot1 = combos_to_single_slot(cores, 0, baseline_wr);
    if !slot1.is_empty() {
        let _ = priors.insert(ItemSlot::Slot1, slot1);
    }
    let slot2 = combos_to_single_slot(cores, 1, baseline_wr);
    if !slot2.is_empty() {
        let _ = priors.insert(ItemSlot::Slot2, slot2);
    }
    let slot3 = combos_to_single_slot(cores, 2, baseline_wr);
    if !slot3.is_empty() {
        let _ = priors.insert(ItemSlot::Slot3, slot3);
    }

    let mut late = combos_to_single_slot(last_items, 0, baseline_wr);
    remove_early_picks(&mut late, &priors);
    if !late.is_empty() {
        let _ = priors.insert(ItemSlot::Slot4, late.clone());
        let _ = priors.insert(ItemSlot::Slot5, late);
    }
    priors
}

fn remove_early_picks(late: &mut Vec<SlotItemStat>, early: &BTreeMap<ItemSlot, Vec<SlotItemStat>>) {
    let core_coverage = early
        .get(&ItemSlot::Slot1)
        .map_or(0.0, |list| list.iter().map(|s| s.pick_rate).sum::<f32>())
        .max(0.01);
    for stat in late.iter_mut() {
        let early_pick: f32 = early
            .iter()
            .filter(|&(slot, _)| *slot != ItemSlot::Boots)
            .flat_map(|(_, list)| list)
            .filter(|s| s.item_id == stat.item_id)
            .map(|s| s.pick_rate)
            .sum();
        stat.pick_rate = (stat.pick_rate - early_pick / core_coverage).max(0.0);
    }
    late.retain(|stat| stat.pick_rate > 0.0);
}

fn combos_to_single_slot(
    combos: &[OpGgItemCombo],
    index: usize,
    baseline_wr: f32,
) -> Vec<SlotItemStat> {
    let mut agg: BTreeMap<u32, (u32, u32, f32)> = BTreeMap::new();
    let mut total_games = 0_u32;
    for combo in combos {
        let Some(&item_id) = combo.ids.get(index) else {
            continue;
        };
        total_games = total_games.saturating_add(combo.play);
        let entry = agg.entry(item_id).or_insert((0, 0, 0.0));
        entry.0 = entry.0.saturating_add(combo.win);
        entry.1 = entry.1.saturating_add(combo.play);
        entry.2 += combo.pick_rate;
    }

    let mut stats: Vec<SlotItemStat> = agg
        .into_iter()
        .filter(|(_, (_, games, _))| *games > 0)
        .map(|(item_id, (wins, games, raw_pick))| {
            let raw_wr = ratio_from_counts(wins, games);
            let smoothed =
                bayesian_smooth_win_rate(raw_wr, games, baseline_wr, DEFAULT_BAYESIAN_PRIOR_WEIGHT);
            let pick_rate = pick_rate_from_fraction(raw_pick, games, total_games);
            let score = weighted_meta_score(raw_wr, pick_rate, games, baseline_wr);
            SlotItemStat {
                item_id,
                raw_win_rate: raw_wr,
                smoothed_win_rate: smoothed,
                pick_rate,
                games,
                score,
            }
        })
        .collect();
    stats.sort_by(|a, b| {
        b.score
            .total_cmp(&a.score)
            .then_with(|| b.games.cmp(&a.games))
    });
    stats
}

fn extract_rune_pages(
    pages: &[OpGgRunePage],
    runes: &[OpGgRuneBuild],
    query: &MetaQuery,
    baseline_wr: f32,
) -> Vec<RunePageRecommendation> {
    let candidates: Vec<&OpGgRuneBuild> = pages
        .iter()
        .flat_map(|page| page.builds.iter())
        .chain(runes.iter())
        .filter(|build| {
            let mut perks = build.primary_rune_ids.clone();
            perks.extend_from_slice(&build.secondary_rune_ids);
            build.play > 0
                && is_valid_rune_setup(
                    build.primary_page_id,
                    build.secondary_page_id,
                    &perks,
                    &build.stat_mod_ids,
                )
        })
        .collect();

    let total_play = candidates
        .iter()
        .map(|build| build.play)
        .fold(0_u32, u32::saturating_add);
    let role_slug = query.role.cache_slug();
    let base_name = query.opponent_id.map_or_else(
        || format!("OP.GG {} ({role_slug})", query.champion_key),
        |opp| format!("OP.GG {} ({role_slug}) vs #{opp}", query.champion_key),
    );

    let ranked: Vec<RunePageRecommendation> = candidates
        .into_iter()
        .map(|build| {
            let mut selected = build.primary_rune_ids.clone();
            selected.extend_from_slice(&build.secondary_rune_ids);
            let win_rate = ratio_from_counts(build.win, build.play);
            let pick_rate = pick_rate_from_fraction(build.pick_rate, build.play, total_play);
            let score = weighted_meta_score(win_rate, pick_rate, build.play, baseline_wr);
            RunePageRecommendation {
                name: base_name.clone(),
                primary_style_id: build.primary_page_id,
                sub_style_id: build.secondary_page_id,
                selected_perk_ids: selected,
                stat_shard_ids: build.stat_mod_ids.clone(),
                win_rate,
                pick_rate,
                games: build.play,
                score,
                matchup_specific: query.opponent_id.is_some(),
            }
        })
        .collect();

    dedup_ranked_rune_pages(ranked, &base_name, MAX_VARIANTS)
}

fn extract_skills(
    masteries: &[OpGgSkillMastery],
    skills: &[OpGgSkillOrder],
) -> (Vec<SkillKey>, Vec<SkillKey>) {
    let priority = masteries.first().map_or_default(|m| {
        m.ids
            .iter()
            .filter_map(|key| SkillKey::parse(key))
            .collect::<Vec<_>>()
    });

    let order = masteries
        .first()
        .and_then(|m| m.builds.first())
        .or_else(|| skills.first())
        .map_or_default(|s| {
            s.order
                .iter()
                .filter_map(|key| SkillKey::parse(key))
                .collect::<Vec<_>>()
        });

    (priority, order)
}

fn extract_counters(counters: &[OpGgCounter], baseline_wr: f32) -> Vec<CounterMatchup> {
    let mut out = rank_counters(counters, baseline_wr);
    out.truncate(MAX_COUNTERS);
    out
}

fn rank_counters(counters: &[OpGgCounter], baseline_wr: f32) -> Vec<CounterMatchup> {
    let total_games = counters
        .iter()
        .map(|entry| entry.play)
        .fold(0_u32, u32::saturating_add);
    let mut out: Vec<CounterMatchup> = counters
        .iter()
        .filter(|entry| entry.play > 0)
        .map(|entry| {
            let raw_wr = ratio_from_counts(entry.win, entry.play);
            let smoothed = bayesian_smooth_win_rate(
                raw_wr,
                entry.play,
                baseline_wr,
                DEFAULT_BAYESIAN_PRIOR_WEIGHT,
            );
            let pick_rate = ratio_from_counts(entry.play, total_games);
            let counter_wr = (1.0 - raw_wr).clamp(0.0, 1.0);
            let score = weighted_meta_score(counter_wr, pick_rate, entry.play, 1.0 - baseline_wr);
            CounterMatchup {
                champion_id: entry.champion_id,
                win_rate: smoothed,
                pick_rate,
                games: entry.play,
                score,
            }
        })
        .collect();
    out.sort_by(|a, b| {
        b.score
            .total_cmp(&a.score)
            .then_with(|| b.games.cmp(&a.games))
    });
    out
}
