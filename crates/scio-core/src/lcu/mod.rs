pub mod item_set_sync;
pub mod item_sets;
pub mod lobby;
pub mod lockfile;
pub mod post_game;
pub mod profile;
pub mod records;
pub mod spells;
pub mod types;

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::Arc;

use serde::de::DeserializeOwned;

use crate::data::types::PatchDatabase;
use crate::engine::gold::normalize_role;
use crate::error::CoreError;
use crate::http::{HttpMethod, LocalApiClient, LocalRequest, LocalResponse};
use crate::lcu::item_sets::{LcuItemSetPayload, merge_item_sets_payload, now_epoch_ms};
use crate::lcu::lobby::{Lobby, SESSION_ENDPOINT, Scouted, SeatWire, SessionWire, build_lobby};
use crate::lcu::lockfile::{Lockfile, discover_lockfile, read_lockfile};
use crate::lcu::post_game::{
    EOG_ENDPOINT, EogWire, GameWire, HISTORY_ENDPOINT, HistoryWire, game_endpoint,
};
use crate::lcu::profile::{
    CURRENT_SUMMONER_ENDPOINT, PlayerProfile, RankedWire, RiotId, SummonerWire, history_endpoint,
    ranked_endpoint,
};
use crate::lcu::records::{PersonalRecord, parse_personal_records};
use crate::lcu::spells::{launch_imminent, local_spells, validate_spells};
use crate::lcu::types::{
    LcuAction, LcuChampSelectSession, LcuCurrentSummoner, LcuGameflowSession, LcuPerkPage,
    LcuPerkPageWrite, LcuTeamMember,
};
use crate::memory::{EogStats, HistoryGame, PostGame};
use crate::meta::types::RunePageRecommendation;
use crate::state::{ChampSelectState, DraftPick, GameMode};

const SCIO_PAGE_PREFIX: &str = "Scio •";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LcuPollResult {
    Disconnected,
    Client {
        game_mode: Option<GameMode>,
        raw_phase: String,
    },
    ChampSelect {
        game_mode: GameMode,
        state: Box<ChampSelectState>,
    },
    InProgress {
        game_mode: Option<GameMode>,
    },
}

#[derive(Debug, Clone)]
pub struct LcuClient {
    http: Arc<dyn LocalApiClient>,
    override_lockfile: Option<PathBuf>,
    cached: Option<(PathBuf, Lockfile)>,
    client_patch: Option<String>,
    lobby: Option<Lobby>,
}

impl LcuClient {
    #[must_use]
    pub fn new(http: Arc<dyn LocalApiClient>, override_lockfile: Option<PathBuf>) -> Self {
        Self {
            http,
            override_lockfile: override_lockfile.filter(|p| !p.as_os_str().is_empty()),
            cached: None,
            client_patch: None,
            lobby: None,
        }
    }

    pub fn set_override_lockfile(&mut self, path: Option<PathBuf>) {
        let normalized = path.filter(|p| !p.as_os_str().is_empty());
        if self.override_lockfile != normalized {
            self.override_lockfile = normalized;
            self.cached = None;
            self.client_patch = None;
        }
    }

    #[must_use]
    pub fn detected_client_patch(&self) -> Option<&str> {
        self.client_patch.as_deref()
    }

    fn refresh_lockfile(&mut self) -> Option<Lockfile> {
        if let Some((path, existing)) = &self.cached {
            if let Some(current) = read_lockfile(path) {
                if current != *existing {
                    self.cached = Some((path.clone(), current.clone()));
                    self.client_patch = None;
                }
                return Some(current);
            }
            self.cached = None;
            self.client_patch = None;
        }
        let discovered = discover_lockfile(self.override_lockfile.as_deref())?;
        let lockfile = discovered.1.clone();
        self.cached = Some(discovered);
        self.client_patch = None;
        Some(lockfile)
    }

    async fn send_lcu(
        &mut self,
        lockfile: &Lockfile,
        method: HttpMethod,
        endpoint: &str,
        json_body: Option<&str>,
    ) -> Result<LocalResponse, CoreError> {
        let url = format!("{}{endpoint}", lockfile.base_url());
        let response = self
            .http
            .send(LocalRequest {
                method,
                url: &url,
                basic_auth: Some(("riot", &lockfile.password)),
                json_body,
            })
            .await;
        match response {
            Ok(resp) if matches!(resp.status, 401 | 403) => {
                self.cached = None;
                Err(CoreError::LcuUnavailable {
                    reason: format!("authentification LCU refusée ({})", resp.status),
                })
            }
            Ok(resp) => Ok(resp),
            Err(err) => {
                self.cached = None;
                Err(err)
            }
        }
    }

    async fn get_optional_json<T: DeserializeOwned>(
        &mut self,
        lockfile: &Lockfile,
        endpoint: &str,
    ) -> Result<Option<T>, CoreError> {
        let resp = self
            .send_lcu(lockfile, HttpMethod::Get, endpoint, None)
            .await?;
        if resp.status == 404 {
            return Ok(None);
        }
        if !(200..300).contains(&resp.status) {
            return Err(CoreError::Http {
                url: endpoint.to_owned(),
                message: format!("statut LCU {}", resp.status),
            });
        }
        let parsed = serde_json::from_str::<T>(&resp.body)?;
        Ok(Some(parsed))
    }

    async fn fetch_phase(&mut self) -> Option<(Lockfile, String)> {
        let lockfile = self.refresh_lockfile()?;
        match self
            .get_optional_json::<String>(&lockfile, "/lol-gameflow/v1/gameflow-phase")
            .await
        {
            Ok(Some(phase)) => Some((lockfile, phase)),
            Ok(None) => Some((lockfile, String::from("None"))),
            Err(_) => {
                let retry_lf = self.refresh_lockfile()?;
                if retry_lf == lockfile {
                    return None;
                }
                let phase = self
                    .get_optional_json::<String>(&retry_lf, "/lol-gameflow/v1/gameflow-phase")
                    .await
                    .ok()??;
                Some((retry_lf, phase))
            }
        }
    }

    pub async fn poll(&mut self, db: Option<&PatchDatabase>) -> LcuPollResult {
        let Some((lockfile, phase)) = self.fetch_phase().await else {
            self.client_patch = None;
            return LcuPollResult::Disconnected;
        };

        if self.client_patch.is_none()
            && let Ok(Some(version)) = self
                .get_optional_json::<String>(&lockfile, "/lol-patch/v1/game-version")
                .await
        {
            let trimmed = version.trim();
            if !trimmed.is_empty() {
                self.client_patch = Some(trimmed.to_owned());
            }
        }

        let session_mode = self
            .get_optional_json::<LcuGameflowSession>(&lockfile, "/lol-gameflow/v1/session")
            .await
            .ok()
            .flatten()
            .and_then(|session| resolve_game_mode(&session));

        match phase.as_str() {
            "ChampSelect" => {
                let game_mode = session_mode.unwrap_or(GameMode::NormalDraft);
                match self
                    .get_optional_json::<LcuChampSelectSession>(
                        &lockfile,
                        "/lol-champ-select/v1/session",
                    )
                    .await
                {
                    Ok(Some(cs)) => LcuPollResult::ChampSelect {
                        game_mode,
                        state: Box::new(normalize_champ_select(&cs, game_mode, db, now_epoch_ms())),
                    },
                    _ => LcuPollResult::Client {
                        game_mode: session_mode,
                        raw_phase: phase,
                    },
                }
            }
            "GameStart" | "InProgress" | "Reconnect" => LcuPollResult::InProgress {
                game_mode: session_mode,
            },
            _ => LcuPollResult::Client {
                game_mode: session_mode,
                raw_phase: phase,
            },
        }
    }

    pub async fn post_game(&mut self) -> PostGame {
        let Some((lockfile, phase)) = self.fetch_phase().await else {
            return PostGame::Pending;
        };
        if matches!(phase.as_str(), "GameStart" | "InProgress" | "Reconnect") {
            return PostGame::Playing;
        }
        match self
            .get_optional_json::<EogWire>(&lockfile, EOG_ENDPOINT)
            .await
        {
            Ok(Some(wire)) => wire.into_stats().map_or(PostGame::Pending, PostGame::Ended),
            _ => PostGame::Pending,
        }
    }

    pub async fn finished_game(&mut self, game_id: i64) -> Result<Option<EogStats>, CoreError> {
        let Some(lockfile) = self.refresh_lockfile() else {
            return Ok(None);
        };
        let Some(me) = self
            .get_optional_json::<SummonerWire>(&lockfile, CURRENT_SUMMONER_ENDPOINT)
            .await?
        else {
            return Ok(None);
        };
        Ok(self
            .get_optional_json::<GameWire>(&lockfile, &game_endpoint(game_id))
            .await?
            .and_then(|game| game.into_stats(&me.puuid)))
    }

    pub async fn match_history(&mut self) -> Result<Vec<HistoryGame>, CoreError> {
        let lockfile = self
            .refresh_lockfile()
            .ok_or_else(|| CoreError::LcuUnavailable {
                reason: String::from("lockfile introuvable (client LoL fermé)"),
            })?;
        let wire: HistoryWire = self
            .get_optional_json(&lockfile, HISTORY_ENDPOINT)
            .await?
            .ok_or_else(|| CoreError::LcuUnavailable {
                reason: String::from("historique des parties indisponible"),
            })?;
        Ok(wire.into_games())
    }

    pub async fn player_profile(
        &mut self,
        riot_id: Option<&RiotId>,
    ) -> Result<PlayerProfile, CoreError> {
        let lockfile = self
            .refresh_lockfile()
            .ok_or_else(|| CoreError::LcuUnavailable {
                reason: String::from("lockfile introuvable (client LoL fermé)"),
            })?;
        let lookup = riot_id.map_or_else(
            || String::from(CURRENT_SUMMONER_ENDPOINT),
            RiotId::lookup_endpoint,
        );
        let summoner = self
            .get_optional_json::<SummonerWire>(&lockfile, &lookup)
            .await?
            .filter(|summoner| !summoner.puuid.is_empty())
            .ok_or_else(|| {
                riot_id.map_or_else(
                    || CoreError::LcuUnavailable {
                        reason: String::from("invocateur courant introuvable dans le client LoL"),
                    },
                    |id| CoreError::PlayerNotFound {
                        riot_id: id.to_string(),
                    },
                )
            })?;
        let ranked: RankedWire = self
            .get_optional_json(&lockfile, &ranked_endpoint(&summoner.puuid))
            .await?
            .unwrap_or_default();
        let history: HistoryWire = self
            .get_optional_json(&lockfile, &history_endpoint(&summoner.puuid))
            .await?
            .unwrap_or_default();
        Ok(summoner.into_profile(&ranked, history.into_games()))
    }

    pub async fn lobby(&mut self) -> Result<Option<Lobby>, CoreError> {
        let Some((lockfile, phase)) = self.fetch_phase().await else {
            return Err(CoreError::LcuUnavailable {
                reason: String::from("lockfile introuvable (client LoL fermé)"),
            });
        };
        if !matches!(phase.as_str(), "GameStart" | "InProgress" | "Reconnect") {
            return Ok(None);
        }
        let Some(teams) = self
            .get_optional_json::<SessionWire>(&lockfile, SESSION_ENDPOINT)
            .await?
            .and_then(SessionWire::into_teams)
        else {
            return Ok(None);
        };
        if let Some(lobby) = self.lobby.as_ref().filter(|l| l.game_id == teams.game_id) {
            return Ok(Some(lobby.clone()));
        }
        let me = self
            .get_optional_json::<SummonerWire>(&lockfile, CURRENT_SUMMONER_ENDPOINT)
            .await?
            .unwrap_or_default();
        let mut scouted: [Vec<Scouted>; 2] = [Vec::new(), Vec::new()];
        for (side, seats) in scouted.iter_mut().zip(teams.seats) {
            for seat in seats {
                side.push(self.scout(&lockfile, seat, teams.flex).await);
            }
        }
        let lobby = build_lobby(teams.game_id, &me.puuid, scouted);
        self.keep_lobby(&lobby);
        Ok(Some(lobby))
    }

    pub fn keep_lobby(&mut self, lobby: &Lobby) {
        if lobby.complete {
            self.lobby = Some(lobby.clone());
        }
    }

    async fn scout(&mut self, lockfile: &Lockfile, seat: SeatWire, flex: bool) -> Scouted {
        let Some(puuid) = seat.puuid().map(str::to_owned) else {
            return Scouted {
                seat,
                rank: None,
                rank_read: false,
                recent_games: None,
            };
        };
        let ranked = self
            .get_optional_json::<RankedWire>(lockfile, &ranked_endpoint(&puuid))
            .await
            .ok()
            .flatten();
        let history = self
            .get_optional_json::<HistoryWire>(lockfile, &history_endpoint(&puuid))
            .await
            .ok()
            .flatten();
        Scouted {
            seat,
            rank_read: ranked.is_some(),
            rank: ranked.and_then(|wire| if flex { wire.flex() } else { wire.solo() }),
            recent_games: history.map(|wire| wire.game_ids()),
        }
    }

    pub async fn import_runes(
        &mut self,
        page: &RunePageRecommendation,
    ) -> Result<String, CoreError> {
        let perks = collect_valid_perks(page)?;
        let lockfile = self
            .refresh_lockfile()
            .ok_or_else(|| CoreError::LcuUnavailable {
                reason: String::from("lockfile introuvable (client LoL fermé)"),
            })?;

        let pages: Vec<LcuPerkPage> = self
            .get_optional_json(&lockfile, "/lol-perks/v1/pages")
            .await?
            .unwrap_or_default();
        let scio_page = pages
            .iter()
            .find(|p| p.is_editable && p.is_deletable && p.name.starts_with(SCIO_PAGE_PREFIX));
        let formatted_name = format_scio_page_name(&page.name);
        let payload = LcuPerkPageWrite {
            id: scio_page.map(|p| p.id),
            name: formatted_name.clone(),
            primary_style_id: page.primary_style_id,
            sub_style_id: page.sub_style_id,
            selected_perk_ids: perks,
            current: true,
            is_temporary: scio_page.is_none_or(|p| p.is_temporary),
        };
        let body = serde_json::to_string(&payload)?;
        let (method, endpoint) = scio_page.map_or_else(
            || (HttpMethod::Post, String::from("/lol-perks/v1/pages")),
            |p| (HttpMethod::Put, format!("/lol-perks/v1/pages/{}", p.id)),
        );
        let resp = self
            .send_lcu(&lockfile, method, &endpoint, Some(&body))
            .await?;
        if !(200..300).contains(&resp.status) {
            return Err(CoreError::Http {
                url: endpoint,
                message: format!("écriture de la page de runes refusée ({})", resp.status),
            });
        }
        Ok(formatted_name)
    }

    pub async fn import_summoner_spells(&mut self, spells: [u32; 2]) -> Result<(), CoreError> {
        validate_spells(spells)?;
        let lockfile = self
            .refresh_lockfile()
            .ok_or_else(|| CoreError::LcuUnavailable {
                reason: String::from("lockfile introuvable (client LoL fermé)"),
            })?;
        let endpoint = "/lol-champ-select/v1/session/my-selection";
        let body = format!(r#"{{"spell1Id":{},"spell2Id":{}}}"#, spells[0], spells[1]);
        let resp = self
            .send_lcu(&lockfile, HttpMethod::Patch, endpoint, Some(&body))
            .await?;
        if !(200..300).contains(&resp.status) {
            return Err(CoreError::Http {
                url: endpoint.to_owned(),
                message: format!("import des sorts refusé ({})", resp.status),
            });
        }
        Ok(())
    }

    pub async fn personal_records(&mut self) -> Result<BTreeMap<u32, PersonalRecord>, CoreError> {
        let lockfile = self
            .refresh_lockfile()
            .ok_or_else(|| CoreError::LcuUnavailable {
                reason: String::from("lockfile introuvable (client LoL fermé)"),
            })?;
        let endpoint =
            "/lol-match-history/v1/products/lol/current-summoner/matches?begIndex=0&endIndex=49";
        let resp = self
            .send_lcu(&lockfile, HttpMethod::Get, endpoint, None)
            .await?;
        if !(200..300).contains(&resp.status) {
            return Err(CoreError::Http {
                url: endpoint.to_owned(),
                message: format!("historique de parties indisponible ({})", resp.status),
            });
        }
        parse_personal_records(&resp.body)
    }

    pub async fn import_item_sets(
        &mut self,
        item_sets: &[LcuItemSetPayload],
    ) -> Result<String, CoreError> {
        if item_sets.is_empty()
            || item_sets
                .iter()
                .any(|set| set.blocks.is_empty() || set.associated_champions.is_empty())
        {
            return Err(CoreError::InvalidItemSet {
                reason: String::from("set d'items vide ou champion manquant"),
            });
        }
        let lockfile = self
            .refresh_lockfile()
            .ok_or_else(|| CoreError::LcuUnavailable {
                reason: String::from("lockfile introuvable (client LoL fermé)"),
            })?;
        let summoner: LcuCurrentSummoner = self
            .get_optional_json(&lockfile, CURRENT_SUMMONER_ENDPOINT)
            .await?
            .ok_or_else(|| CoreError::LcuUnavailable {
                reason: String::from("invocateur courant introuvable dans le client LoL"),
            })?;
        let summoner_id = summoner
            .summoner_id
            .filter(|&id| id > 0)
            .or_else(|| summoner.account_id.filter(|&id| id > 0))
            .unwrap_or(0);
        if summoner_id == 0 {
            return Err(CoreError::LcuUnavailable {
                reason: String::from("identifiant d'invocateur LCU manquant"),
            });
        }
        let account_id = summoner
            .account_id
            .filter(|&id| id > 0)
            .unwrap_or(summoner_id);

        let endpoint = format!("/lol-item-sets/v1/item-sets/{summoner_id}/sets");
        let existing: serde_json::Value = self
            .get_optional_json(&lockfile, &endpoint)
            .await?
            .ok_or_else(|| CoreError::LcuUnavailable {
                reason: String::from("sets d'items illisibles dans le client LoL"),
            })?;
        let merged = merge_item_sets_payload(existing, account_id, item_sets, now_epoch_ms())?;
        let body = serde_json::to_string(&merged)?;
        let resp = self
            .send_lcu(&lockfile, HttpMethod::Put, &endpoint, Some(&body))
            .await?;
        if !(200..300).contains(&resp.status) {
            return Err(CoreError::Http {
                url: endpoint,
                message: format!("import set d'items refusé ({})", resp.status),
            });
        }
        let titles: Vec<&str> = item_sets.iter().map(|set| set.title.as_str()).collect();
        Ok(titles.join(", "))
    }
}

#[must_use]
pub fn resolve_game_mode(session: &LcuGameflowSession) -> Option<GameMode> {
    let data = session.game_data.as_ref()?;
    if let Some(queue) = &data.queue {
        if let Some(mode) = mode_from_queue_id(queue.id) {
            return Some(mode);
        }
        for label in [
            queue.game_mode.as_deref(),
            queue.queue_type.as_deref(),
            queue.name.as_deref(),
        ]
        .into_iter()
        .flatten()
        {
            if let Some(mode) = mode_from_label(label) {
                return Some(mode);
            }
        }
    }
    data.game_mode.as_deref().and_then(mode_from_label)
}

const fn mode_from_queue_id(queue_id: i64) -> Option<GameMode> {
    match queue_id {
        420 => Some(GameMode::RankedSolo),
        440 => Some(GameMode::RankedFlex),
        400 | 430 | 480 | 490 => Some(GameMode::NormalDraft),
        450 => Some(GameMode::Aram),
        2400 => Some(GameMode::AramMayhem),
        _ => None,
    }
}

fn mode_from_label(raw: &str) -> Option<GameMode> {
    let upper = raw.trim().to_ascii_uppercase();
    if upper == "KIWI" || upper.contains("MAYHEM") {
        return Some(GameMode::AramMayhem);
    }
    if upper.contains("ARAM") {
        return Some(GameMode::Aram);
    }
    if upper.contains("FLEX") {
        return Some(GameMode::RankedFlex);
    }
    if upper.contains("SOLO") {
        return Some(GameMode::RankedSolo);
    }
    if upper == "CLASSIC" || upper.contains("DRAFT") {
        return Some(GameMode::NormalDraft);
    }
    None
}

#[must_use]
pub fn normalize_champ_select(
    session: &LcuChampSelectSession,
    mode: GameMode,
    db: Option<&PatchDatabase>,
    now_ms: u64,
) -> ChampSelectState {
    let flat_actions: Vec<&LcuAction> = session.actions.iter().flatten().collect();
    let default_role = default_role_for_mode(mode);

    let local_member = session
        .my_team
        .iter()
        .find(|m| m.cell_id == session.local_player_cell_id);
    let local_champion_id =
        local_member.map_or(0, |m| resolve_member_champion_id(m, &flat_actions, true));
    let local_champion = resolve_champion_name(local_champion_id, db);
    let assigned_role = local_member.map_or_else(
        || String::from(default_role),
        |m| map_assigned_role(&m.assigned_position, default_role),
    );

    let allies = collect_allies(session, &flat_actions, default_role, db);
    let enemies_with_ids = collect_enemies(session, &flat_actions, default_role, db);

    let (detected_opponent_id, detected_opponent) =
        detect_opponent(&assigned_role, mode, &enemies_with_ids);
    let enemies = enemies_with_ids.into_iter().map(|(_, pick)| pick).collect();
    let bans = collect_bans(&flat_actions, db);
    let rune_page_name = build_rune_page_label(&local_champion, &detected_opponent);

    ChampSelectState {
        local_champion,
        local_champion_id,
        assigned_role,
        detected_opponent,
        detected_opponent_id,
        rune_page_name,
        runes_imported: false,
        item_set_name: String::new(),
        item_set_imported: false,
        item_set_page_id: None,
        allies,
        enemies,
        bans,
        bench: session
            .bench_champions
            .iter()
            .map(|bench| bench.champion_id)
            .filter(|&id| id > 0)
            .collect(),
        spells: local_spells(session),
        launch_imminent: launch_imminent(session.timer.as_ref(), now_ms),
        imported_runes: None,
    }
}

fn collect_allies(
    session: &LcuChampSelectSession,
    actions: &[&LcuAction],
    default_role: &str,
    db: Option<&PatchDatabase>,
) -> Vec<DraftPick> {
    session
        .my_team
        .iter()
        .map(|m| {
            let champ_id = resolve_member_champion_id(m, actions, true);
            DraftPick {
                role: map_assigned_role(&m.assigned_position, default_role),
                champion: resolve_champion_name(champ_id, db),
                is_local_player: m.cell_id == session.local_player_cell_id,
            }
        })
        .collect()
}

fn collect_enemies(
    session: &LcuChampSelectSession,
    actions: &[&LcuAction],
    default_role: &str,
    db: Option<&PatchDatabase>,
) -> Vec<(u32, DraftPick)> {
    session
        .their_team
        .iter()
        .filter_map(|m| {
            let champ_id = resolve_member_champion_id(m, actions, false);
            (champ_id > 0).then(|| {
                (
                    champ_id,
                    DraftPick {
                        role: map_assigned_role(&m.assigned_position, default_role),
                        champion: resolve_champion_name(champ_id, db),
                        is_local_player: false,
                    },
                )
            })
        })
        .collect()
}

fn resolve_member_champion_id(
    member: &LcuTeamMember,
    actions: &[&LcuAction],
    include_intent: bool,
) -> u32 {
    if member.champion_id > 0 {
        return member.champion_id;
    }
    if let Some(action) = actions.iter().rev().find(|act| {
        act.action_type.eq_ignore_ascii_case("pick")
            && act.actor_cell_id == member.cell_id
            && act.champion_id > 0
            && (include_intent || act.completed || act.is_in_progress)
    }) {
        return action.champion_id;
    }
    if include_intent {
        member.champion_pick_intent
    } else {
        0
    }
}

const fn default_role_for_mode(mode: GameMode) -> &'static str {
    match mode {
        GameMode::Aram => "ARAM",
        GameMode::AramMayhem => "MAYHEM",
        GameMode::RankedSolo | GameMode::RankedFlex | GameMode::NormalDraft => "FLEX",
    }
}

fn map_assigned_role(raw: &str, fallback: &str) -> String {
    let norm = normalize_role(raw);
    if norm.is_empty() {
        String::from(fallback)
    } else {
        String::from(norm)
    }
}

fn resolve_champion_name(champion_id: u32, db: Option<&PatchDatabase>) -> String {
    if champion_id == 0 {
        return String::from("En attente");
    }
    db.and_then(|database| database.champion_by_id(champion_id))
        .map_or_else(|| format!("Champion #{champion_id}"), |c| c.name.clone())
}

fn detect_opponent(
    assigned_role: &str,
    mode: GameMode,
    enemies: &[(u32, DraftPick)],
) -> (Option<u32>, String) {
    if matches!(mode, GameMode::Aram | GameMode::AramMayhem) {
        return (None, String::from("Composition adverse"));
    }
    let norm_local = normalize_role(assigned_role);
    if !norm_local.is_empty()
        && let Some((id, pick)) = enemies
            .iter()
            .find(|(_, p)| normalize_role(&p.role) == norm_local)
    {
        return (Some(*id), pick.champion.clone());
    }
    enemies.first().map_or_else(
        || (None, String::from("En attente")),
        |(id, pick)| (Some(*id), pick.champion.clone()),
    )
}

fn collect_bans(actions: &[&LcuAction], db: Option<&PatchDatabase>) -> Vec<String> {
    let mut seen = BTreeSet::new();
    let mut bans = Vec::new();
    for action in actions {
        if action.action_type.eq_ignore_ascii_case("ban")
            && action.completed
            && action.champion_id > 0
            && seen.insert(action.champion_id)
        {
            bans.push(resolve_champion_name(action.champion_id, db));
        }
    }
    bans
}

fn build_rune_page_label(local_champ: &str, opponent: &str) -> String {
    if local_champ == "En attente" {
        return String::from("Scio • En attente de champion");
    }
    if opponent == "En attente" || opponent == "Composition adverse" {
        return format!("Scio • {local_champ}");
    }
    format!("Scio • {local_champ} vs {opponent}")
}

pub fn collect_valid_perks(page: &RunePageRecommendation) -> Result<Vec<u32>, CoreError> {
    if page.primary_style_id == 0
        || page.sub_style_id == 0
        || page.primary_style_id == page.sub_style_id
    {
        return Err(CoreError::InvalidRunePage {
            reason: String::from("arbres de runes principal et secondaire invalides ou identiques"),
        });
    }
    let mut perks = page.selected_perk_ids.clone();
    if perks.len() == 6 {
        if page.stat_shard_ids.len() != 3 {
            return Err(CoreError::InvalidRunePage {
                reason: format!("3 éclats attendus, reçu {}", page.stat_shard_ids.len()),
            });
        }
        perks.extend_from_slice(&page.stat_shard_ids);
    }
    if perks.len() != 9 || perks.contains(&0) {
        return Err(CoreError::InvalidRunePage {
            reason: format!(
                "9 runes attendues (6 runes + 3 éclats), reçu {}",
                perks.len()
            ),
        });
    }
    let unique_runes: BTreeSet<u32> = perks[..6].iter().copied().collect();
    if unique_runes.len() != 6 {
        return Err(CoreError::InvalidRunePage {
            reason: String::from("runes en double détectées dans la page"),
        });
    }
    Ok(perks)
}

fn format_scio_page_name(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::from("Scio • Runes");
    }
    if trimmed.starts_with(SCIO_PAGE_PREFIX) {
        return trimmed.to_owned();
    }
    format!("{SCIO_PAGE_PREFIX} {trimmed}")
}
