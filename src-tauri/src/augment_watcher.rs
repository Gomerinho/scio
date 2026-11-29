#![deny(unsafe_code)]

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use scio_core::augment_vision::matcher::{CardLayout, Detection, Frame, detect_offer};
use scio_core::augment_vision::templates::AugmentTemplates;
use scio_core::augment_vision::watch::{AugmentWatch, DetectedAugments};
use scio_core::config::DataSourceMode;
use scio_core::data::types::PatchDatabase;
use scio_core::http::ReqwestHttpClient;
use scio_core::state::{AppPhase, GameMode};
use tauri::{AppHandle, Manager};
use tokio::time::{MissedTickBehavior, interval};
use tracing::{info, warn};

use crate::AppController;
use crate::window::win32::capture_game_client;

const TICK: Duration = Duration::from_millis(250);
const FULL_SEARCH_INTERVAL: Duration = Duration::from_secs(2);
const KNOWN_LAYOUT_SEARCH_INTERVAL: Duration = Duration::from_secs(30);
const TEMPLATE_RETRY_DELAY: Duration = Duration::from_mins(1);
const ICON_HTTP_TIMEOUT: Duration = Duration::from_secs(10);

struct MayhemContext {
    in_game: bool,
    level: u8,
    game_time_sec: u32,
    db: Arc<PatchDatabase>,
}

#[derive(Default)]
struct WatcherState {
    watch: AugmentWatch,
    layout: Option<CardLayout>,
    templates: Option<Arc<AugmentTemplates>>,
    template_retry_at: Option<Instant>,
    next_capture: Option<Instant>,
    last_search: Option<Instant>,
}

fn read_context(controller: &AppController) -> Option<MayhemContext> {
    controller
        .with_runtime(|rt| {
            let snap = rt.machine.snapshot();
            if rt.active_data_source != DataSourceMode::Live
                || snap.game_mode != Some(GameMode::AramMayhem)
            {
                return Ok(None);
            }
            let game = snap.in_game.as_ref();
            let level = game
                .and_then(|g| g.players.iter().find(|p| p.is_local_player))
                .map_or(1, |p| p.level);
            Ok(Some(MayhemContext {
                in_game: snap.phase == AppPhase::InGame && game.is_some_and(|g| g.mayhem.is_some()),
                level,
                game_time_sec: game.map_or(0, |g| g.game_time_sec),
                db: Arc::clone(rt.patch_db.as_ref().unwrap_or(&rt.builtin_db)),
            }))
        })
        .ok()
        .flatten()
}

fn publish(controller: &AppController, detected: Option<DetectedAugments>) {
    let _ = controller.with_runtime(|rt| {
        rt.detected_augments = detected;
        Ok(())
    });
}

impl WatcherState {
    fn end_game(&mut self, controller: &AppController) {
        if self.watch != AugmentWatch::default() {
            self.watch = AugmentWatch::default();
            self.next_capture = None;
            publish(controller, None);
        }
    }

    async fn ensure_templates(
        &mut self,
        db: &PatchDatabase,
        cache_dir: &Path,
        http: &ReqwestHttpClient,
    ) {
        let now = Instant::now();
        let fresh = self.templates.as_ref().is_some_and(|t| t.patch == db.patch);
        if fresh || self.template_retry_at.is_some_and(|at| now < at) {
            return;
        }
        match AugmentTemplates::load_or_build(cache_dir, db, http).await {
            Ok(templates) => {
                info!(patch = %templates.patch, icons = templates.icons.len(), "icônes d'augments Mayhem prêtes");
                self.templates = Some(Arc::new(templates));
            }
            Err(err) => {
                warn!(%err, "icônes d'augments Mayhem indisponibles, saisie manuelle uniquement");
                self.template_retry_at = Some(now + TEMPLATE_RETRY_DELAY);
            }
        }
    }

    fn capture_due(&mut self, ctx: &MayhemContext, now: Instant) -> bool {
        if self.next_capture.is_some_and(|at| now < at) {
            return false;
        }
        let interval = self.watch.capture_interval(ctx.level, ctx.game_time_sec);
        self.next_capture = interval.map(|delay| now + delay);
        interval.is_some()
    }

    async fn step(&mut self, controller: &AppController, ctx: &MayhemContext) {
        let Some(templates) = self.templates.clone() else {
            return;
        };
        let now = Instant::now();
        if !self.capture_due(ctx, now) {
            return;
        }
        let search_interval = if self.layout.is_some() {
            KNOWN_LAYOUT_SEARCH_INTERVAL
        } else {
            FULL_SEARCH_INTERVAL
        };
        let allow_search = self
            .last_search
            .is_none_or(|at| now.duration_since(at) >= search_interval);
        let Some(detection) = detect_in_background(&templates, self.layout, allow_search).await
        else {
            return;
        };
        if allow_search && detection.slots.iter().any(Option::is_none) {
            self.last_search = Some(now);
        }
        self.layout = detection.layout.or(self.layout);
        if self.watch.observe(detection.slots) {
            publish(controller, Some(self.watch.resolve(&templates, &ctx.db)));
        }
    }
}

async fn detect_in_background(
    templates: &Arc<AugmentTemplates>,
    layout: Option<CardLayout>,
    allow_search: bool,
) -> Option<Detection> {
    let icons = Arc::clone(templates);
    tauri::async_runtime::spawn_blocking(move || {
        let captured = capture_game_client()?;
        let frame = Frame {
            width: captured.width,
            height: captured.height,
            bgra: &captured.bgra,
        };
        Some(detect_offer(&frame, &icons.icons, layout, allow_search))
    })
    .await
    .ok()
    .flatten()
}

pub(crate) fn spawn(app: AppHandle, cache_dir: PathBuf) {
    drop(tauri::async_runtime::spawn(async move {
        let http = match ReqwestHttpClient::new(ICON_HTTP_TIMEOUT) {
            Ok(http) => http,
            Err(err) => {
                warn!(%err, "détection des augments Mayhem désactivée");
                return;
            }
        };
        let mut state = WatcherState::default();
        let mut ticker = interval(TICK);
        ticker.set_missed_tick_behavior(MissedTickBehavior::Delay);
        loop {
            let _ = ticker.tick().await;
            let controller = app.state::<AppController>();
            let Some(ctx) = read_context(&controller) else {
                state.end_game(&controller);
                continue;
            };
            state.ensure_templates(&ctx.db, &cache_dir, &http).await;
            if ctx.in_game {
                state.step(&controller, &ctx).await;
            } else {
                state.end_game(&controller);
            }
        }
    }));
}
