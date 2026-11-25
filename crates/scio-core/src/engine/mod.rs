pub mod components;
pub mod gold;
pub mod items;
pub mod threat;

#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};

use crate::config::EloBracket;
use crate::data::types::{GameMap, PatchDatabase};
use crate::engine::components::{
    BackBasket, BackBasketContext, ComponentContext, ComponentOrderPlan, prioritize_components,
    solve_back_basket,
};
use crate::engine::gold::{TeamGoldSummary, compute_team_gold, normalize_role, resolve_ally_team};
use crate::engine::items::{ItemizationAdvice, ItemizationContext, recommend_items};
use crate::engine::threat::{EnemyThreatProfile, compute_enemy_threat};
use crate::meta::types::{LaneRole, MetaBuildData, MetaQuery};
use crate::state::{GameMode, InGameState};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MatchDecision {
    pub gold: TeamGoldSummary,
    pub threat: EnemyThreatProfile,
    pub itemization: ItemizationAdvice,
    pub component_order: Option<ComponentOrderPlan>,
    pub back_basket: Option<BackBasket>,
}

#[must_use]
pub fn evaluate_match(
    in_game: &InGameState,
    mode: GameMode,
    db: &PatchDatabase,
    meta: &MetaBuildData,
) -> MatchDecision {
    evaluate_match_for_target(in_game, mode, db, meta, None)
}

#[must_use]
pub fn evaluate_match_for_target(
    in_game: &InGameState,
    mode: GameMode,
    db: &PatchDatabase,
    meta: &MetaBuildData,
    target_override: Option<u32>,
) -> MatchDecision {
    let map = GameMap::from_game_mode(mode);
    let gold = compute_team_gold(in_game, db, map);
    let threat = compute_enemy_threat(in_game, db, map);
    let lane_diff = gold.lane_diff.as_ref().map_or(0, |ld| ld.diff);

    let item_ctx = ItemizationContext {
        in_game,
        map,
        threat: &threat,
        lane_diff,
        meta,
    };
    let itemization = recommend_items(&item_ctx, db);

    let local_owned: Vec<u32> = in_game
        .players
        .iter()
        .find(|p| p.is_local_player)
        .map_or_default(|p| p.items.iter().map(|it| it.id).collect());
    let champion = db.champion_by_name(&in_game.active_champion);

    let chosen_target = target_override
        .filter(|&id| db.can_purchase_item(id, &local_owned, map).is_ok())
        .or_else(|| itemization.recommended_items.first().map(|r| r.item_id))
        .or_else(|| itemization.boots_recommendation.as_ref().map(|b| b.item_id));

    let comp_ctx = ComponentContext {
        owned_ids: &local_owned,
        champion,
        threat: &threat,
        lane_diff,
        game_time_sec: in_game.game_time_sec,
    };

    let component_order = chosen_target.and_then(|id| prioritize_components(&comp_ctx, db, id));
    let back_basket = chosen_target.map(|target_item_id| {
        let basket_ctx = BackBasketContext {
            target_item_id,
            sitting_components: &itemization.sitting_components,
            current_gold: in_game.current_gold,
            free_item_slots: in_game.free_item_slots,
            map,
            component_ctx: comp_ctx,
        };
        solve_back_basket(&basket_ctx, db)
    });

    MatchDecision {
        gold,
        threat,
        itemization,
        component_order,
        back_basket,
    }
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
    let role = lane_role_from_mode(mode, raw_role);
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

#[must_use]
pub fn lane_role_from_mode(mode: GameMode, raw_role: &str) -> LaneRole {
    match mode {
        GameMode::Aram => LaneRole::Aram,
        GameMode::AramMayhem => LaneRole::AramMayhem,
        GameMode::RankedSolo | GameMode::RankedFlex | GameMode::NormalDraft => {
            match normalize_role(raw_role) {
                "TOP" => LaneRole::Top,
                "JUNGLE" => LaneRole::Jungle,
                "BOTTOM" => LaneRole::Bottom,
                "UTILITY" => LaneRole::Support,
                _ => LaneRole::Mid,
            }
        }
    }
}
