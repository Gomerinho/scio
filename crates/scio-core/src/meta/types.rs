use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::config::EloBracket;
use crate::data::types::{AugmentRarity, GameMap};

pub const DEFAULT_BAYESIAN_PRIOR_WEIGHT: f32 = 200.0;
pub const LOW_SAMPLE_THRESHOLD: u32 = 100;
pub const META_CACHE_SCHEMA_VERSION: u8 = 9;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LaneRole {
    Top,
    Jungle,
    Mid,
    Bottom,
    Support,
    Aram,
    AramMayhem,
}

impl LaneRole {
    #[must_use]
    pub const fn opgg_segment(self) -> &'static str {
        match self {
            Self::Top => "top",
            Self::Jungle => "jungle",
            Self::Mid => "mid",
            Self::Bottom => "adc",
            Self::Support => "support",
            Self::Aram | Self::AramMayhem => "none",
        }
    }

    #[must_use]
    pub const fn lolalytics_lane(self) -> &'static str {
        match self {
            Self::Top => "top",
            Self::Jungle => "jungle",
            Self::Mid => "middle",
            Self::Bottom => "bottom",
            Self::Support => "support",
            Self::Aram | Self::AramMayhem => "aram",
        }
    }

    #[must_use]
    pub const fn is_aram_like(self) -> bool {
        matches!(self, Self::Aram | Self::AramMayhem)
    }

    #[must_use]
    pub const fn map(self) -> GameMap {
        if self.is_aram_like() {
            GameMap::HowlingAbyss
        } else {
            GameMap::SummonersRift
        }
    }

    #[must_use]
    pub const fn cache_slug(self) -> &'static str {
        match self {
            Self::Top => "top",
            Self::Jungle => "jungle",
            Self::Mid => "mid",
            Self::Bottom => "bottom",
            Self::Support => "support",
            Self::Aram => "aram",
            Self::AramMayhem => "mayhem",
        }
    }

    #[must_use]
    pub const fn pool_key(self) -> &'static str {
        match self {
            Self::Top => "TOP",
            Self::Jungle => "JUNGLE",
            Self::Bottom => "BOTTOM",
            Self::Support => "UTILITY",
            Self::Mid | Self::Aram | Self::AramMayhem => "MID",
        }
    }

    #[must_use]
    pub fn parse_rift_role(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_uppercase().as_str() {
            "TOP" => Some(Self::Top),
            "JUNGLE" | "JGL" => Some(Self::Jungle),
            "MID" | "MIDDLE" => Some(Self::Mid),
            "BOTTOM" | "BOT" | "ADC" => Some(Self::Bottom),
            "UTILITY" | "SUPPORT" | "SUP" => Some(Self::Support),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MetaQuery {
    pub patch: String,
    pub champion_id: u32,
    pub champion_key: String,
    pub role: LaneRole,
    pub elo: EloBracket,
    pub opponent_id: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MetaSource {
    Composite,
    OpGg,
    Lolalytics,
    Ugg,
    LcuFallback,
    LocalPreset,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ItemSlot {
    Boots,
    Slot1,
    Slot2,
    Slot3,
    Slot4,
    Slot5,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SlotItemStat {
    pub item_id: u32,
    pub raw_win_rate: f32,
    pub smoothed_win_rate: f32,
    pub pick_rate: f32,
    pub games: u32,
    #[serde(default)]
    pub score: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum SkillKey {
    Q,
    W,
    E,
    R,
}

impl SkillKey {
    #[must_use]
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_uppercase().as_str() {
            "Q" => Some(Self::Q),
            "W" => Some(Self::W),
            "E" => Some(Self::E),
            "R" => Some(Self::R),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RunePageRecommendation {
    pub name: String,
    pub primary_style_id: u32,
    pub sub_style_id: u32,
    pub selected_perk_ids: Vec<u32>,
    pub stat_shard_ids: Vec<u32>,
    pub win_rate: f32,
    pub pick_rate: f32,
    #[serde(default)]
    pub games: u32,
    #[serde(default)]
    pub score: f32,
    pub matchup_specific: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BuildVariant {
    pub label: String,
    pub starter_items: Vec<u32>,
    pub boots_items: Vec<u32>,
    pub core_items: Vec<u32>,
    pub summoner_spells: Option<[u32; 2]>,
    pub win_rate: f32,
    pub pick_rate: f32,
    pub games: u32,
    pub score: f32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CorePath {
    pub items: Vec<u32>,
    pub games: u32,
    #[serde(default)]
    pub wins: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CounterMatchup {
    pub champion_id: u32,
    pub win_rate: f32,
    #[serde(default)]
    pub pick_rate: f32,
    pub games: u32,
    #[serde(default)]
    pub score: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WinRateStat {
    pub win_rate: f32,
    pub games: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChampionMatchups {
    pub champion_id: u32,
    pub win_rate: f32,
    pub games: u32,
    pub matchups: Vec<CounterMatchup>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AugmentSynergy {
    pub augment_id: Option<u32>,
    pub api_name: String,
    pub name: String,
    #[serde(default)]
    pub rarity: Option<AugmentRarity>,
    #[serde(default)]
    pub rank: Option<u16>,
    pub tier: String,
    pub synergy_score: f32,
    #[serde(default)]
    pub pick_rate: f32,
    #[serde(default)]
    pub win_rate: Option<f32>,
    pub reason: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChampionRanking {
    pub tier: u8,
    pub rank: u16,
    pub games: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MetaBuildData {
    #[serde(default)]
    pub schema_version: u8,
    pub source: MetaSource,
    pub patch: String,
    pub champion_id: u32,
    pub role: LaneRole,
    pub elo: EloBracket,
    pub opponent_id: Option<u32>,
    pub baseline_win_rate: f32,
    pub starter_items: Vec<u32>,
    #[serde(default)]
    pub starter_options: Vec<Vec<u32>>,
    pub core_items: Vec<u32>,
    pub slot_priors: BTreeMap<ItemSlot, Vec<SlotItemStat>>,
    pub rune_page: Option<RunePageRecommendation>,
    #[serde(default)]
    pub rune_pages: Vec<RunePageRecommendation>,
    #[serde(default)]
    pub build_variants: Vec<BuildVariant>,
    #[serde(default)]
    pub core_paths: Vec<CorePath>,
    pub skill_priority: Vec<SkillKey>,
    pub skill_order: Vec<SkillKey>,
    pub summoner_spells: Option<[u32; 2]>,
    pub counters: Vec<CounterMatchup>,
    pub augment_synergies: Vec<AugmentSynergy>,
    #[serde(default)]
    pub ranking: Option<ChampionRanking>,
}

impl MetaBuildData {
    #[must_use]
    pub fn empty_for(query: &MetaQuery) -> Self {
        Self {
            schema_version: META_CACHE_SCHEMA_VERSION,
            source: MetaSource::LocalPreset,
            patch: query.patch.clone(),
            champion_id: query.champion_id,
            role: query.role,
            elo: query.elo,
            opponent_id: query.opponent_id,
            baseline_win_rate: 0.50,
            starter_items: Vec::new(),
            starter_options: Vec::new(),
            core_items: Vec::new(),
            slot_priors: BTreeMap::new(),
            rune_page: None,
            rune_pages: Vec::new(),
            build_variants: Vec::new(),
            core_paths: Vec::new(),
            skill_priority: Vec::new(),
            skill_order: Vec::new(),
            summoner_spells: None,
            counters: Vec::new(),
            augment_synergies: Vec::new(),
            ranking: None,
        }
    }
}

pub(crate) fn count_to_f32(val: u32) -> f32 {
    let high = f32::from(u16::try_from(val >> 16).unwrap_or(u16::MAX));
    let low = f32::from(u16::try_from(val & 0xFFFF).unwrap_or(u16::MAX));
    high.mul_add(65_536.0, low)
}

#[must_use]
pub fn bayesian_smooth_win_rate(
    raw_win_rate: f32,
    games: u32,
    prior_win_rate: f32,
    prior_weight: f32,
) -> f32 {
    let clamped_raw = raw_win_rate.clamp(0.0, 1.0);
    let clamped_prior = prior_win_rate.clamp(0.0, 1.0);
    let weight = prior_weight.max(1.0);
    let sample = count_to_f32(games);
    clamped_prior.mul_add(weight, clamped_raw * sample) / (sample + weight)
}

#[must_use]
pub fn weighted_meta_score(
    raw_win_rate: f32,
    pick_rate: f32,
    games: u32,
    prior_win_rate: f32,
) -> f32 {
    const LN_REF_GAMES: f32 = 9.210_44;
    const LN_REF_PICK: f32 = 3.931_825_6;
    let smoothed = bayesian_smooth_win_rate(
        raw_win_rate,
        games,
        prior_win_rate,
        DEFAULT_BAYESIAN_PRIOR_WEIGHT,
    );
    let sample = count_to_f32(games);
    let low_sample_gap = 1.0 - (sample / 100.0).min(1.0);
    let low_sample_penalty = low_sample_gap * low_sample_gap * 0.14;
    let volume_bonus = (sample.ln_1p() / LN_REF_GAMES).clamp(0.0, 1.15) * 0.05;
    let clamped_pick = pick_rate.clamp(0.0, 1.0);
    let pick_bonus = ((clamped_pick * 50.0).ln_1p() / LN_REF_PICK) * 0.045;
    (smoothed + volume_bonus + pick_bonus - low_sample_penalty).clamp(0.0, 1.0)
}

#[must_use]
pub(crate) fn dedup_ranked_rune_pages(
    mut pages: Vec<RunePageRecommendation>,
    base_name: &str,
    limit: usize,
) -> Vec<RunePageRecommendation> {
    pages.sort_by(|a, b| {
        b.score
            .total_cmp(&a.score)
            .then_with(|| b.games.cmp(&a.games))
    });
    let mut seen = std::collections::BTreeSet::new();
    let mut out = Vec::new();
    for mut page in pages {
        let key = (
            page.primary_style_id,
            page.sub_style_id,
            page.selected_perk_ids.clone(),
            page.stat_shard_ids.clone(),
        );
        if !seen.insert(key) {
            continue;
        }
        if !out.is_empty() {
            page.name = format!("{base_name} #{}", out.len() + 1);
        }
        out.push(page);
        if out.len() >= limit {
            break;
        }
    }
    out
}

#[must_use]
pub fn pick_rate_from_fraction(raw: f32, games: u32, total_games: u32) -> f32 {
    if raw.is_finite() && raw > 0.0 {
        return raw.clamp(0.0, 1.0);
    }
    if total_games > 0 {
        return ratio_from_counts(games, total_games);
    }
    0.0
}

#[must_use]
pub fn pick_rate_from_percent(pct: f32) -> f32 {
    if pct.is_finite() && pct > 0.0 {
        (pct / 100.0).clamp(0.0, 1.0)
    } else {
        0.0
    }
}

#[must_use]
pub fn is_valid_rune_setup(primary: u32, sub: u32, perks: &[u32], shards: &[u32]) -> bool {
    if primary == 0 || sub == 0 || primary == sub || perks.len() != 6 || shards.len() != 3 {
        return false;
    }
    if perks.contains(&0) || shards.contains(&0) {
        return false;
    }
    let unique: std::collections::BTreeSet<u32> = perks.iter().copied().collect();
    unique.len() == perks.len()
}

#[must_use]
pub fn ratio_from_counts(wins: u32, plays: u32) -> f32 {
    if plays == 0 {
        return 0.5;
    }
    let scale = plays.max(1);
    let (w, p) = if scale > u32::from(u16::MAX) {
        let factor = (scale / u32::from(u16::MAX)).saturating_add(1);
        (wins / factor, scale / factor)
    } else {
        (wins, scale)
    };
    let wf = f32::from(u16::try_from(w).unwrap_or(u16::MAX));
    let pf = f32::from(u16::try_from(p.max(1)).unwrap_or(u16::MAX));
    (wf / pf).clamp(0.0, 1.0)
}

#[must_use]
pub const fn elo_tier_slug(elo: EloBracket) -> &'static str {
    match elo {
        EloBracket::EmeraldPlus => "emerald_plus",
        EloBracket::Gold => "gold",
        EloBracket::AllRanks => "all",
    }
}
