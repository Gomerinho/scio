pub mod components;
pub mod gold;
pub mod items;
pub mod summoners;
pub mod threat;

#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};

use crate::config::{ChampionPoolConfig, EloBracket};
use crate::data::types::{AramBalanceModifiers, GameMap, PatchDatabase, normalize_lookup};
use crate::engine::components::{
    BackBasket, BackBasketContext, ComponentContext, ComponentOrderPlan, prioritize_components,
    solve_back_basket,
};
use crate::engine::gold::{TeamGoldSummary, compute_team_gold, normalize_role, resolve_ally_team};
use crate::engine::items::{ItemizationAdvice, ItemizationContext, recommend_items};
use crate::engine::summoners::{EnemySummonerCooldowns, compute_enemy_summoners};
use crate::engine::threat::{EnemyThreatProfile, compute_enemy_threat};
use crate::meta::mayhem::{MayhemPickAdvice, evaluate_offered_augments};
use crate::meta::types::{ItemSlot, LaneRole, MetaBuildData, MetaQuery, SkillKey};
use crate::state::{ChampSelectState, GameMode, InGameState};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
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
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResolvedItemRef {
    pub id: u32,
    pub name: String,
    pub total_gold: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResolvedCounter {
    pub champion_id: u32,
    pub champion_name: String,
    pub win_rate: f32,
    pub games: u32,
    pub in_pool: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChampSelectBundle {
    pub meta: MetaBuildData,
    pub opponent_id: Option<u32>,
    pub opponent_name: String,
    pub opponent_overridden: bool,
    pub starter_items: Vec<ResolvedItemRef>,
    pub core_items: Vec<ResolvedItemRef>,
    pub boots_items: Vec<ResolvedItemRef>,
    pub counters: Vec<ResolvedCounter>,
    pub aram_modifiers: Option<AramBalanceModifiers>,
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
    let itemization = recommend_items(
        &ItemizationContext {
            in_game,
            map,
            threat: &threat,
            lane_diff,
            meta,
        },
        db,
    );
    let (component_order, back_basket) = build_component_and_basket(
        in_game,
        map,
        db,
        (&threat, &itemization),
        (lane_diff, target_override),
    );
    let enemy_summoners = compute_enemy_summoners(in_game, map);
    let mayhem_advice = in_game.mayhem.as_ref().map(|mayhem| {
        evaluate_offered_augments(
            &in_game.active_champion,
            &mayhem.offered_augments,
            &mayhem.picked_augments,
            mayhem.rerolls_remaining,
            (Some(&threat), Some(db)),
        )
    });

    MatchDecision {
        gold,
        threat,
        itemization,
        component_order,
        back_basket,
        enemy_summoners,
        skill_priority: meta.skill_priority.clone(),
        skill_order: meta.skill_order.clone(),
        mayhem_advice,
    }
}

fn build_component_and_basket(
    in_game: &InGameState,
    map: GameMap,
    db: &PatchDatabase,
    eval: (&EnemyThreatProfile, &ItemizationAdvice),
    params: (i32, Option<u32>),
) -> (Option<ComponentOrderPlan>, Option<BackBasket>) {
    let (threat, itemization) = eval;
    let (lane_diff, target_override) = params;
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
        threat,
        lane_diff,
        game_time_sec: in_game.game_time_sec,
    };
    let component_order = chosen_target.and_then(|id| prioritize_components(&comp_ctx, db, id));
    let back_basket = chosen_target.map(|target_item_id| {
        solve_back_basket(
            &BackBasketContext {
                target_item_id,
                sitting_components: &itemization.sitting_components,
                current_gold: in_game.current_gold,
                free_item_slots: in_game.free_item_slots,
                map,
                component_ctx: comp_ctx,
            },
            db,
        )
    });
    (component_order, back_basket)
}

fn resolve_effective_opponent(
    cs: &ChampSelectState,
    db: &PatchDatabase,
    opponent_override_name: Option<&str>,
) -> (Option<u32>, String, bool) {
    let trimmed = opponent_override_name
        .map(str::trim)
        .filter(|name| !name.is_empty());
    let override_id = trimmed
        .and_then(|name| db.champion_by_name(name))
        .map(|champ| champ.id);
    let opponent_id = override_id.or(cs.detected_opponent_id);
    let overridden = trimmed.is_some_and(|name| !name.eq_ignore_ascii_case(&cs.detected_opponent));
    let name = trimmed.map_or_else(
        || {
            opponent_id
                .and_then(|id| db.champion_by_id(id))
                .map_or_else(|| cs.detected_opponent.clone(), |c| c.name.clone())
        },
        |raw| {
            override_id
                .and_then(|id| db.champion_by_id(id))
                .map_or_else(|| raw.to_owned(), |c| c.name.clone())
        },
    );
    (opponent_id, name, overridden)
}

#[must_use]
pub fn build_champ_select_bundle(
    cs: &ChampSelectState,
    mode: GameMode,
    meta: MetaBuildData,
    opponent_meta: Option<&MetaBuildData>,
    context: (&PatchDatabase, &ChampionPoolConfig, Option<&str>),
) -> ChampSelectBundle {
    let (db, pool, opponent_override_name) = context;
    let (opponent_id, opponent_name, opponent_overridden) =
        resolve_effective_opponent(cs, db, opponent_override_name);

    let resolve_items = |ids: &[u32]| -> Vec<ResolvedItemRef> {
        ids.iter()
            .copied()
            .map(|id| {
                db.item(id).map_or_else(
                    || ResolvedItemRef {
                        id,
                        name: format!("Item #{id}"),
                        total_gold: 0,
                    },
                    |entry| ResolvedItemRef {
                        id,
                        name: entry.name.clone(),
                        total_gold: entry.gold.total,
                    },
                )
            })
            .collect()
    };

    let boot_ids: Vec<u32> = meta
        .slot_priors
        .get(&ItemSlot::Boots)
        .map_or_default(|list| list.iter().take(2).map(|st| st.item_id).collect());
    let counters = resolve_counters(cs, &meta, opponent_meta, db, pool);
    let aram_modifiers = if matches!(mode, GameMode::Aram | GameMode::AramMayhem) {
        db.champion_by_id(cs.local_champion_id)
            .or_else(|| db.champion_by_name(&cs.local_champion))
            .map(|champ| champ.aram_modifiers)
    } else {
        None
    };

    ChampSelectBundle {
        starter_items: resolve_items(&meta.starter_items),
        core_items: resolve_items(&meta.core_items),
        boots_items: resolve_items(&boot_ids),
        meta,
        opponent_id,
        opponent_name,
        opponent_overridden,
        counters,
        aram_modifiers,
    }
}

fn resolve_counters(
    cs: &ChampSelectState,
    local_meta: &MetaBuildData,
    opponent_meta: Option<&MetaBuildData>,
    db: &PatchDatabase,
    pool: &ChampionPoolConfig,
) -> Vec<ResolvedCounter> {
    let role_pool: Vec<String> = pool
        .for_role(&cs.assigned_role)
        .iter()
        .map(|name| normalize_lookup(name))
        .collect();
    let (source_counters, invert_wr) = opponent_meta
        .filter(|opp| !opp.counters.is_empty())
        .map_or((&local_meta.counters, false), |opp| (&opp.counters, true));

    let mut out: Vec<ResolvedCounter> = source_counters
        .iter()
        .map(|entry| {
            let champion_name = db.champion_by_id(entry.champion_id).map_or_else(
                || format!("Champion #{}", entry.champion_id),
                |c| c.name.clone(),
            );
            let norm = normalize_lookup(&champion_name);
            let in_pool = role_pool.iter().any(|p| p == &norm);
            let win_rate = if invert_wr {
                (1.0 - entry.win_rate).clamp(0.0, 1.0)
            } else {
                entry.win_rate
            };
            ResolvedCounter {
                champion_id: entry.champion_id,
                champion_name,
                win_rate,
                games: entry.games,
                in_pool,
            }
        })
        .collect();

    out.sort_by(|a, b| {
        b.in_pool
            .cmp(&a.in_pool)
            .then_with(|| b.win_rate.total_cmp(&a.win_rate))
    });
    out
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
