use std::sync::Arc;

use crate::config::EloBracket;
use crate::data::builtin::builtin_fallback_db;
use crate::data::types::{
    AramBalanceModifiers, ChampionArchetype, ChampionProfile, DamageProfile, PatchDatabase,
    ScalingCurve,
};
use crate::engine::{evaluate_match, meta_query_for_match};
use crate::error::CoreError;
use crate::http::{BoxFuture, LocalApiClient, LocalRequest, LocalResponse};
use crate::live_client::types::{
    LiveActivePlayer, LiveAllGameData, LiveChampionStats, LiveEvent, LiveEventsEnvelope,
    LiveGameData, LivePlayer,
};
use crate::live_client::{LiveClientConnector, LivePollResult};
use crate::meta::fallback::{NoopLcuRuneProvider, build_fallback_meta};
use crate::state::{GameMode, InGameState};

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
        LivePollResult::Inactive | LivePollResult::GameEnded => {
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
                ..LiveEvent::default()
            }],
        ),
        Some(GameMode::RankedSolo),
        Some(&db),
    );
    assert_eq!(ended, LivePollResult::GameEnded);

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
