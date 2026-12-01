use std::fmt;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::config::AiProvider;
use crate::http::BoxFuture;
use crate::memory::MatchDebrief;
use crate::meta::types::ItemSlot;

pub const AI_CONFIDENCE_THRESHOLD: f32 = 0.60;

#[derive(Debug, Error)]
pub enum AdvisorError {
    #[error("couche IA non configurée")]
    NotConfigured,
    #[error("erreur HTTP IA : {0}")]
    Http(String),
    #[error("réponse IA invalide : {0}")]
    InvalidResponse(String),
    #[error("aucun candidat disponible pour l'analyse IA")]
    NoCandidates,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AdviceSource {
    GeminiFlashLite,
    OpenAiCompatible,
    Jev,
    LocalHeuristic,
    Mock,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SittingComponentChoice {
    None,
    AntiHeal800g,
    Hexdrinker,
    Seekers,
    Qss,
}

impl SittingComponentChoice {
    #[must_use]
    pub const fn wire_key(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::AntiHeal800g => "anti_heal_800g",
            Self::Hexdrinker => "hexdrinker",
            Self::Seekers => "seekers",
            Self::Qss => "qss",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum WinCondition {
    Teamfight5v5,
    PeelCarry,
    PickCatch,
    Splitpush,
    PlayForObjectives,
    ScaleSafe,
}

impl WinCondition {
    #[must_use]
    pub const fn wire_key(self) -> &'static str {
        match self {
            Self::Teamfight5v5 => "teamfight_5v5",
            Self::PeelCarry => "peel_carry",
            Self::PickCatch => "pick_catch",
            Self::Splitpush => "splitpush",
            Self::PlayForObjectives => "play_for_objectives",
            Self::ScaleSafe => "scale_safe",
        }
    }

    #[must_use]
    pub const fn label_fr(self) -> &'static str {
        match self {
            Self::Teamfight5v5 => "Teamfight 5v5",
            Self::PeelCarry => "Peel carry",
            Self::PickCatch => "Pick / Catch",
            Self::Splitpush => "Splitpush",
            Self::PlayForObjectives => "Jouer objectifs",
            Self::ScaleSafe => "Scale safe",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AugmentDecisionChoice {
    Augment1,
    Augment2,
    Augment3,
    Reroll,
}

impl AugmentDecisionChoice {
    #[must_use]
    pub const fn from_index(idx: usize) -> Self {
        match idx {
            0 => Self::Augment1,
            1 => Self::Augment2,
            _ => Self::Augment3,
        }
    }

    #[must_use]
    pub const fn recommended_index(self) -> Option<usize> {
        match self {
            Self::Augment1 => Some(0),
            Self::Augment2 => Some(1),
            Self::Augment3 => Some(2),
            Self::Reroll => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CompactMatchInfo {
    pub mode: String,
    pub game_time_sec: u32,
    pub team_gold_diff: i32,
    pub ally_dragons: u8,
    pub enemy_dragons: u8,
    pub next_objective: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CompactPlayerInfo {
    pub champion: String,
    pub role: String,
    pub level: u8,
    pub item_ids: Vec<u32>,
    pub items: Vec<String>,
    pub current_gold: u32,
    pub free_slots: u8,
    pub target_slot: ItemSlot,
    pub picked_augments: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CompactEnemyInfo {
    pub champion: String,
    pub level: u8,
    pub kills: u16,
    pub deaths: u16,
    pub assists: u16,
    pub equipped_gold: u32,
    pub threat_score: f32,
    pub items: Vec<String>,
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CandidateItemPrompt {
    pub item_id: u32,
    pub name: String,
    pub remaining_cost: u32,
    pub slot_wr: Option<f32>,
    pub stats: String,
    pub passive: String,
    pub local_score: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CandidateComponentPrompt {
    pub item_id: u32,
    pub name: String,
    pub remaining_cost: u32,
    pub local_score: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MatchDecisionContext {
    pub match_info: CompactMatchInfo,
    pub player: CompactPlayerInfo,
    pub enemies: Vec<CompactEnemyInfo>,
    pub candidate_items: Vec<CandidateItemPrompt>,
    pub candidate_components: Vec<CandidateComponentPrompt>,
    pub local_sitting_suggestion: SittingComponentChoice,
    pub local_primary_threat: Option<String>,
    pub at_fountain: bool,
    pub is_dead: bool,
    pub has_early_snowball_enemy: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CompactAugmentPrompt {
    pub id: String,
    pub name: String,
    pub rarity: String,
    pub description: String,
    pub local_score: f32,
    pub local_reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CompactMayhemEnemy {
    pub champion: String,
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AugmentDecisionContext {
    pub champion: String,
    pub level: u8,
    pub game_time_sec: u32,
    pub items: Vec<String>,
    pub picked_augments: Vec<CompactAugmentPrompt>,
    pub enemies: Vec<CompactMayhemEnemy>,
    pub candidate_augments: Vec<CompactAugmentPrompt>,
    pub rerolls_remaining: u8,
    pub local_should_reroll: bool,
    pub local_best_index: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MatchAdvice {
    pub source: AdviceSource,
    pub best_next_item_id: u32,
    pub best_next_item_name: String,
    pub confidence: f32,
    pub micro_reason: String,
    pub sitting_component: SittingComponentChoice,
    pub component_priority_override: Option<u32>,
    pub component_priority_name: Option<String>,
    pub win_condition: WinCondition,
    pub win_condition_label: String,
    pub focus_priority: Option<String>,
    pub diverges_from_local: bool,
    pub meets_confidence_threshold: bool,
    pub from_cache: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AugmentScoreAdvice {
    pub augment_id: String,
    pub name: String,
    pub score: f32,
    pub micro_reason: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AugmentAdvice {
    pub source: AdviceSource,
    pub decision: AugmentDecisionChoice,
    pub recommended_index: Option<usize>,
    pub confidence: f32,
    pub micro_reason: String,
    pub scores: Vec<AugmentScoreAdvice>,
    pub from_cache: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiBudgetStatus {
    pub provider: AiProvider,
    pub configured: bool,
    pub calls_used: u8,
    pub max_calls: u8,
    pub augment_calls_used: u8,
    pub cooldown_remaining_sec: u32,
    pub fallback_reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MatchAdviceEnvelope {
    pub advice: MatchAdvice,
    pub budget: AiBudgetStatus,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AugmentAdviceEnvelope {
    pub advice: AugmentAdvice,
    pub budget: AiBudgetStatus,
}

pub trait DecisionAdvisor: Send + Sync + fmt::Debug {
    fn source(&self) -> AdviceSource;

    fn advise_match<'a>(
        &'a self,
        ctx: &'a MatchDecisionContext,
    ) -> BoxFuture<'a, Result<MatchAdvice, AdvisorError>>;

    fn advise_augments<'a>(
        &'a self,
        ctx: &'a AugmentDecisionContext,
    ) -> BoxFuture<'a, Result<AugmentAdvice, AdvisorError>>;

    fn summarize_debrief<'a>(
        &'a self,
        debrief: &'a MatchDebrief,
    ) -> BoxFuture<'a, Result<String, AdvisorError>>;
}
