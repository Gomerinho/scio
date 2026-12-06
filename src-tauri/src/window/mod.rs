pub mod hotkeys;
pub mod hover;
pub mod policy;
pub mod win32;

use std::sync::Arc;
use std::time::Duration;

use scio_core::config::DataSourceMode;
use scio_core::state::{AppPhase, OverlayInteractionMode, OverlayStatus, OverlayVisibilityState};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::Notify;
use tokio::time::sleep;
use tracing::warn;

use crate::window::hover::HoverTracker;
use crate::window::policy::{
    GameWindowState, OverlayPolicyInput, evaluate_overlay_policy, resolve_live_in_game_toggle,
    should_auto_hide_main,
};
use crate::window::win32::{OverlayDisplayOptions, OverlayFocusAction};
use crate::{AppController, OverlayInputStyle, WindowCloseState, emit_overlay_status};

const OVERLAY_CLICK_EVENT: &str = "scio://overlay-click";

const OVERLAY_ANCHOR_TICK: Duration = Duration::from_millis(250);
const HOVER_TICK: Duration = Duration::from_millis(50);

pub fn spawn_overlay_watcher(
    app: AppHandle,
    overlay_notify: Arc<Notify>,
    hover_notify: Arc<Notify>,
) {
    win32::spawn_focus_watcher(Arc::clone(&overlay_notify));
    win32::spawn_keyboard_hook(app.clone());
    spawn_hover_watcher(app.clone(), hover_notify);
    drop(tauri::async_runtime::spawn(async move {
        loop {
            if !should_poll_overlay_anchor(&app) {
                overlay_notify.notified().await;
                continue;
            }
            sync_overlay_window(&app);
            tokio::select! {
                () = overlay_notify.notified() => {}
                () = sleep(OVERLAY_ANCHOR_TICK) => {}
            }
        }
    }));
}

#[derive(Clone, Copy, Serialize)]
struct ClickPoint {
    x: f64,
    y: f64,
}

fn spawn_hover_watcher(app: AppHandle, hover_notify: Arc<Notify>) {
    drop(tauri::async_runtime::spawn(async move {
        loop {
            if track_hover(&app) {
                sleep(HOVER_TICK).await;
            } else {
                hover_notify.notified().await;
            }
        }
    }));
}

fn track_hover(app: &AppHandle) -> bool {
    let Some(controller) = app.try_state::<AppController>() else {
        return false;
    };
    let Some(window) = app.get_webview_window("overlay") else {
        return false;
    };
    let tracked = controller
        .with_runtime(|rt| Ok(rt.overlay.tracks_hover()))
        .unwrap_or(false);
    if !tracked {
        return false;
    }
    let cursor = win32::cursor_in_overlay(&window);
    let mouse = win32::mouse_state();
    let (changed, click) = controller
        .with_runtime(|rt| {
            let previous = rt.overlay.hover;
            let mut click = None;
            if rt.overlay.tracks_hover() {
                click = previous.press(&rt.overlay.hit_regions, cursor, mouse);
                rt.overlay.hover = previous.step(&rt.overlay.hit_regions, cursor, mouse);
            }
            Ok((rt.overlay.hover.hovered() != previous.hovered(), click))
        })
        .unwrap_or((false, None));
    if changed {
        emit_current_overlay_status(app);
    }
    if let Some((x, y)) = click
        && !app
            .get_webview_window("main")
            .is_some_and(|main| win32::is_window_focused(&main))
    {
        let _ = app.emit_to("overlay", OVERLAY_CLICK_EVENT, ClickPoint { x, y });
    }
    true
}

fn should_poll_overlay_anchor(app: &AppHandle) -> bool {
    let Some(controller) = app.try_state::<AppController>() else {
        return false;
    };
    controller
        .with_runtime(|rt| {
            Ok(rt.active_data_source == DataSourceMode::Live
                && rt.machine.snapshot().phase == AppPhase::InGame
                && (!rt.overlay.user_hidden || rt.overlay.preview_visible))
        })
        .unwrap_or(false)
}

#[must_use]
pub fn is_scio_window_focused(app: &AppHandle) -> bool {
    let main_focused = app
        .get_webview_window("main")
        .is_some_and(|win| win32::is_window_focused(&win));
    let overlay_focused = app
        .get_webview_window("overlay")
        .is_some_and(|win| win32::is_window_focused(&win));
    main_focused || overlay_focused
}

pub fn emit_current_overlay_status(app: &AppHandle) {
    let Some(controller) = app.try_state::<AppController>() else {
        return;
    };
    let next_status = controller
        .with_runtime(|rt| {
            let status = rt.overlay.status();
            if rt.overlay.last_emitted_status.as_ref() == Some(&status) {
                return Ok(None);
            }
            rt.overlay.last_emitted_status = Some(status.clone());
            Ok(Some(status))
        })
        .ok()
        .flatten();
    if let Some(status) = next_status {
        let _ = emit_overlay_status(app, &status);
    }
}

pub fn on_overlay_destroyed(app: &AppHandle) {
    win32::clear_overlay_hwnd();
    let Some(controller) = app.try_state::<AppController>() else {
        return;
    };
    let reopen = controller
        .with_runtime(|rt| {
            rt.overlay.applied_style = None;
            rt.overlay.hover = HoverTracker::default();
            rt.overlay.hit_regions.clear();
            let prev = std::mem::replace(&mut rt.windows.overlay, WindowCloseState::Idle);
            Ok(prev == WindowCloseState::ReopenPending)
        })
        .unwrap_or(false);
    if reopen {
        controller.overlay_notify.notify_one();
        let handle = app.clone();
        drop(tauri::async_runtime::spawn(async move {
            sync_overlay_window(&handle);
        }));
    }
}

pub fn sync_overlay_window(app: &AppHandle) {
    let _ = sync_overlay_window_with_options(app, false, false, None);
}

fn query_live_game_window(app: &AppHandle) -> GameWindowState {
    let overlay_win = app.get_webview_window("overlay");
    let main_win = app.get_webview_window("main");
    win32::query_game_window(overlay_win.as_ref(), main_win.as_ref())
}

fn read_policy_input(
    controller: &AppController,
) -> Option<(OverlayPolicyInput, Option<OverlayInputStyle>)> {
    controller
        .with_runtime(|rt| {
            Ok((
                OverlayPolicyInput {
                    data_source: rt.active_data_source,
                    phase: rt.machine.snapshot().phase,
                    user_hidden: rt.overlay.user_hidden,
                    preview_visible: rt.overlay.preview_visible,
                    overlay_mode: rt.overlay.mode,
                    overlay_had_focus: rt.overlay.had_focus,
                    game_window: GameWindowState::NotFound,
                },
                rt.overlay.applied_style,
            ))
        })
        .ok()
}

fn show_overlay_window(
    app: &AppHandle,
    controller: &AppController,
    opts: OverlayDisplayOptions,
    tracks_hover: bool,
) {
    let destroying = controller
        .with_runtime(|rt| {
            if rt.windows.overlay != WindowCloseState::Idle {
                rt.windows.overlay = WindowCloseState::ReopenPending;
                return Ok(true);
            }
            Ok(false)
        })
        .unwrap_or(false);
    if destroying {
        return;
    }
    let existing = app.get_webview_window("overlay");
    let was_created = existing.is_none();
    let window = match existing {
        Some(win) => win,
        None => match crate::ensure_window(app, "overlay") {
            Ok(win) => win,
            Err(err) => {
                warn!(%err, "impossible de créer la fenêtre overlay");
                return;
            }
        },
    };
    win32::anchor_and_show(
        &window,
        OverlayDisplayOptions {
            style_changed: opts.style_changed || was_created,
            ..opts
        },
    );
    if tracks_hover {
        controller.hover_notify.notify_one();
    }
}

fn destroy_overlay_window(controller: &AppController, window: &tauri::WebviewWindow) {
    let should_destroy = controller
        .with_runtime(|rt| {
            let first = rt.windows.overlay == WindowCloseState::Idle;
            rt.windows.overlay = WindowCloseState::Destroying;
            Ok(first)
        })
        .unwrap_or(false);
    if !should_destroy {
        return;
    }
    win32::clear_overlay_hwnd();
    if window.destroy().is_err() {
        let _ = controller.with_runtime(|rt| {
            rt.windows.overlay = WindowCloseState::Idle;
            Ok(())
        });
    }
}

fn apply_overlay_visibility(
    app: &AppHandle,
    controller: &AppController,
    action: policy::OverlayAction,
    opts: OverlayDisplayOptions,
    tracks_hover: bool,
) {
    if action.should_show {
        show_overlay_window(app, controller, opts, tracks_hover);
        return;
    }
    if let Some(window) = app.get_webview_window("overlay") {
        if action.visibility == OverlayVisibilityState::WaitingForGameFocus {
            win32::hide_native(&window);
        } else {
            destroy_overlay_window(controller, &window);
        }
    }
    if opts.focus == OverlayFocusAction::RestoreGame {
        win32::focus_game_window();
    }
}

fn sync_overlay_window_with_options(
    app: &AppHandle,
    request_focus: bool,
    restore_game_focus: bool,
    pre_queried_game: Option<GameWindowState>,
) -> OverlayStatus {
    let Some(controller) = app.try_state::<AppController>() else {
        return OverlayStatus::default();
    };
    let Some((mut input, applied_style)) = read_policy_input(&controller) else {
        return OverlayStatus::default();
    };
    let need_game_query = input.data_source == DataSourceMode::Live
        && (input.phase == AppPhase::InGame || input.preview_visible)
        && (!input.user_hidden || input.preview_visible);
    if need_game_query {
        input.game_window = pre_queried_game.unwrap_or_else(|| query_live_game_window(app));
    }
    let action = evaluate_overlay_policy(input);
    let style = OverlayInputStyle {
        click_through: action.click_through,
        focusable: action.focusable(),
    };
    let (status, tracks_hover) = controller
        .with_runtime(|rt| {
            rt.overlay.mode = action.next_mode;
            rt.overlay.had_focus = action.next_overlay_had_focus;
            rt.overlay.visibility = action.visibility;
            rt.overlay.applied_style = action.should_show.then_some(style);
            if !rt.overlay.tracks_hover() {
                rt.overlay.hover = HoverTracker::default();
            }
            Ok((rt.overlay.status(), rt.overlay.tracks_hover()))
        })
        .unwrap_or_else(|_| (OverlayStatus::default(), false));
    let focus = if request_focus && style.focusable {
        OverlayFocusAction::FocusOverlay
    } else if restore_game_focus || action.returns_focus_to_game(input.game_window) {
        OverlayFocusAction::RestoreGame
    } else {
        OverlayFocusAction::None
    };
    apply_overlay_visibility(
        app,
        &controller,
        action,
        OverlayDisplayOptions {
            rect: action.anchor_rect,
            click_through: style.click_through,
            focusable: style.focusable,
            style_changed: applied_style != Some(style),
            focus,
        },
        tracks_hover,
    );
    emit_current_overlay_status(app);
    status
}

pub fn toggle_overlay_visibility(
    app: &AppHandle,
    allow_preview: bool,
) -> Result<OverlayStatus, String> {
    let controller = app.state::<AppController>();
    let (is_live, phase, was_user_hidden, was_preview) = controller
        .with_runtime(|rt| {
            Ok((
                rt.active_data_source == DataSourceMode::Live,
                rt.machine.snapshot().phase,
                rt.overlay.user_hidden,
                rt.overlay.preview_visible,
            ))
        })
        .map_err(|err| err.to_string())?;

    if !is_live || phase != AppPhase::InGame {
        let next_preview = if was_preview {
            false
        } else {
            !is_live || allow_preview
        };
        controller
            .with_runtime(|rt| {
                rt.overlay.preview_visible = next_preview;
                Ok(())
            })
            .map_err(|err| err.to_string())?;
        return Ok(sync_overlay_window_with_options(app, false, false, None));
    }

    let game_state = query_live_game_window(app);
    let outcome =
        resolve_live_in_game_toggle(was_user_hidden, was_preview, allow_preview, game_state);
    controller
        .with_runtime(|rt| {
            rt.overlay.user_hidden = outcome.user_hidden;
            rt.overlay.preview_visible = outcome.preview_visible;
            Ok(())
        })
        .map_err(|err| err.to_string())?;

    controller.overlay_notify.notify_one();
    if outcome.refocus_game {
        win32::focus_game_window();
        return Ok(sync_overlay_window_with_options(app, false, false, None));
    }
    Ok(sync_overlay_window_with_options(
        app,
        false,
        false,
        Some(game_state),
    ))
}

pub fn set_overlay_interaction_mode(
    app: &AppHandle,
    mode: OverlayInteractionMode,
    allow_preview: bool,
) -> Result<OverlayStatus, String> {
    let controller = app.state::<AppController>();
    let (is_live, phase, prev_mode, was_preview) = controller
        .with_runtime(|rt| {
            Ok((
                rt.active_data_source == DataSourceMode::Live,
                rt.machine.snapshot().phase,
                rt.overlay.mode,
                rt.overlay.preview_visible,
            ))
        })
        .map_err(|err| err.to_string())?;

    if is_live
        && phase != AppPhase::InGame
        && mode != OverlayInteractionMode::Locked
        && !allow_preview
        && !was_preview
    {
        return controller
            .with_runtime(|rt| Ok(rt.overlay.status()))
            .map_err(|err| err.to_string());
    }

    let pre_queried =
        (is_live && phase == AppPhase::InGame && mode != OverlayInteractionMode::Locked)
            .then(|| query_live_game_window(app));
    let enable_preview_in_game = allow_preview
        && matches!(
            pre_queried,
            Some(GameWindowState::NotFound | GameWindowState::Minimized)
        );
    let restore_game_focus = is_live
        && phase == AppPhase::InGame
        && !was_preview
        && mode == OverlayInteractionMode::Locked
        && prev_mode != OverlayInteractionMode::Locked;

    controller
        .with_runtime(|rt| {
            rt.overlay.mode = mode;
            rt.overlay.had_focus = false;
            if mode == OverlayInteractionMode::Locked {
                if is_live {
                    rt.overlay.preview_visible = false;
                }
            } else if !is_live || phase != AppPhase::InGame || enable_preview_in_game {
                rt.overlay.preview_visible = true;
            } else {
                rt.overlay.user_hidden = false;
            }
            Ok(())
        })
        .map_err(|err| err.to_string())?;

    controller.overlay_notify.notify_one();
    Ok(sync_overlay_window_with_options(
        app,
        mode != OverlayInteractionMode::Locked,
        restore_game_focus,
        pre_queried,
    ))
}

pub fn on_live_phase_changed(app: &AppHandle, prev: AppPhase, next: AppPhase) {
    if prev == next {
        return;
    }
    hotkeys::resync_flash_hotkeys(app, prev, next);
    let auto_hide = app
        .try_state::<AppController>()
        .and_then(|c| {
            c.with_runtime(|rt| Ok(rt.config.auto_hide_main_on_game_start))
                .ok()
        })
        .unwrap_or(false);
    if should_auto_hide_main(auto_hide, prev, next) {
        crate::destroy_main_window(app);
    }
    let touches_game = next == AppPhase::InGame || prev == AppPhase::InGame;
    if touches_game && let Some(controller) = app.try_state::<AppController>() {
        let _ = controller.with_runtime(|rt| {
            if next == AppPhase::InGame {
                rt.overlay.user_hidden = false;
            }
            rt.overlay.preview_visible = false;
            rt.overlay.mode = OverlayInteractionMode::Locked;
            rt.overlay.had_focus = false;
            rt.overlay.applied_style = None;
            rt.overlay.visibility = OverlayVisibilityState::Hidden;
            Ok(())
        });
        controller.overlay_notify.notify_one();
    }
    sync_overlay_window(app);
}
