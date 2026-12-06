pub mod allies;
pub mod build_insight;
pub mod build_pages;
pub mod champ_select;
pub mod choice;
pub mod combat;
pub mod components;
pub mod draft;
pub mod draft_kits;
pub mod evidence;
pub mod explore;
pub mod focus;
pub mod gold;
pub mod items;
pub mod rune_adapt;
pub mod skills;
pub mod summoners;
pub mod swap;
pub mod tempo;
pub mod threat;

#[cfg(test)]
mod invariants;
#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};

use crate::config::EloBracket;
use crate::data::types::{GameMap, PatchDatabase};
use crate::engine::allies::compute_ally_profile;
pub use crate::engine::build_pages::{BuildPage, PageAlternative, PageSlot};
use crate::engine::build_pages::{active_page, build_pages};
pub use crate::engine::champ_select::{
    ChampSelectBundle, ChampSelectContext, ResolvedCounter, ResolvedItemRef,
    build_champ_select_bundle, infer_primary_role, resolve_lane_role,
};
pub use crate::engine::choice::{BuildChoice, BuildSelection};
use crate::engine::combat::CombatModel;
use crate::engine::components::{
    BackBasket, BackBasketContext, ComponentContext, ComponentOrderPlan, PurchaseKind, consume_one,
    prioritize_components, solve_back_basket,
};
pub use crate::engine::focus::{
    FOCUS_HOLD_SEC, FocusCue, FocusPriority, pick_focus, stabilize_focus,
};
use crate::engine::gold::{TeamGoldSummary, compute_team_gold, normalize_role, resolve_ally_team};
use crate::engine::items::{ItemizationAdvice, ItemizationContext, recommend_items};
use crate::engine::skills::{SkillStep, next_skill, upcoming_skills};
use crate::engine::summoners::{EnemySummonerCooldowns, compute_enemy_summoners};
use crate::engine::swap::{SellAdvice, sellable_starter};
use crate::engine::tempo::{BackWindow, compute_back_window, has_spike_ready};
use crate::engine::threat::{EnemyThreatProfile, compute_enemy_threat};
use crate::meta::mayhem::{MayhemPickAdvice, evaluate_offered_augments};
use crate::meta::types::{MetaBuildData, MetaQuery, SkillKey};
use crate::state::{GameMode, InGameState};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MatchDecision {
    pub gold: TeamGoldSummary,
    pub threat: EnemyThreatProfile,
    pub itemization: ItemizationAdvice,
    pub component_order: Option<ComponentOrderPlan>,
    pub back_basket: Option<BackBasket>,
    pub enemy_summoners: Vec<EnemySummonerCooldowns>,
    pub skill_priority: Vec<SkillKey>,
    pub skill_order: Vec<SkillKey>,
    pub mayhem_advice: Option<MayhemPickAdvice>,
    pub build_pages: Vec<BuildPage>,
    pub active_page_id: Option<String>,
    pub target_item_id: Option<u32>,
    pub back_window: Option<BackWindow>,
    pub spike_ready: bool,
    pub skill_up: Option<SkillKey>,
    pub upcoming_skills: Vec<SkillStep>,
    pub lane_win_rate: Option<f32>,
    pub focus: Option<FocusCue>,
}

#[must_use]
pub fn evaluate_match(
    in_game: &InGameState,
    mode: GameMode,
    db: &PatchDatabase,
    meta: &MetaBuildData,
) -> MatchDecision {
    evaluate_with_pages(
        (in_game, mode),
        (db, meta),
        (Vec::new(), BuildSelection::default()),
    )
}

#[must_use]
pub fn evaluate_match_for_target(
    in_game: &InGameState,
    mode: GameMode,
    db: &PatchDatabase,
    meta: &MetaBuildData,
    selection: BuildSelection<'_>,
) -> MatchDecision {
    let pages = build_pages(meta, db, GameMap::from_game_mode(mode));
    evaluate_with_pages((in_game, mode), (db, meta), (pages, selection))
}

fn evaluate_with_pages(
    game: (&InGameState, GameMode),
    data: (&PatchDatabase, &MetaBuildData),
    plan: (Vec<BuildPage>, BuildSelection<'_>),
) -> MatchDecision {
    let (in_game, mode) = game;
    let (db, meta) = data;
    let (pages, selection) = plan;
    let map = GameMap::from_game_mode(mode);
    let gold = compute_team_gold(in_game, db, map);
    let threat = compute_enemy_threat(in_game, db, map);
    let allies = compute_ally_profile(in_game, db, map);
    let combat = CombatModel::new(in_game, db, &threat);
    let lane_diff = gold.lane_diff.as_ref().map_or(0, |ld| ld.diff);
    let page = active_page(&pages, selection.page_id, &local_owned_ids(in_game));
    let mut itemization = recommend_items(
        &ItemizationContext {
            in_game,
            map,
            threat: &threat,
            allies: &allies,
            combat: combat.as_ref(),
            lane_diff,
            meta,
            page,
        },
        db,
    );
    let active_page_id = page.map(|active| active.page.id.clone());
    let target_item_id = choose_target(in_game, map, db, (&itemization, selection.target_item_id));
    let (component_order, back_basket, starter_sale) = build_component_and_basket(
        in_game,
        map,
        db,
        (&threat, &itemization),
        (lane_diff, target_item_id),
    );
    itemization.sell_advice = itemization.sell_advice.take().or(starter_sale);
    let back_window = compute_back_window(in_game, map, back_basket.as_ref(), db);
    let mayhem_advice = evaluate_mayhem(in_game, &threat, db, meta);

    let lane_win_rate = lane_win_rate(&gold, db, meta);
    let mut decision = MatchDecision {
        gold,
        threat,
        itemization,
        component_order,
        spike_ready: has_spike_ready(back_basket.as_ref(), db),
        back_basket,
        enemy_summoners: compute_enemy_summoners(in_game, map),
        skill_priority: meta.skill_priority.clone(),
        skill_order: meta.skill_order.clone(),
        mayhem_advice,
        build_pages: pages,
        active_page_id,
        target_item_id,
        back_window,
        skill_up: pending_skill(in_game, meta),
        upcoming_skills: skill_plan(in_game, meta),
        lane_win_rate,
        focus: None,
    };
    decision.focus = pick_focus(&decision, in_game);
    decision
}

fn evaluate_mayhem(
    in_game: &InGameState,
    threat: &EnemyThreatProfile,
    db: &PatchDatabase,
    meta: &MetaBuildData,
) -> Option<MayhemPickAdvice> {
    in_game.mayhem.as_ref().map(|mayhem| {
        evaluate_offered_augments(
            &in_game.active_champion,
            &mayhem.offered_augments,
            &mayhem.picked_augments,
            (mayhem.rerolls_remaining, &mayhem.available_rerolls()),
            (Some(threat), Some(db), &meta.augment_synergies),
        )
    })
}

fn pending_skill(in_game: &InGameState, meta: &MetaBuildData) -> Option<SkillKey> {
    let level = in_game.players.iter().find(|p| p.is_local_player)?.level;
    next_skill(
        &in_game.active_champion,
        level,
        in_game.skill_ranks?,
        &meta.skill_order,
        &meta.skill_priority,
    )
}

fn skill_plan(in_game: &InGameState, meta: &MetaBuildData) -> Vec<SkillStep> {
    let level = in_game
        .players
        .iter()
        .find(|p| p.is_local_player)
        .map_or(1, |p| p.level);
    in_game.skill_ranks.map_or_default(|ranks| {
        upcoming_skills(
            &in_game.active_champion,
            level,
            ranks,
            &meta.skill_order,
            &meta.skill_priority,
        )
    })
}

fn lane_win_rate(gold: &TeamGoldSummary, db: &PatchDatabase, meta: &MetaBuildData) -> Option<f32> {
    let opponent = db.champion_by_name(&gold.lane_diff.as_ref()?.opponent_champion)?;
    meta.counters
        .iter()
        .find(|entry| entry.champion_id == opponent.id)
        .map(|entry| entry.win_rate)
}

fn local_owned_ids(in_game: &InGameState) -> Vec<u32> {
    in_game
        .players
        .iter()
        .find(|p| p.is_local_player)
        .map_or_default(|p| p.items.iter().map(|it| it.id).collect())
}

fn choose_target(
    in_game: &InGameState,
    map: GameMap,
    db: &PatchDatabase,
    choice: (&ItemizationAdvice, Option<u32>),
) -> Option<u32> {
    let (itemization, target_override) = choice;
    let owned = local_owned_ids(in_game);
    target_override
        .filter(|&id| db.can_purchase_item(id, &owned, map).is_ok())
        .or_else(|| {
            itemization
                .boots_recommendation
                .as_ref()
                .filter(|_| itemization.boots_due)
                .map(|b| b.item_id)
        })
        .or_else(|| itemization.recommended_items.first().map(|r| r.item_id))
        .or_else(|| itemization.boots_recommendation.as_ref().map(|b| b.item_id))
}

fn build_component_and_basket(
    in_game: &InGameState,
    map: GameMap,
    db: &PatchDatabase,
    eval: (&EnemyThreatProfile, &ItemizationAdvice),
    params: (i32, Option<u32>),
) -> (
    Option<ComponentOrderPlan>,
    Option<BackBasket>,
    Option<SellAdvice>,
) {
    let (threat, itemization) = eval;
    let (lane_diff, chosen_target) = params;
    let local_owned = local_owned_ids(in_game);
    let champion = db.champion_by_name(&in_game.active_champion);
    let comp_ctx = ComponentContext {
        owned_ids: &local_owned,
        champion,
        threat,
        lane_diff,
        game_time_sec: in_game.game_time_sec,
    };
    let component_order = chosen_target.and_then(|id| prioritize_components(&comp_ctx, db, id));
    let Some(target_item_id) = chosen_target else {
        return (component_order, None, None);
    };
    let basket_ctx = BackBasketContext {
        target_item_id,
        sitting_components: &itemization.sitting_components,
        current_gold: in_game.current_gold,
        free_item_slots: in_game.free_item_slots,
        map,
        component_ctx: comp_ctx,
    };
    let (basket, sale) = basket_after_starter_sale(&basket_ctx, db).map_or_else(
        || (solve_back_basket(&basket_ctx, db), None),
        |(basket, sale)| (basket, Some(sale)),
    );
    (component_order, Some(basket), sale)
}

fn basket_after_starter_sale(
    ctx: &BackBasketContext<'_>,
    db: &PatchDatabase,
) -> Option<(BackBasket, SellAdvice)> {
    if ctx.free_item_slots > 0 {
        return None;
    }
    let sale = sellable_starter(ctx.component_ctx.owned_ids, db)?;
    let mut rest = ctx.component_ctx.owned_ids.to_vec();
    let _ = consume_one(&mut rest, sale.item_id);
    let richer = BackBasketContext {
        current_gold: ctx.current_gold + sale.sell_gold,
        ..*ctx
    };
    let freed = solve_back_basket(
        &BackBasketContext {
            free_item_slots: 1,
            component_ctx: ComponentContext {
                owned_ids: &rest,
                ..ctx.component_ctx
            },
            ..richer
        },
        db,
    );
    let build_spend = |basket: &BackBasket| -> u32 {
        basket
            .items
            .iter()
            .filter(|item| item.kind != PurchaseKind::ControlWard)
            .map(|item| item.cost)
            .sum()
    };
    let slot_bound = build_spend(&freed) > build_spend(&solve_back_basket(&richer, db));
    slot_bound.then_some((freed, sale))
}

#[must_use]
pub fn meta_query_for_match(
    in_game: &InGameState,
    mode: GameMode,
    patch: String,
    elo: EloBracket,
    db: &PatchDatabase,
) -> MetaQuery {
    let local = in_game.players.iter().find(|p| p.is_local_player);
    let champ = db.champion_by_name(&in_game.active_champion);
    let champion_id = champ.map_or(0, |c| c.id);
    let champion_key = champ.map_or_else(|| in_game.active_champion.clone(), |c| c.key.clone());

    let raw_role = local.map_or("", |p| p.role.as_str());
    let (role, _) = resolve_lane_role(mode, raw_role, None, (&champion_key, champ, None));
    let ally_team = resolve_ally_team(&in_game.players);
    let norm_local_role = normalize_role(raw_role);

    let opponent_id = if role.is_aram_like() || norm_local_role.is_empty() {
        None
    } else {
        in_game
            .players
            .iter()
            .find(|p| {
                !p.team.eq_ignore_ascii_case(ally_team)
                    && normalize_role(&p.role) == norm_local_role
            })
            .and_then(|opp| db.champion_by_name(&opp.champion))
            .map(|c| c.id)
    };

    MetaQuery {
        patch,
        champion_id,
        champion_key,
        role,
        elo,
        opponent_id,
    }
}
