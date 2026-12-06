use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use crate::data::types::PatchDatabase;
use crate::error::CoreError;
use crate::http::LocalApiClient;
use crate::lcu::item_sets::LcuItemSetPayload;
use crate::lcu::records::PersonalRecord;
use crate::lcu::{LcuClient, LcuPollResult, collect_valid_perks};
use crate::live_client::{LiveClientConnector, LivePollResult};
use crate::memory::{HistoryGame, MatchOutcome, PostGame};
use crate::meta::types::RunePageRecommendation;
use crate::state::{
    AppPhase, AppSnapshot, ChampSelectState, GameMode, ImportedRunes, MockScenarioId, StateMachine,
};

const IN_GAME_MISS_GRACE_TICKS: u8 = 2;

#[derive(Debug)]
pub struct LiveConnectorCoordinator {
    lcu: LcuClient,
    live: LiveClientConnector,
    last_lcu_mode: Option<GameMode>,
    in_game_miss_streak: u8,
    live_outcome: MatchOutcome,
    imported_rune_key: Option<ImportedRunes>,
    imported_item_set_key: Option<(u32, String)>,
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
        if let Some((champ_id, set_name)) = &self.imported_item_set_key
            && *champ_id == state.local_champion_id
        {
            state.item_set_imported = true;
            state.item_set_name.clone_from(set_name);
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
        current_cs: Option<&ChampSelectState>,
    ) -> Result<String, CoreError> {
        let title = self.lcu.import_item_sets(item_sets).await?;
        self.imported_item_set_key = current_cs.map(|cs| (cs.local_champion_id, title.clone()));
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
        "Lobby" => String::from("Client LoL connecté — en salon"),
        "Matchmaking" => String::from("Client LoL connecté — recherche de partie"),
        "ReadyCheck" => String::from("Client LoL connecté — partie trouvée"),
        "WaitingForStats" | "PreEndOfGame" | "EndOfGame" => {
            String::from("Client LoL connecté — écran de fin de partie")
        }
        _ => String::from("Client League of Legends connecté"),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::sync::{Arc, Mutex};

    use crate::connector::{LiveConnectorCoordinator, apply_live_snapshot};
    use crate::data::types::{
        AramBalanceModifiers, ChampionArchetype, ChampionBaseStats, ChampionProfile, DamageProfile,
        ItemEntry, ItemGold, ItemSheet, ItemTier, MapMask, NormalizedStats, PatchDatabase,
        ScalingCurve,
    };
    use crate::error::CoreError;
    use crate::http::{BoxFuture, HttpMethod, LocalApiClient, LocalRequest, LocalResponse};
    use crate::meta::types::RunePageRecommendation;
    use crate::state::{AppPhase, GameMode, StateMachine};

    #[derive(Debug, Default, Clone)]
    struct RecordedCall {
        method: String,
        url: String,
        auth: Option<(String, String)>,
        body: Option<String>,
    }

    #[derive(Debug, Default)]
    struct FakeLocalApi {
        routes: Mutex<BTreeMap<(String, String), LocalResponse>>,
        calls: Mutex<Vec<RecordedCall>>,
    }

    impl FakeLocalApi {
        fn set(&self, method: &str, url: &str, status: u16, body: &str) {
            if let Ok(mut map) = self.routes.lock() {
                let _ = map.insert(
                    (method.to_owned(), url.to_owned()),
                    LocalResponse {
                        status,
                        body: body.to_owned(),
                    },
                );
            }
        }

        fn remove(&self, method: &str, url: &str) {
            if let Ok(mut map) = self.routes.lock() {
                let _ = map.remove(&(method.to_owned(), url.to_owned()));
            }
        }

        fn calls(&self) -> Vec<RecordedCall> {
            self.calls.lock().map_or_default(|guard| guard.clone())
        }
    }

    impl LocalApiClient for FakeLocalApi {
        fn send<'a>(
            &'a self,
            req: LocalRequest<'a>,
        ) -> BoxFuture<'a, Result<LocalResponse, CoreError>> {
            let method = match req.method {
                HttpMethod::Get => "GET",
                HttpMethod::Post => "POST",
                HttpMethod::Put => "PUT",
                HttpMethod::Patch => "PATCH",
                HttpMethod::Delete => "DELETE",
            }
            .to_owned();
            let url = req.url.to_owned();
            let auth = req.basic_auth.map(|(u, p)| (u.to_owned(), p.to_owned()));
            let body = req.json_body.map(str::to_owned);

            if let Ok(mut log) = self.calls.lock() {
                log.push(RecordedCall {
                    method: method.clone(),
                    url: url.clone(),
                    auth,
                    body,
                });
            }

            let found = self
                .routes
                .lock()
                .ok()
                .and_then(|map| map.get(&(method, url.clone())).cloned());
            Box::pin(async move {
                found.ok_or_else(|| CoreError::Http {
                    url,
                    message: String::from("connexion refusée"),
                })
            })
        }
    }

    fn make_item(id: u32, name: &str, total: u32) -> ItemEntry {
        ItemEntry {
            id,
            name: String::from(name),
            tier: ItemTier::Legendary,
            gold: ItemGold {
                base: 700,
                total,
                sell: total.saturating_mul(7) / 10,
                purchasable: true,
            },
            maps: MapMask {
                summoners_rift: true,
                howling_abyss: true,
            },
            from: Vec::new(),
            into: Vec::new(),
            stats: NormalizedStats::default(),
            exclusivity: Vec::new(),
            tags: Vec::new(),
            passive_summary: String::new(),
            component_spike_score: 0.0,
            sheet: ItemSheet::default(),
        }
    }

    fn mini_db() -> PatchDatabase {
        let mut items = BTreeMap::new();
        let _ = items.insert(3118, make_item(3118, "Malignité", 2700));
        let _ = items.insert(6655, make_item(6655, "Compagnon de Luden", 2850));

        let mut champions = BTreeMap::new();
        for (id, key) in [(103, "Ahri"), (134, "Syndra"), (234, "Viego"), (238, "Zed")] {
            let _ = champions.insert(
                id,
                ChampionProfile {
                    id,
                    key: String::from(key),
                    name: String::from(key),
                    archetypes: vec![ChampionArchetype::Mage],
                    primary_role: None,
                    damage_profile: DamageProfile::default(),
                    scaling: ScalingCurve::default(),
                    aram_modifiers: AramBalanceModifiers::default(),
                    base_stats: ChampionBaseStats::default(),
                },
            );
        }
        PatchDatabase {
            patch: String::from("16.23.1"),
            locale: String::from("fr_FR"),
            complete: true,
            items,
            champions,
            augments: BTreeMap::new(),
        }
    }

    fn sample_rune_page() -> RunePageRecommendation {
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

    fn live_game_payload(
        game_time: f64,
        current_gold: f64,
        current_hp: f64,
        mode: &str,
        events_json: &str,
    ) -> String {
        let map_num = if mode == "CLASSIC" { 11 } else { 12 };
        let players = concat!(
            r#"[{"championName":"Ahri","rawChampionName":"game_character_displayname_Ahri","#,
            r#""team":"CHAOS","position":"MIDDLE","level":11,"isDead":false,"respawnTimer":0.0,"#,
            r#""riotId":"Gomerinho#EUW","riotIdGameName":"Gomerinho","summonerName":"Gomerinho#EUW","#,
            r#""scores":{"kills":4,"deaths":1,"assists":3,"creepScore":132},"#,
            r#""items":[{"itemID":3118,"displayName":"Malignance","count":1,"price":2700,"slot":0},"#,
            r#"{"itemID":3340,"displayName":"Ward","count":1,"price":0,"slot":6}],"#,
            r#""runes":{"keystone":{"displayName":"Électrocution","rawDisplayName":"p8112"},"#,
            r#""secondaryRuneTree":{"displayName":"Inspiration","rawDisplayName":"s8300"}},"#,
            r#""summonerSpells":{"summonerSpellOne":{"displayName":"Saut éclair","rawDisplayName":"F"},"#,
            r#""summonerSpellTwo":{"displayName":"Embrasement","rawDisplayName":"I"}}},"#,
            r#"{"championName":"Syndra","rawChampionName":"game_character_displayname_Syndra","#,
            r#""team":"ORDER","position":"MIDDLE","level":10,"isDead":false,"respawnTimer":0.0,"#,
            r#""riotId":"EnemyMid#EUW","riotIdGameName":"EnemyMid","summonerName":"EnemyMid#EUW","#,
            r#""scores":{"kills":2,"deaths":3,"assists":1,"creepScore":110},"#,
            r#""items":[{"itemID":6655,"displayName":"Luden","count":1,"price":2850,"slot":0}],"#,
            r#""runes":{"keystone":{"displayName":"Comète","rawDisplayName":"p8229"},"#,
            r#""secondaryRuneTree":{"displayName":"Inspiration","rawDisplayName":"s8300"}},"#,
            r#""summonerSpells":{"summonerSpellOne":{"displayName":"Saut éclair","rawDisplayName":"F"},"#,
            r#""summonerSpellTwo":{"displayName":"Téléportation","rawDisplayName":"T"}}}]"#
        );
        format!(
            r#"{{"activePlayer":{{"championStats":{{"currentHealth":{current_hp},"maxHealth":1000.0}},"currentGold":{current_gold},"level":11,"riotId":"Gomerinho#EUW","riotIdGameName":"Gomerinho","summonerName":"Gomerinho#EUW"}},"allPlayers":{players},"events":{{"Events":[{events_json}]}},"gameData":{{"gameMode":"{mode}","gameTime":{game_time},"mapName":"Map{map_num}","mapNumber":{map_num},"mapTerrain":"Infernal"}}}}"#
        )
    }

    fn seed_champ_select_routes(api: &FakeLocalApi, port: u16, queue_id: i64) {
        let base = format!("https://127.0.0.1:{port}");
        api.set(
            "GET",
            &format!("{base}/lol-gameflow/v1/gameflow-phase"),
            200,
            r#""ChampSelect""#,
        );
        api.set(
            "GET",
            &format!("{base}/lol-gameflow/v1/session"),
            200,
            &format!(r#"{{"gameData":{{"queue":{{"id":{queue_id},"gameMode":"CLASSIC"}}}}}}"#),
        );
        api.set(
            "GET",
            &format!("{base}/lol-champ-select/v1/session"),
            200,
            r#"{"localPlayerCellId":2,"myTeam":[{"cellId":2,"championId":0,"championPickIntent":103,"assignedPosition":"middle"}],"theirTeam":[{"cellId":7,"championId":134,"assignedPosition":"middle"}],"actions":[[{"type":"ban","actorCellId":7,"championId":238,"completed":true,"isInProgress":false}]]}"#,
        );
    }

    const LIVE_URL: &str = "https://127.0.0.1:2999/liveclientdata/allgamedata";
    const EPIC_EVENTS_JSON: &str = concat!(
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

    fn seed_lobby_routes(api: &FakeLocalApi, port: u16, queue_id: i64) {
        let base = format!("https://127.0.0.1:{port}");
        api.set(
            "GET",
            &format!("{base}/lol-gameflow/v1/gameflow-phase"),
            200,
            r#""Lobby""#,
        );
        api.set(
            "GET",
            &format!("{base}/lol-patch/v1/game-version"),
            200,
            r#""16.24.714.2312""#,
        );
        api.set(
            "GET",
            &format!("{base}/lol-gameflow/v1/session"),
            200,
            &format!(r#"{{"gameData":{{"queue":{{"id":{queue_id},"gameMode":"CLASSIC"}}}}}}"#),
        );
    }

    fn seed_rune_routes(api: &FakeLocalApi, port: u16) {
        let base = format!("https://127.0.0.1:{port}");
        api.set(
            "GET",
            &format!("{base}/lol-perks/v1/pages"),
            200,
            r#"[{"id":10,"name":"Perso","current":false,"isDeletable":true,"isEditable":true},{"id":22,"name":"Scio • Old","current":true,"isDeletable":true,"isEditable":true}]"#,
        );
        api.set("PUT", &format!("{base}/lol-perks/v1/pages/22"), 200, "{}");
    }

    async fn poll_and_apply(
        coord: &mut LiveConnectorCoordinator,
        sm: &mut StateMachine,
        db: &PatchDatabase,
    ) -> Result<crate::state::AppSnapshot, CoreError> {
        let next = coord.poll_next(sm.snapshot(), Some(db)).await;
        let _ = apply_live_snapshot(sm, next.clone())?;
        Ok(next)
    }

    fn assert_champ_select_ahri_vs_syndra(
        snap: &crate::state::AppSnapshot,
    ) -> Result<(), CoreError> {
        let cs = snap
            .champ_select
            .as_ref()
            .ok_or(CoreError::OfflineCacheUnavailable)?;
        assert_eq!(
            (cs.local_champion.as_str(), cs.assigned_role.as_str()),
            ("Ahri", "MID")
        );
        assert_eq!(
            (cs.detected_opponent.as_str(), cs.detected_opponent_id),
            ("Syndra", Some(134))
        );
        assert_eq!(cs.bans, vec![String::from("Zed")]);
        Ok(())
    }

    fn assert_in_game_ahri_ranked(snap: &crate::state::AppSnapshot) -> Result<(), CoreError> {
        assert_eq!(
            (snap.phase, snap.game_mode),
            (AppPhase::InGame, Some(GameMode::RankedSolo))
        );
        let ig = snap
            .in_game
            .as_ref()
            .ok_or(CoreError::OfflineCacheUnavailable)?;
        assert_eq!(
            (ig.current_gold, ig.free_item_slots, ig.team_gold_diff),
            (1450, 5, -150)
        );
        Ok(())
    }

    #[tokio::test]
    async fn full_lifecycle_transitions_and_lcu_reconnect_work() -> Result<(), CoreError> {
        let dir = tempfile::tempdir()?;
        let lockfile = dir.path().join("lockfile");
        let api = Arc::new(FakeLocalApi::default());
        let db = mini_db();
        let mut coord = LiveConnectorCoordinator::new(
            Arc::<FakeLocalApi>::clone(&api),
            Some(lockfile.clone()),
            Some(String::from("https://127.0.0.1:2999")),
        );
        let mut sm = StateMachine::default();

        assert_eq!(
            poll_and_apply(&mut coord, &mut sm, &db).await?.phase,
            AppPhase::Idle
        );

        std::fs::write(&lockfile, "LeagueClient:100:50001:passA:https")?;
        seed_lobby_routes(&api, 50001, 420);
        let client_snap = poll_and_apply(&mut coord, &mut sm, &db).await?;
        assert_eq!(
            (client_snap.phase, client_snap.game_mode),
            (AppPhase::Client, Some(GameMode::RankedSolo))
        );
        assert_eq!(coord.detected_client_patch(), Some("16.24.714.2312"));

        std::fs::write(&lockfile, "LeagueClient:200:50002:passB:https")?;
        seed_champ_select_routes(&api, 50002, 420);
        let cs_snap = poll_and_apply(&mut coord, &mut sm, &db).await?;
        assert_champ_select_ahri_vs_syndra(&cs_snap)?;

        api.set(
            "GET",
            LIVE_URL,
            200,
            &live_game_payload(700.0, 1450.0, 900.0, "CLASSIC", ""),
        );
        let ig_snap = poll_and_apply(&mut coord, &mut sm, &db).await?;
        assert_in_game_ahri_ranked(&ig_snap)?;

        api.set(
            "GET",
            LIVE_URL,
            200,
            &live_game_payload(
                1800.0,
                500.0,
                1000.0,
                "CLASSIC",
                r#"{"EventID":9,"EventName":"GameEnd","EventTime":1800.0}"#,
            ),
        );
        std::fs::remove_file(&lockfile)?;
        assert_eq!(
            poll_and_apply(&mut coord, &mut sm, &db).await?.phase,
            AppPhase::Idle
        );
        Ok(())
    }

    #[tokio::test]
    async fn rune_import_replaces_scio_page_and_preserves_state() -> Result<(), CoreError> {
        let dir = tempfile::tempdir()?;
        let lockfile = dir.path().join("lockfile");
        std::fs::write(&lockfile, "LeagueClient:99:51111:secret:https")?;

        let api = Arc::new(FakeLocalApi::default());
        seed_champ_select_routes(&api, 51111, 2400);
        seed_rune_routes(&api, 51111);

        let db = mini_db();
        let mut coord =
            LiveConnectorCoordinator::new(Arc::<FakeLocalApi>::clone(&api), Some(lockfile), None);
        let cs_before = coord
            .poll_next(StateMachine::default().snapshot(), Some(&db))
            .await;
        assert_eq!(cs_before.game_mode, Some(GameMode::AramMayhem));

        let name = coord
            .import_runes(&sample_rune_page(), cs_before.champ_select.as_ref())
            .await?;
        assert_eq!(name, "Scio • Ahri vs Syndra");

        let cs_after = coord.poll_next(&cs_before, Some(&db)).await;
        assert!(
            cs_after
                .champ_select
                .as_ref()
                .is_some_and(|cs| cs.runes_imported)
        );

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
            ..sample_rune_page()
        };
        assert!(matches!(
            coord.import_runes(&invalid, None).await,
            Err(CoreError::InvalidRunePage { .. })
        ));
        Ok(())
    }

    #[tokio::test]
    async fn live_events_track_epic_objectives_soul_kills_turrets_and_fountain()
    -> Result<(), CoreError> {
        let api = Arc::new(FakeLocalApi::default());
        api.set(
            "GET",
            LIVE_URL,
            200,
            &live_game_payload(1580.0, 1400.0, 400.0, "CLASSIC", EPIC_EVENTS_JSON),
        );
        let mut coord = LiveConnectorCoordinator::new(
            Arc::<FakeLocalApi>::clone(&api),
            None,
            Some(String::from("https://127.0.0.1:2999")),
        );
        let db = mini_db();

        let snap1 = coord
            .poll_next(StateMachine::default().snapshot(), Some(&db))
            .await;
        let ig1 = snap1
            .in_game
            .as_ref()
            .ok_or(CoreError::OfflineCacheUnavailable)?;
        let s = &ig1.events_summary;
        assert_eq!(
            (s.ally_dragons, s.voidgrubs_killed, s.barons_killed),
            (4, 3, 1)
        );
        assert_eq!((s.ally_kills, s.ally_turrets_destroyed), (1, 1));
        assert_eq!(s.dragon_soul.as_deref(), Some("Dragon infernal"));
        assert!(s.herald_killed && !ig1.at_fountain);
        assert!(!ig1.objectives.iter().any(|o| o.name.contains("Atakhan")));
        assert!(
            ig1.objectives
                .iter()
                .any(|o| o.name == "Dragon ancestral" && o.seconds_until_spawn == 60)
        );
        assert!(ig1.objectives.iter().any(|o| {
            o.name == "Baron Nashor" && o.seconds_until_spawn == 100 && o.status == "Respawn"
        }));

        api.set(
            "GET",
            LIVE_URL,
            200,
            &live_game_payload(1581.0, 1400.0, 600.0, "CLASSIC", EPIC_EVENTS_JSON),
        );
        let snap2 = coord.poll_next(&snap1, Some(&db)).await;
        assert!(snap2.in_game.as_ref().is_some_and(|ig| ig.at_fountain));

        api.remove("GET", LIVE_URL);
        let blip = coord.poll_next(&snap2, Some(&db)).await;
        assert_eq!(blip.phase, AppPhase::InGame);
        assert_eq!(
            coord.poll_next(&blip, Some(&db)).await.phase,
            AppPhase::Idle
        );
        Ok(())
    }

    #[tokio::test]
    async fn live_kiwi_mode_sets_aram_mayhem_and_modifiers() -> Result<(), CoreError> {
        let api = Arc::new(FakeLocalApi::default());
        api.set(
            "GET",
            "https://127.0.0.1:2999/liveclientdata/allgamedata",
            200,
            &live_game_payload(240.0, 1600.0, 900.0, "KIWI", ""),
        );
        let mut coord = LiveConnectorCoordinator::new(
            Arc::<FakeLocalApi>::clone(&api),
            None,
            Some(String::from("https://127.0.0.1:2999")),
        );
        let snap = coord
            .poll_next(StateMachine::default().snapshot(), Some(&mini_db()))
            .await;
        assert_eq!(snap.game_mode, Some(GameMode::AramMayhem));
        let ig = snap
            .in_game
            .as_ref()
            .ok_or(CoreError::OfflineCacheUnavailable)?;
        assert_eq!(ig.objectives, []);
        assert!(ig.aram_modifiers.is_some());
        assert!(ig.mayhem.is_some());
        assert_eq!(
            ig.players.first().and_then(|p| p.keystone_rune.as_deref()),
            Some("Électrocution")
        );
        Ok(())
    }

    #[tokio::test]
    async fn rune_import_creates_temporary_page_and_leaves_player_pages_alone()
    -> Result<(), CoreError> {
        let dir = tempfile::tempdir()?;
        let lockfile = dir.path().join("lockfile");
        std::fs::write(&lockfile, "LeagueClient:99:52222:sec:https")?;
        let base = "https://127.0.0.1:52222";
        let api = Arc::new(FakeLocalApi::default());
        api.set(
            "GET",
            &format!("{base}/lol-perks/v1/pages"),
            200,
            r#"[{"id":1,"name":"Preset","current":false,"isDeletable":false,"isEditable":false},{"id":10,"name":"Scion perso","current":true,"isDeletable":true,"isEditable":true}]"#,
        );
        api.set("POST", &format!("{base}/lol-perks/v1/pages"), 200, "{}");

        let mut coord =
            LiveConnectorCoordinator::new(Arc::<FakeLocalApi>::clone(&api), Some(lockfile), None);
        let _ = coord.import_runes(&sample_rune_page(), None).await?;
        let writes: Vec<_> = api
            .calls()
            .into_iter()
            .filter(|c| c.method != "GET")
            .collect();
        assert!(matches!(writes.as_slice(), [post] if post.method == "POST"
                && post.body.as_deref().is_some_and(|b| b.contains(r#""isTemporary":true"#))));
        Ok(())
    }

    #[tokio::test]
    async fn same_name_different_riot_tags_and_stacked_wards_stay_exact() -> Result<(), CoreError> {
        let mut db = mini_db();
        let _ = db
            .items
            .insert(2055, make_item(2055, "Balise de contrôle", 75));
        let payload = concat!(
            r#"{"activePlayer":{"championStats":{"currentHealth":900.0,"maxHealth":1000.0},"currentGold":200.0,"level":9,"riotId":"Faker#KR1","riotIdGameName":"Faker","summonerName":"Faker#KR1"},"#,
            r#""allPlayers":[{"championName":"Syndra","team":"ORDER","position":"MIDDLE","level":9,"riotId":"Faker#EUW","riotIdGameName":"Faker","summonerName":"Faker#EUW","items":[{"itemID":6655,"displayName":"Luden","count":1,"price":2850,"slot":0}]},{"championName":"Ahri","team":"CHAOS","position":"MIDDLE","level":9,"riotId":"Faker#KR1","riotIdGameName":"Faker","summonerName":"Faker#KR1","items":[{"itemID":2055,"displayName":"Control Ward","count":2,"price":75,"slot":4}]}],"#,
            r#""events":{"Events":[]},"gameData":{"gameMode":"CLASSIC","gameTime":600.0,"mapNumber":11,"mapTerrain":"Default"}}"#
        );
        let api = Arc::new(FakeLocalApi::default());
        api.set("GET", LIVE_URL, 200, payload);
        let mut coord = LiveConnectorCoordinator::new(
            Arc::<FakeLocalApi>::clone(&api),
            None,
            Some(String::from("https://127.0.0.1:2999")),
        );
        let snap = coord
            .poll_next(StateMachine::default().snapshot(), Some(&db))
            .await;
        let ig = snap
            .in_game
            .as_ref()
            .ok_or(CoreError::OfflineCacheUnavailable)?;
        assert_eq!(
            (
                ig.active_champion.as_str(),
                ig.free_item_slots,
                ig.team_gold_diff
            ),
            ("Ahri", 5, -2700)
        );
        let local = ig
            .players
            .iter()
            .find(|p| p.is_local_player)
            .ok_or(CoreError::OfflineCacheUnavailable)?;
        assert_eq!(
            (local.team.as_str(), local.items.len(), local.equipped_gold),
            ("CHAOS", 2, 150)
        );
        assert_eq!(crate::engine::gold::player_equipped_gold(local, &db), 150);
        Ok(())
    }

    #[tokio::test]
    async fn fountain_sell_combat_heal_loading_and_bridge_transition_work() -> Result<(), CoreError>
    {
        let dir = tempfile::tempdir()?;
        let lockfile = dir.path().join("lockfile");
        std::fs::write(&lockfile, "LeagueClient:55:53333:pw:https")?;
        let api = Arc::new(FakeLocalApi::default());
        api.set(
            "GET",
            "https://127.0.0.1:53333/lol-gameflow/v1/gameflow-phase",
            200,
            r#""InProgress""#,
        );
        api.set("GET", LIVE_URL, 200, r#"{"allPlayers":[],"events":{"Events":[]},"gameData":{"gameMode":"CLASSIC","gameTime":0.0,"mapNumber":11}}"#);

        let db = mini_db();
        let mut coord = LiveConnectorCoordinator::new(
            Arc::<FakeLocalApi>::clone(&api),
            Some(lockfile),
            Some(String::from("https://127.0.0.1:2999")),
        );
        let mut sm = StateMachine::default();
        assert_eq!(
            poll_and_apply(&mut coord, &mut sm, &db).await?.phase,
            AppPhase::Client
        );

        api.set(
            "GET",
            LIVE_URL,
            200,
            &live_game_payload(700.0, 500.0, 500.0, "CLASSIC", ""),
        );
        let s1 = poll_and_apply(&mut coord, &mut sm, &db).await?;
        assert!(!s1.in_game.as_ref().is_some_and(|ig| ig.at_fountain));

        api.set(
            "GET",
            LIVE_URL,
            200,
            &live_game_payload(701.0, 502.0, 600.0, "CLASSIC", ""),
        );
        let s2 = poll_and_apply(&mut coord, &mut sm, &db).await?;
        assert!(!s2.in_game.as_ref().is_some_and(|ig| ig.at_fountain));

        let sold = live_game_payload(702.0, 2390.0, 600.0, "CLASSIC", "").replace(
            r#"{"itemID":3118,"displayName":"Malignance","count":1,"price":2700,"slot":0},"#,
            "",
        );
        api.set("GET", LIVE_URL, 200, &sold);
        let s3 = poll_and_apply(&mut coord, &mut sm, &db).await?;
        assert!(s3.in_game.as_ref().is_some_and(|ig| ig.at_fountain));

        seed_champ_select_routes(&api, 53333, 420);
        api.remove("GET", LIVE_URL);
        let _ = poll_and_apply(&mut coord, &mut sm, &db).await?;
        assert_eq!(
            poll_and_apply(&mut coord, &mut sm, &db).await?.phase,
            AppPhase::ChampSelect
        );
        Ok(())
    }

    #[tokio::test]
    async fn loading_screen_at_zero_time_waits_for_game_start() -> Result<(), CoreError> {
        let dir = tempfile::tempdir()?;
        let lockfile = dir.path().join("lockfile");
        std::fs::write(&lockfile, "LeagueClient:55:53334:pw:https")?;
        let api = Arc::new(FakeLocalApi::default());
        api.set(
            "GET",
            "https://127.0.0.1:53334/lol-gameflow/v1/gameflow-phase",
            200,
            r#""InProgress""#,
        );
        api.set(
            "GET",
            LIVE_URL,
            200,
            &live_game_payload(0.0, 500.0, 500.0, "CLASSIC", ""),
        );

        let db = mini_db();
        let mut coord = LiveConnectorCoordinator::new(
            Arc::<FakeLocalApi>::clone(&api),
            Some(lockfile),
            Some(String::from("https://127.0.0.1:2999")),
        );
        let mut sm = StateMachine::default();
        assert_eq!(
            poll_and_apply(&mut coord, &mut sm, &db).await?.phase,
            AppPhase::Client
        );

        api.set(
            "GET",
            LIVE_URL,
            200,
            &live_game_payload(
                0.0,
                500.0,
                500.0,
                "CLASSIC",
                r#"{"EventID":0,"EventName":"GameStart","EventTime":0.0}"#,
            ),
        );
        assert_eq!(
            poll_and_apply(&mut coord, &mut sm, &db).await?.phase,
            AppPhase::InGame
        );
        Ok(())
    }

    #[tokio::test]
    async fn season_2026_initial_timers_have_8m_voidgrubs_20m_baron_and_no_atakhan()
    -> Result<(), CoreError> {
        let api = Arc::new(FakeLocalApi::default());
        api.set(
            "GET",
            LIVE_URL,
            200,
            &live_game_payload(400.0, 900.0, 900.0, "CLASSIC", ""),
        );
        let mut coord = LiveConnectorCoordinator::new(
            Arc::<FakeLocalApi>::clone(&api),
            None,
            Some(String::from("https://127.0.0.1:2999")),
        );
        let snap = coord
            .poll_next(StateMachine::default().snapshot(), Some(&mini_db()))
            .await;
        let ig = snap
            .in_game
            .as_ref()
            .ok_or(CoreError::OfflineCacheUnavailable)?;
        assert!(
            ig.objectives
                .iter()
                .any(|o| o.name == "Larves du Néant" && o.seconds_until_spawn == 80)
        );
        assert!(
            ig.objectives
                .iter()
                .any(|o| o.name == "Héraut de la Faille" && o.seconds_until_spawn == 500)
        );
        assert!(
            ig.objectives
                .iter()
                .any(|o| o.name == "Baron Nashor" && o.seconds_until_spawn == 800)
        );
        assert!(!ig.objectives.iter().any(|o| o.name.contains("Atakhan")));
        Ok(())
    }

    #[tokio::test]
    async fn coordinator_carries_champ_select_hint_through_loading_and_clears_on_dodge()
    -> Result<(), CoreError> {
        let dir = tempfile::tempdir()?;
        let lockfile = dir.path().join("lockfile");
        std::fs::write(&lockfile, "LeagueClient:77:54444:pw:https")?;
        let base = "https://127.0.0.1:54444";
        let phase_url = format!("{base}/lol-gameflow/v1/gameflow-phase");
        let api = Arc::new(FakeLocalApi::default());
        let db = mini_db();
        seed_champ_select_routes(&api, 54444, 420);
        api.set(
            "GET",
            &format!("{base}/lol-champ-select/v1/session"),
            200,
            r#"{"localPlayerCellId":2,"myTeam":[{"cellId":2,"championId":234,"assignedPosition":"jungle"}],"theirTeam":[{"cellId":7,"championId":103,"assignedPosition":"middle"}],"actions":[]}"#,
        );

        let mut coord = LiveConnectorCoordinator::new(
            Arc::<FakeLocalApi>::clone(&api),
            Some(lockfile),
            Some(String::from("https://127.0.0.1:2999")),
        );
        let mut sm = StateMachine::default();
        let cs = poll_and_apply(&mut coord, &mut sm, &db).await?;
        assert_eq!(
            cs.champ_select.as_ref().map(|c| c.local_champion.as_str()),
            Some("Viego")
        );

        api.set("GET", &phase_url, 200, r#""Lobby""#);
        let _ = poll_and_apply(&mut coord, &mut sm, &db).await?;
        api.set(
            "GET",
            LIVE_URL,
            200,
            &live_game_payload(60.0, 500.0, 900.0, "CLASSIC", ""),
        );
        let after_dodge = poll_and_apply(&mut coord, &mut sm, &db).await?;
        assert_eq!(
            after_dodge
                .in_game
                .as_ref()
                .map(|g| g.active_champion.as_str()),
            Some("Ahri")
        );

        coord.reset();
        sm = StateMachine::default();
        api.remove("GET", LIVE_URL);
        api.set("GET", &phase_url, 200, r#""ChampSelect""#);
        let _ = poll_and_apply(&mut coord, &mut sm, &db).await?;
        api.set("GET", &phase_url, 200, r#""InProgress""#);
        let _ = poll_and_apply(&mut coord, &mut sm, &db).await?;
        api.set(
            "GET",
            LIVE_URL,
            200,
            &live_game_payload(500.0, 1200.0, 900.0, "CLASSIC", ""),
        );
        let ig = poll_and_apply(&mut coord, &mut sm, &db).await?;
        assert_eq!(
            ig.in_game.as_ref().map(|g| g.active_champion.as_str()),
            Some("Viego")
        );
        Ok(())
    }

    fn seed_item_set_routes(api: &FakeLocalApi, port: u16) {
        let base = format!("https://127.0.0.1:{port}");
        api.set(
            "GET",
            &format!("{base}/lol-summoner/v1/current-summoner"),
            200,
            r#"{"summonerId":777,"accountId":888}"#,
        );
        api.set(
            "GET",
            &format!("{base}/lol-item-sets/v1/item-sets/777/sets"),
            200,
            r#"{"accountId":888,"timestamp":1,"itemSets":[{"uid":"perso-1","title":"Perso"},{"uid":"scio-active-item-set","title":"Scio • Old"}]}"#,
        );
        api.set(
            "PUT",
            &format!("{base}/lol-item-sets/v1/item-sets/777/sets"),
            200,
            "{}",
        );
    }

    #[tokio::test]
    async fn item_set_import_merges_non_destructively_and_tracks_champ_state()
    -> Result<(), CoreError> {
        use crate::data::builtin::builtin_fallback_db;
        use crate::lcu::item_sets::{ItemSetBuildInput, SCIO_ITEM_SET_UID, build_scio_item_sets};
        use crate::meta::fallback::{NoopLcuRuneProvider, build_fallback_meta};
        use crate::meta::types::{LaneRole, MetaQuery};

        let dir = tempfile::tempdir()?;
        let lockfile = dir.path().join("lockfile");
        std::fs::write(&lockfile, "LeagueClient:99:53333:pw:https")?;
        let api = Arc::new(FakeLocalApi::default());
        seed_champ_select_routes(&api, 53333, 420);
        seed_item_set_routes(&api, 53333);

        let db = builtin_fallback_db();
        let mut coord =
            LiveConnectorCoordinator::new(Arc::<FakeLocalApi>::clone(&api), Some(lockfile), None);
        let snap = coord
            .poll_next(StateMachine::default().snapshot(), Some(&db))
            .await;
        let cs = snap
            .champ_select
            .as_ref()
            .ok_or(CoreError::OfflineCacheUnavailable)?;
        let query = MetaQuery {
            patch: String::from("offline"),
            champion_id: 103,
            champion_key: String::from("Ahri"),
            role: LaneRole::Mid,
            elo: crate::config::EloBracket::EmeraldPlus,
            opponent_id: Some(134),
        };
        let meta = build_fallback_meta(&query, Some(&db), &NoopLcuRuneProvider);
        let payload = build_scio_item_sets(&ItemSetBuildInput {
            cs,
            mode: GameMode::RankedSolo,
            meta: &meta,
            page_id: None,
            db: &db,
        })?;

        assert_eq!(
            coord.import_item_sets(&payload, Some(cs)).await?,
            "Scio • BURST AP"
        );
        let after = coord.poll_next(&snap, Some(&db)).await;
        assert!(
            after
                .champ_select
                .as_ref()
                .is_some_and(|s| s.item_set_imported)
        );

        let put = api
            .calls()
            .into_iter()
            .find(|c| c.method == "PUT" && c.url.ends_with("/lol-item-sets/v1/item-sets/777/sets"))
            .ok_or(CoreError::OfflineCacheUnavailable)?;
        let body = put.body.ok_or(CoreError::OfflineCacheUnavailable)?;
        assert!(body.contains(r#""uid":"perso-1""#) && body.contains(SCIO_ITEM_SET_UID));
        assert!(!body.contains("Scio • Old"));
        Ok(())
    }

    #[tokio::test]
    async fn spell_import_patches_exactly_two_keys_and_rejects_invalid_pairs()
    -> Result<(), CoreError> {
        let dir = tempfile::tempdir()?;
        let lockfile = dir.path().join("lockfile");
        std::fs::write(&lockfile, "LeagueClient:99:55555:pw:https")?;
        let api = Arc::new(FakeLocalApi::default());
        api.set(
            "PATCH",
            "https://127.0.0.1:55555/lol-champ-select/v1/session/my-selection",
            204,
            "",
        );
        let mut coord =
            LiveConnectorCoordinator::new(Arc::<FakeLocalApi>::clone(&api), Some(lockfile), None);

        for invalid in [[0, 14], [4, 0], [4, 4]] {
            assert!(matches!(
                coord.import_summoner_spells(invalid).await,
                Err(CoreError::InvalidSummonerSpells { .. })
            ));
        }
        assert!(api.calls().is_empty());

        coord.import_summoner_spells([4, 14]).await?;
        let calls = api.calls();
        assert!(matches!(calls.as_slice(), [call] if call.method == "PATCH"
                && call.body.as_deref() == Some(r#"{"spell1Id":4,"spell2Id":14}"#)));
        Ok(())
    }

    #[tokio::test]
    async fn imported_runes_keep_their_champion_after_a_champion_change() -> Result<(), CoreError> {
        let dir = tempfile::tempdir()?;
        let lockfile = dir.path().join("lockfile");
        std::fs::write(&lockfile, "LeagueClient:99:55556:secret:https")?;
        let api = Arc::new(FakeLocalApi::default());
        seed_champ_select_routes(&api, 55556, 420);
        seed_rune_routes(&api, 55556);
        let db = mini_db();
        let mut coord =
            LiveConnectorCoordinator::new(Arc::<FakeLocalApi>::clone(&api), Some(lockfile), None);
        let before = coord
            .poll_next(StateMachine::default().snapshot(), Some(&db))
            .await;
        let _ = coord
            .import_runes(&sample_rune_page(), before.champ_select.as_ref())
            .await?;

        api.set(
            "GET",
            "https://127.0.0.1:55556/lol-champ-select/v1/session",
            200,
            r#"{"localPlayerCellId":2,"myTeam":[{"cellId":2,"championId":234,"assignedPosition":"middle"}],"theirTeam":[{"cellId":7,"championId":134,"assignedPosition":"middle"}],"actions":[]}"#,
        );
        let after = coord.poll_next(&before, Some(&db)).await;
        let cs = after
            .champ_select
            .ok_or(CoreError::OfflineCacheUnavailable)?;
        assert!(!cs.runes_imported);
        let imported = cs
            .imported_runes
            .ok_or(CoreError::OfflineCacheUnavailable)?;
        assert_eq!(imported.champion_id, 103);
        assert_eq!(imported.perk_ids.len(), 9);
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
        api.set(
            "GET",
            LIVE_URL,
            200,
            &live_game_payload(700.0, 1450.0, 900.0, "CLASSIC", ""),
        );
        let active = coord.poll_next_with_live(&idle, Some(&db), false).await;
        assert_eq!(active.phase, AppPhase::InGame);
        assert!(api.calls().iter().any(|call| call.url == LIVE_URL));
        Ok(())
    }
}
