pub mod hotkeys;
pub mod policy;
pub mod win32;

use std::sync::Arc;
use std::time::Duration;

use scio_core::config::DataSourceMode;
use scio_core::state::{AppPhase, OverlayInteractionMode, OverlayVisibilityState};
use tauri::{AppHandle, Manager};
use tokio::sync::Notify;
use tokio::time::{MissedTickBehavior, interval};

use crate::window::policy::{GameWindowState, OverlayPolicyInput, evaluate_overlay_policy};
use crate::window::win32::{OverlayDisplayOptions, OverlayFocusAction};
use crate::{AppController, emit_overlay_mode, emit_overlay_status};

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
                && (!rt.overlay.user_hidden || rt.overlay.preview_visible))
        })
        .unwrap_or(false)
}

#[must_use]
pub fn is_scio_window_focused(app: &AppHandle) -> bool {
    let main_focused = app
        .get_webview_window("main")
        .and_then(|win| win.is_focused().ok())
        .unwrap_or(false);
    let overlay_focused = app
        .get_webview_window("overlay")
        .and_then(|win| win.is_focused().ok())
        .unwrap_or(false);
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
    let _ = sync_overlay_window_with_options(app, false, false);
}

fn read_policy_input(controller: &AppController) -> Option<(OverlayPolicyInput, Option<bool>)> {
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
                rt.overlay.applied_click_through,
            ))
        })
        .ok()
}

fn sync_overlay_window_with_options(
    app: &AppHandle,
    request_focus: bool,
    restore_game_focus: bool,
) -> bool {
    let Some(window) = app.get_webview_window("overlay") else {
        return false;
    };
    let Some(controller) = app.try_state::<AppController>() else {
        return false;
    };
    let Some((mut input, applied_click_through)) = read_policy_input(&controller) else {
        return false;
    };

    let need_game_query = input.data_source == DataSourceMode::Live
        && (input.phase == AppPhase::InGame || input.preview_visible)
        && (!input.user_hidden || input.preview_visible);
    if need_game_query {
        let main_win = app.get_webview_window("main");
        input.game_window = win32::query_game_window(&window, main_win.as_ref());
    }

    let action = evaluate_overlay_policy(input);
    let mode_changed = action.next_mode != input.overlay_mode;
    let style_changed = applied_click_through != Some(action.click_through);
    let _ = controller.with_runtime(|rt| {
        rt.overlay.mode = action.next_mode;
        rt.overlay.had_focus = action.next_overlay_had_focus;
        rt.overlay.visibility = action.visibility;
        rt.overlay.applied_click_through = action.should_show.then_some(action.click_through);
        Ok(())
    });

    let focus = if request_focus && !action.click_through {
        OverlayFocusAction::FocusOverlay
    } else if restore_game_focus {
        OverlayFocusAction::RestoreGame
    } else {
        OverlayFocusAction::None
    };

    if action.should_show {
        win32::anchor_and_show(
            &window,
            OverlayDisplayOptions {
                rect: action.anchor_rect,
                click_through: action.click_through,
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
    if mode_changed {
        let _ = emit_overlay_mode(app, action.next_mode);
    }
    emit_current_overlay_status(app);
    action.should_show
}

fn should_refocus_game_on_show(app: &AppHandle) -> bool {
    let Some(overlay_win) = app.get_webview_window("overlay") else {
        return false;
    };
    let main_win = app.get_webview_window("main");
    matches!(
        win32::query_game_window(&overlay_win, main_win.as_ref()),
        GameWindowState::Visible {
            focused: false,
            overlay_focused: false,
            main_focused: false,
            ..
        }
    )
}

fn game_window_unavailable(app: &AppHandle) -> bool {
    let Some(overlay_win) = app.get_webview_window("overlay") else {
        return false;
    };
    let main_win = app.get_webview_window("main");
    matches!(
        win32::query_game_window(&overlay_win, main_win.as_ref()),
        GameWindowState::NotFound | GameWindowState::Minimized
    )
}

pub fn toggle_overlay_visibility(app: &AppHandle, allow_preview: bool) -> Result<bool, String> {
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
                if !next_preview {
                    rt.overlay.mode = OverlayInteractionMode::Locked;
                    rt.overlay.had_focus = false;
                }
                Ok(())
            })
            .map_err(|err| err.to_string())?;
        return Ok(sync_overlay_window_with_options(app, false, false));
    }

    let next_hidden = was_preview || !was_user_hidden;
    let enable_preview = !next_hidden && allow_preview && game_window_unavailable(app);
    let refocus_game = !next_hidden && !enable_preview && should_refocus_game_on_show(app);
    controller
        .with_runtime(|rt| {
            rt.overlay.user_hidden = next_hidden;
            rt.overlay.preview_visible = enable_preview;
            if next_hidden {
                rt.overlay.mode = OverlayInteractionMode::Locked;
                rt.overlay.had_focus = false;
            }
            Ok(())
        })
        .map_err(|err| err.to_string())?;
    if refocus_game {
        win32::focus_game_window();
    }
    Ok(sync_overlay_window_with_options(app, false, false))
}

pub fn set_overlay_interaction_mode(
    app: &AppHandle,
    mode: OverlayInteractionMode,
    allow_preview: bool,
) -> Result<OverlayInteractionMode, String> {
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
        return Ok(prev_mode);
    }

    let enable_preview_in_game = is_live
        && phase == AppPhase::InGame
        && mode != OverlayInteractionMode::Locked
        && allow_preview
        && game_window_unavailable(app);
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

    let _ = sync_overlay_window_with_options(
        app,
        mode != OverlayInteractionMode::Locked,
        restore_game_focus,
    );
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
    let auto_hide = app
        .try_state::<AppController>()
        .and_then(|c| {
            c.with_runtime(|rt| Ok(rt.config.auto_hide_main_on_game_start))
                .ok()
        })
        .unwrap_or(false);
    if auto_hide
        && prev == AppPhase::ChampSelect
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
                rt.overlay.preview_visible = false;
            }
            rt.overlay.mode = OverlayInteractionMode::Locked;
            rt.overlay.had_focus = false;
            rt.overlay.applied_click_through = None;
            rt.overlay.visibility = OverlayVisibilityState::Hidden;
            Ok(())
        });
    }
    sync_overlay_window(app);
    if touches_game {
        let _ = emit_overlay_mode(app, OverlayInteractionMode::Locked);
    }
}
