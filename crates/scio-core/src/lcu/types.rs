use serde::{Deserialize, Serialize};

use crate::meta::types::{LaneRole, RunePageRecommendation};

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LcuGameflowSession {
    pub game_data: Option<LcuGameflowGameData>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LcuGameflowGameData {
    pub queue: Option<LcuQueue>,
    pub game_mode: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LcuQueue {
    pub id: i64,
    pub game_mode: Option<String>,
    pub name: Option<String>,
    #[serde(rename = "type")]
    pub queue_type: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LcuChampSelectSession {
    pub local_player_cell_id: i64,
    pub my_team: Vec<LcuTeamMember>,
    pub their_team: Vec<LcuTeamMember>,
    pub actions: Vec<Vec<LcuAction>>,
    pub bench_champions: Vec<LcuBenchChampion>,
    pub timer: Option<LcuTimer>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LcuBenchChampion {
    pub champion_id: u32,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LcuTimer {
    pub phase: String,
    pub adjusted_time_left_in_phase: f64,
    pub internal_now_in_epoch_ms: f64,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LcuTeamMember {
    pub cell_id: i64,
    pub champion_id: u32,
    pub champion_pick_intent: u32,
    pub assigned_position: String,
    pub spell1_id: u64,
    pub spell2_id: u64,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LcuAction {
    #[serde(rename = "type")]
    pub action_type: String,
    pub actor_cell_id: i64,
    pub champion_id: u32,
    pub completed: bool,
    pub is_in_progress: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LcuPerkPage {
    pub id: u64,
    pub name: String,
    pub is_deletable: bool,
    pub is_editable: bool,
    pub is_temporary: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LcuCurrentSummoner {
    pub summoner_id: Option<u64>,
    pub account_id: Option<u64>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ImportRunesRequest {
    pub page: Option<RunePageRecommendation>,
    pub opponent_override: Option<String>,
    pub role_override: Option<LaneRole>,
    pub expected_champion_id: Option<u32>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LcuPerkPageWrite {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<u64>,
    pub name: String,
    pub primary_style_id: u32,
    pub sub_style_id: u32,
    pub selected_perk_ids: Vec<u32>,
    pub current: bool,
    pub is_temporary: bool,
}
