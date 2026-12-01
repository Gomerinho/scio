use std::collections::BTreeSet;

use crate::config::EloBracket;
use crate::data::builtin::builtin_fallback_db;
use crate::data::types::{GameMap, ItemTier, PatchDatabase};
use crate::engine::build_pages::{BuildPage, build_pages};
use crate::engine::components::{ComponentContext, PurchaseKind, prioritize_components};
use crate::engine::items::SittingComponentKind;
use crate::engine::tests::{
    ahri_meta, bruiser_meta, build_meta, fixture_db, heavy_ap_enemies, jinx_meta, kayle_aram_meta,
    kayle_crit_enemies, make_in_game, player, stat, zed_meta,
};
use crate::engine::threat::compute_enemy_threat;
use crate::engine::{
    BuildSelection, MatchDecision, evaluate_match, evaluate_with_pages, meta_query_for_match,
};
use crate::error::CoreError;
use crate::meta::fallback::{NoopLcuRuneProvider, build_fallback_meta};
use crate::meta::types::{ItemSlot, LaneRole, MetaBuildData};
use crate::state::{GameMode, PlayerSnapshot};

const PURE_TANK_CAPSTONES: [u32; 3] = [3143, 6665, 2504];

struct PlayerCase {
    label: &'static str,
    champion: &'static str,
    rift_role: &'static str,
    level: u8,
    items: &'static [u32],
    meta: MetaBuildData,
    rift_pages: Vec<BuildPage>,
    aram_pages: Vec<BuildPage>,
    forbids_pure_tank: bool,
    expects_anti_heal: bool,
    blocks_boots: bool,
}

struct CaseSpec {
    id: (&'static str, &'static str, &'static str),
    level: u8,
    items: &'static [u32],
    meta: fn() -> MetaBuildData,
    flags: (bool, bool, bool),
}

struct EnemyRow {
    id: (&'static str, &'static str),
    lvl: u8,
    kda: (u16, u16, u16, u16),
    items: &'static [u32],
}

fn soraka_trusted_meta() -> MetaBuildData {
    build_meta(
        16,
        LaneRole::Support,
        vec![6617, 3065, 3165],
        &[
            (ItemSlot::Boots, vec![stat(3158, 0.53, 0.70)]),
            (ItemSlot::Slot1, vec![stat(6617, 0.55, 0.70)]),
            (ItemSlot::Slot2, vec![stat(3065, 0.54, 0.40)]),
            (
                ItemSlot::Slot3,
                vec![
                    stat(3165, 0.53, 0.30),
                    stat(3102, 0.53, 0.20),
                    stat(3157, 0.52, 0.15),
                ],
            ),
        ],
    )
}

fn tank_trusted_meta() -> MetaBuildData {
    let late = vec![
        stat(3065, 0.53, 0.35),
        stat(3068, 0.52, 0.25),
        stat(3075, 0.53, 0.20),
        stat(3143, 0.54, 0.15),
    ];
    build_meta(
        36,
        LaneRole::Top,
        vec![3084, 3083, 3065],
        &[
            (ItemSlot::Boots, vec![stat(3047, 0.52, 0.60)]),
            (ItemSlot::Slot1, vec![stat(3084, 0.53, 0.65)]),
            (ItemSlot::Slot2, vec![stat(3083, 0.53, 0.55)]),
            (ItemSlot::Slot3, late.clone()),
            (ItemSlot::Slot4, late.clone()),
            (ItemSlot::Slot5, late),
        ],
    )
}

fn yasuo_meta() -> MetaBuildData {
    let late = vec![
        stat(6676, 0.530, 0.24),
        stat(3072, 0.545, 0.16),
        stat(6333, 0.540, 0.18),
        stat(3026, 0.535, 0.14),
    ];
    build_meta(
        157,
        LaneRole::Mid,
        vec![3153, 6673, 3031],
        &[
            (ItemSlot::Boots, vec![stat(3006, 0.53, 0.75)]),
            (ItemSlot::Slot1, vec![stat(3153, 0.53, 0.55)]),
            (ItemSlot::Slot2, vec![stat(6673, 0.54, 0.45)]),
            (ItemSlot::Slot3, vec![stat(3031, 0.55, 0.50)]),
            (ItemSlot::Slot4, late.clone()),
            (ItemSlot::Slot5, late),
        ],
    )
}

fn enriched_jinx_meta() -> MetaBuildData {
    let mut meta = jinx_meta();
    let late = vec![
        stat(6676, 0.535, 0.24),
        stat(6673, 0.530, 0.20),
        stat(3072, 0.540, 0.16),
        stat(3033, 0.542, 0.20),
        stat(3026, 0.535, 0.12),
    ];
    let _ = meta.slot_priors.insert(ItemSlot::Slot4, late.clone());
    let _ = meta.slot_priors.insert(ItemSlot::Slot5, late);
    meta
}

fn cassio_meta() -> MetaBuildData {
    let mut meta = ahri_meta();
    meta.champion_id = 69;
    meta
}

fn enriched_bruiser_meta() -> MetaBuildData {
    let mut meta = bruiser_meta();
    meta.slot_priors
        .entry(ItemSlot::Slot3)
        .or_default()
        .extend([stat(6609, 0.535, 0.15), stat(6333, 0.545, 0.22)]);
    meta
}

const CASE_SPECS: &[CaseSpec] = &[
    CaseSpec {
        id: ("ahri_s3", "Ahri", "MID"),
        level: 14,
        items: &[3020, 3118, 4645],
        meta: ahri_meta,
        flags: (true, true, false),
    },
    CaseSpec {
        id: ("ahri_s5_pure", "Ahri", "MID"),
        level: 18,
        items: &[3020, 3118, 4645, 3089, 3135],
        meta: ahri_meta,
        flags: (true, true, false),
    },
    CaseSpec {
        id: ("ahri_s5_hp", "Ahri", "MID"),
        level: 18,
        items: &[3020, 3118, 6653, 3165, 3157],
        meta: ahri_meta,
        flags: (true, false, false),
    },
    CaseSpec {
        id: ("cassio_s5", "Cassiopeia", "MID"),
        level: 18,
        items: &[3118, 4645, 3089, 6653],
        meta: cassio_meta,
        flags: (true, true, true),
    },
    CaseSpec {
        id: ("zed_s5", "Zed", "MID"),
        level: 18,
        items: &[3158, 6697, 6692, 6676, 6694],
        meta: zed_meta,
        flags: (true, false, false),
    },
    CaseSpec {
        id: ("jinx_s4_crit", "Jinx", "BOTTOM"),
        level: 16,
        items: &[3006, 3032, 3031, 3036],
        meta: enriched_jinx_meta,
        flags: (true, false, false),
    },
    CaseSpec {
        id: ("jinx_s5_crit100", "Jinx", "BOTTOM"),
        level: 18,
        items: &[3006, 3032, 3031, 3036, 3046],
        meta: enriched_jinx_meta,
        flags: (false, false, false),
    },
    CaseSpec {
        id: ("kayle_s5_onhit", "Kayle", "TOP"),
        level: 18,
        items: &[3006, 3153, 3124, 3091, 3302, 1028],
        meta: kayle_aram_meta,
        flags: (false, false, false),
    },
    CaseSpec {
        id: ("kayle_s5_ap", "Kayle", "TOP"),
        level: 18,
        items: &[3020, 3115, 3089, 4645, 2510],
        meta: kayle_aram_meta,
        flags: (true, false, false),
    },
    CaseSpec {
        id: ("renekton_s4_sterak", "Renekton", "TOP"),
        level: 16,
        items: &[3047, 6692, 3071, 3053],
        meta: enriched_bruiser_meta,
        flags: (false, true, false),
    },
    CaseSpec {
        id: ("mundo_s4_tank", "Dr. Mundo", "TOP"),
        level: 16,
        items: &[3047, 3084, 3083, 3065],
        meta: tank_trusted_meta,
        flags: (false, true, false),
    },
    CaseSpec {
        id: ("soraka_s5_enchanter", "Soraka", "UTILITY"),
        level: 18,
        items: &[3158, 6617, 3065, 3165, 3083],
        meta: soraka_trusted_meta,
        flags: (true, false, false),
    },
    CaseSpec {
        id: ("yasuo_s4_crit100", "Yasuo", "MID"),
        level: 16,
        items: &[3006, 3153, 6673, 3031],
        meta: yasuo_meta,
        flags: (false, false, false),
    },
];

const ENEMY_GROUPS: &[(&str, &[EnemyRow])] = &[
    (
        "calm_balanced",
        &[
            EnemyRow {
                id: ("Dr. Mundo", "TOP"),
                lvl: 15,
                kda: (3, 4, 4, 180),
                items: &[3084, 3083],
            },
            EnemyRow {
                id: ("Soraka", "UTILITY"),
                lvl: 14,
                kda: (1, 4, 10, 25),
                items: &[6617],
            },
            EnemyRow {
                id: ("Ahri", "MID"),
                lvl: 15,
                kda: (3, 4, 5, 180),
                items: &[3118, 3020],
            },
        ],
    ),
    (
        "heavy_physical_no_leth",
        &[
            EnemyRow {
                id: ("Renekton", "TOP"),
                lvl: 17,
                kda: (7, 4, 6, 210),
                items: &[3071, 3053, 3047],
            },
            EnemyRow {
                id: ("Aatrox", "JUNGLE"),
                lvl: 17,
                kda: (8, 4, 6, 200),
                items: &[3071, 3053, 3047],
            },
            EnemyRow {
                id: ("Garen", "MID"),
                lvl: 17,
                kda: (6, 4, 6, 200),
                items: &[3071, 3053, 3047],
            },
        ],
    ),
    (
        "mixed_burst",
        &[
            EnemyRow {
                id: ("Zed", "MID"),
                lvl: 18,
                kda: (12, 3, 5, 220),
                items: &[6697, 6692, 3158],
            },
            EnemyRow {
                id: ("Syndra", "BOTTOM"),
                lvl: 18,
                kda: (11, 3, 6, 210),
                items: &[6655, 4645, 3089, 3020],
            },
            EnemyRow {
                id: ("Renekton", "TOP"),
                lvl: 18,
                kda: (8, 4, 8, 200),
                items: &[6692, 3071, 3053, 3047],
            },
        ],
    ),
    (
        "heavy_healing",
        &[
            EnemyRow {
                id: ("Aatrox", "TOP"),
                lvl: 16,
                kda: (8, 2, 4, 210),
                items: &[6692, 3071],
            },
            EnemyRow {
                id: ("Soraka", "UTILITY"),
                lvl: 15,
                kda: (1, 1, 18, 20),
                items: &[6617, 3083],
            },
            EnemyRow {
                id: ("Vladimir", "MID"),
                lvl: 16,
                kda: (7, 2, 5, 200),
                items: &[4645, 3089, 3020],
            },
        ],
    ),
    (
        "double_armor_hp_tank",
        &[
            EnemyRow {
                id: ("Dr. Mundo", "TOP"),
                lvl: 17,
                kda: (6, 2, 6, 210),
                items: &[3084, 3083, 3068, 3075],
            },
            EnemyRow {
                id: ("Tahm Kench", "UTILITY"),
                lvl: 16,
                kda: (3, 2, 14, 70),
                items: &[3084, 3068, 3075],
            },
        ],
    ),
    (
        "heavy_cc_suppression",
        &[
            EnemyRow {
                id: ("Malzahar", "MID"),
                lvl: 16,
                kda: (6, 2, 8, 200),
                items: &[6653, 3020],
            },
            EnemyRow {
                id: ("Nautilus", "UTILITY"),
                lvl: 15,
                kda: (1, 3, 18, 45),
                items: &[3068, 3111],
            },
            EnemyRow {
                id: ("Syndra", "TOP"),
                lvl: 16,
                kda: (7, 3, 7, 200),
                items: &[6655, 4645, 3020],
            },
        ],
    ),
];

fn player_cases(db: &PatchDatabase) -> Vec<PlayerCase> {
    CASE_SPECS
        .iter()
        .map(|spec| {
            let meta = (spec.meta)();
            let rift_pages = build_pages(&meta, db, GameMap::SummonersRift);
            let aram_pages = build_pages(&meta, db, GameMap::HowlingAbyss);
            PlayerCase {
                label: spec.id.0,
                champion: spec.id.1,
                rift_role: spec.id.2,
                level: spec.level,
                items: spec.items,
                meta,
                rift_pages,
                aram_pages,
                forbids_pure_tank: spec.flags.0,
                expects_anti_heal: spec.flags.1,
                blocks_boots: spec.flags.2,
            }
        })
        .collect()
}

fn enemy_comps() -> Vec<(&'static str, Vec<PlayerSnapshot>)> {
    let mut comps: Vec<(&'static str, Vec<PlayerSnapshot>)> = ENEMY_GROUPS
        .iter()
        .map(|&(name, rows)| {
            let list = rows
                .iter()
                .map(|r| player((r.id.0, "CHAOS", r.id.1), r.lvl, r.kda, r.items, false))
                .collect();
            (name, list)
        })
        .collect();
    comps.push(("quad_crit_ad", kayle_crit_enemies()));
    comps.push(("heavy_ap", heavy_ap_enemies()));
    comps
}

fn find_comp<'a>(
    comps: &'a [(&str, Vec<PlayerSnapshot>)],
    name: &str,
) -> Result<&'a [PlayerSnapshot], CoreError> {
    comps
        .iter()
        .find(|(k, _)| *k == name)
        .map(|(_, list)| list.as_slice())
        .ok_or(CoreError::OfflineCacheUnavailable)
}

fn eval_with_items(
    case: &PlayerCase,
    items: &[u32],
    enemies: &[PlayerSnapshot],
    params: (GameMode, u32),
    db: &PatchDatabase,
) -> MatchDecision {
    let (mode, gold) = params;
    let (role, pages) = if matches!(mode, GameMode::Aram | GameMode::AramMayhem) {
        ("", case.aram_pages.clone())
    } else {
        (case.rift_role, case.rift_pages.clone())
    };
    let free_slots = u8::try_from(6_usize.saturating_sub(items.len())).unwrap_or(0);
    let mut players = vec![player(
        (case.champion, "ORDER", role),
        case.level,
        (7, 4, 9, 220),
        items,
        true,
    )];
    players.extend_from_slice(enemies);
    let game = make_in_game(case.champion, 1800, gold, free_slots, players);
    evaluate_with_pages(
        (&game, mode),
        (db, &case.meta),
        (pages, BuildSelection::default()),
    )
}

fn eval_case(
    case: &PlayerCase,
    enemies: &[PlayerSnapshot],
    mode: GameMode,
    gold: u32,
    db: &PatchDatabase,
) -> MatchDecision {
    eval_with_items(case, case.items, enemies, (mode, gold), db)
}

fn assert_recs_legal(
    decision: &MatchDecision,
    case: &PlayerCase,
    context: (&str, GameMode, &PatchDatabase),
) {
    let (comp_name, mode, db) = context;
    let map = GameMap::from_game_mode(mode);
    let mut seen = BTreeSet::new();
    for rec in &decision.itemization.recommended_items {
        assert!(
            seen.insert(rec.item_id),
            "{}/{comp_name}: doublon {}",
            case.label,
            rec.item_id
        );
        assert!(rec.score.is_finite() && (0.0..=1.5).contains(&rec.score));
        assert!(rec.remaining_cost <= rec.total_gold);
        assert!(db.can_purchase_item(rec.item_id, case.items, map).is_ok());
        assert!(
            db.item(rec.item_id)
                .is_some_and(|e| e.tier == ItemTier::Legendary)
        );
        if case.forbids_pure_tank {
            assert!(
                !PURE_TANK_CAPSTONES.contains(&rec.item_id),
                "{}/{comp_name} ({mode:?}): tank pur {} interdit",
                case.label,
                rec.item_id
            );
        }
    }
}

fn assert_sittings_legal(
    decision: &MatchDecision,
    case: &PlayerCase,
    mode: GameMode,
    db: &PatchDatabase,
) {
    let map = GameMap::from_game_mode(mode);
    for sitting in &decision.itemization.sitting_components {
        assert!(
            db.can_purchase_item(sitting.item_id, case.items, map)
                .is_ok()
        );
        if let Some(upgrade) = sitting.upgrades_into {
            assert!(
                db.can_purchase_item(upgrade, case.items, map).is_ok(),
                "{}: sitting {} pointe vers un upgrade illégal {upgrade}",
                case.label,
                sitting.item_id
            );
        }
    }
}

fn assert_boots_and_basket(
    decision: &MatchDecision,
    case: &PlayerCase,
    mode: GameMode,
    db: &PatchDatabase,
) {
    let map = GameMap::from_game_mode(mode);
    if case.blocks_boots {
        assert_eq!(decision.itemization.boots_recommendation, None);
        assert_eq!(decision.itemization.boots_candidates.len(), 0);
        assert!(decision.build_pages.iter().all(|page| page.boots.is_none()));
    }
    assert_sittings_legal(decision, case, mode, db);
    if let Some(basket) = &decision.back_basket {
        assert!(basket.spent_gold <= basket.starting_gold);
        assert_eq!(
            basket.spent_gold + basket.remaining_gold,
            basket.starting_gold
        );
        assert!(basket.free_slots_after <= 6);
        let delta_sum: i16 = basket.items.iter().map(|i| i16::from(i.slot_delta)).sum();
        assert_eq!(
            i16::from(basket.free_slots_before) - delta_sum,
            i16::from(basket.free_slots_after)
        );
        for item in &basket.items {
            if map == GameMap::HowlingAbyss {
                assert_ne!(item.kind, PurchaseKind::ControlWard);
            }
            assert!(
                db.item(item.item_id)
                    .is_some_and(|e| e.gold.purchasable && e.maps.allows(map))
            );
        }
    }
}

#[test]
fn invariant_legality_basket_and_archetype_guards_across_full_matrix() -> Result<(), CoreError> {
    let db = fixture_db()?;
    let cases = player_cases(&db);
    let comps = enemy_comps();
    for case in &cases {
        for (comp_name, enemies) in &comps {
            for mode in [GameMode::RankedSolo, GameMode::Aram] {
                let decision = eval_case(case, enemies, mode, 1650, &db);
                assert_recs_legal(&decision, case, (comp_name, mode, &db));
                assert_boots_and_basket(&decision, case, mode, &db);
            }
        }
    }
    Ok(())
}

#[test]
fn invariant_recommended_slot5_item_is_never_immediately_marked_for_sale() -> Result<(), CoreError>
{
    let db = fixture_db()?;
    let cases = player_cases(&db);
    let comps = enemy_comps();
    for case in cases
        .iter()
        .filter(|c| c.items.len() >= 5 && !c.blocks_boots)
    {
        for (comp_name, enemies) in &comps {
            let before = eval_case(case, enemies, GameMode::RankedSolo, 3500, &db);
            let Some(top) = before.itemization.recommended_items.first() else {
                continue;
            };
            let mut equipped = case.items.to_vec();
            if equipped.len() >= 6 {
                let _ = equipped.pop();
            }
            equipped.push(top.item_id);
            let after =
                eval_with_items(case, &equipped, enemies, (GameMode::RankedSolo, 3500), &db);
            assert!(
                after
                    .itemization
                    .sell_advice
                    .as_ref()
                    .is_none_or(|sell| sell.item_id != top.item_id),
                "{}/{comp_name}: recommande {} puis conseille aussitôt de le vendre",
                case.label,
                top.item_id
            );
        }
    }
    Ok(())
}

#[test]
fn invariant_buying_component_of_top_target_never_flips_to_less_invested_sibling()
-> Result<(), CoreError> {
    let db = fixture_db()?;
    let cases = player_cases(&db);
    let comps = enemy_comps();
    for case in cases.iter().filter(|c| c.items.len() <= 5) {
        for (comp_name, enemies) in &comps {
            let before = eval_case(case, enemies, GameMode::RankedSolo, 1500, &db);
            let Some(top) = before.itemization.recommended_items.first() else {
                continue;
            };
            let Some(&comp_id) = db.item(top.item_id).and_then(|e| e.from.first()) else {
                continue;
            };
            let mut with_comp = case.items.to_vec();
            with_comp.push(comp_id);
            let after =
                eval_with_items(case, &with_comp, enemies, (GameMode::RankedSolo, 600), &db);
            let Some(next_top) = after.itemization.recommended_items.first() else {
                continue;
            };
            if next_top.item_id != top.item_id {
                let top_spent = db
                    .item(top.item_id)
                    .zip(db.remaining_cost(top.item_id, &with_comp))
                    .map_or(0, |(e, rem)| e.gold.total.saturating_sub(rem));
                let next_spent = next_top.total_gold.saturating_sub(next_top.remaining_cost);
                assert!(
                    next_spent > top_spent,
                    "{}/{comp_name}: composant {comp_id} de {} bascule vers {} ({next_spent} <= {top_spent})",
                    case.label,
                    top.item_id,
                    next_top.item_id
                );
            }
        }
    }
    Ok(())
}

fn check_monotonic_pair(
    case: &PlayerCase,
    base_enemies: &[PlayerSnapshot],
    stressed_enemies: &[PlayerSnapshot],
    items: &[u32],
    db: &PatchDatabase,
) {
    let base_recs = eval_case(case, base_enemies, GameMode::RankedSolo, 2000, db)
        .itemization
        .recommended_items;
    let stressed_recs = eval_case(case, stressed_enemies, GameMode::RankedSolo, 2000, db)
        .itemization
        .recommended_items;
    for &id in items {
        let base = base_recs
            .iter()
            .find(|r| r.item_id == id)
            .map(|r| r.threat_match_score);
        let stressed = stressed_recs
            .iter()
            .find(|r| r.item_id == id)
            .map(|r| r.threat_match_score);
        if let (Some(before), Some(after)) = (base, stressed) {
            assert!(
                after >= before,
                "{}: {id} baisse ({after} < {before})",
                case.label
            );
        }
    }
}

#[test]
fn invariant_threat_monotonicity_raises_matching_defensive_and_antiheal_scores()
-> Result<(), CoreError> {
    let db = fixture_db()?;
    let comps = enemy_comps();
    let calm = find_comp(&comps, "calm_balanced")?;
    let crit_ad = find_comp(&comps, "quad_crit_ad")?;
    let heavy_ap = find_comp(&comps, "heavy_ap")?;
    let heavy_heal = find_comp(&comps, "heavy_healing")?;
    for case in &player_cases(&db) {
        check_monotonic_pair(case, calm, crit_ad, &[3157, 6333, 3026, 3143], &db);
        check_monotonic_pair(case, calm, heavy_ap, &[3102, 3156, 2504], &db);
        check_monotonic_pair(case, calm, heavy_heal, &[3165, 3033, 6609, 3075], &db);
    }
    Ok(())
}

#[test]
fn invariant_heavy_healing_triggers_legal_antiheal_sitting_across_archetypes()
-> Result<(), CoreError> {
    let db = fixture_db()?;
    let comps = enemy_comps();
    let healers = find_comp(&comps, "heavy_healing")?;
    let cases = player_cases(&db);
    for case in cases.iter().filter(|c| c.expects_anti_heal) {
        let dec = eval_case(case, healers, GameMode::RankedSolo, 1200, &db);
        assert!(
            dec.itemization
                .sitting_components
                .iter()
                .any(|s| s.kind == SittingComponentKind::AntiHeal),
            "{}: aucun composant anti-heal 800 po face aux soigneurs",
            case.label
        );
    }
    if let Some(jinx) = cases.iter().find(|c| c.label == "jinx_s4_crit") {
        let dec = eval_case(jinx, healers, GameMode::RankedSolo, 1200, &db);
        let anti = dec
            .itemization
            .sitting_components
            .iter()
            .find(|s| s.kind == SittingComponentKind::AntiHeal)
            .ok_or(CoreError::OfflineCacheUnavailable)?;
        assert_eq!(anti.item_id, 3123);
        assert_eq!(anti.upgrades_into, None);
    }
    Ok(())
}

#[test]
fn invariant_dual_resist_component_order_matches_damage_skew() -> Result<(), CoreError> {
    let db = fixture_db()?;
    let comps = enemy_comps();
    let first_jaksho_comp = |name: &str| -> Result<Option<u32>, CoreError> {
        let mut players = vec![player(
            ("Kayle", "ORDER", "TOP"),
            18,
            (8, 4, 8, 220),
            &[1028],
            true,
        )];
        players.extend_from_slice(find_comp(&comps, name)?);
        let threat = compute_enemy_threat(
            &make_in_game("Kayle", 1800, 1200, 1, players),
            &db,
            GameMap::SummonersRift,
        );
        Ok(prioritize_components(
            &ComponentContext {
                owned_ids: &[1028],
                champion: db.champion_by_name("Kayle"),
                threat: &threat,
                lane_diff: 0,
                game_time_sec: 1800,
            },
            &db,
            6665,
        )
        .and_then(|plan| plan.steps.first().map(|s| s.item_id)))
    };
    assert_eq!(first_jaksho_comp("heavy_physical_no_leth")?, Some(1031));
    assert_eq!(first_jaksho_comp("quad_crit_ad")?, Some(1031));
    assert_eq!(first_jaksho_comp("heavy_ap")?, Some(1057));
    Ok(())
}

#[test]
fn invariant_crit_cap_prefers_non_crit_offense_for_marksman_and_yasuo() -> Result<(), CoreError> {
    let db = fixture_db()?;
    let comps = enemy_comps();
    let calm = find_comp(&comps, "calm_balanced")?;
    for case in player_cases(&db)
        .iter()
        .filter(|c| matches!(c.label, "jinx_s5_crit100" | "yasuo_s4_crit100"))
    {
        let ids: Vec<u32> = eval_case(case, calm, GameMode::RankedSolo, 3400, &db)
            .itemization
            .recommended_items
            .iter()
            .map(|r| r.item_id)
            .collect();
        let bt = ids
            .iter()
            .position(|&id| id == 3072)
            .ok_or(CoreError::OfflineCacheUnavailable)?;
        if case.label == "jinx_s5_crit100" {
            assert_eq!(bt, 0);
        }
        assert!(
            ids.iter()
                .position(|&id| id == 6676)
                .is_none_or(|col| bt < col),
            "{}: Percepteur passe devant Soif-de-sang à 100% crit ({ids:?})",
            case.label
        );
    }
    Ok(())
}

#[test]
fn invariant_equal_gold_component_gives_equal_progress_bonus_to_close_siblings()
-> Result<(), CoreError> {
    let db = fixture_db()?;
    let meta = build_meta(
        103,
        LaneRole::Mid,
        vec![3118, 4645, 3089],
        &[
            (ItemSlot::Boots, vec![stat(3020, 0.53, 0.70)]),
            (ItemSlot::Slot1, vec![stat(3118, 0.53, 0.65)]),
            (ItemSlot::Slot2, vec![stat(4645, 0.54, 0.55)]),
            (
                ItemSlot::Slot3,
                vec![stat(3089, 0.551, 0.30), stat(3102, 0.550, 0.29)],
            ),
        ],
    );
    let eval_with = |items: &[u32]| {
        let players = vec![
            player(("Ahri", "ORDER", "MID"), 14, (5, 2, 5, 190), items, true),
            player(
                ("Dr. Mundo", "CHAOS", "TOP"),
                14,
                (3, 3, 3, 180),
                &[3084],
                false,
            ),
        ];
        evaluate_match(
            &make_in_game("Ahri", 1500, 1200, 2, players),
            GameMode::RankedSolo,
            &db,
            &meta,
        )
        .itemization
        .recommended_items
        .first()
        .map(|r| r.item_id)
    };
    assert_eq!(eval_with(&[3020, 3118, 4645]), Some(3089));
    assert_eq!(eval_with(&[3020, 3118, 4645, 1058]), Some(3089));
    Ok(())
}

#[test]
fn invariant_builtin_database_satisfies_legality_across_all_archetypes() {
    let db = builtin_fallback_db();
    let enemies = enemy_comps();
    let roster = [
        ("Ahri", "MID"),
        ("Jinx", "BOTTOM"),
        ("Renekton", "TOP"),
        ("Zed", "MID"),
        ("Dr. Mundo", "TOP"),
        ("Soraka", "UTILITY"),
    ];
    for (champ, role) in roster {
        for mode in [GameMode::RankedSolo, GameMode::Aram] {
            let map = GameMap::from_game_mode(mode);
            let self_row = player((champ, "ORDER", role), 16, (6, 4, 8, 200), &[], true);
            let seed = make_in_game(champ, 1600, 1500, 6, vec![self_row.clone()]);
            let query =
                meta_query_for_match(&seed, mode, db.patch.clone(), EloBracket::EmeraldPlus, &db);
            let meta = build_fallback_meta(&query, Some(&db), &NoopLcuRuneProvider);
            let pages = build_pages(&meta, &db, map);
            for (comp_name, foes) in &enemies {
                let mut players = vec![self_row.clone()];
                players.extend_from_slice(foes);
                let game = make_in_game(champ, 1600, 1500, 6, players);
                let dec = evaluate_with_pages(
                    (&game, mode),
                    (&db, &meta),
                    (pages.clone(), BuildSelection::default()),
                );
                assert!(
                    !dec.itemization.recommended_items.is_empty(),
                    "{champ}/{comp_name}: aucune recommandation"
                );
                for rec in &dec.itemization.recommended_items {
                    assert!(db.can_purchase_item(rec.item_id, &[], map).is_ok());
                    assert!(rec.score.is_finite());
                }
            }
        }
    }
}
