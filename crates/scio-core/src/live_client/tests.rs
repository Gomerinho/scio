use std::sync::Arc;

use crate::config::EloBracket;
use crate::data::builtin::{builtin_fallback_db, parse_compact_champs};
use crate::data::types::PatchDatabase;
use crate::engine::{evaluate_match, meta_query_for_match};
use crate::error::CoreError;
use crate::http::FakeLocalApi;
use crate::live_client::types::{
    LiveActivePlayer, LiveAllGameData, LiveChampionStats, LiveEvent, LiveEventsEnvelope,
    LiveGameData, LiveItem, LivePlayer,
};
use crate::live_client::{LiveClientConnector, LivePollResult};
use crate::meta::fallback::build_fallback_meta;
use crate::state::{
    ActiveTimerKind, EnemySpike, EnemySpikeEffect, GameMode, InGameState, SkillRanks,
    TimelineEventKind,
};

const TRANSFORM_CHAMPS: &str = "\
150|Gnar|Gnar|F|0.8,0.18,0.02|0.5,0.5,0.5|1,1,1,0
240|Kled|Kled|F|0.8,0.18,0.02|0.5,0.5,0.5|1,1,1,0
60|Elise|Elise|A|0.2,0.78,0.02|0.5,0.5,0.5|1,1,1,0
76|Nidalee|Nidalee|A|0.2,0.78,0.02|0.5,0.5,0.5|1,1,1,0
102|Shyvana|Shyvana|F|0.5,0.48,0.02|0.5,0.5,0.5|1,1,1,0
141|Kayn|Kayn|F|0.8,0.18,0.02|0.5,0.5,0.5|1,1,1,0
518|Neeko|Neeko|M|0.1,0.88,0.02|0.5,0.5,0.5|1,1,1,0
34|Anivia|Anivia|M|0.1,0.88,0.02|0.5,0.5,0.5|1,1,1,0
126|Jayce|Jayce|F|0.8,0.18,0.02|0.5,0.5,0.5|1,1,1,0
133|Quinn|Quinn|K|0.9,0.08,0.02|0.5,0.5,0.5|1,1,1,0
50|Swain|Swain|M|0.1,0.88,0.02|0.5,0.5,0.5|1,1,1,0
421|RekSai|Rek'Sai|F|0.8,0.18,0.02|0.5,0.5,0.5|1,1,1,0
897|KSante|K'Sante|T|0.7,0.28,0.02|0.5,0.5,0.5|1,1,1,0
20|Nunu|Nunu et Willump|T|0.2,0.78,0.02|0.5,0.5,0.5|1,1,1,0
62|MonkeyKing|Wukong|F|0.8,0.18,0.02|0.5,0.5,0.5|1,1,1,0";

const ALIAS_ROWS: &str = "\
Mega Gnar|GnarBig|Gnar
Méga Gnar|GnarBig|Gnar
Kled & Skaarl|KledRider|Kled
Elise|EliseSpider|Elise
Cougar Nidalee|NidaleeCougar|Nidalee
Dragon Shyvana|ShyvanaDragon|Shyvana
Shadow Assassin|KaynAss|Kayn
Rhaast|KaynSlayer|Kayn
Assassin de l'ombre|KaynAss|Kayn
Œufnivia|AniviaEgg|Anivia
Jayce|JayceRanged|Jayce
Quinn|QuinnValor|Quinn
Swain|SwainDemon|Swain
Rek'Sai|RekSaiBurrowed|Rek'Sai
K'Sante|KSanteAllOut|K'Sante";

const LOCAL: &str = "Gomerinho#EUW";

fn transform_db() -> PatchDatabase {
    let mut db = builtin_fallback_db();
    db.complete = true;
    db.champions.extend(parse_compact_champs(TRANSFORM_CHAMPS));
    db
}

fn noop_conn() -> LiveClientConnector {
    LiveClientConnector::new(Arc::new(FakeLocalApi::default()), None)
}

fn lp(riot_id: &str, team: &str, pos: &str, disp: &str, raw: &str) -> LivePlayer {
    LivePlayer {
        champion_name: String::from(disp),
        raw_champion_name: String::from(raw),
        team: String::from(team),
        position: String::from(pos),
        level: 9,
        riot_id: String::from(riot_id),
        riot_id_game_name: riot_id.split('#').next().unwrap_or(riot_id).to_owned(),
        summoner_name: String::from(riot_id),
        ..LivePlayer::default()
    }
}

fn cp(riot_id: &str, team: &str, name: &str) -> LivePlayer {
    lp(
        riot_id,
        team,
        "MIDDLE",
        name,
        &format!("game_character_displayname_{name}"),
    )
}

fn payload(time: f64, players: Vec<LivePlayer>, events: Vec<LiveEvent>) -> LiveAllGameData {
    LiveAllGameData {
        active_player: LiveActivePlayer {
            champion_stats: LiveChampionStats {
                current_health: 950.0,
                max_health: 1200.0,
                ..LiveChampionStats::default()
            },
            current_gold: 1600.0,
            level: 9,
            riot_id: String::from(LOCAL),
            riot_id_game_name: String::from("Gomerinho"),
            summoner_name: String::from(LOCAL),
            full_runes: None,
            abilities: None,
        },
        all_players: players,
        events: LiveEventsEnvelope { events },
        game_data: LiveGameData {
            game_mode: String::from("CLASSIC"),
            game_time: time,
            map_number: 11,
            map_terrain: String::from("Default"),
        },
    }
}

fn norm(
    conn: &mut LiveClientConnector,
    data: &LiveAllGameData,
    db: Option<&PatchDatabase>,
) -> Result<InGameState, CoreError> {
    match conn.normalize(data, Some(GameMode::RankedSolo), db) {
        LivePollResult::Active { state, .. } => Ok(*state),
        LivePollResult::Inactive | LivePollResult::GameEnded { .. } => {
            Err(CoreError::OfflineCacheUnavailable)
        }
    }
}

fn rec_ids(state: &InGameState, db: &PatchDatabase) -> (u32, Vec<u32>) {
    let q = meta_query_for_match(
        state,
        GameMode::RankedSolo,
        db.patch.clone(),
        EloBracket::EmeraldPlus,
        db,
    );
    let dec = evaluate_match(
        state,
        GameMode::RankedSolo,
        db,
        &build_fallback_meta(&q, Some(db)),
    );
    (
        q.champion_id,
        dec.itemization
            .recommended_items
            .into_iter()
            .map(|r| r.item_id)
            .collect(),
    )
}

fn raw_name(s: &str) -> String {
    if s.starts_with("SRU_") {
        String::from(s)
    } else {
        format!("game_character_displayname_{s}")
    }
}

fn viego_tick(
    t: f64,
    loc: (&str, &str),
    neeko: (&str, &str),
    ally: (&str, &str),
) -> LiveAllGameData {
    payload(
        t,
        vec![
            lp(LOCAL, "ORDER", "JUNGLE", loc.0, &raw_name(loc.1)),
            lp("AllyTop#EUW", "ORDER", "TOP", ally.0, &raw_name(ally.1)),
            cp("EnemyMid#EUW", "CHAOS", "Ahri"),
            lp(
                "EnemySup#EUW",
                "CHAOS",
                "UTILITY",
                neeko.0,
                &raw_name(neeko.1),
            ),
        ],
        Vec::new(),
    )
}

#[test]
fn gnar_mega_gnar_sequence_keeps_champion_id_and_build_identical() -> Result<(), CoreError> {
    let db = transform_db();
    let mut conn = noop_conn();
    let step = |c: &mut LiveClientConnector, t: f64, ch: &str, r: &str| {
        let p = payload(
            t,
            vec![
                lp(LOCAL, "ORDER", "TOP", ch, &raw_name(r)),
                cp("E#1", "CHAOS", "Renekton"),
            ],
            Vec::new(),
        );
        norm(c, &p, Some(&db))
    };
    let s1 = step(&mut conn, 300.0, "Gnar", "Gnar")?;
    let s2 = step(&mut conn, 315.0, "Mega Gnar", "GnarBig")?;
    let s3 = step(&mut conn, 325.0, "Méga Gnar", "GnarBig")?;
    let s4 = step(&mut conn, 340.0, "Gnar", "Gnar")?;
    let expected = rec_ids(&s1, &db);
    assert_eq!(expected.0, 150);
    for st in [&s1, &s2, &s3, &s4] {
        assert_eq!(
            (st.active_champion.as_str(), rec_ids(st, &db)),
            ("Gnar", expected.clone())
        );
    }
    let mid = step(&mut noop_conn(), 500.0, "Méga Gnar", "GnarBig")?;
    assert_eq!(
        (mid.active_champion.as_str(), rec_ids(&mid, &db)),
        ("Gnar", expected)
    );
    Ok(())
}

#[test]
fn viego_possession_and_neeko_disguise_keep_locked_champions() -> Result<(), CoreError> {
    let db = transform_db();
    let mut conn = noop_conn();
    let vt = |t: f64, a: (&str, &str), b: (&str, &str), c: (&str, &str)| viego_tick(t, a, b, c);
    let base = norm(
        &mut conn,
        &vt(
            400.0,
            ("Viego", "Viego"),
            ("Neeko", "Neeko"),
            ("Gnar", "Gnar"),
        ),
        Some(&db),
    )?;
    let poss = norm(
        &mut conn,
        &vt(
            410.0,
            ("Ahri", "Ahri"),
            ("SRU_ChaosMinionMelee", "SRU_ChaosMinionMelee"),
            ("Mega Gnar", "GnarBig"),
        ),
        Some(&db),
    )?;
    let rev = norm(
        &mut conn,
        &vt(
            420.0,
            ("Viego", "Viego"),
            ("Ahri", "Ahri"),
            ("Gnar", "Gnar"),
        ),
        Some(&db),
    )?;
    let exp = rec_ids(&base, &db);
    assert_eq!(exp.0, 234);
    for st in [&base, &poss, &rev] {
        assert_eq!(
            (
                st.active_champion.as_str(),
                st.players[1].champion.as_str(),
                st.players[3].champion.as_str()
            ),
            ("Viego", "Gnar", "Neeko")
        );
        assert_eq!(rec_ids(st, &db), exp);
    }
    Ok(())
}

#[test]
fn game_end_resets_locked_champions_for_next_match() -> Result<(), CoreError> {
    let db = transform_db();
    let mut conn = noop_conn();
    let _ = norm(
        &mut conn,
        &payload(400.0, vec![cp(LOCAL, "ORDER", "Viego")], Vec::new()),
        Some(&db),
    )?;
    let end = LiveEvent {
        event_name: String::from("GameEnd"),
        event_time: 1200.0,
        result: String::from("Win"),
        ..LiveEvent::default()
    };
    let res = conn.normalize(
        &payload(1200.0, vec![cp(LOCAL, "ORDER", "Viego")], vec![end]),
        Some(GameMode::RankedSolo),
        Some(&db),
    );
    assert_eq!(
        res,
        LivePollResult::GameEnded {
            outcome: crate::memory::MatchOutcome::Win
        }
    );
    let next = norm(
        &mut conn,
        &payload(60.0, vec![cp(LOCAL, "ORDER", "Ahri")], Vec::new()),
        Some(&db),
    )?;
    assert_eq!(
        (next.active_champion.as_str(), rec_ids(&next, &db).0),
        ("Ahri", 103)
    );
    Ok(())
}

#[test]
fn known_transform_aliases_resolve_with_and_without_database() -> Result<(), CoreError> {
    let db = transform_db();
    for line in ALIAS_ROWS.lines() {
        let mut p = line.split('|');
        let (disp, suffix, exp) = (
            p.next().unwrap_or(""),
            p.next().unwrap_or(""),
            p.next().unwrap_or(""),
        );
        let raw = raw_name(suffix);
        assert_eq!(
            db.champion_by_name(disp).map(|c| c.name.as_str()),
            Some(exp)
        );
        assert_eq!(
            db.champion_by_name(&raw).map(|c| c.name.as_str()),
            Some(exp)
        );
        let st = norm(
            &mut noop_conn(),
            &payload(
                300.0,
                vec![lp(LOCAL, "ORDER", "TOP", disp, &raw)],
                Vec::new(),
            ),
            None,
        )?;
        assert_eq!(st.active_champion, exp);
    }
    Ok(())
}

#[test]
fn champ_select_hint_and_unknown_first_tick_behave_safely() -> Result<(), CoreError> {
    let (db, off) = (transform_db(), builtin_fallback_db());
    let run =
        |hint: &str, t: f64, ps: Vec<LivePlayer>, d: &PatchDatabase| -> Result<String, CoreError> {
            let mut c = noop_conn();
            c.set_champ_select_champion(Some(String::from(hint)));
            Ok(norm(&mut c, &payload(t, ps, Vec::new()), Some(d))?.active_champion)
        };
    let minion = lp(
        LOCAL,
        "ORDER",
        "MIDDLE",
        "SRU_OrderMinionMelee",
        "SRU_OrderMinionMelee",
    );
    assert_eq!(
        run(
            "Viego",
            520.0,
            vec![cp(LOCAL, "ORDER", "Ahri"), cp("E#1", "CHAOS", "Ahri")],
            &db
        )?,
        "Viego"
    );
    assert_eq!(run("Neeko", 180.0, vec![minion.clone()], &db)?, "Neeko");
    assert_eq!(
        run(
            "Ahri",
            15.0,
            vec![cp(LOCAL, "ORDER", "Syndra"), cp("A#1", "ORDER", "Ahri")],
            &db
        )?,
        "Syndra"
    );
    assert_eq!(
        run("Ahri", 15.0, vec![cp(LOCAL, "ORDER", "Darius")], &off)?,
        "Darius"
    );

    let mut conn = noop_conn();
    let mut step = |t: f64, p: LivePlayer| -> Result<String, CoreError> {
        Ok(norm(&mut conn, &payload(t, vec![p], Vec::new()), Some(&db))?.active_champion)
    };
    assert_eq!(step(180.0, minion)?, "SRU_OrderMinionMelee");
    assert_eq!(step(185.0, cp(LOCAL, "ORDER", "Neeko"))?, "Neeko");
    assert_eq!(step(200.0, cp(LOCAL, "ORDER", "Ahri"))?, "Neeko");
    Ok(())
}

fn spikes_at(
    conn: &mut LiveClientConnector,
    db: &PatchDatabase,
    tick: (f64, u8, &[u32]),
) -> Result<Vec<(u32, Option<EnemySpikeEffect>)>, CoreError> {
    let (mut ally, mut enemy) = (cp(LOCAL, "ORDER", "Ahri"), cp("Foe#EUW", "CHAOS", "Zed"));
    ally.level = tick.1;
    enemy.level = tick.1;
    for pl in [&mut ally, &mut enemy] {
        pl.items = tick
            .2
            .iter()
            .zip(0..)
            .map(|(&item_id, slot)| LiveItem {
                item_id,
                count: 1,
                slot,
                ..LiveItem::default()
            })
            .collect();
    }
    let st = norm(
        conn,
        &payload(tick.0, vec![ally, enemy], Vec::new()),
        Some(db),
    )?;
    Ok(st
        .spike_alerts
        .into_iter()
        .map(|a| match a.spike {
            EnemySpike::Level { level } => (u32::from(level), None),
            EnemySpike::Item {
                item_id, effect, ..
            } => (item_id, Some(effect)),
        })
        .collect())
}

#[test]
fn enemy_spikes_alert_once_distinguish_utility_and_reset_on_new_game() -> Result<(), CoreError> {
    use EnemySpikeEffect as Fx;
    let db = builtin_fallback_db();
    let mut c1 = noop_conn();
    assert_eq!(spikes_at(&mut c1, &db, (100.0, 5, &[]))?, []);
    assert_eq!(spikes_at(&mut c1, &db, (101.0, 6, &[]))?, [(6, None)]);
    assert_eq!(
        spikes_at(&mut c1, &db, (102.0, 6, &[3157]))?,
        [(3157, Some(Fx::Stasis)), (6, None)]
    );
    assert_eq!(spikes_at(&mut c1, &db, (105.0, 6, &[3157]))?, []);
    assert_eq!(spikes_at(&mut c1, &db, (106.0, 6, &[]))?, []);
    assert_eq!(spikes_at(&mut c1, &db, (107.0, 6, &[3157]))?, []);

    let mut c2 = noop_conn();
    assert_eq!(spikes_at(&mut c2, &db, (200.0, 9, &[]))?, []);
    assert_eq!(
        spikes_at(&mut c2, &db, (201.0, 9, &[3031]))?,
        [(3031, Some(Fx::Legendary))]
    );
    assert_eq!(
        spikes_at(&mut c2, &db, (205.0, 9, &[3031, 3123]))?,
        [(3123, Some(Fx::AntiHeal))]
    );
    assert_eq!(
        spikes_at(&mut c2, &db, (209.0, 9, &[3031, 3123, 3033]))?,
        [(3033, Some(Fx::Legendary))]
    );
    assert_eq!(
        spikes_at(&mut c2, &db, (213.0, 9, &[3031, 3123, 3033, 3140]))?,
        [(3140, Some(Fx::Cleanse))]
    );

    let mut c3 = noop_conn();
    let _ = spikes_at(&mut c3, &db, (500.0, 5, &[]))?;
    assert_eq!(
        (
            spikes_at(&mut c3, &db, (501.0, 6, &[]))?.len(),
            spikes_at(&mut c3, &db, (10.0, 6, &[]))?.len()
        ),
        (1, 0)
    );
    Ok(())
}

fn timers_at(
    time: f64,
    events: &[(&str, f64, &str, &str)],
) -> Result<Vec<(ActiveTimerKind, String, bool, u32)>, CoreError> {
    let evs = events
        .iter()
        .map(|&(name, t, killer, target)| {
            let mut ev = LiveEvent {
                event_name: String::from(name),
                event_time: t,
                killer_name: String::from(killer),
                ..LiveEvent::default()
            };
            match name {
                "InhibKilled" => ev.inhib_killed = String::from(target),
                "InhibRespawned" => ev.inhib_respawned = String::from(target),
                _ => ev.dragon_type = String::from(target),
            }
            ev
        })
        .collect();
    let ps = vec![cp(LOCAL, "ORDER", "Ahri"), cp("Foe#EUW", "CHAOS", "Zed")];
    Ok(norm(&mut noop_conn(), &payload(time, ps, evs), None)?
        .active_timers
        .into_iter()
        .map(|t| (t.kind, t.label, t.favors_ally, t.seconds_remaining))
        .collect())
}

#[test]
fn inhibitor_baron_and_elder_timers_track_owner_and_expiry() -> Result<(), CoreError> {
    use ActiveTimerKind as K;
    let tk = |k: K, l: &str, a: bool, s: u32| (k, String::from(l), a, s);
    let inhibs = [
        ("InhibKilled", 400.0, LOCAL, "Barracks_T2_L1"),
        ("InhibKilled", 450.0, "Foe#EUW", "Barracks_T1_C1"),
        ("InhibKilled", 460.0, "Foe#EUW", "Barracks_T9_R1"),
    ];
    assert_eq!(
        timers_at(500.0, &inhibs)?,
        vec![
            tk(K::Inhibitor, "Inhib top", true, 200),
            tk(K::Inhibitor, "Inhib mid", false, 250),
            tk(K::Inhibitor, "Inhib bot", false, 260),
        ]
    );
    let mut resp = inhibs.to_vec();
    resp.push(("InhibRespawned", 480.0, "", "Barracks_T2_L1"));
    assert_eq!(
        (
            timers_at(500.0, &resp)?.len(),
            timers_at(701.0, &inhibs)?.len(),
            timers_at(761.0, &inhibs)?.len()
        ),
        (2, 2, 0)
    );

    let buffs = [
        ("BaronKill", 1300.0, "Foe#EUW", ""),
        ("DragonKill", 1400.0, LOCAL, "Elder"),
    ];
    assert_eq!(
        timers_at(1450.0, &buffs)?,
        vec![
            tk(K::Baron, "Baron", false, 30),
            tk(K::Elder, "Dragon ancestral", true, 100)
        ]
    );
    assert_eq!(
        (
            timers_at(1551.0, &buffs)?.len(),
            timers_at(1350.0, &[("BaronKill", 1300.0, "Minion", "")])?.len()
        ),
        (0, 0)
    );
    Ok(())
}

#[test]
fn skill_ranks_and_timeline_normalize_cleanly() -> Result<(), CoreError> {
    let ranks = |ab: &str| -> Result<Option<SkillRanks>, CoreError> {
        let raw = format!(
            r#"{{"activePlayer":{{"abilities":{ab},"level":4,"riotId":"A#1"}},"allPlayers":[{{"championName":"Ahri","team":"ORDER","riotId":"A#1"}}],"events":{{"Events":[]}},"gameData":{{"gameMode":"CLASSIC","gameTime":120.0,"mapNumber":11}}}}"#
        );
        let parsed: LiveAllGameData =
            serde_json::from_str(&raw).map_err(|_| CoreError::OfflineCacheUnavailable)?;
        Ok(norm(&mut noop_conn(), &parsed, None)?.skill_ranks)
    };
    let full = r#"{"Passive":{"id":"p"},"Q":{"abilityLevel":2},"W":{"abilityLevel":1},"E":{"abilityLevel":1},"R":{"abilityLevel":0}}"#;
    assert_eq!(
        (ranks(full)?, ranks("{}")?),
        (
            Some(SkillRanks {
                q: 2,
                w: 1,
                e: 1,
                r: 0
            }),
            None
        )
    );

    let ev = |n: &str, t: f64, k: &str, v: &str| LiveEvent {
        event_name: String::from(n),
        event_time: t,
        killer_name: String::from(k),
        victim_name: String::from(v),
        dragon_type: String::from("Fire"),
        ..LiveEvent::default()
    };
    let ps = vec![cp(LOCAL, "ORDER", "Ahri"), cp("Rival#EUW", "CHAOS", "Zed")];
    let evs = vec![
        ev("DragonKill", 400.0, LOCAL, ""),
        ev("ChampionKill", 450.0, "Rival#EUW", LOCAL),
        ev("ChampionKill", 460.0, "Inconnu", "Rival#EUW"),
        ev("BaronKill", 1300.0, "Inconnu", ""),
    ];
    let tl_st = norm(
        &mut noop_conn(),
        &payload(1400.0, ps, evs),
        Some(&transform_db()),
    )?;
    let tl: Vec<_> = tl_st
        .timeline
        .iter()
        .map(|e| (e.sec, e.kind, e.label.as_str(), e.ally))
        .collect();
    assert_eq!(
        tl,
        [
            (400, TimelineEventKind::Objective, "Dragon infernal", true),
            (450, TimelineEventKind::Kill, "Ahri", false),
            (460, TimelineEventKind::Kill, "Zed", true)
        ]
    );
    Ok(())
}

#[test]
fn champion_stats_convert_penetration_default_crit_and_require_ad() -> Result<(), CoreError> {
    let eval = |st: LiveChampionStats| -> Result<InGameState, CoreError> {
        let mut p = viego_tick(
            120.0,
            ("Viego", "Viego"),
            ("Neeko", "Neeko"),
            ("Gnar", "Gnar"),
        );
        p.active_player.champion_stats = st;
        norm(&mut noop_conn(), &p, None)
    };
    let s1 = eval(LiveChampionStats {
        max_health: 2400.0,
        attack_damage: 210.0,
        crit_damage: 175.0,
        armor_penetration_percent: 0.65,
        bonus_armor_penetration_percent: 0.8,
        magic_penetration_percent: 0.9,
        physical_lethality: 18.0,
        ..LiveChampionStats::default()
    })?
    .champion_stats
    .ok_or(CoreError::OfflineCacheUnavailable)?;
    assert!(
        (s1.armor_pen_pct - 0.48).abs() < 1e-4
            && (s1.magic_pen_pct - 0.10).abs() < 1e-4
            && (s1.crit_damage - 1.75).abs() < 1e-4
            && (s1.lethality - 18.0).abs() < 1e-4
    );
    let s2 = eval(LiveChampionStats {
        max_health: 1800.0,
        attack_damage: 90.0,
        ..LiveChampionStats::default()
    })?
    .champion_stats
    .ok_or(CoreError::OfflineCacheUnavailable)?;
    assert!(
        s2.armor_pen_pct.abs() < 1e-6
            && s2.magic_pen_pct.abs() < 1e-6
            && (s2.crit_damage - 1.75).abs() < 1e-4
    );
    assert!(
        eval(LiveChampionStats {
            max_health: 1800.0,
            ..LiveChampionStats::default()
        })?
        .champion_stats
        .is_none()
    );
    Ok(())
}
