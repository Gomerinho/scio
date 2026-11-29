use serde::{Deserialize, Serialize};

use crate::config::ChampionPoolConfig;
use crate::data::types::{
    AramBalanceModifiers, ChampionArchetype, ChampionProfile, PatchDatabase,
    known_champion_primary_role, normalize_lookup,
};
use crate::engine::build_insight::{BuildInsight, build_style, describe_build_variants};
use crate::meta::types::{BuildVariant, ItemSlot, LaneRole, MetaBuildData, weighted_meta_score};
use crate::state::{ChampSelectState, GameMode};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResolvedItemRef {
    pub id: u32,
    pub name: String,
    pub total_gold: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResolvedBuildVariant {
    pub label: String,
    pub starter_items: Vec<ResolvedItemRef>,
    pub boots_items: Vec<ResolvedItemRef>,
    pub core_items: Vec<ResolvedItemRef>,
    pub summoner_spells: Option<[u32; 2]>,
    pub win_rate: f32,
    pub pick_rate: f32,
    pub games: u32,
    pub score: f32,
    pub insight: BuildInsight,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResolvedCounter {
    pub champion_id: u32,
    pub champion_name: String,
    pub win_rate: f32,
    pub pick_rate: f32,
    pub games: u32,
    pub score: f32,
    pub in_pool: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChampSelectBundle {
    pub meta: MetaBuildData,
    pub resolved_role: LaneRole,
    pub role_overridden: bool,
    pub opponent_id: Option<u32>,
    pub opponent_name: String,
    pub opponent_overridden: bool,
    pub starter_items: Vec<ResolvedItemRef>,
    pub core_items: Vec<ResolvedItemRef>,
    pub boots_items: Vec<ResolvedItemRef>,
    pub build_variants: Vec<ResolvedBuildVariant>,
    pub counters: Vec<ResolvedCounter>,
    pub aram_modifiers: Option<AramBalanceModifiers>,
}

#[derive(Debug, Clone, Copy)]
pub struct ChampSelectContext<'a> {
    pub db: &'a PatchDatabase,
    pub pool: &'a ChampionPoolConfig,
    pub opponent_override: Option<&'a str>,
    pub role_override: Option<LaneRole>,
}

#[must_use]
pub fn infer_primary_role(
    champion_name: &str,
    profile: Option<&ChampionProfile>,
    pool: Option<&ChampionPoolConfig>,
) -> LaneRole {
    if let Some(cfg) = pool {
        if let Some(role) = cfg.role_for_champion(champion_name) {
            return role;
        }
        if let Some(champ) = profile {
            if let Some(role) = cfg.role_for_champion(&champ.name) {
                return role;
            }
            if let Some(role) = cfg.role_for_champion(&champ.key) {
                return role;
            }
        }
    }
    if let Some(role) = profile.and_then(|champ| champ.primary_role)
        && !role.is_aram_like()
    {
        return role;
    }
    if let Some(role) = known_champion_primary_role(champion_name)
        .or_else(|| profile.and_then(|champ| known_champion_primary_role(&champ.key)))
    {
        return role;
    }
    if let Some(primary) = profile.and_then(|champ| champ.archetypes.first().copied()) {
        return match primary {
            ChampionArchetype::Marksman => LaneRole::Bottom,
            ChampionArchetype::Support => LaneRole::Support,
            ChampionArchetype::Fighter | ChampionArchetype::Tank => LaneRole::Top,
            ChampionArchetype::Mage | ChampionArchetype::Assassin => LaneRole::Mid,
        };
    }
    LaneRole::Mid
}

#[must_use]
pub fn resolve_lane_role(
    mode: GameMode,
    raw_role: &str,
    role_override: Option<LaneRole>,
    champion_hint: (&str, Option<&ChampionProfile>, Option<&ChampionPoolConfig>),
) -> (LaneRole, bool) {
    match mode {
        GameMode::Aram => return (LaneRole::Aram, false),
        GameMode::AramMayhem => return (LaneRole::AramMayhem, false),
        GameMode::RankedSolo | GameMode::RankedFlex | GameMode::NormalDraft => {}
    }
    let assigned = LaneRole::parse_rift_role(raw_role);
    let default_role = assigned
        .unwrap_or_else(|| infer_primary_role(champion_hint.0, champion_hint.1, champion_hint.2));
    if let Some(override_role) = role_override
        && !override_role.is_aram_like()
    {
        return (override_role, override_role != default_role);
    }
    (default_role, false)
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

fn resolve_items(db: &PatchDatabase, ids: &[u32]) -> Vec<ResolvedItemRef> {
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
}

fn resolve_build_variants(
    meta: &MetaBuildData,
    fallback_boots: &[u32],
    db: &PatchDatabase,
) -> Vec<ResolvedBuildVariant> {
    if !meta.build_variants.is_empty() {
        return meta
            .build_variants
            .iter()
            .zip(describe_build_variants(&meta.build_variants, db))
            .map(|(variant, insight)| resolve_single_variant(variant, insight, fallback_boots, db))
            .collect();
    }
    if meta.core_items.is_empty() {
        return Vec::new();
    }
    vec![ResolvedBuildVariant {
        label: String::from("Recommandé"),
        starter_items: resolve_items(db, &meta.starter_items),
        boots_items: resolve_items(db, fallback_boots),
        core_items: resolve_items(db, &meta.core_items),
        summoner_spells: meta.summoner_spells,
        win_rate: meta.baseline_win_rate,
        pick_rate: 0.0,
        games: 0,
        score: weighted_meta_score(meta.baseline_win_rate, 0.0, 0, meta.baseline_win_rate),
        insight: BuildInsight {
            style: build_style(&meta.core_items, db),
            ..BuildInsight::default()
        },
    }]
}

fn resolve_single_variant(
    variant: &BuildVariant,
    insight: BuildInsight,
    fallback_boots: &[u32],
    db: &PatchDatabase,
) -> ResolvedBuildVariant {
    let boots_ids = if variant.boots_items.is_empty() {
        fallback_boots
    } else {
        variant.boots_items.as_slice()
    };
    ResolvedBuildVariant {
        label: variant.label.clone(),
        starter_items: resolve_items(db, &variant.starter_items),
        boots_items: resolve_items(db, boots_ids),
        core_items: resolve_items(db, &variant.core_items),
        summoner_spells: variant.summoner_spells,
        win_rate: variant.win_rate,
        pick_rate: variant.pick_rate,
        games: variant.games,
        score: variant.score,
        insight,
    }
}

#[must_use]
pub fn build_champ_select_bundle(
    cs: &ChampSelectState,
    mode: GameMode,
    meta: MetaBuildData,
    opponent_meta: Option<&MetaBuildData>,
    ctx: ChampSelectContext<'_>,
) -> ChampSelectBundle {
    let champ_profile = ctx
        .db
        .champion_by_id(cs.local_champion_id)
        .or_else(|| ctx.db.champion_by_name(&cs.local_champion));
    let (resolved_role, role_overridden) = resolve_lane_role(
        mode,
        &cs.assigned_role,
        ctx.role_override,
        (&cs.local_champion, champ_profile, Some(ctx.pool)),
    );
    let (opponent_id, opponent_name, opponent_overridden) =
        resolve_effective_opponent(cs, ctx.db, ctx.opponent_override);

    let boot_ids: Vec<u32> = meta
        .slot_priors
        .get(&ItemSlot::Boots)
        .map_or_default(|list| list.iter().take(2).map(|st| st.item_id).collect());
    let build_variants = resolve_build_variants(&meta, &boot_ids, ctx.db);
    let counters = resolve_counters(resolved_role, &meta, opponent_meta, ctx.db, ctx.pool);
    let aram_modifiers = if matches!(mode, GameMode::Aram | GameMode::AramMayhem) {
        champ_profile.map(|champ| champ.aram_modifiers)
    } else {
        None
    };

    ChampSelectBundle {
        starter_items: resolve_items(ctx.db, &meta.starter_items),
        core_items: resolve_items(ctx.db, &meta.core_items),
        boots_items: resolve_items(ctx.db, &boot_ids),
        build_variants,
        meta,
        resolved_role,
        role_overridden,
        opponent_id,
        opponent_name,
        opponent_overridden,
        counters,
        aram_modifiers,
    }
}

fn resolve_counters(
    resolved_role: LaneRole,
    local_meta: &MetaBuildData,
    opponent_meta: Option<&MetaBuildData>,
    db: &PatchDatabase,
    pool: &ChampionPoolConfig,
) -> Vec<ResolvedCounter> {
    let role_pool: Vec<String> = pool
        .for_role(resolved_role.pool_key())
        .iter()
        .map(|name| normalize_lookup(name))
        .collect();
    let (source_counters, from_opponent, baseline_wr) = match opponent_meta {
        Some(opp) if opp.counters.is_empty() => return Vec::new(),
        Some(opp) => (&opp.counters, true, opp.baseline_win_rate),
        None => (&local_meta.counters, false, local_meta.baseline_win_rate),
    };

    let mut out: Vec<ResolvedCounter> = source_counters
        .iter()
        .map(|entry| {
            let champion_name = db.champion_by_id(entry.champion_id).map_or_else(
                || format!("Champion #{}", entry.champion_id),
                |c| c.name.clone(),
            );
            let norm = normalize_lookup(&champion_name);
            let in_pool = from_opponent && role_pool.iter().any(|p| p == &norm);
            let win_rate = if from_opponent {
                (1.0 - entry.win_rate).clamp(0.0, 1.0)
            } else {
                entry.win_rate
            };
            let score = if entry.score > 0.0 {
                entry.score
            } else {
                weighted_meta_score(
                    (1.0 - entry.win_rate).clamp(0.0, 1.0),
                    entry.pick_rate,
                    entry.games,
                    1.0 - baseline_wr,
                )
            };
            ResolvedCounter {
                champion_id: entry.champion_id,
                champion_name,
                win_rate,
                pick_rate: entry.pick_rate,
                games: entry.games,
                score,
                in_pool,
            }
        })
        .collect();

    out.sort_by(|a, b| {
        b.in_pool
            .cmp(&a.in_pool)
            .then_with(|| b.score.total_cmp(&a.score))
            .then_with(|| b.games.cmp(&a.games))
    });
    out
}
