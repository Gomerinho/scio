mod preview;
mod scenarios;

pub use preview::{OverlayPreview, overlay_preview};

use crate::lcu::collect_valid_perks;
use crate::meta::types::RunePageRecommendation;
use crate::state::{
    AppSnapshot, EnemySpike, EnemySpikeAlert, EnemySpikeEffect, ImportedRunes, ItemSnapshot,
    MockScenarioId,
};

#[derive(Debug, Default)]
pub struct MockEngine {
    snapshot: AppSnapshot,
}

impl MockEngine {
    pub fn load_scenario(&mut self, scenario: MockScenarioId) -> AppSnapshot {
        self.snapshot = match scenario {
            MockScenarioId::Idle => AppSnapshot::default(),
            MockScenarioId::ChampSelectRanked => scenarios::build_champ_select_ranked(),
            MockScenarioId::ChampSelectAram => scenarios::build_champ_select_aram(),
            MockScenarioId::InGameRift => scenarios::build_in_game_rift(),
            MockScenarioId::InGameAram => scenarios::build_in_game_aram(),
            MockScenarioId::InGameMayhem => scenarios::build_in_game_mayhem(),
        };
        self.snapshot.clone()
    }

    pub fn advance_time(&mut self, delta_sec: u32) -> AppSnapshot {
        let Some(in_game) = self.snapshot.in_game.as_mut() else {
            return self.snapshot.clone();
        };

        in_game.game_time_sec = in_game.game_time_sec.saturating_add(delta_sec);
        let passive_gold = delta_sec.saturating_mul(6);
        in_game.current_gold = in_game.current_gold.saturating_add(passive_gold);
        in_game.at_fountain = false;

        for objective in &mut in_game.objectives {
            objective.seconds_until_spawn = objective.seconds_until_spawn.saturating_sub(delta_sec);
            if objective.seconds_until_spawn == 0 {
                objective.status = String::from("Disponible");
            } else if objective.seconds_until_spawn <= 60 {
                objective.status = String::from("Rappel imminent");
            }
        }

        for timer in &mut in_game.active_timers {
            timer.seconds_remaining = timer.seconds_remaining.saturating_sub(delta_sec);
        }
        in_game
            .active_timers
            .retain(|timer| timer.seconds_remaining > 0);
        in_game.spike_alerts.clear();

        if self.snapshot.active_scenario == MockScenarioId::InGameRift
            && in_game.game_time_sec >= 980
            && let Some(kaisa) = in_game
                .players
                .iter_mut()
                .find(|player| player.champion == "Kai'Sa")
            && !kaisa.items.iter().any(|entry| entry.id == 3157)
        {
            kaisa.items.push(ItemSnapshot {
                id: 3157,
                name: String::from("Sablier de Zhonya"),
                total_gold: 3250,
            });
            kaisa.equipped_gold = kaisa.items.iter().map(|entry| entry.total_gold).sum();
            in_game.team_gold_diff = scenarios::compute_team_gold_diff(&in_game.players);
            in_game.spike_alerts.push(EnemySpikeAlert {
                champion: String::from("Kai'Sa"),
                spike: EnemySpike::Item {
                    item_id: 3157,
                    name: String::from("Sablier de Zhonya"),
                    effect: EnemySpikeEffect::Stasis,
                },
                expires_at_sec: in_game.game_time_sec.saturating_add(3),
            });
        }

        self.snapshot.last_event_note = Some(format!(
            "Temps avancé de +{delta_sec}s ({}:{:02})",
            in_game.game_time_sec / 60,
            in_game.game_time_sec % 60
        ));
        self.snapshot.clone()
    }

    pub fn simulate_back(&mut self, gold: u32) -> AppSnapshot {
        let Some(in_game) = self.snapshot.in_game.as_mut() else {
            return self.snapshot.clone();
        };

        in_game.current_gold = gold;
        in_game.at_fountain = true;
        self.snapshot.last_event_note = Some(format!("Back simulé à la fontaine avec {gold}g"));
        self.snapshot.clone()
    }

    pub fn toggle_combat(&mut self) -> AppSnapshot {
        if let Some(in_game) = self.snapshot.in_game.as_mut() {
            in_game.in_combat = !in_game.in_combat;
            self.snapshot.last_event_note = Some(format!(
                "Combat simulé : {}",
                if in_game.in_combat { "oui" } else { "non" }
            ));
        }
        self.snapshot.clone()
    }

    pub fn simulate_rune_import(&mut self, page: Option<&RunePageRecommendation>) -> AppSnapshot {
        let Some(champ_select) = self.snapshot.champ_select.as_mut() else {
            return self.snapshot.clone();
        };

        if let Some(name) = page.map(|p| p.name.trim()).filter(|name| !name.is_empty()) {
            name.clone_into(&mut champ_select.rune_page_name);
        }
        champ_select.runes_imported = true;
        champ_select.imported_runes = Some(ImportedRunes {
            champion_id: champ_select.local_champion_id,
            opponent_id: champ_select.detected_opponent_id,
            page_name: champ_select.rune_page_name.clone(),
            perk_ids: page
                .and_then(|p| collect_valid_perks(p).ok())
                .unwrap_or_default(),
        });
        self.snapshot.last_event_note = Some(format!(
            "Runes importées (simulé) : {}",
            champ_select.rune_page_name
        ));
        self.snapshot.clone()
    }

    pub fn simulate_summoner_spells_import(&mut self, spells: [u32; 2]) -> AppSnapshot {
        let Some(champ_select) = self.snapshot.champ_select.as_mut() else {
            return self.snapshot.clone();
        };

        champ_select.spells = spells;
        self.snapshot.last_event_note = Some(String::from("Sorts importés (simulé)"));
        self.snapshot.clone()
    }

    pub fn simulate_item_set_import(
        &mut self,
        custom_name: Option<&str>,
        page_id: Option<String>,
    ) -> AppSnapshot {
        let Some(champ_select) = self.snapshot.champ_select.as_mut() else {
            return self.snapshot.clone();
        };

        let title = custom_name
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .map_or_else(
                || format!("Scio • {}", champ_select.local_champion),
                str::to_owned,
            );
        champ_select.item_set_name.clone_from(&title);
        champ_select.item_set_imported = true;
        champ_select.item_set_page_id = page_id;
        self.snapshot.last_event_note = Some(format!("Set d'items importé (simulé) : {title}"));
        self.snapshot.clone()
    }

    pub fn simulate_mayhem_reroll(&mut self) -> AppSnapshot {
        let Some(in_game) = self.snapshot.in_game.as_mut() else {
            return self.snapshot.clone();
        };
        let Some(mayhem) = in_game.mayhem.as_mut() else {
            return self.snapshot.clone();
        };

        if mayhem.rerolls_remaining == 0 {
            self.snapshot.last_event_note = Some(String::from("Plus aucun reroll disponible"));
            return self.snapshot.clone();
        }

        mayhem.rerolls_remaining -= 1;
        mayhem.offered_augments = scenarios::reroll_pool(mayhem.rerolls_remaining);
        mayhem.cards = scenarios::mayhem_cards(mayhem.rerolls_remaining);
        self.snapshot.last_event_note = Some(format!(
            "Reroll Mayhem effectué ({} restant)",
            mayhem.rerolls_remaining
        ));
        self.snapshot.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::MockEngine;
    use crate::state::{AppPhase, GameMode, MockScenarioId};

    #[test]
    fn mock_scenarios_cover_all_modes_and_mutations() {
        let mut engine = MockEngine::default();

        let champ = engine.load_scenario(MockScenarioId::ChampSelectRanked);
        assert_eq!(champ.phase, AppPhase::ChampSelect);
        assert_eq!(champ.game_mode, Some(GameMode::RankedSolo));
        let imported = engine.simulate_rune_import(None);
        assert!(imported.champ_select.is_some_and(|cs| cs.runes_imported));

        let rift = engine.load_scenario(MockScenarioId::InGameRift);
        assert_eq!(rift.phase, AppPhase::InGame);
        let initial_diff = rift.in_game.as_ref().map_or(0, |ig| ig.team_gold_diff);
        let later = engine.advance_time(120);
        let later_diff = later.in_game.as_ref().map_or(0, |ig| ig.team_gold_diff);
        assert!(later_diff < initial_diff);
        let backed = engine.simulate_back(2150);
        assert!(
            backed
                .in_game
                .is_some_and(|ig| ig.at_fountain && ig.current_gold == 2150)
        );

        let aram = engine.load_scenario(MockScenarioId::InGameAram);
        assert!(
            aram.in_game
                .and_then(|ig| ig.aram_modifiers)
                .is_some_and(|mods| mods.summoner_haste == 70)
        );

        let mayhem = engine.load_scenario(MockScenarioId::InGameMayhem);
        assert!(
            mayhem
                .in_game
                .and_then(|ig| ig.mayhem)
                .is_some_and(|m| m.offered_augments.len() == 3 && m.rerolls_remaining == 2)
        );
        let rerolled = engine.simulate_mayhem_reroll();
        assert!(
            rerolled
                .in_game
                .and_then(|ig| ig.mayhem)
                .is_some_and(|m| m.rerolls_remaining == 1)
        );
    }
}
