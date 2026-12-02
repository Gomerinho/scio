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
use tokio::time::{MissedTickBehavior, interval, sleep};

use crate::window::hover::HoverTracker;
use crate::window::policy::{
    GameWindowState, OverlayPolicyInput, evaluate_overlay_policy, resolve_live_in_game_toggle,
    should_auto_hide_main,
};
use crate::window::win32::{OverlayDisplayOptions, OverlayFocusAction};
use crate::{AppController, OverlayInputStyle, emit_overlay_status};

const OVERLAY_CLICK_EVENT: &str = "scio://overlay-click";

const OVERLAY_ANCHOR_TICK: Duration = Duration::from_millis(250);
const HOVER_TICK: Duration = Duration::from_millis(50);

pub fn spawn_overlay_watcher(app: AppHandle) {
    let notify = Arc::new(Notify::new());
    win32::spawn_focus_watcher(Arc::clone(&notify));
    win32::spawn_keyboard_hook(app.clone());
    spawn_hover_watcher(app.clone());
    drop(tauri::async_runtime::spawn(async move {
        let mut ticker = interval(OVERLAY_ANCHOR_TICK);
        ticker.set_missed_tick_behavior(MissedTickBehavior::Delay);
        loop {
            tokio::select! {
                () = notify.notified() => {
                    if should_poll_overlay_anchor(&app) {
                        sync_overlay_window(&app);
                    }
                }
                _ = ticker.tick() => {
                    if should_poll_overlay_anchor(&app) {
                        sync_overlay_window(&app);
                    }
                }
            }
        }
    }));
}

#[derive(Clone, Copy, Serialize)]
struct ClickPoint {
    x: f64,
    y: f64,
}

fn spawn_hover_watcher(app: AppHandle) {
    drop(tauri::async_runtime::spawn(async move {
        loop {
            let tracking = track_hover(&app);
            sleep(if tracking {
                HOVER_TICK
            } else {
                OVERLAY_ANCHOR_TICK
            })
            .await;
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

pub fn sync_overlay_window(app: &AppHandle) {
    let _ = sync_overlay_window_with_options(app, false, false, None);
}

fn query_live_game_window(app: &AppHandle) -> GameWindowState {
    let Some(overlay_win) = app.get_webview_window("overlay") else {
        return GameWindowState::NotFound;
    };
    let main_win = app.get_webview_window("main");
    win32::query_game_window(&overlay_win, main_win.as_ref())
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

fn sync_overlay_window_with_options(
    app: &AppHandle,
    request_focus: bool,
    restore_game_focus: bool,
    pre_queried_game: Option<GameWindowState>,
) -> OverlayStatus {
    let Some(window) = app.get_webview_window("overlay") else {
        return OverlayStatus::default();
    };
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
    let style_changed = applied_style != Some(style);
    let status = controller
        .with_runtime(|rt| {
            rt.overlay.mode = action.next_mode;
            rt.overlay.had_focus = action.next_overlay_had_focus;
            rt.overlay.visibility = action.visibility;
            rt.overlay.applied_style = action.should_show.then_some(style);
            if !rt.overlay.tracks_hover() {
                rt.overlay.hover = HoverTracker::default();
            }
            Ok(rt.overlay.status())
        })
        .unwrap_or_default();

    let focus = if request_focus && style.focusable {
        OverlayFocusAction::FocusOverlay
    } else if restore_game_focus || action.returns_focus_to_game(input.game_window) {
        OverlayFocusAction::RestoreGame
    } else {
        OverlayFocusAction::None
    };

    if action.should_show {
        win32::anchor_and_show(
            &window,
            OverlayDisplayOptions {
                rect: action.anchor_rect,
                click_through: style.click_through,
                focusable: style.focusable,
                style_changed,
                focus,
            },
        );
    } else {
        win32::hide_native(&window);
        if restore_game_focus {
            win32::focus_game_window();
        }
    }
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
    if should_auto_hide_main(auto_hide, prev, next)
        && let Some(main_win) = app.get_webview_window("main")
    {
        let _ = main_win.hide();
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
    }
    sync_overlay_window(app);
}
