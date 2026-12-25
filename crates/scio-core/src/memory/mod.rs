pub mod audit;
pub mod builds;
pub mod gear;
pub mod level;
pub mod recorder;
pub mod score;
pub mod store;

use serde::{Deserialize, Serialize};

use crate::lcu::lobby::Grouping;
use crate::lcu::profile::Rank;
use crate::meta::types::LaneRole;
use crate::state::{GameMode, TimelineEvent};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MatchOutcome {
    Win,
    Loss,
    #[default]
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GoldPoint {
    pub sec: u32,
    pub diff: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Purchase {
    pub sec: u32,
    pub item_id: u32,
    pub name: String,
    pub recommended: Option<bool>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IdleGoldSpan {
    pub start_sec: u32,
    pub end_sec: u32,
    pub peak_gold: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BufferDelay {
    pub item_id: u32,
    pub name: String,
    pub outstanding_sec: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeathMark {
    pub sec: u32,
    pub gold: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LaneCs {
    pub sec: u32,
    pub mine: u16,
    pub theirs: u16,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ScoreLine {
    pub champion_id: u32,
    pub champion: String,
    pub name: String,
    pub ally: bool,
    pub local: bool,
    pub level: u16,
    pub kills: u16,
    pub deaths: u16,
    pub assists: u16,
    pub creep_score: u16,
    pub damage_to_champions: u32,
    pub damage_taken: u32,
    pub gold: u32,
    pub vision_score: u16,
    pub items: Vec<u32>,
    pub role: Option<LaneRole>,
    pub damage_mitigated: Option<u32>,
    pub ally_healing: Option<u32>,
    pub damage_to_objectives: Option<u32>,
    pub rank: Option<Rank>,
    pub rank_read: bool,
    pub party: Option<Grouping>,
    pub riot_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct MatchTimeline {
    pub gold: Vec<GoldPoint>,
    pub purchases: Vec<Purchase>,
    pub idle_gold: Vec<IdleGoldSpan>,
    pub buffers: Vec<BufferDelay>,
    pub events: Vec<TimelineEvent>,
    pub deaths: Vec<DeathMark>,
    pub lane_cs: Option<LaneCs>,
    pub scoreboard: Vec<ScoreLine>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MatchRecord {
    pub id: i64,
    pub game_id: Option<i64>,
    pub ended_at_ms: i64,
    pub mode: GameMode,
    pub champion_id: u32,
    pub champion: String,
    pub role: String,
    pub opponent: Option<String>,
    pub outcome: MatchOutcome,
    pub duration_sec: u32,
    pub kills: u16,
    pub deaths: u16,
    pub assists: u16,
    pub creep_score: u16,
    pub page: Option<String>,
    pub augments: Vec<String>,
    pub timeline: MatchTimeline,
    pub lesson: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CurveMark {
    pub sec: u32,
    pub label: String,
    pub ally: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FindingKind {
    IdleGold,
    LateBuffer,
    Purchases,
    GearLost,
    GearWon,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Finding {
    pub kind: FindingKind,
    pub text: String,
    pub advice: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ScoreReasonKind {
    Kills,
    Deaths,
    Damage,
    DamageAndHealing,
    Protection,
    Gold,
    Objectives,
    Vision,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScoreReason {
    pub kind: ScoreReasonKind,
    pub good: bool,
    pub value: u32,
    pub expected: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerScore {
    pub value: u8,
    pub place: u8,
    pub reasons: Vec<ScoreReason>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MatchDebrief {
    pub record: MatchRecord,
    pub marks: Vec<CurveMark>,
    pub gear: Option<gear::GearStory>,
    pub findings: Vec<Finding>,
    pub levels: Vec<level::RankLevel>,
    pub scores: Vec<Option<PlayerScore>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WinRate {
    pub champion: String,
    pub subject: String,
    pub games: u32,
    pub wins: u32,
    pub low_pct: u8,
    pub high_pct: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanStats {
    pub followed_games: u32,
    pub followed_wins: u32,
    pub ignored_games: u32,
    pub ignored_wins: u32,
    pub clear: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StatGroup {
    pub champions: Vec<WinRate>,
    pub matchups: Vec<WinRate>,
    pub opponents: Vec<WinRate>,
    pub pages: Vec<WinRate>,
    pub augments: Vec<WinRate>,
    #[serde(default)]
    pub plan: PlanStats,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PersonalStats {
    pub rift: StatGroup,
    pub aram: StatGroup,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryGame {
    pub game_id: i64,
    pub ended_at_ms: i64,
    pub mode: GameMode,
    pub champion_id: u32,
    pub role: Option<LaneRole>,
    pub outcome: MatchOutcome,
    pub duration_sec: u32,
    pub kills: u16,
    pub deaths: u16,
    pub assists: u16,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PoolSuggestion {
    pub role: LaneRole,
    pub champion: String,
    pub games: u32,
    pub wins: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EogStats {
    pub game_id: i64,
    pub champion_id: u32,
    pub duration_sec: u32,
    pub outcome: MatchOutcome,
    pub kills: u16,
    pub deaths: u16,
    pub assists: u16,
    pub creep_score: u16,
    pub counts: bool,
    pub scoreboard: Vec<ScoreLine>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PostGame {
    Playing,
    Pending,
    Ended(EogStats),
}
