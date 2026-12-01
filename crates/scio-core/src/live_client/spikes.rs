use std::collections::{BTreeMap, BTreeSet};

use crate::data::types::{FunctionalTag, ItemTier, PatchDatabase};
use crate::state::{EnemySpike, EnemySpikeAlert, EnemySpikeEffect, PlayerSnapshot};

const LEVEL_SPIKES: [u8; 3] = [6, 11, 16];
const CLEANSE_ITEM_IDS: [u32; 2] = [3139, 3140];
const ALERT_DURATION_SEC: u32 = 3;
const MAX_ALERTS: usize = 3;

#[derive(Debug)]
struct SeenPlayer {
    champion: String,
    level: u8,
    item_ids: BTreeSet<u32>,
}

#[derive(Debug, Default)]
pub struct SpikeTracker {
    prev_game_time_sec: Option<u32>,
    seen: BTreeMap<usize, SeenPlayer>,
    alerts: Vec<EnemySpikeAlert>,
}

impl SpikeTracker {
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    pub fn update(
        &mut self,
        game_time_sec: u32,
        players: &[PlayerSnapshot],
        ally_team: &str,
        db: Option<&PatchDatabase>,
    ) -> Vec<EnemySpikeAlert> {
        if self
            .prev_game_time_sec
            .is_some_and(|prev| game_time_sec < prev)
        {
            self.reset();
        }
        self.prev_game_time_sec = Some(game_time_sec);

        let mut fresh = Vec::new();
        for (idx, player) in players.iter().enumerate() {
            if player.team.eq_ignore_ascii_case(ally_team) {
                continue;
            }
            match self.seen.get_mut(&idx) {
                Some(seen) if seen.champion == player.champion => {
                    fresh.extend(scan_player(seen, player, game_time_sec, db));
                }
                _ => {
                    let _ = self.seen.insert(idx, baseline(player));
                }
            }
        }
        self.alerts
            .retain(|alert| alert.expires_at_sec > game_time_sec);
        fresh.append(&mut self.alerts);
        fresh.truncate(MAX_ALERTS);
        self.alerts.clone_from(&fresh);
        fresh
    }
}

fn baseline(player: &PlayerSnapshot) -> SeenPlayer {
    SeenPlayer {
        champion: player.champion.clone(),
        level: player.level,
        item_ids: player.items.iter().map(|item| item.id).collect(),
    }
}

fn scan_player(
    seen: &mut SeenPlayer,
    player: &PlayerSnapshot,
    game_time_sec: u32,
    db: Option<&PatchDatabase>,
) -> Vec<EnemySpikeAlert> {
    let mut spikes = Vec::new();
    if let Some(level) = LEVEL_SPIKES
        .into_iter()
        .rfind(|&level| seen.level < level && level <= player.level)
    {
        spikes.push(EnemySpike::Level { level });
    }
    seen.level = seen.level.max(player.level);
    for item in &player.items {
        if seen.item_ids.contains(&item.id) {
            continue;
        }
        if let Some(effect) = item_effect(item.id, &seen.item_ids, db) {
            spikes.push(EnemySpike::Item {
                item_id: item.id,
                name: item.name.clone(),
                effect,
            });
        }
        let _ = seen.item_ids.insert(item.id);
    }
    spikes
        .into_iter()
        .map(|spike| EnemySpikeAlert {
            champion: player.champion.clone(),
            spike,
            expires_at_sec: game_time_sec.saturating_add(ALERT_DURATION_SEC),
        })
        .collect()
}

fn utility_effect(item_id: u32, db: Option<&PatchDatabase>) -> Option<EnemySpikeEffect> {
    if CLEANSE_ITEM_IDS.contains(&item_id) {
        return Some(EnemySpikeEffect::Cleanse);
    }
    let tags = &db?.item(item_id)?.tags;
    if tags.contains(&FunctionalTag::Stasis) {
        Some(EnemySpikeEffect::Stasis)
    } else if tags.contains(&FunctionalTag::AntiHeal) {
        Some(EnemySpikeEffect::AntiHeal)
    } else {
        None
    }
}

fn item_effect(
    item_id: u32,
    seen_ids: &BTreeSet<u32>,
    db: Option<&PatchDatabase>,
) -> Option<EnemySpikeEffect> {
    utility_effect(item_id, db)
        .filter(|&effect| {
            !seen_ids
                .iter()
                .any(|&id| utility_effect(id, db) == Some(effect))
        })
        .or_else(|| {
            (db?.item(item_id)?.tier == ItemTier::Legendary).then_some(EnemySpikeEffect::Legendary)
        })
}
