use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::data::types::{ExclusivityGroup, ItemEntry, ItemTier, PatchDatabase};
use crate::engine::components::consume_one;
use crate::engine::evidence::{
    ItemEvidence, champion_item_pool, kit_fit, stat_axes, weigh_candidates,
};
use crate::engine::items::{
    ChampionIdentity, ItemizationContext, SOLID_POPULARITY, ScorePoolParams,
    ScoredItemRecommendation, build_context, collect_legendary_candidates,
    count_completed_legendaries, popularity_label, resolve_identity, score_candidate,
};
use crate::meta::types::ItemSlot;

const STACKED_ITEMS: [u32; 6] = [3032, 3041, 3084, 6657, 6697, 126_697];
const MIN_SWAP_GAIN: f32 = 0.25;
const MIN_TARGET_PICK_RATE: f32 = 0.05;
const RARELY_PLAYED: f32 = 0.01;
const MIN_NAME_KEY_LENGTH: usize = 5;
const MIN_BUILD_FIT: f32 = 0.5;
const MIN_RECOGNIZED_ITEMS: usize = 3;
const MIN_LEGENDARIES_BEFORE_STARTER_SALE: usize = 2;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SellReplacement {
    pub item_id: u32,
    pub name: String,
    pub net_cost: u32,
    pub missing_gold: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SellAdvice {
    pub item_id: u32,
    pub name: String,
    pub sell_gold: u32,
    pub replacement: Option<SellReplacement>,
    pub reason: String,
}

#[must_use]
pub fn sellable_starter(owned_ids: &[u32], db: &PatchDatabase) -> Option<SellAdvice> {
    if count_completed_legendaries(owned_ids, db) < MIN_LEGENDARIES_BEFORE_STARTER_SALE {
        return None;
    }
    let starter = owned_ids
        .iter()
        .filter_map(|&id| db.item(id))
        .find(|entry| {
            entry.tier == ItemTier::Starter
                && entry.into.is_empty()
                && !entry.exclusivity.iter().any(|group| {
                    matches!(group, ExclusivityGroup::Jungle | ExclusivityGroup::Support)
                })
        })?;
    Some(SellAdvice {
        item_id: starter.id,
        name: starter.name.clone(),
        sell_gold: starter.gold.sell,
        replacement: None,
        reason: String::from("Libère un emplacement pour ton prochain achat"),
    })
}

#[must_use]
pub fn swap_advice(ctx: &ItemizationContext<'_>, db: &PatchDatabase) -> Option<SellAdvice> {
    let local = ctx.in_game.players.iter().find(|p| p.is_local_player)?;
    let owned: Vec<u32> = local.items.iter().map(|it| it.id).collect();
    let champion = db.champion_by_name(&ctx.in_game.active_champion);
    let identity = resolve_identity(champion, &owned, &local.role, db);
    let pool = champion_item_pool(ctx.meta)?;

    owned
        .iter()
        .filter_map(|&id| db.item(id))
        .filter(|entry| is_replaceable(entry, ctx, &pool, (&owned, db)))
        .filter_map(|entry| best_swap(ctx, db, (&owned, entry), (identity, &pool)))
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, advice)| advice)
}

fn is_replaceable(
    entry: &ItemEntry,
    ctx: &ItemizationContext<'_>,
    pool: &BTreeSet<u32>,
    inventory: (&[u32], &PatchDatabase),
) -> bool {
    let (owned, db) = inventory;
    let recognized = owned
        .iter()
        .filter(|&&id| {
            id != entry.id
                && pool.contains(&id)
                && db.item(id).is_some_and(|e| e.tier == ItemTier::Legendary)
        })
        .count();
    entry.tier == ItemTier::Legendary
        && entry.gold.purchasable
        && !entry
            .exclusivity
            .iter()
            .any(|group| matches!(group, ExclusivityGroup::Tear | ExclusivityGroup::Support))
        && !STACKED_ITEMS.contains(&entry.id)
        && !is_tied_to_picked_augment(entry, ctx)
        && !ctx.meta.core_items.contains(&entry.id)
        && recognized >= MIN_RECOGNIZED_ITEMS
}

fn best_swap(
    ctx: &ItemizationContext<'_>,
    db: &PatchDatabase,
    sale: (&[u32], &ItemEntry),
    champion: (ChampionIdentity, &BTreeSet<u32>),
) -> Option<(f32, SellAdvice)> {
    let (owned, sold) = sale;
    let (identity, pool) = champion;
    let mut rest = owned.to_vec();
    let _ = consume_one(&mut rest, sold.id);
    let build = build_context(ctx, db, &rest, identity);
    let mut candidates = collect_legendary_candidates(ctx, db, &rest, (identity, Some(pool)));
    let _ = candidates.insert(sold.id);
    let mut evidence = weigh_candidates(ctx.meta, db, &rest, &candidates, ItemSlot::Slot5);
    let kept = marginal_evidence(ctx, db, (&rest, sold.id), &candidates)?;
    let _ = evidence.insert(sold.id, kept);
    let params = ScorePoolParams {
        identity,
        slot: ItemSlot::Slot5,
        evidence: &evidence,
        combat_edges: &BTreeMap::new(),
        is_boots: false,
        limit: 1,
    };
    let score =
        |id: u32| score_candidate(ctx, db, (&rest, &build), &params, (id, evidence.get(&id)?));
    let current = score(sold.id)?.score;
    let target = evidence
        .iter()
        .filter(|&(&id, e)| {
            id != sold.id
                && e.popularity >= SOLID_POPULARITY
                && e.pick_rate >= MIN_TARGET_PICK_RATE
                && (kept.pick_rate < RARELY_PLAYED || e.win_rate_score >= kept.win_rate_score)
                && suits_build(db, &rest, (sold, id))
        })
        .filter_map(|(&id, _)| score(id))
        .max_by(|a, b| a.score.total_cmp(&b.score))?;
    let gain = target.score - current;
    (gain >= MIN_SWAP_GAIN).then(|| {
        let reason = swap_reason(sold, &kept, evidence.get(&target.item_id));
        (gain, build_swap(ctx, sold, &target, reason))
    })
}

fn marginal_evidence(
    ctx: &ItemizationContext<'_>,
    db: &PatchDatabase,
    sale: (&[u32], u32),
    candidates: &BTreeSet<u32>,
) -> Option<ItemEvidence> {
    let (rest, sold_id) = sale;
    let by_slot: Vec<ItemEvidence> = [ItemSlot::Slot1, ItemSlot::Slot2, ItemSlot::Slot5]
        .into_iter()
        .filter_map(|slot| {
            weigh_candidates(ctx.meta, db, rest, candidates, slot)
                .get(&sold_id)
                .copied()
        })
        .collect();
    if by_slot.iter().any(|e| e.popularity >= SOLID_POPULARITY) {
        return None;
    }
    by_slot
        .into_iter()
        .max_by(|a, b| a.score().total_cmp(&b.score()))
}

fn is_tied_to_picked_augment(entry: &ItemEntry, ctx: &ItemizationContext<'_>) -> bool {
    let name = entry.name.to_lowercase();
    let key = name
        .rsplit([' ', '\'', '’'])
        .next()
        .filter(|word| word.chars().count() >= MIN_NAME_KEY_LENGTH)
        .unwrap_or(&name);
    ctx.in_game.mayhem.as_ref().is_some_and(|mayhem| {
        mayhem.picked_augments.iter().any(|augment| {
            let text = format!("{} {}", augment.name, augment.summary).to_lowercase();
            text.contains(key)
                || entry.exclusivity.iter().any(|group| match group {
                    ExclusivityGroup::Immolate => text.contains("immolation"),
                    ExclusivityGroup::Spellblade => text.contains("brillance"),
                    _ => false,
                })
        })
    })
}

fn suits_build(db: &PatchDatabase, rest: &[u32], swap: (&ItemEntry, u32)) -> bool {
    let (sold, target_id) = swap;
    let mut axes = [0.0; 9];
    for entry in rest
        .iter()
        .filter_map(|&id| db.item(id))
        .filter(|e| e.tier == ItemTier::Legendary)
    {
        for (total, value) in axes.iter_mut().zip(stat_axes(&entry.stats)) {
            *total += value;
        }
    }
    let sold_fit = kit_fit(&axes, &stat_axes(&sold.stats));
    db.item(target_id)
        .is_some_and(|e| kit_fit(&axes, &stat_axes(&e.stats)) >= sold_fit.max(MIN_BUILD_FIT))
}

fn swap_reason(sold: &ItemEntry, kept: &ItemEvidence, target: Option<&ItemEvidence>) -> String {
    let usage = if kept.pick_rate < RARELY_PLAYED {
        String::from("presque jamais joué ici")
    } else {
        popularity_label(kept)
    };
    let gain = target.map_or_default(popularity_label);
    format!("{} : {usage} → {gain}", sold.name)
}

fn build_swap(
    ctx: &ItemizationContext<'_>,
    sold: &ItemEntry,
    target: &ScoredItemRecommendation,
    reason: String,
) -> SellAdvice {
    let net_cost = target.remaining_cost.saturating_sub(sold.gold.sell);
    SellAdvice {
        item_id: sold.id,
        name: sold.name.clone(),
        sell_gold: sold.gold.sell,
        replacement: Some(SellReplacement {
            item_id: target.item_id,
            name: target.name.clone(),
            net_cost,
            missing_gold: net_cost.saturating_sub(ctx.in_game.current_gold),
        }),
        reason,
    }
}
