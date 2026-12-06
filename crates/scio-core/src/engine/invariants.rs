use std::collections::BTreeSet;

use crate::config::EloBracket;
use crate::data::builtin::builtin_fallback_db;
use crate::data::types::{GameMap, ItemTier, PatchDatabase};
use crate::engine::build_pages::{BuildPage, build_pages};
use crate::engine::components::{ComponentContext, PurchaseKind, prioritize_components};
use crate::engine::items::SittingComponentKind;
use crate::engine::tests::{
    ahri_meta, bruiser_meta, fixture_db, heavy_ap_enemies, jinx_meta, kayle_aram_meta,
    kayle_crit_enemies, make_in_game, parse_meta, parse_row, player, stat, zed_meta,
};
use crate::engine::threat::compute_enemy_threat;
use crate::engine::{
    BuildSelection, MatchDecision, evaluate_match, evaluate_with_pages, meta_query_for_match,
};
use crate::error::CoreError;
use crate::meta::fallback::build_fallback_meta;
use crate::meta::types::{ItemSlot, LaneRole, MetaBuildData};
use crate::state::{GameMode, PlayerSnapshot};

const PURE_TANK_CAPSTONES: [u32; 3] = [3143, 6665, 2504];

struct PlayerCase {
    label: &'static str,
    champion: &'static str,
    rift_role: &'static str,
    level: u8,
    items: Vec<u32>,
    meta: MetaBuildData,
    rift_pages: Vec<BuildPage>,
    aram_pages: Vec<BuildPage>,
    forbids_pure_tank: bool,
    expects_anti_heal: bool,
    blocks_boots: bool,
}

fn case_meta(tag: &str) -> MetaBuildData {
    match tag {
        "ahri" => ahri_meta(),
        "cassio" => MetaBuildData {
            champion_id: 69,
            ..ahri_meta()
        },
        "zed" => zed_meta(),
        "jinx" => {
            let mut m = jinx_meta();
            let late = vec![
                stat(6676, 0.535, 0.24),
                stat(6673, 0.530, 0.20),
                stat(3072, 0.540, 0.16),
                stat(3033, 0.542, 0.20),
                stat(3026, 0.535, 0.12),
            ];
            let _ = m.slot_priors.insert(ItemSlot::Slot4, late.clone());
            let _ = m.slot_priors.insert(ItemSlot::Slot5, late);
            m
        }
        "kayle" => kayle_aram_meta(),
        "bruiser" => {
            let mut m = bruiser_meta();
            m.slot_priors
                .entry(ItemSlot::Slot3)
                .or_default()
                .extend([stat(6609, 0.535, 0.15), stat(6333, 0.545, 0.22)]);
            m
        }
        "tank" => parse_meta(
            36,
            LaneRole::Top,
            &[3084, 3083, 3065],
            "B:3047=.52/.60|1:3084=.53/.65|2:3083=.53/.55|3:3065=.53/.35,3068=.52/.25,3075=.53/.20,3143=.54/.15|4:3065=.53/.35,3068=.52/.25,3075=.53/.20,3143=.54/.15|5:3065=.53/.35,3068=.52/.25,3075=.53/.20,3143=.54/.15",
        ),
        "soraka" => parse_meta(
            16,
            LaneRole::Support,
            &[6617, 3065, 3165],
            "B:3158=.53/.70|1:6617=.55/.70|2:3065=.54/.40|3:3165=.53/.30,3102=.53/.20,3157=.52/.15",
        ),
        _ => parse_meta(
            157,
            LaneRole::Mid,
            &[3153, 6673, 3031],
            "B:3006=.53/.75|1:3153=.53/.55|2:6673=.54/.45|3:3031=.55/.50|4:6676=.53/.24,3072=.545/.16,6333=.54/.18,3026=.535/.14|5:6676=.53/.24,3072=.545/.16,6333=.54/.18,3026=.535/.14",
        ),
    }
}

const CASE_ROWS: &[&str] = &[
    "ahri_s3|Ahri|MID|14|3020,3118,4645|ahri|3",
    "ahri_s5_pure|Ahri|MID|18|3020,3118,4645,3089,3135|ahri|3",
    "ahri_s5_hp|Ahri|MID|18|3020,3118,6653,3165,3157|ahri|1",
    "cassio_s5|Cassiopeia|MID|18|3118,4645,3089,6653|cassio|7",
    "zed_s5|Zed|MID|18|3158,6697,6692,6676,6694|zed|1",
    "jinx_s4_crit|Jinx|BOTTOM|16|3006,3032,3031,3036|jinx|1",
    "jinx_s5_crit100|Jinx|BOTTOM|18|3006,3032,3031,3036,3046|jinx|0",
    "kayle_s5_onhit|Kayle|TOP|18|3006,3153,3124,3091,3302,1028|kayle|0",
    "kayle_s5_ap|Kayle|TOP|18|3020,3115,3089,4645,2510|kayle|1",
    "renekton_s4_sterak|Renekton|TOP|16|3047,6692,3071,3053|bruiser|2",
    "mundo_s4_tank|Dr. Mundo|TOP|16|3047,3084,3083,3065|tank|2",
    "soraka_s5_enchanter|Soraka|UTILITY|18|3158,6617,3065,3165,3083|soraka|1",
    "yasuo_s4_crit100|Yasuo|MID|16|3006,3153,6673,3031|yasuo|0",
];

const ENEMY_GROUPS: &[(&str, &str)] = &[
    (
        "calm_balanced",
        "Dr. Mundo|C|TOP|15|3,4,4,180|3084,3083;Soraka|C|UTILITY|14|1,4,10,25|6617;Ahri|C|MID|15|3,4,5,180|3118,3020",
    ),
    (
        "heavy_physical_no_leth",
        "Renekton|C|TOP|17|7,4,6,210|3071,3053,3047;Aatrox|C|JUNGLE|17|8,4,6,200|3071,3053,3047;Garen|C|MID|17|6,4,6,200|3071,3053,3047",
    ),
    (
        "mixed_burst",
        "Zed|C|MID|18|12,3,5,220|6697,6692,3158;Syndra|C|BOTTOM|18|11,3,6,210|6655,4645,3089,3020;Renekton|C|TOP|18|8,4,8,200|6692,3071,3053,3047",
    ),
    (
        "heavy_healing",
        "Aatrox|C|TOP|16|8,2,4,210|6692,3071;Soraka|C|UTILITY|15|1,1,18,20|6617,3083;Vladimir|C|MID|16|7,2,5,200|4645,3089,3020",
    ),
    (
        "double_armor_hp_tank",
        "Dr. Mundo|C|TOP|17|6,2,6,210|3084,3083,3068,3075;Tahm Kench|C|UTILITY|16|3,2,14,70|3084,3068,3075",
    ),
    (
        "heavy_cc_suppression",
        "Malzahar|C|MID|16|6,2,8,200|6653,3020;Nautilus|C|UTILITY|15|1,3,18,45|3068,3111;Syndra|C|TOP|16|7,3,7,200|6655,4645,3020",
    ),
];

fn player_cases(db: &PatchDatabase) -> Vec<PlayerCase> {
    CASE_ROWS
        .iter()
        .map(|row| {
            let mut p = row.split('|');
            let (label, champion, rift_role) = (
                p.next().unwrap_or(""),
                p.next().unwrap_or(""),
                p.next().unwrap_or(""),
            );
            let level = p.next().and_then(|s| s.parse().ok()).unwrap_or(18);
            let items: Vec<u32> = p
                .next()
                .unwrap_or("")
                .split(',')
                .filter_map(|s| s.parse().ok())
                .collect();
            let meta = case_meta(p.next().unwrap_or(""));
            let flags: u8 = p.next().and_then(|s| s.parse().ok()).unwrap_or(0);
            let rift_pages = build_pages(&meta, db, GameMap::SummonersRift);
            let aram_pages = build_pages(&meta, db, GameMap::HowlingAbyss);
            PlayerCase {
                label,
                champion,
                rift_role,
                level,
                items,
                meta,
                rift_pages,
                aram_pages,
                forbids_pure_tank: flags & 1 != 0,
                expects_anti_heal: flags & 2 != 0,
                blocks_boots: flags & 4 != 0,
            }
        })
        .collect()
}

fn enemy_comps() -> Vec<(&'static str, Vec<PlayerSnapshot>)> {
    let mut comps: Vec<_> = ENEMY_GROUPS
        .iter()
        .map(|&(k, s)| (k, s.split(';').map(parse_row).collect()))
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
        .map(|(_, l)| l.as_slice())
        .ok_or(CoreError::OfflineCacheUnavailable)
}

fn eval_with(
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
    let free = u8::try_from(6_usize.saturating_sub(items.len())).unwrap_or(0);
    let mut players = vec![player(
        (case.champion, "ORDER", role),
        case.level,
        (7, 4, 9, 220),
        items,
        true,
    )];
    players.extend_from_slice(enemies);
    let game = make_in_game(case.champion, 1800, gold, free, players);
    evaluate_with_pages(
        (&game, mode),
        (db, &case.meta),
        (pages, BuildSelection::default()),
    )
}

fn eval_case(
    c: &PlayerCase,
    e: &[PlayerSnapshot],
    m: GameMode,
    g: u32,
    db: &PatchDatabase,
) -> MatchDecision {
    eval_with(c, &c.items, e, (m, g), db)
}

fn assert_basket_legal(dec: &MatchDecision, map: GameMap, db: &PatchDatabase) {
    if let Some(bk) = &dec.back_basket {
        assert!(
            bk.spent_gold <= bk.starting_gold
                && bk.spent_gold + bk.remaining_gold == bk.starting_gold
                && bk.free_slots_after <= 6
        );
        let dsum: i16 = bk.items.iter().map(|i| i16::from(i.slot_delta)).sum();
        assert_eq!(
            i16::from(bk.free_slots_before) - dsum,
            i16::from(bk.free_slots_after)
        );
        assert!(bk.items.iter().all(|i| {
            (map != GameMap::HowlingAbyss || i.kind != PurchaseKind::ControlWard)
                && db
                    .item(i.item_id)
                    .is_some_and(|e| e.gold.purchasable && e.maps.allows(map))
        }));
    }
}

fn assert_legal(dec: &MatchDecision, case: &PlayerCase, ctx: (&str, GameMode, &PatchDatabase)) {
    let (comp, mode, db) = ctx;
    let map = GameMap::from_game_mode(mode);
    let mut seen = BTreeSet::new();
    for rec in &dec.itemization.recommended_items {
        assert!(
            seen.insert(rec.item_id),
            "{}/{comp}: doublon {}",
            case.label,
            rec.item_id
        );
        assert!(
            rec.score.is_finite()
                && (0.0..=1.5).contains(&rec.score)
                && rec.remaining_cost <= rec.total_gold
        );
        assert!(db.can_purchase_item(rec.item_id, &case.items, map).is_ok());
        assert!(
            db.item(rec.item_id)
                .is_some_and(|e| e.tier == ItemTier::Legendary)
        );
        assert!(
            !case.forbids_pure_tank || !PURE_TANK_CAPSTONES.contains(&rec.item_id),
            "{}/{comp}: tank {}",
            case.label,
            rec.item_id
        );
    }
    if case.blocks_boots {
        assert_eq!(
            (
                &dec.itemization.boots_recommendation,
                dec.itemization.boots_candidates.len()
            ),
            (&None, 0)
        );
        assert!(dec.build_pages.iter().all(|p| p.boots.is_none()));
    }
    assert!(dec.itemization.sitting_components.iter().all(|s| {
        db.can_purchase_item(s.item_id, &case.items, map).is_ok()
            && s.upgrades_into
                .is_none_or(|u| db.can_purchase_item(u, &case.items, map).is_ok())
    }));
    assert_basket_legal(dec, map, db);
}

#[test]
fn invariant_legality_basket_and_archetype_guards_across_full_matrix() -> Result<(), CoreError> {
    let db = fixture_db()?;
    let (cases, comps) = (player_cases(&db), enemy_comps());
    for case in &cases {
        for (name, enemies) in &comps {
            for mode in [GameMode::RankedSolo, GameMode::Aram] {
                assert_legal(
                    &eval_case(case, enemies, mode, 1650, &db),
                    case,
                    (name, mode, &db),
                );
            }
        }
    }
    Ok(())
}

#[test]
fn invariant_slot5_not_sold_immediately() -> Result<(), CoreError> {
    let db = fixture_db()?;
    let (cases, comps) = (player_cases(&db), enemy_comps());
    for case in cases
        .iter()
        .filter(|c| c.items.len() >= 5 && !c.blocks_boots)
    {
        for (name, enemies) in &comps {
            if let Some(top) = eval_case(case, enemies, GameMode::RankedSolo, 3500, &db)
                .itemization
                .recommended_items
                .first()
            {
                let mut eq = case.items.clone();
                if eq.len() >= 6 {
                    let _ = eq.pop();
                }
                eq.push(top.item_id);
                let after = eval_with(case, &eq, enemies, (GameMode::RankedSolo, 3500), &db);
                assert!(
                    after
                        .itemization
                        .sell_advice
                        .as_ref()
                        .is_none_or(|s| s.item_id != top.item_id),
                    "{}/{name}: vend {}",
                    case.label,
                    top.item_id
                );
            }
        }
    }
    Ok(())
}

#[test]
fn invariant_component_never_flips_sibling() -> Result<(), CoreError> {
    let db = fixture_db()?;
    let (cases, comps) = (player_cases(&db), enemy_comps());
    for case in cases.iter().filter(|c| c.items.len() <= 5) {
        for (name, enemies) in &comps {
            if let Some(top) = eval_case(case, enemies, GameMode::RankedSolo, 1500, &db)
                .itemization
                .recommended_items
                .first()
                && let Some(&cid) = db.item(top.item_id).and_then(|e| e.from.first())
            {
                let mut with_c = case.items.clone();
                with_c.push(cid);
                if let Some(next) =
                    eval_with(case, &with_c, enemies, (GameMode::RankedSolo, 600), &db)
                        .itemization
                        .recommended_items
                        .first()
                    && next.item_id != top.item_id
                {
                    let top_s = db
                        .item(top.item_id)
                        .zip(db.remaining_cost(top.item_id, &with_c))
                        .map_or(0, |(e, r)| e.gold.total.saturating_sub(r));
                    let next_s = next.total_gold.saturating_sub(next.remaining_cost);
                    assert!(
                        next_s > top_s,
                        "{}/{name}: {cid} {} -> {}",
                        case.label,
                        top.item_id,
                        next.item_id
                    );
                }
            }
        }
    }
    Ok(())
}

#[test]
fn invariant_monotonicity_and_antiheal_sitting_hold() -> Result<(), CoreError> {
    let db = fixture_db()?;
    let (cases, comps) = (player_cases(&db), enemy_comps());
    let (calm, crit, ap, heal) = (
        find_comp(&comps, "calm_balanced")?,
        find_comp(&comps, "quad_crit_ad")?,
        find_comp(&comps, "heavy_ap")?,
        find_comp(&comps, "heavy_healing")?,
    );
    let mono = |case: &PlayerCase, stressed: &[PlayerSnapshot], ids: &[u32]| {
        let base = eval_case(case, calm, GameMode::RankedSolo, 2000, &db)
            .itemization
            .recommended_items;
        let hi = eval_case(case, stressed, GameMode::RankedSolo, 2000, &db)
            .itemization
            .recommended_items;
        for &id in ids {
            if let (Some(a), Some(b)) = (
                base.iter().find(|r| r.item_id == id),
                hi.iter().find(|r| r.item_id == id),
            ) {
                assert!(
                    b.threat_match_score >= a.threat_match_score,
                    "{}: {id}",
                    case.label
                );
            }
        }
    };
    for case in &cases {
        mono(case, crit, &[3157, 6333, 3026, 3143]);
        mono(case, ap, &[3102, 3156, 2504]);
        mono(case, heal, &[3165, 3033, 6609, 3075]);
        if case.expects_anti_heal {
            let dec = eval_case(case, heal, GameMode::RankedSolo, 1200, &db);
            assert!(
                dec.itemization
                    .sitting_components
                    .iter()
                    .any(|s| s.kind == SittingComponentKind::AntiHeal),
                "{}",
                case.label
            );
        }
    }
    if let Some(jinx) = cases.iter().find(|c| c.label == "jinx_s4_crit") {
        let dec = eval_case(jinx, heal, GameMode::RankedSolo, 1200, &db);
        let anti = dec
            .itemization
            .sitting_components
            .iter()
            .find(|s| s.kind == SittingComponentKind::AntiHeal)
            .ok_or(CoreError::OfflineCacheUnavailable)?;
        assert_eq!((anti.item_id, anti.upgrades_into), (3123, None));
    }
    Ok(())
}

#[test]
fn invariant_resist_order_and_crit_cap_hold() -> Result<(), CoreError> {
    let db = fixture_db()?;
    let comps = enemy_comps();
    let jaksho = |name: &str| -> Result<Option<u32>, CoreError> {
        let mut p = vec![player(
            ("Kayle", "ORDER", "TOP"),
            18,
            (8, 4, 8, 220),
            &[1028],
            true,
        )];
        p.extend_from_slice(find_comp(&comps, name)?);
        let threat = compute_enemy_threat(
            &make_in_game("Kayle", 1800, 1200, 1, p),
            &db,
            GameMap::SummonersRift,
        );
        let ctx = ComponentContext {
            owned_ids: &[1028],
            champion: db.champion_by_name("Kayle"),
            threat: &threat,
            lane_diff: 0,
            game_time_sec: 1800,
        };
        Ok(prioritize_components(&ctx, &db, 6665)
            .and_then(|pl| pl.steps.first().map(|s| s.item_id)))
    };
    assert_eq!(
        (
            jaksho("heavy_physical_no_leth")?,
            jaksho("quad_crit_ad")?,
            jaksho("heavy_ap")?
        ),
        (Some(1031), Some(1031), Some(1057))
    );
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
        assert!(case.label != "jinx_s5_crit100" || bt == 0);
        assert!(
            ids.iter()
                .position(|&id| id == 6676)
                .is_none_or(|col| bt < col)
        );
    }
    Ok(())
}

#[test]
fn invariant_equal_gold_component_stability_holds() -> Result<(), CoreError> {
    let db = fixture_db()?;
    let eq_meta = parse_meta(
        103,
        LaneRole::Mid,
        &[3118, 4645, 3089],
        "B:3020=.53/.70|1:3118=.53/.65|2:4645=.54/.55|3:3089=.551/.30,3102=.550/.29",
    );
    let eval_eq = |items: &[u32]| {
        let p = vec![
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
            &make_in_game("Ahri", 1500, 1200, 2, p),
            GameMode::RankedSolo,
            &db,
            &eq_meta,
        )
        .itemization
        .recommended_items
        .first()
        .map(|r| r.item_id)
    };
    assert_eq!(
        (
            eval_eq(&[3020, 3118, 4645]),
            eval_eq(&[3020, 3118, 4645, 1058])
        ),
        (Some(3089), Some(3089))
    );
    Ok(())
}

#[test]
fn invariant_builtin_database_satisfies_legality_across_all_archetypes() {
    let db = builtin_fallback_db();
    let enemies = enemy_comps();
    for (champ, role) in [
        ("Ahri", "MID"),
        ("Jinx", "BOTTOM"),
        ("Renekton", "TOP"),
        ("Zed", "MID"),
        ("Dr. Mundo", "TOP"),
        ("Soraka", "UTILITY"),
    ] {
        for mode in [GameMode::RankedSolo, GameMode::Aram] {
            let map = GameMap::from_game_mode(mode);
            let me = player((champ, "ORDER", role), 16, (6, 4, 8, 200), &[], true);
            let q = meta_query_for_match(
                &make_in_game(champ, 1600, 1500, 6, vec![me.clone()]),
                mode,
                db.patch.clone(),
                EloBracket::EmeraldPlus,
                &db,
            );
            let meta = build_fallback_meta(&q, Some(&db));
            let pages = build_pages(&meta, &db, map);
            for (_, foes) in &enemies {
                let mut p = vec![me.clone()];
                p.extend_from_slice(foes);
                let dec = evaluate_with_pages(
                    (&make_in_game(champ, 1600, 1500, 6, p), mode),
                    (&db, &meta),
                    (pages.clone(), BuildSelection::default()),
                );
                assert_ne!(dec.itemization.recommended_items.len(), 0);
                assert!(
                    dec.itemization
                        .recommended_items
                        .iter()
                        .all(|r| db.can_purchase_item(r.item_id, &[], map).is_ok()
                            && r.score.is_finite())
                );
            }
        }
    }
}
