use std::sync::Arc;

use crate::config::EloBracket;
use crate::data::builtin::builtin_fallback_db;
use crate::data::types::{
    AramBalanceModifiers, ChampionArchetype, ChampionBaseStats, ChampionProfile, DamageProfile,
    PatchDatabase, ScalingCurve,
};
use crate::engine::{evaluate_match, meta_query_for_match};
use crate::error::CoreError;
use crate::http::{BoxFuture, LocalApiClient, LocalRequest, LocalResponse};
use crate::live_client::types::{
    LiveActivePlayer, LiveAllGameData, LiveChampionStats, LiveEvent, LiveEventsEnvelope,
    LiveGameData, LiveItem, LivePlayer,
};
use crate::live_client::{LiveClientConnector, LivePollResult};
use crate::meta::fallback::{NoopLcuRuneProvider, build_fallback_meta};
use crate::state::{
    ActiveTimerKind, EnemySpike, EnemySpikeEffect, GameMode, InGameState, SkillRanks,
    TimelineEventKind,
};

#[derive(Debug)]
struct NoopLocalApi;

impl LocalApiClient for NoopLocalApi {
    fn send<'a>(
        &'a self,
        req: LocalRequest<'a>,
    ) -> BoxFuture<'a, Result<LocalResponse, CoreError>> {
        let url = req.url.to_owned();
        Box::pin(async move {
            Err(CoreError::Http {
                url,
                message: String::from("unused"),
            })
        })
    }
}

fn champ_profile(id: u32, key: &str, name: &str, arch: ChampionArchetype) -> ChampionProfile {
    ChampionProfile {
        id,
        key: String::from(key),
        name: String::from(name),
        archetypes: vec![arch],
        primary_role: None,
        damage_profile: DamageProfile::default(),
        scaling: ScalingCurve::default(),
        aram_modifiers: AramBalanceModifiers::default(),
        base_stats: ChampionBaseStats::default(),
    }
}

fn transform_db() -> PatchDatabase {
    let mut db = builtin_fallback_db();
    db.complete = true;
    for (id, key, name, arch) in [
        (150, "Gnar", "Gnar", ChampionArchetype::Fighter),
        (240, "Kled", "Kled", ChampionArchetype::Fighter),
        (60, "Elise", "Elise", ChampionArchetype::Assassin),
        (76, "Nidalee", "Nidalee", ChampionArchetype::Assassin),
        (102, "Shyvana", "Shyvana", ChampionArchetype::Fighter),
        (141, "Kayn", "Kayn", ChampionArchetype::Fighter),
        (518, "Neeko", "Neeko", ChampionArchetype::Mage),
        (34, "Anivia", "Anivia", ChampionArchetype::Mage),
        (126, "Jayce", "Jayce", ChampionArchetype::Fighter),
        (133, "Quinn", "Quinn", ChampionArchetype::Marksman),
        (50, "Swain", "Swain", ChampionArchetype::Mage),
        (421, "RekSai", "Rek'Sai", ChampionArchetype::Fighter),
        (897, "KSante", "K'Sante", ChampionArchetype::Tank),
        (20, "Nunu", "Nunu et Willump", ChampionArchetype::Tank),
        (62, "MonkeyKing", "Wukong", ChampionArchetype::Fighter),
    ] {
        let _ = db.champions.insert(id, champ_profile(id, key, name, arch));
    }
    db
}

fn live_player(
    riot_id: &str,
    team: &str,
    position: &str,
    champion_name: &str,
    raw_champion_name: &str,
) -> LivePlayer {
    LivePlayer {
        champion_name: String::from(champion_name),
        raw_champion_name: String::from(raw_champion_name),
        team: String::from(team),
        position: String::from(position),
        level: 9,
        riot_id: String::from(riot_id),
        riot_id_game_name: riot_id.split('#').next().unwrap_or(riot_id).to_owned(),
        summoner_name: String::from(riot_id),
        ..LivePlayer::default()
    }
}

fn live_payload(
    local_riot_id: &str,
    game_time: f64,
    players: Vec<LivePlayer>,
    events: Vec<LiveEvent>,
) -> LiveAllGameData {
    LiveAllGameData {
        active_player: LiveActivePlayer {
            champion_stats: LiveChampionStats {
                current_health: 950.0,
                max_health: 1200.0,
                ..LiveChampionStats::default()
            },
            current_gold: 1600.0,
            level: 9,
            riot_id: String::from(local_riot_id),
            riot_id_game_name: local_riot_id
                .split('#')
                .next()
                .unwrap_or(local_riot_id)
                .to_owned(),
            summoner_name: String::from(local_riot_id),
            full_runes: None,
            abilities: None,
        },
        all_players: players,
        events: LiveEventsEnvelope { events },
        game_data: LiveGameData {
            game_mode: String::from("CLASSIC"),
            game_time,
            map_number: 11,
            map_terrain: String::from("Default"),
        },
    }
}

fn expect_active(result: LivePollResult) -> Result<InGameState, CoreError> {
    match result {
        LivePollResult::Active { state, .. } => Ok(*state),
        LivePollResult::Inactive | LivePollResult::GameEnded { .. } => {
            Err(CoreError::OfflineCacheUnavailable)
        }
    }
}

fn recommended_item_ids(state: &InGameState, db: &PatchDatabase) -> (u32, Vec<u32>) {
    let query = meta_query_for_match(
        state,
        GameMode::RankedSolo,
        db.patch.clone(),
        EloBracket::EmeraldPlus,
        db,
    );
    let meta = build_fallback_meta(&query, Some(db), &NoopLcuRuneProvider);
    let decision = evaluate_match(state, GameMode::RankedSolo, db, &meta);
    let ids = decision
        .itemization
        .recommended_items
        .into_iter()
        .map(|rec| rec.item_id)
        .collect();
    (query.champion_id, ids)
}

fn normalize_state(
    conn: &mut LiveClientConnector,
    payload: &LiveAllGameData,
    db: Option<&PatchDatabase>,
) -> Result<InGameState, CoreError> {
    expect_active(conn.normalize(payload, Some(GameMode::RankedSolo), db))
}

fn viego_tick(
    time: f64,
    local: (&str, &str),
    enemy_neeko: (&str, &str),
    ally: (&str, &str),
) -> LiveAllGameData {
    live_payload(
        "Gomerinho#EUW",
        time,
        vec![
            live_player("Gomerinho#EUW", "ORDER", "JUNGLE", local.0, local.1),
            live_player("AllyTop#EUW", "ORDER", "TOP", ally.0, ally.1),
            live_player(
                "EnemyMid#EUW",
                "CHAOS",
                "MIDDLE",
                "Ahri",
                "game_character_displayname_Ahri",
            ),
            live_player(
                "EnemySup#EUW",
                "CHAOS",
                "UTILITY",
                enemy_neeko.0,
                enemy_neeko.1,
            ),
        ],
        Vec::new(),
    )
}

#[test]
fn gnar_mega_gnar_sequence_keeps_champion_id_and_build_identical() -> Result<(), CoreError> {
    let db = transform_db();
    let mut connector = LiveClientConnector::new(Arc::new(NoopLocalApi), None);
    let tick = |time: f64, champ: &str, raw: &str| {
        live_payload(
            "Gomerinho#EUW",
            time,
            vec![
                live_player("Gomerinho#EUW", "ORDER", "TOP", champ, raw),
                live_player(
                    "EnemyTop#EUW",
                    "CHAOS",
                    "TOP",
                    "Renekton",
                    "game_character_displayname_Renekton",
                ),
            ],
            Vec::new(),
        )
    };

    let mini_start = normalize_state(
        &mut connector,
        &tick(300.0, "Gnar", "game_character_displayname_Gnar"),
        Some(&db),
    )?;
    let mega_en = normalize_state(
        &mut connector,
        &tick(315.0, "Mega Gnar", "game_character_displayname_GnarBig"),
        Some(&db),
    )?;
    let mega_fr = normalize_state(
        &mut connector,
        &tick(325.0, "Méga Gnar", "game_character_displayname_GnarBig"),
        Some(&db),
    )?;
    let mini_end = normalize_state(
        &mut connector,
        &tick(340.0, "Gnar", "game_character_displayname_Gnar"),
        Some(&db),
    )?;

    let expected_build = recommended_item_ids(&mini_start, &db);
    assert_eq!(expected_build.0, 150);
    for state in [&mini_start, &mega_en, &mega_fr, &mini_end] {
        assert_eq!(state.active_champion, "Gnar");
        assert_eq!(recommended_item_ids(state, &db), expected_build);
    }

    let mut fresh = LiveClientConnector::new(Arc::new(NoopLocalApi), None);
    let mid_game_mega = normalize_state(
        &mut fresh,
        &tick(500.0, "Méga Gnar", "game_character_displayname_GnarBig"),
        Some(&db),
    )?;
    assert_eq!(mid_game_mega.active_champion, "Gnar");
    assert_eq!(recommended_item_ids(&mid_game_mega, &db), expected_build);
    Ok(())
}

#[test]
fn viego_possession_and_neeko_disguise_keep_locked_champions() -> Result<(), CoreError> {
    let db = transform_db();
    let mut connector = LiveClientConnector::new(Arc::new(NoopLocalApi), None);

    let base = normalize_state(
        &mut connector,
        &viego_tick(
            400.0,
            ("Viego", "game_character_displayname_Viego"),
            ("Neeko", "game_character_displayname_Neeko"),
            ("Gnar", "game_character_displayname_Gnar"),
        ),
        Some(&db),
    )?;
    let possessed = normalize_state(
        &mut connector,
        &viego_tick(
            410.0,
            ("Ahri", "game_character_displayname_Ahri"),
            ("SRU_ChaosMinionMelee", "SRU_ChaosMinionMelee"),
            ("Mega Gnar", "game_character_displayname_GnarBig"),
        ),
        Some(&db),
    )?;
    let reverted = normalize_state(
        &mut connector,
        &viego_tick(
            420.0,
            ("Viego", "game_character_displayname_Viego"),
            ("Ahri", "game_character_displayname_Ahri"),
            ("Gnar", "game_character_displayname_Gnar"),
        ),
        Some(&db),
    )?;

    let expected_build = recommended_item_ids(&base, &db);
    assert_eq!(expected_build.0, 234);
    for state in [&base, &possessed, &reverted] {
        assert_eq!(state.active_champion, "Viego");
        assert_eq!(recommended_item_ids(state, &db), expected_build);
        assert_eq!(state.players[1].champion, "Gnar");
        assert_eq!(state.players[3].champion, "Neeko");
    }
    Ok(())
}

#[test]
fn game_end_resets_locked_champions_for_next_match() -> Result<(), CoreError> {
    let db = transform_db();
    let mut connector = LiveClientConnector::new(Arc::new(NoopLocalApi), None);
    let viego = live_player(
        "Gomerinho#EUW",
        "ORDER",
        "JUNGLE",
        "Viego",
        "game_character_displayname_Viego",
    );
    let ahri = live_player(
        "Gomerinho#EUW",
        "ORDER",
        "MIDDLE",
        "Ahri",
        "game_character_displayname_Ahri",
    );

    let _ = normalize_state(
        &mut connector,
        &live_payload("Gomerinho#EUW", 400.0, vec![viego.clone()], Vec::new()),
        Some(&db),
    )?;
    let ended = connector.normalize(
        &live_payload(
            "Gomerinho#EUW",
            1200.0,
            vec![viego],
            vec![LiveEvent {
                event_name: String::from("GameEnd"),
                event_time: 1200.0,
                result: String::from("Win"),
                ..LiveEvent::default()
            }],
        ),
        Some(GameMode::RankedSolo),
        Some(&db),
    );
    assert_eq!(
        ended,
        LivePollResult::GameEnded {
            outcome: crate::memory::MatchOutcome::Win
        }
    );

    let next = normalize_state(
        &mut connector,
        &live_payload("Gomerinho#EUW", 60.0, vec![ahri], Vec::new()),
        Some(&db),
    )?;
    assert_eq!(next.active_champion, "Ahri");
    assert_eq!(recommended_item_ids(&next, &db).0, 103);
    Ok(())
}

const ALIAS_CASES: &[(&str, &str, &str)] = &[
    ("Mega Gnar", "game_character_displayname_GnarBig", "Gnar"),
    ("Méga Gnar", "game_character_displayname_GnarBig", "Gnar"),
    (
        "Kled & Skaarl",
        "game_character_displayname_KledRider",
        "Kled",
    ),
    ("Elise", "game_character_displayname_EliseSpider", "Elise"),
    (
        "Cougar Nidalee",
        "game_character_displayname_NidaleeCougar",
        "Nidalee",
    ),
    (
        "Dragon Shyvana",
        "game_character_displayname_ShyvanaDragon",
        "Shyvana",
    ),
    (
        "Shadow Assassin",
        "game_character_displayname_KaynAss",
        "Kayn",
    ),
    ("Rhaast", "game_character_displayname_KaynSlayer", "Kayn"),
    (
        "Assassin de l'ombre",
        "game_character_displayname_KaynAss",
        "Kayn",
    ),
    ("Œufnivia", "game_character_displayname_AniviaEgg", "Anivia"),
    ("Jayce", "game_character_displayname_JayceRanged", "Jayce"),
    ("Quinn", "game_character_displayname_QuinnValor", "Quinn"),
    ("Swain", "game_character_displayname_SwainDemon", "Swain"),
    (
        "Rek'Sai",
        "game_character_displayname_RekSaiBurrowed",
        "Rek'Sai",
    ),
    (
        "K'Sante",
        "game_character_displayname_KSanteAllOut",
        "K'Sante",
    ),
];

#[test]
fn known_transform_aliases_resolve_with_and_without_database() -> Result<(), CoreError> {
    let db = transform_db();
    for &(display, raw, expected) in ALIAS_CASES {
        assert_eq!(
            db.champion_by_name(display).map(|c| c.name.as_str()),
            Some(expected)
        );
        assert_eq!(
            db.champion_by_name(raw).map(|c| c.name.as_str()),
            Some(expected)
        );
        let mut offline_conn = LiveClientConnector::new(Arc::new(NoopLocalApi), None);
        let payload = live_payload(
            "Gomerinho#EUW",
            300.0,
            vec![live_player("Gomerinho#EUW", "ORDER", "TOP", display, raw)],
            Vec::new(),
        );
        let state = normalize_state(&mut offline_conn, &payload, None)?;
        assert_eq!(state.active_champion, expected);
    }
    Ok(())
}

fn champ_player(riot_id: &str, team: &str, name: &str) -> LivePlayer {
    live_player(
        riot_id,
        team,
        "MIDDLE",
        name,
        &format!("game_character_displayname_{name}"),
    )
}

fn run_with_hint(
    hint: &str,
    time: f64,
    players: Vec<LivePlayer>,
    db: &PatchDatabase,
) -> Result<String, CoreError> {
    let mut conn = LiveClientConnector::new(Arc::new(NoopLocalApi), None);
    conn.set_champ_select_champion(Some(String::from(hint)));
    let payload = live_payload("Gomerinho#EUW", time, players, Vec::new());
    Ok(normalize_state(&mut conn, &payload, Some(db))?.active_champion)
}

#[test]
fn champ_select_hint_protects_first_poll_without_blocking_last_second_trade()
-> Result<(), CoreError> {
    let db = transform_db();
    let offline_db = builtin_fallback_db();

    let viego_players = vec![
        champ_player("Gomerinho#EUW", "ORDER", "Ahri"),
        champ_player("EnemyMid#EUW", "CHAOS", "Ahri"),
    ];
    assert_eq!(run_with_hint("Viego", 520.0, viego_players, &db)?, "Viego");

    let minion = live_player(
        "Gomerinho#EUW",
        "ORDER",
        "MIDDLE",
        "SRU_OrderMinionMelee",
        "SRU_OrderMinionMelee",
    );
    assert_eq!(run_with_hint("Neeko", 180.0, vec![minion], &db)?, "Neeko");

    let traded = vec![
        champ_player("Gomerinho#EUW", "ORDER", "Syndra"),
        champ_player("AllySup#EUW", "ORDER", "Ahri"),
    ];
    assert_eq!(run_with_hint("Ahri", 15.0, traded, &db)?, "Syndra");

    let offline_trade = vec![champ_player("Gomerinho#EUW", "ORDER", "Darius")];
    assert_eq!(
        run_with_hint("Ahri", 15.0, offline_trade, &offline_db)?,
        "Darius"
    );
    Ok(())
}

#[test]
fn unknown_entity_on_first_tick_waits_for_real_champion_before_locking() -> Result<(), CoreError> {
    let db = transform_db();
    let mut conn = LiveClientConnector::new(Arc::new(NoopLocalApi), None);
    let tick = |time: f64, champ: &str, raw: &str| {
        live_payload(
            "Gomerinho#EUW",
            time,
            vec![live_player("Gomerinho#EUW", "ORDER", "MIDDLE", champ, raw)],
            Vec::new(),
        )
    };

    let disguised = normalize_state(
        &mut conn,
        &tick(180.0, "SRU_OrderMinionMelee", "SRU_OrderMinionMelee"),
        Some(&db),
    )?;
    assert_eq!(disguised.active_champion, "SRU_OrderMinionMelee");

    let revealed = normalize_state(
        &mut conn,
        &tick(185.0, "Neeko", "game_character_displayname_Neeko"),
        Some(&db),
    )?;
    let copied = normalize_state(
        &mut conn,
        &tick(200.0, "Ahri", "game_character_displayname_Ahri"),
        Some(&db),
    )?;
    assert_eq!(revealed.active_champion, "Neeko");
    assert_eq!(copied.active_champion, "Neeko");
    Ok(())
}

fn spike_tick(time: f64, enemy_level: u8, enemy_items: &[u32]) -> LiveAllGameData {
    let mut ally = live_player("Gomerinho#EUW", "ORDER", "MIDDLE", "Ahri", "Ahri");
    let mut enemy = live_player("Foe#EUW", "CHAOS", "MIDDLE", "Zed", "Zed");
    ally.level = enemy_level;
    enemy.level = enemy_level;
    for player in [&mut ally, &mut enemy] {
        player.items = enemy_items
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
    live_payload("Gomerinho#EUW", time, vec![ally, enemy], Vec::new())
}

fn spikes_at(
    conn: &mut LiveClientConnector,
    db: &PatchDatabase,
    tick: (f64, u8, &[u32]),
) -> Result<Vec<EnemySpike>, CoreError> {
    let payload = spike_tick(tick.0, tick.1, tick.2);
    let state = normalize_state(conn, &payload, Some(db))?;
    Ok(state.spike_alerts.into_iter().map(|a| a.spike).collect())
}

fn spike_effects(spikes: Vec<EnemySpike>) -> Vec<(Option<u32>, Option<EnemySpikeEffect>)> {
    spikes
        .into_iter()
        .map(|spike| match spike {
            EnemySpike::Level { level } => (Some(u32::from(level)), None),
            EnemySpike::Item {
                item_id, effect, ..
            } => (Some(item_id), Some(effect)),
        })
        .collect()
}

#[test]
fn enemy_spikes_alert_once_then_expire_and_ignore_allies() -> Result<(), CoreError> {
    let db = builtin_fallback_db();
    let mut conn = LiveClientConnector::new(Arc::new(NoopLocalApi), None);
    assert_eq!(spikes_at(&mut conn, &db, (100.0, 5, &[]))?.len(), 0);
    assert_eq!(
        spike_effects(spikes_at(&mut conn, &db, (101.0, 6, &[]))?),
        vec![(Some(6), None)]
    );
    assert_eq!(
        spike_effects(spikes_at(&mut conn, &db, (102.0, 6, &[3157]))?),
        vec![
            (Some(3157), Some(EnemySpikeEffect::Stasis)),
            (Some(6), None)
        ]
    );
    assert_eq!(spikes_at(&mut conn, &db, (105.0, 6, &[3157]))?.len(), 0);
    assert_eq!(spikes_at(&mut conn, &db, (106.0, 6, &[]))?.len(), 0);
    assert_eq!(spikes_at(&mut conn, &db, (107.0, 6, &[3157]))?.len(), 0);
    Ok(())
}

#[test]
fn enemy_item_spikes_distinguish_utility_from_plain_legendaries() -> Result<(), CoreError> {
    let db = builtin_fallback_db();
    let mut conn = LiveClientConnector::new(Arc::new(NoopLocalApi), None);
    assert_eq!(spikes_at(&mut conn, &db, (200.0, 9, &[]))?.len(), 0);
    assert_eq!(
        spike_effects(spikes_at(&mut conn, &db, (201.0, 9, &[3031]))?),
        vec![(Some(3031), Some(EnemySpikeEffect::Legendary))]
    );
    assert_eq!(
        spike_effects(spikes_at(&mut conn, &db, (205.0, 9, &[3031, 3123]))?),
        vec![(Some(3123), Some(EnemySpikeEffect::AntiHeal))]
    );
    assert_eq!(
        spike_effects(spikes_at(&mut conn, &db, (209.0, 9, &[3031, 3123, 3033]))?),
        vec![(Some(3033), Some(EnemySpikeEffect::Legendary))]
    );
    assert_eq!(
        spike_effects(spikes_at(
            &mut conn,
            &db,
            (213.0, 9, &[3031, 3123, 3033, 3140])
        )?),
        vec![(Some(3140), Some(EnemySpikeEffect::Cleanse))]
    );
    Ok(())
}

#[test]
fn enemy_spikes_restart_from_a_baseline_when_a_new_game_begins() -> Result<(), CoreError> {
    let db = builtin_fallback_db();
    let mut conn = LiveClientConnector::new(Arc::new(NoopLocalApi), None);
    let _ = spikes_at(&mut conn, &db, (500.0, 5, &[]))?;
    assert_eq!(spikes_at(&mut conn, &db, (501.0, 6, &[]))?.len(), 1);
    assert_eq!(spikes_at(&mut conn, &db, (10.0, 6, &[]))?.len(), 0);
    Ok(())
}

fn timer_events(events: &[(&str, f64, &str, &str)]) -> Vec<LiveEvent> {
    events
        .iter()
        .map(|&(name, time, killer, target)| {
            let mut event = LiveEvent {
                event_name: String::from(name),
                event_time: time,
                killer_name: String::from(killer),
                ..LiveEvent::default()
            };
            match name {
                "InhibKilled" => event.inhib_killed = String::from(target),
                "InhibRespawned" => event.inhib_respawned = String::from(target),
                _ => event.dragon_type = String::from(target),
            }
            event
        })
        .collect()
}

fn timers_at(
    time: f64,
    events: &[(&str, f64, &str, &str)],
) -> Result<Vec<(ActiveTimerKind, String, bool, u32)>, CoreError> {
    let players = vec![
        live_player("Gomerinho#EUW", "ORDER", "MIDDLE", "Ahri", "Ahri"),
        live_player("Foe#EUW", "CHAOS", "MIDDLE", "Zed", "Zed"),
    ];
    let payload = live_payload("Gomerinho#EUW", time, players, timer_events(events));
    let mut conn = LiveClientConnector::new(Arc::new(NoopLocalApi), None);
    Ok(normalize_state(&mut conn, &payload, None)?
        .active_timers
        .into_iter()
        .map(|t| (t.kind, t.label, t.favors_ally, t.seconds_remaining))
        .collect())
}

#[test]
fn inhibitor_timers_track_respawn_and_owner_side() -> Result<(), CoreError> {
    let kills = [
        ("InhibKilled", 400.0, "Gomerinho#EUW", "Barracks_T2_L1"),
        ("InhibKilled", 450.0, "Foe#EUW", "Barracks_T1_C1"),
        ("InhibKilled", 460.0, "Foe#EUW", "Barracks_T9_R1"),
    ];
    assert_eq!(
        timers_at(500.0, &kills)?,
        vec![
            (
                ActiveTimerKind::Inhibitor,
                String::from("Inhib top"),
                true,
                200
            ),
            (
                ActiveTimerKind::Inhibitor,
                String::from("Inhib mid"),
                false,
                250
            ),
            (
                ActiveTimerKind::Inhibitor,
                String::from("Inhib bot"),
                false,
                260
            ),
        ]
    );
    let mut with_respawn = kills.to_vec();
    with_respawn.push(("InhibRespawned", 480.0, "", "Barracks_T2_L1"));
    assert_eq!(timers_at(500.0, &with_respawn)?.len(), 2);
    assert_eq!(timers_at(701.0, &kills)?.len(), 2);
    assert_eq!(timers_at(761.0, &kills)?.len(), 0);
    Ok(())
}

#[test]
fn baron_and_elder_buffs_count_down_for_the_killing_team() -> Result<(), CoreError> {
    let kills = [
        ("BaronKill", 1300.0, "Foe#EUW", ""),
        ("DragonKill", 1400.0, "Gomerinho#EUW", "Elder"),
    ];
    assert_eq!(
        timers_at(1450.0, &kills)?,
        vec![
            (ActiveTimerKind::Baron, String::from("Baron"), false, 30),
            (
                ActiveTimerKind::Elder,
                String::from("Dragon ancestral"),
                true,
                100
            ),
        ]
    );
    assert_eq!(timers_at(1551.0, &kills)?.len(), 0);
    let unknown = [("BaronKill", 1300.0, "Minion", "")];
    assert_eq!(timers_at(1350.0, &unknown)?.len(), 0);
    Ok(())
}

#[test]
fn skill_ranks_need_all_four_abilities_in_the_live_payload() -> Result<(), CoreError> {
    let payload = |abilities: &str| {
        format!(
            r#"{{"activePlayer":{{"abilities":{abilities},"level":4,"riotId":"A#1"}},
            "allPlayers":[{{"championName":"Ahri","team":"ORDER","riotId":"A#1"}}],
            "events":{{"Events":[]}},"gameData":{{"gameMode":"CLASSIC","gameTime":120.0,"mapNumber":11}}}}"#
        )
    };
    let ranks_of = |abilities: &str| -> Result<Option<SkillRanks>, CoreError> {
        let raw = serde_json::from_str::<LiveAllGameData>(&payload(abilities))
            .map_err(|_| CoreError::OfflineCacheUnavailable)?;
        let mut conn = LiveClientConnector::new(Arc::new(NoopLocalApi), None);
        Ok(normalize_state(&mut conn, &raw, None)?.skill_ranks)
    };
    let full = r#"{"Passive":{"id":"p"},"Q":{"abilityLevel":2},"W":{"abilityLevel":1},"E":{"abilityLevel":1},"R":{"abilityLevel":0}}"#;
    assert_eq!(
        ranks_of(full)?,
        Some(SkillRanks {
            q: 2,
            w: 1,
            e: 1,
            r: 0
        })
    );
    assert_eq!(ranks_of("{}")?, None);
    Ok(())
}

#[test]
fn events_feed_the_timeline_with_resolved_sides_only() -> Result<(), CoreError> {
    let db = transform_db();
    let mut connector = LiveClientConnector::new(Arc::new(NoopLocalApi), None);
    let players = vec![
        live_player("Gomerinho#EUW", "ORDER", "MIDDLE", "Ahri", "Ahri"),
        live_player("Rival#EUW", "CHAOS", "MIDDLE", "Zed", "Zed"),
    ];
    let event = |name: &str, time: f64, killer: &str, victim: &str| LiveEvent {
        event_name: String::from(name),
        event_time: time,
        killer_name: String::from(killer),
        victim_name: String::from(victim),
        dragon_type: String::from("Fire"),
        ..LiveEvent::default()
    };
    let events = vec![
        event("DragonKill", 400.0, "Gomerinho#EUW", ""),
        event("ChampionKill", 450.0, "Rival#EUW", "Gomerinho#EUW"),
        event("ChampionKill", 460.0, "Inconnu", "Rival#EUW"),
        event("BaronKill", 1300.0, "Inconnu", ""),
    ];
    let state = expect_active(connector.normalize(
        &live_payload("Gomerinho#EUW", 1400.0, players, events),
        Some(GameMode::RankedSolo),
        Some(&db),
    ))?;
    let summary: Vec<(u32, TimelineEventKind, &str, bool)> = state
        .timeline
        .iter()
        .map(|e| (e.sec, e.kind, e.label.as_str(), e.ally))
        .collect();
    assert_eq!(
        summary,
        vec![
            (400, TimelineEventKind::Objective, "Dragon infernal", true),
            (450, TimelineEventKind::Kill, "Ahri", false),
            (460, TimelineEventKind::Kill, "Zed", true),
        ]
    );
    Ok(())
}

fn stats_state(stats: LiveChampionStats) -> Result<InGameState, CoreError> {
    let mut conn = LiveClientConnector::new(Arc::new(NoopLocalApi), None);
    let mut payload = viego_tick(
        120.0,
        ("Viego", "game_character_displayname_Viego"),
        ("Neeko", "game_character_displayname_Neeko"),
        ("Gnar", "game_character_displayname_Gnar"),
    );
    payload.active_player.champion_stats = stats;
    normalize_state(&mut conn, &payload, None)
}

#[test]
fn champion_stats_convert_remaining_fraction_penetration() -> Result<(), CoreError> {
    let snapshot = stats_state(LiveChampionStats {
        max_health: 2400.0,
        attack_damage: 210.0,
        crit_damage: 175.0,
        armor_penetration_percent: 0.65,
        bonus_armor_penetration_percent: 0.8,
        magic_penetration_percent: 0.9,
        physical_lethality: 18.0,
        ..LiveChampionStats::default()
    })?;
    let stats = snapshot
        .champion_stats
        .ok_or(CoreError::OfflineCacheUnavailable)?;
    assert!((stats.armor_pen_pct - 0.48).abs() < 1e-4);
    assert!((stats.magic_pen_pct - 0.10).abs() < 1e-4);
    assert!((stats.crit_damage - 1.75).abs() < 1e-4);
    assert!((stats.lethality - 18.0).abs() < 1e-4);
    Ok(())
}

#[test]
fn champion_stats_missing_penetration_means_none_and_crit_damage_defaults() -> Result<(), CoreError>
{
    let snapshot = stats_state(LiveChampionStats {
        max_health: 1800.0,
        attack_damage: 90.0,
        ..LiveChampionStats::default()
    })?;
    let stats = snapshot
        .champion_stats
        .ok_or(CoreError::OfflineCacheUnavailable)?;
    assert!(stats.armor_pen_pct.abs() < 1e-6);
    assert!(stats.magic_pen_pct.abs() < 1e-6);
    assert!((stats.crit_damage - 1.75).abs() < 1e-4);
    Ok(())
}

#[test]
fn champion_stats_absent_without_attack_damage() -> Result<(), CoreError> {
    let snapshot = stats_state(LiveChampionStats {
        max_health: 1800.0,
        ..LiveChampionStats::default()
    })?;
    assert!(snapshot.champion_stats.is_none());
    Ok(())
}
