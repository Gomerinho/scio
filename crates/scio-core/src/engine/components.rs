use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::data::types::{
    ChampionArchetype, ChampionProfile, ExclusivityGroup, FunctionalTag, GameMap, ItemEntry,
    ItemTier, NormalizedStats, PatchDatabase,
};
use crate::engine::items::SittingComponentRecommendation;
use crate::engine::threat::EnemyThreatProfile;

const BOOTS_T1_ID: u32 = 1001;
const CONTROL_WARD_ID: u32 = 2055;
const MAX_RECIPE_DEPTH: u8 = 5;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ComponentPriorityStep {
    pub item_id: u32,
    pub name: String,
    pub total_gold: u32,
    pub remaining_cost: u32,
    pub score: f32,
    pub reason: String,
    pub sub_components: Vec<Self>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ComponentOrderPlan {
    pub target_item_id: u32,
    pub target_name: String,
    pub total_remaining_cost: u32,
    pub combine_cost: u32,
    pub steps: Vec<ComponentPriorityStep>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PurchaseKind {
    ItemCompletion,
    SittingComponent,
    EpicComponent,
    BasicComponent,
    Boots,
    ControlWard,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BasketItem {
    pub item_id: u32,
    pub name: String,
    pub cost: u32,
    pub kind: PurchaseKind,
    pub slot_delta: i8,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackBasket {
    pub target_item_id: u32,
    pub target_name: String,
    pub starting_gold: u32,
    pub spent_gold: u32,
    pub remaining_gold: u32,
    pub free_slots_before: u8,
    pub free_slots_after: u8,
    pub items: Vec<BasketItem>,
}

#[derive(Debug, Clone, Copy)]
pub struct ComponentContext<'a> {
    pub owned_ids: &'a [u32],
    pub champion: Option<&'a ChampionProfile>,
    pub threat: &'a EnemyThreatProfile,
    pub lane_diff: i32,
    pub game_time_sec: u32,
}

#[derive(Debug, Clone, Copy)]
pub struct BackBasketContext<'a> {
    pub target_item_id: u32,
    pub sitting_components: &'a [SittingComponentRecommendation],
    pub current_gold: u32,
    pub free_item_slots: u8,
    pub map: GameMap,
    pub component_ctx: ComponentContext<'a>,
}

#[derive(Debug, Clone)]
struct PlannedBuy {
    item_id: u32,
    cost: u32,
    slot_delta: i8,
    kind: PurchaseKind,
    score: f32,
    reason: String,
}

#[derive(Debug, Clone)]
struct SearchState {
    rem_gold: u32,
    free_slots: i16,
    owned_pool: Vec<u32>,
    reserved_leaves: Vec<u32>,
    value: f32,
    spent: u32,
    chosen: Vec<PlannedBuy>,
}

#[must_use]
pub fn prioritize_components(
    ctx: &ComponentContext<'_>,
    db: &PatchDatabase,
    target_id: u32,
) -> Option<ComponentOrderPlan> {
    let target = db.item(target_id)?;
    let total_remaining_cost = db.remaining_cost(target_id, ctx.owned_ids)?;
    if total_remaining_cost == 0 {
        return Some(ComponentOrderPlan {
            target_item_id: target.id,
            target_name: target.name.clone(),
            total_remaining_cost: 0,
            combine_cost: 0,
            steps: Vec::new(),
        });
    }

    let mut owned_pool = ctx.owned_ids.to_vec();
    let steps = expand_missing_steps(target_id, ctx, db, &mut owned_pool, 0);

    Some(ComponentOrderPlan {
        target_item_id: target.id,
        target_name: target.name.clone(),
        total_remaining_cost,
        combine_cost: target.gold.base,
        steps,
    })
}

fn expand_missing_steps(
    parent_id: u32,
    ctx: &ComponentContext<'_>,
    db: &PatchDatabase,
    owned_pool: &mut Vec<u32>,
    depth: u8,
) -> Vec<ComponentPriorityStep> {
    if depth >= MAX_RECIPE_DEPTH {
        return Vec::new();
    }
    let Some(parent) = db.item(parent_id) else {
        return Vec::new();
    };

    let mut missing_children = Vec::new();
    for &child_id in &parent.from {
        let is_composite = db.item(child_id).is_some_and(|e| !e.from.is_empty());
        if !(is_composite && consume_one(owned_pool, child_id)) {
            missing_children.push(child_id);
        }
    }

    missing_children.sort_by(|&a, &b| {
        let sa = db
            .item(a)
            .map_or(0.0, |entry| score_component(entry, ctx).0);
        let sb = db
            .item(b)
            .map_or(0.0, |entry| score_component(entry, ctx).0);
        sb.total_cmp(&sa).then_with(|| a.cmp(&b))
    });

    let mut steps = Vec::new();
    for child_id in missing_children {
        let Some(entry) = db.item(child_id) else {
            continue;
        };
        if entry.from.is_empty() && consume_one(owned_pool, child_id) {
            continue;
        }
        let (score, reason) = score_component(entry, ctx);
        let (remaining_cost, sub_components) = if entry.from.is_empty() {
            (entry.gold.total, Vec::new())
        } else {
            let before = owned_pool.clone();
            let subs = expand_missing_steps(child_id, ctx, db, owned_pool, depth + 1);
            let consumed_gold = consumed_credit(&before, owned_pool, db);
            (entry.gold.total.saturating_sub(consumed_gold), subs)
        };
        steps.push(ComponentPriorityStep {
            item_id: entry.id,
            name: entry.name.clone(),
            total_gold: entry.gold.total,
            remaining_cost,
            score,
            reason,
            sub_components,
        });
    }
    steps
}

#[must_use]
pub fn solve_back_basket(ctx: &BackBasketContext<'_>, db: &PatchDatabase) -> BackBasket {
    let target_name = db
        .item(ctx.target_item_id)
        .map_or_else(|| String::from("Item inconnu"), |e| e.name.clone());
    let mut rem_gold = ctx.current_gold;
    let mut free_slots = i16::from(ctx.free_item_slots);
    let mut owned_pool = ctx.component_ctx.owned_ids.to_vec();
    let mut items = Vec::new();

    let target_completed = try_buy_exact_item(
        db,
        (ctx.target_item_id, PurchaseKind::ItemCompletion, ctx.map),
        "Complétion item cible",
        (&mut rem_gold, &mut free_slots, &mut owned_pool),
        &mut items,
    );

    for sitting in ctx.sitting_components {
        let is_external = !db.is_recipe_component(ctx.target_item_id, sitting.item_id)
            && sitting.item_id != ctx.target_item_id;
        let keeps_target_slot = target_completed
            || recipe_purchase_delta(db, sitting.item_id, &owned_pool)
                .is_some_and(|(_, delta, _)| free_slots - i16::from(delta) >= 1);
        if is_external
            && sitting.priority >= 0.65
            && keeps_target_slot
            && try_buy_exact_item(
                db,
                (sitting.item_id, PurchaseKind::SittingComponent, ctx.map),
                &sitting.short_reason,
                (&mut rem_gold, &mut free_slots, &mut owned_pool),
                &mut items,
            )
        {
            break;
        }
    }

    if !target_completed {
        buy_best_recipe_components(
            ctx,
            db,
            (&mut rem_gold, &mut free_slots, &mut owned_pool),
            &mut items,
        );
    }

    apply_leftover_fillers(
        ctx,
        db,
        (&mut rem_gold, &mut free_slots, &mut owned_pool),
        &mut items,
    );

    let spent_gold = ctx.current_gold.saturating_sub(rem_gold);
    let free_slots_after = u8::try_from(free_slots.clamp(0, 6)).unwrap_or(0);

    BackBasket {
        target_item_id: ctx.target_item_id,
        target_name,
        starting_gold: ctx.current_gold,
        spent_gold,
        remaining_gold: rem_gold,
        free_slots_before: ctx.free_item_slots,
        free_slots_after,
        items,
    }
}

fn try_buy_exact_item(
    db: &PatchDatabase,
    spec: (u32, PurchaseKind, GameMap),
    reason: &str,
    wallet: (&mut u32, &mut i16, &mut Vec<u32>),
    items: &mut Vec<BasketItem>,
) -> bool {
    let (item_id, kind, map) = spec;
    let (rem_gold, free_slots, owned_pool) = wallet;
    if owned_pool.contains(&item_id) || db.can_purchase_item(item_id, owned_pool, map).is_err() {
        return false;
    }
    let Some(entry) = db.item(item_id) else {
        return false;
    };
    let Some((cost, slot_delta, mut next_owned)) = recipe_purchase_delta(db, item_id, owned_pool)
    else {
        return false;
    };
    if cost > *rem_gold || *free_slots - i16::from(slot_delta) < 0 {
        return false;
    }
    next_owned.push(item_id);
    *rem_gold = rem_gold.saturating_sub(cost);
    *free_slots -= i16::from(slot_delta);
    *owned_pool = next_owned;
    items.push(BasketItem {
        item_id,
        name: entry.name.clone(),
        cost,
        kind,
        slot_delta,
        reason: String::from(reason),
    });
    true
}

fn buy_best_recipe_components(
    ctx: &BackBasketContext<'_>,
    db: &PatchDatabase,
    wallet: (&mut u32, &mut i16, &mut Vec<u32>),
    items: &mut Vec<BasketItem>,
) {
    let (rem_gold, free_slots, owned_pool) = wallet;
    let Some(target) = db.item(ctx.target_item_id) else {
        return;
    };
    if target.from.is_empty()
        || owned_pool.contains(&ctx.target_item_id)
        || db
            .can_purchase_item(ctx.target_item_id, owned_pool, ctx.map)
            .is_err()
    {
        return;
    }

    let mut available_owned = owned_pool.clone();
    let (missing_branches, reserved_direct) =
        sorted_missing_branches(&target.from, &mut available_owned, &ctx.component_ctx, db);

    let initial = SearchState {
        rem_gold: *rem_gold,
        free_slots: *free_slots,
        owned_pool: available_owned,
        reserved_leaves: Vec::new(),
        value: 0.0,
        spent: 0,
        chosen: Vec::new(),
    };
    let mut best = initial.clone();
    search_branches(&missing_branches, 0, ctx, db, (&initial, &mut best));

    best.chosen.sort_by(|a, b| {
        kind_priority(a.kind)
            .cmp(&kind_priority(b.kind))
            .then_with(|| b.score.total_cmp(&a.score))
            .then_with(|| a.item_id.cmp(&b.item_id))
    });

    *rem_gold = best.rem_gold;
    *free_slots = best.free_slots;
    *owned_pool = best.owned_pool;
    owned_pool.extend(reserved_direct);
    owned_pool.extend(best.reserved_leaves);
    for buy in best.chosen {
        let name = db.item(buy.item_id).map_or_default(|e| e.name.clone());
        owned_pool.push(buy.item_id);
        items.push(BasketItem {
            item_id: buy.item_id,
            name,
            cost: buy.cost,
            kind: buy.kind,
            slot_delta: buy.slot_delta,
            reason: buy.reason,
        });
    }
}

fn sorted_missing_branches(
    recipe: &[u32],
    available_owned: &mut Vec<u32>,
    ctx: &ComponentContext<'_>,
    db: &PatchDatabase,
) -> (Vec<u32>, Vec<u32>) {
    let mut missing = Vec::new();
    let mut reserved = Vec::new();
    for &child_id in recipe {
        let is_composite = db.item(child_id).is_some_and(|e| !e.from.is_empty());
        if is_composite && consume_one(available_owned, child_id) {
            reserved.push(child_id);
        } else {
            missing.push(child_id);
        }
    }
    missing.sort_by(|&a, &b| {
        let a_basic = db.item(a).is_none_or(|e| e.from.is_empty());
        let b_basic = db.item(b).is_none_or(|e| e.from.is_empty());
        let sa = db.item(a).map_or(0.0, |e| score_component(e, ctx).0);
        let sb = db.item(b).map_or(0.0, |e| score_component(e, ctx).0);
        a_basic
            .cmp(&b_basic)
            .then_with(|| sb.total_cmp(&sa))
            .then_with(|| a.cmp(&b))
    });
    (missing, reserved)
}

fn search_branches(
    branches: &[u32],
    idx: usize,
    ctx: &BackBasketContext<'_>,
    db: &PatchDatabase,
    states: (&SearchState, &mut SearchState),
) {
    let (current, best) = states;
    if idx >= branches.len() {
        if is_better_state(current, best) {
            *best = current.clone();
        }
        return;
    }

    let branch_id = branches[idx];
    let Some(entry) = db.item(branch_id) else {
        search_branches(branches, idx + 1, ctx, db, (current, best));
        return;
    };
    if entry.from.is_empty() && current.owned_pool.contains(&branch_id) {
        let mut satisfied = current.clone();
        if consume_one(&mut satisfied.owned_pool, branch_id) {
            satisfied.reserved_leaves.push(branch_id);
        }
        search_branches(branches, idx + 1, ctx, db, (&satisfied, best));
        return;
    }

    search_branches(branches, idx + 1, ctx, db, (current, best));
    let mut direct_affordable = false;
    if let Some(next) = try_branch_purchase(current, entry, ctx, db) {
        direct_affordable = true;
        search_branches(branches, idx + 1, ctx, db, (&next, best));
    }

    if !entry.from.is_empty() {
        explore_sub_leaves(
            branches,
            idx,
            branch_id,
            (direct_affordable, ctx, db),
            (current, best),
        );
    }
}

fn try_branch_purchase(
    current: &SearchState,
    entry: &ItemEntry,
    ctx: &BackBasketContext<'_>,
    db: &PatchDatabase,
) -> Option<SearchState> {
    if db
        .can_purchase_item(entry.id, &current.owned_pool, ctx.map)
        .is_err()
    {
        return None;
    }
    let (cost, slot_delta, next_owned) = recipe_purchase_delta(db, entry.id, &current.owned_pool)?;
    if cost > current.rem_gold || current.free_slots - i16::from(slot_delta) < 0 {
        return None;
    }
    let (comp_score, reason) = score_component(entry, &ctx.component_ctx);
    let is_epic = !entry.from.is_empty();
    let kind = if is_epic {
        PurchaseKind::EpicComponent
    } else {
        PurchaseKind::BasicComponent
    };
    let gain = item_purchase_value(comp_score, entry.component_spike_score, cost, is_epic);
    let mut next = current.clone();
    next.rem_gold -= cost;
    next.free_slots -= i16::from(slot_delta);
    next.owned_pool = next_owned;
    next.value += gain;
    next.spent += cost;
    next.chosen.push(PlannedBuy {
        item_id: entry.id,
        cost,
        slot_delta,
        kind,
        score: comp_score,
        reason,
    });
    Some(next)
}

fn explore_sub_leaves(
    branches: &[u32],
    idx: usize,
    branch_id: u32,
    env: (bool, &BackBasketContext<'_>, &PatchDatabase),
    states: (&SearchState, &mut SearchState),
) {
    let (direct_affordable, ctx, db) = env;
    let (current, best) = states;
    let mut temp_owned = current.owned_pool.clone();
    let missing_leaves = collect_missing_leaves(branch_id, db, &mut temp_owned, 0);
    if missing_leaves.is_empty() {
        return;
    }

    let subsets = enumerate_unique_subsets(&missing_leaves);
    for subset in subsets {
        if direct_affordable && subset.len() == missing_leaves.len() {
            continue;
        }
        if let Some(next) = apply_leaf_subset(current, &subset, ctx, db) {
            search_branches(branches, idx + 1, ctx, db, (&next, best));
        }
    }
}

fn apply_leaf_subset(
    current: &SearchState,
    subset: &[u32],
    ctx: &BackBasketContext<'_>,
    db: &PatchDatabase,
) -> Option<SearchState> {
    let mut next = current.clone();
    for &leaf_id in subset {
        let entry = db.item(leaf_id)?;
        let cost = entry.gold.total;
        if cost > next.rem_gold || next.free_slots < 1 {
            return None;
        }
        if db
            .can_purchase_item(leaf_id, &next.owned_pool, ctx.map)
            .is_err()
        {
            return None;
        }
        let (comp_score, reason) = score_component(entry, &ctx.component_ctx);
        next.rem_gold -= cost;
        next.free_slots -= 1;
        next.spent += cost;
        next.value += item_purchase_value(comp_score, entry.component_spike_score, cost, false);
        next.chosen.push(PlannedBuy {
            item_id: leaf_id,
            cost,
            slot_delta: 1,
            kind: PurchaseKind::BasicComponent,
            score: comp_score,
            reason,
        });
    }
    Some(next)
}

fn collect_missing_leaves(
    item_id: u32,
    db: &PatchDatabase,
    owned_pool: &mut Vec<u32>,
    depth: u8,
) -> Vec<u32> {
    if depth >= MAX_RECIPE_DEPTH {
        return Vec::new();
    }
    let Some(entry) = db.item(item_id) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for &child_id in &entry.from {
        if consume_one(owned_pool, child_id) {
            continue;
        }
        if let Some(child) = db.item(child_id) {
            if child.from.is_empty() {
                out.push(child_id);
            } else {
                out.extend(collect_missing_leaves(child_id, db, owned_pool, depth + 1));
            }
        }
    }
    out
}

fn enumerate_unique_subsets(leaves: &[u32]) -> Vec<Vec<u32>> {
    let mut counts: BTreeMap<u32, usize> = BTreeMap::new();
    for &id in leaves {
        *counts.entry(id).or_insert(0) += 1;
    }
    let mut results = vec![Vec::new()];
    for (id, max_count) in counts {
        let prev_len = results.len();
        for idx in 0..prev_len {
            let base = results[idx].clone();
            for take in 1..=max_count {
                let mut next = base.clone();
                for _ in 0..take {
                    next.push(id);
                }
                results.push(next);
            }
        }
    }
    results.retain(|sub| !sub.is_empty());
    results
}

fn apply_leftover_fillers(
    ctx: &BackBasketContext<'_>,
    db: &PatchDatabase,
    wallet: (&mut u32, &mut i16, &mut Vec<u32>),
    items: &mut Vec<BasketItem>,
) {
    let (rem_gold, free_slots, owned_pool) = wallet;
    let owns_boots = owned_pool
        .iter()
        .any(|&id| db.item(id).is_some_and(|e| e.tier == ItemTier::Boots));
    let target_is_boots = db
        .item(ctx.target_item_id)
        .is_some_and(|e| e.tier == ItemTier::Boots);

    if !owns_boots && !target_is_boots && *free_slots >= 1 && *rem_gold >= 300 {
        let _ = try_buy_exact_item(
            db,
            (BOOTS_T1_ID, PurchaseKind::Boots, ctx.map),
            "Mobilité T1",
            (rem_gold, free_slots, owned_pool),
            items,
        );
    }

    let control_wards = owned_pool
        .iter()
        .filter(|&&id| id == CONTROL_WARD_ID)
        .count();
    let ward_slot_delta = i8::from(control_wards == 0);
    if ctx.map == GameMap::SummonersRift
        && control_wards < 2
        && *free_slots >= i16::from(ward_slot_delta)
        && *rem_gold >= 75
        && let Some(ward) = db.item(CONTROL_WARD_ID)
        && ward.gold.purchasable
        && ward.maps.allows(ctx.map)
        && ward.gold.total <= *rem_gold
    {
        *rem_gold -= ward.gold.total;
        *free_slots -= i16::from(ward_slot_delta);
        owned_pool.push(CONTROL_WARD_ID);
        items.push(BasketItem {
            item_id: CONTROL_WARD_ID,
            name: ward.name.clone(),
            cost: ward.gold.total,
            kind: PurchaseKind::ControlWard,
            slot_delta: ward_slot_delta,
            reason: String::from("Vision reliquat"),
        });
    }
}

pub(super) fn recipe_purchase_delta(
    db: &PatchDatabase,
    item_id: u32,
    owned_ids: &[u32],
) -> Option<(u32, i8, Vec<u32>)> {
    let entry = db.item(item_id)?;
    let mut pool = owned_ids.to_vec();
    let (credit, consumed) = consume_recipe_owned(db, item_id, &mut pool, 0);
    let cost = entry.gold.total.saturating_sub(credit);
    let consumed_i8 = i8::try_from(consumed.min(6)).unwrap_or(6);
    let slot_delta = 1_i8 - consumed_i8;
    Some((cost, slot_delta, pool))
}

pub(super) fn consume_recipe_owned(
    db: &PatchDatabase,
    item_id: u32,
    pool: &mut Vec<u32>,
    depth: u8,
) -> (u32, usize) {
    if depth >= MAX_RECIPE_DEPTH {
        return (0, 0);
    }
    let Some(entry) = db.item(item_id) else {
        return (0, 0);
    };
    let mut credit = 0_u32;
    let mut consumed = 0_usize;
    for &child_id in &entry.from {
        if consume_one(pool, child_id) {
            let gold = db.item(child_id).map_or(0, |e| e.gold.total);
            credit = credit.saturating_add(gold);
            consumed = consumed.saturating_add(1);
        } else {
            let (sub_credit, sub_consumed) = consume_recipe_owned(db, child_id, pool, depth + 1);
            credit = credit.saturating_add(sub_credit);
            consumed = consumed.saturating_add(sub_consumed);
        }
    }
    (credit, consumed)
}

fn consumed_credit(before: &[u32], after: &[u32], db: &PatchDatabase) -> u32 {
    let sum = |ids: &[u32]| -> u32 {
        ids.iter()
            .map(|&id| db.item(id).map_or(0, |e| e.gold.total))
            .fold(0_u32, u32::saturating_add)
    };
    sum(before).saturating_sub(sum(after))
}

pub(super) fn consume_one(pool: &mut Vec<u32>, item_id: u32) -> bool {
    if let Some(pos) = pool.iter().position(|&id| id == item_id) {
        let _ = pool.swap_remove(pos);
        return true;
    }
    false
}

fn item_purchase_value(comp_score: f32, spike_score: f32, cost: u32, is_epic: bool) -> f32 {
    let cost_f = f32::from(u16::try_from(cost).unwrap_or(u16::MAX));
    let cost_weight = (cost_f / 1300.0).clamp(0.15, 1.35);
    let base = comp_score * 0.55_f32.mul_add(cost_weight, 0.45);
    if is_epic {
        base.mul_add(1.35, spike_score * 0.28)
    } else {
        base
    }
}

fn is_better_state(candidate: &SearchState, best: &SearchState) -> bool {
    if (candidate.value - best.value).abs() > 0.005 {
        return candidate.value > best.value;
    }
    if candidate.free_slots != best.free_slots {
        return candidate.free_slots > best.free_slots;
    }
    candidate.spent > best.spent
}

const fn kind_priority(kind: PurchaseKind) -> u8 {
    match kind {
        PurchaseKind::ItemCompletion => 0,
        PurchaseKind::SittingComponent => 1,
        PurchaseKind::EpicComponent => 2,
        PurchaseKind::BasicComponent => 3,
        PurchaseKind::Boots => 4,
        PurchaseKind::ControlWard => 5,
    }
}

fn score_component(entry: &ItemEntry, ctx: &ComponentContext<'_>) -> (f32, String) {
    let spike = entry.component_spike_score.clamp(0.0, 1.0);
    let stat_fit = compute_stat_fit(entry, ctx.champion, ctx.game_time_sec);
    let (urgency, reason) = compute_context_urgency(entry, ctx.threat, ctx.lane_diff);
    let gold_eff = compute_gold_efficiency(entry);

    let score = 0.34_f32
        .mul_add(
            spike,
            0.24_f32.mul_add(stat_fit, 0.28_f32.mul_add(urgency, 0.14 * gold_eff)),
        )
        .clamp(0.0, 1.0);
    (score, reason)
}

fn marksman_stat_fit(s: &NormalizedStats, early: bool) -> f32 {
    if s.ad >= 35.0 {
        0.92
    } else if s.ad >= 15.0 {
        0.82
    } else if s.crit_chance > 0.0 && s.ad < 1.0 && early {
        0.22
    } else if s.attack_speed > 0.0 {
        0.65
    } else {
        0.45
    }
}

fn compute_stat_fit(
    entry: &ItemEntry,
    champion: Option<&ChampionProfile>,
    game_time_sec: u32,
) -> f32 {
    if entry.exclusivity.contains(&ExclusivityGroup::Spellblade) {
        return 0.94;
    }
    let early = game_time_sec < 1080;
    if entry.tags.contains(&FunctionalTag::ManaSustain) && early {
        return 0.96;
    }
    let s = &entry.stats;
    let archetypes = champion.map_or(&[][..], |c| c.archetypes.as_slice());

    if archetypes.first() == Some(&ChampionArchetype::Marksman) {
        return marksman_stat_fit(s, early);
    }
    if archetypes.contains(&ChampionArchetype::Mage) {
        if s.ap > 0.0 && (s.ability_haste > 0.0 || s.magic_pen_flat > 0.0) {
            return 0.86;
        }
        if s.ap > 0.0 || s.armor > 0.0 || s.mr > 0.0 {
            return 0.72;
        }
        return 0.45;
    }
    if archetypes.contains(&ChampionArchetype::Marksman) {
        return marksman_stat_fit(s, early);
    }
    if archetypes.first() == Some(&ChampionArchetype::Tank) {
        if (s.hp > 0.0 && (s.armor > 0.0 || s.mr > 0.0)) || s.ability_haste > 0.0 {
            return 0.88;
        }
        return 0.68;
    }
    if s.ad > 0.0 && s.hp > 0.0 {
        return 0.90;
    }
    if s.ad > 0.0 || s.lethality > 0.0 {
        return 0.82;
    }
    if s.hp > 0.0 && s.ability_haste > 0.0 {
        return 0.52;
    }
    0.50
}

fn compute_context_urgency(
    entry: &ItemEntry,
    threat: &EnemyThreatProfile,
    lane_diff: i32,
) -> (f32, String) {
    let has = |tag: FunctionalTag| entry.tags.contains(&tag);
    if has(FunctionalTag::Stasis) && threat.burst_ad >= 0.45 {
        return (0.96, String::from("Stase anti-burst AD"));
    }
    let s = &entry.stats;
    if (has(FunctionalTag::AntiBurstAp) || s.mr >= 15.0)
        && (threat.burst_ap >= 0.45 || threat.magic_share >= 0.56)
    {
        let urgency = if has(FunctionalTag::AntiBurstAp) {
            0.95
        } else {
            0.84
        };
        return (urgency, String::from("Bouclier / RM anti-AP"));
    }
    if (has(FunctionalTag::AntiBurstAd) || s.armor >= 15.0)
        && (threat.burst_ad >= 0.45 || threat.physical_share >= 0.60)
    {
        let urgency = if has(FunctionalTag::AntiBurstAd) {
            0.90
        } else {
            0.82
        };
        return (urgency, String::from("Armure anti-burst AD"));
    }
    if has(FunctionalTag::AntiHeal) && threat.healing >= 0.48 {
        return (0.92, String::from("Anti-soin prioritaire"));
    }
    if has(FunctionalTag::AntiCc) && threat.suppression >= 0.65 {
        return (0.95, String::from("Purge suppression"));
    }
    if has(FunctionalTag::ManaSustain) {
        return (0.86, String::from("Spike mana + tempo"));
    }
    if has(FunctionalTag::Mobility) && lane_diff > -300 {
        return (0.62, String::from("Mobilité de trade"));
    }

    if lane_diff <= -300 {
        if s.hp > 0.0 || s.armor > 0.0 || s.mr > 0.0 || s.lifesteal > 0.0 {
            let bonus = if s.ability_haste > 0.0 { 0.64 } else { 0.56 };
            return (bonus, String::from("Survie en lane difficile"));
        }
        return (0.15, String::from("Stats offensives"));
    }
    if entry.exclusivity.contains(&ExclusivityGroup::Spellblade) {
        return (0.86, String::from("Spike Lame enchantée"));
    }
    if s.ad > 0.0 || s.ap > 0.0 || s.lethality > 0.0 {
        return (0.48, String::from("Spike dégâts"));
    }
    (0.22, String::from("Stats utilitaires"))
}

fn compute_gold_efficiency(entry: &ItemEntry) -> f32 {
    if entry.gold.total == 0 {
        return 0.5;
    }
    let s = &entry.stats;
    let stat_gold = s.ad.mul_add(
        35.0,
        s.ap.mul_add(
            20.0,
            s.hp.mul_add(
                2.67,
                s.armor.mul_add(
                    20.0,
                    s.mr.mul_add(
                        18.0,
                        s.attack_speed.mul_add(
                            2500.0,
                            s.crit_chance.mul_add(
                                4000.0,
                                s.ability_haste.mul_add(
                                    50.0,
                                    s.lethality
                                        .mul_add(30.0, s.mana.mul_add(1.4, s.lifesteal * 5350.0)),
                                ),
                            ),
                        ),
                    ),
                ),
            ),
        ),
    );
    let total = f32::from(u16::try_from(entry.gold.total).unwrap_or(u16::MAX));
    ((stat_gold / total) - 0.30).clamp(0.0, 1.0)
}
