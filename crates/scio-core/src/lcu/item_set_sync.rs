use crate::meta::types::LaneRole;
use crate::state::ChampSelectState;

const FULL_ENEMY_TEAM: usize = 5;
const PENDING_PICK: &str = "En attente";

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DraftOverrides {
    pub opponent: Option<String>,
    pub role: Option<LaneRole>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemSetKey {
    pub champion_id: u32,
    pub role: String,
    pub opponent_id: Option<u32>,
    pub overrides: DraftOverrides,
    pub full_enemy_team: Vec<String>,
}

impl ItemSetKey {
    #[must_use]
    pub fn from_draft(cs: &ChampSelectState, overrides: &DraftOverrides) -> Option<Self> {
        if cs.local_champion_id == 0 {
            return None;
        }
        let mut known: Vec<String> = cs
            .enemies
            .iter()
            .filter(|pick| pick.champion != PENDING_PICK)
            .map(|pick| pick.champion.clone())
            .collect();
        if known.len() == FULL_ENEMY_TEAM {
            known.sort();
        } else {
            known.clear();
        }
        Some(Self {
            champion_id: cs.local_champion_id,
            role: cs.assigned_role.clone(),
            opponent_id: cs.detected_opponent_id,
            overrides: overrides.clone(),
            full_enemy_team: known,
        })
    }
}

#[derive(Debug, Default)]
pub struct ItemSetSync {
    attempted: Option<ItemSetKey>,
    in_flight: bool,
}

impl ItemSetSync {
    pub fn claim(&mut self, key: Option<ItemSetKey>) -> Option<ItemSetKey> {
        let key = key?;
        if self.in_flight || self.attempted.as_ref() == Some(&key) {
            return None;
        }
        self.attempted = Some(key.clone());
        self.in_flight = true;
        Some(key)
    }

    pub fn finish(&mut self, imported: bool) {
        self.in_flight = false;
        if !imported {
            self.attempted = None;
        }
    }

    pub fn leave_champ_select(&mut self) {
        self.attempted = None;
    }
}

#[cfg(test)]
mod tests {
    use super::{DraftOverrides, ItemSetKey, ItemSetSync};
    use crate::meta::types::LaneRole;
    use crate::state::{ChampSelectState, DraftPick};

    fn draft(enemies: &[&str]) -> ChampSelectState {
        ChampSelectState {
            local_champion_id: 103,
            assigned_role: String::from("MID"),
            detected_opponent_id: Some(134),
            enemies: enemies
                .iter()
                .map(|name| DraftPick {
                    role: String::from("MID"),
                    champion: String::from(*name),
                    is_local_player: false,
                })
                .collect(),
            ..ChampSelectState::default()
        }
    }

    fn key(cs: &ChampSelectState, overrides: &DraftOverrides) -> Option<ItemSetKey> {
        ItemSetKey::from_draft(cs, overrides)
    }

    fn claim_and_finish(sync: &mut ItemSetSync, key: Option<ItemSetKey>) -> bool {
        let claimed = sync.claim(key).is_some();
        sync.finish(true);
        claimed
    }

    #[test]
    fn claims_once_per_key_and_reclaims_on_meaningful_draft_changes() {
        let none = DraftOverrides::default();
        let full = draft(&["A", "B", "C", "D", "E"]);
        let mut sync = ItemSetSync::default();

        assert!(
            sync.claim(key(&ChampSelectState::default(), &none))
                .is_none()
        );
        assert!(claim_and_finish(&mut sync, key(&draft(&["A", "B"]), &none)));
        assert!(!claim_and_finish(
            &mut sync,
            key(&draft(&["A", "B", "C"]), &none)
        ));
        assert!(claim_and_finish(&mut sync, key(&full, &none)));
        assert!(!claim_and_finish(&mut sync, key(&full, &none)));

        let reordered = draft(&["E", "D", "C", "B", "A"]);
        assert!(!claim_and_finish(&mut sync, key(&reordered, &none)));

        let mut role_changed = full;
        role_changed.assigned_role = String::from("TOP");
        assert!(claim_and_finish(&mut sync, key(&role_changed, &none)));

        let mut opponent_changed = role_changed;
        opponent_changed.detected_opponent_id = Some(61);
        assert!(claim_and_finish(&mut sync, key(&opponent_changed, &none)));

        let overridden = DraftOverrides {
            opponent: Some(String::from("Orianna")),
            role: Some(LaneRole::Top),
        };
        assert!(claim_and_finish(
            &mut sync,
            key(&opponent_changed, &overridden)
        ));

        sync.leave_champ_select();
        assert!(claim_and_finish(
            &mut sync,
            key(&opponent_changed, &overridden)
        ));
    }

    #[test]
    fn in_flight_claim_blocks_until_finished() {
        let cs = draft(&[]);
        let mut sync = ItemSetSync::default();
        assert!(sync.claim(key(&cs, &DraftOverrides::default())).is_some());
        let mut other = cs;
        other.local_champion_id = 134;
        assert!(
            sync.claim(key(&other, &DraftOverrides::default()))
                .is_none()
        );
        sync.finish(true);
        assert!(
            sync.claim(key(&other, &DraftOverrides::default()))
                .is_some()
        );
        sync.finish(false);
        assert!(
            sync.claim(key(&other, &DraftOverrides::default()))
                .is_some()
        );
    }
}
