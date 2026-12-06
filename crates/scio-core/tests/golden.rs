use std::fmt::Write as _;
use std::fs;
use std::io::Write as _;
use std::path::Path;

use scio_core::config::EloBracket;
use scio_core::data::builtin::{builtin_fallback_db, parse_compact_items};
use scio_core::data::semantics::ItemSemantics;
use scio_core::data::types::{GameMap, PatchDatabase};
use scio_core::engine::items::ScoredItemRecommendation;
use scio_core::engine::{evaluate_match, meta_query_for_match};
use scio_core::meta::fallback::build_fallback_meta;
use scio_core::state::{
    GameMode, InGameState, ItemSnapshot, MayhemAugmentSnapshot, MayhemStateSnapshot, PlayerSnapshot,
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

const EXTRA_ITEMS: &str = "\
2504|Rookern kaénique|L|800|2900|*|1057,1028|hp=400.0,mr=80.0
3091|Au bout du rouleau|L|800|2800|*|1057|as=0.50,mr=45.0,tenacity=0.20
3107|Rédemption|L|800|2300|*|3067|hp=200.0,ah=15.0,hsp=0.10
3109|Vœu du chevalier|L|800|2300|*|3067,1031|hp=200.0,armor=40.0,ah=10.0
3110|Cœur gelé|L|800|2500|*|1031,1027|armor=75.0,mana=400.0,ah=20.0
3137|Fleur de crypte|L|800|2850|*|1026|ap=60.0,mpen_pct=0.30,ah=15.0
3139|Cimeterre mercuriel|L|800|3200|*|3140,1037|ad=40.0,mr=35.0,ls=0.10
3142|Lame spectre de Youmuu|L|800|2800|*|1037,1036|ad=55.0,leth=18.0
3143|Présage de Randuin|L|800|2700|*|1031,1028|hp=350.0,armor=75.0
3153|Lame du roi déchu|L|800|3200|*|1037|ad=40.0,as=0.25,ls=0.10
3222|Bénédiction de Mikael|L|800|2300|*|3067|hp=250.0,ah=15.0,hsp=0.12
3814|Manteau de la nuit|L|800|3000|*|1037,1028|ad=50.0,hp=250.0,leth=15.0
6333|Danse de la mort|L|800|3300|*|3133,1031|ad=60.0,armor=50.0,ah=15.0
6609|Épée dentelée chimico-punk|L|800|3100|*|3123,3067|ad=45.0,hp=450.0,ah=15.0
6665|Jak'Sho, le Protéiforme|L|800|3200|*|1031,1057,1028|hp=350.0,armor=45.0,mr=45.0
6676|Percepteur|L|800|3000|*|1037,1018|ad=50.0,crit=0.25,leth=10.0
6694|Rancune de Serylda|L|800|3000|*|3133|ad=45.0,apen=0.30,ah=15.0
6695|Crochet de serpent|L|800|2500|*|1037,1036|ad=55.0,leth=15.0
8020|Masque abyssal|L|800|2650|*|3067,1057|hp=350.0,mr=45.0,ah=15.0";

fn golden_db() -> TestResult<PatchDatabase> {
    let mut db = builtin_fallback_db();
    let sem = ItemSemantics::embedded()?;
    for (id, entry) in parse_compact_items(EXTRA_ITEMS, &sem) {
        let _ = db.items.entry(id).or_insert(entry);
    }
    Ok(db)
}

fn load_cases(dir: &Path) -> TestResult<Vec<(String, GoldenCase)>> {
    let mut paths: Vec<_> = fs::read_dir(dir)?
        .filter_map(|e| e.ok().map(|d| d.path()))
        .filter(|p| {
            p.extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("toml"))
                && p.file_name().and_then(|n| n.to_str()) != Some("threshold.toml")
        })
        .collect();
    paths.sort();
    paths
        .into_iter()
        .map(|path| {
            let id = path
                .file_stem()
                .and_then(|n| n.to_str())
                .unwrap_or("unknown")
                .to_owned();
            let case = toml::from_str(&fs::read_to_string(&path)?)
                .map_err(|err| format!("{}: {err}", path.display()))?;
            Ok((id, case))
        })
        .collect()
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
        let e = db
            .item(id)
            .ok_or_else(|| format!("item inconnu {id} sur {}", spec.champion))?;
        equipped_gold = equipped_gold.saturating_add(e.gold.total);
        items.push(ItemSnapshot {
            id,
            name: e.name.clone(),
            total_gold: e.gold.total,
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
        ..PlayerSnapshot::default()
    })
}

fn build_in_game(case: &GoldenCase, db: &PatchDatabase) -> TestResult<InGameState> {
    let mut players = vec![to_player_snapshot(&case.player, "ORDER", true, db)?];
    for ally in &case.allies {
        players.push(to_player_snapshot(ally, "ORDER", false, db)?);
    }
    for enemy in &case.enemies {
        players.push(to_player_snapshot(enemy, "CHAOS", false, db)?);
    }
    let mayhem =
        (case.mode == GameMode::AramMayhem || !case.picked_augments.is_empty()).then(|| {
            let picked_augments = case
                .picked_augments
                .iter()
                .map(|api| {
                    db.augments
                        .values()
                        .find(|a| a.api_name.eq_ignore_ascii_case(api))
                        .map_or_else(
                            || MayhemAugmentSnapshot {
                                id: api.clone(),
                                name: api.clone(),
                                tier: String::from("Prismatic"),
                                summary: String::new(),
                            },
                            |a| MayhemAugmentSnapshot {
                                id: a.api_name.clone(),
                                name: a.name.clone(),
                                tier: format!("{:?}", a.rarity),
                                summary: a.description.clone(),
                            },
                        )
                })
                .collect();
            MayhemStateSnapshot {
                picked_augments,
                ..MayhemStateSnapshot::default()
            }
        });
    Ok(InGameState {
        game_time_sec: case.minute.saturating_mul(60),
        active_champion: case.player.champion.clone(),
        current_gold: case.gold,
        free_item_slots: u8::try_from(6_usize.saturating_sub(case.player.items.len())).unwrap_or(0),
        at_fountain: true,
        players,
        mayhem,
        ..InGameState::default()
    })
}

fn validate_case(id: &str, case: &GoldenCase, db: &PatchDatabase) -> TestResult {
    if case.expect_any.is_empty() || case.enemies.is_empty() || case.player.items.len() > 6 {
        return Err(format!("{id}: cas invalide").into());
    }
    let map = GameMap::from_game_mode(case.mode);
    for &item_id in &case.expect_any {
        if case.forbid.contains(&item_id) {
            return Err(format!("{id}: item {item_id} à la fois dans expect_any et forbid").into());
        }
        db.can_purchase_item(item_id, &case.player.items, map)
            .map_err(|r| format!("{id}: expect_any {item_id} non achetable ({r:?})"))?;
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
    let top1 = recs.first().map(|r| r.item_id);
    if top1.is_some_and(|id| forbid.contains(&id)) {
        CaseGrade::Forbidden
    } else if top1.is_some_and(|id| expect_any.contains(&id)) {
        CaseGrade::Top1
    } else if recs.iter().take(3).any(|r| expect_any.contains(&r.item_id)) {
        CaseGrade::Top3
    } else {
        CaseGrade::Missed
    }
}

fn fmt_items(ids: &[u32], db: &PatchDatabase) -> String {
    ids.iter()
        .map(|&id| {
            db.item(id)
                .map_or_else(|| format!("#{id}"), |e| format!("{} ({id})", e.name))
        })
        .collect::<Vec<_>>()
        .join(", ")
}

fn eval_case(id: &str, case: &GoldenCase, db: &PatchDatabase) -> TestResult<(CaseGrade, Vec<u32>)> {
    validate_case(id, case, db)?;
    let ig = build_in_game(case, db)?;
    let q = meta_query_for_match(
        &ig,
        case.mode,
        String::from("golden"),
        EloBracket::EmeraldPlus,
        db,
    );
    let recs = evaluate_match(&ig, case.mode, db, &build_fallback_meta(&q, Some(db)))
        .itemization
        .recommended_items;
    Ok((
        grade_recommendations(&case.expect_any, &case.forbid, &recs),
        recs.iter().take(3).map(|r| r.item_id).collect(),
    ))
}

#[test]
fn golden_benchmark_meets_threshold() -> TestResult {
    let db = golden_db()?;
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("golden");
    let min_score =
        toml::from_str::<ThresholdFile>(&fs::read_to_string(dir.join("threshold.toml"))?)?
            .min_score;
    let cases = load_cases(&dir)?;
    assert!(
        cases.len() >= 25,
        "au moins 25 cas requis (trouvé {})",
        cases.len()
    );
    let mut outcomes = Vec::with_capacity(cases.len());
    for (id, case) in &cases {
        let (grade, top3) = eval_case(id, case, &db)?;
        outcomes.push((
            id.as_str(),
            case.name.as_str(),
            grade,
            top3,
            &case.expect_any,
        ));
    }
    let total: f32 = outcomes.iter().map(|o| o.2.score()).sum();
    let max = f32::from(u16::try_from(outcomes.len()).unwrap_or(u16::MAX));
    let cnt = |g: CaseGrade| outcomes.iter().filter(|o| o.2 == g).count();
    let mut report = String::new();
    let _ = writeln!(
        report,
        "Banc de référence Scio : {total:.1} / {max:.1} ({:.1}%) | seuil : {min_score:.1} | top1={} top3={} ratés={} interdits={}",
        total * 100.0 / max,
        cnt(CaseGrade::Top1),
        cnt(CaseGrade::Top3),
        cnt(CaseGrade::Missed),
        cnt(CaseGrade::Forbidden)
    );
    for (id, name, g, top3, exp) in outcomes.iter().filter(|o| o.2 != CaseGrade::Top1) {
        let _ = writeln!(
            report,
            "  [{}] {id} ({name}) — attendu: [{}] | obtenu: [{}]",
            g.tag(),
            fmt_items(exp, &db),
            fmt_items(top3, &db)
        );
    }
    if std::env::args().any(|a| a == "--nocapture") {
        let _ = std::io::stdout().lock().write_all(report.as_bytes());
    }
    assert!(
        total >= min_score,
        "score du banc {total:.1} sous le seuil {min_score:.1}\n{report}"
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
    assert!(
        (CaseGrade::Top1.score() - 1.0).abs() < f32::EPSILON
            && (CaseGrade::Top3.score() - 0.5).abs() < f32::EPSILON
    );
    assert!(
        CaseGrade::Missed.score().abs() < f32::EPSILON
            && (CaseGrade::Forbidden.score() + 1.0).abs() < f32::EPSILON
    );
}
