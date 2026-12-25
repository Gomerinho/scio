#![deny(unsafe_code)]

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use scio_core::augment_vision::watch::DetectedAugments;
use scio_core::config::{AppConfig, DataSourceMode};
use scio_core::connector::{LiveConnectorCoordinator, apply_live_snapshot};
use scio_core::data::types::PatchDatabase;
use scio_core::data::{DataSyncStatus, PatchSyncOutcome, SyncSource, patches_same_cycle};
use scio_core::http::{LocalApiClient, LoopbackHttpClient};
use scio_core::lcu::item_set_sync::{DraftOverrides, ItemSetKey};
use scio_core::lcu::item_sets::ImportItemSetRequest;
use scio_core::meta::types::{LaneRole, MetaQuery};
use scio_core::replay::{RecordingLocalClient, requested_replays_dir};
use scio_core::state::{AppPhase, AppSnapshot, ChampSelectState};
use tauri::{AppHandle, Manager};
use tokio::sync::Notify;
use tokio::time::sleep;
use tracing::{debug, info, warn};

use crate::{
    AppController, builtin_db, emit_build_choice, emit_snapshot, ensure_cached_db,
    import_live_item_set, memory, preload_meta, read_champ_select_import_state, window,
};

const ACTIVE_POLL_INTERVAL: Duration = Duration::from_secs(1);
const CLIENT_POLL_INTERVAL: Duration = Duration::from_secs(2);
const IDLE_POLL_INTERVAL: Duration = Duration::from_secs(3);
const INITIAL_SYNC_DELAY: Duration = Duration::from_secs(3);
const ITEM_SET_RETRY_DELAY: Duration = Duration::from_secs(10);
const PATCH_REFRESH_INTERVAL: Duration = Duration::from_hours(6);
const LOCAL_HTTP_TIMEOUT: Duration = Duration::from_millis(900);

pub(crate) fn effective_data_source(config: &AppConfig) -> DataSourceMode {
    if let Ok(raw) = std::env::var("SCIO_MOCK") {
        let lower = raw.trim().to_ascii_lowercase();
        if matches!(lower.as_str(), "1" | "true" | "yes") {
            return DataSourceMode::Mock;
        }
        if matches!(lower.as_str(), "0" | "false" | "no") {
            return DataSourceMode::Live;
        }
    }
    config.data_source
}

pub(crate) fn build_coordinator(config: &AppConfig) -> Result<LiveConnectorCoordinator, String> {
    let loopback: Arc<dyn LocalApiClient> =
        Arc::new(LoopbackHttpClient::new(LOCAL_HTTP_TIMEOUT).map_err(|err| err.to_string())?);
    let override_lockfile = optional_lockfile_path(&config.lcu_lockfile_path);
    let live_base_url = std::env::var("SCIO_LIVE_CLIENT_URL")
        .ok()
        .filter(|raw| !raw.trim().is_empty());
    let http: Arc<dyn LocalApiClient> =
        match requested_replays_dir().filter(|_| live_base_url.is_none()) {
            Some(dir) => Arc::new(RecordingLocalClient::new(loopback, dir)),
            None => loopback,
        };
    Ok(LiveConnectorCoordinator::new(
        http,
        override_lockfile,
        live_base_url,
    ))
}

pub(crate) fn optional_lockfile_path(raw: &str) -> Option<PathBuf> {
    let trimmed = raw.trim();
    (!trimmed.is_empty()).then(|| PathBuf::from(trimmed))
}

const fn poll_interval_for(phase: AppPhase, has_live_override: bool) -> Duration {
    if has_live_override {
        return ACTIVE_POLL_INTERVAL;
    }
    match phase {
        AppPhase::InGame | AppPhase::ChampSelect => ACTIVE_POLL_INTERVAL,
        AppPhase::Client => CLIENT_POLL_INTERVAL,
        AppPhase::Idle => IDLE_POLL_INTERVAL,
    }
}

pub(crate) fn spawn_poller(app: AppHandle, poller_notify: Arc<Notify>) {
    let has_live_override =
        std::env::var("SCIO_LIVE_CLIENT_URL").is_ok_and(|raw| !raw.trim().is_empty());
    drop(tauri::async_runtime::spawn(async move {
        loop {
            let Some(phase) = poll_once(&app, has_live_override).await else {
                poller_notify.notified().await;
                continue;
            };
            let delay = poll_interval_for(phase, has_live_override);
            tokio::select! {
                () = poller_notify.notified() => {}
                () = sleep(delay) => {}
            }
        }
    }));
}

fn should_sync_patch_now(app: &AppHandle) -> bool {
    if !app.webview_windows().is_empty() {
        return true;
    }
    app.try_state::<AppController>().is_some_and(|controller| {
        controller
            .with_runtime(|rt| Ok(rt.machine.snapshot().phase != AppPhase::Idle))
            .unwrap_or(false)
    })
}

pub(crate) fn spawn_patch_sync_loop(app: AppHandle, sync_notify: Arc<Notify>) {
    drop(tauri::async_runtime::spawn(async move {
        let mut first_run = true;
        loop {
            if !should_sync_patch_now(&app) {
                sync_notify.notified().await;
                continue;
            }
            if first_run {
                first_run = false;
                sleep(INITIAL_SYNC_DELAY).await;
            }
            let controller = app.state::<AppController>();
            let sync_guard = controller.patch_sync_lock.lock().await;
            let res = sync_patch_if_needed_locked(&controller).await;
            drop(sync_guard);
            match res {
                Ok(AutoSyncState::Updated(status)) => {
                    info!(patch = %status.patch, source = ?status.source, "synchronisation auto patch terminée");
                    if status.source != SyncSource::OfflineCacheFallback {
                        crate::explorer::spawn_pool_prefetch(&app);
                    }
                }
                Ok(AutoSyncState::UpToDate) => crate::explorer::spawn_pool_prefetch(&app),
                Ok(AutoSyncState::Offline) => {
                    debug!("synchronisation auto patch ignorée hors-ligne");
                }
                Err(err) => warn!(%err, "synchronisation auto patch reportée"),
            }
            sleep(PATCH_REFRESH_INTERVAL).await;
        }
    }));
}

enum AutoSyncState {
    Updated(DataSyncStatus),
    UpToDate,
    Offline,
}

fn commit_patch_db(
    controller: &AppController,
    db: PatchDatabase,
    status: DataSyncStatus,
) -> Result<DataSyncStatus, String> {
    controller
        .with_runtime(|rt| {
            rt.patch_db = Some(Arc::new(db));
            rt.patch_status = Some(status.clone());
            rt.cached_meta.clear();
            Ok(())
        })
        .map_err(|err| err.to_string())?;
    Ok(status)
}

pub(crate) async fn sync_patch_now(
    controller: &AppController,
    preferred_patch: Option<&str>,
) -> Result<DataSyncStatus, String> {
    let sync_guard = controller.patch_sync_lock.lock().await;
    let res = sync_patch_locked(controller, preferred_patch).await;
    drop(sync_guard);
    res
}

async fn sync_patch_if_needed_locked(controller: &AppController) -> Result<AutoSyncState, String> {
    let loaded = controller
        .with_runtime(|rt| Ok(rt.patch_db.as_ref().map(Arc::clone)))
        .ok()
        .flatten();
    let outcome = controller
        .sync_service
        .sync_if_needed(None, loaded.as_deref())
        .await
        .map_err(|err| err.to_string())?;
    match outcome {
        PatchSyncOutcome::Updated(synced) => {
            let (db, status) = *synced;
            Ok(AutoSyncState::Updated(commit_patch_db(
                controller, db, status,
            )?))
        }
        PatchSyncOutcome::UpToDate => Ok(AutoSyncState::UpToDate),
        PatchSyncOutcome::OfflineKeptLoaded => Ok(AutoSyncState::Offline),
    }
}

async fn sync_patch_locked(
    controller: &AppController,
    preferred_patch: Option<&str>,
) -> Result<DataSyncStatus, String> {
    let (db, status) = controller
        .sync_service
        .sync(preferred_patch)
        .await
        .map_err(|err| err.to_string())?;
    commit_patch_db(controller, db, status)
}

async fn run_poll_step(
    controller: &AppController,
    current: &AppSnapshot,
    db: Option<&PatchDatabase>,
    probe_live: bool,
) -> (AppSnapshot, Option<String>) {
    let mut coord = controller.coordinator.lock().await;
    let next = coord.poll_next_with_live(current, db, probe_live).await;
    let patch = coord.detected_client_patch().map(str::to_owned);
    drop(coord);
    (next, patch)
}

async fn poll_once(app: &AppHandle, has_live_override: bool) -> Option<AppPhase> {
    let controller = app.state::<AppController>();
    let (mode, current, active_db) = controller
        .with_runtime(|rt| {
            let snap = rt.machine.snapshot();
            let db = match (&rt.patch_db, snap.phase) {
                (Some(loaded), _) => Some(Arc::clone(loaded)),
                (None, AppPhase::Idle) => None,
                (None, _) => Some(builtin_db()),
            };
            Ok((rt.active_data_source, snap.clone(), db))
        })
        .ok()?;

    if mode != DataSourceMode::Live {
        return None;
    }

    let probe_live = has_live_override
        || current.phase == AppPhase::InGame
        || window::win32::may_have_live_game();

    let (mut next, mut client_patch) =
        run_poll_step(&controller, &current, active_db.as_deref(), probe_live).await;

    if next.phase != AppPhase::Idle && active_db.is_none() {
        let warm_app = app.clone();
        let loaded = tauri::async_runtime::spawn_blocking(move || {
            let ctrl = warm_app.state::<AppController>();
            ensure_cached_db(&ctrl)
        })
        .await
        .ok()
        .flatten();
        if matches!(next.phase, AppPhase::ChampSelect | AppPhase::InGame) {
            let resolved = loaded.unwrap_or_else(builtin_db);
            (next, client_patch) =
                run_poll_step(&controller, &current, Some(resolved.as_ref()), probe_live).await;
        }
    }

    let next_phase = next.phase;
    if current.phase == AppPhase::Idle && next_phase != AppPhase::Idle {
        preload_meta(app);
    }

    if let Some(detected_patch) = client_patch {
        maybe_trigger_lcu_patch_sync(app, &controller, &detected_patch);
    }

    apply_and_emit_live(app, &controller, next).await;
    memory::read_lobby_in_background(app, &controller);
    memory::settle_finished_match(app, &controller).await;
    maybe_auto_import_item_set(app, &controller);
    Some(next_phase)
}

pub(crate) fn claim_auto_item_set_import(
    controller: &AppController,
) -> Option<(ItemSetKey, Option<String>)> {
    controller
        .with_runtime(|rt| {
            let snap = rt.machine.snapshot();
            let in_live_champ_select = rt.active_data_source == DataSourceMode::Live
                && !snap.is_mock
                && snap.phase == AppPhase::ChampSelect;
            if !in_live_champ_select {
                rt.item_set_sync.leave_champ_select();
                rt.draft_overrides = (0, DraftOverrides::default());
                return Ok(None);
            }
            let overrides = match (&rt.draft_overrides, snap.champ_select.as_ref()) {
                ((champion_id, overrides), Some(cs)) if *champion_id == cs.local_champion_id => {
                    overrides.clone()
                }
                _ => DraftOverrides::default(),
            };
            let key = snap
                .champ_select
                .as_ref()
                .and_then(|cs| ItemSetKey::from_draft(cs, &overrides));
            let page_id = key.as_ref().and_then(|key| {
                rt.build_choice
                    .selection(key.champion_id)
                    .page_id
                    .map(str::to_owned)
            });
            Ok(rt.item_set_sync.claim(key).map(|key| (key, page_id)))
        })
        .ok()
        .flatten()
}

fn maybe_auto_import_item_set(app: &AppHandle, controller: &AppController) {
    let Some((key, page_id)) = claim_auto_item_set_import(controller) else {
        return;
    };
    let app_clone = app.clone();
    drop(tauri::async_runtime::spawn(async move {
        let ctrl = app_clone.state::<AppController>();
        let champion_id = key.champion_id;
        let request = ImportItemSetRequest {
            expected_champion_id: Some(champion_id),
            page_id,
            opponent_override: key.overrides.opponent,
            role_override: key.overrides.role,
        };
        let result = match read_champ_select_import_state(&ctrl) {
            Ok((_, mode, cs, pool)) => {
                import_live_item_set(&app_clone, &ctrl, (mode, cs, &pool), &request).await
            }
            Err(err) => Err(err),
        };
        let imported = result.is_ok();
        if let Err(err) = result {
            warn!(%err, champion_id, "import automatique du set d'items échoué");
            ctrl.coordinator.lock().await.forget_item_set_import();
            sleep(ITEM_SET_RETRY_DELAY).await;
        }
        let _ = ctrl.with_runtime(|rt| {
            rt.item_set_sync.finish(imported);
            Ok(())
        });
    }));
}

pub(crate) fn claim_lcu_patch_sync(controller: &AppController, detected_patch: &str) -> bool {
    controller
        .with_runtime(|rt| {
            if loaded_patch_matches(rt.patch_db.as_deref(), detected_patch)
                || rt.last_lcu_patch_attempt.as_deref() == Some(detected_patch)
            {
                return Ok(false);
            }
            rt.last_lcu_patch_attempt = Some(detected_patch.to_owned());
            Ok(true)
        })
        .unwrap_or(false)
}

pub(crate) async fn sync_lcu_patch_if_needed(
    controller: &AppController,
    detected_patch: &str,
) -> Result<Option<DataSyncStatus>, String> {
    let sync_guard = controller.patch_sync_lock.lock().await;
    let already_loaded = controller
        .with_runtime(|rt| Ok(loaded_patch_matches(rt.patch_db.as_deref(), detected_patch)))
        .unwrap_or(false);
    if already_loaded {
        drop(sync_guard);
        return Ok(None);
    }
    let res = sync_patch_locked(controller, Some(detected_patch)).await;
    drop(sync_guard);
    res.map(Some)
}

fn loaded_patch_matches(patch_db: Option<&PatchDatabase>, detected_patch: &str) -> bool {
    patch_db.is_some_and(|db| patches_same_cycle(detected_patch, &db.patch))
}

fn maybe_trigger_lcu_patch_sync(app: &AppHandle, controller: &AppController, detected_patch: &str) {
    if !claim_lcu_patch_sync(controller, detected_patch) {
        return;
    }
    let app_clone = app.clone();
    let patch_owned = detected_patch.to_owned();
    drop(tauri::async_runtime::spawn(async move {
        let ctrl = app_clone.state::<AppController>();
        match sync_lcu_patch_if_needed(&ctrl, &patch_owned).await {
            Ok(Some(status)) => {
                info!(patch = %status.patch, "nouveau patch client LoL synchronisé");
            }
            Ok(None) => {}
            Err(err) => warn!(%err, "impossible de synchroniser le patch client LoL"),
        }
    }));
}

pub(crate) fn merge_detected_augments(next: &mut AppSnapshot, detected: Option<&DetectedAugments>) {
    if let (Some(detected), Some(mayhem)) = (
        detected,
        next.in_game.as_mut().and_then(|game| game.mayhem.as_mut()),
    ) {
        mayhem.offered_augments.clone_from(&detected.offered);
        mayhem.picked_augments.clone_from(&detected.picked);
        mayhem.cards.clone_from(&detected.cards);
        mayhem.detection_note.clone_from(&detected.note);
        mayhem.rerolls_remaining = u8::try_from(
            detected
                .cards
                .iter()
                .filter(|card| card.reroll_available)
                .count(),
        )
        .unwrap_or(0);
    }
}

pub(crate) fn reconcile_build_choice(
    app: &AppHandle,
    controller: &AppController,
    prev_phase: AppPhase,
    snapshot: &AppSnapshot,
) {
    let updated = controller.with_runtime(|rt| {
        if prev_phase != AppPhase::ChampSelect && snapshot.phase == AppPhase::ChampSelect {
            rt.champ_select_build = None;
        }
        Ok(rt
            .build_choice
            .reconcile(prev_phase, snapshot, &rt.config.build_picks)
            .then(|| rt.build_choice.clone()))
    });
    if let Ok(Some(choice)) = updated
        && let Err(err) = emit_build_choice(app, &choice)
    {
        warn!(%err, "impossible de diffuser le choix de build");
    }
}

async fn apply_and_emit_live(app: &AppHandle, controller: &AppController, mut next: AppSnapshot) {
    let updated = controller.with_runtime(|rt| {
        if rt.active_data_source != DataSourceMode::Live {
            return Ok(None);
        }
        merge_detected_augments(&mut next, rt.detected_augments.as_ref());
        if let (Some(mode), Some(game)) = (next.game_mode, next.in_game.as_ref()) {
            rt.recorder.observe(mode, game);
        }
        let prev_phase = rt.machine.snapshot().phase;
        let prev_mayhem = rt
            .machine
            .snapshot()
            .game_mode
            .and_then(scio_core::state::GameMode::augment_pool)
            .is_some();
        let changed = apply_live_snapshot(&mut rt.machine, next)?;
        if !changed {
            return Ok(None);
        }
        let snap = rt.machine.snapshot().clone();
        if snap.phase == prev_phase {
            debug!(phase = %snap.phase, "état live mis à jour");
        } else {
            info!(from = %prev_phase, to = %snap.phase, "transition d'état détectée");
        }
        Ok(Some((prev_phase, prev_mayhem, snap)))
    });

    match updated {
        Ok(Some((prev_phase, prev_mayhem, snapshot))) => {
            if prev_phase == AppPhase::Idle && snapshot.phase != AppPhase::Idle {
                controller.sync_notify.notify_one();
            }
            let next_mayhem = snapshot
                .game_mode
                .and_then(scio_core::state::GameMode::augment_pool)
                .is_some();
            if prev_mayhem || next_mayhem {
                controller.augment_notify.notify_one();
            }
            reconcile_build_choice(app, controller, prev_phase, &snapshot);
            if prev_phase == AppPhase::InGame && snapshot.phase != AppPhase::InGame {
                controller.ai_coordinator.lock().await.reset();
            }
            window::on_live_phase_changed(app, prev_phase, snapshot.phase);
            if let Err(err) = emit_snapshot(app, &snapshot) {
                warn!(%err, "impossible de diffuser l'état vers l'interface");
            }
        }
        Ok(None) => {}
        Err(err) => warn!(%err, "transition d'état live ignorée"),
    }
}

pub(crate) fn meta_query_for_champ_select(
    cs: &ChampSelectState,
    role: LaneRole,
    patch: String,
    elo: scio_core::config::EloBracket,
    context: (Option<&PatchDatabase>, Option<u32>),
) -> MetaQuery {
    let (db, opponent_override) = context;
    let champion_key = db
        .and_then(|database| database.champion_by_id(cs.local_champion_id))
        .map_or_else(|| cs.local_champion.clone(), |c| c.key.clone());
    MetaQuery {
        patch,
        champion_id: cs.local_champion_id,
        champion_key,
        role,
        elo,
        opponent_id: opponent_override.or(cs.detected_opponent_id),
    }
}
