use serde::{Deserialize, Serialize};

use crate::data::types::normalize_lookup;
use crate::meta::types::SkillKey;
use crate::state::SkillRanks;

const MAX_LEVEL: u8 = 18;
const FREE_ULTIMATE_CHAMPIONS: [&str; 4] = ["elise", "nidalee", "karma", "jayce"];
const ATYPICAL_RANK_CHAMPIONS: [&str; 2] = ["jayce", "udyr"];

const fn slot(key: SkillKey) -> usize {
    match key {
        SkillKey::Q => 0,
        SkillKey::W => 1,
        SkillKey::E => 2,
        SkillKey::R => 3,
    }
}

const fn ultimate_cap(level: u8) -> u8 {
    match level {
        0..=5 => 0,
        6..=10 => 1,
        11..=15 => 2,
        _ => 3,
    }
}

fn is_legal(key: SkillKey, ranks: [u8; 4], level: u8) -> bool {
    let current = ranks[slot(key)];
    if key == SkillKey::R {
        current < ultimate_cap(level)
    } else {
        current < 5.min(level.div_ceil(2))
    }
}

#[must_use]
pub fn next_skill(
    champion: &str,
    level: u8,
    ranks: SkillRanks,
    order: &[SkillKey],
    priority: &[SkillKey],
) -> Option<SkillKey> {
    let name = normalize_lookup(champion);
    if name == "aphelios" {
        return None;
    }
    let free_ultimate = u8::from(FREE_ULTIMATE_CHAMPIONS.contains(&name.as_str()));
    let paid = [
        ranks.q,
        ranks.w,
        ranks.e,
        ranks.r.saturating_sub(free_ultimate),
    ];
    let earned = level.min(MAX_LEVEL);
    if earned <= paid.iter().sum::<u8>() {
        return None;
    }
    from_order(order, usize::from(earned), paid).or_else(|| {
        if ATYPICAL_RANK_CHAMPIONS.contains(&name.as_str()) {
            None
        } else {
            from_priority(priority, paid, level)
        }
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillStep {
    pub level: u8,
    pub key: SkillKey,
}

const UPCOMING_STEPS: usize = 7;

const fn bump(ranks: &mut SkillRanks, key: SkillKey) {
    match key {
        SkillKey::Q => ranks.q += 1,
        SkillKey::W => ranks.w += 1,
        SkillKey::E => ranks.e += 1,
        SkillKey::R => ranks.r += 1,
    }
}

#[must_use]
pub fn upcoming_skills(
    champion: &str,
    level: u8,
    ranks: SkillRanks,
    order: &[SkillKey],
    priority: &[SkillKey],
) -> Vec<SkillStep> {
    let mut ranks = ranks;
    let mut steps = Vec::with_capacity(UPCOMING_STEPS);
    for at in level.max(1)..=MAX_LEVEL {
        while steps.len() < UPCOMING_STEPS {
            let Some(key) = next_skill(champion, at, ranks, order, priority) else {
                break;
            };
            bump(&mut ranks, key);
            steps.push(SkillStep { level: at, key });
        }
    }
    steps
}

fn from_order(order: &[SkillKey], earned: usize, paid: [u8; 4]) -> Option<SkillKey> {
    let mut counts = [0_u8; 4];
    order.iter().take(earned).copied().find(|&key| {
        counts[slot(key)] += 1;
        counts[slot(key)] > paid[slot(key)]
    })
}

fn from_priority(priority: &[SkillKey], paid: [u8; 4], level: u8) -> Option<SkillKey> {
    let basics = || priority.iter().copied().filter(|&key| key != SkillKey::R);
    std::iter::once(SkillKey::R)
        .chain(basics().filter(|&key| paid[slot(key)] == 0))
        .chain(basics())
        .find(|&key| is_legal(key, paid, level))
}
