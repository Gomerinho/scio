#![deny(unsafe_code)]

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use scio_core::augment_vision::watch::DetectedAugments;
use scio_core::config::{AppConfig, DataSourceMode};
use scio_core::connector::{LiveConnectorCoordinator, apply_live_snapshot};
use scio_core::data::types::PatchDatabase;
use scio_core::data::{DataSyncStatus, patches_same_cycle};
use scio_core::http::{LocalApiClient, LoopbackHttpClient};
use scio_core::lcu::item_set_sync::{DraftOverrides, ItemSetKey};
use scio_core::lcu::item_sets::ImportItemSetRequest;
use scio_core::meta::types::{LaneRole, MetaQuery};
use scio_core::replay::{RecordingLocalClient, default_replays_dir};
use scio_core::state::{AppPhase, AppSnapshot, ChampSelectState};
use tauri::{AppHandle, Manager};
use tokio::time::{MissedTickBehavior, interval, sleep};
use tracing::{debug, info, warn};

use crate::{
    AppController, emit_build_choice, emit_snapshot, import_live_item_set, memory,
    read_champ_select_import_state, window,
};

const POLL_INTERVAL: Duration = Duration::from_secs(1);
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
        match default_replays_dir().filter(|_| live_base_url.is_none()) {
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

pub(crate) fn spawn_poller(app: AppHandle) {
    drop(tauri::async_runtime::spawn(async move {
        let mut ticker = interval(POLL_INTERVAL);
        ticker.set_missed_tick_behavior(MissedTickBehavior::Delay);
        loop {
            let _ = ticker.tick().await;
            poll_once(&app).await;
        }
    }));
}

pub(crate) fn spawn_patch_sync_loop(app: AppHandle) {
    drop(tauri::async_runtime::spawn(async move {
        let mut ticker = interval(PATCH_REFRESH_INTERVAL);
        ticker.set_missed_tick_behavior(MissedTickBehavior::Delay);
        loop {
            let _ = ticker.tick().await;
            let controller = app.state::<AppController>();
            let Ok(sync_guard) = controller.patch_sync_lock.try_lock() else {
                continue;
            };
            let res = sync_patch_locked(&controller, None).await;
            drop(sync_guard);
            match res {
                Ok(status) => {
                    info!(patch = %status.patch, source = ?status.source, "synchronisation auto patch terminée");
                    crate::explorer::spawn_pool_prefetch(&app);
                }
                Err(err) => warn!(%err, "synchronisation auto patch reportée"),
            }
        }
    }));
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

async fn sync_patch_locked(
    controller: &AppController,
    preferred_patch: Option<&str>,
) -> Result<DataSyncStatus, String> {
    let (db, status) = controller
        .sync_service
        .sync(preferred_patch)
        .await
        .map_err(|err| err.to_string())?;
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

async fn poll_once(app: &AppHandle) {
    let controller = app.state::<AppController>();
    let Ok((mode, current, active_db)) = controller.with_runtime(|rt| {
        Ok((
            rt.active_data_source,
            rt.machine.snapshot().clone(),
            Arc::clone(rt.patch_db.as_ref().unwrap_or(&rt.builtin_db)),
        ))
    }) else {
        return;
    };

    if mode != DataSourceMode::Live {
        return;
    }

    let (next, client_patch) = {
        let mut coord = controller.coordinator.lock().await;
        let next = coord.poll_next(&current, Some(active_db.as_ref())).await;
        let patch = coord.detected_client_patch().map(str::to_owned);
        drop(coord);
        (next, patch)
    };

    if let Some(detected_patch) = client_patch {
        maybe_trigger_lcu_patch_sync(app, &controller, &detected_patch);
    }

    apply_and_emit_live(app, &controller, next).await;
    memory::settle_finished_match(app, &controller).await;
    maybe_auto_import_item_set(app, &controller);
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

fn reconcile_build_choice(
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
            .reconcile(prev_phase, snapshot)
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
        Ok(Some((prev_phase, snap)))
    });

    match updated {
        Ok(Some((prev_phase, snapshot))) => {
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
