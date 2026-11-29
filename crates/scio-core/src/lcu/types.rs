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
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LcuTeamMember {
    pub cell_id: i64,
    pub champion_id: u32,
    pub champion_pick_intent: u32,
    pub assigned_position: String,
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
    pub current: bool,
    pub is_deletable: bool,
    pub is_editable: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LcuPerkInventory {
    pub owned_page_count: usize,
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
pub struct LcuCreatePerkPage {
    pub name: String,
    pub primary_style_id: u32,
    pub sub_style_id: u32,
    pub selected_perk_ids: Vec<u32>,
    pub current: bool,
}
