use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::sync::Arc;

use serde::Deserialize;

use crate::error::CoreError;
use crate::http::{BoxFuture, HttpClient};
use crate::meta::MetaProvider;
use crate::meta::types::{
    CounterMatchup, DEFAULT_BAYESIAN_PRIOR_WEIGHT, ItemSlot, MetaBuildData, MetaQuery, MetaSource,
    RunePageRecommendation, SkillKey, SlotItemStat, bayesian_smooth_win_rate, elo_tier_slug,
    ratio_from_counts,
};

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
}

#[derive(Debug, Deserialize)]
struct OpGgAverageStats {
    #[serde(default)]
    win_rate: Option<f32>,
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

    pub fn parse_response(raw: &str, query: &MetaQuery) -> Result<MetaBuildData, CoreError> {
        let envelope: OpGgEnvelope = serde_json::from_str(raw)?;
        let data = envelope.data;
        let baseline_wr = data
            .summary
            .and_then(|s| s.average_stats)
            .and_then(|avg| avg.win_rate)
            .filter(|wr| *wr > 0.0 && *wr <= 1.0)
            .unwrap_or(0.5);

        let starter_items = data
            .starter_items
            .first()
            .map_or_default(|entry| entry.ids.clone());
        let core_items = data
            .core_items
            .first()
            .map_or_default(|entry| entry.ids.iter().copied().take(3).collect());
        let slot_priors =
            build_opgg_slot_priors(&data.boots, &data.core_items, &data.last_items, baseline_wr);
        let rune_page = extract_rune_page(&data.rune_pages, &data.runes, query);
        let (skill_priority, skill_order) = extract_skills(&data.skill_masteries, &data.skills);
        let summoner_spells = extract_summoners(&data.summoner_spells);
        let counters = extract_counters(&data.counters, baseline_wr);

        Ok(MetaBuildData {
            source: MetaSource::OpGg,
            patch: query.patch.clone(),
            champion_id: query.champion_id,
            role: query.role,
            elo: query.elo,
            opponent_id: query.opponent_id,
            baseline_win_rate: baseline_wr,
            starter_items,
            core_items,
            slot_priors,
            rune_page,
            skill_priority,
            skill_order,
            summoner_spells,
            counters,
            augment_synergies: Vec::new(),
        })
    }
}

impl MetaProvider for OpGgProvider {
    fn name(&self) -> &'static str {
        "opgg"
    }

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

    let late = combos_to_single_slot(last_items, 0, baseline_wr);
    if !late.is_empty() {
        let _ = priors.insert(ItemSlot::Slot4, late.clone());
        let _ = priors.insert(ItemSlot::Slot5, late);
    }
    priors
}

fn combos_to_single_slot(
    combos: &[OpGgItemCombo],
    index: usize,
    baseline_wr: f32,
) -> Vec<SlotItemStat> {
    let mut agg: BTreeMap<u32, (u32, u32, f32)> = BTreeMap::new();
    for combo in combos {
        let Some(&item_id) = combo.ids.get(index) else {
            continue;
        };
        let entry = agg.entry(item_id).or_insert((0, 0, 0.0));
        entry.0 = entry.0.saturating_add(combo.win);
        entry.1 = entry.1.saturating_add(combo.play);
        entry.2 += combo.pick_rate;
    }

    let mut stats: Vec<SlotItemStat> = agg
        .into_iter()
        .filter(|(_, (_, games, _))| *games > 0)
        .map(|(item_id, (wins, games, pick_rate))| {
            let raw_wr = ratio_from_counts(wins, games);
            let smoothed =
                bayesian_smooth_win_rate(raw_wr, games, baseline_wr, DEFAULT_BAYESIAN_PRIOR_WEIGHT);
            SlotItemStat {
                item_id,
                raw_win_rate: raw_wr,
                smoothed_win_rate: smoothed,
                pick_rate: pick_rate.clamp(0.0, 1.0),
                games,
            }
        })
        .collect();
    stats.sort_by(|a, b| b.smoothed_win_rate.total_cmp(&a.smoothed_win_rate));
    stats
}

fn extract_rune_page(
    pages: &[OpGgRunePage],
    runes: &[OpGgRuneBuild],
    query: &MetaQuery,
) -> Option<RunePageRecommendation> {
    let best = pages
        .iter()
        .flat_map(|page| page.builds.iter())
        .chain(runes.iter())
        .next()?;

    let mut selected = best.primary_rune_ids.clone();
    selected.extend_from_slice(&best.secondary_rune_ids);
    let name = query.opponent_id.map_or_else(
        || format!("OP.GG {} ({})", query.champion_key, query.role.cache_slug()),
        |opp| format!("OP.GG {} vs #{opp}", query.champion_key),
    );
    Some(RunePageRecommendation {
        name,
        primary_style_id: best.primary_page_id,
        sub_style_id: best.secondary_page_id,
        selected_perk_ids: selected,
        stat_shard_ids: best.stat_mod_ids.clone(),
        win_rate: ratio_from_counts(best.win, best.play),
        pick_rate: best.pick_rate.clamp(0.0, 1.0),
        matchup_specific: query.opponent_id.is_some(),
    })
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

fn extract_summoners(spells: &[OpGgItemCombo]) -> Option<[u32; 2]> {
    let first = spells.first()?;
    (first.ids.len() >= 2).then(|| [first.ids[0], first.ids[1]])
}

fn extract_counters(counters: &[OpGgCounter], baseline_wr: f32) -> Vec<CounterMatchup> {
    let mut out: Vec<CounterMatchup> = counters
        .iter()
        .filter(|entry| entry.play >= 30)
        .map(|entry| {
            let raw_wr = ratio_from_counts(entry.win, entry.play);
            let smoothed = bayesian_smooth_win_rate(
                raw_wr,
                entry.play,
                baseline_wr,
                DEFAULT_BAYESIAN_PRIOR_WEIGHT,
            );
            CounterMatchup {
                champion_id: entry.champion_id,
                win_rate: smoothed,
                games: entry.play,
            }
        })
        .collect();
    out.sort_by(|a, b| a.win_rate.total_cmp(&b.win_rate));
    out.truncate(12);
    out
}
