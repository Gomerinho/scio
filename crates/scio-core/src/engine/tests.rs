use std::collections::BTreeSet;

use crate::config::{ChampionPoolConfig, EloBracket, FlashKey, OverlayWidget as W};
use crate::data::builtin::builtin_fallback_db;
use crate::data::semantics::ItemSemantics;
use crate::data::types::{
    AramBalanceModifiers, ChampionArchetype, ChampionProfile, DamageProfile, ExclusivityGroup,
    GameMap, ItemEntry, ItemGold, NormalizedStats, PatchDatabase,
};
use crate::engine::allies::{AllyCarry, AllyProfile};
use crate::engine::build_pages::{
    ActivePage, BuildPage, PageAlternative, active_page, build_pages, find_page,
};
use crate::engine::champ_select::ResolvedItemRef;
use crate::engine::components::{
    BackBasket, BackBasketContext, BasketItem, ComponentContext, ComponentOrderPlan, PurchaseKind,
    prioritize_components, solve_back_basket,
};
use crate::engine::evidence::{augment_axes, augment_synergy, stat_axes, weigh_candidates};
use crate::engine::focus::{
    FOCUS_HOLD_SEC, FocusCue, FocusPriority as P, pick_focus, stabilize_focus,
};
use crate::engine::gold::compute_team_gold;
use crate::engine::items::{
    ItemizationAdvice, ItemizationContext, ScoredItemRecommendation, SittingComponentKind as Sck,
    SittingComponentRecommendation, recommend_items,
};
use crate::engine::skills::{next_skill, upcoming_skills};
use crate::engine::swap::SellAdvice;
use crate::engine::tempo::{BackWindow, compute_back_window};
use crate::engine::threat::{EnemyThreatProfile, EnemyThreatSummary, compute_enemy_threat};
use crate::engine::{
    BuildSelection, ChampSelectBundle, ChampSelectContext, MatchDecision,
    build_champ_select_bundle, evaluate_match, evaluate_match_for_target, meta_query_for_match,
    resolve_lane_role,
};
use crate::error::CoreError;
use crate::lcu::item_sets::{ItemSetBuildInput, build_scio_item_sets};
use crate::meta::fallback::build_fallback_meta;
use crate::meta::mayhem::{MayhemAugmentEvaluation, MayhemPickAdvice};
use crate::meta::types::{
    CorePath, ItemSlot, LaneRole, MetaBuildData, MetaQuery, MetaSource, SkillKey, SlotItemStat,
};
use crate::mock::MockEngine;
use crate::state::{
    ActiveTimerKind, ActiveTimerSnapshot, ChampSelectState, ChampionStatsSnapshot, EnemySpike,
    EnemySpikeAlert, EnemySpikeEffect, GameMode, InGameState, ItemSnapshot, MayhemAugmentSnapshot,
    MayhemStateSnapshot, MockScenarioId, ObjectiveTimerSnapshot, PlayerSnapshot, SkillRanks,
};

const EXTRA_TEST_ITEMS: &str = "\
3078|Force de la trinité|L|133|3333|*|3057,3044,3051|ad=36.0,ah=15.0,hp=333.0
1042|Dague|b|250|250|*||as=0.10
3057|Brillance|E|650|900|*|2022|ah=10.0
3051|Hache d'Âtrinsèque|E|250|1200|*|1036,1042,1036|ad=20.0,as=0.20
3004|Manamune|L|400|2900|*|3070|ad=35.0,ah=25.0,mana=500.0
3042|Muramana|L|0|2900|*|3004|ad=35.0,ah=25.0,mana=860.0
3173|Broyeurs enchaînés|B|750|2000|*|3111|mr=30.0,tenacity=0.30,ms=50.0
3340|Balise camouflée|C|0|0|R||
1056|Anneau de Doran|S|400|400|*||ap=18.0,hp=90.0
3118|Malignité|L|650|2700|*|3802|ap=85.0,mana=600.0,ah=15.0
4645|Flamme-ombre|L|900|3200|*|1058|ap=110.0,mpen_flat=15.0
3102|Voile de la banshee|L|500|3000|*|1058|ap=105.0,mr=40.0
6653|Tourment de Liandry|L|800|3000|*|1026,1028|ap=70.0,hp=300.0
3135|Bâton du vide|L|700|3000|*|1026|ap=95.0,mpen_pct=0.40
3165|Morellonomicon|L|650|2850|*|3916,1026|ap=75.0,hp=350.0,ah=15.0
3032|Flèches sauvages de Yun Tal|L|800|3000|*|1038|ad=55.0,as=0.35,crit=0.25
6676|Percepteur|L|625|3000|*|1037,1018|ad=50.0,crit=0.25,leth=10.0
3036|Salutations de Dominik|L|700|3100|*|1018|ad=35.0,crit=0.25,apen=0.35
3068|Égide solaire|L|700|2700|*|1028|hp=350.0,armor=50.0
3075|Cotte épineuse|L|700|2450|*|3076|hp=150.0,armor=75.0
3065|Visage spirituel|L|700|2700|*|3067|hp=400.0,mr=50.0,ah=10.0
3153|Lame du roi déchu|L|700|3200|*|1037|ad=40.0,as=0.25,ls=0.10
3124|Lame enragée de Guinsoo|L|700|3000|*|1037|ad=30.0,ap=30.0,as=0.25
3091|Au bout du rouleau|L|700|2800|*|1043,1057|as=0.50,mr=45.0,tenacity=0.20
3139|Cimeterre mercuriel|L|700|3200|*|3140,1037|ad=40.0,mr=40.0,ls=0.10
1043|Arc courbe|E|700|700|*||as=0.15
3302|Terminus|L|700|3000|*|1037|ad=30.0,as=0.35
2510|Crépuscule et Aube|L|300|3100|*|1026,3067|ap=60.0,hp=300.0,as=0.20,ah=10.0
3143|Présage de Randuin|L|800|2700|*|1011|hp=350.0,armor=75.0
6665|Jak'Sho, le Protéiforme|L|650|3200|*|1011,1031,1057|hp=350.0,armor=45.0,mr=45.0
2504|Rookern kaénique|L|700|2900|*|1028|hp=400.0,mr=80.0
3046|Danseur fantôme|L|700|2650|*|1018|as=0.60,crit=0.25
6333|Danse de la mort|L|700|3300|*|3133,1037|ad=60.0,armor=50.0,ah=15.0
3026|Ange gardien|L|700|3200|*|1038|ad=55.0,armor=45.0
6694|Rancune de Serylda|L|700|3000|*|3133|ad=45.0,ah=15.0,apen=0.35
3814|Manteau de la nuit|L|700|3000|*|1037,1028|ad=50.0,leth=15.0,hp=250.0
3072|Soif-de-sang|L|700|3400|*|1038,1037|ad=80.0,ls=0.15
6609|Épée dentelée chimico-punk|L|700|3100|*|3123,3067|ad=45.0,hp=450.0,ah=15.0
1011|Ceinture du géant|E|500|900|*|1028|hp=350.0
1031|Cotte de mailles|E|500|800|*||armor=40.0
1057|Manteau de négatron|E|450|850|*|1033|mr=45.0";

const EXTRA_TEST_CHAMPS: &str = "\
145|Kai'Sa|Kai'Sa|K|0.68,0.30,0.02|0.40,0.75,0.90|1.0,1.0,1.0,0
10|Kayle|Kayle|FS|0.45,0.50,0.05|0.25,0.65,0.98|1.0,1.0,1.0,0
222|Jinx|Jinx|K|0.90,0.08,0.02|0.25,0.65,0.98|1.0,1.0,1.0,0
36|Dr. Mundo|Dr. Mundo|TF|0.65,0.32,0.03|0.45,0.70,0.85|1.0,1.0,1.0,0
223|Tahm Kench|Tahm Kench|TS|0.35,0.62,0.03|0.60,0.70,0.68|1.0,1.0,1.0,0
8|Vladimir|Vladimir|M|0.08,0.90,0.02|0.25,0.65,0.98|1.0,1.0,1.0,0
86|Garen|Garen|FT|0.75,0.0,0.25|0.55,0.72,0.65|1.0,1.0,1.0,0
23|Tryndamere|Tryndamere|FA|0.95,0.03,0.02|0.55,0.75,0.85|1.0,1.0,1.0,0
895|Nilah|Nilah|FA|0.95,0.03,0.02|0.40,0.75,0.90|1.0,1.0,1.0,0
59|Jarvan IV|Jarvan IV|FT|0.85,0.13,0.02|0.75,0.70,0.50|1.0,1.0,1.0,0
142|Zoé|Zoé|M|0.08,0.88,0.04|0.65,0.82,0.62|1.0,1.0,1.0,0
157|Yasuo|Yasuo|FA|0.86,0.12,0.02|0.45,0.80,0.85|1.0,1.0,1.0,0
69|Cassiopeia|Cassiopeia|M|0.05,0.93,0.02|0.50,0.82,0.95|1.0,1.0,1.0,0
42|Corki|Corki|KM|0.76,0.22,0.02|0.55,0.78,0.85|1.0,1.0,1.0,0";

const BENCH_ROSTER: &[&str] = &[
    "Renekton|O|TOP|12|2,2,3,130|3071,3047",
    "Ahri|O|MID|13|4,2,4,150|3118,4645,3020|*",
    "Jinx|O|BOTTOM|12|3,3,2,145|3032,3006",
    "Aatrox|C|TOP|13|4,1,2,140|6692,3047",
    "Syndra|C|MID|14|6,1,3,160|6655,4645,3020",
    "Kai'Sa|C|BOTTOM|12|3,2,4,150|3087,3115,1052",
    "Dr. Mundo|C|JUNGLE|12|2,2,5,120|3084,3065",
    "Nautilus|C|UTILITY|10|0,4,9,24|3111",
];

const LATE_GAME_ROSTER: &[&str] = &[
    "Ahri|O|MID|17|6,4,7,260|3118,4645,3089,3157,3020|*",
    "Renekton|O|TOP|17|5,4,6,250|6692,3071,3053,3156,3047",
    "Jinx|O|BOTTOM|17|8,4,6,290|3032,3031,3036,6673,3006",
    "Kayle|O|JUNGLE|17|5,4,7,240|3115,3089,3157,3135,3006",
    "Nautilus|O|UTILITY|15|1,5,16,40|3084,3068,3075,3111",
    "Syndra|C|MID|18|5,4,5,290|6655,4645,3089,3157,3135,3020",
    "Malzahar|C|TOP|18|5,4,5,220|6653,3157,3020",
    "Kai'Sa|C|BOTTOM|17|5,4,6,260|3087,3115,3157,3089,3006",
    "Aatrox|C|JUNGLE|17|5,4,6,250|6692,3071,3053,3047",
    "Soraka|C|UTILITY|15|1,5,16,30|6617,3083,3065,3111",
];

fn need<T>(opt: Option<T>) -> Result<T, CoreError> {
    opt.ok_or(CoreError::OfflineCacheUnavailable)
}

pub(super) fn fixture_db() -> Result<PatchDatabase, CoreError> {
    let sem = ItemSemantics::embedded()?;
    let mut db = builtin_fallback_db();
    db.patch = String::from("16.23.1");
    db.complete = true;
    db.augments.clear();
    let extra_i = crate::data::builtin::parse_compact_items(EXTRA_TEST_ITEMS, &sem);
    let extra_c = crate::data::builtin::parse_compact_champs(EXTRA_TEST_CHAMPS);
    db.items.extend(extra_i);
    db.champions.extend(extra_c);
    for profile in db.champions.values_mut() {
        profile.primary_role = None;
        profile.aram_modifiers = AramBalanceModifiers::default();
    }
    Ok(db)
}

pub(super) fn player(
    identity: (&str, &str, &str),
    level: u8,
    kda: (u16, u16, u16, u16),
    items: &[u32],
    local: bool,
) -> PlayerSnapshot {
    let items = items
        .iter()
        .map(|&id| ItemSnapshot {
            id,
            ..ItemSnapshot::default()
        })
        .collect();
    PlayerSnapshot {
        champion: String::from(identity.0),
        team: String::from(identity.1),
        role: String::from(identity.2),
        level,
        kills: kda.0,
        deaths: kda.1,
        assists: kda.2,
        creep_score: kda.3,
        summoners: [String::from("Saut éclair"), String::from("Téléportation")],
        items,
        is_local_player: local,
        ..PlayerSnapshot::default()
    }
}

pub(super) fn parse_row(spec: &str) -> PlayerSnapshot {
    let mut p = spec.split('|');
    let champ = p.next().unwrap_or_default();
    let team = if p.next() == Some("C") {
        "CHAOS"
    } else {
        "ORDER"
    };
    let role = p.next().unwrap_or("MID");
    let lvl = p.next().and_then(|s| s.parse().ok()).unwrap_or(11);
    let mut k = p.next().unwrap_or("0,0,0,0").split(',');
    let n = |s: Option<&str>| s.and_then(|v| v.parse().ok()).unwrap_or(0);
    let kda = (n(k.next()), n(k.next()), n(k.next()), n(k.next()));
    let raw_items = p.next().unwrap_or_default();
    let items: Vec<u32> = raw_items
        .split(',')
        .filter_map(|s| s.parse().ok())
        .collect();
    player((champ, team, role), lvl, kda, &items, p.next() == Some("*"))
}

pub(super) fn rows(specs: &[&str]) -> Vec<PlayerSnapshot> {
    specs.iter().map(|s| parse_row(s)).collect()
}

fn rec_ids(d: &MatchDecision) -> Vec<u32> {
    d.itemization
        .recommended_items
        .iter()
        .map(|r| r.item_id)
        .collect()
}

fn top_rec(d: &MatchDecision) -> Option<u32> {
    d.itemization.recommended_items.first().map(|r| r.item_id)
}

fn rec_rank(d: &MatchDecision, id: u32) -> Option<usize> {
    d.itemization
        .recommended_items
        .iter()
        .position(|r| r.item_id == id)
}

fn boots_id(d: &MatchDecision) -> Option<u32> {
    d.itemization
        .boots_recommendation
        .as_ref()
        .map(|b| b.item_id)
}

fn has_sit(d: &MatchDecision, kind: Sck, id: u32) -> bool {
    d.itemization
        .sitting_components
        .iter()
        .any(|s| s.kind == kind && s.item_id == id)
}

pub(super) fn stat(item_id: u32, wr: f32, pr: f32) -> SlotItemStat {
    SlotItemStat {
        item_id,
        raw_win_rate: wr,
        smoothed_win_rate: wr,
        pick_rate: pr,
        games: 5000,
        score: wr,
    }
}

pub(super) fn build_meta(
    champion_id: u32,
    role: LaneRole,
    core_items: Vec<u32>,
    priors: &[(ItemSlot, Vec<SlotItemStat>)],
) -> MetaBuildData {
    MetaBuildData {
        schema_version: 2,
        source: MetaSource::Composite,
        patch: String::from("16.23.1"),
        champion_id,
        role,
        elo: EloBracket::EmeraldPlus,
        baseline_win_rate: 0.515,
        core_items,
        slot_priors: priors.iter().cloned().collect(),
        ..MetaBuildData::default()
    }
}

pub(super) fn parse_meta(id: u32, role: LaneRole, core: &[u32], spec: &str) -> MetaBuildData {
    let mut priors = Vec::new();
    for seg in spec.split('|').filter(|s| !s.is_empty()) {
        let Some((s, entries)) = seg.split_once(':') else {
            continue;
        };
        let slot = match s {
            "B" => ItemSlot::Boots,
            "1" => ItemSlot::Slot1,
            "2" => ItemSlot::Slot2,
            "3" => ItemSlot::Slot3,
            "4" => ItemSlot::Slot4,
            _ => ItemSlot::Slot5,
        };
        let stats = entries
            .split(',')
            .filter_map(|e| {
                let (id_s, rest) = e.split_once('=')?;
                let mut p = rest.split('/');
                let mut st = stat(
                    id_s.parse().ok()?,
                    p.next()?.parse().ok()?,
                    p.next()?.parse().ok()?,
                );
                if let Some(g) = p.next().and_then(|v| v.parse().ok()) {
                    st.games = g;
                }
                Some(st)
            })
            .collect();
        priors.push((slot, stats));
    }
    build_meta(id, role, core.to_vec(), &priors)
}

fn with_paths(mut meta: MetaBuildData, paths: &[(&[u32], u32, u32)]) -> MetaBuildData {
    meta.core_paths = paths
        .iter()
        .map(|&(it, games, wins)| CorePath {
            items: it.to_vec(),
            games,
            wins,
        })
        .collect();
    meta
}

pub(super) fn ahri_meta() -> MetaBuildData {
    let s = "B:3020=.535/.62,3111=.515/.14,3047=.51/.10|1:3118=.535/.60,6655=.525/.30|2:4645=.54/.45,6653=.53/.25|3:3089=.56/.30,3157=.545/.25,6653=.54/.18,3102=.538/.12,3135=.535/.12,3165=.525/.10";
    parse_meta(103, LaneRole::Mid, &[3118, 4645, 3089], s)
}

pub(super) fn bruiser_meta() -> MetaBuildData {
    let s =
        "B:3047=.52/.48,3111=.518/.40|1:6692=.525/.50|2:3071=.535/.55|3:3053=.54/.40,3156=.538/.20";
    parse_meta(58, LaneRole::Top, &[6692, 3071, 3053], s)
}

pub(super) fn jinx_meta() -> MetaBuildData {
    let s = "B:3006=.53/.80,3047=.515/.10|1:3032=.535/.65|2:3031=.545/.60|3:3036=.545/.35,3033=.542/.25,6673=.53/.15";
    parse_meta(222, LaneRole::Bottom, &[3032, 3031, 3036], s)
}

pub(super) fn kayle_aram_meta() -> MetaBuildData {
    let s = "B:3006=.525/.55,3020=.53/.35|1:3115=.54/.55,3153=.525/.20,6672=.52/.15|2:3089=.555/.35,2510=.545/.25,3124=.53/.20,6672=.52/.12|3:4645=.55/.28,3157=.54/.18,2510=.54/.16,3302=.535/.12,3091=.53/.10|4:3089=.56/.25,2510=.545/.18,3157=.54/.16,6672=.525/.08|5:3089=.56/.25,2510=.545/.18,3157=.54/.16,6672=.525/.08";
    let m = parse_meta(10, LaneRole::AramMayhem, &[3115, 3089, 4645], s);
    with_paths(
        m,
        &[
            (&[3115, 3089, 4645], 6000, 3300),
            (&[3153, 3124, 3302], 1800, 960),
        ],
    )
}

pub(super) fn zed_meta() -> MetaBuildData {
    let s = "B:3158=.53/.65|1:6697=.535/.50|2:6692=.535/.45|3:6694=.54/.24,3814=.535/.20,6333=.545/.16,3026=.54/.14,3156=.535/.12|4:6694=.54/.24,3814=.535/.20,6333=.545/.16,3026=.54/.14,3156=.535/.12|5:6694=.54/.24,3814=.535/.20,6333=.545/.16,3026=.54/.14,3156=.535/.12";
    parse_meta(238, LaneRole::Mid, &[6697, 6692, 6694], s)
}

fn corki_meta() -> MetaBuildData {
    let s = "B:3006=.53/.70|1:3031=.54/.55,3078=.52/.25|2:3004=.53/.40,6676=.54/.30|3:6673=.54/.30,3036=.53/.20,6692=.52/.20,3053=.52/.15,3156=.52/.15";
    let m = parse_meta(222, LaneRole::Bottom, &[3078, 3004, 6676], s);
    with_paths(
        m,
        &[
            (&[3078, 3004, 6676], 3000, 1650),
            (&[3070, 3031, 6676, 3032], 2500, 1400),
            (&[3004, 3078, 6676], 1500, 800),
            (&[3078, 3042, 6676], 900, 480),
            (&[3031, 6676, 6673], 800, 420),
        ],
    )
}

fn trinity_meta() -> MetaBuildData {
    with_paths(
        corki_meta(),
        &[
            (&[3031, 6676, 3032], 6000, 3300),
            (&[3078, 3004, 6676], 1500, 800),
        ],
    )
}

fn yone_crit_meta() -> MetaBuildData {
    let s = "B:3006=.52/.88|1:3153=.52/.80|2:6673=.55/.65|3:3031=.58/.68|4:6333=.60/.19,3026=.63/.07,3036=.59/.05,3072=.61/.04,3091=.59/.03,3139=.57/.02,6665=.61/.03|5:3026=.63/.15,6333=.61/.14,6665=.62/.08,3091=.60/.04,3139=.58/.03,3036=.59/.04";
    with_paths(
        parse_meta(777, LaneRole::Top, &[3153, 6673, 3031], s),
        &[(&[3153, 6673, 3031], 15_000, 9_750)],
    )
}

pub(super) fn make_in_game(
    active: &str,
    time: u32,
    gold: u32,
    free_slots: u8,
    players: Vec<PlayerSnapshot>,
) -> InGameState {
    InGameState {
        game_time_sec: time,
        active_champion: String::from(active),
        current_gold: gold,
        free_item_slots: free_slots,
        at_fountain: true,
        players,
        ..InGameState::default()
    }
}

fn eval_solo(
    db: &PatchDatabase,
    m: &MetaBuildData,
    tgs: (u32, u32, u8),
    p: Vec<PlayerSnapshot>,
) -> MatchDecision {
    let active = p.first().map_or("", |x| x.champion.as_str()).to_owned();
    evaluate_match(
        &make_in_game(&active, tgs.0, tgs.1, tgs.2, p),
        GameMode::RankedSolo,
        db,
        m,
    )
}

fn eval_vs(
    db: &PatchDatabase,
    m: &MetaBuildData,
    tgs: (u32, u32, u8),
    local: &str,
    enemies: &[PlayerSnapshot],
) -> MatchDecision {
    let mut p = vec![parse_row(local)];
    p.extend_from_slice(enemies);
    eval_solo(db, m, tgs, p)
}

fn vs_ids(
    db: &PatchDatabase,
    m: &MetaBuildData,
    tgs: (u32, u32, u8),
    local: &str,
    enemies: &[PlayerSnapshot],
) -> Vec<u32> {
    rec_ids(&eval_vs(db, m, tgs, local, enemies))
}

fn sel(page: &str) -> BuildSelection<'_> {
    BuildSelection {
        page_id: Some(page),
        target_item_id: None,
    }
}

fn obj(name: &str, seconds_until_spawn: u32, status: &str) -> ObjectiveTimerSnapshot {
    ObjectiveTimerSnapshot {
        name: String::from(name),
        seconds_until_spawn,
        status: String::from(status),
    }
}

fn aug_snap(id: &str, name: &str, tier: &str, summary: &str) -> MayhemAugmentSnapshot {
    MayhemAugmentSnapshot {
        id: String::from(id),
        name: String::from(name),
        tier: String::from(tier),
        summary: String::from(summary),
    }
}

fn plain_advice(
    db: &PatchDatabase,
    m: &MetaBuildData,
    g: &InGameState,
    page: Option<ActivePage<'_>>,
) -> ItemizationAdvice {
    let threat = compute_enemy_threat(g, db, GameMap::SummonersRift);
    let ctx = ItemizationContext {
        in_game: g,
        map: GameMap::SummonersRift,
        threat: &threat,
        allies: &AllyProfile::default(),
        combat: None,
        lane_diff: 0,
        meta: m,
        page,
    };
    recommend_items(&ctx, db)
}

fn basket_for(
    db: &PatchDatabase,
    target: u32,
    gs: (u32, u8),
    owned: &[u32],
    ct: (&str, &EnemyThreatProfile),
) -> BackBasket {
    let comp = ComponentContext {
        owned_ids: owned,
        champion: db.champion_by_name(ct.0),
        threat: ct.1,
        lane_diff: 0,
        game_time_sec: 1100,
    };
    let ctx = BackBasketContext {
        target_item_id: target,
        sitting_components: &[],
        current_gold: gs.0,
        free_item_slots: gs.1,
        map: GameMap::SummonersRift,
        component_ctx: comp,
    };
    solve_back_basket(&ctx, db)
}

fn step_ids(plan: &ComponentOrderPlan) -> Vec<u32> {
    plan.steps.iter().map(|s| s.item_id).collect()
}

fn basket_ids(b: &BackBasket) -> Vec<u32> {
    b.items.iter().map(|i| i.item_id).collect()
}

fn sitting_rec(
    kind: Sck,
    item_id: u32,
    remaining_cost: u32,
    priority: f32,
    upgrades_into: Option<u32>,
) -> SittingComponentRecommendation {
    SittingComponentRecommendation {
        kind,
        item_id,
        name: String::new(),
        remaining_cost,
        priority,
        short_reason: String::new(),
        upgrades_into,
    }
}

pub(super) fn heavy_ap_enemies() -> Vec<PlayerSnapshot> {
    rows(&[
        "Syndra|C|MID|18|12,2,6,220|6655,4645,3089,3020",
        "Vladimir|C|TOP|18|10,2,5,210|4645,3089,3157,3020",
        "Ahri|C|UTILITY|17|8,3,12,160|3118,4645,3020",
    ])
}

pub(super) fn kayle_crit_enemies() -> Vec<PlayerSnapshot> {
    rows(&[
        "Garen|C|NONE|21|22,12,9,60|3006,3046,6676,3031,3036,1038",
        "Jarvan IV|C|NONE|21|10,11,28,55|6697,3068,6692,6676,3031",
        "Tryndamere|C|NONE|20|6,8,29,50|3006,3153,3031,3033,1037",
        "Nilah|C|NONE|21|6,10,20,50|6676,3006,3031,1037",
        "Zoé|C|NONE|21|1,9,26,45|6655,4645,3020",
    ])
}

fn ap_cc_enemies() -> Vec<PlayerSnapshot> {
    rows(&[
        "Syndra|C|JUNGLE|14|10,4,5,160|6653,4645,3157,3020",
        "Ahri|C|MIDDLE|14|5,6,8,190|6655,4645,3020",
        "Nautilus|C|UTILITY|12|2,6,11,20|3068,3111",
        "Jinx|C|BOTTOM|13|6,8,4,140|6672,3124,3006",
        "Aatrox|C|TOP|14|0,9,0,120|3078,3111",
    ])
}

fn jinx_vs_healers() -> InGameState {
    let p = rows(&[
        "Jinx|O|BOTTOM|13|5,2,4,190|3032,3031,3006|*",
        "Aatrox|C|TOP|14|6,2,4,180|3068,3075,3047",
        "Soraka|C|UTILITY|12|1,1,14,20|6617,3083",
        "Malzahar|C|MID|13|4,2,6,170|6653,3020",
    ]);
    make_in_game("Jinx", 1500, 1400, 3, p)
}

fn jinx_alone(items: &[u32]) -> InGameState {
    let p = vec![
        player(("Jinx", "ORDER", "BOTTOM"), 9, (1, 1, 1, 80), items, true),
        parse_row("Ahri|C|MID|9|1,1,1,80|"),
    ];
    make_in_game("Jinx", 600, 500, 4, p)
}

fn live_stats() -> ChampionStatsSnapshot {
    ChampionStatsSnapshot {
        attack_damage: 180.0,
        ability_power: 180.0,
        attack_speed: 1.4,
        crit_chance: 0.5,
        crit_damage: 1.75,
        ability_haste: 20.0,
        max_health: 2000.0,
        armor: 70.0,
        magic_resist: 45.0,
        ..ChampionStatsSnapshot::default()
    }
}

#[test]
fn team_gold_diff_lane_diff_and_unspent_alert_are_exact() -> Result<(), CoreError> {
    let db = fixture_db()?;
    let p = rows(&[
        "Ahri|C|MID|11|3,2,3,130|3118,3020,3340|*",
        "Syndra|O|MID|12|6,1,2,145|6655,3020",
        "Jinx|O|BOTTOM|11|5,0,3,160|3032",
    ]);
    let game = make_in_game("Ahri", 960, 1420, 3, p);
    let s = compute_team_gold(&game, &db, GameMap::SummonersRift);
    assert_eq!(
        (
            s.allies_equipped_gold,
            s.enemies_equipped_gold,
            s.team_gold_diff
        ),
        (3800, 6950, -3150)
    );
    let lane = need(s.lane_diff)?;
    assert_eq!(
        (lane.opponent_champion.as_str(), lane.diff),
        ("Syndra", -150)
    );
    let jinx = need(s.players.iter().find(|x| x.champion == "Jinx"))?;
    assert!(jinx.unspent_alert && jinx.estimated_unspent_gold >= 1300);
    assert!(
        compute_team_gold(&game, &db, GameMap::HowlingAbyss)
            .lane_diff
            .is_none()
    );
    Ok(())
}

#[test]
fn hybrid_champion_damage_profile_adapts_to_real_items() -> Result<(), CoreError> {
    let db = fixture_db()?;
    let rift = GameMap::SummonersRift;
    let mp = rows(&[
        "Ahri|O|MID|12|3,2,3,140|3118,3020|*",
        "Kai'Sa|C|BOTTOM|13|6,1,4,160|3087,3115,3157",
        "Syndra|C|MID|13|7,1,3,155|6655,4645,3020",
    ]);
    let mt = compute_enemy_threat(&make_in_game("Ahri", 1100, 1400, 3, mp), &db, rift);
    let km = need(mt.enemies.iter().find(|e| e.champion == "Kai'Sa"))?;
    assert!(km.damage_profile.magic > 0.55 && mt.magic_share > 0.65);

    let pp = rows(&[
        "Ahri|O|MID|12|3,2,3,140|3118,3020|*",
        "Kai'Sa|C|BOTTOM|13|6,1,4,160|6672,6676,3031",
    ]);
    let pt = compute_enemy_threat(&make_in_game("Ahri", 1100, 1400, 3, pp), &db, rift);
    assert!(need(pt.enemies.first())?.damage_profile.physical > 0.85);
    Ok(())
}

#[test]
fn threat_scaling_shifts_from_early_bully_to_late_hypercarry() -> Result<(), CoreError> {
    let db = fixture_db()?;
    let rift = GameMap::SummonersRift;
    let ep = rows(&[
        "Ahri|O|MID|6|1,1,0,55|3802|*",
        "Renekton|C|TOP|6|1,1,0,55|3044",
        "Kayle|C|BOTTOM|6|1,1,0,55|3044",
    ]);
    let lp = rows(&[
        "Ahri|O|MID|16|4,4,4,220|3118,4645,3089|*",
        "Renekton|C|TOP|16|4,4,4,220|3071,3053",
        "Kayle|C|BOTTOM|16|4,4,4,220|3071,3053",
    ]);
    let early = compute_enemy_threat(&make_in_game("Ahri", 420, 900, 4, ep), &db, rift);
    let late = compute_enemy_threat(&make_in_game("Ahri", 1920, 900, 2, lp), &db, rift);
    assert_eq!(
        early.primary_threat.as_ref().map(|e| e.champion.as_str()),
        Some("Renekton")
    );
    assert_eq!(
        late.primary_threat.as_ref().map(|e| e.champion.as_str()),
        Some("Kayle")
    );
    Ok(())
}

#[test]
fn slot1_core_started_item_and_boots_timing_hold() -> Result<(), CoreError> {
    let db = fixture_db()?;
    let meta = ahri_meta();
    let roster = rows(&[
        "Ahri|O|MID|8|1,1,1,75|1001|*",
        "Syndra|C|MID|9|5,0,2,85|6655,3020",
        "Nautilus|C|UTILITY|7|0,1,6,15|3111",
    ]);
    let dec = eval_solo(&db, &meta, (600, 1300, 4), roster);
    assert_eq!(
        (dec.itemization.target_slot, top_rec(&dec), boots_id(&dec)),
        (ItemSlot::Slot1, Some(3118), Some(3111))
    );
    let run = |items: &[u32]| {
        let lp = vec![
            player(("Ahri", "ORDER", "MID"), 9, (2, 1, 1, 90), items, true),
            parse_row("Syndra|C|MID|9|1,2,1,85|6655"),
        ];
        eval_solo(&db, &meta, (700, 400, 4), lp)
    };
    let started = run(&[3145, 1001]);
    let first = need(started.itemization.recommended_items.first())?;
    assert_eq!(
        (
            first.item_id,
            first.short_reason.as_str(),
            started.itemization.boots_due
        ),
        (6655, "Item en cours", false)
    );
    let after = run(&[3118, 1001]);
    assert!(after.itemization.boots_due);
    assert_eq!(
        after.component_order.as_ref().map(|o| o.target_item_id),
        boots_id(&after)
    );
    Ok(())
}

#[test]
fn slot3_pivots_for_tanks_assassins_ap_and_lifeline() -> Result<(), CoreError> {
    let db = fixture_db()?;
    let (am, bm) = (ahri_meta(), bruiser_meta());
    let run = |m, tgs, spec| eval_solo(&db, m, tgs, rows(spec));
    let td = run(
        &am,
        (1500, 1600, 3),
        &[
            "Ahri|O|MID|14|5,2,5,190|3118,4645,3020|*",
            "Dr. Mundo|C|TOP|14|6,2,5,180|3084,3083,3065",
            "Tahm Kench|C|UTILITY|13|2,2,12,60|3084,3068",
        ],
    );
    assert_eq!(
        (td.itemization.target_slot, top_rec(&td)),
        (ItemSlot::Slot3, Some(6653))
    );
    assert!(td.threat.alerts.iter().any(|a| a == "Double Tank HP"));

    let zd = run(
        &am,
        (1400, 1650, 3),
        &[
            "Ahri|O|MID|13|3,4,4,170|3118,4645,3020|*",
            "Zed|C|MID|15|11,1,3,185|6697,6692,3158",
        ],
    );
    assert!(top_rec(&zd) == Some(3157) && has_sit(&zd, Sck::SeekersArmguard, 2420));

    let md = run(
        &bm,
        (1450, 1420, 3),
        &[
            "Renekton|O|TOP|13|3,3,3,175|6692,3071,3111|*",
            "Syndra|C|MID|15|8,1,4,195|6655,4645,3020",
            "Kai'Sa|C|BOTTOM|13|5,2,5,170|3087,3115,3157",
        ],
    );
    assert!(top_rec(&md) == Some(3156) && has_sit(&md, Sck::Hexdrinker, 3155));

    let sd = run(
        &bm,
        (1750, 1420, 2),
        &[
            "Renekton|O|TOP|15|4,3,4,210|6692,3071,3053,3111|*",
            "Syndra|C|MID|15|8,1,4,195|6655,4645,3020",
        ],
    );
    assert!(rec_ids(&sd).iter().all(|&id| id != 3156 && id != 2051));
    assert!(!has_sit(&sd, Sck::Hexdrinker, 3155));
    Ok(())
}

#[test]
fn anti_heal_qss_and_enemy_counters_follow_threats_and_pool() -> Result<(), CoreError> {
    let db = fixture_db()?;
    let g = jinx_vs_healers();
    let base = evaluate_match(&g, GameMode::RankedSolo, &db, &jinx_meta());
    assert!(!has_sit(&base, Sck::QuicksilverSash, 3140));
    let mut m = jinx_meta();
    let _ = m
        .slot_priors
        .insert(ItemSlot::Slot4, vec![stat(3139, 0.530, 0.20)]);
    let d = evaluate_match(&g, GameMode::RankedSolo, &db, &m);
    assert_eq!(top_rec(&d), Some(3033));
    assert!(d.threat.alerts.iter().any(|a| a == "Anti-heal requis"));
    assert!(has_sit(&d, Sck::QuicksilverSash, 3140) && has_sit(&d, Sck::AntiHeal, 3123));

    let ctrs = |c: &str| -> Vec<u32> {
        d.itemization
            .enemy_counters
            .iter()
            .find(|x| x.champion == c)
            .map_or_default(|x| x.items.iter().map(|i| i.item_id).collect())
    };
    let healers: Vec<&str> = d
        .threat
        .enemies
        .iter()
        .filter(|e| e.tags.iter().any(|t| t == "Soin élevé"))
        .map(|e| e.champion.as_str())
        .collect();
    assert!(!healers.is_empty() && healers.iter().all(|h| ctrs(h).contains(&3033)));
    assert_eq!(d.itemization.enemy_counters.len(), d.threat.enemies.len());
    assert!(
        d.itemization
            .enemy_counters
            .iter()
            .all(|c| c.items.len() <= 2)
    );
    Ok(())
}

#[test]
fn component_order_prioritizes_spikes_defenses_and_owned() -> Result<(), CoreError> {
    let db = fixture_db()?;
    let neut = EnemyThreatProfile::default();
    let phys = EnemyThreatProfile {
        burst_ad: 0.85,
        physical_share: 0.75,
        ..neut.clone()
    };
    let mag = EnemyThreatProfile {
        burst_ap: 0.85,
        magic_share: 0.72,
        ..neut.clone()
    };
    let plan = |c: &str, t: u32, own: &[u32], th: &EnemyThreatProfile, ld: i32| {
        let ctx = ComponentContext {
            owned_ids: own,
            champion: db.champion_by_name(c),
            threat: th,
            lane_diff: ld,
            game_time_sec: 720,
        };
        need(prioritize_components(&ctx, &db, t))
    };
    let ids =
        |c, t, th, ld| -> Result<Vec<u32>, CoreError> { Ok(step_ids(&plan(c, t, &[], th, ld)?)) };
    assert_eq!(ids("Ahri", 6655, &neut, 0)?, [3802, 3145, 1052]);
    assert_eq!(ids("Renekton", 3071, &neut, 250)?, [3044, 1037, 3067]);
    assert_eq!(ids("Renekton", 3071, &neut, -600)?, [3044, 3067, 1037]);
    assert_eq!(ids("Jinx", 3031, &neut, 0)?, [1038, 1037, 1018]);
    assert_eq!(ids("Ahri", 3157, &phys, -200)?, [2420, 1058]);
    let maw = plan("Renekton", 3156, &[3155], &mag, 0)?;
    assert_eq!(
        (maw.total_remaining_cost, step_ids(&maw)),
        (1800, vec![3133])
    );
    let lud = plan("Ahri", 6655, &[3020, 1052], &neut, 0)?;
    assert_eq!(
        lud.steps.first().map(|s| (s.item_id, s.remaining_cost)),
        Some((3802, 800))
    );
    Ok(())
}

#[test]
fn back_basket_handles_budgets_and_owned_leaves() -> Result<(), CoreError> {
    let db = fixture_db()?;
    let neut = EnemyThreatProfile::default();
    let mag = EnemyThreatProfile {
        burst_ap: 0.80,
        magic_share: 0.68,
        ..neut.clone()
    };
    let chk = |tgt, gs, own: &[u32], ch, th, exp: &[u32], spent| {
        let basket = basket_for(&db, tgt, gs, own, (ch, th));
        assert_eq!(
            (basket_ids(&basket), basket.spent_gold),
            (exp.to_vec(), spent)
        );
    };
    let rn =
        |tgt, gs, own: &[u32], exp: &[u32], spent| chk(tgt, gs, own, "Renekton", &mag, exp, spent);
    let ah =
        |tgt, gs, own: &[u32], exp: &[u32], spent| chk(tgt, gs, own, "Ahri", &neut, exp, spent);
    rn(3156, (450, 3), &[3111], &[1033], 400);
    chk(3031, (875, 3), &[3006], "Jinx", &neut, &[1037], 875);
    ah(6655, (1350, 3), &[3020], &[3802, 2055], 1275);
    rn(3156, (1420, 3), &[3111], &[3155, 2055], 1375);
    rn(3156, (2100, 1), &[3111, 1036], &[3155, 3133], 2000);
    ah(6655, (850, 3), &[3020, 1052], &[3802], 800);
    ah(3089, (2500, 3), &[3020, 1058], &[3089, 2055], 2475);
    ah(3089, (1300, 3), &[3020, 1058], &[1058, 2055], 1275);
    ah(6655, (1575, 3), &[], &[3802, 1001, 2055], 1575);
    Ok(())
}

#[test]
fn back_basket_handles_tight_slots_and_wards() -> Result<(), CoreError> {
    let db = fixture_db()?;
    let neut = EnemyThreatProfile::default();
    let mag = EnemyThreatProfile {
        burst_ap: 0.80,
        magic_share: 0.68,
        ..neut.clone()
    };
    let tight = basket_for(&db, 3156, (900, 1), &[3111], ("Renekton", &mag));
    assert_eq!((tight.items.len(), tight.free_slots_after), (1, 0));
    let zero = basket_for(&db, 3156, (850, 0), &[3111, 3155, 3133], ("Renekton", &mag));
    assert_eq!(
        (
            zero.items.first().map(|i| i.kind),
            basket_ids(&zero),
            zero.free_slots_after
        ),
        (Some(PurchaseKind::ItemCompletion), vec![3156, 2055], 0)
    );
    let clv = basket_for(&db, 3071, (900, 3), &[3047, 1037], ("Renekton", &neut));
    assert!(clv.items.iter().all(|i| i.item_id != 1037));
    let ward = basket_for(&db, 3031, (100, 0), &[3006, 2055], ("Jinx", &neut));
    assert_eq!(
        (
            basket_ids(&ward),
            ward.items.first().map(|i| i.slot_delta),
            ward.free_slots_after
        ),
        (vec![2055], Some(0), 0)
    );
    Ok(())
}

#[test]
fn back_basket_prioritizes_affordable_sitting_and_map_fillers() -> Result<(), CoreError> {
    let db = fixture_db()?;
    let neut = EnemyThreatProfile::default();
    let solve = |t, sit: &[SittingComponentRecommendation], g, map, c, own: &[u32]| {
        let comp = ComponentContext {
            owned_ids: own,
            champion: db.champion_by_name(c),
            threat: &neut,
            lane_diff: 0,
            game_time_sec: 720,
        };
        let ctx = BackBasketContext {
            target_item_id: t,
            sitting_components: sit,
            current_gold: g,
            free_item_slots: 3,
            map,
            component_ctx: comp,
        };
        basket_ids(&solve_back_basket(&ctx, &db))
    };
    let anti = [sitting_rec(Sck::AntiHeal, 3916, 800, 0.85, Some(3165))];
    assert_eq!(
        solve(6655, &anti, 1250, GameMap::SummonersRift, "Ahri", &[3020]),
        [3916, 1052]
    );
    assert_eq!(
        solve(6655, &[], 1350, GameMap::HowlingAbyss, "Ahri", &[3020]),
        [3802]
    );
    let pair = [
        sitting_rec(Sck::QuicksilverSash, 3140, 1300, 0.92, Some(3139)),
        sitting_rec(Sck::AntiHeal, 3123, 800, 0.88, Some(3033)),
    ];
    assert_eq!(
        solve(3031, &pair, 900, GameMap::SummonersRift, "Jinx", &[3006]),
        [3123, 2055]
    );
    Ok(())
}

#[test]
fn full_engine_pipeline_advises_and_late_gold_never_overflows() -> Result<(), CoreError> {
    let db = fixture_db()?;
    let m = ahri_meta();
    let mut g = make_in_game("Ahri", 1300, 1420, 3, rows(BENCH_ROSTER));
    g.champion_stats = Some(live_stats());
    assert_ne!(plain_advice(&db, &m, &g, None).recommended_items.len(), 0);

    assert!(
        evaluate_match(&g, GameMode::RankedSolo, &db, &m)
            .back_basket
            .is_some()
    );

    let late = make_in_game("Ahri", 2200, 1500, 1, rows(LATE_GAME_ROSTER));
    let gold = compute_team_gold(&late, &db, GameMap::SummonersRift);
    assert!(gold.allies_equipped_gold + gold.enemies_equipped_gold > u32::from(u16::MAX));
    let threat = compute_enemy_threat(&late, &db, GameMap::SummonersRift);
    let syn = need(threat.enemies.iter().find(|e| e.champion == "Syndra"))?;
    let mal = need(threat.enemies.iter().find(|e| e.champion == "Malzahar"))?;
    assert!(
        syn.equipped_gold > mal.equipped_gold + 6000 && syn.threat_score > mal.threat_score + 0.15
    );
    Ok(())
}

#[test]
fn guards_reject_tier3_boots_manaless_mana_and_illegal_overrides() -> Result<(), CoreError> {
    let db = fixture_db()?;
    let vlad = parse_meta(
        8,
        LaneRole::Mid,
        &[4645, 3089, 3157],
        "B:3020=.525/.50,3111=.515/.25|1:4645=.53/.45",
    );
    let vp = rows(&[
        "Vladimir|O|MID|8|2,1,1,78|1001|*",
        "Syndra|C|MID|9|5,0,2,88|6655,3020",
        "Nautilus|C|UTILITY|7|0,1,6,18|3111",
    ]);
    let vd = eval_solo(&db, &vlad, (600, 1300, 4), vp);
    assert!(
        vd.itemization
            .boots_candidates
            .iter()
            .all(|b| b.item_id != 3173)
    );
    assert_eq!(boots_id(&vd), Some(3111));
    assert!(
        vd.itemization
            .sitting_components
            .iter()
            .all(|s| s.kind != Sck::EarlyMana)
    );

    let rp = rows(&[
        "Renekton|O|TOP|15|4,3,4,210|6692,3071,3053,3111|*",
        "Syndra|C|MID|15|8,1,4,195|6655,4645,3020",
    ]);
    let g = make_in_game("Renekton", 1750, 1400, 2, rp);
    let pick = BuildSelection {
        target_item_id: Some(3156),
        ..BuildSelection::default()
    };
    let dec = evaluate_match_for_target(&g, GameMode::RankedSolo, &db, &bruiser_meta(), pick);
    assert_ne!(
        dec.back_basket.as_ref().map(|b| b.target_item_id),
        Some(3156)
    );
    let neut = EnemyThreatProfile::default();
    let dir = basket_for(&db, 3156, (1400, 2), &[3053, 3111], ("Renekton", &neut));
    assert!(dir.items.iter().all(|i| !matches!(
        i.kind,
        PurchaseKind::EpicComponent | PurchaseKind::BasicComponent
    )));
    Ok(())
}

#[test]
fn meta_query_and_slot_stat_volume_and_paths_work() -> Result<(), CoreError> {
    let db = fixture_db()?;
    let g = make_in_game("Ahri", 1200, 1400, 3, rows(BENCH_ROSTER));
    let mq = |mode| {
        meta_query_for_match(
            &g,
            mode,
            String::from("16.23.1"),
            EloBracket::EmeraldPlus,
            &db,
        )
    };
    let (rq, aq) = (mq(GameMode::RankedSolo), mq(GameMode::Aram));
    assert_eq!(
        (rq.champion_id, rq.role, rq.opponent_id),
        (103, LaneRole::Mid, Some(134))
    );
    assert_eq!((aq.role, aq.opponent_id), (LaneRole::Aram, None));

    let vm = parse_meta(
        103,
        LaneRole::Mid,
        &[3118, 4645, 3089],
        "2:3157=.49/.02/80|3:3157=.56/.28/25000",
    );
    let sp = rows(&[
        "Ahri|O|MID|15|5,2,5,210|3118,4645,3089,3020|*",
        "Zed|C|MID|15|9,2,4,200|6697,6692,3158",
    ]);
    let s4 = eval_solo(&db, &vm, (1800, 1600, 2), sp);
    let zh = need(
        s4.itemization
            .recommended_items
            .iter()
            .find(|r| r.item_id == 3157),
    )?;
    assert!(zh.slot_win_rate.is_some_and(|w| w > 0.555));
    Ok(())
}

#[test]
fn off_meta_counters_ignored_and_core_paths_followed() -> Result<(), CoreError> {
    let db = fixture_db()?;
    let mut gm = ahri_meta();
    let ghost = SlotItemStat {
        games: 1,
        pick_rate: 0.0003,
        raw_win_rate: 1.0,
        smoothed_win_rate: 0.52,
        ..stat(3075, 0.52, 0.0)
    };
    gm.slot_priors
        .entry(ItemSlot::Slot3)
        .or_default()
        .push(ghost);
    let run = |items: &[u32], m: &MetaBuildData| {
        let p = vec![
            player(("Ahri", "ORDER", "MID"), 16, (5, 5, 5, 60), items, true),
            parse_row("Zed|C|MID|16|12,2,4,60|6697,6692,3158"),
            parse_row("Jinx|C|BOTTOM|16|10,3,4,60|3032,3031,3006"),
        ];
        rec_ids(&evaluate_match(
            &make_in_game("Ahri", 1200, 250, 3, p),
            GameMode::Aram,
            &db,
            m,
        ))
    };
    let late = run(&[3118, 3020, 3157], &gm);
    assert_eq!(late.first(), Some(&4645));
    assert!(!late.contains(&3075));
    assert_eq!(
        run(&[3118, 4645, 3157, 3102, 3089, 3020], &gm),
        Vec::<u32>::new()
    );

    let pm = with_paths(
        ahri_meta(),
        &[
            (&[3118, 4645, 3089], 6000, 3200),
            (&[6655, 6653, 3157], 5000, 2600),
        ],
    );
    assert_eq!(run(&[3118, 3020], &pm).first(), Some(&4645));
    assert_eq!(run(&[6655, 3020], &pm).first(), Some(&6653));
    Ok(())
}

#[test]
fn augments_pivot_item_pool_and_synergize_by_stats() -> Result<(), CoreError> {
    let db = fixture_db()?;
    let run = |id: &str| -> Vec<ScoredItemRecommendation> {
        let p = rows(&["Ahri|O|MID|9|2,2,2,40|3020|*", "Zed|C|MID|9|2,2,2,40|3158"]);
        let mut g = make_in_game("Ahri", 600, 400, 5, p);
        g.mayhem = Some(MayhemStateSnapshot {
            picked_augments: vec![aug_snap(id, "Augment", "Prismatique", "")],
            ..MayhemStateSnapshot::default()
        });
        evaluate_match(&g, GameMode::AramMayhem, &db, &ahri_meta())
            .itemization
            .recommended_items
    };
    assert!(
        run("ARAM_Deft")
            .iter()
            .all(|r| r.item_id != 3084 && r.item_id != 3031)
    );
    let hs = run("ARAM_Quest_SteelYourHeart");
    let f = need(hs.first())?;
    assert_eq!(
        (f.item_id, f.short_reason.as_str()),
        (3084, "Pivot Augment")
    );
    assert!(
        run("ARAM_JeweledGauntlet")
            .iter()
            .take(3)
            .any(|r| r.item_id == 3031)
    );
    assert!(
        run("ARAM_escAPADe")
            .first()
            .and_then(|r| db.item(r.item_id))
            .is_some_and(|e| e.stats.ad > 0.0 && e.stats.ap < 1.0)
    );
    let axes = augment_axes(&[aug_snap(
        "dw",
        "A",
        "P",
        "Vitesse d'attaque et effets à l'impact",
    )]);
    let speed = stat_axes(&NormalizedStats {
        attack_speed: 0.45,
        ..NormalizedStats::default()
    });
    let magic = stat_axes(&NormalizedStats {
        ap: 100.0,
        ..NormalizedStats::default()
    });
    assert!(augment_synergy(&axes, &speed) > augment_synergy(&axes, &magic));
    Ok(())
}

fn ranked_draft() -> Result<ChampSelectState, CoreError> {
    need(
        MockEngine::default()
            .load_scenario(MockScenarioId::ChampSelectRanked)
            .champ_select,
    )
}

fn mid_meta(db: &PatchDatabase, id: u32, key: &str, opponent_id: Option<u32>) -> MetaBuildData {
    let query = MetaQuery {
        patch: String::from("offline"),
        champion_id: id,
        champion_key: String::from(key),
        role: LaneRole::Mid,
        elo: EloBracket::EmeraldPlus,
        opponent_id,
    };
    build_fallback_meta(&query, Some(db))
}

fn counter_names(bundle: &ChampSelectBundle) -> Vec<&str> {
    bundle
        .counters
        .iter()
        .map(|counter| counter.champion_name.as_str())
        .collect()
}

#[test]
fn champ_select_bundle_resolves_counters_and_aram() -> Result<(), CoreError> {
    let db = builtin_fallback_db();
    let cs = ranked_draft()?;
    let lm = mid_meta(&db, 103, "Ahri", Some(238));
    let om = mid_meta(&db, 238, "Zed", None);
    let ctx = ChampSelectContext {
        db: &db,
        pool: &ChampionPoolConfig::default(),
        opponent_override: Some("Zed"),
        role_override: None,
        flash_key: FlashKey::D,
    };
    let bundle = build_champ_select_bundle(&cs, GameMode::RankedSolo, lm, Some(&om), ctx);
    assert!(bundle.opponent_overridden && bundle.opponent_name == "Zed");
    assert!(
        bundle
            .meta
            .rune_page
            .as_ref()
            .is_some_and(|r| r.matchup_specific)
    );
    assert_eq!(
        counter_names(&bundle),
        ["Fizz", "Sylas", "Orianna", "Ahri", "Viktor"]
    );
    assert!(
        bundle.counters[2]
            .reasons
            .contains(&String::from("Apporte : Dégâts AP, Waveclear"))
            && bundle.aram_modifiers.is_none()
    );
    let aram = build_champ_select_bundle(
        &cs,
        GameMode::AramMayhem,
        bundle.meta,
        None,
        ChampSelectContext {
            opponent_override: None,
            ..ctx
        },
    );
    assert!(aram.aram_modifiers.is_some());
    Ok(())
}

#[test]
fn counters_skip_unavailable_champions_and_need_an_opponent() -> Result<(), CoreError> {
    let db = builtin_fallback_db();
    let mut cs = ranked_draft()?;
    cs.bans.push(String::from("Fizz"));
    cs.allies[0].champion = String::from("Sylas");
    cs.enemies[0].champion = String::from("Viktor");
    let lm = mid_meta(&db, 103, "Ahri", None);
    let om = mid_meta(&db, 238, "Zed", None);
    let ctx = ChampSelectContext {
        db: &db,
        pool: &ChampionPoolConfig::default(),
        opponent_override: None,
        role_override: None,
        flash_key: FlashKey::D,
    };
    let known = build_champ_select_bundle(&cs, GameMode::RankedSolo, lm.clone(), Some(&om), ctx);
    assert_eq!(counter_names(&known), ["Orianna", "Ahri"]);
    assert_ne!(lm.counters, []);
    let blind = build_champ_select_bundle(&cs, GameMode::RankedSolo, lm, None, ctx);
    assert_eq!(blind.counters, []);
    Ok(())
}

#[test]
fn builtin_fallback_evaluates_all_mock_ingame_scenarios() -> Result<(), CoreError> {
    let db = builtin_fallback_db();
    let mut mock = MockEngine::default();
    for sc in [
        MockScenarioId::InGameRift,
        MockScenarioId::InGameAram,
        MockScenarioId::InGameMayhem,
    ] {
        let snap = mock.load_scenario(sc);
        let (mode, ig) = (need(snap.game_mode)?, need(snap.in_game)?);
        let mq = meta_query_for_match(&ig, mode, db.patch.clone(), EloBracket::EmeraldPlus, &db);
        let dec = evaluate_match(&ig, mode, &db, &build_fallback_meta(&mq, Some(&db)));
        assert!(
            !dec.itemization.recommended_items.is_empty()
                && dec.back_basket.is_some()
                && !dec.enemy_summoners.is_empty()
        );
        assert!(sc != MockScenarioId::InGameMayhem || dec.mayhem_advice.is_some());
    }
    Ok(())
}

#[test]
fn role_resolution_infers_champion_role_without_blind_mid_fallback() {
    let gnar = ChampionProfile {
        id: 150,
        key: String::from("Gnar"),
        name: String::from("Gnar"),
        archetypes: vec![ChampionArchetype::Fighter, ChampionArchetype::Tank],
        ..ChampionProfile::default()
    };
    let pool = ChampionPoolConfig {
        jungle: vec![String::from("Gnar")],
        ..ChampionPoolConfig::default()
    };
    let meraki = ChampionProfile {
        id: 999,
        key: String::from("CustomMage"),
        name: String::from("CustomMage"),
        archetypes: vec![ChampionArchetype::Mage],
        primary_role: Some(LaneRole::Support),
        ..ChampionProfile::default()
    };
    let res = |m, r, ov, ch, pr, pl| resolve_lane_role(m, r, ov, (ch, Some(pr), pl));
    assert_eq!(
        res(GameMode::NormalDraft, "FLEX", None, "Gnar", &gnar, None),
        (LaneRole::Top, false)
    );
    assert_eq!(
        res(
            GameMode::RankedSolo,
            "TOP",
            Some(LaneRole::Mid),
            "Gnar",
            &gnar,
            None
        ),
        (LaneRole::Mid, true)
    );
    assert_eq!(
        res(
            GameMode::NormalDraft,
            "FLEX",
            None,
            "Gnar",
            &gnar,
            Some(&pool)
        )
        .0,
        LaneRole::Jungle
    );
    assert_eq!(
        res(GameMode::NormalDraft, "", None, "CustomMage", &meraki, None).0,
        LaneRole::Support
    );
}

fn ahri_sale(
    db: &PatchDatabase,
    items: &[u32],
    sg: (u8, u32),
    aug: Option<&str>,
    m: &MetaBuildData,
) -> Option<SellAdvice> {
    let p = vec![
        player(("Ahri", "ORDER", "MID"), 16, (5, 5, 5, 60), items, true),
        parse_row("Zed|C|MID|16|12,2,4,60|6697,6692,3158"),
    ];
    let mut g = make_in_game("Ahri", 1800, sg.1, sg.0, p);
    g.mayhem = aug.map(|name| MayhemStateSnapshot {
        picked_augments: vec![aug_snap("u", name, "Or", "")],
        ..MayhemStateSnapshot::default()
    });
    evaluate_match(&g, GameMode::NormalDraft, db, m)
        .itemization
        .sell_advice
}

#[test]
fn sell_advice_handles_bad_items_starters_and_upgrades() -> Result<(), CoreError> {
    let db = fixture_db()?;
    let base = ahri_meta();
    let sale = |it: &[u32], sg, a, m| ahri_sale(&db, it, sg, a, m);
    let bad = [3118, 4645, 3089, 3157, 3075, 3020];
    let swap = need(sale(&bad, (0, 5000), None, &base))?;
    let tgt = need(swap.replacement)?;
    assert_eq!((swap.item_id, tgt.missing_gold), (3075, 0));
    assert!(tgt.net_cost > 0);
    assert_eq!(
        sale(&bad, (0, 5000), Some("Cotte épineuse améliorée"), &base),
        None
    );

    let mut lm = ahri_meta();
    lm.slot_priors
        .entry(ItemSlot::Slot1)
        .or_default()
        .push(stat(6653, 0.60, 0.01));
    lm.slot_priors
        .entry(ItemSlot::Slot2)
        .or_default()
        .retain(|s| s.item_id != 6653);
    for s in lm.slot_priors.entry(ItemSlot::Slot3).or_default() {
        if s.item_id == 6653 {
            *s = stat(6653, 0.40, 0.035);
        } else if s.item_id == 3135 {
            s.raw_win_rate = 0.62;
        }
    }
    let coh = [3118, 4645, 3089, 3157, 6653, 3020];
    assert_eq!(sale(&coh, (0, 5000), None, &lm), None);
    assert_eq!(sale(&coh, (0, 5000), None, &base), None);
    assert_eq!(
        sale(
            &[3075, 3071, 3053, 3156, 3089, 3020],
            (0, 5000),
            None,
            &base
        ),
        None
    );

    let full = [3118, 4645, 3020, 1056, 1036, 1018];
    let blk = need(sale(&full, (0, 1300), None, &base))?;
    assert_eq!((blk.item_id, blk.replacement), (1056, None));
    assert_eq!(sale(&full, (1, 1300), None, &base), None);
    assert_eq!(sale(&full, (0, 0), None, &base), None);
    Ok(())
}

#[test]
fn support_quest_slot_and_page_starters_behave_cleanly() -> Result<(), CoreError> {
    let mut db = fixture_db()?;
    need(db.items.get_mut(&3118))?
        .exclusivity
        .push(ExclusivityGroup::Support);
    let sup = parse_meta(
        103,
        LaneRole::Support,
        &[3157],
        "1:3118=.5/.9,3089=.5/.1|2:3157=.5/.8,3089=.5/.2",
    );
    let ev = weigh_candidates(&sup, &db, &[3118], &[3157, 3089].into(), ItemSlot::Slot1);
    assert!(ev[&3157].popularity > ev[&3089].popularity);

    let mut aram = parse_meta(
        54,
        LaneRole::Aram,
        &[3068, 3075, 3065],
        "1:3068=.56/.38,3118=.49/.52|2:3075=.56/.35,4645=.50/.45|3:3065=.57/.30,3157=.51/.35",
    );
    aram = with_paths(
        aram,
        &[
            (&[3068, 3075, 3065], 1200, 680),
            (&[3118, 4645, 3157], 2000, 980),
        ],
    );
    aram.starter_items = vec![3802, 2003];
    aram.starter_options = vec![vec![1028; 4], vec![3802, 2003], vec![2051, 2003]];
    let sids = |ps: &[BuildPage], f: u32| -> Vec<u32> {
        ps.iter()
            .find(|p| p.items.first().is_some_and(|s| s.item.id == f))
            .map_or_default(|p| p.starter_items.iter().map(|i| i.id).collect())
    };
    let ap = build_pages(&aram, &db, GameMap::HowlingAbyss);
    assert_eq!(
        (sids(&ap, 3068), sids(&ap, 3118)),
        (vec![2051, 2003], vec![3802, 2003])
    );
    aram.starter_options.clear();
    assert_eq!(
        sids(&build_pages(&aram, &db, GameMap::HowlingAbyss), 3068),
        [1028]
    );
    Ok(())
}

#[test]
fn build_pages_collapse_permutations_and_name_distinct_families() -> Result<(), CoreError> {
    let db = fixture_db()?;
    let pages = build_pages(&corki_meta(), &db, GameMap::SummonersRift);
    assert_eq!(pages.len(), 2);
    let sorts = pages.iter().find(|p| p.name == "SORTS AD");
    let crit = pages.iter().find(|p| p.name == "CRITIQUE");
    assert_eq!(
        sorts.map(|p| (p.id.as_str(), p.games)),
        Some(("3078-3004-6676", 5400))
    );
    assert_eq!(
        crit.map(|p| (p.id.as_str(), p.games)),
        Some(("3031-6676-3032", 3300))
    );
    for page in &pages {
        let ids: Vec<u32> = page.items.iter().map(|s| s.item.id).collect();
        assert_eq!(
            (ids.len(), ids.iter().collect::<BTreeSet<_>>().len()),
            (5, 5)
        );
        assert!(!ids.contains(&3070) && !ids.contains(&3042));
        for (i, id) in ids.iter().enumerate() {
            assert!(
                db.can_purchase_item(*id, &ids[..i], GameMap::SummonersRift)
                    .is_ok()
            );
        }
        let alts: Vec<u32> = page
            .items
            .iter()
            .flat_map(|s| s.alternatives.iter().map(|a| a.item.id))
            .collect();
        assert_eq!(alts.iter().collect::<BTreeSet<_>>().len(), alts.len());
        assert!(alts.iter().all(|id| !ids.contains(id)));
    }
    let cid = crit.map(|p| p.id.as_str());
    assert_eq!(
        active_page(&pages, None, &[3031, 3032]).map(|p| p.page.id.as_str()),
        cid
    );
    assert_eq!(
        active_page(&pages, Some("inconnu"), &[3031]).map(|p| p.page.id.as_str()),
        cid
    );
    Ok(())
}

#[test]
fn engine_follows_selected_and_inferred_pages() -> Result<(), CoreError> {
    let db = fixture_db()?;
    let m = trinity_meta();
    let g = jinx_alone(&[]);
    let eval = |game: &InGameState, pick| {
        evaluate_match_for_target(game, GameMode::RankedSolo, &db, &m, pick)
    };
    let pf = plain_advice(&db, &m, &g, None)
        .recommended_items
        .first()
        .map(|r| r.item_id);
    assert_eq!(pf, Some(3031));

    let ch = eval(&g, sel("3078-3004-6676"));
    let f = need(ch.itemization.recommended_items.first())?;
    assert_eq!(
        (f.item_id, f.short_reason.as_str()),
        (3078, "Suite du build SORTS AD")
    );
    let pid = ch.itemization.planned_item.as_ref().map(|p| p.item_id);
    assert_eq!(
        (pid, ch.target_item_id, ch.active_page_id.as_deref()),
        (Some(3078), Some(3078), Some("3078-3004-6676"))
    );

    let inf = eval(&g, BuildSelection::default());
    assert_eq!(inf.build_pages.first().map(|p| p.items[0].item.id), pf);
    let og = jinx_alone(&[3078]);
    let dr = eval(&og, BuildSelection::default());
    assert_eq!(dr.active_page_id.as_deref(), Some("3078-3004-6676"));
    let plain_top = plain_advice(&db, &m, &og, None)
        .recommended_items
        .first()
        .map(|r| r.item_id);
    assert_eq!(top_rec(&dr), plain_top);
    Ok(())
}

#[test]
fn late_threat_overrides_page_and_refresh_preserves_bought_alternative() -> Result<(), CoreError> {
    let db = fixture_db()?;
    let jm = with_paths(jinx_meta(), &[(&[3032, 3031, 6673], 5000, 2600)]);
    let late = evaluate_match_for_target(
        &jinx_vs_healers(),
        GameMode::RankedSolo,
        &db,
        &jm,
        sel("3032-3031-6673"),
    );
    assert_eq!(
        late.itemization.planned_item.as_ref().map(|p| p.item_id),
        Some(6673)
    );
    assert!(matches!(top_rec(&late), Some(3033 | 3036)));

    let tm = trinity_meta();
    let mut pages = build_pages(&tm, &db, GameMap::SummonersRift);
    assert_eq!(
        find_page(&pages, "3078-3004-3031").map(|p| p.id.as_str()),
        Some("3078-3004-6676")
    );
    pages.retain(|p| p.id == "3078-3004-6676");
    let alt = PageAlternative {
        item: ResolvedItemRef {
            id: 3031,
            name: String::new(),
            total_gold: 0,
        },
        reason: String::new(),
    };
    need(pages.first_mut().and_then(|p| p.items.first_mut()))?.alternatives = vec![alt];
    let ap = pages.first().map(|page| ActivePage {
        page,
        explicit: true,
    });
    assert_eq!(
        plain_advice(&db, &tm, &jinx_alone(&[3031]), ap)
            .planned_item
            .map(|p| p.item_id),
        Some(3004)
    );
    Ok(())
}

#[test]
fn shared_off_page_and_basic_components_never_hijack_target() -> Result<(), CoreError> {
    let db = fixture_db()?;
    let mut pre = with_paths(corki_meta(), &[(&[6676, 3036, 6673], 4000, 2200)]);
    pre.source = MetaSource::LocalPreset;
    pre.slot_priors.clear();
    let pages = build_pages(&pre, &db, GameMap::SummonersRift);
    let game = jinx_alone(&[3155]);
    assert_ne!(
        plain_advice(&db, &pre, &game, None)
            .recommended_items
            .first()
            .map(|r| r.item_id),
        Some(6676)
    );
    let exp = pages.first().map(|page| ActivePage {
        page,
        explicit: true,
    });
    assert_eq!(
        plain_advice(&db, &pre, &game, exp)
            .recommended_items
            .first()
            .map(|r| r.item_id),
        Some(6676)
    );

    let rm = parse_meta(
        58,
        LaneRole::Top,
        &[3071, 3053, 6692],
        "B:3047=.52/.60|1:3071=.54/.60|2:3053=.55/.50,6692=.51/.15|3:3053=.55/.45,6692=.51/.15",
    );
    let rp = rows(&[
        "Renekton|O|TOP|12|4,2,3,160|3047,3071,1037|*",
        "Zed|C|MID|13|8,2,3,170|6697,6692,3158",
    ]);
    assert_eq!(
        top_rec(&eval_solo(&db, &rm, (1200, 900, 3), rp)),
        Some(3053)
    );
    Ok(())
}

#[test]
fn shared_epic_component_keeps_higher_scored_target() -> Result<(), CoreError> {
    let mut db = fixture_db()?;
    let rookern = need(db.item(2504).cloned())?;
    let _ = db.items.insert(
        4401,
        ItemEntry {
            id: 4401,
            name: String::from("Force"),
            gold: ItemGold {
                base: 2800,
                total: 2800,
                sell: 1960,
                purchasable: true,
            },
            from: vec![1057],
            ..rookern
        },
    );
    need(db.items.get_mut(&2504))?.from = vec![1057];
    let mm = parse_meta(
        54,
        LaneRole::Aram,
        &[3068, 2504, 3075],
        "1:3068=.55/.50|2:2504=.56/.30,4401=.51/.08",
    );
    let mp = rows(&[
        "Ahri|O|MID|11|2,1,5,30|3068,1057|*",
        "Syndra|C|MID|11|5,1,3,50|6655,4645",
    ]);
    assert_eq!(
        top_rec(&evaluate_match(
            &make_in_game("Ahri", 800, 500, 3, mp),
            GameMode::Aram,
            &db,
            &mm
        )),
        Some(2504)
    );
    Ok(())
}

#[test]
fn shop_import_writes_one_item_set_per_page_with_chosen_page_first() -> Result<(), CoreError> {
    let db = fixture_db()?;
    let m = corki_meta();
    let cs = ChampSelectState {
        local_champion: String::from("Corki"),
        local_champion_id: 42,
        assigned_role: String::from("MID"),
        ..ChampSelectState::default()
    };
    for (pid, exp) in [
        ("3078-3004-6676", ["Scio • SORTS AD", "Scio • CRITIQUE"]),
        ("3031-6676-3032", ["Scio • CRITIQUE", "Scio • SORTS AD"]),
    ] {
        let inp = ItemSetBuildInput {
            cs: &cs,
            mode: GameMode::RankedSolo,
            meta: &m,
            page_id: Some(pid),
            db: &db,
        };
        let sets = build_scio_item_sets(&inp)?;
        assert_eq!(
            sets.iter().map(|s| s.title.as_str()).collect::<Vec<_>>(),
            exp
        );
        assert_eq!(sets.iter().map(|s| s.sortrank).collect::<Vec<_>>(), [1, 0]);
        assert_eq!(
            sets.iter()
                .map(|s| s.uid.as_str())
                .collect::<BTreeSet<_>>()
                .len(),
            2
        );
        let blk: Vec<&str> = sets
            .first()
            .and_then(|s| {
                s.blocks
                    .iter()
                    .find(|b| b.block_type.starts_with("Build complet"))
            })
            .map_or_default(|b| b.items.iter().map(|i| i.id.as_str()).collect());
        assert!(pid.split('-').all(|id| blk.contains(&id)));
    }
    Ok(())
}

fn basket_of(items: &[(u32, PurchaseKind)]) -> BackBasket {
    let items = items
        .iter()
        .map(|&(item_id, kind)| BasketItem {
            item_id,
            name: format!("O{item_id}"),
            cost: 0,
            kind,
            slot_delta: 0,
            reason: String::new(),
        })
        .collect();
    BackBasket {
        target_item_id: 3078,
        target_name: String::new(),
        starting_gold: 0,
        spent_gold: 0,
        remaining_gold: 0,
        free_slots_before: 3,
        free_slots_after: 3,
        items,
    }
}

#[test]
fn back_window_requires_reachable_objective_and_real_purchase() -> Result<(), CoreError> {
    let db = fixture_db()?;
    let rift = GameMap::SummonersRift;
    let tg = |sec: u32| {
        let mut g = jinx_alone(&[]);
        g.at_fountain = false;
        g.objectives = vec![
            obj("Baron Nashor", 0, "Disponible"),
            obj("Dragon infernal (1-0)", sec, "Respawn"),
        ];
        g
    };
    let bw = |g: &InGameState, map, b: &BackBasket| compute_back_window(g, map, Some(b), &db);
    let fin = basket_of(&[(3078, PurchaseKind::ItemCompletion)]);
    assert_eq!(
        bw(&tg(55), rift, &fin).map(|x| (x.item_id, x.objective, x.seconds)),
        Some((3078, String::from("Dragon infernal"), 55))
    );
    let cm = basket_of(&[
        (1026, PurchaseKind::BasicComponent),
        (1038, PurchaseKind::EpicComponent),
    ]);
    assert_eq!(bw(&tg(40), rift, &cm).map(|x| x.item_id), Some(1038));
    let weak = basket_of(&[(1026, PurchaseKind::BasicComponent)]);
    for (sec, map, bk) in [
        (55, rift, &weak),
        (55, rift, &basket_of(&[])),
        (29, rift, &fin),
        (70, rift, &fin),
        (55, GameMap::HowlingAbyss, &fin),
    ] {
        assert!(bw(&tg(sec), map, bk).is_none());
    }
    assert!(bw(&tg(30), rift, &fin).is_some());
    let (mut fnt, mut dead) = (tg(55), tg(55));
    fnt.at_fountain = true;
    dead.is_dead = true;
    assert!(bw(&fnt, rift, &fin).is_none() && bw(&dead, rift, &fin).is_none());
    Ok(())
}

#[test]
fn skill_badge_and_upcoming_skills_handle_deviations_and_priority_fallback() {
    let keys = |s: &str| {
        s.chars()
            .filter_map(|c| SkillKey::parse(&c.to_string()))
            .collect::<Vec<_>>()
    };
    let r = |q, w, e, r| SkillRanks { q, w, e, r };
    let (ord, prio, fif) = (
        keys("QWEQQRQWQWRWWEEREE"),
        keys("QEW"),
        keys("QWEQQRQEQEREEWW"),
    );
    let chk = |c, lvl, ow, o: &[SkillKey], exp| assert_eq!(next_skill(c, lvl, ow, o, &prio), exp);
    chk("Ahri", 3, r(1, 1, 0, 0), &ord, Some(SkillKey::E));
    chk("Ahri", 4, r(0, 2, 1, 0), &ord, Some(SkillKey::Q));
    chk("Ahri", 3, r(1, 1, 1, 0), &ord, None);
    chk("Aphelios", 3, r(1, 1, 0, 0), &ord, None);
    chk("Ahri", 6, r(3, 1, 1, 1), &ord, None);
    chk("Karma", 6, r(3, 1, 1, 1), &ord, Some(SkillKey::R));
    chk("Karma", 5, r(2, 1, 1, 1), &ord, Some(SkillKey::Q));
    chk("Ahri", 3, r(1, 0, 1, 0), &[], Some(SkillKey::W));
    chk("Ahri", 6, r(3, 1, 1, 0), &[], Some(SkillKey::R));
    chk("Ahri", 16, r(5, 3, 5, 2), &fif, Some(SkillKey::R));
    chk("Ahri", 20, r(5, 4, 5, 3), &fif, Some(SkillKey::W));
    chk("Ahri", 20, r(5, 5, 5, 3), &fif, None);
    chk("Jayce", 4, r(1, 1, 1, 1), &[], None);
    chk("Udyr", 4, r(1, 1, 1, 0), &[], None);

    let steps = upcoming_skills("Ahri", 11, r(5, 1, 2, 2), &keys("QWEQQRQEQER"), &prio);
    assert_eq!(
        steps.iter().map(|s| s.key).collect::<Vec<_>>(),
        keys("EEEWWRW")
    );
    assert_eq!(
        (
            steps.first().map(|s| s.level),
            steps.last().map(|s| s.level)
        ),
        (Some(11), Some(17))
    );
}

#[test]
fn team_anti_heal_and_penetration_scoring_adapt() -> Result<(), CoreError> {
    let db = fixture_db()?;
    let mut g = jinx_vs_healers();
    let before = evaluate_match(&g, GameMode::RankedSolo, &db, &jinx_meta());
    g.players.extend(rows(&[
        "Ahri|O|MID|13|2,2,2,150|3916",
        "Renekton|O|TOP|13|2,2,2,150|3123",
    ]));
    let after = evaluate_match(&g, GameMode::RankedSolo, &db, &jinx_meta());
    let ah = |d: &MatchDecision| {
        d.itemization
            .sitting_components
            .iter()
            .find(|s| s.kind == Sck::AntiHeal)
            .map_or(0.0, |s| s.priority)
    };
    assert_eq!(rec_rank(&before, 3033), Some(0));
    assert!(rec_rank(&after, 3033).is_some_and(|r| r > 0));
    assert!(ah(&before) >= 0.80 && ah(&after) < 0.60);

    let mut pm = parse_meta(
        103,
        LaneRole::Mid,
        &[3118, 3135, 4645],
        "3:3135=.53/.30,4645=.53/.30",
    );
    pm.source = MetaSource::LocalPreset;
    let pen = |c: &str, items: &[u32]| {
        let p = vec![
            parse_row("Ahri|O|MID|14|3,3,3,180|3118,3157|*"),
            player((c, "CHAOS", "TOP"), 14, (3, 3, 3, 180), items, false),
        ];
        let mut gm = make_in_game("Ahri", 1500, 3000, 3, p);
        gm.champion_stats = Some(live_stats());
        evaluate_match(&gm, GameMode::RankedSolo, &db, &pm)
    };
    let (vt, vs) = (pen("Dr. Mundo", &[3065, 4401]), pen("Jinx", &[]));
    assert!(rec_rank(&vt, 3135) < rec_rank(&vt, 4645) && rec_rank(&vs, 4645) < rec_rank(&vs, 3135));
    assert!(
        vt.itemization
            .combat_summary
            .is_some_and(|s| s.contains("% DPS vs tanks"))
    );
    Ok(())
}

fn support_adv(
    db: &PatchDatabase,
    meta: &MetaBuildData,
    carry: Option<(&str, DamageProfile, bool)>,
    hard_cc: f32,
) -> Vec<(u32, String)> {
    let sg = make_in_game(
        "Soraka",
        900,
        1000,
        4,
        rows(&["Soraka|O|UTILITY|9|0,1,8,20||*", "Ahri|C|MID|9|1,1,1,80|"]),
    );
    let allies = AllyProfile {
        carry: carry.map(|(ch, dp, aa)| AllyCarry {
            champion: String::from(ch),
            threat_score: 0.8,
            damage_profile: dp,
            is_auto_attacker: aa,
        }),
        ..AllyProfile::default()
    };
    let threat = EnemyThreatProfile {
        hard_cc,
        ..EnemyThreatProfile::default()
    };
    let ctx = ItemizationContext {
        in_game: &sg,
        map: GameMap::SummonersRift,
        threat: &threat,
        allies: &allies,
        combat: None,
        lane_diff: 0,
        meta,
        page: None,
    };
    recommend_items(&ctx, db)
        .recommended_items
        .into_iter()
        .map(|r| (r.item_id, r.short_reason))
        .collect()
}

#[test]
fn support_items_follow_the_fed_carry() -> Result<(), CoreError> {
    let sem = ItemSemantics::embedded()?;
    let mut db = fixture_db()?;
    let tpl = need(db.item(3165).cloned())?;
    for id in [3504, 6616, 3222, 3109] {
        let entry = ItemEntry {
            id,
            from: Vec::new(),
            tags: sem.tags_for(id),
            exclusivity: Vec::new(),
            ..tpl.clone()
        };
        let _ = db.items.insert(id, entry);
    }
    let sm = |ids: &[u32]| {
        build_meta(
            16,
            LaneRole::Support,
            ids.to_vec(),
            &[(
                ItemSlot::Slot1,
                ids.iter().map(|&id| stat(id, 0.5, 0.25)).collect(),
            )],
        )
    };
    let (enc, grd) = (sm(&[3504, 6616]), sm(&[3165, 3222, 3109]));
    let ad = DamageProfile {
        physical: 0.95,
        magic: 0.05,
        true_dmg: 0.0,
    };
    let ap = DamageProfile {
        physical: 0.05,
        magic: 0.95,
        true_dmg: 0.0,
    };
    let chk = |m, c, cc, id, r: &str| {
        assert_eq!(
            support_adv(&db, m, c, cc).into_iter().next(),
            Some((id, String::from(r)))
        );
    };
    chk(&enc, Some(("Jinx", ad, true)), 0.0, 3504, "Renforce Jinx");
    chk(&enc, Some(("Ahri", ap, false)), 0.0, 6616, "Renforce Ahri");
    chk(&grd, Some(("Jinx", ad, true)), 0.3, 3109, "Protège Jinx");
    chk(&grd, Some(("Jinx", ad, true)), 1.0, 3222, "Purge Jinx");
    assert!(
        support_adv(&db, &grd, None, 1.0)
            .iter()
            .all(|(_, r)| !r.contains("Protège") && !r.contains("Purge"))
    );
    Ok(())
}

#[test]
fn slot5_kayle_pivots_vs_crit_and_explicit_overrides() -> Result<(), CoreError> {
    let db = fixture_db()?;
    let (meta, crit) = (kayle_aram_meta(), kayle_crit_enemies());
    let run = |row: &str, mode, tgs: (u32, u32, u8), pick| {
        let mut roster = vec![parse_row(row)];
        roster.extend_from_slice(&crit);
        evaluate_match_for_target(
            &make_in_game("Kayle", tgs.0, tgs.1, tgs.2, roster),
            mode,
            &db,
            &meta,
            pick,
        )
    };
    let (none, pg, may) = (
        BuildSelection::default(),
        sel("3153-3124-3302"),
        GameMode::AramMayhem,
    );
    let row = "Kayle|O|NONE|21|12,8,30,80|3006,3153,3124,3091,3302,1028|*";
    let ids = rec_ids(&run(row, may, (1100, 2400, 0), none));
    assert_eq!(ids.first(), Some(&3143));
    let jk = need(ids.iter().position(|&id| id == 6665))?;
    assert!(ids.iter().position(|&id| id == 2510).is_none_or(|d| jk < d));
    assert!(ids.iter().position(|&id| id == 6672).is_none_or(|k| jk < k));
    assert_eq!(top_rec(&run(row, may, (1100, 2400, 0), pg)), Some(3143));
    let full = "Kayle|O|NONE|21|12,8,30,80|3006,3153,3124,3091,3302,3143|*";
    assert_eq!(
        run(full, may, (1200, 3500, 0), none)
            .itemization
            .sell_advice,
        None
    );
    let cov = "Kayle|O|NONE|21|12,8,30,80|3006,3153,3124,3302,3143|*";
    assert_ne!(top_rec(&run(cov, may, (1100, 2800, 1), none)), Some(6665));
    let skip = "Kayle|O|TOP|18|10,4,12,240|3006,3153,3091,6672,3115|*";
    assert_eq!(
        top_rec(&run(skip, GameMode::RankedSolo, (1900, 2800, 1), pg)),
        Some(3143)
    );
    Ok(())
}

#[test]
fn slot5_kayle_mixed_burst_and_coherence_hold() -> Result<(), CoreError> {
    let db = fixture_db()?;
    let m = kayle_aram_meta();
    let mix = rows(&[
        "Zed|C|MID|18|12,3,5,220|6697,6692,3158",
        "Syndra|C|MID|18|11,3,6,210|6655,4645,3089,3020",
        "Renekton|C|TOP|18|8,4,8,200|6692,3071,3053,3047",
    ]);
    let onhit = eval_vs(
        &db,
        &m,
        (1900, 2600, 0),
        "Kayle|O|TOP|18|9,4,10,240|3006,3153,3124,3091,3302,1028|*",
        &mix,
    );
    let ap = eval_vs(
        &db,
        &m,
        (1900, 2600, 1),
        "Kayle|O|TOP|18|9,4,10,240|3020,3115,3089,4645,2510|*",
        &mix,
    );
    assert_eq!((top_rec(&onhit), top_rec(&ap)), (Some(6665), Some(3157)));
    let cp = rows(&[
        "Kayle|O|TOP|18|8,2,8,250|3006,3153,3124,3091,3302|*",
        "Dr. Mundo|C|TOP|18|3,5,4,210|3084,3083",
    ]);
    let calm = rec_ids(&eval_solo(&db, &m, (1900, 2600, 1), cp));
    assert!(
        need(calm.iter().position(|&id| id == 6672))?
            < need(calm.iter().position(|&id| id == 3089))?
    );
    Ok(())
}

#[test]
fn slot5_mage_and_carry_class_boundaries_hold() -> Result<(), CoreError> {
    let db = fixture_db()?;
    let (ap, crit, am) = (heavy_ap_enemies(), kayle_crit_enemies(), ahri_meta());
    let ids = |m: &MetaBuildData, tgs, row, en: &[PlayerSnapshot]| vs_ids(&db, m, tgs, row, en);
    let ja = ids(
        &jinx_meta(),
        (2000, 2900, 1),
        "Jinx|O|BOTTOM|18|8,4,7,260|3006,3032,3031,3036,6676|*",
        &ap,
    );
    assert!(ja.contains(&2504) && !ja.contains(&6665));
    let (r_pen, r_zh) = (
        "Ahri|O|MID|18|9,4,10,250|3020,3118,4645,3089,3135|*",
        "Ahri|O|MID|18|9,4,10,250|3020,3118,4645,3089,3157|*",
    );
    let ac = ids(&am, (2000, 3200, 1), r_pen, &crit);
    assert!(ac.first() == Some(&3157) && !ac.contains(&3143) && !ac.contains(&6665));
    let az = ids(&am, (2000, 3200, 1), r_zh, &crit);
    assert!(!az.contains(&3143) && !az.contains(&6665));
    let aa = ids(&am, (2000, 3200, 1), r_pen, &ap);
    assert!(aa.first() == Some(&3102) && !aa.contains(&2504) && !aa.contains(&6665));
    let hm = ids(
        &am,
        (2100, 3600, 1),
        "Ahri|O|MID|18|9,4,10,250|3020,3118,6653,3165,3157|*",
        &crit,
    );
    assert!(
        !hm.contains(&3143)
            && !hm.contains(&6665)
            && matches!(hm.first(), Some(3089 | 4645 | 3135))
    );
    Ok(())
}

#[test]
fn slot5_assassin_adc_slot4_and_lifeline_bruiser_adapt() -> Result<(), CoreError> {
    let db = fixture_db()?;
    let (ap, crit, zm) = (heavy_ap_enemies(), kayle_crit_enemies(), zed_meta());
    let ids = |m: &MetaBuildData, tgs, row, en: &[PlayerSnapshot]| vs_ids(&db, m, tgs, row, en);
    let zrow = "Zed|O|MID|18|11,4,6,240|3158,6697,6692,6676,6694|*";
    let zc = ids(&zm, (2000, 3200, 1), zrow, &crit);
    assert!(matches!(zc.first(), Some(6333 | 3026)) && !zc.contains(&3143) && !zc.contains(&6665));
    let za = ids(&zm, (2000, 3200, 1), zrow, &ap);
    assert!(
        matches!(za.first(), Some(3156 | 3814))
            && za.contains(&3156)
            && !za.contains(&2504)
            && !za.contains(&6665)
    );
    let js = ids(
        &jinx_meta(),
        (1700, 3000, 2),
        "Jinx|O|BOTTOM|16|7,3,6,230|3006,3032,3031,3036|*",
        &crit,
    );
    assert!(js.first() == Some(&6673) && !js.contains(&3143) && !js.contains(&6665));
    let rs = ids(
        &bruiser_meta(),
        (1800, 3000, 2),
        "Renekton|O|TOP|16|6,4,6,220|3047,6692,3071,3053|*",
        &ap,
    );
    assert!(!rs.contains(&3156) && matches!(rs.first(), Some(2504 | 6665)));
    Ok(())
}

#[test]
fn tanks_bruisers_and_crit_burst_adapt() -> Result<(), CoreError> {
    let db = fixture_db()?;
    let tm = parse_meta(
        36,
        LaneRole::Top,
        &[3084, 3083, 3065],
        "B:3047=.52/.60|1:3084=.53/.65|2:3083=.53/.55|3:3065=.53/.45,3068=.52/.25,3075=.52/.20",
    );
    let mrow = "Dr. Mundo|O|TOP|17|4,4,8,220|3047,3084,3083,3065|*";
    assert!(vs_ids(&db, &tm, (1900, 2900, 2), mrow, &heavy_ap_enemies()).contains(&2504));
    let cp = rows(&[
        "Ahri|O|MID|17|5,5,5,220|3118|*",
        "Tryndamere|C|TOP|18|15,2,4,260|3006,3046,3031,3036,3032",
    ]);
    assert!(
        compute_enemy_threat(
            &make_in_game("Ahri", 1900, 2000, 3, cp),
            &db,
            GameMap::SummonersRift
        )
        .burst_ad
            >= 0.42
    );
    let mut ch = bruiser_meta();
    ch.slot_priors
        .entry(ItemSlot::Slot3)
        .or_default()
        .push(stat(6609, 0.535, 0.14));
    let bp = rows(&[
        "Renekton|O|TOP|14|5,3,4,190|3047,6692,3071|*",
        "Aatrox|C|TOP|14|7,2,3,190|6692,3071",
        "Soraka|C|UTILITY|12|1,2,14,20|6617,3083",
    ]);
    let bd = eval_solo(&db, &ch, (1500, 1200, 3), bp);
    assert!(
        bd.itemization
            .sitting_components
            .iter()
            .any(|s| s.kind == Sck::AntiHeal && s.item_id == 3123 && s.upgrades_into == Some(6609))
    );
    Ok(())
}

#[test]
fn tank_supports_and_defensive_boots_adapt_outside_narrow_pool() -> Result<(), CoreError> {
    let db = fixture_db()?;
    let th = parse_meta(
        412,
        LaneRole::Support,
        &[3068, 3075, 3065],
        "B:3047=.52/.55|1:3068=.53/.50|2:3075=.53/.45|3:3065=.53/.35,3083=.52/.25",
    );
    let trow = "Thresh|O|UTILITY|16|1,5,22,40|3047,3068,3075,3065|*";
    assert!(vs_ids(&db, &th, (1800, 2700, 2), trow, &kayle_crit_enemies()).contains(&3143));
    let mut en = heavy_ap_enemies();
    en.push(parse_row("Nautilus|C|TOP|11|2,2,10,60|3068,3111"));
    let dec = eval_vs(
        &db,
        &jinx_meta(),
        (1100, 1300, 4),
        "Jinx|O|BOTTOM|11|3,3,4,130|3032,1001|*",
        &en,
    );
    assert!(
        dec.itemization
            .boots_candidates
            .iter()
            .any(|b| b.item_id == 3111)
    );
    Ok(())
}

fn yone_dec(
    db: &PatchDatabase,
    m: &MetaBuildData,
    owned: &[u32],
    enemies: &[PlayerSnapshot],
    page: Option<&str>,
) -> MatchDecision {
    let mut p = vec![player(
        ("Yone", "ORDER", "TOP"),
        18,
        (10, 2, 4, 250),
        owned,
        true,
    )];
    p.extend_from_slice(enemies);
    let free = 6_u8.saturating_sub(u8::try_from(owned.len()).unwrap_or(6));
    let mut g = make_in_game("Yone", 1650, 1200, free, p);
    g.champion_stats = Some(ChampionStatsSnapshot {
        attack_damage: 270.0,
        attack_speed: 1.75,
        crit_chance: 1.0,
        crit_damage: 2.05,
        max_health: 2450.0,
        armor: 105.0,
        magic_resist: 66.0,
        ..ChampionStatsSnapshot::default()
    });
    evaluate_match_for_target(
        &g,
        GameMode::RankedSolo,
        db,
        m,
        BuildSelection {
            page_id: page,
            target_item_id: None,
        },
    )
}

#[test]
fn yone_and_assassin_adapt_slot4_slot5_and_in_progress_alternatives() -> Result<(), CoreError> {
    let db = fixture_db()?;
    let (m, ap, crit, pg) = (
        yone_crit_meta(),
        ap_cc_enemies(),
        kayle_crit_enemies(),
        Some("3153-6673-3031"),
    );
    let mg = yone_dec(&db, &m, &[3006, 3153, 6673, 3031], &ap, pg);
    assert!(mg.threat.armor_stacking < 0.42 && top_rec(&mg) == Some(3091));
    assert!(rec_rank(&mg, 3139) < rec_rank(&mg, 6333));
    assert!(
        mg.itemization
            .combat_summary
            .as_deref()
            .is_some_and(|s| s.contains("EHP") && !s.contains("Dominik"))
    );
    let s5 = yone_dec(&db, &m, &[3006, 3153, 6673, 3031, 3091], &ap, pg);
    assert_eq!(
        rec_ids(&s5).into_iter().take(2).collect::<Vec<_>>(),
        [3026, 6665]
    );

    let ph = yone_dec(&db, &m, &[3006, 3153, 6673, 3031], &crit, pg);
    let top2: Vec<u32> = rec_ids(&ph).into_iter().take(2).collect();
    assert!(top2.contains(&6333) && top2.contains(&3026) && !top2.contains(&3091));
    assert!(
        ph.itemization
            .recommended_items
            .first()
            .is_some_and(|t| t.threat_match_score >= 0.40)
    );

    let mut zm = zed_meta();
    zm.slot_priors
        .entry(ItemSlot::Slot4)
        .or_default()
        .push(stat(3091, 0.50, 0.02));
    let za = eval_vs(
        &db,
        &zm,
        (1650, 1200, 2),
        "Zed|O|MID|17|8,3,5,220|3158,6697,6692,6694|*",
        &ap,
    );
    assert!(rec_ids(&za).into_iter().take(3).all(|id| id != 3091));

    let cm = yone_dec(&db, &m, &[3006, 3153, 6673, 3031, 1057, 1043], &ap, pg);
    let f = need(cm.itemization.recommended_items.first())?;
    assert_eq!(
        (f.item_id, f.short_reason.as_str()),
        (3091, "Item en cours")
    );
    assert_eq!(top_rec(&yone_dec(&db, &m, &[1057], &ap, pg)), Some(3153));
    Ok(())
}

fn cue(widget: W, priority: P, key: &str, pairs: &[(&str, &str)], expires_at_sec: u32) -> FocusCue {
    FocusCue {
        widget,
        priority,
        text_key: key.to_owned(),
        args: pairs
            .iter()
            .map(|&(a, b)| (String::from(a), String::from(b)))
            .collect(),
        expires_at_sec,
    }
}

fn sample_basket() -> BackBasket {
    let it = BasketItem {
        item_id: 3802,
        name: String::from("Chapitre perdu"),
        cost: 1200,
        kind: PurchaseKind::EpicComponent,
        slot_delta: 1,
        reason: String::new(),
    };
    BackBasket {
        target_item_id: 3118,
        target_name: String::from("Malignité"),
        starting_gold: 1450,
        spent_gold: 1200,
        remaining_gold: 250,
        free_slots_before: 2,
        free_slots_after: 1,
        items: vec![it],
    }
}

fn chk_focus(
    dec: &MatchDecision,
    game: &InGameState,
    widget: W,
    prio: P,
    key: &str,
) -> Result<FocusCue, CoreError> {
    let got = need(pick_focus(dec, game))?;
    assert_eq!(
        (got.widget, got.priority, got.text_key.as_str()),
        (widget, prio, key)
    );
    Ok(got)
}

fn focus_arg<'a>(cue: &'a FocusCue, key: &str) -> Option<&'a str> {
    cue.args.get(key).map(String::as_str)
}

#[test]
fn focus_tiers_escalate_from_skill_to_immediate_danger() -> Result<(), CoreError> {
    let mut g = make_in_game("Ahri", 900, 1450, 2, Vec::new());
    g.at_fountain = false;
    let mut d = MatchDecision::default();
    assert_eq!(pick_focus(&d, &g), None);

    d.skill_up = Some(SkillKey::W);
    let _ = chk_focus(&d, &g, W::Items, P::Other, "focus.skillUp")?;
    d.itemization
        .sitting_components
        .push(sitting_rec(Sck::AntiHeal, 3916, 800, 1.0, None));
    let _ = chk_focus(&d, &g, W::Items, P::ItemThreat, "focus.antiHeal")?;
    d.spike_ready = true;
    d.back_basket = Some(sample_basket());
    let _ = chk_focus(&d, &g, W::Items, P::SpikeOrBack, "focus.backSpike")?;
    g.at_fountain = true;
    let _ = chk_focus(&d, &g, W::Items, P::SpikeOrBack, "focus.buySpike")?;

    d.back_window = Some(BackWindow {
        item_id: 3802,
        item_name: String::from("Chapitre perdu"),
        objective: String::from("Baron Nashor"),
        seconds: 50,
    });
    let ob = chk_focus(&d, &g, W::Items, P::ObjectiveWindow, "focus.backObjective")?;
    assert_eq!(
        (focus_arg(&ob, "objective"), focus_arg(&ob, "seconds")),
        (Some("Baron"), Some("50"))
    );

    g.spike_alerts.push(EnemySpikeAlert {
        champion: String::from("Syndra"),
        spike: EnemySpike::Item {
            item_id: 3157,
            name: String::from("Sablier de Zhonya"),
            effect: EnemySpikeEffect::Stasis,
        },
        expires_at_sec: 912,
    });
    let dan = chk_focus(
        &d,
        &g,
        W::GoldDiff,
        P::ImmediateDanger,
        "focus.enemyItemSpike",
    )?;
    assert_eq!(dan.expires_at_sec, 900 + FOCUS_HOLD_SEC);
    Ok(())
}

#[test]
fn focus_covers_objectives_buffs_and_combat_threat() -> Result<(), CoreError> {
    let mut g = make_in_game("Ahri", 1200, 500, 2, Vec::new());
    g.objectives.push(obj("Dragon infernal", 45, "Respawn"));
    let mut d = MatchDecision::default();
    let _ = chk_focus(
        &d,
        &g,
        W::Objectives,
        P::ObjectiveWindow,
        "focus.objectiveSoon",
    )?;

    g.active_timers.push(ActiveTimerSnapshot {
        kind: ActiveTimerKind::Baron,
        label: String::from("Baron"),
        favors_ally: false,
        seconds_remaining: 95,
    });
    let _ = chk_focus(&d, &g, W::Objectives, P::ImmediateDanger, "focus.enemyBuff")?;

    g.active_timers.clear();
    g.in_combat = true;
    d.threat.primary_threat = Some(EnemyThreatSummary {
        champion: String::from("Syndra"),
        role: String::from("MID"),
        level: 12,
        kills: 6,
        deaths: 1,
        assists: 3,
        equipped_gold: 7150,
        threat_score: 0.78,
        threat_weight: 0.45,
        damage_profile: DamageProfile {
            physical: 0.05,
            magic: 0.90,
            true_dmg: 0.05,
        },
        tags: vec![String::from("Burst AP")],
    });
    let _ = chk_focus(
        &d,
        &g,
        W::GoldDiff,
        P::ImmediateDanger,
        "focus.combatThreat",
    )?;
    Ok(())
}

#[test]
fn focus_skips_wards_and_populates_via_evaluate_match() -> Result<(), CoreError> {
    let db = fixture_db()?;
    let mut wg = make_in_game("Ahri", 900, 1275, 2, Vec::new());
    wg.at_fountain = false;
    let mut wd = MatchDecision {
        skill_up: Some(SkillKey::Q),
        ..MatchDecision::default()
    };
    wd.threat.healing = 0.85;
    wd.threat.alerts.push(String::from("Anti-heal requis"));
    let c1 = chk_focus(&wd, &wg, W::Items, P::Other, "focus.skillUp")?;
    assert_eq!(focus_arg(&c1, "skill"), Some("Q"));
    wd.spike_ready = true;
    let mut bk = sample_basket();
    let ward = BasketItem {
        item_id: 2055,
        name: String::from("Balise"),
        cost: 75,
        kind: PurchaseKind::ControlWard,
        slot_delta: 1,
        reason: String::new(),
    };
    bk.items.insert(0, ward);
    wd.back_basket = Some(bk);
    let c2 = chk_focus(&wd, &wg, W::Items, P::SpikeOrBack, "focus.backSpike")?;
    assert_eq!(focus_arg(&c2, "item"), Some("Chapitre perdu"));

    let mut game = make_in_game("Ahri", 860, 500, 2, Vec::new());
    game.objectives
        .push(obj("Héraut de la Faille", 40, "Respawn"));
    let mode = GameMode::RankedSolo;
    let q = meta_query_for_match(
        &game,
        mode,
        String::from("15.1.1"),
        EloBracket::EmeraldPlus,
        &db,
    );
    let empty = MetaBuildData::empty_for(&q);
    let f = need(evaluate_match(&game, mode, &db, &empty).focus)?;
    assert_eq!(
        (
            f.widget,
            f.priority,
            f.text_key.as_str(),
            focus_arg(&f, "objective")
        ),
        (
            W::Objectives,
            P::ObjectiveWindow,
            "focus.objectiveSoon",
            Some("Héraut")
        )
    );
    Ok(())
}

#[test]
fn focus_picks_mayhem_augment_or_reroll() -> Result<(), CoreError> {
    let mut mg = make_in_game("Jinx", 690, 400, 2, Vec::new());
    mg.mayhem = Some(MayhemStateSnapshot {
        offered_augments: vec![aug_snap("dw", "Ambidextrie", "Prismatique", "")],
        ..MayhemStateSnapshot::default()
    });
    let ev = MayhemAugmentEvaluation {
        id: String::from("dw"),
        name: String::from("Ambidextrie"),
        rarity: String::from("Prismatique"),
        tier: String::from("S"),
        score: 9.5,
        rank: Some(1),
        reason: String::new(),
    };
    let mut md = MatchDecision {
        mayhem_advice: Some(MayhemPickAdvice {
            evaluations: vec![ev],
            best_index: Some(0),
            should_reroll: false,
            reroll_indices: Vec::new(),
            reroll_reason: String::new(),
        }),
        ..MatchDecision::default()
    };
    let pick = chk_focus(&md, &mg, W::Mayhem, P::Other, "focus.mayhemPick")?;
    assert_eq!(focus_arg(&pick, "name"), Some("Ambidextrie"));
    if let Some(a) = md.mayhem_advice.as_mut() {
        a.should_reroll = true;
    }
    let _ = chk_focus(&md, &mg, W::Mayhem, P::Other, "focus.mayhemReroll")?;
    Ok(())
}

#[test]
fn focus_stabilize_holds_preempts_and_tracks_subject() -> Result<(), CoreError> {
    let act = cue(W::Items, P::SpikeOrBack, "focus.backSpike", &[], 105);
    let low = cue(W::Items, P::ItemThreat, "focus.antiHeal", &[], 107);
    let same = cue(W::Items, P::SpikeOrBack, "focus.buySpike", &[], 107);
    let hi = cue(
        W::Objectives,
        P::ObjectiveWindow,
        "focus.objectiveSoon",
        &[],
        107,
    );
    let rew = cue(W::Items, P::Other, "focus.skillUp", &[], 15);
    let chk = |cand, now, ek, ee| -> Result<(), CoreError> {
        let got = need(stabilize_focus(Some(&act), cand, now))?;
        assert_eq!((got.text_key.as_str(), got.expires_at_sec), (ek, ee));
        Ok(())
    };
    chk(Some(low.clone()), 102, "focus.backSpike", 105)?;
    chk(Some(same), 103, "focus.backSpike", 105)?;
    chk(None, 104, "focus.backSpike", 105)?;
    chk(Some(hi), 102, "focus.objectiveSoon", 107)?;
    chk(Some(low), 105, "focus.antiHeal", 107)?;
    chk(Some(rew), 10, "focus.skillUp", 15)?;
    assert_eq!(stabilize_focus(Some(&act), None, 105), None);

    let sp = |ch, it, exp| {
        cue(
            W::GoldDiff,
            P::ImmediateDanger,
            "focus.enemyItemSpike",
            &[("champion", ch), ("item", it)],
            exp,
        )
    };
    let held = need(stabilize_focus(
        Some(&sp("Syndra", "Zhonya", 105)),
        Some(sp("Aatrox", "DD", 107)),
        102,
    ))?;
    assert_eq!(
        (focus_arg(&held, "champion"), held.expires_at_sec),
        (Some("Syndra"), 105)
    );
    let ob = |sec, exp| {
        cue(
            W::Objectives,
            P::ObjectiveWindow,
            "focus.objectiveSoon",
            &[("objective", "Dragon"), ("seconds", sec)],
            exp,
        )
    };
    let upd = need(stabilize_focus(
        Some(&ob("50", 105)),
        Some(ob("48", 107)),
        102,
    ))?;
    assert_eq!(
        (focus_arg(&upd, "seconds"), upd.expires_at_sec),
        (Some("48"), 105)
    );
    Ok(())
}

fn corki_trinity_meta() -> MetaBuildData {
    let s = "B:3111=.50/.35|1:3078=.505/.46,6676=.495/.25|2:3004=.51/.44,6676=.50/.20|3:6676=.505/.22,3031=.52/.22|4:3031=.505/.15,3036=.50/.15,3156=.53/.015|5:3036=.505/.12,3156=.545/.012";
    with_paths(
        parse_meta(42, LaneRole::AramMayhem, &[3078, 3004, 6676], s),
        &[
            (&[3078, 3004, 6676], 4000, 2040),
            (&[3078, 3031, 3036], 1000, 505),
        ],
    )
}

fn eval_corki(
    meta: &MetaBuildData,
    tgs: (u32, u32, u8),
    items: &[u32],
    enemies: &[&str],
    page: BuildSelection<'_>,
) -> Result<MatchDecision, CoreError> {
    let mut players = vec![player(
        ("Corki", "CHAOS", ""),
        16,
        (16, 4, 10, 40),
        items,
        true,
    )];
    players.extend(rows(enemies));
    Ok(evaluate_match_for_target(
        &make_in_game("Corki", tgs.0, tgs.1, tgs.2, players),
        GameMode::AramMayhem,
        &fixture_db()?,
        meta,
        page,
    ))
}

#[test]
fn slot2_tear_build_buys_tear_and_sheen_before_phage() -> Result<(), CoreError> {
    let meta = corki_trinity_meta();
    let start = |page| eval_corki(&meta, (30, 1400, 6), &[], &["Syndra|O|MID|3"], sel(page));
    let tear = start("3078-3004-6676")?;
    assert!(tear.itemization.sitting_components.iter().any(|s| {
        s.kind == Sck::EarlyMana && s.item_id == 3070 && s.upgrades_into == Some(3004)
    }));
    let order = need(tear.component_order.as_ref())?;
    assert_eq!(order.steps.first().map(|s| s.item_id), Some(3057));
    assert_eq!(basket_ids(need(tear.back_basket.as_ref())?), [3070, 3057]);

    let no_tear = start("3078-3031-3036")?;
    assert_eq!(no_tear.active_page_id.as_deref(), Some("3078-3031-3036"));
    assert!(!has_sit(&no_tear, Sck::EarlyMana, 3070));
    assert_eq!(
        basket_ids(need(no_tear.back_basket.as_ref())?),
        [3057, 1036]
    );
    Ok(())
}

#[test]
fn late_defensive_sitting_skips_slot4_full_build_and_full_inventory() -> Result<(), CoreError> {
    let meta = corki_trinity_meta();
    let ap = [
        "Syndra|O|MID|16|13,4,8,120|6655,4645,3020,3089",
        "Soraka|O|UTILITY|15|1,5,22,20|6617,3083",
    ];
    let late = |items: &[u32], gold, free| {
        eval_corki(
            &meta,
            (867, gold, free),
            items,
            &ap,
            BuildSelection::default(),
        )
    };
    let slot4 = late(&[3078, 3111, 3042, 6676, 1037], 2400, 1)?;
    assert!(!has_sit(&slot4, Sck::Hexdrinker, 3155));
    assert_eq!(basket_ids(need(slot4.back_basket.as_ref())?), [1038]);
    let full_inv = late(&[3078, 3111, 1037, 1038, 1018, 2022], 1500, 0)?;
    assert!(!has_sit(&full_inv, Sck::Hexdrinker, 3155));
    let mergeable = late(&[3078, 3111, 1036, 1033, 1037, 1018], 1500, 0)?;
    assert!(has_sit(&mergeable, Sck::Hexdrinker, 3155));
    let full_build = late(&[3078, 3111, 3042, 6676, 3031, 3036], 1700, 0)?;
    assert_eq!(full_build.itemization.sitting_components.len(), 0);
    Ok(())
}

#[test]
fn external_sitting_component_never_steals_last_free_slot_from_target() -> Result<(), CoreError> {
    let db = fixture_db()?;
    let sitting = [sitting_rec(Sck::Hexdrinker, 3155, 1300, 0.80, Some(3156))];
    let basket = |free_item_slots| {
        solve_back_basket(
            &BackBasketContext {
                target_item_id: 3031,
                sitting_components: &sitting,
                current_gold: 2400,
                free_item_slots,
                map: GameMap::HowlingAbyss,
                component_ctx: ComponentContext {
                    owned_ids: &[3078, 3111, 3042, 6676, 1037],
                    champion: db.champion_by_name("Corki"),
                    threat: &EnemyThreatProfile::default(),
                    lane_diff: 0,
                    game_time_sec: 867,
                },
            },
            &db,
        )
    };
    assert_eq!(basket_ids(&basket(1)), [1038]);
    assert_eq!(basket_ids(&basket(2)), [3155, 1018]);
    Ok(())
}
