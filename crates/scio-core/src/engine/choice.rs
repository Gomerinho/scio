use serde::{Deserialize, Serialize};

use crate::data::types::{GameMap, PatchDatabase};
use crate::state::{AppPhase, AppSnapshot};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BuildPick {
    pub champion_id: u32,
    pub opponent_id: Option<u32>,
    pub aram: bool,
    pub page_id: String,
}

fn picked_page(picks: &[BuildPick], snapshot: &AppSnapshot) -> Option<String> {
    let draft = snapshot.champ_select.as_ref()?;
    let aram = snapshot
        .game_mode
        .is_some_and(|mode| GameMap::from_game_mode(mode) == GameMap::HowlingAbyss);
    let find = |opponent_id: Option<u32>| {
        picks
            .iter()
            .find(|pick| {
                pick.champion_id == draft.local_champion_id
                    && pick.aram == aram
                    && pick.opponent_id == opponent_id
            })
            .map(|pick| pick.page_id.clone())
    };
    draft
        .detected_opponent_id
        .and_then(|id| find(Some(id)))
        .or_else(|| find(None))
}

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
    pub remembered: bool,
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

    pub fn reconcile(
        &mut self,
        previous: AppPhase,
        snapshot: &AppSnapshot,
        picks: &[BuildPick],
    ) -> bool {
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
        if champion != 0 && (self.remembered || self.page_id.is_none()) {
            self.page_id = picked_page(picks, snapshot);
            self.remembered = self.page_id.is_some();
        }
        *self != before
    }
}

#[cfg(test)]
mod tests {
    use super::{BuildChoice, BuildPick};
    use crate::state::{AppPhase, AppSnapshot, ChampSelectState, GameMode};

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
            remembered: false,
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
        assert!(stored.reconcile(AppPhase::ChampSelect, &in_game, &[]));
        assert_eq!(stored.page_id.as_deref(), Some("1-2-3"));
        assert_eq!(stored.target_item_id, None);
    }

    #[test]
    fn page_resets_on_a_new_champ_select_or_another_champion() {
        let mut stored = choice(42);
        assert!(!stored.reconcile(AppPhase::ChampSelect, &champ_select(42), &[]));
        assert!(stored.reconcile(AppPhase::ChampSelect, &champ_select(103), &[]));
        assert_eq!(stored.champion_id, 103);
        assert_eq!(stored.page_id, None);

        let mut rematch = choice(42);
        assert!(rematch.reconcile(AppPhase::Idle, &champ_select(42), &[]));
        assert_eq!(rematch.page_id, None);
    }

    fn pick(opponent_id: Option<u32>, aram: bool, page_id: &str) -> BuildPick {
        BuildPick {
            champion_id: 42,
            opponent_id,
            aram,
            page_id: String::from(page_id),
        }
    }

    #[test]
    fn champions_pick_follows_the_draft_until_another_page_is_chosen() {
        let picks = [
            pick(None, false, "1-2-3"),
            pick(Some(238), false, "4-5-6"),
            pick(None, true, "7-8-9"),
        ];
        let mut stored = BuildChoice::default();
        let mut draft = champ_select(42);
        assert!(stored.reconcile(AppPhase::Idle, &draft, &picks));
        assert_eq!(stored.page_id.as_deref(), Some("1-2-3"));
        assert!(stored.remembered);

        if let Some(cs) = draft.champ_select.as_mut() {
            cs.detected_opponent_id = Some(238);
        }
        assert!(stored.reconcile(AppPhase::ChampSelect, &draft, &picks));
        assert_eq!(stored.page_id.as_deref(), Some("4-5-6"));

        stored = choice(42);
        assert!(!stored.reconcile(AppPhase::ChampSelect, &draft, &picks));
        assert_eq!(stored.page_id.as_deref(), Some("1-2-3"));

        draft.game_mode = Some(GameMode::Aram);
        assert!(stored.reconcile(AppPhase::Idle, &draft, &picks));
        assert_eq!(stored.page_id.as_deref(), Some("7-8-9"));
        assert!(stored.reconcile(AppPhase::ChampSelect, &draft, &[]));
        assert_eq!(stored.page_id, None);
        assert!(!stored.remembered);
    }
}
