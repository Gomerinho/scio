#![deny(unsafe_code)]

pub mod hotkeys;
pub mod policy;
pub mod win32;

use std::sync::Arc;
use std::time::Duration;

use scio_core::config::DataSourceMode;
use scio_core::state::{AppPhase, OverlayInteractionMode};
use tauri::{AppHandle, Manager};
use tokio::sync::Notify;
use tokio::time::{MissedTickBehavior, interval};

use crate::window::policy::{GameWindowState, OverlayPolicyInput, evaluate_overlay_policy};
use crate::window::win32::OverlayDisplayOptions;
use crate::{AppController, emit_overlay_mode};

const OVERLAY_ANCHOR_TICK: Duration = Duration::from_millis(250);

pub fn spawn_overlay_watcher(app: AppHandle) {
    let notify = Arc::new(Notify::new());
    win32::spawn_focus_watcher(Arc::clone(&notify));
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

fn should_poll_overlay_anchor(app: &AppHandle) -> bool {
    let Some(controller) = app.try_state::<AppController>() else {
        return false;
    };
    controller
        .with_runtime(|rt| {
            Ok(rt.active_data_source == DataSourceMode::Live
                && rt.machine.snapshot().phase == AppPhase::InGame
                && !rt.overlay.user_hidden)
        })
        .unwrap_or(false)
}

pub fn sync_overlay_window(app: &AppHandle) {
    sync_overlay_window_with_focus(app, false);
}

fn sync_overlay_window_with_focus(app: &AppHandle, request_focus: bool) {
    let Some(window) = app.get_webview_window("overlay") else {
        return;
    };
    let Some(controller) = app.try_state::<AppController>() else {
        return;
    };
    let Ok((mut input, applied_click_through)) = controller.with_runtime(|rt| {
        Ok((
            OverlayPolicyInput {
                data_source: rt.active_data_source,
                phase: rt.machine.snapshot().phase,
                user_hidden: rt.overlay.user_hidden,
                mock_visible: rt.overlay.mock_visible,
                overlay_mode: rt.overlay.mode,
                overlay_had_focus: rt.overlay.had_focus,
                game_window: GameWindowState::NotFound,
            },
            rt.overlay.applied_click_through,
        ))
    }) else {
        return;
    };

    if input.data_source == DataSourceMode::Live
        && input.phase == AppPhase::InGame
        && !input.user_hidden
    {
        input.game_window = win32::query_game_window(&window);
    }

    let action = evaluate_overlay_policy(input);
    let mode_changed = action.next_mode != input.overlay_mode;
    let style_changed = applied_click_through != Some(action.click_through);
    let _ = controller.with_runtime(|rt| {
        rt.overlay.mode = action.next_mode;
        rt.overlay.had_focus = action.next_overlay_had_focus;
        rt.overlay.applied_click_through = action.should_show.then_some(action.click_through);
        Ok(())
    });

    if action.should_show {
        win32::anchor_and_show(
            &window,
            OverlayDisplayOptions {
                rect: action.anchor_rect,
                click_through: action.click_through,
                style_changed,
                focus_window: request_focus && !action.click_through,
            },
        );
    } else if window.is_visible().unwrap_or(false) {
        win32::hide_native(&window);
    }
    if mode_changed {
        let _ = emit_overlay_mode(app, action.next_mode);
    }
}

pub fn toggle_overlay_visibility(app: &AppHandle) -> Result<bool, String> {
    let controller = app.state::<AppController>();
    let (is_live, phase, was_user_hidden, was_mock_visible) = controller
        .with_runtime(|rt| {
            Ok((
                rt.active_data_source == DataSourceMode::Live,
                rt.machine.snapshot().phase,
                rt.overlay.user_hidden,
                rt.overlay.mock_visible,
            ))
        })
        .map_err(|err| err.to_string())?;

    if is_live {
        if phase != AppPhase::InGame {
            sync_overlay_window(app);
            return Ok(false);
        }
        let next_hidden = !was_user_hidden;
        controller
            .with_runtime(|rt| {
                rt.overlay.user_hidden = next_hidden;
                Ok(())
            })
            .map_err(|err| err.to_string())?;
        sync_overlay_window(app);
        return Ok(app
            .get_webview_window("overlay")
            .and_then(|win| win.is_visible().ok())
            .unwrap_or(!next_hidden));
    }

    let next_visible = !was_mock_visible;
    controller
        .with_runtime(|rt| {
            rt.overlay.mock_visible = next_visible;
            if !next_visible {
                rt.overlay.mode = OverlayInteractionMode::Locked;
                rt.overlay.had_focus = false;
            }
            Ok(())
        })
        .map_err(|err| err.to_string())?;
    sync_overlay_window(app);
    Ok(next_visible)
}

pub fn set_overlay_interaction_mode(
    app: &AppHandle,
    mode: OverlayInteractionMode,
) -> Result<OverlayInteractionMode, String> {
    let controller = app.state::<AppController>();
    let restore_game_focus = controller
        .with_runtime(|rt| {
            let prev_mode = rt.overlay.mode;
            let live_in_game = rt.active_data_source == DataSourceMode::Live
                && rt.machine.snapshot().phase == AppPhase::InGame;
            rt.overlay.mode = mode;
            if mode == OverlayInteractionMode::Locked {
                rt.overlay.had_focus = false;
            } else if rt.active_data_source == DataSourceMode::Live {
                rt.overlay.user_hidden = false;
            } else {
                rt.overlay.mock_visible = true;
            }
            Ok(live_in_game
                && mode == OverlayInteractionMode::Locked
                && prev_mode != OverlayInteractionMode::Locked)
        })
        .map_err(|err| err.to_string())?;
    if restore_game_focus {
        win32::focus_game_window();
    }
    sync_overlay_window_with_focus(app, mode != OverlayInteractionMode::Locked);
    let effective = controller
        .with_runtime(|rt| Ok(rt.overlay.mode))
        .map_err(|err| err.to_string())?;
    emit_overlay_mode(app, effective)?;
    Ok(effective)
}

pub fn on_live_phase_changed(app: &AppHandle, prev: AppPhase, next: AppPhase) {
    if prev == next {
        return;
    }
    if prev == AppPhase::ChampSelect
        && matches!(next, AppPhase::Client | AppPhase::InGame)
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
            rt.overlay.mode = OverlayInteractionMode::Locked;
            rt.overlay.had_focus = false;
            rt.overlay.applied_click_through = None;
            Ok(())
        });
    }
    sync_overlay_window(app);
    if touches_game {
        let _ = emit_overlay_mode(app, OverlayInteractionMode::Locked);
    }
}
