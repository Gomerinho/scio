use std::fmt;

use serde::{Deserialize, Serialize};

use crate::config::OverlayWidget;
use crate::data::types::AugmentPool;
use crate::error::CoreError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AppPhase {
    Idle,
    Client,
    ChampSelect,
    InGame,
}

impl AppPhase {
    #[must_use]
    pub const fn allows_update(self) -> bool {
        matches!(self, Self::Idle | Self::Client)
    }
}

impl fmt::Display for AppPhase {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let label = match self {
            Self::Idle => "Idle",
            Self::Client => "Client",
            Self::ChampSelect => "ChampSelect",
            Self::InGame => "InGame",
        };
        f.write_str(label)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum GameMode {
    RankedSolo,
    RankedFlex,
    NormalDraft,
    Aram,
    AramMayhem,
}

impl GameMode {
    #[must_use]
    pub const fn augment_pool(self) -> Option<AugmentPool> {
        match self {
            Self::AramMayhem => Some(AugmentPool::Mayhem),
            Self::RankedSolo | Self::RankedFlex | Self::NormalDraft | Self::Aram => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum OverlayInteractionMode {
    #[default]
    Locked,
    Interactive,
    Edit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum OverlayVisibilityState {
    Visible,
    Preview,
    #[default]
    Hidden,
    WaitingForGameFocus,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OverlayStatus {
    pub visibility: OverlayVisibilityState,
    pub mode: OverlayInteractionMode,
    pub hotkey_error: Option<String>,
    pub hovered_widget: Option<OverlayWidget>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MockScenarioId {
    Idle,
    ChampSelectRanked,
    ChampSelectAram,
    InGameRift,
    InGameAram,
    InGameMayhem,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DraftPick {
    pub role: String,
    pub champion: String,
    pub is_local_player: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportedRunes {
    pub champion_id: u32,
    pub opponent_id: Option<u32>,
    pub page_name: String,
    pub perk_ids: Vec<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChampSelectState {
    pub local_champion: String,
    #[serde(default)]
    pub local_champion_id: u32,
    pub assigned_role: String,
    pub detected_opponent: String,
    #[serde(default)]
    pub detected_opponent_id: Option<u32>,
    pub rune_page_name: String,
    pub runes_imported: bool,
    #[serde(default)]
    pub item_set_name: String,
    #[serde(default)]
    pub item_set_imported: bool,
    #[serde(default)]
    pub item_set_page_id: Option<String>,
    pub allies: Vec<DraftPick>,
    pub enemies: Vec<DraftPick>,
    pub bans: Vec<String>,
    #[serde(default)]
    pub bench: Vec<u32>,
    #[serde(default)]
    pub spells: [u32; 2],
    #[serde(default)]
    pub launch_imminent: bool,
    #[serde(default)]
    pub imported_runes: Option<ImportedRunes>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemSnapshot {
    pub id: u32,
    pub name: String,
    pub total_gold: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerSnapshot {
    pub champion: String,
    pub team: String,
    pub role: String,
    pub level: u8,
    pub kills: u16,
    pub deaths: u16,
    pub assists: u16,
    pub creep_score: u16,
    pub summoners: [String; 2],
    pub items: Vec<ItemSnapshot>,
    pub equipped_gold: u32,
    pub is_local_player: bool,
    #[serde(default)]
    pub keystone_rune: Option<String>,
    #[serde(default)]
    pub secondary_rune_tree: Option<String>,
    #[serde(default)]
    pub is_dead: bool,
    #[serde(default)]
    pub respawn_timer_sec: u16,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MatchEventsSummary {
    pub ally_kills: u16,
    pub enemy_kills: u16,
    pub ally_turrets_destroyed: u8,
    pub enemy_turrets_destroyed: u8,
    pub ally_dragons: u8,
    pub enemy_dragons: u8,
    pub dragon_soul: Option<String>,
    pub voidgrubs_killed: u8,
    pub herald_killed: bool,
    pub barons_killed: u8,
    pub last_event: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TimelineEventKind {
    Objective,
    Kill,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TimelineEvent {
    pub sec: u32,
    pub kind: TimelineEventKind,
    pub label: String,
    pub ally: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ObjectiveTimerSnapshot {
    pub name: String,
    pub seconds_until_spawn: u32,
    pub status: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AramModifiersSnapshot {
    pub dmg_dealt: f32,
    pub dmg_taken: f32,
    pub healing: f32,
    pub shielding: f32,
    pub ability_haste: i16,
    pub summoner_haste: u16,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MayhemAugmentSnapshot {
    pub id: String,
    pub name: String,
    pub tier: String,
    pub summary: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OfferedCard {
    pub center_permille: u16,
    pub width_permille: u16,
    pub reroll_available: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MayhemStateSnapshot {
    pub picked_augments: Vec<MayhemAugmentSnapshot>,
    pub offered_augments: Vec<MayhemAugmentSnapshot>,
    pub rerolls_remaining: u8,
    #[serde(default)]
    pub cards: Vec<OfferedCard>,
    #[serde(default)]
    pub detection_note: Option<String>,
}

impl MayhemStateSnapshot {
    #[must_use]
    pub fn available_rerolls(&self) -> Vec<bool> {
        self.cards
            .iter()
            .map(|card| card.reroll_available)
            .collect()
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillRanks {
    pub q: u8,
    pub w: u8,
    pub e: u8,
    pub r: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ActiveTimerKind {
    Inhibitor,
    Baron,
    Elder,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActiveTimerSnapshot {
    pub kind: ActiveTimerKind,
    pub label: String,
    pub favors_ally: bool,
    pub seconds_remaining: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum EnemySpikeEffect {
    Legendary,
    Stasis,
    Cleanse,
    AntiHeal,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum EnemySpike {
    Level {
        level: u8,
    },
    Item {
        item_id: u32,
        name: String,
        effect: EnemySpikeEffect,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EnemySpikeAlert {
    pub champion: String,
    pub spike: EnemySpike,
    pub expires_at_sec: u32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChampionStatsSnapshot {
    pub attack_damage: f32,
    pub ability_power: f32,
    pub attack_speed: f32,
    pub crit_chance: f32,
    pub crit_damage: f32,
    pub ability_haste: f32,
    pub max_health: f32,
    pub armor: f32,
    pub magic_resist: f32,
    pub lethality: f32,
    pub armor_pen_pct: f32,
    pub magic_pen_flat: f32,
    pub magic_pen_pct: f32,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InGameState {
    pub game_time_sec: u32,
    pub active_champion: String,
    pub current_gold: u32,
    pub free_item_slots: u8,
    pub at_fountain: bool,
    #[serde(default)]
    pub in_combat: bool,
    #[serde(default)]
    pub is_dead: bool,
    pub team_gold_diff: i32,
    pub players: Vec<PlayerSnapshot>,
    pub objectives: Vec<ObjectiveTimerSnapshot>,
    #[serde(default)]
    pub events_summary: MatchEventsSummary,
    pub aram_modifiers: Option<AramModifiersSnapshot>,
    pub mayhem: Option<MayhemStateSnapshot>,
    #[serde(default)]
    pub skill_ranks: Option<SkillRanks>,
    #[serde(default)]
    pub rune_perk_ids: Vec<u32>,
    #[serde(default)]
    pub active_timers: Vec<ActiveTimerSnapshot>,
    #[serde(default)]
    pub spike_alerts: Vec<EnemySpikeAlert>,
    #[serde(skip)]
    pub timeline: Vec<TimelineEvent>,
    pub champion_stats: Option<ChampionStatsSnapshot>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSnapshot {
    pub phase: AppPhase,
    pub game_mode: Option<GameMode>,
    pub active_scenario: MockScenarioId,
    pub is_mock: bool,
    pub champ_select: Option<ChampSelectState>,
    pub in_game: Option<InGameState>,
    pub last_event_note: Option<String>,
}

impl Default for AppSnapshot {
    fn default() -> Self {
        Self {
            phase: AppPhase::Idle,
            game_mode: None,
            active_scenario: MockScenarioId::Idle,
            is_mock: true,
            champ_select: None,
            in_game: None,
            last_event_note: Some(String::from("En attente du client League of Legends")),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct StateMachine {
    snapshot: AppSnapshot,
}

impl StateMachine {
    #[must_use]
    pub const fn snapshot(&self) -> &AppSnapshot {
        &self.snapshot
    }

    #[must_use]
    pub const fn can_transition(from: AppPhase, to: AppPhase) -> bool {
        !matches!((from, to), (AppPhase::InGame, AppPhase::ChampSelect))
    }

    pub fn transition_to(&mut self, next: AppSnapshot) -> Result<&AppSnapshot, CoreError> {
        let from = self.snapshot.phase;
        let to = next.phase;
        if !Self::can_transition(from, to) {
            return Err(CoreError::InvalidTransition {
                from: from.to_string(),
                to: to.to_string(),
            });
        }
        self.snapshot = next;
        Ok(&self.snapshot)
    }

    pub fn reset_to_idle(&mut self) -> &AppSnapshot {
        self.snapshot = AppSnapshot::default();
        &self.snapshot
    }
}

#[cfg(test)]
mod tests {
    use super::{AppPhase, AppSnapshot, StateMachine};
    use crate::error::CoreError;

    #[test]
    fn state_machine_enforces_lifecycle_transitions() -> Result<(), CoreError> {
        let mut sm = StateMachine::default();
        assert_eq!(sm.snapshot().phase, AppPhase::Idle);

        for phase in [
            AppPhase::Client,
            AppPhase::ChampSelect,
            AppPhase::InGame,
            AppPhase::Client,
            AppPhase::Idle,
        ] {
            let next = AppSnapshot {
                phase,
                ..AppSnapshot::default()
            };
            let updated = sm.transition_to(next)?;
            assert_eq!(updated.phase, phase);
        }

        let _ = sm.transition_to(AppSnapshot {
            phase: AppPhase::InGame,
            ..AppSnapshot::default()
        })?;
        let invalid = sm.transition_to(AppSnapshot {
            phase: AppPhase::ChampSelect,
            ..AppSnapshot::default()
        });
        assert!(matches!(invalid, Err(CoreError::InvalidTransition { .. })));
        Ok(())
    }

    #[test]
    fn update_is_deferred_during_champ_select_and_game() {
        assert!(AppPhase::Idle.allows_update());
        assert!(AppPhase::Client.allows_update());
        assert!(!AppPhase::ChampSelect.allows_update());
        assert!(!AppPhase::InGame.allows_update());
    }
}
