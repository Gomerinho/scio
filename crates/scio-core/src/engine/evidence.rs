use std::collections::{BTreeMap, BTreeSet};

use crate::data::types::{ExclusivityGroup, ItemTier, NormalizedStats, PatchDatabase};
use crate::meta::types::{
    ItemSlot, MetaBuildData, MetaSource, SlotItemStat, bayesian_smooth_win_rate, count_to_f32,
};
use crate::state::MayhemAugmentSnapshot;

const MIN_TRUSTED_POOL: usize = 6;
const MIN_POOL_PICK_RATE: f32 = 0.01;
const MIN_POOL_GAMES: u32 = 20;
const ITEM_PRIOR_GAMES: f32 = 600.0;
const MAX_PATH_WEIGHT: f32 = 0.5;
const PATH_PRIOR_GAMES: f32 = 300.0;
const ITEM_SLOTS: [ItemSlot; 5] = [
    ItemSlot::Slot1,
    ItemSlot::Slot2,
    ItemSlot::Slot3,
    ItemSlot::Slot4,
    ItemSlot::Slot5,
];

pub type StatAxes = [f32; 9];
const CRIT: usize = 3;
const DURABILITY: usize = 4;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ItemEvidence {
    pub popularity: f32,
    pub win_rate_score: f32,
    pub pick_rate: f32,
    pub win_rate: Option<f32>,
}

impl ItemEvidence {
    #[must_use]
    pub fn score(&self) -> f32 {
        self.popularity.mul_add(0.55, self.win_rate_score * 0.45)
    }
}

#[must_use]
pub fn champion_item_pool(meta: &MetaBuildData) -> Option<BTreeSet<u32>> {
    if matches!(
        meta.source,
        MetaSource::LocalPreset | MetaSource::LcuFallback
    ) {
        return None;
    }
    let mut totals: BTreeMap<u32, (f32, u32)> = BTreeMap::new();
    for stat in meta.slot_priors.values().flatten() {
        let entry = totals.entry(stat.item_id).or_default();
        entry.0 += stat.pick_rate;
        entry.1 = entry.1.saturating_add(stat.games);
    }
    let pool: BTreeSet<u32> = totals
        .into_iter()
        .filter(|&(_, (pick, games))| pick >= MIN_POOL_PICK_RATE && games >= MIN_POOL_GAMES)
        .map(|(id, _)| id)
        .chain(meta.core_items.iter().copied())
        .chain(
            meta.build_variants
                .iter()
                .flat_map(|v| v.core_items.iter().chain(&v.boots_items))
                .copied(),
        )
        .collect();
    (pool.len() >= MIN_TRUSTED_POOL).then_some(pool)
}

#[must_use]
pub fn weigh_candidates(
    meta: &MetaBuildData,
    db: &PatchDatabase,
    owned_ids: &[u32],
    candidates: &BTreeSet<u32>,
    slot: ItemSlot,
) -> BTreeMap<u32, ItemEvidence> {
    let stat_slot = quest_shifted_slot(meta, db, slot);
    let shares: BTreeMap<u32, f32> = candidates
        .iter()
        .map(|&id| (id, pick_share(meta, stat_slot, id)))
        .collect();
    let paths = path_shares(meta, db, owned_ids, candidates, slot);
    let share_total: f32 = shares.values().sum::<f32>().max(0.001);
    let path_total: f32 = paths.values().sum();
    let path_weight = MAX_PATH_WEIGHT * path_total / (path_total + PATH_PRIOR_GAMES);
    let demand: BTreeMap<u32, f32> = shares
        .iter()
        .map(|(&id, share)| {
            let path = paths.get(&id).copied().unwrap_or(0.0) / path_total.max(0.001);
            let blended = path_weight.mul_add(path, (1.0 - path_weight) * share / share_total);
            (id, blended)
        })
        .collect();
    let peak = demand.values().copied().fold(0.001_f32, f32::max);

    demand
        .into_iter()
        .map(|(id, value)| {
            let delta = win_rate_delta(meta, stat_slot, id);
            let evidence = ItemEvidence {
                popularity: (value / peak).sqrt(),
                win_rate_score: delta.mul_add(10.0, 0.5).clamp(0.25, 0.75),
                pick_rate: shares.get(&id).copied().unwrap_or(0.0).min(1.0),
                win_rate: pooled_win_rate(meta, stat_slot, id),
            };
            (id, evidence)
        })
        .collect()
}

fn quest_shifted_slot(meta: &MetaBuildData, db: &PatchDatabase, slot: ItemSlot) -> ItemSlot {
    let quest_share: f32 = meta
        .slot_priors
        .get(&ItemSlot::Slot1)
        .into_iter()
        .flatten()
        .filter(|s| {
            db.item(s.item_id)
                .is_some_and(|e| e.exclusivity.contains(&ExclusivityGroup::Support))
        })
        .map(|s| s.pick_rate)
        .sum();
    match slot {
        ItemSlot::Slot1 if quest_share >= 0.5 => ItemSlot::Slot2,
        ItemSlot::Slot2 if quest_share >= 0.5 => ItemSlot::Slot3,
        other => other,
    }
}

pub(crate) const fn stacked_source(item_id: u32) -> u32 {
    match item_id {
        3040 => 3003,
        3042 => 3004,
        3121 => 3119,
        other => other,
    }
}

fn slot_relevance(target: ItemSlot, observed: ItemSlot) -> f32 {
    match (target, observed) {
        (a, b) if a == b => 1.0,
        (ItemSlot::Slot2, ItemSlot::Slot3) => 0.3,
        (ItemSlot::Slot3, ItemSlot::Slot2 | ItemSlot::Slot4 | ItemSlot::Slot5)
        | (ItemSlot::Slot4 | ItemSlot::Slot5, ItemSlot::Slot4 | ItemSlot::Slot5) => 1.0,
        (ItemSlot::Slot4 | ItemSlot::Slot5, ItemSlot::Slot3) => 0.75,
        (ItemSlot::Slot4 | ItemSlot::Slot5, ItemSlot::Slot2) => 0.35,
        _ => 0.0,
    }
}

fn relevant_stats(
    meta: &MetaBuildData,
    target: ItemSlot,
    item_id: u32,
) -> impl Iterator<Item = (f32, &SlotItemStat, &[SlotItemStat])> {
    meta.slot_priors.iter().filter_map(move |(&slot, list)| {
        let weight = slot_relevance(target, slot);
        let stat = list.iter().find(|s| s.item_id == item_id)?;
        (weight > 0.0).then_some((weight, stat, list.as_slice()))
    })
}

fn pick_share(meta: &MetaBuildData, slot: ItemSlot, item_id: u32) -> f32 {
    relevant_stats(meta, slot, item_id)
        .map(|(weight, stat, _)| weight * stat.pick_rate)
        .sum()
}

fn slot_mean_win_rate(list: &[SlotItemStat]) -> f32 {
    let games: f32 = list.iter().map(|s| count_to_f32(s.games)).sum();
    let wins: f32 = list
        .iter()
        .map(|s| s.raw_win_rate * count_to_f32(s.games))
        .sum();
    if games > 0.0 { wins / games } else { 0.5 }
}

fn win_rate_delta(meta: &MetaBuildData, slot: ItemSlot, item_id: u32) -> f32 {
    let (gain, games) = relevant_stats(meta, slot, item_id).fold(
        (0.0_f32, 0.0_f32),
        |(gain, total), (weight, stat, list)| {
            let games = weight * count_to_f32(stat.games);
            let delta = stat.raw_win_rate - slot_mean_win_rate(list);
            (games.mul_add(delta, gain), total + games)
        },
    );
    gain / (games + ITEM_PRIOR_GAMES)
}

fn pooled_win_rate(meta: &MetaBuildData, slot: ItemSlot, item_id: u32) -> Option<f32> {
    let pooled = ITEM_SLOTS
        .into_iter()
        .chain([ItemSlot::Boots])
        .filter(|&s| slot_relevance(slot, s) > 0.0)
        .filter_map(|s| meta.slot_priors.get(&s))
        .flatten()
        .filter(|s| s.item_id == item_id)
        .fold((0.0_f32, 0_u32), |(wins, games), stat| {
            (
                stat.raw_win_rate.mul_add(count_to_f32(stat.games), wins),
                games.saturating_add(stat.games),
            )
        });
    (pooled.1 > 0).then(|| {
        bayesian_smooth_win_rate(
            pooled.0 / count_to_f32(pooled.1),
            pooled.1,
            meta.baseline_win_rate,
            ITEM_PRIOR_GAMES,
        )
    })
}

fn path_shares(
    meta: &MetaBuildData,
    db: &PatchDatabase,
    owned_ids: &[u32],
    candidates: &BTreeSet<u32>,
    slot: ItemSlot,
) -> BTreeMap<u32, f32> {
    let mut shares = BTreeMap::new();
    if matches!(slot, ItemSlot::Boots | ItemSlot::Slot4 | ItemSlot::Slot5) {
        return shares;
    }
    let is_legendary = |id: u32| db.item(id).is_some_and(|e| e.tier == ItemTier::Legendary);
    let owned: BTreeSet<u32> = owned_ids
        .iter()
        .map(|&id| stacked_source(id))
        .filter(|&id| is_legendary(id))
        .collect();
    for path in &meta.core_paths {
        let items: Vec<u32> = path
            .items
            .iter()
            .map(|&id| stacked_source(id))
            .filter(|&id| is_legendary(id))
            .collect();
        let Some(next) = items.iter().position(|id| !owned.contains(id)) else {
            continue;
        };
        let overlap = items.iter().filter(|id| owned.contains(id)).count();
        let Some(&next_id) = items.get(next).filter(|id| candidates.contains(id)) else {
            continue;
        };
        let coverage = if owned.is_empty() {
            1.0
        } else {
            len_to_f32(overlap) / len_to_f32(owned.len())
        };
        let order = if overlap == next { 1.0 } else { 0.25 };
        let weight = count_to_f32(path.games) * coverage * coverage * order;
        *shares.entry(next_id).or_insert(0.0) += weight;
    }
    shares.retain(|_, weight| *weight > 0.0);
    shares
}

#[must_use]
pub fn stat_axes(s: &NormalizedStats) -> StatAxes {
    [
        s.ap.mul_add(
            20.0,
            s.magic_pen_flat.mul_add(46.0, s.magic_pen_pct * 4600.0),
        ),
        s.ad.mul_add(35.0, s.lethality.mul_add(30.0, s.armor_pen_pct * 4600.0)),
        s.attack_speed * 2500.0,
        s.crit_chance * 4000.0,
        s.hp.mul_add(2.67, (s.armor + s.mr) * 20.0),
        s.ability_haste * 50.0,
        s.mana.mul_add(1.0, s.mana_regen_pct * 400.0),
        s.heal_shield_power * 6000.0,
        s.lifesteal.mul_add(5400.0, s.omnivamp * 6600.0),
    ]
}

#[must_use]
pub fn owned_axes(db: &PatchDatabase, owned_ids: &[u32]) -> (StatAxes, usize) {
    let mut axes = StatAxes::default();
    let mut count = 0_usize;
    for entry in owned_ids
        .iter()
        .filter_map(|&id| db.item(id))
        .filter(|e| e.tier == ItemTier::Legendary)
    {
        count += 1;
        for (total, value) in axes.iter_mut().zip(stat_axes(&entry.stats)) {
            *total += value;
        }
    }
    (axes, count)
}

#[must_use]
pub fn champion_axes(
    meta: &MetaBuildData,
    db: &PatchDatabase,
    owned_profile: (&StatAxes, usize),
) -> StatAxes {
    let (owned, count) = owned_profile;
    let mut weights: BTreeMap<u32, f32> = BTreeMap::new();
    for slot in ITEM_SLOTS {
        for stat in meta.slot_priors.get(&slot).into_iter().flatten() {
            *weights.entry(stat.item_id).or_insert(0.0) += stat.pick_rate;
        }
    }
    for id in &meta.core_items {
        *weights.entry(*id).or_insert(0.0) += 0.2;
    }
    let mut meta_axes = StatAxes::default();
    for (id, weight) in weights {
        if let Some(entry) = db.item(id).filter(|e| e.tier == ItemTier::Legendary) {
            for (total, value) in meta_axes.iter_mut().zip(stat_axes(&entry.stats)) {
                *total = weight.mul_add(value, *total);
            }
        }
    }
    if count == 0 {
        return meta_axes;
    }
    let meta_unit = normalize_axes(&meta_axes);
    let owned_unit = normalize_axes(owned);
    if norm_slice(&meta_unit) <= 0.0 {
        return *owned;
    }
    let owned_weight = len_to_f32(count) / (len_to_f32(count) + 1.5);
    let mut blended = StatAxes::default();
    for (idx, total) in blended.iter_mut().enumerate() {
        *total = owned_weight.mul_add(owned_unit[idx], (1.0 - owned_weight) * meta_unit[idx]);
    }
    blended
}

fn norm_slice(values: &[f32]) -> f32 {
    values.iter().map(|v| v * v).sum::<f32>().sqrt()
}

fn normalize_axes(axes: &StatAxes) -> StatAxes {
    let norm = norm_slice(axes);
    if norm <= 0.0 {
        return StatAxes::default();
    }
    let mut out = StatAxes::default();
    for (dst, &src) in out.iter_mut().zip(axes) {
        *dst = src / norm;
    }
    out
}

fn cosine_fit(a: &[f32], b: &[f32]) -> Option<f32> {
    let scale = norm_slice(a) * norm_slice(b);
    if scale <= 0.0 {
        return None;
    }
    let dot: f32 = a.iter().zip(b).map(|(x, y)| x * y).sum();
    Some((dot / scale).clamp(0.0, 1.0))
}

#[must_use]
pub fn kit_fit(profile: &StatAxes, item: &StatAxes) -> f32 {
    cosine_fit(profile, item).unwrap_or(1.0)
}

#[must_use]
pub fn offense_fit(owned: &StatAxes, item: &StatAxes) -> Option<f32> {
    cosine_fit(&owned[..4], &item[..4])
}

#[must_use]
pub fn crit_share(profile: &StatAxes) -> f32 {
    let total: f32 = profile.iter().sum();
    if total > 0.0 {
        profile[CRIT] / total
    } else {
        0.0
    }
}

#[must_use]
pub fn durability_share(profile: &StatAxes) -> f32 {
    let total: f32 = profile.iter().sum();
    if total > 0.0 {
        profile[DURABILITY] / total
    } else {
        0.0
    }
}

const AUGMENT_TERMS: [&[&str]; 9] = [
    &[
        "puissance",
        "dégâts magiques",
        "pénétration magique",
        "brûl",
    ],
    &["dégâts d'attaque", "létalité", "pénétration d'armure"],
    &["vitesse d'attaque", "à l'impact", "vos attaques"],
    &["critique"],
    &["pv max", "pv supp", "armure", "résistance magique"],
    &["accélération de compétence"],
    &["mana"],
    &["soins et boucliers", "vos soins", "vos boucliers"],
    &["vol de vie", "omnivampirisme"],
];

#[must_use]
pub fn augment_axes(picked: &[MayhemAugmentSnapshot]) -> StatAxes {
    let mut axes = StatAxes::default();
    for augment in picked {
        let text = augment.summary.to_lowercase();
        for (axis, terms) in axes.iter_mut().zip(AUGMENT_TERMS) {
            if terms.iter().any(|term| text.contains(term)) {
                *axis += 1.0;
            }
        }
    }
    axes
}

#[must_use]
pub fn augment_synergy(augments: &StatAxes, item: &StatAxes) -> f32 {
    if augments.iter().all(|v| *v <= 0.0) {
        return 0.0;
    }
    kit_fit(augments, item)
}

fn len_to_f32(len: usize) -> f32 {
    f32::from(u16::try_from(len).unwrap_or(u16::MAX))
}
