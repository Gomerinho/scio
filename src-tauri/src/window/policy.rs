#![deny(unsafe_code)]

use scio_core::config::DataSourceMode;
use scio_core::state::{AppPhase, OverlayInteractionMode, OverlayVisibilityState};

pub const MIN_GAME_WINDOW_WIDTH: u32 = 320;
pub const MIN_GAME_WINDOW_HEIGHT: u32 = 200;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WindowRect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl WindowRect {
    #[must_use]
    pub const fn is_usable(self) -> bool {
        self.width >= MIN_GAME_WINDOW_WIDTH && self.height >= MIN_GAME_WINDOW_HEIGHT
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameWindowState {
    UnsupportedPlatform,
    NotFound,
    Minimized,
    Visible {
        rect: WindowRect,
        focused: bool,
        overlay_focused: bool,
        main_focused: bool,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OverlayPolicyInput {
    pub data_source: DataSourceMode,
    pub phase: AppPhase,
    pub user_hidden: bool,
    pub preview_visible: bool,
    pub overlay_mode: OverlayInteractionMode,
    pub overlay_had_focus: bool,
    pub game_window: GameWindowState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OverlayAction {
    pub should_show: bool,
    pub visibility: OverlayVisibilityState,
    pub anchor_rect: Option<WindowRect>,
    pub next_mode: OverlayInteractionMode,
    pub next_overlay_had_focus: bool,
    pub click_through: bool,
}

impl OverlayAction {
    #[must_use]
    pub const fn focusable(&self) -> bool {
        !matches!(self.next_mode, OverlayInteractionMode::Locked)
    }

    #[must_use]
    pub const fn returns_focus_to_game(&self, game_window: GameWindowState) -> bool {
        !self.focusable()
            && matches!(self.visibility, OverlayVisibilityState::Visible)
            && matches!(
                game_window,
                GameWindowState::Visible {
                    overlay_focused: true,
                    ..
                }
            )
    }
}

const fn is_click_through(mode: OverlayInteractionMode) -> bool {
    matches!(mode, OverlayInteractionMode::Locked)
}

const fn hidden_locked_action(visibility: OverlayVisibilityState) -> OverlayAction {
    OverlayAction {
        should_show: false,
        visibility,
        anchor_rect: None,
        next_mode: OverlayInteractionMode::Locked,
        next_overlay_had_focus: false,
        click_through: true,
    }
}

const fn usable_game_rect(game_window: GameWindowState) -> Option<WindowRect> {
    match game_window {
        GameWindowState::Visible { rect, .. } if rect.is_usable() => Some(rect),
        _ => None,
    }
}

const fn visible_action(
    visibility: OverlayVisibilityState,
    anchor_rect: Option<WindowRect>,
    mode: OverlayInteractionMode,
) -> OverlayAction {
    OverlayAction {
        should_show: true,
        visibility,
        anchor_rect,
        next_mode: mode,
        next_overlay_had_focus: false,
        click_through: is_click_through(mode),
    }
}

#[must_use]
pub const fn evaluate_overlay_policy(input: OverlayPolicyInput) -> OverlayAction {
    if !matches!(input.data_source, DataSourceMode::Live) {
        return if input.preview_visible {
            visible_action(OverlayVisibilityState::Preview, None, input.overlay_mode)
        } else {
            hidden_locked_action(OverlayVisibilityState::Hidden)
        };
    }
    if input.preview_visible {
        return visible_action(
            OverlayVisibilityState::Preview,
            usable_game_rect(input.game_window),
            input.overlay_mode,
        );
    }
    if !matches!(input.phase, AppPhase::InGame) || input.user_hidden {
        return hidden_locked_action(OverlayVisibilityState::Hidden);
    }
    match input.game_window {
        GameWindowState::UnsupportedPlatform => {
            visible_action(OverlayVisibilityState::Visible, None, input.overlay_mode)
        }
        GameWindowState::NotFound | GameWindowState::Minimized => {
            hidden_locked_action(OverlayVisibilityState::WaitingForGameFocus)
        }
        GameWindowState::Visible {
            rect,
            focused,
            overlay_focused,
            main_focused,
        } => evaluate_visible_game_window(input, rect, focused, overlay_focused, main_focused),
    }
}

const fn evaluate_visible_game_window(
    input: OverlayPolicyInput,
    rect: WindowRect,
    focused: bool,
    overlay_focused: bool,
    main_focused: bool,
) -> OverlayAction {
    if !rect.is_usable() {
        return hidden_locked_action(OverlayVisibilityState::WaitingForGameFocus);
    }
    let keep_visible = focused || overlay_focused || main_focused;
    if !keep_visible {
        return hidden_locked_action(OverlayVisibilityState::WaitingForGameFocus);
    }
    let returned_to_game = matches!(input.overlay_mode, OverlayInteractionMode::Interactive)
        && input.overlay_had_focus
        && focused
        && !overlay_focused;
    let next_mode = if returned_to_game {
        OverlayInteractionMode::Locked
    } else {
        input.overlay_mode
    };
    let next_overlay_had_focus = !matches!(next_mode, OverlayInteractionMode::Locked)
        && (overlay_focused || input.overlay_had_focus);
    OverlayAction {
        should_show: true,
        visibility: OverlayVisibilityState::Visible,
        anchor_rect: Some(rect),
        next_mode,
        next_overlay_had_focus,
        click_through: is_click_through(next_mode),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InGameToggleOutcome {
    pub user_hidden: bool,
    pub preview_visible: bool,
    pub refocus_game: bool,
}

#[must_use]
pub const fn resolve_live_in_game_toggle(
    was_user_hidden: bool,
    was_preview: bool,
    allow_preview: bool,
    game_window: GameWindowState,
) -> InGameToggleOutcome {
    let game_unavailable = matches!(
        game_window,
        GameWindowState::NotFound | GameWindowState::Minimized
    );
    let preview_visible = allow_preview && !was_preview && game_unavailable;
    let user_hidden = if preview_visible {
        false
    } else {
        was_preview || !was_user_hidden
    };
    let refocus_game = !user_hidden
        && !preview_visible
        && matches!(
            game_window,
            GameWindowState::Visible {
                focused: false,
                overlay_focused: false,
                main_focused: false,
                ..
            }
        );
    InGameToggleOutcome {
        user_hidden,
        preview_visible,
        refocus_game,
    }
}

#[must_use]
pub const fn should_auto_hide_main(enabled: bool, prev: AppPhase, next: AppPhase) -> bool {
    enabled
        && matches!(prev, AppPhase::ChampSelect)
        && matches!(next, AppPhase::Client | AppPhase::InGame)
}

#[must_use]
pub fn is_league_game_executable(path: &str) -> bool {
    let trimmed = path.trim().trim_matches('"');
    let file_name = trimmed.rsplit(['\\', '/']).next().unwrap_or(trimmed);
    file_name.eq_ignore_ascii_case("League of Legends.exe")
}

#[cfg(test)]
mod tests {
    use scio_core::config::DataSourceMode::{Live, Mock};
    use scio_core::state::AppPhase::{ChampSelect, Client, Idle, InGame};
    use scio_core::state::OverlayInteractionMode;
    use scio_core::state::OverlayInteractionMode::{Edit, Interactive, Locked};
    use scio_core::state::OverlayVisibilityState::{Hidden, Preview, Visible, WaitingForGameFocus};

    use super::{
        GameWindowState, InGameToggleOutcome, OverlayPolicyInput, WindowRect,
        evaluate_overlay_policy as eval, is_league_game_executable, resolve_live_in_game_toggle,
        should_auto_hide_main,
    };

    const RECT_1440P: WindowRect = WindowRect {
        x: 1920,
        y: 0,
        width: 2560,
        height: 1440,
    };

    const fn live_input(
        mode: OverlayInteractionMode,
        focus: (bool, bool, bool),
    ) -> OverlayPolicyInput {
        OverlayPolicyInput {
            data_source: Live,
            phase: InGame,
            user_hidden: false,
            preview_visible: false,
            overlay_mode: mode,
            overlay_had_focus: false,
            game_window: GameWindowState::Visible {
                rect: RECT_1440P,
                focused: focus.0,
                overlay_focused: focus.1,
                main_focused: focus.2,
            },
        }
    }

    #[test]
    fn policy_handles_visibility_modes_focus_and_preview() {
        let alt_tab = eval(OverlayPolicyInput {
            overlay_had_focus: true,
            ..live_input(Edit, (false, false, false))
        });
        assert!(!alt_tab.should_show && alt_tab.visibility == WaitingForGameFocus);
        assert!(alt_tab.next_mode == Locked && alt_tab.click_through);

        let loading = eval(OverlayPolicyInput {
            phase: Client,
            ..live_input(Edit, (true, false, false))
        });
        assert!(
            !loading.should_show && loading.visibility == Hidden && loading.anchor_rect.is_none()
        );

        let locked = eval(live_input(Locked, (true, false, false)));
        assert!(locked.should_show && locked.click_through && !locked.focusable());
        assert_eq!(
            (locked.visibility, locked.anchor_rect),
            (Visible, Some(RECT_1440P))
        );

        let stolen = live_input(Locked, (false, true, false));
        assert!(eval(stolen).returns_focus_to_game(stolen.game_window));
        let editing = live_input(Edit, (false, true, false));
        assert!(!eval(editing).returns_focus_to_game(editing.game_window));

        let from_main = eval(live_input(Edit, (false, false, true)));
        assert!(
            from_main.should_show
                && !from_main.click_through
                && from_main.anchor_rect == Some(RECT_1440P)
        );

        let preview = eval(OverlayPolicyInput {
            phase: Client,
            preview_visible: true,
            game_window: GameWindowState::NotFound,
            ..live_input(Edit, (false, false, false))
        });
        assert!(
            preview.should_show
                && !preview.click_through
                && preview.visibility == Preview
                && preview.anchor_rect.is_none()
        );
    }

    #[test]
    fn policy_relocks_interactive_on_return() {
        let on_overlay = eval(live_input(Interactive, (false, true, false)));
        assert!(
            on_overlay.should_show
                && !on_overlay.click_through
                && on_overlay.next_overlay_had_focus
        );
        let relocked = eval(OverlayPolicyInput {
            overlay_had_focus: true,
            ..live_input(Interactive, (true, false, false))
        });
        assert!(relocked.click_through && relocked.next_mode == Locked);
        let edit_kept = eval(OverlayPolicyInput {
            overlay_had_focus: true,
            ..live_input(Edit, (true, false, false))
        });
        assert!(!edit_kept.click_through && edit_kept.next_mode == Edit);
    }

    #[test]
    fn policy_handles_mock_hidden_minimized_and_tiny_rects() {
        let base = live_input(Locked, (true, false, false));
        let check = |input, want| {
            let out = eval(input);
            assert_eq!((out.should_show, out.visibility, out.next_mode), want);
        };
        let mock = OverlayPolicyInput {
            data_source: Mock,
            overlay_mode: Edit,
            game_window: GameWindowState::NotFound,
            ..base
        };
        check(mock, (false, Hidden, Locked));
        check(
            OverlayPolicyInput {
                preview_visible: true,
                ..mock
            },
            (true, Preview, Edit),
        );
        check(
            OverlayPolicyInput {
                user_hidden: true,
                ..base
            },
            (false, Hidden, Locked),
        );
        check(
            OverlayPolicyInput {
                game_window: GameWindowState::Minimized,
                ..base
            },
            (false, WaitingForGameFocus, Locked),
        );
        let tiny = WindowRect {
            x: 0,
            y: 0,
            width: 160,
            height: 28,
        };
        check(
            OverlayPolicyInput {
                game_window: GameWindowState::Visible {
                    rect: tiny,
                    focused: true,
                    overlay_focused: false,
                    main_focused: false,
                },
                ..base
            },
            (false, WaitingForGameFocus, Locked),
        );
    }

    #[test]
    fn executable_auto_hide_and_live_toggle_rules() {
        for (path, ok) in [
            (
                r"C:\Riot Games\League of Legends\Game\League of Legends.exe",
                true,
            ),
            ("league of legends.exe", true),
            (r"C:\Riot Games\League of Legends\LeagueClientUx.exe", false),
            (r"C:\Riot Games\League of Legends\LeagueClient.exe", false),
        ] {
            assert_eq!(is_league_game_executable(path), ok, "{path}");
        }
        for (en, prev, next, ok) in [
            (false, ChampSelect, InGame, false),
            (false, ChampSelect, Client, false),
            (true, ChampSelect, InGame, true),
            (true, ChampSelect, Client, true),
            (true, Client, InGame, false),
            (true, ChampSelect, Idle, false),
        ] {
            assert_eq!(should_auto_hide_main(en, prev, next), ok);
        }
        let unfocused = GameWindowState::Visible {
            rect: RECT_1440P,
            focused: false,
            overlay_focused: false,
            main_focused: false,
        };
        let outcome = |h, p, r| InGameToggleOutcome {
            user_hidden: h,
            preview_visible: p,
            refocus_game: r,
        };
        assert_eq!(
            resolve_live_in_game_toggle(false, false, true, GameWindowState::Minimized),
            outcome(false, true, false)
        );
        assert_eq!(
            resolve_live_in_game_toggle(false, true, true, GameWindowState::Minimized),
            outcome(true, false, false)
        );
        assert_eq!(
            resolve_live_in_game_toggle(true, false, true, unfocused),
            outcome(false, false, true)
        );
        assert_eq!(
            resolve_live_in_game_toggle(false, false, false, unfocused),
            outcome(true, false, false)
        );
    }
}
