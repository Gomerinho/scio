#![cfg_attr(not(windows), forbid(unsafe_code))]

pub mod augment_watcher;
pub mod connectors;
pub mod draft;
pub mod explorer;
pub mod icon_protocol;
pub mod memory;
pub mod ocr;
pub mod updater;
pub mod window;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use scio_core::error::CoreError;
use thiserror::Error;
use tracing_appender::non_blocking::WorkerGuard;
use tracing_appender::rolling::{Builder, Rotation};
use tracing_subscriber::EnvFilter;

use scio_core::ai::build_advisor;
use scio_core::ai::context::{build_augment_context, build_match_context};
use scio_core::ai::coordinator::AiCoordinator;
use scio_core::ai::types::{AugmentAdviceEnvelope, DecisionAdvisor, MatchAdviceEnvelope};
use scio_core::augment_vision::watch::DetectedAugments;
use scio_core::config::{
    AiConfig, AiProvider, AppConfig, ChampionPoolConfig, DataSourceMode, EloBracket,
};
use scio_core::connector::{LiveConnectorCoordinator, live_idle_snapshot};
use scio_core::data::builtin::builtin_fallback_db;
use scio_core::data::icons::{IconManifest, icon_manifest};
use scio_core::data::types::{AugmentEntry, AugmentPool, GameMap, ItemCard, PatchDatabase};
use scio_core::data::{DataSyncService, DataSyncStatus, SyncSource, status_for};
use scio_core::engine::draft::DraftThreats;
use scio_core::engine::rune_adapt::adapt_rune_page;
use scio_core::engine::threat::compute_enemy_threat;
use scio_core::engine::{
    BuildChoice, ChampSelectBundle, ChampSelectContext, MatchDecision, build_champ_select_bundle,
    evaluate_match_for_target, meta_query_for_match, resolve_lane_role,
};
use scio_core::http::{AiHttpClient, HttpClient, JsonHttpClient, ReqwestHttpClient};
use scio_core::lcu::collect_valid_perks;
use scio_core::lcu::item_set_sync::{DraftOverrides, ItemSetSync};
use scio_core::lcu::item_sets::{ImportItemSetRequest, ItemSetBuildInput, build_scio_item_sets};
use scio_core::lcu::types::ImportRunesRequest;
use scio_core::memory::recorder::MatchRecorder;
use scio_core::meta::MetaService;
use scio_core::meta::fallback::build_offline_meta;
use scio_core::meta::health::{HealthStatus, MetaHealthReport};
use scio_core::meta::mayhem::{
    MayhemPickAdvice, evaluate_offered_augments, has_augment_stats, synergies_for,
};
use scio_core::meta::types::{
    AugmentSynergy, LaneRole, MetaBuildData, MetaQuery, MetaSource, RunePageRecommendation,
};
use scio_core::mock::{MockEngine, OverlayPreview, overlay_preview};
use scio_core::replay::{clean_legacy_replays_once, requested_replays_dir};
use scio_core::secrets::{
    SecretStatus, clear_api_key, load_secret_status, read_api_key, set_api_key,
};
use scio_core::state::{
    AppPhase, AppSnapshot, ChampSelectState, GameMode, ImportedRunes, InGameState,
    MayhemAugmentSnapshot, MayhemStateSnapshot, MockScenarioId, OverlayInteractionMode,
    OverlayStatus, OverlayVisibilityState, StateMachine,
};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, State};
use tokio::sync::{Mutex as AsyncMutex, Notify};
use tracing::{error, info, warn};

use crate::connectors::{
    build_coordinator, effective_data_source, meta_query_for_champ_select, optional_lockfile_path,
    reconcile_build_choice, spawn_patch_sync_loop, spawn_poller, sync_patch_now,
};
use crate::draft::DraftStatsCache;
use crate::memory::MemoryState;
use crate::window::hotkeys::{
    HotkeyAction, apply_autostart, handle_global_shortcut, sync_autostart_on_boot,
    sync_global_hotkeys,
};
use crate::window::hover::{HitRegion, HoverTracker};

#[derive(Debug, Error)]
pub enum AppError {
    #[error(transparent)]
    Core(#[from] CoreError),
    #[error("erreur I/O : {0}")]
    Io(#[from] std::io::Error),
    #[error("état interne verrouillé")]
    LockPoisoned,
    #[error("initialisation logs impossible : {0}")]
    LogInit(String),
    #[error("erreur Tauri : {0}")]
    Tauri(#[from] tauri::Error),
}

fn init_logging(log_dir: &Path) -> Result<WorkerGuard, AppError> {
    std::fs::create_dir_all(log_dir)?;
    let appender = Builder::new()
        .rotation(Rotation::DAILY)
        .filename_prefix("scio")
        .filename_suffix("log")
        .max_log_files(7)
        .build(log_dir)
        .map_err(|err| AppError::LogInit(err.to_string()))?;
    let (non_blocking, worker) = tracing_appender::non_blocking(appender);
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    let _ = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(non_blocking)
        .with_ansi(false)
        .try_init();
    Ok(worker)
}

const STATE_EVENT: &str = "scio://state";
const CONFIG_EVENT: &str = "scio://config";
const OVERLAY_STATUS_EVENT: &str = "scio://overlay-status";
const BUILD_CHOICE_EVENT: &str = "scio://build-choice";
const TRAY_OPEN_ID: &str = "tray-open";
const TRAY_OVERLAY_ID: &str = "tray-overlay";
const TRAY_QUIT_ID: &str = "tray-quit";
const META_CACHE_CAPACITY: usize = 16;
const META_MEMORY_TTL: Duration = Duration::from_mins(30);
const FALLBACK_META_MEMORY_TTL: Duration = Duration::from_mins(2);
const WORKING_SET_TRIM_DELAY: Duration = Duration::from_secs(1);

static BUILTIN_DB: OnceLock<Arc<PatchDatabase>> = OnceLock::new();
static MAIN_SUSPENDED: AtomicBool = AtomicBool::new(false);

pub(crate) fn builtin_db() -> Arc<PatchDatabase> {
    Arc::clone(BUILTIN_DB.get_or_init(|| Arc::new(builtin_fallback_db())))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct OverlayInputStyle {
    pub(crate) click_through: bool,
    pub(crate) focusable: bool,
}

#[derive(Debug, Default)]
pub(crate) struct OverlayRuntimeState {
    pub(crate) mode: OverlayInteractionMode,
    pub(crate) user_hidden: bool,
    pub(crate) preview_visible: bool,
    pub(crate) had_focus: bool,
    pub(crate) applied_style: Option<OverlayInputStyle>,
    pub(crate) hover: HoverTracker,
    pub(crate) hit_regions: Vec<HitRegion>,
    pub(crate) visibility: OverlayVisibilityState,
    pub(crate) hotkey_error: Option<String>,
    pub(crate) last_emitted_status: Option<OverlayStatus>,
}

impl OverlayRuntimeState {
    pub(crate) fn status(&self) -> OverlayStatus {
        OverlayStatus {
            visibility: self.visibility,
            mode: self.mode,
            hotkey_error: self.hotkey_error.clone(),
            hovered_widget: self.hover.hovered(),
        }
    }

    pub(crate) const fn tracks_hover(&self) -> bool {
        matches!(self.mode, OverlayInteractionMode::Locked)
            && matches!(
                self.visibility,
                OverlayVisibilityState::Visible | OverlayVisibilityState::Preview
            )
    }
}

#[derive(Debug, Clone)]
pub(crate) struct ChampSelectBuildPin {
    pub(crate) query: MetaQuery,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) enum WindowCloseState {
    #[default]
    Idle,
    Destroying,
    ReopenPending,
}

#[derive(Debug, Default)]
pub(crate) struct WindowLifecycle {
    pub(crate) main: WindowCloseState,
    pub(crate) overlay: WindowCloseState,
}

#[derive(Debug, Default)]
pub(crate) struct AppRuntime {
    pub(crate) machine: StateMachine,
    pub(crate) mock: MockEngine,
    pub(crate) config: AppConfig,
    pub(crate) active_data_source: DataSourceMode,
    pub(crate) overlay: OverlayRuntimeState,
    pub(crate) windows: WindowLifecycle,
    pub(crate) registered_hotkeys: Vec<(u32, HotkeyAction)>,
    pub(crate) config_path: PathBuf,
    pub(crate) secrets_path: PathBuf,
    pub(crate) patch_db: Option<Arc<PatchDatabase>>,
    pub(crate) patch_status: Option<DataSyncStatus>,
    pub(crate) last_lcu_patch_attempt: Option<String>,
    pub(crate) item_set_sync: ItemSetSync,
    pub(crate) draft_overrides: (u32, DraftOverrides),
    pub(crate) cached_meta: Vec<(MetaQuery, MetaBuildData, Instant, Option<u64>)>,
    pub(crate) champ_select_build: Option<ChampSelectBuildPin>,
    pub(crate) build_choice: BuildChoice,
    pub(crate) detected_augments: Option<DetectedAugments>,
    pub(crate) recorder: MatchRecorder,
    pub(crate) _log_guard: Option<WorkerGuard>,
}

#[derive(Debug)]
pub struct AppController {
    pub(crate) runtime: Mutex<AppRuntime>,
    pub(crate) coordinator: AsyncMutex<LiveConnectorCoordinator>,
    pub(crate) lobby_lock: AsyncMutex<()>,
    pub(crate) ai_coordinator: AsyncMutex<AiCoordinator>,
    pub(crate) shared_http: ReqwestHttpClient,
    ai_http: Arc<dyn JsonHttpClient>,
    pub(crate) summary_http: Arc<dyn JsonHttpClient>,
    pub(crate) summary_lock: AsyncMutex<()>,
    pub(crate) memory_path: PathBuf,
    pub(crate) memory: Mutex<MemoryState>,
    pub(crate) sync_service: DataSyncService,
    pub(crate) patch_sync_lock: AsyncMutex<()>,
    pub(crate) meta_service: MetaService,
    draft_stats: AsyncMutex<DraftStatsCache>,
    pub(crate) overlay_notify: Arc<Notify>,
    pub(crate) hover_notify: Arc<Notify>,
    pub(crate) augment_notify: Arc<Notify>,
    pub(crate) poller_notify: Arc<Notify>,
    pub(crate) sync_notify: Arc<Notify>,
    pub(crate) window_lock: Mutex<()>,
    pub(crate) cached_db_loaded: Mutex<bool>,
}

impl AppController {
    fn new(
        config_path: PathBuf,
        cache_dir: PathBuf,
        log_guard: Option<WorkerGuard>,
    ) -> Result<Self, AppError> {
        let config = AppConfig::load_or_default(&config_path)?;
        let secrets_path = config_path.with_file_name("ai_secrets.json");
        if let Err(err) = load_secret_status(&secrets_path) {
            warn!(%err, "impossible de charger ou migrer les clés API IA");
        }
        let active_data_source = effective_data_source(&config);
        let coordinator = build_coordinator(&config)
            .map_err(|reason| AppError::Io(std::io::Error::other(reason)))?;
        let shared_http = ReqwestHttpClient::new(Duration::from_secs(10))?;
        let sync_http: Arc<dyn HttpClient> =
            Arc::new(shared_http.with_timeout(Duration::from_secs(30)));
        let meta_http: Arc<dyn HttpClient> =
            Arc::new(shared_http.with_timeout(Duration::from_secs(10)));
        let ai_base = AiHttpClient::new(Duration::from_millis(1_600))?;
        let summary_http: Arc<dyn JsonHttpClient> =
            Arc::new(ai_base.with_timeout(memory::SUMMARY_HTTP_TIMEOUT));
        let memory_path = config_path.with_file_name("memory.db");
        let sync_service = DataSyncService::new(cache_dir.clone(), sync_http)?;
        let snapshot_http: Arc<dyn HttpClient> =
            Arc::new(shared_http.with_timeout(Duration::from_mins(2)));
        let meta_service = MetaService::new(cache_dir, meta_http).with_snapshot_http(snapshot_http);
        let mut machine = StateMachine::default();
        if active_data_source == DataSourceMode::Live {
            let _ = machine.transition_to(live_idle_snapshot())?;
        }
        Ok(Self {
            runtime: Mutex::new(AppRuntime {
                machine,
                config,
                active_data_source,
                config_path,
                secrets_path,
                _log_guard: log_guard,
                ..AppRuntime::default()
            }),
            coordinator: AsyncMutex::new(coordinator),
            lobby_lock: AsyncMutex::new(()),
            ai_coordinator: AsyncMutex::new(AiCoordinator::default()),
            shared_http,
            ai_http: Arc::new(ai_base),
            summary_http,
            summary_lock: AsyncMutex::new(()),
            memory_path,
            memory: Mutex::new(MemoryState::Unopened),
            sync_service,
            patch_sync_lock: AsyncMutex::new(()),
            meta_service,
            draft_stats: AsyncMutex::default(),
            overlay_notify: Arc::new(Notify::new()),
            hover_notify: Arc::new(Notify::new()),
            augment_notify: Arc::new(Notify::new()),
            poller_notify: Arc::new(Notify::new()),
            sync_notify: Arc::new(Notify::new()),
            window_lock: Mutex::new(()),
            cached_db_loaded: Mutex::new(false),
        })
    }

    pub(crate) fn with_runtime<T>(
        &self,
        f: impl FnOnce(&mut AppRuntime) -> Result<T, AppError>,
    ) -> Result<T, AppError> {
        let mut guard = self.runtime.lock().map_err(|_| AppError::LockPoisoned)?;
        f(&mut guard)
    }
}

pub(crate) fn ensure_cached_db(controller: &AppController) -> Option<Arc<PatchDatabase>> {
    if let Ok(Some(existing)) =
        controller.with_runtime(|rt| Ok(rt.patch_db.as_ref().map(Arc::clone)))
    {
        return Some(existing);
    }
    let mut loaded = controller.cached_db_loaded.lock().ok()?;
    if let Ok(Some(existing)) =
        controller.with_runtime(|rt| Ok(rt.patch_db.as_ref().map(Arc::clone)))
    {
        *loaded = true;
        return Some(existing);
    }
    if *loaded {
        return None;
    }
    *loaded = true;
    let (cached_db, path) = controller.sync_service.load_latest_cached().ok()?;
    let status = status_for(&cached_db, SyncSource::OfflineCacheFallback, &path);
    let arc_db = Arc::new(cached_db);
    let _ = controller.with_runtime(|rt| {
        if rt.patch_db.is_none() {
            rt.patch_db = Some(Arc::clone(&arc_db));
            rt.patch_status = Some(status);
        }
        Ok(())
    });
    drop(loaded);
    Some(arc_db)
}

pub(crate) fn emit_snapshot(app: &AppHandle, snapshot: &AppSnapshot) -> Result<(), String> {
    app.emit(STATE_EVENT, snapshot)
        .map_err(|err| err.to_string())
}

pub(crate) fn emit_build_choice(app: &AppHandle, choice: &BuildChoice) -> Result<(), String> {
    app.emit(BUILD_CHOICE_EVENT, choice)
        .map_err(|err| err.to_string())
}

fn clear_build_choice(app: &AppHandle, controller: &AppController) {
    let cleared = controller.with_runtime(|rt| {
        rt.build_choice = BuildChoice::default();
        Ok(rt.build_choice.clone())
    });
    if let Ok(choice) = cleared
        && let Err(err) = emit_build_choice(app, &choice)
    {
        warn!(%err, "impossible de diffuser le choix de build");
    }
}

#[tauri::command]
fn get_build_choice(controller: State<'_, AppController>) -> Result<BuildChoice, String> {
    current_build_choice(&controller)
}

#[tauri::command]
fn set_build_choice(
    app: AppHandle,
    controller: State<'_, AppController>,
    choice: BuildChoice,
) -> Result<BuildChoice, String> {
    let (_, _, db, _) = resolve_active_db(&controller)?;
    let stored = controller
        .with_runtime(|rt| {
            rt.build_choice = choice.for_match(rt.machine.snapshot(), &db);
            Ok(rt.build_choice.clone())
        })
        .map_err(|err| err.to_string())?;
    emit_build_choice(&app, &stored)?;
    Ok(stored)
}

pub(crate) fn emit_overlay_status(app: &AppHandle, status: &OverlayStatus) -> Result<(), String> {
    app.emit(OVERLAY_STATUS_EVENT, status)
        .map_err(|err| err.to_string())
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

fn reset_machine_for_mode(
    machine: &mut StateMachine,
    mode: DataSourceMode,
) -> Result<AppSnapshot, AppError> {
    let target = if mode == DataSourceMode::Live {
        live_idle_snapshot()
    } else {
        AppSnapshot::default()
    };
    let _ = machine.reset_to_idle();
    Ok(machine.transition_to(target)?.clone())
}

pub(crate) const fn reset_overlay_runtime(rt: &mut AppRuntime, clear_user_hidden: bool) {
    if clear_user_hidden {
        rt.overlay.user_hidden = false;
    }
    rt.overlay.mode = OverlayInteractionMode::Locked;
    rt.overlay.preview_visible = false;
    rt.overlay.had_focus = false;
    rt.overlay.applied_style = None;
    rt.overlay.visibility = OverlayVisibilityState::Hidden;
}

fn persist_config(
    app: &AppHandle,
    controller: &AppController,
    config: &AppConfig,
) -> Result<bool, String> {
    let (prev_autostart, config_path, meta_scope_changed) = controller
        .with_runtime(|rt| {
            let scope_changed = rt.config.elo_bracket != config.elo_bracket
                || rt.config.champion_pool != config.champion_pool;
            Ok((rt.config.autostart, rt.config_path.clone(), scope_changed))
        })
        .map_err(|err| err.to_string())?;
    let autostart_changed = prev_autostart != config.autostart;
    if autostart_changed {
        apply_autostart(app, config.autostart)?;
    }
    if let Err(err) = config.save(&config_path) {
        if autostart_changed {
            let _ = apply_autostart(app, prev_autostart);
        }
        return Err(err.to_string());
    }
    Ok(meta_scope_changed)
}

fn reset_runtime_for_source(
    rt: &mut AppRuntime,
    mode: DataSourceMode,
) -> Result<AppSnapshot, AppError> {
    rt.active_data_source = mode;
    rt.recorder.clear();
    reset_overlay_runtime(rt, true);
    reset_machine_for_mode(&mut rt.machine, mode)
}

#[tauri::command]
async fn save_config(
    app: AppHandle,
    controller: State<'_, AppController>,
    config: AppConfig,
) -> Result<AppConfig, String> {
    let mut sanitized = config;
    sanitized.sanitize();
    sanitized.validate().map_err(|err| err.to_string())?;

    let meta_scope_changed = persist_config(&app, &controller, &sanitized)?;

    let (saved, mode_changed, hotkeys_changed, next_lockfile, emitted_snap) = controller
        .with_runtime(|rt| {
            let prev_config_source = rt.config.data_source;
            let prev_hotkeys = rt.config.hotkeys.clone();
            let reloaded = AppConfig::load_or_default(&rt.config_path)?;
            let mode_changed = prev_config_source != reloaded.data_source;
            let hotkeys_changed = prev_hotkeys != reloaded.hotkeys;
            let lockfile = optional_lockfile_path(&reloaded.lcu_lockfile_path);
            rt.config = reloaded.clone();
            let snap = if mode_changed {
                Some(reset_runtime_for_source(rt, reloaded.data_source)?)
            } else {
                None
            };
            Ok((reloaded, mode_changed, hotkeys_changed, lockfile, snap))
        })
        .map_err(|err| err.to_string())?;

    apply_config_side_effects(&app, &controller, next_lockfile, mode_changed).await;
    if meta_scope_changed {
        explorer::spawn_pool_prefetch(&app);
    }
    if mode_changed {
        clear_build_choice(&app, &controller);
    }
    if let Ok(current) = controller.with_runtime(|rt| Ok(rt.machine.snapshot().clone())) {
        reconcile_build_choice(&app, &controller, current.phase, &current);
    }
    let hotkey_result = if hotkeys_changed {
        sync_global_hotkeys(&app, &saved.hotkeys)
    } else {
        Ok(())
    };
    app.emit(CONFIG_EVENT, &saved)
        .map_err(|err| err.to_string())?;
    if let Some(snapshot) = emitted_snap {
        emit_snapshot(&app, &snapshot)?;
    }
    hotkey_result?;
    Ok(saved)
}

async fn apply_config_side_effects(
    app: &AppHandle,
    controller: &AppController,
    next_lockfile: Option<PathBuf>,
    mode_changed: bool,
) {
    {
        let mut coord = controller.coordinator.lock().await;
        coord.set_override_lockfile(next_lockfile);
        if mode_changed {
            coord.reset();
        }
    }
    if mode_changed {
        controller.ai_coordinator.lock().await.reset();
        controller.poller_notify.notify_one();
        controller.overlay_notify.notify_one();
        controller.augment_notify.notify_one();
        window::sync_overlay_window(app);
    }
}

#[tauri::command]
async fn set_data_source(
    app: AppHandle,
    controller: State<'_, AppController>,
    mode: DataSourceMode,
) -> Result<AppSnapshot, String> {
    let snapshot = controller
        .with_runtime(|rt| reset_runtime_for_source(rt, mode))
        .map_err(|err| err.to_string())?;
    controller.coordinator.lock().await.reset();
    controller.ai_coordinator.lock().await.reset();
    controller.poller_notify.notify_one();
    controller.overlay_notify.notify_one();
    controller.augment_notify.notify_one();
    window::sync_overlay_window(&app);
    clear_build_choice(&app, &controller);
    emit_snapshot(&app, &snapshot)?;
    Ok(snapshot)
}

#[tauri::command]
async fn toggle_overlay(
    app: AppHandle,
    allow_preview: Option<bool>,
) -> Result<OverlayStatus, String> {
    window::toggle_overlay_visibility(&app, allow_preview.unwrap_or(true))
}

#[tauri::command]
fn get_overlay_status(controller: State<'_, AppController>) -> Result<OverlayStatus, String> {
    controller
        .with_runtime(|rt| Ok(rt.overlay.status()))
        .map_err(|err| err.to_string())
}

#[tauri::command]
async fn set_overlay_mode(
    app: AppHandle,
    mode: OverlayInteractionMode,
) -> Result<OverlayStatus, String> {
    window::set_overlay_interaction_mode(&app, mode, true)
}

#[tauri::command]
fn set_overlay_hit_regions(
    controller: State<'_, AppController>,
    regions: Vec<HitRegion>,
) -> Result<(), String> {
    controller
        .with_runtime(|rt| {
            rt.overlay.hit_regions = regions;
            Ok(())
        })
        .map_err(|err| err.to_string())
}

#[tauri::command]
async fn sync_patch_data(
    controller: State<'_, AppController>,
    preferred_patch: Option<String>,
) -> Result<DataSyncStatus, String> {
    let status = sync_patch_now(&controller, preferred_patch.as_deref()).await?;
    info!(patch = %status.patch, items = status.item_count, "base patch synchronisée");
    Ok(status)
}

#[tauri::command]
fn get_patch_status(
    controller: State<'_, AppController>,
) -> Result<Option<DataSyncStatus>, String> {
    let _ = ensure_cached_db(&controller);
    controller
        .with_runtime(|rt| Ok(rt.patch_status.clone()))
        .map_err(|err| err.to_string())
}

#[tauri::command]
fn get_secret_status(controller: State<'_, AppController>) -> Result<SecretStatus, String> {
    let path = controller
        .with_runtime(|rt| Ok(rt.secrets_path.clone()))
        .map_err(|err| err.to_string())?;
    load_secret_status(&path).map_err(|err| err.to_string())
}

async fn update_secret_key(
    controller: &AppController,
    update: impl FnOnce(&Path) -> Result<SecretStatus, CoreError>,
) -> Result<SecretStatus, String> {
    let path = controller
        .with_runtime(|rt| Ok(rt.secrets_path.clone()))
        .map_err(|err| err.to_string())?;
    let status = update(&path).map_err(|err| err.to_string())?;
    controller.ai_coordinator.lock().await.invalidate_cache();
    Ok(status)
}

#[tauri::command]
async fn save_ai_api_key(
    controller: State<'_, AppController>,
    provider: AiProvider,
    api_key: String,
) -> Result<SecretStatus, String> {
    update_secret_key(&controller, |path| set_api_key(path, provider, &api_key)).await
}

#[tauri::command]
async fn clear_ai_api_key(
    controller: State<'_, AppController>,
    provider: AiProvider,
) -> Result<SecretStatus, String> {
    update_secret_key(&controller, |path| clear_api_key(path, provider)).await
}

pub(crate) fn resolve_active_db(
    controller: &AppController,
) -> Result<(EloBracket, String, Arc<PatchDatabase>, bool), String> {
    let (elo, mut patch, mut db, is_mock) = controller
        .with_runtime(|rt| {
            let patch = rt
                .patch_status
                .as_ref()
                .map_or_else(|| String::from("latest"), |st| st.patch.clone());
            let is_mock =
                rt.active_data_source == DataSourceMode::Mock || rt.machine.snapshot().is_mock;
            Ok((
                rt.config.elo_bracket,
                patch,
                rt.patch_db.as_ref().map(Arc::clone),
                is_mock,
            ))
        })
        .map_err(|err| err.to_string())?;

    if db.is_none()
        && let Some(cached) = ensure_cached_db(controller)
    {
        patch.clone_from(&cached.patch);
        db = Some(cached);
    }

    let (resolved, local_only) = db.map_or_else(
        || {
            let fallback = builtin_db();
            patch.clone_from(&fallback.patch);
            (fallback, true)
        },
        |synced| (synced, is_mock),
    );
    Ok((elo, patch, resolved, local_only))
}

async fn resolve_meta_with_policy(
    controller: &AppController,
    query: &MetaQuery,
    db: &PatchDatabase,
    local_only: bool,
) -> Result<MetaBuildData, String> {
    if local_only {
        let mut meta = build_offline_meta(query, Some(db));
        if query.role.is_aram_like() {
            meta.augment_synergies = synergies_for(&query.champion_key, Some(db));
        }
        return Ok(meta);
    }
    resolve_cached_meta(controller, query, Some(db)).await
}

async fn resolve_cached_meta(
    controller: &AppController,
    query: &MetaQuery,
    db: Option<&PatchDatabase>,
) -> Result<MetaBuildData, String> {
    let snapshot = controller.meta_service.snapshot_generated_at();
    let hit = controller
        .with_runtime(|rt| {
            Ok(rt
                .cached_meta
                .iter()
                .find(|(cached_query, data, stored_at, from)| {
                    let ttl = match data.source {
                        MetaSource::LocalPreset | MetaSource::Ugg => FALLBACK_META_MEMORY_TTL,
                        _ if cached_query.role == LaneRole::AramMayhem
                            && !has_augment_stats(&data.augment_synergies) =>
                        {
                            FALLBACK_META_MEMORY_TTL
                        }
                        _ => META_MEMORY_TTL,
                    };
                    cached_query == query && *from == snapshot && stored_at.elapsed() < ttl
                })
                .map(|(_, data, _, _)| data.clone()))
        })
        .map_err(|err| err.to_string())?;
    if let Some(meta) = hit {
        return Ok(meta);
    }

    let before = controller.meta_service.provider_health();
    let resolved = controller.meta_service.resolve_meta(query, db).await;
    for health in controller.meta_service.provider_health() {
        let was_broken = before
            .iter()
            .any(|old| old.provider == health.provider && old.status == HealthStatus::Broken);
        if health.status == HealthStatus::Broken && !was_broken {
            warn!(provider = %health.provider, detail = %health.detail, "format de la source méta modifié");
        }
    }
    controller
        .with_runtime(|rt| {
            rt.cached_meta.retain(|(q, _, _, _)| q != query);
            if rt.cached_meta.len() >= META_CACHE_CAPACITY {
                let _ = rt.cached_meta.remove(0);
            }
            rt.cached_meta
                .push((query.clone(), resolved.clone(), Instant::now(), snapshot));
            Ok(())
        })
        .map_err(|err| err.to_string())?;
    Ok(resolved)
}

fn pin_champ_select_build(controller: &AppController, query: &MetaQuery) {
    let _ = controller.with_runtime(|rt| {
        rt.champ_select_build = Some(ChampSelectBuildPin {
            query: query.clone(),
        });
        Ok(())
    });
}

async fn resolve_match_meta(
    controller: &AppController,
    in_game: &InGameState,
    mode: GameMode,
) -> Result<(Arc<PatchDatabase>, MetaBuildData), String> {
    let (elo, patch, db, local_only) = resolve_active_db(controller)?;
    let live_query = meta_query_for_match(in_game, mode, patch, elo, &db);
    let pin = controller
        .with_runtime(|rt| Ok(rt.champ_select_build.clone()))
        .ok()
        .flatten()
        .filter(|pin| {
            pin.query.champion_id == live_query.champion_id
                && pin.query.patch == live_query.patch
                && pin.query.elo == live_query.elo
        });
    let query = pin.as_ref().map_or(live_query, |p| p.query.clone());
    let meta = resolve_meta_with_policy(controller, &query, &db, local_only).await?;
    Ok((db, meta))
}

async fn resolve_augment_synergies(
    controller: &AppController,
    in_game: Option<&InGameState>,
    mode: GameMode,
) -> Result<(Arc<PatchDatabase>, Vec<AugmentSynergy>), String> {
    let Some(game) = in_game else {
        return Ok((resolve_active_db(controller)?.2, Vec::new()));
    };
    let (db, meta) = resolve_match_meta(controller, game, mode).await?;
    Ok((db, meta.augment_synergies))
}

fn read_in_game_state(
    controller: &AppController,
) -> Result<(Option<InGameState>, Option<GameMode>), String> {
    controller
        .with_runtime(|rt| {
            let snap = rt.machine.snapshot();
            Ok((snap.in_game.clone(), snap.game_mode))
        })
        .map_err(|err| err.to_string())
}

async fn evaluate_live_decision(
    controller: &AppController,
) -> Result<(InGameState, GameMode, Arc<PatchDatabase>, MatchDecision), String> {
    let (in_game, mode) = read_in_game_state(controller)?;
    let Some(in_game) = in_game else {
        return Err(String::from("aucune partie active"));
    };
    let mode = mode.unwrap_or(GameMode::RankedSolo);
    let (db, meta) = resolve_match_meta(controller, &in_game, mode).await?;
    let choice = current_build_choice(controller)?;
    let decision = evaluate_match_for_target(
        &in_game,
        mode,
        &db,
        &meta,
        choice.selection(meta.champion_id),
    );
    Ok((in_game, mode, db, decision))
}

#[tauri::command]
async fn get_match_decision(controller: State<'_, AppController>) -> Result<MatchDecision, String> {
    let (_, _, _, decision) = evaluate_live_decision(&controller).await?;
    let _ = controller.with_runtime(|rt| {
        rt.recorder.note_decision(&decision);
        Ok(())
    });
    Ok(decision)
}

#[tauri::command]
async fn get_overlay_preview(
    controller: State<'_, AppController>,
    aram: bool,
) -> Result<Option<OverlayPreview>, String> {
    let (elo, _, db, _) = resolve_active_db(&controller)?;
    Ok(overlay_preview(aram, &db, elo))
}

fn current_build_choice(controller: &AppController) -> Result<BuildChoice, String> {
    controller
        .with_runtime(|rt| Ok(rt.build_choice.clone()))
        .map_err(|err| err.to_string())
}

pub(crate) fn resolve_ai_runtime(
    controller: &AppController,
    http: &Arc<dyn JsonHttpClient>,
) -> Result<(AiConfig, Option<Box<dyn DecisionAdvisor>>), String> {
    let (ai_cfg, secrets_path, is_mock) = controller
        .with_runtime(|rt| {
            let is_mock =
                rt.active_data_source == DataSourceMode::Mock || rt.machine.snapshot().is_mock;
            Ok((rt.config.ai.clone(), rt.secrets_path.clone(), is_mock))
        })
        .map_err(|err| err.to_string())?;
    if ai_cfg.provider == AiProvider::Off {
        return Ok((ai_cfg, None));
    }
    let api_key = read_api_key(&secrets_path, ai_cfg.provider).ok().flatten();
    let advisor = build_advisor(&ai_cfg, api_key.as_deref(), Arc::clone(http), is_mock)
        .ok()
        .flatten();
    Ok((ai_cfg, advisor))
}

#[tauri::command]
async fn get_ai_match_advice(
    controller: State<'_, AppController>,
    force: Option<bool>,
) -> Result<MatchAdviceEnvelope, String> {
    let (in_game, mode, db, decision) = evaluate_live_decision(&controller).await?;
    let ctx = build_match_context(&in_game, mode, &decision, &db);
    let (ai_cfg, advisor) = resolve_ai_runtime(&controller, &controller.ai_http)?;
    let mut ai = controller.ai_coordinator.lock().await;
    ai.advise_match(&ctx, &ai_cfg, advisor.as_deref(), force.unwrap_or(false))
        .await
        .map_err(|err| err.to_string())
}

async fn eval_mayhem_local(
    controller: &AppController,
    offered: &[MayhemAugmentSnapshot],
    picked: &[MayhemAugmentSnapshot],
    rerolls_remaining: u8,
    reroll_available: Option<&[bool]>,
) -> Result<
    (
        Option<InGameState>,
        Arc<PatchDatabase>,
        Option<scio_core::engine::threat::EnemyThreatProfile>,
        MayhemPickAdvice,
    ),
    String,
> {
    let (in_game, mode) = read_in_game_state(controller)?;
    let mode = mode.unwrap_or(GameMode::AramMayhem);
    let (db, synergies) = resolve_augment_synergies(controller, in_game.as_ref(), mode).await?;
    let threat = in_game
        .as_ref()
        .map(|ig| compute_enemy_threat(ig, &db, GameMap::from_game_mode(mode)));
    let champion = in_game
        .as_ref()
        .map_or("Jinx", |ig| ig.active_champion.as_str());
    let fallback_avail = in_game
        .as_ref()
        .and_then(|ig| ig.mayhem.as_ref())
        .map_or_default(MayhemStateSnapshot::available_rerolls);
    let available = reroll_available.unwrap_or(&fallback_avail);
    let local = evaluate_offered_augments(
        champion,
        offered,
        picked,
        (rerolls_remaining, available),
        (threat.as_ref(), Some(&db), &synergies),
    );
    Ok((in_game, db, threat, local))
}

#[tauri::command]
async fn get_ai_augment_advice(
    controller: State<'_, AppController>,
    offered: Vec<MayhemAugmentSnapshot>,
    picked: Vec<MayhemAugmentSnapshot>,
    rerolls_remaining: u8,
    force: Option<bool>,
) -> Result<AugmentAdviceEnvelope, String> {
    let (in_game, db, threat, local) =
        eval_mayhem_local(&controller, &offered, &picked, rerolls_remaining, None).await?;
    let ctx = build_augment_context(
        in_game.as_ref(),
        &offered,
        &picked,
        rerolls_remaining,
        (&local, threat.as_ref(), &db),
    );
    let (ai_cfg, advisor) = resolve_ai_runtime(&controller, &controller.ai_http)?;
    let mut ai = controller.ai_coordinator.lock().await;
    ai.advise_augments(&ctx, &ai_cfg, advisor.as_deref(), force.unwrap_or(false))
        .await
        .map_err(|err| err.to_string())
}

struct ResolvedChampSelectMeta {
    elo: EloBracket,
    patch: String,
    db: Arc<PatchDatabase>,
    local_only: bool,
    role: LaneRole,
    override_id: Option<u32>,
    local_query: MetaQuery,
}

fn resolve_champ_select_context(
    controller: &AppController,
    cs: &ChampSelectState,
    mode: GameMode,
    pool: &ChampionPoolConfig,
    overrides: (Option<&str>, Option<LaneRole>),
) -> Result<ResolvedChampSelectMeta, String> {
    let (opponent_override, role_override) = overrides;
    let (elo, patch, db, local_only) = resolve_active_db(controller)?;
    let champ_profile = db
        .champion_by_id(cs.local_champion_id)
        .or_else(|| db.champion_by_name(&cs.local_champion));
    let (role, _) = resolve_lane_role(
        mode,
        &cs.assigned_role,
        role_override,
        (&cs.local_champion, champ_profile, Some(pool)),
    );
    let override_id = opponent_override
        .and_then(|name| db.champion_by_name(name))
        .map(|champ| champ.id);
    let local_query =
        meta_query_for_champ_select(cs, role, patch.clone(), elo, (Some(&db), override_id));
    Ok(ResolvedChampSelectMeta {
        elo,
        patch,
        db,
        local_only,
        role,
        override_id,
        local_query,
    })
}

async fn fetch_opponent_meta(
    controller: &AppController,
    cs: &ChampSelectState,
    ctx: &ResolvedChampSelectMeta,
) -> Result<Option<MetaBuildData>, String> {
    let opp_id = ctx.override_id.or(cs.detected_opponent_id);
    let Some(id) = opp_id.filter(|_| !ctx.role.is_aram_like()) else {
        return Ok(None);
    };
    let key = ctx
        .db
        .champion_by_id(id)
        .map_or_else(|| cs.detected_opponent.clone(), |c| c.key.clone());
    let opp_query = MetaQuery {
        patch: ctx.patch.clone(),
        champion_id: id,
        champion_key: key,
        role: ctx.role,
        elo: ctx.elo,
        opponent_id: None,
    };
    resolve_meta_with_policy(controller, &opp_query, &ctx.db, ctx.local_only)
        .await
        .map(Some)
}

#[tauri::command]
async fn get_champ_select_bundle(
    controller: State<'_, AppController>,
    opponent_override: Option<String>,
    role_override: Option<LaneRole>,
) -> Result<ChampSelectBundle, String> {
    let (_, mode, cs_opt, pool) = read_champ_select_import_state(&controller)?;
    let Some(cs) = cs_opt else {
        return Err(String::from("aucune sélection de champion active"));
    };

    let flash_key = controller
        .with_runtime(|rt| {
            let overrides = DraftOverrides {
                opponent: opponent_override.clone(),
                role: role_override,
            };
            rt.draft_overrides = (cs.local_champion_id, overrides);
            Ok(rt.config.flash_key)
        })
        .map_err(|err| err.to_string())?;
    let resolved = resolve_champ_select_context(
        &controller,
        &cs,
        mode,
        &pool,
        (opponent_override.as_deref(), role_override),
    )?;
    let (local_meta, opp_meta) = if cs.local_champion_id == 0 {
        let opp = fetch_opponent_meta(&controller, &cs, &resolved).await?;
        (MetaBuildData::empty_for(&resolved.local_query), opp)
    } else {
        tokio::try_join!(
            resolve_meta_with_policy(
                &controller,
                &resolved.local_query,
                &resolved.db,
                resolved.local_only,
            ),
            fetch_opponent_meta(&controller, &cs, &resolved),
        )?
    };

    if cs.local_champion_id != 0 {
        pin_champ_select_build(&controller, &resolved.local_query);
    }
    let ctx = ChampSelectContext {
        db: &resolved.db,
        pool: &pool,
        opponent_override: opponent_override.as_deref(),
        role_override,
        flash_key,
    };
    Ok(build_champ_select_bundle(
        &cs,
        mode,
        local_meta,
        opp_meta.as_ref(),
        ctx,
    ))
}

#[tauri::command]
fn search_augments(
    controller: State<'_, AppController>,
    query: String,
) -> Result<Vec<AugmentEntry>, String> {
    let (_, _, db, _) = resolve_active_db(&controller)?;
    let pool = controller
        .with_runtime(|rt| Ok(rt.machine.snapshot().game_mode))
        .ok()
        .flatten()
        .and_then(GameMode::augment_pool)
        .unwrap_or(AugmentPool::Mayhem);
    let find = |target: Option<AugmentPool>| -> Vec<AugmentEntry> {
        db.search_augments(&query, target)
            .into_iter()
            .take(12)
            .cloned()
            .collect()
    };
    let hits = find(Some(pool));
    Ok(if hits.is_empty() { find(None) } else { hits })
}

#[tauri::command]
async fn get_augment_ranking(
    controller: State<'_, AppController>,
) -> Result<Vec<AugmentSynergy>, String> {
    let (in_game, mode) = read_in_game_state(&controller)?;
    let Some(mode) = mode.filter(|mode| mode.augment_pool().is_some()) else {
        return Ok(Vec::new());
    };
    Ok(
        resolve_augment_synergies(&controller, in_game.as_ref(), mode)
            .await?
            .1,
    )
}

#[tauri::command]
async fn evaluate_mayhem_augments(
    controller: State<'_, AppController>,
    offered: Vec<MayhemAugmentSnapshot>,
    picked: Vec<MayhemAugmentSnapshot>,
    rerolls_remaining: u8,
    reroll_available: Option<Vec<bool>>,
) -> Result<MayhemPickAdvice, String> {
    let avail = reroll_available.unwrap_or_default();
    Ok(eval_mayhem_local(
        &controller,
        &offered,
        &picked,
        rerolls_remaining,
        Some(&avail),
    )
    .await?
    .3)
}

#[tauri::command]
fn get_icon_manifest(controller: State<'_, AppController>) -> Result<IconManifest, String> {
    let (_, _, db, _) = resolve_active_db(&controller)?;
    Ok(icon_manifest(&db))
}

#[tauri::command]
fn get_item_card(
    controller: State<'_, AppController>,
    id: u32,
) -> Result<Option<ItemCard>, String> {
    let (_, _, db, _) = resolve_active_db(&controller)?;
    Ok(db.item_card(id))
}

#[tauri::command]
fn list_champions(controller: State<'_, AppController>) -> Result<Vec<String>, String> {
    let (_, _, db, _) = resolve_active_db(&controller)?;
    let mut names: Vec<String> = db
        .champions
        .values()
        .map(|champ| champ.name.clone())
        .collect();
    names.sort();
    Ok(names)
}

fn ensure_same_live_champ_select(
    controller: &AppController,
    expected_champion_id: u32,
) -> Result<(), String> {
    let same = controller
        .with_runtime(|rt| {
            let snap = rt.machine.snapshot();
            Ok(rt.active_data_source == DataSourceMode::Live
                && snap.phase == AppPhase::ChampSelect
                && snap
                    .champ_select
                    .as_ref()
                    .is_some_and(|active| active.local_champion_id == expected_champion_id))
        })
        .map_err(|err| err.to_string())?;
    if !same {
        return Err(String::from(
            "le champion sélectionné a changé, import annulé",
        ));
    }
    Ok(())
}

pub(crate) fn read_champ_select_import_state(
    controller: &AppController,
) -> Result<(bool, GameMode, Option<ChampSelectState>, ChampionPoolConfig), String> {
    controller
        .with_runtime(|rt| {
            let snap = rt.machine.snapshot();
            Ok((
                rt.active_data_source == DataSourceMode::Mock || snap.is_mock,
                snap.game_mode.unwrap_or(GameMode::RankedSolo),
                snap.champ_select.clone(),
                rt.config.champion_pool.clone(),
            ))
        })
        .map_err(|err| err.to_string())
}

fn validate_live_import_target(
    cs_opt: Option<ChampSelectState>,
    expected_champion_id: Option<u32>,
    no_champion_msg: &str,
) -> Result<ChampSelectState, String> {
    let Some(cs) = cs_opt else {
        return Err(String::from("aucune sélection de champion active"));
    };
    if cs.local_champion_id == 0 {
        return Err(String::from(no_champion_msg));
    }
    if let Some(expected) = expected_champion_id
        && expected != cs.local_champion_id
    {
        return Err(String::from(
            "le champion sélectionné a changé, import annulé",
        ));
    }
    Ok(cs)
}

pub(crate) fn apply_mock_transition(
    app: &AppHandle,
    controller: &AppController,
    build: impl FnOnce(&mut MockEngine) -> AppSnapshot,
) -> Result<AppSnapshot, String> {
    let snapshot = controller
        .with_runtime(|rt| {
            let next = build(&mut rt.mock);
            Ok(rt.machine.transition_to(next)?.clone())
        })
        .map_err(|err| err.to_string())?;
    emit_snapshot(app, &snapshot)?;
    Ok(snapshot)
}

#[tauri::command]
async fn import_runes(
    app: AppHandle,
    controller: State<'_, AppController>,
    request: Option<ImportRunesRequest>,
) -> Result<AppSnapshot, String> {
    let req = request.unwrap_or_default();
    let (is_mock, mode, cs_opt, pool) = read_champ_select_import_state(&controller)?;

    if is_mock {
        return apply_mock_transition(&app, &controller, |m| {
            m.simulate_rune_import(req.page.as_ref())
        });
    }

    let cs = validate_live_import_target(
        cs_opt,
        req.expected_champion_id,
        "sélectionnez d'abord un champion avant d'importer les runes",
    )?;
    let rune_page = resolve_rune_page_for_import(&controller, &cs, mode, &pool, &req).await?;
    ensure_same_live_champ_select(&controller, cs.local_champion_id)?;
    let imported_name = controller
        .coordinator
        .lock()
        .await
        .import_runes(&rune_page, Some(&cs))
        .await
        .map_err(|err| err.to_string())?;

    info!(page = %imported_name, "page de runes importée sur clic explicite");
    finish_live_import(
        &app,
        &controller,
        cs.local_champion_id,
        format!("Runes importées dans le client : {imported_name}"),
        |active_cs| {
            active_cs.runes_imported = true;
            imported_name.clone_into(&mut active_cs.rune_page_name);
            active_cs.imported_runes = Some(ImportedRunes {
                champion_id: active_cs.local_champion_id,
                opponent_id: active_cs.detected_opponent_id,
                page_name: imported_name.clone(),
                perk_ids: collect_valid_perks(&rune_page).unwrap_or_default(),
            });
        },
    )
}

#[tauri::command]
async fn import_item_set(
    app: AppHandle,
    controller: State<'_, AppController>,
    request: Option<ImportItemSetRequest>,
) -> Result<AppSnapshot, String> {
    let req = request.unwrap_or_default();
    let (is_mock, mode, cs_opt, pool) = read_champ_select_import_state(&controller)?;

    if is_mock {
        let title = cs_opt.map(|cs| format!("Scio • {}", cs.local_champion));
        return apply_mock_transition(&app, &controller, |m| {
            m.simulate_item_set_import(title.as_deref(), req.page_id)
        });
    }
    import_live_item_set(&app, &controller, (mode, cs_opt, &pool), &req).await
}

pub(crate) async fn import_live_item_set(
    app: &AppHandle,
    controller: &AppController,
    import_state: (GameMode, Option<ChampSelectState>, &ChampionPoolConfig),
    req: &ImportItemSetRequest,
) -> Result<AppSnapshot, String> {
    let (mode, cs_opt, pool) = import_state;
    let cs = validate_live_import_target(
        cs_opt,
        req.expected_champion_id,
        "sélectionnez d'abord un champion avant d'importer le set d'items",
    )?;
    let item_sets = build_live_item_sets(controller, &cs, mode, pool, req).await?;
    ensure_same_live_champ_select(controller, cs.local_champion_id)?;
    let imported_title = controller
        .coordinator
        .lock()
        .await
        .import_item_sets(&item_sets, req.page_id.as_deref(), Some(&cs))
        .await
        .map_err(|err| err.to_string())?;

    info!(set = %imported_title, "set d'items importé");
    finish_live_import(
        app,
        controller,
        cs.local_champion_id,
        format!("Pages d'items importées dans la boutique : {imported_title}"),
        |active_cs| {
            active_cs.item_set_imported = true;
            imported_title.clone_into(&mut active_cs.item_set_name);
            active_cs.item_set_page_id.clone_from(&req.page_id);
        },
    )
}

async fn build_live_item_sets(
    controller: &AppController,
    cs: &ChampSelectState,
    mode: GameMode,
    pool: &ChampionPoolConfig,
    req: &ImportItemSetRequest,
) -> Result<Vec<scio_core::lcu::item_sets::LcuItemSetPayload>, String> {
    let resolved = resolve_champ_select_context(
        controller,
        cs,
        mode,
        pool,
        (req.opponent_override.as_deref(), req.role_override),
    )?;
    let meta = resolve_meta_with_policy(
        controller,
        &resolved.local_query,
        &resolved.db,
        resolved.local_only,
    )
    .await?;
    pin_champ_select_build(controller, &resolved.local_query);
    build_scio_item_sets(&ItemSetBuildInput {
        cs,
        mode,
        meta: &meta,
        page_id: req.page_id.as_deref(),
        db: &resolved.db,
    })
    .map_err(|err| err.to_string())
}

pub(crate) fn finish_live_import(
    app: &AppHandle,
    controller: &AppController,
    champion_id: u32,
    note: String,
    apply: impl FnOnce(&mut ChampSelectState),
) -> Result<AppSnapshot, String> {
    let (snapshot, changed) = controller
        .with_runtime(|rt| {
            let current = rt.machine.snapshot();
            let same_session = rt.active_data_source == DataSourceMode::Live
                && current.phase == AppPhase::ChampSelect
                && current
                    .champ_select
                    .as_ref()
                    .is_some_and(|active_cs| active_cs.local_champion_id == champion_id);
            if !same_session {
                return Ok((current.clone(), false));
            }
            let mut next = current.clone();
            if let Some(active_cs) = next.champ_select.as_mut() {
                apply(active_cs);
            }
            next.last_event_note = Some(note);
            Ok((rt.machine.transition_to(next)?.clone(), true))
        })
        .map_err(|err| err.to_string())?;
    if changed {
        emit_snapshot(app, &snapshot)?;
    }
    Ok(snapshot)
}

async fn resolve_rune_page_for_import(
    controller: &AppController,
    cs: &ChampSelectState,
    mode: GameMode,
    pool: &ChampionPoolConfig,
    req: &ImportRunesRequest,
) -> Result<RunePageRecommendation, String> {
    if let Some(page) = req.page.clone() {
        return Ok(page);
    }
    let resolved = resolve_champ_select_context(
        controller,
        cs,
        mode,
        pool,
        (req.opponent_override.as_deref(), req.role_override),
    )?;
    let meta = resolve_meta_with_policy(
        controller,
        &resolved.local_query,
        &resolved.db,
        resolved.local_only,
    )
    .await?;
    let page = meta
        .rune_page
        .ok_or_else(|| String::from("aucune page de runes recommandée disponible"))?;
    let threats = DraftThreats::for_draft(cs, &resolved.db, req.opponent_override.as_deref());
    Ok(adapt_rune_page(&page, &threats).page)
}

#[tauri::command]
async fn mock_select_scenario(
    app: AppHandle,
    controller: State<'_, AppController>,
    scenario: MockScenarioId,
) -> Result<AppSnapshot, String> {
    let (snapshot, switched_from_live, prev_phase) = controller
        .with_runtime(|rt| {
            let prev_phase = rt.machine.snapshot().phase;
            let was_live = rt.active_data_source == DataSourceMode::Live;
            rt.active_data_source = DataSourceMode::Mock;
            if was_live {
                reset_overlay_runtime(rt, true);
            }
            let next = rt.mock.load_scenario(scenario);
            if !StateMachine::can_transition(rt.machine.snapshot().phase, next.phase) {
                let _ = rt.machine.reset_to_idle();
            }
            Ok((
                rt.machine.transition_to(next)?.clone(),
                was_live,
                prev_phase,
            ))
        })
        .map_err(|err| err.to_string())?;
    controller.ai_coordinator.lock().await.reset();
    clear_build_choice(&app, &controller);
    reconcile_build_choice(&app, &controller, prev_phase, &snapshot);
    if switched_from_live {
        controller.overlay_notify.notify_one();
        controller.augment_notify.notify_one();
        window::sync_overlay_window(&app);
    }
    window::hotkeys::resync_flash_hotkeys(&app, prev_phase, snapshot.phase);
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
    apply_mock_transition(&app, &controller, |m| m.advance_time(delta_sec))
}

#[tauri::command]
fn mock_simulate_back(
    app: AppHandle,
    controller: State<'_, AppController>,
    gold: u32,
) -> Result<AppSnapshot, String> {
    apply_mock_transition(&app, &controller, |m| m.simulate_back(gold))
}

#[tauri::command]
fn mock_toggle_combat(
    app: AppHandle,
    controller: State<'_, AppController>,
) -> Result<AppSnapshot, String> {
    apply_mock_transition(&app, &controller, MockEngine::toggle_combat)
}

#[tauri::command]
fn mock_reroll_augments(
    app: AppHandle,
    controller: State<'_, AppController>,
) -> Result<AppSnapshot, String> {
    apply_mock_transition(&app, &controller, MockEngine::simulate_mayhem_reroll)
}

#[tauri::command]
fn get_meta_health(controller: State<'_, AppController>) -> MetaHealthReport {
    controller.meta_service.health_report()
}

#[tauri::command]
fn copy_text(app: AppHandle, text: String) -> Result<(), String> {
    use tauri_plugin_clipboard_manager::ClipboardExt as _;
    if text.chars().count() > 500 {
        return Err(String::from("texte trop long pour le presse-papiers"));
    }
    app.clipboard()
        .write_text(text)
        .map_err(|err| format!("copie impossible : {err}"))
}

pub(crate) fn ensure_window(
    app: &AppHandle,
    label: &str,
) -> Result<tauri::WebviewWindow, tauri::Error> {
    if let Some(existing) = app.get_webview_window(label) {
        return Ok(existing);
    }
    let controller = app.try_state::<AppController>();
    let _guard = controller.as_ref().and_then(|c| c.window_lock.lock().ok());
    if let Some(existing) = app.get_webview_window(label) {
        return Ok(existing);
    }
    let config = app
        .config()
        .app
        .windows
        .iter()
        .find(|cfg| cfg.label == label)
        .ok_or(tauri::Error::WebviewNotFound)?;
    let builder = tauri::WebviewWindowBuilder::from_config(app, config)?;
    #[cfg(windows)]
    let builder = builder.additional_browser_args(window::win32::WEBVIEW2_BROWSER_ARGS);
    let created = match builder.build() {
        Ok(win) => win,
        Err(err) => app.get_webview_window(label).ok_or(err)?,
    };
    if label == "main"
        && let Some(ctrl) = controller.as_ref()
    {
        ctrl.sync_notify.notify_one();
    }
    Ok(created)
}

fn suspend_main_webview(window: &tauri::WebviewWindow) {
    if !MAIN_SUSPENDED.swap(true, Ordering::AcqRel) {
        window::win32::suspend_webview(window);
    }
}

pub(crate) fn preload_meta(app: &AppHandle) {
    let app = app.clone();
    drop(tauri::async_runtime::spawn(async move {
        let handle = app.clone();
        let db = tauri::async_runtime::spawn_blocking(move || {
            ensure_cached_db(&handle.state::<AppController>())
        })
        .await
        .ok()
        .flatten();
        if let Some(db) = db {
            let _ = app
                .state::<AppController>()
                .meta_service
                .snapshot_for(&db.patch)
                .await;
        }
    }));
}

fn resume_main_webview(window: &tauri::WebviewWindow) {
    if MAIN_SUSPENDED.swap(false, Ordering::AcqRel) {
        window::win32::resume_webview(window);
    }
}

fn reveal_main(win: &tauri::WebviewWindow) {
    resume_main_webview(win);
    let _ = win.unminimize();
    let _ = win.show();
    let _ = win.set_focus();
}

pub(crate) fn destroy_main_window(app: &AppHandle) {
    let Some(main_win) = app.get_webview_window("main") else {
        return;
    };
    let should_destroy = app
        .try_state::<AppController>()
        .and_then(|c| {
            c.with_runtime(|rt| {
                let first = rt.windows.main == WindowCloseState::Idle;
                rt.windows.main = WindowCloseState::Destroying;
                Ok(first)
            })
            .ok()
        })
        .unwrap_or(true);
    if should_destroy
        && main_win.destroy().is_err()
        && let Some(controller) = app.try_state::<AppController>()
    {
        let _ = controller.with_runtime(|rt| {
            rt.windows.main = WindowCloseState::Idle;
            Ok(())
        });
    }
}

fn focus_main_window(app: &AppHandle) {
    let deferred = app
        .try_state::<AppController>()
        .and_then(|c| {
            c.with_runtime(|rt| {
                if rt.windows.main != WindowCloseState::Idle {
                    rt.windows.main = WindowCloseState::ReopenPending;
                    return Ok(true);
                }
                Ok(false)
            })
            .ok()
        })
        .unwrap_or(false);
    if deferred {
        return;
    }
    if let Some(win) = app.get_webview_window("main") {
        reveal_main(&win);
        return;
    }
    let handle = app.clone();
    drop(tauri::async_runtime::spawn(async move {
        match ensure_window(&handle, "main") {
            Ok(win) => reveal_main(&win),
            Err(err) => warn!(%err, "impossible d'ouvrir la fenêtre principale"),
        }
    }));
}

fn on_main_destroyed(app: &AppHandle) {
    MAIN_SUSPENDED.store(false, Ordering::Release);
    let reopen = app
        .try_state::<AppController>()
        .and_then(|c| {
            c.with_runtime(|rt| {
                let prev = std::mem::replace(&mut rt.windows.main, WindowCloseState::Idle);
                Ok(prev == WindowCloseState::ReopenPending)
            })
            .ok()
        })
        .unwrap_or(false);
    if reopen {
        focus_main_window(app);
    }
}

fn handle_window_event(window: &tauri::Window, event: &tauri::WindowEvent) {
    match (window.label(), event) {
        ("main", tauri::WindowEvent::CloseRequested { .. }) => {
            if let Some(controller) = window.app_handle().try_state::<AppController>() {
                let _ = controller.with_runtime(|rt| {
                    rt.windows.main = WindowCloseState::Destroying;
                    Ok(())
                });
            }
        }
        ("main", tauri::WindowEvent::Destroyed) => on_main_destroyed(window.app_handle()),
        ("main", tauri::WindowEvent::Resized(size)) => {
            if let Some(webview) = window.app_handle().get_webview_window("main") {
                if (size.width == 0 && size.height == 0) || window.is_minimized().unwrap_or(false) {
                    suspend_main_webview(&webview);
                } else {
                    resume_main_webview(&webview);
                }
            }
        }
        ("main", tauri::WindowEvent::Focused(true)) => {
            if let Some(webview) = window.app_handle().get_webview_window("main") {
                resume_main_webview(&webview);
            }
        }
        ("overlay", tauri::WindowEvent::CloseRequested { api, .. }) => {
            api.prevent_close();
            let handle = window.app_handle().clone();
            drop(tauri::async_runtime::spawn(async move {
                let _ = window::toggle_overlay_visibility(&handle, false);
            }));
        }
        ("overlay", tauri::WindowEvent::Destroyed) => {
            window::on_overlay_destroyed(window.app_handle());
        }
        _ => {}
    }
}

fn schedule_working_set_trim(app: AppHandle) {
    drop(tauri::async_runtime::spawn(async move {
        tokio::time::sleep(WORKING_SET_TRIM_DELAY).await;
        if app.webview_windows().is_empty() {
            window::win32::trim_process_working_set();
        }
    }));
}

fn handle_second_instance(app: &AppHandle, args: &[String]) {
    if !args.iter().any(|arg| arg == "--minimized") {
        focus_main_window(app);
    }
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
            TRAY_OPEN_ID => focus_main_window(app_handle),
            TRAY_OVERLAY_ID => {
                let handle = app_handle.clone();
                drop(tauri::async_runtime::spawn(async move {
                    let _ = window::toggle_overlay_visibility(&handle, true);
                }));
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
            {
                focus_main_window(tray.app_handle());
            }
        });

    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }

    let _ = builder.build(app)?;
    Ok(())
}

fn setup_app(app: &tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let app_handle = app.handle();
    let config_dir = app.path().app_config_dir()?;
    let cache_dir = app.path().app_cache_dir()?;
    let log_dir = app.path().app_log_dir()?;
    let log_guard = init_logging(&log_dir).ok();
    let controller =
        AppController::new(config_dir.join("config.toml"), cache_dir.clone(), log_guard)
            .map_err(|err| std::io::Error::other(err.to_string()))?;
    let (initial_autostart, initial_hotkeys) = controller
        .with_runtime(|rt| Ok((rt.config.autostart, rt.config.hotkeys.clone())))
        .map_err(|err| std::io::Error::other(err.to_string()))?;
    let shared_http = controller.shared_http.clone();
    let overlay_notify = Arc::clone(&controller.overlay_notify);
    let hover_notify = Arc::clone(&controller.hover_notify);
    let augment_notify = Arc::clone(&controller.augment_notify);
    let poller_notify = Arc::clone(&controller.poller_notify);
    let sync_notify = Arc::clone(&controller.sync_notify);
    let _ = app.manage(controller);
    icon_protocol::install(app_handle, cache_dir.clone(), shared_http.clone());
    if cfg!(windows) {
        let legacy_replays = cache_dir.join("replays");
        drop(tauri::async_runtime::spawn_blocking(move || {
            let keep = requested_replays_dir().is_some();
            if let Err(err) = clean_legacy_replays_once(&legacy_replays, keep) {
                warn!(%err, "anciens enregistrements de parties non supprimés");
            }
        }));
    }
    let minimized = std::env::args().any(|arg| arg == "--minimized");
    if minimized {
        schedule_working_set_trim(app_handle.clone());
    } else {
        let _ = ensure_window(app_handle, "main")?;
        preload_meta(app_handle);
    }
    setup_tray(app_handle)?;
    let boot_handle = app_handle.clone();
    drop(tauri::async_runtime::spawn(async move {
        sync_autostart_on_boot(&boot_handle, initial_autostart);
        if let Err(err) = sync_global_hotkeys(&boot_handle, &initial_hotkeys) {
            warn!(%err, "enregistrement initial des raccourcis globaux incomplet");
        }
    }));
    window::spawn_overlay_watcher(app_handle.clone(), overlay_notify, hover_notify);
    spawn_patch_sync_loop(app_handle.clone(), sync_notify);
    spawn_poller(app_handle.clone(), poller_notify);
    augment_watcher::spawn(app_handle.clone(), cache_dir, shared_http, augment_notify);
    info!("Scio démarré");
    Ok(())
}

fn with_plugins(builder: tauri::Builder<tauri::Wry>) -> tauri::Builder<tauri::Wry> {
    builder
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            handle_second_instance(app, &args);
        }))
        .plugin(
            tauri_plugin_autostart::Builder::new()
                .arg("--minimized")
                .build(),
        )
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(handle_global_shortcut)
                .build(),
        )
}

fn handle_run_event(app_handle: &AppHandle, event: tauri::RunEvent) {
    match event {
        tauri::RunEvent::ExitRequested {
            code: None, api, ..
        } => api.prevent_exit(),
        tauri::RunEvent::WindowEvent {
            event: tauri::WindowEvent::Destroyed,
            ..
        } if app_handle.webview_windows().is_empty() => {
            schedule_working_set_trim(app_handle.clone());
        }
        _ => {}
    }
}

fn with_commands(builder: tauri::Builder<tauri::Wry>) -> tauri::Builder<tauri::Wry> {
    builder.invoke_handler(tauri::generate_handler![
        get_snapshot,
        get_config,
        save_config,
        set_data_source,
        toggle_overlay,
        get_overlay_status,
        set_overlay_mode,
        set_overlay_hit_regions,
        sync_patch_data,
        get_patch_status,
        get_secret_status,
        save_ai_api_key,
        clear_ai_api_key,
        get_meta_health,
        explorer::explore_champion,
        explorer::list_champion_index,
        get_match_decision,
        get_overlay_preview,
        get_build_choice,
        set_build_choice,
        get_ai_match_advice,
        get_ai_augment_advice,
        get_champ_select_bundle,
        draft::get_draft_coach,
        draft::import_summoner_spells,
        search_augments,
        get_augment_ranking,
        evaluate_mayhem_augments,
        list_champions,
        get_icon_manifest,
        get_item_card,
        import_runes,
        import_item_set,
        mock_select_scenario,
        mock_advance_time,
        mock_simulate_back,
        mock_toggle_combat,
        copy_text,
        mock_reroll_augments,
        memory::get_latest_debrief,
        memory::get_recent_matches,
        memory::get_debrief,
        memory::get_matchup_note,
        memory::list_noted_opponents,
        memory::save_matchup_note,
        memory::get_personal_stats,
        memory::get_build_review,
        memory::import_match_history,
        memory::player_profile,
        memory::get_lobby,
        memory::summarize_debrief,
        updater::check_for_update,
        updater::install_update
    ])
}

pub fn run() {
    let result = with_commands(with_plugins(icon_protocol::register(
        tauri::Builder::default(),
    )))
    .on_window_event(handle_window_event)
    .setup(|app| setup_app(app))
    .build(tauri::generate_context!());

    match result {
        Ok(app) => app.run(handle_run_event),
        Err(err) => error!(%err, "erreur fatale Tauri"),
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    use scio_core::ai::coordinator::AiCoordinator;
    use scio_core::config::{DataSourceMode, EloBracket};
    use scio_core::connector::LiveConnectorCoordinator;
    use scio_core::data::DataSyncService;
    use scio_core::data::types::PatchDatabase;
    use scio_core::error::CoreError;
    use scio_core::http::{
        AiHttpClient, BoxFuture, HttpClient, JsonHttpClient, LocalApiClient, LoopbackHttpClient,
        ReqwestHttpClient,
    };
    use scio_core::meta::MetaService;
    use scio_core::meta::snapshot::{
        MetaSnapshot, SNAPSHOT_SCHEMA_VERSION, encode_gzip, snapshot_key, unix_now_secs,
    };
    use scio_core::meta::types::{LaneRole, MetaBuildData, MetaQuery, MetaSource};
    use scio_core::state::{AppPhase, AppSnapshot, ChampSelectState, StateMachine};
    use tokio::sync::{Mutex as AsyncMutex, Notify};

    use super::{
        AppController, AppRuntime, FALLBACK_META_MEMORY_TTL, ensure_same_live_champ_select,
        reset_machine_for_mode, resolve_cached_meta,
    };
    use crate::connectors::{
        claim_auto_item_set_import, claim_lcu_patch_sync, sync_lcu_patch_if_needed,
    };
    use crate::memory::MemoryState;

    #[derive(Debug, Default)]
    struct CountingOfflineHttp(AtomicUsize);

    impl HttpClient for CountingOfflineHttp {
        fn get_text<'a>(&'a self, url: &'a str) -> BoxFuture<'a, Result<String, CoreError>> {
            let _ = self.0.fetch_add(1, Ordering::Relaxed);
            let url = url.to_owned();
            Box::pin(async move {
                Err(CoreError::Http {
                    url,
                    message: String::from("hors-ligne"),
                })
            })
        }
    }

    fn test_controller(tag: &str) -> Result<(Arc<CountingOfflineHttp>, AppController), String> {
        let http = Arc::new(CountingOfflineHttp::default());
        let dyn_http: Arc<dyn HttpClient> = Arc::<CountingOfflineHttp>::clone(&http);
        let dir = std::env::temp_dir().join(format!("scio_test_{tag}"));
        let sync_service =
            DataSyncService::new(dir.clone(), Arc::clone(&dyn_http)).map_err(|e| e.to_string())?;
        let local_http: Arc<dyn LocalApiClient> = Arc::new(
            LoopbackHttpClient::new(Duration::from_millis(500)).map_err(|e| e.to_string())?,
        );
        let ai_http: Arc<dyn JsonHttpClient> =
            Arc::new(AiHttpClient::new(Duration::from_millis(500)).map_err(|e| e.to_string())?);
        let shared_http =
            ReqwestHttpClient::new(Duration::from_millis(500)).map_err(|e| e.to_string())?;
        let controller = AppController {
            runtime: Mutex::new(AppRuntime {
                active_data_source: DataSourceMode::Mock,
                config_path: PathBuf::from("config.toml"),
                secrets_path: PathBuf::from("ai_secrets.json"),
                ..AppRuntime::default()
            }),
            coordinator: AsyncMutex::new(LiveConnectorCoordinator::new(local_http, None, None)),
            lobby_lock: AsyncMutex::new(()),
            ai_coordinator: AsyncMutex::new(AiCoordinator::default()),
            shared_http,
            summary_http: Arc::clone(&ai_http),
            summary_lock: AsyncMutex::new(()),
            memory_path: PathBuf::new(),
            memory: Mutex::new(MemoryState::Unavailable),
            ai_http,
            sync_service,
            patch_sync_lock: AsyncMutex::new(()),
            meta_service: MetaService::new(dir, dyn_http),
            draft_stats: AsyncMutex::default(),
            overlay_notify: Arc::new(Notify::new()),
            hover_notify: Arc::new(Notify::new()),
            augment_notify: Arc::new(Notify::new()),
            poller_notify: Arc::new(Notify::new()),
            sync_notify: Arc::new(Notify::new()),
            window_lock: Mutex::new(()),
            cached_db_loaded: Mutex::new(false),
        };
        Ok((http, controller))
    }

    fn set_live_champ(ctrl: &AppController, champion_id: u32) -> Result<(), String> {
        ctrl.with_runtime(|rt| {
            rt.active_data_source = DataSourceMode::Live;
            let champ_select = (champion_id > 0).then(|| ChampSelectState {
                local_champion: String::from("Champion"),
                local_champion_id: champion_id,
                assigned_role: String::from("ARAM"),
                ..ChampSelectState::default()
            });
            let phase = if champ_select.is_some() {
                AppPhase::ChampSelect
            } else {
                AppPhase::Idle
            };
            let _ = rt.machine.transition_to(AppSnapshot {
                phase,
                is_mock: false,
                champ_select,
                ..AppSnapshot::default()
            })?;
            Ok(())
        })
        .map_err(|e| e.to_string())
    }

    #[test]
    fn auto_item_set_toctou_and_mode_reset() -> Result<(), String> {
        let (_, ctrl) = test_controller("auto_item_set")?;
        let claim = || claim_auto_item_set_import(&ctrl).map(|(k, _)| k.champion_id);
        let finish = || {
            ctrl.with_runtime(|rt| {
                rt.item_set_sync.finish(true);
                Ok(())
            })
            .map_err(|e| e.to_string())
        };

        set_live_champ(&ctrl, 103)?;
        assert_eq!((claim(), claim()), (Some(103), None));
        finish()?;
        assert_eq!(claim(), None);

        set_live_champ(&ctrl, 16)?;
        assert_eq!(claim(), Some(16));
        set_live_champ(&ctrl, 103)?;
        assert_eq!(claim(), None);
        finish()?;
        assert_eq!(claim(), Some(103));
        finish()?;

        set_live_champ(&ctrl, 0)?;
        assert_eq!(claim(), None);
        set_live_champ(&ctrl, 103)?;
        assert_eq!(claim(), Some(103));
        assert!(ensure_same_live_champ_select(&ctrl, 103).is_ok());
        assert!(ensure_same_live_champ_select(&ctrl, 150).is_err());

        let mut sm = StateMachine::default();
        let live =
            reset_machine_for_mode(&mut sm, DataSourceMode::Live).map_err(|e| e.to_string())?;
        let mock =
            reset_machine_for_mode(&mut sm, DataSourceMode::Mock).map_err(|e| e.to_string())?;
        assert_eq!(
            (live.is_mock, live.phase, mock.is_mock, mock.phase),
            (false, AppPhase::Idle, true, AppPhase::Idle)
        );
        Ok(())
    }

    #[test]
    fn meta_memory_cache_hits_and_expires() -> Result<(), String> {
        let (http, ctrl) = test_controller("meta_cache_mem")?;
        let calls = || http.0.load(Ordering::Relaxed);
        let query = MetaQuery {
            patch: String::from("16.23.1"),
            champion_id: 103,
            champion_key: String::from("Ahri"),
            role: LaneRole::Mid,
            elo: EloBracket::EmeraldPlus,
            opponent_id: Some(134),
        };
        let other = MetaQuery {
            opponent_id: Some(238),
            ..query.clone()
        };
        tauri::async_runtime::block_on(async {
            let _ = resolve_cached_meta(&ctrl, &query, None).await?;
            let first = calls();
            assert!(first > 0);
            let _ = resolve_cached_meta(&ctrl, &query, None).await?;
            assert_eq!(calls(), first);
            let expired = Instant::now()
                .checked_sub(FALLBACK_META_MEMORY_TTL + Duration::from_secs(1))
                .ok_or_else(|| String::from("horloge monotone insuffisante"))?;
            ctrl.with_runtime(|rt| {
                for (q, _, at, _) in &mut rt.cached_meta {
                    if q == &query {
                        *at = expired;
                    }
                }
                Ok(())
            })
            .map_err(|e| e.to_string())?;
            let _ = resolve_cached_meta(&ctrl, &query, None).await?;
            let after_exp = calls();
            assert!(after_exp > first);
            let _ = resolve_cached_meta(&ctrl, &other, None).await?;
            let after_other = calls();
            assert!(after_other > after_exp);
            let _ = resolve_cached_meta(&ctrl, &query, None).await?;
            assert_eq!(calls(), after_other);
            Ok(())
        })
    }

    #[derive(Debug)]
    struct SnapshotHttp(Vec<u8>);

    impl HttpClient for SnapshotHttp {
        fn get_text<'a>(&'a self, url: &'a str) -> BoxFuture<'a, Result<String, CoreError>> {
            let url = url.to_owned();
            Box::pin(async move {
                Err(CoreError::Http {
                    url,
                    message: String::from("hors-ligne"),
                })
            })
        }

        fn get_bytes<'a>(&'a self, _: &'a str) -> BoxFuture<'a, Result<Vec<u8>, CoreError>> {
            Box::pin(async move { Ok(self.0.clone()) })
        }
    }

    #[test]
    fn refreshed_snapshot_replaces_the_build_kept_in_memory() -> Result<(), String> {
        let query = MetaQuery {
            patch: String::from("16.23.1"),
            champion_id: 103,
            champion_key: String::from("Ahri"),
            role: LaneRole::Mid,
            elo: EloBracket::EmeraldPlus,
            opponent_id: None,
        };
        let snapshot = |generated_at, item| {
            let mut data = MetaBuildData::empty_for(&query);
            data.source = MetaSource::Composite;
            data.core_items = vec![item];
            encode_gzip(&MetaSnapshot {
                schema_version: SNAPSHOT_SCHEMA_VERSION,
                patch: query.patch.clone(),
                generated_at,
                entries: [(snapshot_key(103, query.role, query.elo), data)].into(),
                matchups: std::collections::BTreeMap::new(),
                aram_win_rates: std::collections::BTreeMap::new(),
            })
            .map_err(|e| e.to_string())
        };
        let now = unix_now_secs();
        let dir = std::env::temp_dir().join("scio_test_meta_refresh");
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let path = dir.join("meta-snapshot.json.gz");
        std::fs::write(&path, snapshot(now - 25_200, 3118)?).map_err(|e| e.to_string())?;
        std::fs::File::options()
            .write(true)
            .open(&path)
            .and_then(|file| {
                file.set_modified(std::time::SystemTime::now() - Duration::from_hours(7))
            })
            .map_err(|e| e.to_string())?;
        let (_, mut ctrl) = test_controller("meta_refresh")?;
        ctrl.meta_service = MetaService::new(dir, Arc::new(SnapshotHttp(snapshot(now, 6655)?)));
        tauri::async_runtime::block_on(async {
            let first = resolve_cached_meta(&ctrl, &query, None).await?;
            assert_eq!(first.core_items, [3118]);
            for _ in 0..200 {
                if ctrl.meta_service.health_report().snapshot_age_secs < Some(3600) {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
            let direct = ctrl.meta_service.resolve_meta(&query, None).await;
            assert_eq!(direct.core_items, [6655]);
            let second = resolve_cached_meta(&ctrl, &query, None).await?;
            assert_eq!(second.core_items, [6655]);
            Ok(())
        })
    }

    #[test]
    fn lcu_patch_sync_deduplicates_and_rechecks() -> Result<(), String> {
        let (http, ctrl) = test_controller("lcu_patch_sync")?;
        assert!(claim_lcu_patch_sync(&ctrl, "16.24.714.2312"));
        assert!(!claim_lcu_patch_sync(&ctrl, "16.24.714.2312"));
        ctrl.with_runtime(|rt| {
            rt.patch_db = Some(Arc::new(PatchDatabase {
                patch: String::from("16.24.1"),
                locale: String::from("fr_FR"),
                complete: true,
                ..PatchDatabase::default()
            }));
            Ok(())
        })
        .map_err(|e| e.to_string())?;
        tauri::async_runtime::block_on(async {
            assert!(
                sync_lcu_patch_if_needed(&ctrl, "16.24.714.2312")
                    .await?
                    .is_none()
            );
            assert_eq!(http.0.load(Ordering::Relaxed), 0);
            assert!(claim_lcu_patch_sync(&ctrl, "16.25.100.1"));
            assert!(
                sync_lcu_patch_if_needed(&ctrl, "16.25.100.1")
                    .await
                    .is_err()
            );
            assert!(http.0.load(Ordering::Relaxed) > 0);
            Ok(())
        })
    }
}
