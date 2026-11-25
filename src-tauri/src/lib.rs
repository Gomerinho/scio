pub mod error;
pub mod logging;

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use scio_core::config::{AppConfig, EloBracket};
use scio_core::data::types::PatchDatabase;
use scio_core::data::{DataSyncService, DataSyncStatus, SyncSource, status_for};
use scio_core::engine::{MatchDecision, evaluate_match_for_target, meta_query_for_match};
use scio_core::http::{HttpClient, ReqwestHttpClient};
use scio_core::meta::MetaService;
use scio_core::meta::types::{LaneRole, MetaBuildData, MetaQuery};
use scio_core::mock::MockEngine;
use scio_core::state::{AppSnapshot, GameMode, MockScenarioId, StateMachine};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, State};
use tracing::{error, info};

use crate::error::AppError;
use crate::logging::LogGuard;

const STATE_EVENT: &str = "scio://state";
const TRAY_OPEN_ID: &str = "tray-open";
const TRAY_OVERLAY_ID: &str = "tray-overlay";
const TRAY_QUIT_ID: &str = "tray-quit";

#[derive(Debug)]
struct AppRuntime {
    machine: StateMachine,
    mock: MockEngine,
    config: AppConfig,
    config_path: PathBuf,
    patch_db: Option<Arc<PatchDatabase>>,
    patch_status: Option<DataSyncStatus>,
    cached_meta: Option<(MetaQuery, MetaBuildData)>,
    _log_guard: Option<LogGuard>,
}

#[derive(Debug)]
pub struct AppController {
    runtime: Mutex<AppRuntime>,
    sync_service: DataSyncService,
    meta_service: MetaService,
}

impl AppController {
    fn new(
        config_path: PathBuf,
        cache_dir: PathBuf,
        log_guard: Option<LogGuard>,
    ) -> Result<Self, AppError> {
        let config = AppConfig::load_or_default(&config_path)?;
        let sync_http: Arc<dyn HttpClient> =
            Arc::new(ReqwestHttpClient::new(Duration::from_secs(30))?);
        let meta_http: Arc<dyn HttpClient> =
            Arc::new(ReqwestHttpClient::new(Duration::from_secs(10))?);
        let sync_service = DataSyncService::new(cache_dir.clone(), sync_http)?;
        let meta_service = MetaService::new(cache_dir, meta_http);
        Ok(Self {
            runtime: Mutex::new(AppRuntime {
                machine: StateMachine::default(),
                mock: MockEngine::default(),
                config,
                config_path,
                patch_db: None,
                patch_status: None,
                cached_meta: None,
                _log_guard: log_guard,
            }),
            sync_service,
            meta_service,
        })
    }

    fn with_runtime<T>(
        &self,
        f: impl FnOnce(&mut AppRuntime) -> Result<T, AppError>,
    ) -> Result<T, AppError> {
        let mut guard = self.runtime.lock().map_err(|_| AppError::LockPoisoned)?;
        f(&mut guard)
    }
}

fn emit_snapshot(app: &AppHandle, snapshot: &AppSnapshot) -> Result<(), String> {
    app.emit(STATE_EVENT, snapshot)
        .map_err(|err| err.to_string())
}

fn toggle_window_visibility(app: &AppHandle, label: &str) -> Result<bool, String> {
    let Some(window) = app.get_webview_window(label) else {
        return Err(format!("fenêtre introuvable : {label}"));
    };
    let visible = window.is_visible().map_err(|err| err.to_string())?;
    if visible {
        window.hide().map_err(|err| err.to_string())?;
        return Ok(false);
    }
    window.show().map_err(|err| err.to_string())?;
    if label == "main" {
        window.set_focus().map_err(|err| err.to_string())?;
    }
    Ok(true)
}

#[tauri::command]
fn get_snapshot(controller: State<'_, AppController>) -> Result<AppSnapshot, String> {
    controller
        .with_runtime(|rt| Ok(rt.machine.snapshot().clone()))
        .map_err(|err| err.to_string())
}

#[tauri::command]
fn get_config(controller: State<'_, AppController>) -> Result<AppConfig, String> {
    controller
        .with_runtime(|rt| Ok(rt.config.clone()))
        .map_err(|err| err.to_string())
}

#[tauri::command]
fn save_config(
    controller: State<'_, AppController>,
    config: AppConfig,
) -> Result<AppConfig, String> {
    controller
        .with_runtime(|rt| {
            config.save(&rt.config_path)?;
            rt.config = AppConfig::load_or_default(&rt.config_path)?;
            Ok(rt.config.clone())
        })
        .map_err(|err| err.to_string())
}

#[tauri::command]
fn toggle_overlay(app: AppHandle) -> Result<bool, String> {
    toggle_window_visibility(&app, "overlay")
}

#[tauri::command]
async fn sync_patch_data(
    controller: State<'_, AppController>,
    preferred_patch: Option<String>,
) -> Result<DataSyncStatus, String> {
    let (db, status) = controller
        .sync_service
        .sync(preferred_patch.as_deref())
        .await
        .map_err(|err| err.to_string())?;
    controller
        .with_runtime(|rt| {
            rt.patch_db = Some(Arc::new(db));
            rt.patch_status = Some(status.clone());
            rt.cached_meta = None;
            Ok(())
        })
        .map_err(|err| err.to_string())?;
    info!(patch = %status.patch, items = status.item_count, "base patch synchronisée");
    Ok(status)
}

#[tauri::command]
fn get_patch_status(
    controller: State<'_, AppController>,
) -> Result<Option<DataSyncStatus>, String> {
    controller
        .with_runtime(|rt| Ok(rt.patch_status.clone()))
        .map_err(|err| err.to_string())
}

fn ensure_patch_db(
    controller: &AppController,
) -> Result<(EloBracket, String, Option<Arc<PatchDatabase>>), String> {
    let (elo, mut patch, mut db) = controller
        .with_runtime(|rt| {
            let patch = rt
                .patch_status
                .as_ref()
                .map_or_else(|| String::from("latest"), |st| st.patch.clone());
            Ok((
                rt.config.elo_bracket,
                patch,
                rt.patch_db.as_ref().map(Arc::clone),
            ))
        })
        .map_err(|err| err.to_string())?;

    if db.is_none()
        && let Ok((cached_db, path)) = controller.sync_service.load_latest_cached()
    {
        patch.clone_from(&cached_db.patch);
        let status = status_for(&cached_db, SyncSource::OfflineCacheFallback, &path);
        let arc_db = Arc::new(cached_db);
        let _ = controller.with_runtime(|rt| {
            if rt.patch_db.is_none() {
                rt.patch_db = Some(Arc::clone(&arc_db));
                rt.patch_status = Some(status);
            }
            Ok(())
        });
        db = Some(arc_db);
    }

    Ok((elo, patch, db))
}

async fn resolve_cached_meta(
    controller: &AppController,
    query: &MetaQuery,
    db: Option<&PatchDatabase>,
) -> Result<MetaBuildData, String> {
    let hit = controller
        .with_runtime(|rt| {
            Ok(rt
                .cached_meta
                .as_ref()
                .filter(|(cached_query, _)| cached_query == query)
                .map(|(_, data)| data.clone()))
        })
        .map_err(|err| err.to_string())?;
    if let Some(meta) = hit {
        return Ok(meta);
    }

    let resolved = controller.meta_service.resolve_meta(query, db).await;
    controller
        .with_runtime(|rt| {
            rt.cached_meta = Some((query.clone(), resolved.clone()));
            Ok(())
        })
        .map_err(|err| err.to_string())?;
    Ok(resolved)
}

#[tauri::command]
async fn get_champion_meta(
    controller: State<'_, AppController>,
    champion_id: u32,
    champion_key: String,
    role: LaneRole,
    opponent_id: Option<u32>,
) -> Result<MetaBuildData, String> {
    let (elo, patch, db) = ensure_patch_db(&controller)?;
    let query = MetaQuery {
        patch,
        champion_id,
        champion_key,
        role,
        elo,
        opponent_id,
    };
    resolve_cached_meta(&controller, &query, db.as_deref()).await
}

#[tauri::command]
async fn get_match_decision(
    controller: State<'_, AppController>,
    target_item_id: Option<u32>,
) -> Result<MatchDecision, String> {
    let (in_game, mode) = controller
        .with_runtime(|rt| {
            let snap = rt.machine.snapshot();
            Ok((
                snap.in_game.clone(),
                snap.game_mode.unwrap_or(GameMode::RankedSolo),
            ))
        })
        .map_err(|err| err.to_string())?;
    let Some(in_game) = in_game else {
        return Err(String::from("aucune partie active"));
    };

    let (elo, patch, db) = ensure_patch_db(&controller)?;
    let Some(db) = db else {
        return Err(String::from("base de données patch non synchronisée"));
    };

    let query = meta_query_for_match(&in_game, mode, patch, elo, &db);
    let meta = resolve_cached_meta(&controller, &query, Some(&db)).await?;
    Ok(evaluate_match_for_target(
        &in_game,
        mode,
        &db,
        &meta,
        target_item_id,
    ))
}

#[tauri::command]
fn mock_select_scenario(
    app: AppHandle,
    controller: State<'_, AppController>,
    scenario: MockScenarioId,
) -> Result<AppSnapshot, String> {
    let snapshot = controller
        .with_runtime(|rt| {
            let next = rt.mock.load_scenario(scenario);
            if !StateMachine::can_transition(rt.machine.snapshot().phase, next.phase) {
                let _ = rt.machine.reset_to_idle();
            }
            Ok(rt.machine.transition_to(next)?.clone())
        })
        .map_err(|err| err.to_string())?;
    info!(?scenario, phase = %snapshot.phase, "scénario mock chargé");
    emit_snapshot(&app, &snapshot)?;
    Ok(snapshot)
}

#[tauri::command]
fn mock_advance_time(
    app: AppHandle,
    controller: State<'_, AppController>,
    delta_sec: u32,
) -> Result<AppSnapshot, String> {
    let snapshot = controller
        .with_runtime(|rt| {
            let next = rt.mock.advance_time(delta_sec);
            Ok(rt.machine.transition_to(next)?.clone())
        })
        .map_err(|err| err.to_string())?;
    emit_snapshot(&app, &snapshot)?;
    Ok(snapshot)
}

#[tauri::command]
fn mock_simulate_back(
    app: AppHandle,
    controller: State<'_, AppController>,
    gold: u32,
) -> Result<AppSnapshot, String> {
    let snapshot = controller
        .with_runtime(|rt| {
            let next = rt.mock.simulate_back(gold);
            Ok(rt.machine.transition_to(next)?.clone())
        })
        .map_err(|err| err.to_string())?;
    emit_snapshot(&app, &snapshot)?;
    Ok(snapshot)
}

#[tauri::command]
fn mock_import_runes(
    app: AppHandle,
    controller: State<'_, AppController>,
) -> Result<AppSnapshot, String> {
    let snapshot = controller
        .with_runtime(|rt| {
            let next = rt.mock.simulate_rune_import();
            Ok(rt.machine.transition_to(next)?.clone())
        })
        .map_err(|err| err.to_string())?;
    emit_snapshot(&app, &snapshot)?;
    Ok(snapshot)
}

#[tauri::command]
fn mock_reroll_augments(
    app: AppHandle,
    controller: State<'_, AppController>,
) -> Result<AppSnapshot, String> {
    let snapshot = controller
        .with_runtime(|rt| {
            let next = rt.mock.simulate_mayhem_reroll();
            Ok(rt.machine.transition_to(next)?.clone())
        })
        .map_err(|err| err.to_string())?;
    emit_snapshot(&app, &snapshot)?;
    Ok(snapshot)
}

fn setup_tray(app: &AppHandle) -> Result<(), tauri::Error> {
    let open_item = MenuItem::with_id(app, TRAY_OPEN_ID, "Ouvrir Scio", true, None::<&str>)?;
    let overlay_item = MenuItem::with_id(
        app,
        TRAY_OVERLAY_ID,
        "Afficher / Masquer Overlay",
        true,
        None::<&str>,
    )?;
    let quit_item = MenuItem::with_id(app, TRAY_QUIT_ID, "Quitter", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open_item, &overlay_item, &quit_item])?;

    let mut builder = TrayIconBuilder::with_id("scio-tray")
        .menu(&menu)
        .tooltip("Scio — Compagnon League of Legends")
        .on_menu_event(|app_handle, event| match event.id.as_ref() {
            TRAY_OPEN_ID => {
                if let Some(win) = app_handle.get_webview_window("main") {
                    let _ = win.show();
                    let _ = win.set_focus();
                }
            }
            TRAY_OVERLAY_ID => {
                let _ = toggle_window_visibility(app_handle, "overlay");
            }
            TRAY_QUIT_ID => {
                app_handle.exit(0);
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
                && let Some(win) = tray.app_handle().get_webview_window("main")
            {
                let _ = win.show();
                let _ = win.set_focus();
            }
        });

    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }

    let _ = builder.build(app)?;
    Ok(())
}

pub fn run() {
    let result = tauri::Builder::default()
        .setup(|app| {
            let app_handle = app.handle();
            let config_dir = app.path().app_config_dir()?;
            let cache_dir = app.path().app_cache_dir()?;
            let log_dir = app.path().app_log_dir()?;
            let log_guard = logging::init(&log_dir).ok();
            let controller =
                AppController::new(config_dir.join("config.toml"), cache_dir, log_guard)
                    .map_err(|err| std::io::Error::other(err.to_string()))?;
            let _ = app.manage(controller);
            setup_tray(app_handle)?;
            info!("Scio démarré");
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_snapshot,
            get_config,
            save_config,
            toggle_overlay,
            sync_patch_data,
            get_patch_status,
            get_champion_meta,
            get_match_decision,
            mock_select_scenario,
            mock_advance_time,
            mock_simulate_back,
            mock_import_runes,
            mock_reroll_augments
        ])
        .run(tauri::generate_context!());

    if let Err(err) = result {
        error!(%err, "erreur fatale Tauri");
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};

    use scio_core::config::{AppConfig, EloBracket};
    use scio_core::data::DataSyncService;
    use scio_core::error::CoreError;
    use scio_core::http::{BoxFuture, HttpClient};
    use scio_core::meta::MetaService;
    use scio_core::meta::types::{LaneRole, MetaQuery};
    use scio_core::mock::MockEngine;
    use scio_core::state::StateMachine;

    use super::{AppController, AppRuntime, resolve_cached_meta};

    #[derive(Debug, Default)]
    struct FailingCountingHttp {
        calls: AtomicUsize,
    }

    impl HttpClient for FailingCountingHttp {
        fn get_text<'a>(&'a self, url: &'a str) -> BoxFuture<'a, Result<String, CoreError>> {
            let _ = self.calls.fetch_add(1, Ordering::Relaxed);
            let url_owned = url.to_owned();
            Box::pin(async move {
                Err(CoreError::Http {
                    url: url_owned,
                    message: String::from("hors-ligne"),
                })
            })
        }
    }

    #[test]
    fn resolve_cached_meta_hits_memory_on_repeated_offline_ticks() -> Result<(), String> {
        let http = Arc::new(FailingCountingHttp::default());
        let http_dyn: Arc<dyn HttpClient> = Arc::<FailingCountingHttp>::clone(&http);
        let cache_dir = std::env::temp_dir().join("scio_test_meta_cache_mem");
        let sync_service = DataSyncService::new(cache_dir.clone(), Arc::clone(&http_dyn))
            .map_err(|e| e.to_string())?;
        let controller = AppController {
            runtime: Mutex::new(AppRuntime {
                machine: StateMachine::default(),
                mock: MockEngine::default(),
                config: AppConfig::default(),
                config_path: PathBuf::from("config.toml"),
                patch_db: None,
                patch_status: None,
                cached_meta: None,
                _log_guard: None,
            }),
            sync_service,
            meta_service: MetaService::new(cache_dir, http_dyn),
        };
        let query = MetaQuery {
            patch: String::from("16.23.1"),
            champion_id: 103,
            champion_key: String::from("Ahri"),
            role: LaneRole::Mid,
            elo: EloBracket::EmeraldPlus,
            opponent_id: Some(134),
        };

        let mut next_query = query.clone();
        next_query.opponent_id = Some(238);

        tauri::async_runtime::block_on(async {
            let _ = resolve_cached_meta(&controller, &query, None).await?;
            let after_first = http.calls.load(Ordering::Relaxed);
            assert!(after_first > 0);

            let _ = resolve_cached_meta(&controller, &query, None).await?;
            assert_eq!(http.calls.load(Ordering::Relaxed), after_first);

            let _ = resolve_cached_meta(&controller, &next_query, None).await?;
            assert!(http.calls.load(Ordering::Relaxed) > after_first);
            Ok(())
        })
    }
}
