use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::config::EloBracket;
use crate::data::types::GameMap;

pub const DEFAULT_BAYESIAN_PRIOR_WEIGHT: f32 = 200.0;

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
    pub matchup_specific: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CounterMatchup {
    pub champion_id: u32,
    pub win_rate: f32,
    pub games: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AugmentSynergy {
    pub augment_id: Option<u32>,
    pub api_name: String,
    pub name: String,
    pub tier: String,
    pub synergy_score: f32,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MetaBuildData {
    pub source: MetaSource,
    pub patch: String,
    pub champion_id: u32,
    pub role: LaneRole,
    pub elo: EloBracket,
    pub opponent_id: Option<u32>,
    pub baseline_win_rate: f32,
    pub starter_items: Vec<u32>,
    pub core_items: Vec<u32>,
    pub slot_priors: BTreeMap<ItemSlot, Vec<SlotItemStat>>,
    pub rune_page: Option<RunePageRecommendation>,
    pub skill_priority: Vec<SkillKey>,
    pub skill_order: Vec<SkillKey>,
    pub summoner_spells: Option<[u32; 2]>,
    pub counters: Vec<CounterMatchup>,
    pub augment_synergies: Vec<AugmentSynergy>,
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
    let sample = f32::from(u16::try_from(games).unwrap_or(u16::MAX));
    clamped_prior.mul_add(weight, clamped_raw * sample) / (sample + weight)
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
