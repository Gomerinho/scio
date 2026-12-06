use std::fmt::Write as _;
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};

use scio_core::config::EloBracket;
use scio_core::data::builtin::builtin_fallback_db;
use scio_core::data::semantics::ItemSemantics;
use scio_core::data::types::{
    FunctionalTag, GameMap, ItemEntry, ItemGold, ItemTier, MapMask, NormalizedStats, PatchDatabase,
};
use scio_core::engine::items::ScoredItemRecommendation;
use scio_core::engine::{evaluate_match, meta_query_for_match};
use scio_core::meta::fallback::{NoopLcuRuneProvider, build_fallback_meta};
use scio_core::state::{
    GameMode, InGameState, ItemSnapshot, MatchEventsSummary, MayhemAugmentSnapshot,
    MayhemStateSnapshot, PlayerSnapshot,
};
use serde::Deserialize;

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ThresholdFile {
    min_score: f32,
}

const fn default_level() -> u8 {
    14
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct CasePlayer {
    champion: String,
    #[serde(default)]
    role: String,
    #[serde(default = "default_level")]
    level: u8,
    #[serde(default)]
    kda: [u16; 3],
    #[serde(default)]
    cs: u16,
    #[serde(default)]
    items: Vec<u32>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct GoldenCase {
    name: String,
    mode: GameMode,
    minute: u32,
    gold: u32,
    player: CasePlayer,
    #[serde(default)]
    allies: Vec<CasePlayer>,
    enemies: Vec<CasePlayer>,
    #[serde(default)]
    picked_augments: Vec<String>,
    expect_any: Vec<u32>,
    #[serde(default)]
    forbid: Vec<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CaseGrade {
    Top1,
    Top3,
    Missed,
    Forbidden,
}

impl CaseGrade {
    const fn score(self) -> f32 {
        match self {
            Self::Top1 => 1.0,
            Self::Top3 => 0.5,
            Self::Missed => 0.0,
            Self::Forbidden => -1.0,
        }
    }

    const fn tag(self) -> &'static str {
        match self {
            Self::Top1 => "TOP1     +1.0",
            Self::Top3 => "TOP3     +0.5",
            Self::Missed => "RATÉ      0.0",
            Self::Forbidden => "INTERDIT -1.0",
        }
    }
}

struct ExtraItem {
    id: u32,
    name: &'static str,
    total_gold: u32,
    from: &'static [u32],
    stats: &'static [(&'static str, f32)],
}

const EXTRA_ITEMS: &[ExtraItem] = &[
    ExtraItem {
        id: 2504,
        name: "Rookern kaénique",
        total_gold: 2900,
        from: &[1057, 1028],
        stats: &[("hp", 400.0), ("mr", 80.0)],
    },
    ExtraItem {
        id: 3091,
        name: "Au bout du rouleau",
        total_gold: 2800,
        from: &[1057],
        stats: &[("as", 0.50), ("mr", 45.0), ("tenacity", 0.20)],
    },
    ExtraItem {
        id: 3107,
        name: "Rédemption",
        total_gold: 2300,
        from: &[3067],
        stats: &[("hp", 200.0), ("ah", 15.0), ("hsp", 0.10)],
    },
    ExtraItem {
        id: 3109,
        name: "Vœu du chevalier",
        total_gold: 2300,
        from: &[3067, 1031],
        stats: &[("hp", 200.0), ("armor", 40.0), ("ah", 10.0)],
    },
    ExtraItem {
        id: 3110,
        name: "Cœur gelé",
        total_gold: 2500,
        from: &[1031, 1027],
        stats: &[("armor", 75.0), ("mana", 400.0), ("ah", 20.0)],
    },
    ExtraItem {
        id: 3137,
        name: "Fleur de crypte",
        total_gold: 2850,
        from: &[1026],
        stats: &[("ap", 60.0), ("mpen_pct", 0.30), ("ah", 15.0)],
    },
    ExtraItem {
        id: 3139,
        name: "Cimeterre mercuriel",
        total_gold: 3200,
        from: &[3140, 1037],
        stats: &[("ad", 40.0), ("mr", 35.0), ("ls", 0.10)],
    },
    ExtraItem {
        id: 3142,
        name: "Lame spectre de Youmuu",
        total_gold: 2800,
        from: &[1037, 1036],
        stats: &[("ad", 55.0), ("leth", 18.0)],
    },
    ExtraItem {
        id: 3143,
        name: "Présage de Randuin",
        total_gold: 2700,
        from: &[1031, 1028],
        stats: &[("hp", 350.0), ("armor", 75.0)],
    },
    ExtraItem {
        id: 3153,
        name: "Lame du roi déchu",
        total_gold: 3200,
        from: &[1037],
        stats: &[("ad", 40.0), ("as", 0.25), ("ls", 0.10)],
    },
    ExtraItem {
        id: 3222,
        name: "Bénédiction de Mikael",
        total_gold: 2300,
        from: &[3067],
        stats: &[("hp", 250.0), ("ah", 15.0), ("hsp", 0.12)],
    },
    ExtraItem {
        id: 3814,
        name: "Manteau de la nuit",
        total_gold: 3000,
        from: &[1037, 1028],
        stats: &[("ad", 50.0), ("hp", 250.0), ("leth", 15.0)],
    },
    ExtraItem {
        id: 6333,
        name: "Danse de la mort",
        total_gold: 3300,
        from: &[3133, 1031],
        stats: &[("ad", 60.0), ("armor", 50.0), ("ah", 15.0)],
    },
    ExtraItem {
        id: 6609,
        name: "Épée dentelée chimico-punk",
        total_gold: 3100,
        from: &[3123, 3067],
        stats: &[("ad", 45.0), ("hp", 450.0), ("ah", 15.0)],
    },
    ExtraItem {
        id: 6665,
        name: "Jak'Sho, le Protéiforme",
        total_gold: 3200,
        from: &[1031, 1057, 1028],
        stats: &[("hp", 350.0), ("armor", 45.0), ("mr", 45.0)],
    },
    ExtraItem {
        id: 6676,
        name: "Percepteur",
        total_gold: 3000,
        from: &[1037, 1018],
        stats: &[("ad", 50.0), ("crit", 0.25), ("leth", 10.0)],
    },
    ExtraItem {
        id: 6694,
        name: "Rancune de Serylda",
        total_gold: 3000,
        from: &[3133],
        stats: &[("ad", 45.0), ("apen", 0.30), ("ah", 15.0)],
    },
    ExtraItem {
        id: 6695,
        name: "Crochet de serpent",
        total_gold: 2500,
        from: &[1037, 1036],
        stats: &[("ad", 55.0), ("leth", 15.0)],
    },
    ExtraItem {
        id: 8020,
        name: "Masque abyssal",
        total_gold: 2650,
        from: &[3067, 1057],
        stats: &[("hp", 350.0), ("mr", 45.0), ("ah", 15.0)],
    },
];

fn parse_stats(entries: &[(&str, f32)]) -> NormalizedStats {
    let mut stats = NormalizedStats::default();
    for &(key, val) in entries {
        match key {
            "ad" => stats.ad = val,
            "ap" => stats.ap = val,
            "hp" => stats.hp = val,
            "armor" => stats.armor = val,
            "mr" => stats.mr = val,
            "as" => stats.attack_speed = val,
            "crit" => stats.crit_chance = val,
            "ah" => stats.ability_haste = val,
            "leth" => stats.lethality = val,
            "apen" => stats.armor_pen_pct = val,
            "mpen_pct" => stats.magic_pen_pct = val,
            "mana" => stats.mana = val,
            "ls" => stats.lifesteal = val,
            "tenacity" => stats.tenacity = val,
            "hsp" => stats.heal_shield_power = val,
            _ => {}
        }
    }
    stats
}

fn build_extra_item(spec: &ExtraItem, sem: &ItemSemantics) -> ItemEntry {
    let stats = parse_stats(spec.stats);
    let mut tags = sem.tags_for(spec.id);
    if stats.armor_pen_pct >= 0.15 && !tags.contains(&FunctionalTag::AntiArmor) {
        tags.push(FunctionalTag::AntiArmor);
    }
    if stats.magic_pen_pct >= 0.15 && !tags.contains(&FunctionalTag::AntiMr) {
        tags.push(FunctionalTag::AntiMr);
    }
    ItemEntry {
        id: spec.id,
        name: String::from(spec.name),
        tier: ItemTier::Legendary,
        gold: ItemGold {
            base: 800,
            total: spec.total_gold,
            sell: spec.total_gold.saturating_mul(70) / 100,
            purchasable: true,
        },
        maps: MapMask {
            summoners_rift: true,
            howling_abyss: true,
        },
        from: spec.from.to_vec(),
        into: Vec::new(),
        stats,
        exclusivity: sem.exclusivity_for(spec.id),
        tags,
        passive_summary: sem
            .passive_override_for(spec.id)
            .map_or_else(String::new, str::to_owned),
        component_spike_score: 1.0,
        sheet: scio_core::data::types::ItemSheet::default(),
    }
}

fn golden_db() -> TestResult<PatchDatabase> {
    let mut db = builtin_fallback_db();
    let sem = ItemSemantics::embedded()?;
    for spec in EXTRA_ITEMS {
        let _ = db
            .items
            .entry(spec.id)
            .or_insert_with(|| build_extra_item(spec, &sem));
    }
    Ok(db)
}

fn golden_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("golden")
}

fn load_threshold(dir: &Path) -> TestResult<ThresholdFile> {
    let raw = fs::read_to_string(dir.join("threshold.toml"))?;
    Ok(toml::from_str(&raw)?)
}

fn load_cases(dir: &Path) -> TestResult<Vec<(String, GoldenCase)>> {
    let mut paths = Vec::new();
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        let is_toml = path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("toml"));
        let is_threshold = path
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name == "threshold.toml");
        if is_toml && !is_threshold {
            paths.push(path);
        }
    }
    paths.sort();
    let mut cases = Vec::with_capacity(paths.len());
    for path in paths {
        let id = path
            .file_stem()
            .and_then(|name| name.to_str())
            .unwrap_or("unknown")
            .to_owned();
        let raw = fs::read_to_string(&path)?;
        let case: GoldenCase =
            toml::from_str(&raw).map_err(|err| format!("{}: {err}", path.display()))?;
        cases.push((id, case));
    }
    Ok(cases)
}

fn to_player_snapshot(
    spec: &CasePlayer,
    team: &str,
    is_local: bool,
    db: &PatchDatabase,
) -> TestResult<PlayerSnapshot> {
    if db.champion_by_name(&spec.champion).is_none() {
        return Err(format!("champion inconnu {}", spec.champion).into());
    }
    let mut items = Vec::with_capacity(spec.items.len());
    let mut equipped_gold = 0_u32;
    for &id in &spec.items {
        let entry = db
            .item(id)
            .ok_or_else(|| format!("item inconnu {id} sur {}", spec.champion))?;
        equipped_gold = equipped_gold.saturating_add(entry.gold.total);
        items.push(ItemSnapshot {
            id,
            name: entry.name.clone(),
            total_gold: entry.gold.total,
        });
    }
    Ok(PlayerSnapshot {
        champion: spec.champion.clone(),
        team: String::from(team),
        role: spec.role.clone(),
        level: spec.level,
        kills: spec.kda[0],
        deaths: spec.kda[1],
        assists: spec.kda[2],
        creep_score: spec.cs,
        summoners: [String::from("Flash"), String::from("Ignite")],
        items,
        equipped_gold,
        is_local_player: is_local,
        keystone_rune: None,
        secondary_rune_tree: None,
        is_dead: false,
        respawn_timer_sec: 0,
    })
}

fn build_mayhem(case: &GoldenCase, db: &PatchDatabase) -> Option<MayhemStateSnapshot> {
    if case.mode != GameMode::AramMayhem && case.picked_augments.is_empty() {
        return None;
    }
    let picked_augments = case
        .picked_augments
        .iter()
        .map(|api| {
            db.augments
                .values()
                .find(|aug| aug.api_name.eq_ignore_ascii_case(api))
                .map_or_else(
                    || MayhemAugmentSnapshot {
                        id: api.clone(),
                        name: api.clone(),
                        tier: String::from("Prismatic"),
                        summary: String::new(),
                    },
                    |aug| MayhemAugmentSnapshot {
                        id: aug.api_name.clone(),
                        name: aug.name.clone(),
                        tier: format!("{:?}", aug.rarity),
                        summary: aug.description.clone(),
                    },
                )
        })
        .collect();
    Some(MayhemStateSnapshot {
        picked_augments,
        ..MayhemStateSnapshot::default()
    })
}

fn build_in_game(case: &GoldenCase, db: &PatchDatabase) -> TestResult<InGameState> {
    let mut players = Vec::with_capacity(1 + case.allies.len() + case.enemies.len());
    players.push(to_player_snapshot(&case.player, "ORDER", true, db)?);
    for ally in &case.allies {
        players.push(to_player_snapshot(ally, "ORDER", false, db)?);
    }
    for enemy in &case.enemies {
        players.push(to_player_snapshot(enemy, "CHAOS", false, db)?);
    }
    let free_item_slots =
        u8::try_from(6_usize.saturating_sub(case.player.items.len())).unwrap_or(0);
    Ok(InGameState {
        rune_perk_ids: Vec::new(),
        game_time_sec: case.minute.saturating_mul(60),
        active_champion: case.player.champion.clone(),
        current_gold: case.gold,
        free_item_slots,
        at_fountain: true,
        in_combat: false,
        is_dead: false,
        team_gold_diff: 0,
        players,
        objectives: Vec::new(),
        events_summary: MatchEventsSummary::default(),
        aram_modifiers: None,
        mayhem: build_mayhem(case, db),
        skill_ranks: None,
        active_timers: Vec::new(),
        spike_alerts: Vec::new(),
        timeline: Vec::new(),
        champion_stats: None,
    })
}

fn validate_case(id: &str, case: &GoldenCase, db: &PatchDatabase) -> TestResult {
    if case.expect_any.is_empty() {
        return Err(format!("{id}: expect_any vide").into());
    }
    if case.enemies.is_empty() {
        return Err(format!("{id}: enemies vide").into());
    }
    if case.player.items.len() > 6 {
        return Err(format!("{id}: plus de 6 items sur le joueur").into());
    }
    let map = GameMap::from_game_mode(case.mode);
    for &item_id in &case.expect_any {
        if case.forbid.contains(&item_id) {
            return Err(format!("{id}: item {item_id} à la fois dans expect_any et forbid").into());
        }
        db.can_purchase_item(item_id, &case.player.items, map)
            .map_err(|reason| format!("{id}: expect_any {item_id} non achetable ({reason:?})"))?;
    }
    for &item_id in &case.forbid {
        if db.item(item_id).is_none() {
            return Err(format!("{id}: item inconnu {item_id} dans forbid").into());
        }
    }
    Ok(())
}

fn grade_recommendations(
    expect_any: &[u32],
    forbid: &[u32],
    recs: &[ScoredItemRecommendation],
) -> CaseGrade {
    let top1 = recs.first().map(|rec| rec.item_id);
    if top1.is_some_and(|id| forbid.contains(&id)) {
        return CaseGrade::Forbidden;
    }
    if top1.is_some_and(|id| expect_any.contains(&id)) {
        return CaseGrade::Top1;
    }
    if recs
        .iter()
        .take(3)
        .any(|rec| expect_any.contains(&rec.item_id))
    {
        return CaseGrade::Top3;
    }
    CaseGrade::Missed
}

fn format_items(ids: &[u32], db: &PatchDatabase) -> String {
    ids.iter()
        .map(|&id| {
            db.item(id).map_or_else(
                || format!("#{id}"),
                |entry| format!("{} ({id})", entry.name),
            )
        })
        .collect::<Vec<_>>()
        .join(", ")
}

struct CaseOutcome {
    id: String,
    name: String,
    grade: CaseGrade,
    top3: Vec<u32>,
    expect_any: Vec<u32>,
}

fn run_case(id: &str, case: &GoldenCase, db: &PatchDatabase) -> TestResult<CaseOutcome> {
    validate_case(id, case, db)?;
    let in_game = build_in_game(case, db)?;
    let query = meta_query_for_match(
        &in_game,
        case.mode,
        String::from("golden"),
        EloBracket::EmeraldPlus,
        db,
    );
    let meta = build_fallback_meta(&query, Some(db), &NoopLcuRuneProvider);
    let decision = evaluate_match(&in_game, case.mode, db, &meta);
    let recs = &decision.itemization.recommended_items;
    let grade = grade_recommendations(&case.expect_any, &case.forbid, recs);
    Ok(CaseOutcome {
        id: id.to_owned(),
        name: case.name.clone(),
        grade,
        top3: recs.iter().take(3).map(|rec| rec.item_id).collect(),
        expect_any: case.expect_any.clone(),
    })
}

fn format_report(outcomes: &[CaseOutcome], min_score: f32, db: &PatchDatabase) -> (f32, String) {
    let total: f32 = outcomes.iter().map(|out| out.grade.score()).sum();
    let max = f32::from(u16::try_from(outcomes.len()).unwrap_or(u16::MAX));
    let pct = if max > 0.0 { total * 100.0 / max } else { 0.0 };
    let count = |grade: CaseGrade| outcomes.iter().filter(|out| out.grade == grade).count();

    let mut report = String::new();
    let _ = writeln!(
        report,
        "Banc de référence Scio : {total:.1} / {max:.1} ({pct:.1}%) | seuil : {min_score:.1} | top1={} top3={} ratés={} interdits={}",
        count(CaseGrade::Top1),
        count(CaseGrade::Top3),
        count(CaseGrade::Missed),
        count(CaseGrade::Forbidden),
    );
    for out in outcomes.iter().filter(|out| out.grade != CaseGrade::Top1) {
        let _ = writeln!(
            report,
            "  [{}] {} ({}) — attendu: [{}] | obtenu: [{}]",
            out.grade.tag(),
            out.id,
            out.name,
            format_items(&out.expect_any, db),
            format_items(&out.top3, db),
        );
    }
    (total, report)
}

#[test]
fn golden_benchmark_meets_threshold() -> TestResult {
    let db = golden_db()?;
    let dir = golden_dir();
    let threshold = load_threshold(&dir)?;
    let cases = load_cases(&dir)?;
    assert!(
        cases.len() >= 25,
        "le banc doit contenir au moins 25 cas (trouvé {})",
        cases.len()
    );
    let mut outcomes = Vec::with_capacity(cases.len());
    for (id, case) in &cases {
        outcomes.push(run_case(id, case, &db)?);
    }
    let (total, report) = format_report(&outcomes, threshold.min_score, &db);
    if std::env::args().any(|arg| arg == "--nocapture") {
        let _ = std::io::stdout().lock().write_all(report.as_bytes());
    }
    assert!(
        total >= threshold.min_score,
        "score du banc {total:.1} sous le seuil {:.1}\n{report}",
        threshold.min_score
    );
    Ok(())
}

#[test]
fn grade_recommendations_handles_top1_top3_miss_and_forbid() {
    let rec = |item_id: u32| ScoredItemRecommendation {
        item_id,
        name: String::new(),
        total_gold: 3000,
        remaining_cost: 3000,
        score: 0.5,
        core_wr_score: 0.5,
        threat_match_score: 0.0,
        progress_bonus: 0.0,
        slot_win_rate: None,
        short_reason: String::new(),
        detailed_reason: String::new(),
    };
    assert_eq!(
        grade_recommendations(&[3165], &[3143], &[rec(3165), rec(3089)]),
        CaseGrade::Top1
    );
    assert_eq!(
        grade_recommendations(&[3165], &[3143], &[rec(3089), rec(3135), rec(3165)]),
        CaseGrade::Top3
    );
    assert_eq!(
        grade_recommendations(&[3165], &[3143], &[rec(3089), rec(3135), rec(3157)]),
        CaseGrade::Missed
    );
    assert_eq!(
        grade_recommendations(&[3165], &[3143], &[rec(3143), rec(3165)]),
        CaseGrade::Forbidden
    );
    assert!((CaseGrade::Top1.score() - 1.0).abs() < f32::EPSILON);
    assert!((CaseGrade::Top3.score() - 0.5).abs() < f32::EPSILON);
    assert!(CaseGrade::Missed.score().abs() < f32::EPSILON);
    assert!((CaseGrade::Forbidden.score() + 1.0).abs() < f32::EPSILON);
}
