use serde::{Deserialize, Serialize};

use crate::config::{ChampionPoolConfig, FlashKey};
use crate::data::types::{
    AramBalanceModifiers, ChampionArchetype, ChampionProfile, GameMap, PatchDatabase,
    known_champion_primary_role, normalize_lookup,
};
use crate::engine::build_pages::{BuildPage, build_pages};
use crate::engine::draft::DraftThreats;
use crate::engine::rune_adapt::{AdaptedRunePage, adapt_rune_page};
use crate::lcu::spells::arrange_spells;
use crate::meta::types::{LaneRole, MetaBuildData, RunePageRecommendation, weighted_meta_score};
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
    pub build_pages: Vec<BuildPage>,
    pub counters: Vec<ResolvedCounter>,
    pub aram_modifiers: Option<AramBalanceModifiers>,
    pub rune_pages: Vec<AdaptedRunePage>,
    pub launch_checks: Vec<String>,
}

#[derive(Debug, Clone, Copy)]
pub struct ChampSelectContext<'a> {
    pub db: &'a PatchDatabase,
    pub pool: &'a ChampionPoolConfig,
    pub opponent_override: Option<&'a str>,
    pub role_override: Option<LaneRole>,
    pub flash_key: FlashKey,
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

pub(crate) fn resolve_effective_opponent(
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

pub(crate) fn resolve_item(db: &PatchDatabase, id: u32) -> ResolvedItemRef {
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
}

pub(crate) fn resolve_items(db: &PatchDatabase, ids: &[u32]) -> Vec<ResolvedItemRef> {
    ids.iter().map(|&id| resolve_item(db, id)).collect()
}

#[must_use]
pub fn build_champ_select_bundle(
    cs: &ChampSelectState,
    mode: GameMode,
    mut meta: MetaBuildData,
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

    meta.summoner_spells = meta
        .summoner_spells
        .map(|spells| arrange_spells(spells, ctx.flash_key));
    let mut build_pages = build_pages(&meta, ctx.db, GameMap::from_game_mode(mode));
    for page in &mut build_pages {
        page.summoner_spells = page
            .summoner_spells
            .map(|spells| arrange_spells(spells, ctx.flash_key));
    }
    let starter_items = build_pages.first().map_or_else(
        || resolve_items(ctx.db, &meta.starter_items),
        |page| page.starter_items.clone(),
    );
    let counters = resolve_counters(resolved_role, &meta, opponent_meta, ctx.db, ctx.pool);
    let aram_modifiers = if matches!(mode, GameMode::Aram | GameMode::AramMayhem) {
        champ_profile.map(|champ| champ.aram_modifiers)
    } else {
        None
    };

    let threats = DraftThreats::from_draft(cs, ctx.db, opponent_id);
    let source_pages: Vec<&RunePageRecommendation> = if meta.rune_pages.is_empty() {
        meta.rune_page.iter().collect()
    } else {
        meta.rune_pages.iter().collect()
    };
    let rune_pages = source_pages
        .into_iter()
        .map(|page| adapt_rune_page(page, &threats))
        .collect();
    let launch_checks = launch_checks(cs, resolved_role, meta.summoner_spells);

    ChampSelectBundle {
        meta,
        resolved_role,
        role_overridden,
        opponent_id,
        opponent_name,
        opponent_overridden,
        starter_items,
        build_pages,
        counters,
        aram_modifiers,
        rune_pages,
        launch_checks,
    }
}

const SMITE: u32 = 11;
const TELEPORT: u32 = 12;

#[must_use]
pub fn launch_checks(
    cs: &ChampSelectState,
    role: LaneRole,
    recommended_spells: Option<[u32; 2]>,
) -> Vec<String> {
    let mut checks = Vec::new();
    let spells_known = !cs.spells.contains(&0);
    if !role.is_aram_like() && spells_known {
        if role == LaneRole::Jungle && !cs.spells.contains(&SMITE) {
            checks.push(String::from("Châtiment manquant pour la jungle"));
        }
        if role != LaneRole::Jungle
            && recommended_spells.is_some_and(|spells| spells.contains(&TELEPORT))
            && !cs.spells.contains(&TELEPORT)
        {
            checks.push(String::from("Téléportation manquante (recommandée)"));
        }
    }
    if let Some(imported) = &cs.imported_runes
        && cs.local_champion_id > 0
        && imported.champion_id != cs.local_champion_id
    {
        checks.push(format!(
            "Runes importées pour « {} », pas pour {}",
            imported.page_name, cs.local_champion
        ));
    }
    checks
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

#[cfg(test)]
mod tests {
    use super::launch_checks;
    use crate::meta::types::LaneRole;
    use crate::state::{ChampSelectState, ImportedRunes};

    #[test]
    fn launch_checks_flag_missing_spells_and_runes_imported_for_another_champion() {
        let mut cs = ChampSelectState {
            local_champion_id: 234,
            local_champion: String::from("Viego"),
            spells: [4, 14],
            imported_runes: Some(ImportedRunes {
                champion_id: 103,
                opponent_id: None,
                page_name: String::from("Scio • Ahri"),
                perk_ids: Vec::new(),
            }),
            ..ChampSelectState::default()
        };
        assert_eq!(
            launch_checks(&cs, LaneRole::Jungle, None),
            [
                "Châtiment manquant pour la jungle",
                "Runes importées pour « Scio • Ahri », pas pour Viego"
            ]
        );
        cs.imported_runes = None;
        assert_eq!(
            launch_checks(&cs, LaneRole::Top, Some([4, 12])),
            ["Téléportation manquante (recommandée)"]
        );
        assert_eq!(launch_checks(&cs, LaneRole::Aram, Some([4, 12])).len(), 0);
    }
}
