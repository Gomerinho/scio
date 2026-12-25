use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use crate::data::types::PatchDatabase;
use crate::error::CoreError;
use crate::http::LocalApiClient;
use crate::lcu::item_sets::LcuItemSetPayload;
use crate::lcu::lobby::Lobby;
use crate::lcu::records::PersonalRecord;
use crate::lcu::{LcuClient, LcuPollResult, collect_valid_perks};
use crate::live_client::{LiveClientConnector, LivePollResult};
use crate::memory::{EogStats, HistoryGame, MatchOutcome, PostGame};
use crate::meta::types::RunePageRecommendation;
use crate::state::{
    AppPhase, AppSnapshot, ChampSelectState, GameMode, ImportedRunes, MockScenarioId, StateMachine,
};

const IN_GAME_MISS_GRACE_TICKS: u8 = 2;

#[derive(Debug, Clone)]
struct ImportedItemSet {
    champion_id: u32,
    title: String,
    page_id: Option<String>,
}

#[derive(Debug)]
pub struct LiveConnectorCoordinator {
    lcu: LcuClient,
    live: LiveClientConnector,
    last_lcu_mode: Option<GameMode>,
    in_game_miss_streak: u8,
    live_outcome: MatchOutcome,
    imported_rune_key: Option<ImportedRunes>,
    imported_item_set_key: Option<ImportedItemSet>,
}

impl LiveConnectorCoordinator {
    #[must_use]
    pub fn new(
        http: Arc<dyn LocalApiClient>,
        override_lockfile: Option<PathBuf>,
        live_base_url: Option<String>,
    ) -> Self {
        Self {
            lcu: LcuClient::new(Arc::clone(&http), override_lockfile),
            live: LiveClientConnector::new(http, live_base_url),
            last_lcu_mode: None,
            in_game_miss_streak: 0,
            live_outcome: MatchOutcome::Unknown,
            imported_rune_key: None,
            imported_item_set_key: None,
        }
    }

    pub fn set_override_lockfile(&mut self, path: Option<PathBuf>) {
        self.lcu.set_override_lockfile(path);
    }

    #[must_use]
    pub fn detected_client_patch(&self) -> Option<&str> {
        self.lcu.detected_client_patch()
    }

    #[must_use]
    pub const fn live_outcome(&self) -> MatchOutcome {
        self.live_outcome
    }

    pub async fn post_game(&mut self) -> PostGame {
        self.lcu.post_game().await
    }

    pub async fn match_history(&mut self) -> Result<Vec<HistoryGame>, CoreError> {
        self.lcu.match_history().await
    }

    pub async fn finished_game(&mut self, game_id: i64) -> Result<Option<EogStats>, CoreError> {
        self.lcu.finished_game(game_id).await
    }

    #[must_use]
    pub fn lcu_reader(&self) -> LcuClient {
        self.lcu.clone()
    }

    pub fn keep_lobby(&mut self, lobby: &Lobby) {
        self.lcu.keep_lobby(lobby);
    }

    pub fn reset(&mut self) {
        self.live_outcome = MatchOutcome::Unknown;
        self.last_lcu_mode = None;
        self.in_game_miss_streak = 0;
        self.imported_rune_key = None;
        self.imported_item_set_key = None;
        self.live.reset_session();
    }

    pub async fn poll_next(
        &mut self,
        current: &AppSnapshot,
        db: Option<&PatchDatabase>,
    ) -> AppSnapshot {
        self.poll_next_with_live(current, db, true).await
    }

    pub async fn poll_next_with_live(
        &mut self,
        current: &AppSnapshot,
        db: Option<&PatchDatabase>,
        probe_live: bool,
    ) -> AppSnapshot {
        if probe_live && let Some(snapshot) = self.try_poll_live(current, db).await {
            return snapshot;
        }
        let lcu = self.lcu.poll(db).await;
        if !probe_live
            && matches!(lcu, LcuPollResult::InProgress { .. })
            && let Some(snapshot) = self.try_poll_live(current, db).await
        {
            return snapshot;
        }
        self.apply_lcu_result(lcu)
    }

    async fn try_poll_live(
        &mut self,
        current: &AppSnapshot,
        db: Option<&PatchDatabase>,
    ) -> Option<AppSnapshot> {
        match self.live.poll(self.last_lcu_mode, db).await {
            LivePollResult::Active { game_mode, state } => {
                self.in_game_miss_streak = 0;
                self.live_outcome = MatchOutcome::Unknown;
                self.imported_rune_key = None;
                self.imported_item_set_key = None;
                let note = state
                    .events_summary
                    .last_event
                    .clone()
                    .or_else(|| Some(format!("En partie • {}", state.active_champion)));
                Some(AppSnapshot {
                    phase: AppPhase::InGame,
                    game_mode: Some(game_mode),
                    active_scenario: MockScenarioId::Idle,
                    is_mock: false,
                    champ_select: None,
                    in_game: Some(*state),
                    last_event_note: note,
                })
            }
            LivePollResult::GameEnded { outcome } => {
                self.in_game_miss_streak = 0;
                self.live_outcome = outcome;
                self.live.reset_session();
                None
            }
            LivePollResult::Inactive => {
                if current.phase == AppPhase::InGame && !current.is_mock {
                    self.in_game_miss_streak = self.in_game_miss_streak.saturating_add(1);
                    if self.in_game_miss_streak < IN_GAME_MISS_GRACE_TICKS {
                        return Some(current.clone());
                    }
                    self.in_game_miss_streak = 0;
                    self.live.reset_session();
                }
                None
            }
        }
    }

    fn apply_lcu_result(&mut self, result: LcuPollResult) -> AppSnapshot {
        match result {
            LcuPollResult::Disconnected => {
                self.last_lcu_mode = None;
                self.imported_rune_key = None;
                self.imported_item_set_key = None;
                self.live.set_champ_select_champion(None);
                live_idle_snapshot()
            }
            LcuPollResult::Client {
                game_mode,
                raw_phase,
            } => {
                self.last_lcu_mode = game_mode;
                self.imported_rune_key = None;
                self.imported_item_set_key = None;
                self.live.set_champ_select_champion(None);
                client_snapshot(game_mode, format_client_phase_note(&raw_phase))
            }
            LcuPollResult::InProgress { game_mode } => {
                self.last_lcu_mode = game_mode.or(self.last_lcu_mode);
                client_snapshot(
                    self.last_lcu_mode,
                    String::from("Chargement de la partie en cours..."),
                )
            }
            LcuPollResult::ChampSelect { game_mode, state } => {
                self.last_lcu_mode = Some(game_mode);
                self.live
                    .set_champ_select_champion(extract_champ_select_champion(&state));
                self.champ_select_snapshot(game_mode, *state)
            }
        }
    }

    fn champ_select_snapshot(
        &self,
        game_mode: GameMode,
        mut state: ChampSelectState,
    ) -> AppSnapshot {
        if let Some(imported) = &self.imported_rune_key {
            if imported.champion_id == state.local_champion_id
                && imported.opponent_id == state.detected_opponent_id
            {
                state.runes_imported = true;
                state.rune_page_name.clone_from(&imported.page_name);
            }
            state.imported_runes = Some(imported.clone());
        }
        if let Some(imported) = &self.imported_item_set_key
            && imported.champion_id == state.local_champion_id
        {
            state.item_set_imported = true;
            state.item_set_name.clone_from(&imported.title);
            state.item_set_page_id.clone_from(&imported.page_id);
        }
        let note = format!(
            "Champ Select • {} vs {}",
            state.local_champion, state.detected_opponent
        );
        AppSnapshot {
            phase: AppPhase::ChampSelect,
            game_mode: Some(game_mode),
            active_scenario: MockScenarioId::Idle,
            is_mock: false,
            champ_select: Some(state),
            in_game: None,
            last_event_note: Some(note),
        }
    }

    pub async fn import_runes(
        &mut self,
        page: &RunePageRecommendation,
        current_cs: Option<&ChampSelectState>,
    ) -> Result<String, CoreError> {
        let imported_name = self.lcu.import_runes(page).await?;
        self.imported_rune_key = current_cs.map(|cs| ImportedRunes {
            champion_id: cs.local_champion_id,
            opponent_id: cs.detected_opponent_id,
            page_name: imported_name.clone(),
            perk_ids: collect_valid_perks(page).unwrap_or_default(),
        });
        Ok(imported_name)
    }

    pub async fn import_summoner_spells(&mut self, spells: [u32; 2]) -> Result<(), CoreError> {
        self.lcu.import_summoner_spells(spells).await
    }

    pub async fn personal_records(&mut self) -> Result<BTreeMap<u32, PersonalRecord>, CoreError> {
        self.lcu.personal_records().await
    }

    pub fn forget_item_set_import(&mut self) {
        self.imported_item_set_key = None;
    }

    pub async fn import_item_sets(
        &mut self,
        item_sets: &[LcuItemSetPayload],
        page_id: Option<&str>,
        current_cs: Option<&ChampSelectState>,
    ) -> Result<String, CoreError> {
        let title = self.lcu.import_item_sets(item_sets).await?;
        self.imported_item_set_key = current_cs.map(|cs| ImportedItemSet {
            champion_id: cs.local_champion_id,
            title: title.clone(),
            page_id: page_id.map(str::to_owned),
        });
        Ok(title)
    }
}

fn extract_champ_select_champion(state: &ChampSelectState) -> Option<String> {
    let name = state.local_champion.trim();
    (state.local_champion_id > 0
        && !name.is_empty()
        && name != "En attente"
        && !name.starts_with("Champion #"))
    .then(|| name.to_owned())
}

const fn client_snapshot(game_mode: Option<GameMode>, note: String) -> AppSnapshot {
    AppSnapshot {
        phase: AppPhase::Client,
        game_mode,
        active_scenario: MockScenarioId::Idle,
        is_mock: false,
        champ_select: None,
        in_game: None,
        last_event_note: Some(note),
    }
}

#[must_use]
pub fn live_idle_snapshot() -> AppSnapshot {
    AppSnapshot {
        is_mock: false,
        ..AppSnapshot::default()
    }
}

pub fn apply_live_snapshot(
    machine: &mut StateMachine,
    next: AppSnapshot,
) -> Result<bool, CoreError> {
    if *machine.snapshot() == next {
        return Ok(false);
    }
    if !StateMachine::can_transition(machine.snapshot().phase, next.phase) {
        let bridge = client_snapshot(
            next.game_mode,
            String::from("Retour au client League of Legends"),
        );
        let _ = machine.transition_to(bridge)?;
    }
    let _ = machine.transition_to(next)?;
    Ok(true)
}

fn format_client_phase_note(raw_phase: &str) -> String {
    match raw_phase {
        "Lobby" => String::from("En salon"),
        "Matchmaking" => String::from("Recherche de partie"),
        "ReadyCheck" => String::from("Partie trouvée"),
        "WaitingForStats" | "PreEndOfGame" | "EndOfGame" => String::from("Écran de fin de partie"),
        _ => String::from("Connecté"),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use crate::config::EloBracket;
    use crate::connector::{LiveConnectorCoordinator, apply_live_snapshot};
    use crate::data::builtin::builtin_fallback_db;
    use crate::data::types::PatchDatabase;
    use crate::error::CoreError;
    use crate::http::FakeLocalApi;
    use crate::lcu::item_sets::{ItemSetBuildInput, build_scio_item_sets};
    use crate::lcu::lobby::{Grouping, Party};
    use crate::lcu::profile::Tier;
    use crate::memory::MatchOutcome;
    use crate::meta::fallback::build_fallback_meta;
    use crate::meta::types::{LaneRole, MetaQuery, RunePageRecommendation};
    use crate::state::{
        AppPhase, AppSnapshot, ChampSelectState, GameMode, InGameState, StateMachine,
    };

    const LIVE_URL: &str = "https://127.0.0.1:2999/liveclientdata/allgamedata";
    const LIVE_BASE: &str = "https://127.0.0.1:2999";
    const EPIC_EVENTS: &str = concat!(
        r#"{"EventID":1,"EventName":"DragonKill","EventTime":320.0,"KillerName":"Gomerinho","DragonType":"Fire","Stolen":"False"},"#,
        r#"{"EventID":2,"EventName":"DragonKill","EventTime":640.0,"KillerName":"Gomerinho","DragonType":"Water","Stolen":"False"},"#,
        r#"{"EventID":3,"EventName":"DragonKill","EventTime":960.0,"KillerName":"Gomerinho","DragonType":"Fire","Stolen":"False"},"#,
        r#"{"EventID":4,"EventName":"DragonKill","EventTime":1280.0,"KillerName":"Gomerinho","DragonType":"Fire","Stolen":"True"},"#,
        r#"{"EventID":5,"EventName":"HordeKill","EventTime":400.0,"KillerName":"Gomerinho"},"#,
        r#"{"EventID":6,"EventName":"HordeKill","EventTime":405.0,"KillerName":"Gomerinho"},"#,
        r#"{"EventID":7,"EventName":"HordeKill","EventTime":410.0,"KillerName":"Gomerinho"},"#,
        r#"{"EventID":8,"EventName":"HeraldKill","EventTime":940.0,"KillerName":"Gomerinho"},"#,
        r#"{"EventID":10,"EventName":"BaronKill","EventTime":1320.0,"KillerName":"Gomerinho","Stolen":"False"},"#,
        r#"{"EventID":11,"EventName":"ChampionKill","EventTime":500.0,"KillerName":"Gomerinho","VictimName":"EnemyMid"},"#,
        r#"{"EventID":12,"EventName":"TurretKilled","EventTime":800.0,"KillerName":"Minion_T200","TurretKilled":"Turret_T1_C_05_A"}"#
    );

    fn mini_db() -> PatchDatabase {
        let mut db = builtin_fallback_db();
        db.patch = String::from("16.23.1");
        db.complete = true;
        db
    }

    fn sample_runes() -> RunePageRecommendation {
        RunePageRecommendation {
            name: String::from("Ahri vs Syndra"),
            primary_style_id: 8100,
            sub_style_id: 8200,
            selected_perk_ids: vec![8112, 8139, 8138, 8106, 8226, 8210],
            stat_shard_ids: vec![5005, 5008, 5001],
            win_rate: 0.53,
            pick_rate: 0.42,
            games: 1200,
            score: 0.60,
            matchup_specific: true,
        }
    }

    fn live_json(time: f64, gold: f64, hp: f64, mode: &str, ev: &str) -> String {
        let map = if mode == "CLASSIC" { 11 } else { 12 };
        let players = concat!(
            r#"[{"championName":"Ahri","rawChampionName":"game_character_displayname_Ahri","team":"CHAOS","position":"MIDDLE","level":11,"isDead":false,"respawnTimer":0.0,"riotId":"Gomerinho#EUW","riotIdGameName":"Gomerinho","summonerName":"Gomerinho#EUW","scores":{"kills":4,"deaths":1,"assists":3,"creepScore":132},"items":[{"itemID":3118,"displayName":"Malignance","count":1,"price":2700,"slot":0},{"itemID":3340,"displayName":"Ward","count":1,"price":0,"slot":6}],"runes":{"keystone":{"displayName":"Électrocution","rawDisplayName":"p8112"},"secondaryRuneTree":{"displayName":"Inspiration","rawDisplayName":"s8300"}},"summonerSpells":{"summonerSpellOne":{"displayName":"Saut éclair","rawDisplayName":"F"},"summonerSpellTwo":{"displayName":"Embrasement","rawDisplayName":"I"}}},"#,
            r#"{"championName":"Syndra","rawChampionName":"game_character_displayname_Syndra","team":"ORDER","position":"MIDDLE","level":10,"isDead":false,"respawnTimer":0.0,"riotId":"EnemyMid#EUW","riotIdGameName":"EnemyMid","summonerName":"EnemyMid#EUW","scores":{"kills":2,"deaths":3,"assists":1,"creepScore":110},"items":[{"itemID":6655,"displayName":"Luden","count":1,"price":2850,"slot":0}],"runes":{"keystone":{"displayName":"Comète","rawDisplayName":"p8229"},"secondaryRuneTree":{"displayName":"Inspiration","rawDisplayName":"s8300"}},"summonerSpells":{"summonerSpellOne":{"displayName":"Saut éclair","rawDisplayName":"F"},"summonerSpellTwo":{"displayName":"Téléportation","rawDisplayName":"T"}}}]"#
        );
        format!(
            r#"{{"activePlayer":{{"championStats":{{"currentHealth":{hp},"maxHealth":1000.0}},"currentGold":{gold},"level":11,"riotId":"Gomerinho#EUW","riotIdGameName":"Gomerinho","summonerName":"Gomerinho#EUW"}},"allPlayers":{players},"events":{{"Events":[{ev}]}},"gameData":{{"gameMode":"{mode}","gameTime":{time},"mapName":"Map{map}","mapNumber":{map},"mapTerrain":"Infernal"}}}}"#
        )
    }

    fn set_live(api: &FakeLocalApi, stats: (f64, f64, f64), mode: &str, ev: &str) {
        api.set(
            "GET",
            LIVE_URL,
            200,
            &live_json(stats.0, stats.1, stats.2, mode, ev),
        );
    }

    fn mk_live() -> (Arc<FakeLocalApi>, LiveConnectorCoordinator) {
        let api = Arc::new(FakeLocalApi::default());
        let coord = LiveConnectorCoordinator::new(
            Arc::<FakeLocalApi>::clone(&api),
            None,
            Some(String::from(LIVE_BASE)),
        );
        (api, coord)
    }

    fn mk_lcu(
        port: u16,
        pw: &str,
        live: bool,
    ) -> Result<
        (
            tempfile::TempDir,
            Arc<FakeLocalApi>,
            LiveConnectorCoordinator,
        ),
        CoreError,
    > {
        let dir = tempfile::tempdir()?;
        let lock = dir.path().join("lockfile");
        std::fs::write(&lock, format!("LeagueClient:99:{port}:{pw}:https"))?;
        let api = Arc::new(FakeLocalApi::default());
        let coord = LiveConnectorCoordinator::new(
            Arc::<FakeLocalApi>::clone(&api),
            Some(lock),
            live.then(|| String::from(LIVE_BASE)),
        );
        Ok((dir, api, coord))
    }

    fn seed_cs(api: &FakeLocalApi, port: u16, qid: i64) {
        let b = format!("https://127.0.0.1:{port}");
        api.set(
            "GET",
            &format!("{b}/lol-gameflow/v1/gameflow-phase"),
            200,
            r#""ChampSelect""#,
        );
        api.set(
            "GET",
            &format!("{b}/lol-gameflow/v1/session"),
            200,
            &format!(r#"{{"gameData":{{"queue":{{"id":{qid},"gameMode":"CLASSIC"}}}}}}"#),
        );
        api.set("GET", &format!("{b}/lol-champ-select/v1/session"), 200, r#"{"localPlayerCellId":2,"myTeam":[{"cellId":2,"championId":0,"championPickIntent":103,"assignedPosition":"middle"}],"theirTeam":[{"cellId":7,"championId":134,"assignedPosition":"middle"}],"actions":[[{"type":"ban","actorCellId":7,"championId":238,"completed":true,"isInProgress":false}]]}"#);
    }

    fn seed_lobby(api: &FakeLocalApi, port: u16, qid: i64) {
        let b = format!("https://127.0.0.1:{port}");
        api.set(
            "GET",
            &format!("{b}/lol-gameflow/v1/gameflow-phase"),
            200,
            r#""Lobby""#,
        );
        api.set(
            "GET",
            &format!("{b}/lol-patch/v1/game-version"),
            200,
            r#""16.24.714.2312""#,
        );
        api.set(
            "GET",
            &format!("{b}/lol-gameflow/v1/session"),
            200,
            &format!(r#"{{"gameData":{{"queue":{{"id":{qid},"gameMode":"CLASSIC"}}}}}}"#),
        );
    }

    fn seed_runes(api: &FakeLocalApi, port: u16) {
        let b = format!("https://127.0.0.1:{port}");
        api.set("GET", &format!("{b}/lol-perks/v1/pages"), 200, r#"[{"id":10,"name":"Perso","current":false,"isDeletable":true,"isEditable":true},{"id":22,"name":"Scio • Old","current":true,"isDeletable":true,"isEditable":true}]"#);
        api.set("PUT", &format!("{b}/lol-perks/v1/pages/22"), 200, "{}");
    }

    async fn step(
        coord: &mut LiveConnectorCoordinator,
        sm: &mut StateMachine,
        db: &PatchDatabase,
    ) -> Result<AppSnapshot, CoreError> {
        let next = coord.poll_next(sm.snapshot(), Some(db)).await;
        let _ = apply_live_snapshot(sm, next.clone())?;
        Ok(next)
    }

    fn ig_of(snap: &AppSnapshot) -> Result<&InGameState, CoreError> {
        snap.in_game
            .as_ref()
            .ok_or(CoreError::OfflineCacheUnavailable)
    }

    fn cs_of(snap: &AppSnapshot) -> Result<&ChampSelectState, CoreError> {
        snap.champ_select
            .as_ref()
            .ok_or(CoreError::OfflineCacheUnavailable)
    }

    #[tokio::test]
    async fn full_lifecycle_transitions_and_lcu_reconnect_work() -> Result<(), CoreError> {
        let dir = tempfile::tempdir()?;
        let lock = dir.path().join("lockfile");
        let api = Arc::new(FakeLocalApi::default());
        let db = mini_db();
        let mut coord = LiveConnectorCoordinator::new(
            Arc::<FakeLocalApi>::clone(&api),
            Some(lock.clone()),
            Some(String::from(LIVE_BASE)),
        );
        let mut sm = StateMachine::default();
        assert_eq!(step(&mut coord, &mut sm, &db).await?.phase, AppPhase::Idle);

        std::fs::write(&lock, "LeagueClient:100:50001:passA:https")?;
        seed_lobby(&api, 50001, 420);
        let cli = step(&mut coord, &mut sm, &db).await?;
        assert_eq!(
            (cli.phase, cli.game_mode, coord.detected_client_patch()),
            (
                AppPhase::Client,
                Some(GameMode::RankedSolo),
                Some("16.24.714.2312")
            )
        );

        std::fs::write(&lock, "LeagueClient:200:50002:passB:https")?;
        seed_cs(&api, 50002, 420);
        let cs = cs_of(&step(&mut coord, &mut sm, &db).await?)?.clone();
        assert_eq!(
            (
                cs.local_champion.as_str(),
                cs.assigned_role.as_str(),
                cs.detected_opponent.as_str(),
                cs.detected_opponent_id
            ),
            ("Ahri", "MID", "Syndra", Some(134))
        );
        assert_eq!(cs.bans, ["Zed"]);

        set_live(&api, (700.0, 1450.0, 900.0), "CLASSIC", "");
        let ig_s = step(&mut coord, &mut sm, &db).await?;
        let ig = ig_of(&ig_s)?;
        assert_eq!(
            (
                ig_s.phase,
                ig_s.game_mode,
                ig.current_gold,
                ig.free_item_slots,
                ig.team_gold_diff
            ),
            (AppPhase::InGame, Some(GameMode::RankedSolo), 1450, 5, -150)
        );

        set_live(
            &api,
            (1800.0, 500.0, 1000.0),
            "CLASSIC",
            r#"{"EventID":9,"EventName":"GameEnd","EventTime":1800.0}"#,
        );
        std::fs::remove_file(&lock)?;
        assert_eq!(step(&mut coord, &mut sm, &db).await?.phase, AppPhase::Idle);
        Ok(())
    }

    #[tokio::test]
    async fn rune_import_replaces_scio_page_and_tracks_champion_change() -> Result<(), CoreError> {
        let (_dir, api, mut coord) = mk_lcu(51111, "secret", false)?;
        seed_cs(&api, 51111, 2400);
        seed_runes(&api, 51111);
        let db = mini_db();
        let before = coord
            .poll_next(StateMachine::default().snapshot(), Some(&db))
            .await;
        assert_eq!(before.game_mode, Some(GameMode::AramMayhem));
        assert_eq!(
            coord
                .import_runes(&sample_runes(), before.champ_select.as_ref())
                .await?,
            "Scio • Ahri vs Syndra"
        );
        let after = coord.poll_next(&before, Some(&db)).await;
        assert!(cs_of(&after)?.runes_imported);

        let calls = api.calls();
        assert!(
            !calls
                .iter()
                .any(|c| c.method == "DELETE" || c.method == "POST")
        );
        let put = calls
            .iter()
            .find(|c| c.method == "PUT" && c.url.ends_with("/lol-perks/v1/pages/22"))
            .ok_or(CoreError::OfflineCacheUnavailable)?;
        assert_eq!(
            put.auth,
            Some((String::from("riot"), String::from("secret")))
        );
        assert!(put.body.as_deref().is_some_and(|b| {
            b.contains("[8112,8139,8138,8106,8226,8210,5005,5008,5001]")
                && b.contains(r#""id":22"#)
                && b.contains(r#""isTemporary":false"#)
        }));

        let invalid = RunePageRecommendation {
            selected_perk_ids: vec![8112],
            stat_shard_ids: Vec::new(),
            ..sample_runes()
        };
        assert!(matches!(
            coord.import_runes(&invalid, None).await,
            Err(CoreError::InvalidRunePage { .. })
        ));

        api.set("GET", "https://127.0.0.1:51111/lol-champ-select/v1/session", 200, r#"{"localPlayerCellId":2,"myTeam":[{"cellId":2,"championId":234,"assignedPosition":"middle"}],"theirTeam":[{"cellId":7,"championId":134,"assignedPosition":"middle"}],"actions":[]}"#);
        let swapped = coord.poll_next(&after, Some(&db)).await;
        let cs = cs_of(&swapped)?;
        let imp = cs
            .imported_runes
            .as_ref()
            .ok_or(CoreError::OfflineCacheUnavailable)?;
        assert!(!cs.runes_imported && imp.champion_id == 103 && imp.perk_ids.len() == 9);
        Ok(())
    }

    #[tokio::test]
    async fn rune_import_creates_temporary_page_and_leaves_player_pages_alone()
    -> Result<(), CoreError> {
        let (_dir, api, mut coord) = mk_lcu(52222, "sec", false)?;
        let base = "https://127.0.0.1:52222";
        api.set("GET", &format!("{base}/lol-perks/v1/pages"), 200, r#"[{"id":1,"name":"Preset","current":false,"isDeletable":false,"isEditable":false},{"id":10,"name":"Scion perso","current":true,"isDeletable":true,"isEditable":true}]"#);
        api.set("POST", &format!("{base}/lol-perks/v1/pages"), 200, "{}");
        let _ = coord.import_runes(&sample_runes(), None).await?;
        let writes: Vec<_> = api
            .calls()
            .into_iter()
            .filter(|c| c.method != "GET")
            .collect();
        assert!(
            matches!(writes.as_slice(), [p] if p.method == "POST" && p.body.as_deref().is_some_and(|b| b.contains(r#""isTemporary":true"#)))
        );
        Ok(())
    }

    #[tokio::test]
    async fn live_events_track_epic_objectives_soul_kills_turrets_and_fountain()
    -> Result<(), CoreError> {
        let (api, mut coord) = mk_live();
        set_live(&api, (1580.0, 1400.0, 400.0), "CLASSIC", EPIC_EVENTS);
        let db = mini_db();
        let snap1 = coord
            .poll_next(StateMachine::default().snapshot(), Some(&db))
            .await;
        let ig1 = ig_of(&snap1)?;
        let ev = &ig1.events_summary;
        assert_eq!(
            (
                ev.ally_dragons,
                ev.voidgrubs_killed,
                ev.barons_killed,
                ev.ally_kills,
                ev.ally_turrets_destroyed
            ),
            (4, 3, 1, 1, 1)
        );
        assert_eq!(ev.dragon_soul.as_deref(), Some("Dragon infernal"));
        assert!(ev.herald_killed && !ig1.at_fountain);
        assert!(
            ig1.objectives
                .iter()
                .any(|o| o.name == "Dragon ancestral" && o.seconds_until_spawn == 60)
        );
        assert!(ig1.objectives.iter().any(|o| o.name == "Baron Nashor"
            && o.seconds_until_spawn == 100
            && o.status == "Respawn"));

        set_live(&api, (1581.0, 1400.0, 600.0), "CLASSIC", EPIC_EVENTS);
        let snap2 = coord.poll_next(&snap1, Some(&db)).await;
        assert!(ig_of(&snap2)?.at_fountain);
        api.remove("GET", LIVE_URL);
        let blip = coord.poll_next(&snap2, Some(&db)).await;
        assert_eq!(
            (blip.phase, coord.poll_next(&blip, Some(&db)).await.phase),
            (AppPhase::InGame, AppPhase::Idle)
        );
        Ok(())
    }

    #[tokio::test]
    async fn live_kiwi_mode_and_season_2026_timers_match_rules() -> Result<(), CoreError> {
        let db = mini_db();
        let (api, mut coord) = mk_live();
        set_live(&api, (240.0, 1600.0, 900.0), "KIWI", "");
        let snap = coord
            .poll_next(StateMachine::default().snapshot(), Some(&db))
            .await;
        let ig = ig_of(&snap)?;
        assert_eq!(
            (
                snap.game_mode,
                ig.objectives.len(),
                ig.players.first().and_then(|p| p.keystone_rune.as_deref())
            ),
            (Some(GameMode::AramMayhem), 0, Some("Électrocution"))
        );
        assert!(ig.aram_modifiers.is_some() && ig.mayhem.is_some());

        let (api2, mut coord2) = mk_live();
        set_live(&api2, (400.0, 900.0, 900.0), "CLASSIC", "");
        let s2 = coord2
            .poll_next(StateMachine::default().snapshot(), Some(&db))
            .await;
        let obj = &ig_of(&s2)?.objectives;
        assert!(
            obj.iter()
                .any(|o| o.name == "Larves du Néant" && o.seconds_until_spawn == 80)
        );
        assert!(
            obj.iter()
                .any(|o| o.name == "Héraut de la Faille" && o.seconds_until_spawn == 500)
        );
        assert!(
            obj.iter()
                .any(|o| o.name == "Baron Nashor" && o.seconds_until_spawn == 800)
        );
        Ok(())
    }

    #[tokio::test]
    async fn same_name_different_riot_tags_and_stacked_wards_stay_exact() -> Result<(), CoreError> {
        let db = mini_db();
        let (api, mut coord) = mk_live();
        api.set("GET", LIVE_URL, 200, concat!(
            r#"{"activePlayer":{"championStats":{"currentHealth":900.0,"maxHealth":1000.0},"currentGold":200.0,"level":9,"riotId":"Faker#KR1","riotIdGameName":"Faker","summonerName":"Faker#KR1"},"#,
            r#""allPlayers":[{"championName":"Syndra","team":"ORDER","position":"MIDDLE","level":9,"riotId":"Faker#EUW","riotIdGameName":"Faker","summonerName":"Faker#EUW","items":[{"itemID":6655,"displayName":"Luden","count":1,"price":2850,"slot":0}]},{"championName":"Ahri","team":"CHAOS","position":"MIDDLE","level":9,"riotId":"Faker#KR1","riotIdGameName":"Faker","summonerName":"Faker#KR1","items":[{"itemID":2055,"displayName":"Control Ward","count":2,"price":75,"slot":4}]}],"#,
            r#""events":{"Events":[]},"gameData":{"gameMode":"CLASSIC","gameTime":600.0,"mapNumber":11,"mapTerrain":"Default"}}"#
        ));
        let snap = coord
            .poll_next(StateMachine::default().snapshot(), Some(&db))
            .await;
        let ig = ig_of(&snap)?;
        assert_eq!(
            (
                ig.active_champion.as_str(),
                ig.free_item_slots,
                ig.team_gold_diff
            ),
            ("Ahri", 5, -2700)
        );
        let loc = ig
            .players
            .iter()
            .find(|p| p.is_local_player)
            .ok_or(CoreError::OfflineCacheUnavailable)?;
        assert_eq!(
            (
                loc.team.as_str(),
                loc.items.len(),
                loc.equipped_gold,
                crate::engine::gold::player_equipped_gold(loc, &db)
            ),
            ("CHAOS", 2, 150, 150)
        );
        Ok(())
    }

    #[tokio::test]
    async fn fountain_sell_loading_and_bridge_transition_work() -> Result<(), CoreError> {
        let (_dir, api, mut coord) = mk_lcu(53333, "pw", true)?;
        let phase_url = "https://127.0.0.1:53333/lol-gameflow/v1/gameflow-phase";
        api.set("GET", phase_url, 200, r#""InProgress""#);
        api.set("GET", LIVE_URL, 200, r#"{"allPlayers":[],"events":{"Events":[]},"gameData":{"gameMode":"CLASSIC","gameTime":0.0,"mapNumber":11}}"#);
        let db = mini_db();
        let mut sm = StateMachine::default();
        assert_eq!(
            step(&mut coord, &mut sm, &db).await?.phase,
            AppPhase::Client
        );
        set_live(&api, (0.0, 500.0, 500.0), "CLASSIC", "");
        assert_eq!(
            step(&mut coord, &mut sm, &db).await?.phase,
            AppPhase::Client
        );
        set_live(
            &api,
            (0.0, 500.0, 500.0),
            "CLASSIC",
            r#"{"EventID":0,"EventName":"GameStart","EventTime":0.0}"#,
        );
        assert_eq!(
            step(&mut coord, &mut sm, &db).await?.phase,
            AppPhase::InGame
        );

        set_live(&api, (700.0, 500.0, 500.0), "CLASSIC", "");
        assert!(!ig_of(&step(&mut coord, &mut sm, &db).await?)?.at_fountain);
        set_live(&api, (701.0, 502.0, 600.0), "CLASSIC", "");
        assert!(!ig_of(&step(&mut coord, &mut sm, &db).await?)?.at_fountain);
        let sold = live_json(702.0, 2390.0, 600.0, "CLASSIC", "").replace(
            r#"{"itemID":3118,"displayName":"Malignance","count":1,"price":2700,"slot":0},"#,
            "",
        );
        api.set("GET", LIVE_URL, 200, &sold);
        assert!(ig_of(&step(&mut coord, &mut sm, &db).await?)?.at_fountain);

        seed_cs(&api, 53333, 420);
        api.remove("GET", LIVE_URL);
        let _ = step(&mut coord, &mut sm, &db).await?;
        assert_eq!(
            step(&mut coord, &mut sm, &db).await?.phase,
            AppPhase::ChampSelect
        );
        Ok(())
    }

    #[tokio::test]
    async fn coordinator_carries_champ_select_hint_through_loading_and_clears_on_dodge()
    -> Result<(), CoreError> {
        let (_dir, api, mut coord) = mk_lcu(54444, "pw", true)?;
        let phase_url = "https://127.0.0.1:54444/lol-gameflow/v1/gameflow-phase";
        let db = mini_db();
        seed_cs(&api, 54444, 420);
        api.set("GET", "https://127.0.0.1:54444/lol-champ-select/v1/session", 200, r#"{"localPlayerCellId":2,"myTeam":[{"cellId":2,"championId":234,"assignedPosition":"jungle"}],"theirTeam":[{"cellId":7,"championId":103,"assignedPosition":"middle"}],"actions":[]}"#);
        let mut sm = StateMachine::default();
        assert_eq!(
            cs_of(&step(&mut coord, &mut sm, &db).await?)?.local_champion,
            "Viego"
        );

        api.set("GET", phase_url, 200, r#""Lobby""#);
        let _ = step(&mut coord, &mut sm, &db).await?;
        set_live(&api, (60.0, 500.0, 900.0), "CLASSIC", "");
        assert_eq!(
            ig_of(&step(&mut coord, &mut sm, &db).await?)?.active_champion,
            "Ahri"
        );

        coord.reset();
        sm = StateMachine::default();
        api.remove("GET", LIVE_URL);
        api.set("GET", phase_url, 200, r#""ChampSelect""#);
        let _ = step(&mut coord, &mut sm, &db).await?;
        api.set("GET", phase_url, 200, r#""InProgress""#);
        let _ = step(&mut coord, &mut sm, &db).await?;
        set_live(&api, (500.0, 1200.0, 900.0), "CLASSIC", "");
        assert_eq!(
            ig_of(&step(&mut coord, &mut sm, &db).await?)?.active_champion,
            "Viego"
        );
        Ok(())
    }

    #[tokio::test]
    async fn item_set_import_merges_non_destructively_and_tracks_state() -> Result<(), CoreError> {
        let (_dir, api, mut coord) = mk_lcu(53333, "pw", false)?;
        let base = "https://127.0.0.1:53333";
        seed_cs(&api, 53333, 420);
        api.set(
            "GET",
            &format!("{base}/lol-summoner/v1/current-summoner"),
            200,
            r#"{"summonerId":777,"accountId":888}"#,
        );
        api.set("GET", &format!("{base}/lol-item-sets/v1/item-sets/777/sets"), 200, r#"{"accountId":888,"timestamp":1,"itemSets":[{"uid":"perso-1","title":"Perso"},{"uid":"scio-active-item-set","title":"Scio • Old"}]}"#);
        api.set(
            "PUT",
            &format!("{base}/lol-item-sets/v1/item-sets/777/sets"),
            200,
            "{}",
        );

        let db = builtin_fallback_db();
        let snap = coord
            .poll_next(StateMachine::default().snapshot(), Some(&db))
            .await;
        let cs = cs_of(&snap)?;
        let q = MetaQuery {
            patch: String::from("offline"),
            champion_id: 103,
            champion_key: String::from("Ahri"),
            role: LaneRole::Mid,
            elo: EloBracket::EmeraldPlus,
            opponent_id: Some(134),
        };
        let meta = build_fallback_meta(&q, Some(&db));
        let payload = build_scio_item_sets(&ItemSetBuildInput {
            cs,
            mode: GameMode::RankedSolo,
            meta: &meta,
            page_id: None,
            db: &db,
        })?;
        assert_eq!(
            coord
                .import_item_sets(&payload, Some("6655-4645-3157"), Some(cs))
                .await?,
            "Scio • BURST AP"
        );
        let after = coord.poll_next(&snap, Some(&db)).await;
        assert!(cs_of(&after)?.item_set_imported);
        assert_eq!(
            cs_of(&after)?.item_set_page_id.as_deref(),
            Some("6655-4645-3157")
        );
        Ok(())
    }

    #[tokio::test]
    async fn skipped_live_probe_stays_idle_until_lcu_reports_in_progress() -> Result<(), CoreError>
    {
        let dir = tempfile::tempdir()?;
        let lockfile = dir.path().join("lockfile");
        let api = Arc::new(FakeLocalApi::default());
        let db = mini_db();
        let mut coord = LiveConnectorCoordinator::new(
            Arc::<FakeLocalApi>::clone(&api),
            Some(lockfile.clone()),
            Some(String::from("https://127.0.0.1:2999")),
        );

        let idle = coord
            .poll_next_with_live(StateMachine::default().snapshot(), Some(&db), false)
            .await;
        assert_eq!(idle.phase, AppPhase::Idle);
        assert!(!api.calls().iter().any(|call| call.url == LIVE_URL));

        std::fs::write(&lockfile, "LeagueClient:77:55557:secret:https")?;
        api.set(
            "GET",
            "https://127.0.0.1:55557/lol-gameflow/v1/gameflow-phase",
            200,
            r#""InProgress""#,
        );
        set_live(&api, (700.0, 1450.0, 900.0), "CLASSIC", "");
        let active = coord.poll_next_with_live(&idle, Some(&db), false).await;
        assert_eq!(active.phase, AppPhase::InGame);
        assert!(api.calls().iter().any(|call| call.url == LIVE_URL));
        Ok(())
    }

    fn seed_lobby_teams(api: &FakeLocalApi, b: &str) {
        let seat = |puuid: &str, champion: u32| {
            format!(
                r#"{{"puuid":"{puuid}","championId":{champion},"gameName":"{puuid}","tagLine":"EUW"}}"#
            )
        };
        let enemies = ["e1", "e2", "e3", "e4", "e5"]
            .map(|p| seat(p, 238))
            .join(",");
        let allies = ["me", "duo", "t3", "t4", "t5"]
            .map(|p| seat(p, 103))
            .join(",");
        api.set(
            "GET",
            &format!("{b}/lol-gameflow/v1/session"),
            200,
            &format!(r#"{{"gameData":{{"gameId":42,"queue":{{"id":420}},"teamOne":[{enemies}],"teamTwo":[{allies}]}}}}"#),
        );
        api.set(
            "GET",
            &format!("{b}/lol-summoner/v1/current-summoner"),
            200,
            r#"{"puuid":"me","gameName":"me","tagLine":"EUW"}"#,
        );
        for (puuid, games) in [
            ("me", "1,2,3"),
            ("duo", "1,2"),
            ("t3", "3,9"),
            ("t4", ""),
            ("t5", ""),
            ("e1", ""),
            ("e2", ""),
            ("e3", ""),
            ("e4", ""),
            ("e5", ""),
        ] {
            let ranked = format!("{b}/lol-ranked/v1/ranked-stats/{puuid}");
            api.set("GET", &ranked, 200, r#"{"queues":[]}"#);
            let list = games
                .split(',')
                .filter(|id| !id.is_empty())
                .map(|id| format!(r#"{{"gameId":{id}}}"#))
                .collect::<Vec<_>>()
                .join(",");
            api.set(
                "GET",
                &format!(
                    "{b}/lol-match-history/v1/products/lol/{puuid}/matches?begIndex=0&endIndex=19"
                ),
                200,
                &format!(r#"{{"games":{{"games":[{list}]}}}}"#),
            );
        }
        api.set(
            "GET",
            &format!("{b}/lol-ranked/v1/ranked-stats/me"),
            200,
            r#"{"queues":[{"queueType":"RANKED_SOLO_5x5","tier":"GOLD","division":"II","leaguePoints":45,"wins":3,"losses":2},{"queueType":"RANKED_FLEX_SR","tier":"IRON","division":"IV"}]}"#,
        );
    }

    #[tokio::test]
    async fn lobby_reads_both_teams_once_per_game_with_ranks_and_parties() -> Result<(), CoreError>
    {
        let (_dir, api, mut coord) = mk_lcu(50_001, "pw", false)?;
        let b = "https://127.0.0.1:50001";
        seed_lobby_teams(&api, b);
        let phase = format!("{b}/lol-gameflow/v1/gameflow-phase");
        api.set("GET", &phase, 200, r#""ChampSelect""#);
        assert_eq!(coord.lcu.lobby().await?, None);
        api.set("GET", &phase, 200, r#""InProgress""#);
        let unread = format!("{b}/lol-ranked/v1/ranked-stats/e5");
        api.set("GET", &unread, 500, "");
        let partial = coord.lcu.lobby().await?;
        assert_eq!(
            partial.map(|lobby| (lobby.complete, lobby.enemies[4].rank_read)),
            Some((false, false))
        );
        api.set("GET", &unread, 200, r#"{"queues":[]}"#);
        let lobby = coord
            .lcu
            .lobby()
            .await?
            .ok_or(CoreError::OfflineCacheUnavailable)?;
        let me = &lobby.allies[0];
        assert_eq!(
            (me.riot_id.as_str(), me.local, me.champion_id),
            ("me#EUW", true, 103)
        );
        assert_eq!(
            me.rank.map(|rank| (rank.tier, rank.division)),
            Some((Tier::Gold, Some(2)))
        );
        let parties: Vec<_> = lobby.allies.iter().map(|player| player.party).collect();
        let duo = Some(Grouping::Party(Party { id: 0, size: 2 }));
        let alone = Some(Grouping::Alone);
        assert_eq!(parties, [duo, duo, alone, alone, alone]);
        assert!(
            lobby
                .enemies
                .iter()
                .all(|p| p.rank.is_none() && p.rank_read && p.party == alone && !p.local)
        );
        assert_eq!(lobby.enemies[0].champion_id, 238);

        let calls = api.calls().len();
        assert_eq!(coord.lcu.lobby().await?.as_ref(), Some(&lobby));
        assert_eq!(api.calls().len(), calls + 2);

        api.set("GET", &format!("{b}/lol-gameflow/v1/session"), 200, "{}");
        assert_eq!(coord.lcu.lobby().await?, None);
        Ok(())
    }

    fn player_reads(api: &FakeLocalApi, from: usize) -> Vec<String> {
        api.calls()
            .into_iter()
            .skip(from)
            .map(|call| call.url)
            .filter(|url| url.contains("ranked-stats") || url.contains("match-history"))
            .collect()
    }

    #[tokio::test]
    async fn a_later_lobby_read_asks_only_for_what_is_missing_until_the_game_changes()
    -> Result<(), CoreError> {
        let (_dir, api, coord) = mk_lcu(50_004, "pw", false)?;
        let b = "https://127.0.0.1:50004";
        seed_lobby_teams(&api, b);
        api.set(
            "GET",
            &format!("{b}/lol-gameflow/v1/gameflow-phase"),
            200,
            r#""InProgress""#,
        );
        let unread = format!("{b}/lol-ranked/v1/ranked-stats/e5");
        api.set("GET", &unread, 500, "");
        let partial = coord.lcu_reader().lobby().await?;
        assert_eq!(partial.map(|lobby| lobby.reads()), Some(19));

        api.set("GET", &unread, 200, r#"{"queues":[]}"#);
        let before = api.calls().len();
        let lobby = coord.lcu_reader().lobby().await?;
        assert_eq!(lobby.map(|lobby| lobby.complete), Some(true));
        assert_eq!(player_reads(&api, before), [unread]);

        let session = format!("{b}/lol-gameflow/v1/session");
        api.set(
            "GET",
            &session,
            200,
            r#"{"gameData":{"gameId":43,"teamOne":[{"puuid":"me"}]}}"#,
        );
        let first_game = api.calls().len();
        assert!(coord.lcu_reader().lobby().await?.is_some());
        assert_eq!(player_reads(&api, first_game).len(), 2);
        Ok(())
    }

    #[tokio::test]
    async fn finished_game_reads_the_history_detail_when_the_client_has_it() -> Result<(), CoreError>
    {
        let (_dir, api, mut coord) = mk_lcu(50_002, "pw", false)?;
        let b = "https://127.0.0.1:50002";
        api.set(
            "GET",
            &format!("{b}/lol-summoner/v1/current-summoner"),
            200,
            r#"{"puuid":"p1"}"#,
        );
        let detail = format!("{b}/lol-match-history/v1/games/42");
        api.set("GET", &detail, 404, "");
        assert_eq!(coord.finished_game(42).await?, None);
        let list =
            |entry: &dyn Fn(u32) -> String| (1..=10).map(entry).collect::<Vec<_>>().join(",");
        let participants = list(&|id| {
            let team = if id <= 5 { 100 } else { 200 };
            format!(
                r#"{{"participantId":{id},"teamId":{team},"championId":{id},"stats":{{"win":true}}}}"#
            )
        });
        let identities =
            list(&|id| format!(r#"{{"participantId":{id},"player":{{"puuid":"p{id}"}}}}"#));
        api.set(
            "GET",
            &detail,
            200,
            &format!(r#"{{"gameId":42,"queueId":420,"gameMode":"CLASSIC","gameType":"MATCHED_GAME","gameDuration":1800,"participants":[{participants}],"participantIdentities":[{identities}]}}"#),
        );
        let stats = coord.finished_game(42).await?;
        assert_eq!(
            stats.map(|s| (s.game_id, s.outcome, s.scoreboard.len())),
            Some((42, MatchOutcome::Win, 10))
        );
        Ok(())
    }
}
