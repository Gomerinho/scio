use serde::Deserialize;

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LiveAllGameData {
    pub active_player: LiveActivePlayer,
    pub all_players: Vec<LivePlayer>,
    pub events: LiveEventsEnvelope,
    pub game_data: LiveGameData,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LiveActivePlayer {
    pub champion_stats: LiveChampionStats,
    pub current_gold: f64,
    pub level: u8,
    pub riot_id: String,
    pub riot_id_game_name: String,
    pub summoner_name: String,
    pub full_runes: Option<LiveFullRunes>,
    pub abilities: Option<LiveAbilities>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct LiveAbilities {
    #[serde(rename = "Q")]
    pub q: Option<LiveAbility>,
    #[serde(rename = "W")]
    pub w: Option<LiveAbility>,
    #[serde(rename = "E")]
    pub e: Option<LiveAbility>,
    #[serde(rename = "R")]
    pub r: Option<LiveAbility>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LiveAbility {
    pub ability_level: u8,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LiveChampionStats {
    pub current_health: f64,
    pub max_health: f64,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LiveFullRunes {
    pub keystone: Option<LiveNamedEntry>,
    pub secondary_rune_tree: Option<LiveNamedEntry>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LivePlayer {
    pub champion_name: String,
    pub raw_champion_name: String,
    pub team: String,
    pub position: String,
    pub level: u8,
    pub is_dead: bool,
    pub respawn_timer: f64,
    pub riot_id: String,
    pub riot_id_game_name: String,
    pub summoner_name: String,
    pub scores: LivePlayerScores,
    pub items: Vec<LiveItem>,
    pub runes: Option<LivePlayerRunes>,
    pub summoner_spells: Option<LiveSummonerSpells>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LivePlayerScores {
    pub kills: u16,
    pub deaths: u16,
    pub assists: u16,
    pub creep_score: u16,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LiveItem {
    #[serde(rename = "itemID")]
    pub item_id: u32,
    pub display_name: String,
    pub count: u32,
    pub price: u32,
    pub slot: u8,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LivePlayerRunes {
    pub keystone: Option<LiveNamedEntry>,
    pub secondary_rune_tree: Option<LiveNamedEntry>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LiveSummonerSpells {
    pub summoner_spell_one: Option<LiveNamedEntry>,
    pub summoner_spell_two: Option<LiveNamedEntry>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LiveNamedEntry {
    pub display_name: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct LiveEventsEnvelope {
    #[serde(rename = "Events")]
    pub events: Vec<LiveEvent>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct LiveEvent {
    #[serde(rename = "EventName")]
    pub event_name: String,
    #[serde(rename = "EventTime")]
    pub event_time: f64,
    #[serde(rename = "KillerName")]
    pub killer_name: String,
    #[serde(rename = "VictimName")]
    pub victim_name: String,
    #[serde(rename = "DragonType")]
    pub dragon_type: String,
    #[serde(rename = "Stolen")]
    pub stolen: String,
    #[serde(rename = "TurretKilled")]
    pub turret_killed: String,
    #[serde(rename = "InhibKilled")]
    pub inhib_killed: String,
    #[serde(rename = "InhibRespawned")]
    pub inhib_respawned: String,
    #[serde(rename = "Result")]
    pub result: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LiveGameData {
    pub game_mode: String,
    pub game_time: f64,
    pub map_number: u16,
    pub map_terrain: String,
}
