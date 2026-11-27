#![deny(unsafe_code)]

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use scio_core::config::{AppConfig, DataSourceMode};
use scio_core::connector::{LiveConnectorCoordinator, apply_live_snapshot};
use scio_core::engine::lane_role_from_mode;
use scio_core::http::{LocalApiClient, LoopbackHttpClient};
use scio_core::meta::types::MetaQuery;
use scio_core::state::{AppPhase, ChampSelectState, GameMode};
use tauri::{AppHandle, Manager};
use tokio::time::{MissedTickBehavior, interval};
use tracing::{debug, info, warn};

use crate::{AppController, emit_snapshot, window};

const POLL_INTERVAL: Duration = Duration::from_secs(1);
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
    let http: Arc<dyn LocalApiClient> =
        Arc::new(LoopbackHttpClient::new(LOCAL_HTTP_TIMEOUT).map_err(|err| err.to_string())?);
    let override_lockfile = optional_lockfile_path(&config.lcu_lockfile_path);
    let live_base_url = std::env::var("SCIO_LIVE_CLIENT_URL").ok();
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

    let next = {
        let mut coord = controller.coordinator.lock().await;
        coord.poll_next(&current, Some(active_db.as_ref())).await
    };

    let updated = controller.with_runtime(|rt| {
        if rt.active_data_source != DataSourceMode::Live {
            return Ok(None);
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
    mode: GameMode,
    patch: String,
    elo: scio_core::config::EloBracket,
    context: (Option<&scio_core::data::types::PatchDatabase>, Option<u32>),
) -> MetaQuery {
    let (db, opponent_override) = context;
    let champion_key = db
        .and_then(|database| database.champion_by_id(cs.local_champion_id))
        .map_or_else(|| cs.local_champion.clone(), |c| c.key.clone());
    MetaQuery {
        patch,
        champion_id: cs.local_champion_id,
        champion_key,
        role: lane_role_from_mode(mode, &cs.assigned_role),
        elo,
        opponent_id: opponent_override.or(cs.detected_opponent_id),
    }
}
