use serde::{Deserialize, Serialize};

use crate::data::types::PatchDatabase;
use crate::state::{AppPhase, AppSnapshot};

#[derive(Debug, Clone, Copy, Default)]
pub struct BuildSelection<'a> {
    pub page_id: Option<&'a str>,
    pub target_item_id: Option<u32>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct BuildChoice {
    pub champion_id: u32,
    pub page_id: Option<String>,
    pub target_item_id: Option<u32>,
}

impl BuildChoice {
    #[must_use]
    pub fn selection(&self, champion_id: u32) -> BuildSelection<'_> {
        if self.champion_id == champion_id {
            BuildSelection {
                page_id: self.page_id.as_deref(),
                target_item_id: self.target_item_id,
            }
        } else {
            BuildSelection::default()
        }
    }

    #[must_use]
    pub fn for_match(self, snapshot: &AppSnapshot, db: &PatchDatabase) -> Self {
        let champion_id = snapshot
            .in_game
            .as_ref()
            .filter(|_| snapshot.phase == AppPhase::InGame)
            .and_then(|game| db.champion_by_name(&game.active_champion))
            .map_or(self.champion_id, |champ| champ.id);
        Self {
            champion_id,
            ..self
        }
    }

    pub fn reconcile(&mut self, previous: AppPhase, snapshot: &AppSnapshot) -> bool {
        let before = self.clone();
        let entered = |phase: AppPhase| previous != phase && snapshot.phase == phase;
        if entered(AppPhase::ChampSelect) {
            *self = Self::default();
        }
        if entered(AppPhase::InGame) {
            self.target_item_id = None;
        }
        let champion = snapshot
            .champ_select
            .as_ref()
            .filter(|_| snapshot.phase == AppPhase::ChampSelect)
            .map_or(0, |cs| cs.local_champion_id);
        if champion != 0 && champion != self.champion_id {
            *self = Self {
                champion_id: champion,
                ..Self::default()
            };
        }
        *self != before
    }
}

#[cfg(test)]
mod tests {
    use super::BuildChoice;
    use crate::state::{AppPhase, AppSnapshot, ChampSelectState};

    fn champ_select(champion_id: u32) -> AppSnapshot {
        AppSnapshot {
            phase: AppPhase::ChampSelect,
            champ_select: Some(ChampSelectState {
                local_champion: String::new(),
                local_champion_id: champion_id,
                assigned_role: String::new(),
                detected_opponent: String::new(),
                detected_opponent_id: None,
                rune_page_name: String::new(),
                runes_imported: false,
                item_set_name: String::new(),
                item_set_imported: false,
                allies: Vec::new(),
                enemies: Vec::new(),
                bans: Vec::new(),
                ..ChampSelectState::default()
            }),
            ..AppSnapshot::default()
        }
    }

    fn choice(champion_id: u32) -> BuildChoice {
        BuildChoice {
            champion_id,
            page_id: Some(String::from("1-2-3")),
            target_item_id: Some(3031),
        }
    }

    #[test]
    fn selection_ignores_a_choice_made_for_another_champion() {
        let stored = choice(42);
        assert_eq!(stored.selection(42).page_id, Some("1-2-3"));
        assert_eq!(stored.selection(103).page_id, None);
        assert_eq!(stored.selection(103).target_item_id, None);
    }

    #[test]
    fn target_resets_on_phase_entry_but_page_survives_into_the_game() {
        let mut stored = choice(42);
        let in_game = AppSnapshot {
            phase: AppPhase::InGame,
            ..AppSnapshot::default()
        };
        assert!(stored.reconcile(AppPhase::ChampSelect, &in_game));
        assert_eq!(stored.page_id.as_deref(), Some("1-2-3"));
        assert_eq!(stored.target_item_id, None);
    }

    #[test]
    fn page_resets_on_a_new_champ_select_or_another_champion() {
        let mut stored = choice(42);
        assert!(!stored.reconcile(AppPhase::ChampSelect, &champ_select(42)));
        assert!(stored.reconcile(AppPhase::ChampSelect, &champ_select(103)));
        assert_eq!(stored.champion_id, 103);
        assert_eq!(stored.page_id, None);

        let mut rematch = choice(42);
        assert!(rematch.reconcile(AppPhase::Idle, &champ_select(42)));
        assert_eq!(rematch.page_id, None);
    }
}
