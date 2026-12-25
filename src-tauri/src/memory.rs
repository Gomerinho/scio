#![deny(unsafe_code)]

use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use scio_core::ai::types::{AdviceSource, DecisionAdvisor};
use scio_core::lcu::lobby::{Lobby, LobbyPlayer};
use scio_core::lcu::profile::{Rank, RiotId};
use scio_core::memory::audit::debrief;
use scio_core::memory::builds::{BuildReview, review};
use scio_core::memory::store::{MemoryStore, pool_suggestions};
use scio_core::memory::{
    HistoryGame, MatchDebrief, MatchRecord, PersonalStats, PoolSuggestion, PostGame,
};
use scio_core::state::AppPhase;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};
use tracing::{info, warn};

use crate::{AppController, resolve_active_db, resolve_ai_runtime};

const DEBRIEF_EVENT: &str = "scio://debrief";
const SUMMARY_TIMEOUT: Duration = Duration::from_secs(20);
pub(crate) const SUMMARY_HTTP_TIMEOUT: Duration = Duration::from_secs(18);

#[derive(Debug, Default)]
pub(crate) enum MemoryState {
    #[default]
    Unopened,
    Ready(MemoryStore),
    Unavailable,
}

fn with_memory_state<T>(
    memory: &Mutex<MemoryState>,
    path: &Path,
    f: impl FnOnce(&mut MemoryStore) -> Result<T, scio_core::error::CoreError>,
) -> Result<T, String> {
    let mut guard = memory
        .lock()
        .map_err(|_| String::from("mémoire locale verrouillée"))?;
    if matches!(*guard, MemoryState::Unopened) {
        *guard = open_store(path).map_or(MemoryState::Unavailable, MemoryState::Ready);
    }
    let MemoryState::Ready(store) = &mut *guard else {
        return Err(String::from("mémoire locale indisponible (voir les logs)"));
    };
    let result = f(store).map_err(|err| err.to_string());
    drop(guard);
    result
}

fn with_store<T>(
    controller: &AppController,
    f: impl FnOnce(&mut MemoryStore) -> Result<T, scio_core::error::CoreError>,
) -> Result<T, String> {
    with_memory_state(&controller.memory, &controller.memory_path, f)
}

async fn read_lobby(controller: &AppController) -> Result<Option<Lobby>, String> {
    let turn = controller.lobby_lock.lock().await;
    let mut reader = controller.coordinator.lock().await.lcu_reader();
    let lobby = reader.lobby().await.map_err(|err| err.to_string())?;
    if let Some(lobby) = &lobby {
        controller.coordinator.lock().await.keep_lobby(lobby);
        controller
            .with_runtime(|rt| {
                if rt.machine.snapshot().phase == AppPhase::InGame {
                    rt.recorder.note_lobby(lobby.clone());
                }
                Ok(())
            })
            .map_err(|err| err.to_string())?;
    }
    drop(turn);
    Ok(lobby)
}

pub(crate) fn read_lobby_in_background(app: &AppHandle, controller: &AppController) {
    let due = controller
        .with_runtime(|rt| {
            let in_game = rt.machine.snapshot().phase == AppPhase::InGame;
            Ok(in_game && rt.recorder.claim_lobby_read())
        })
        .unwrap_or(false);
    if !due {
        return;
    }
    let reader_app = app.clone();
    drop(tauri::async_runtime::spawn(async move {
        let ctrl = reader_app.state::<AppController>();
        match read_lobby(&ctrl).await {
            Ok(Some(lobby)) => info!(complete = lobby.complete, "rangs et groupes lus"),
            Ok(None) => warn!("rangs et groupes : session de jeu illisible"),
            Err(err) => warn!(%err, "rangs et groupes non lus"),
        }
    }));
}

pub(crate) async fn settle_finished_match(app: &AppHandle, controller: &AppController) {
    let waiting = controller
        .with_runtime(|rt| {
            Ok(rt.recorder.is_pending() && rt.machine.snapshot().phase != AppPhase::InGame)
        })
        .unwrap_or(false);
    if !waiting {
        return;
    }
    let fallback = controller
        .with_runtime(|rt| Ok(rt.recorder.history_fallback()))
        .unwrap_or_default();
    let (post, live) = {
        let mut coord = controller.coordinator.lock().await;
        let mut post = coord.post_game().await;
        if let (PostGame::Pending, Some(game_id)) = (&post, fallback) {
            match coord.finished_game(game_id).await {
                Ok(Some(stats)) => {
                    info!(game_id, "tableau relu dans l'historique du client");
                    post = PostGame::Ended(stats);
                }
                Ok(None) => {}
                Err(err) => warn!(%err, game_id, "détail de partie illisible"),
            }
        }
        (post, coord.live_outcome())
    };
    let settled = controller.with_runtime(|rt| {
        let db = rt
            .patch_db
            .as_ref()
            .map_or_else(crate::builtin_db, Arc::clone);
        Ok(rt
            .recorder
            .settle(&post, live, Some(db.as_ref()), now_epoch_ms()))
    });
    if let Ok(Some(record)) = settled {
        store_and_emit(app, controller, record);
    }
}

fn store_and_emit(app: &AppHandle, controller: &AppController, record: MatchRecord) {
    let saved = with_store(controller, |store| {
        let id = store.save_match(&record)?;
        store.match_by_id(id)
    });
    let stored = match saved {
        Ok(stored) => {
            info!(champion = %record.champion, outcome = ?record.outcome, "partie enregistrée en mémoire locale");
            stored
        }
        Err(err) => {
            warn!(%err, "impossible d'enregistrer la partie");
            None
        }
    };
    if let Err(err) = app.emit(DEBRIEF_EVENT, &debrief(stored.unwrap_or(record))) {
        warn!(%err, "impossible de diffuser le débrief");
    }
}

fn now_epoch_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|elapsed| i64::try_from(elapsed.as_millis()).ok())
        .unwrap_or_default()
}

#[tauri::command(async)]
pub(crate) fn get_latest_debrief(
    controller: State<'_, AppController>,
) -> Result<Option<MatchDebrief>, String> {
    Ok(with_store(&controller, |store| store.latest_match())?.map(debrief))
}

#[tauri::command(async)]
pub(crate) fn get_recent_matches(
    controller: State<'_, AppController>,
    limit: u32,
) -> Result<Vec<MatchRecord>, String> {
    with_store(&controller, |store| store.recent_matches(limit))
}

#[tauri::command(async)]
pub(crate) fn get_debrief(
    controller: State<'_, AppController>,
    match_id: i64,
) -> Result<Option<MatchDebrief>, String> {
    Ok(with_store(&controller, |store| store.match_by_id(match_id))?.map(debrief))
}

#[tauri::command(async)]
pub(crate) fn get_matchup_note(
    controller: State<'_, AppController>,
    champion: String,
    opponent: String,
) -> Result<String, String> {
    with_store(&controller, |store| store.note(&champion, &opponent))
}

#[tauri::command(async)]
pub(crate) fn list_noted_opponents(
    controller: State<'_, AppController>,
    champion: String,
) -> Result<Vec<String>, String> {
    with_store(&controller, |store| store.noted_opponents(&champion))
}

#[tauri::command]
pub(crate) fn save_matchup_note(
    controller: State<'_, AppController>,
    champion: String,
    opponent: String,
    note: String,
) -> Result<String, String> {
    with_store(&controller, |store| {
        store.set_note(&champion, &opponent, &note)
    })
}

#[tauri::command(async)]
pub(crate) fn get_personal_stats(
    controller: State<'_, AppController>,
) -> Result<PersonalStats, String> {
    with_store(&controller, |store| store.personal_stats())
}

const REVIEW_MATCHES: u32 = 200;

#[tauri::command(async)]
pub(crate) fn get_build_review(
    controller: State<'_, AppController>,
) -> Result<BuildReview, String> {
    let (_, _, db, _) = resolve_active_db(&controller)?;
    let records = with_store(&controller, |store| store.recent_matches(REVIEW_MATCHES))?;
    Ok(review(&records, &db))
}

#[tauri::command]
pub(crate) async fn import_match_history(
    controller: State<'_, AppController>,
) -> Result<Vec<PoolSuggestion>, String> {
    let (_, _, db, _) = resolve_active_db(&controller)?;
    let games = {
        let mut coord = controller.coordinator.lock().await;
        coord.match_history().await.map_err(|err| err.to_string())?
    };
    let imported = with_store(&controller, |store| store.import_history(&games, &db))?;
    info!(
        imported,
        fetched = games.len(),
        "historique LCU synchronisé"
    );
    Ok(pool_suggestions(&games, &db))
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ProfileView {
    riot_id: String,
    solo: Option<Rank>,
    flex: Option<Rank>,
    games: Vec<ProfileGame>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ProfileGame {
    #[serde(flatten)]
    game: HistoryGame,
    champion: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct LobbyView {
    game_id: i64,
    allies: Vec<LobbySeat>,
    enemies: Vec<LobbySeat>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct LobbySeat {
    #[serde(flatten)]
    player: LobbyPlayer,
    champion: String,
}

#[tauri::command]
pub(crate) async fn get_lobby(
    controller: State<'_, AppController>,
) -> Result<Option<LobbyView>, String> {
    let (_, _, db, _) = resolve_active_db(&controller)?;
    let lobby = read_lobby(&controller).await?;
    let seats = |players: Vec<LobbyPlayer>| -> Vec<LobbySeat> {
        players
            .into_iter()
            .map(|player| LobbySeat {
                champion: db
                    .champion_by_id(player.champion_id)
                    .map_or_default(|champion| champion.name.clone()),
                player,
            })
            .collect()
    };
    Ok(lobby.map(|lobby| LobbyView {
        game_id: lobby.game_id,
        allies: seats(lobby.allies),
        enemies: seats(lobby.enemies),
    }))
}

#[tauri::command]
pub(crate) async fn player_profile(
    controller: State<'_, AppController>,
    riot_id: Option<String>,
) -> Result<ProfileView, String> {
    let riot_id = riot_id
        .as_deref()
        .map(RiotId::parse)
        .transpose()
        .map_err(|err| err.to_string())?;
    let (_, _, db, _) = resolve_active_db(&controller)?;
    let profile = {
        let mut coord = controller.coordinator.lock().await;
        coord
            .player_profile(riot_id.as_ref())
            .await
            .map_err(|err| err.to_string())?
    };
    let games = profile
        .games
        .into_iter()
        .map(|game| ProfileGame {
            champion: db
                .champion_by_id(game.champion_id)
                .map_or_default(|champion| champion.name.clone()),
            game,
        })
        .collect();
    Ok(ProfileView {
        riot_id: profile.riot_id,
        solo: profile.solo,
        flex: profile.flex,
        games,
    })
}

#[tauri::command]
pub(crate) async fn summarize_debrief(
    controller: State<'_, AppController>,
    match_id: i64,
) -> Result<MatchDebrief, String> {
    let calls = controller.summary_lock.lock().await;
    let record = with_store(&controller, |store| store.match_by_id(match_id))?
        .ok_or_else(|| String::from("partie introuvable en mémoire locale"))?;
    let mut report = debrief(record);
    if report.record.lesson.is_some() {
        return Ok(report);
    }
    let (_, advisor) = resolve_ai_runtime(&controller, &controller.summary_http)?;
    let advisor: Box<dyn DecisionAdvisor> =
        advisor.ok_or_else(|| String::from("couche IA non configurée"))?;
    let lesson = tokio::time::timeout(SUMMARY_TIMEOUT, advisor.summarize_debrief(&report))
        .await
        .map_err(|_| String::from("synthèse IA trop longue, réessaie"))?
        .map_err(|err| err.to_string())?;
    if advisor.source() != AdviceSource::Mock {
        with_store(&controller, |store| store.set_lesson(match_id, &lesson))?;
    }
    drop(calls);
    report.record.lesson = Some(lesson);
    Ok(report)
}

fn open_store(path: &Path) -> Option<MemoryStore> {
    MemoryStore::open(path)
        .inspect_err(|err| warn!(%err, "mémoire locale indisponible"))
        .ok()
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::{MemoryState, with_memory_state};

    #[test]
    fn lazy_memory_opens_sqlite_on_first_use_and_stays_ready() -> Result<(), String> {
        let dir = std::env::temp_dir().join(format!("scio_test_lazy_mem_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let db_path = dir.join("memory.db");
        let state = Mutex::new(MemoryState::Unopened);

        let saved = with_memory_state(&state, &db_path, |store| {
            store.set_note("Ahri", "Syndra", "Garder le charme pour son E")
        })?;
        assert_eq!(saved, "Garder le charme pour son E");
        assert!(db_path.is_file());
        assert!(matches!(
            *state.lock().map_err(|_| String::from("lock"))?,
            MemoryState::Ready(_)
        ));

        let loaded = with_memory_state(&state, &db_path, |store| store.note("Ahri", "Syndra"))?;
        assert_eq!(loaded, "Garder le charme pour son E");
        let _ = std::fs::remove_dir_all(&dir);
        Ok(())
    }
}
