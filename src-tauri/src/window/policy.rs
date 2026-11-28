#![deny(unsafe_code)]

use scio_core::config::DataSourceMode;
use scio_core::state::{AppPhase, OverlayInteractionMode};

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
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OverlayPolicyInput {
    pub data_source: DataSourceMode,
    pub phase: AppPhase,
    pub user_hidden: bool,
    pub mock_visible: bool,
    pub overlay_mode: OverlayInteractionMode,
    pub overlay_had_focus: bool,
    pub game_window: GameWindowState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OverlayAction {
    pub should_show: bool,
    pub anchor_rect: Option<WindowRect>,
    pub next_mode: OverlayInteractionMode,
    pub next_overlay_had_focus: bool,
    pub click_through: bool,
}

const fn hidden_locked_action() -> OverlayAction {
    OverlayAction {
        should_show: false,
        anchor_rect: None,
        next_mode: OverlayInteractionMode::Locked,
        next_overlay_had_focus: false,
        click_through: true,
    }
}

#[must_use]
pub const fn evaluate_overlay_policy(input: OverlayPolicyInput) -> OverlayAction {
    if !matches!(input.data_source, DataSourceMode::Live) {
        if !input.mock_visible {
            return hidden_locked_action();
        }
        return OverlayAction {
            should_show: true,
            anchor_rect: None,
            next_mode: input.overlay_mode,
            next_overlay_had_focus: false,
            click_through: matches!(input.overlay_mode, OverlayInteractionMode::Locked),
        };
    }

    if !matches!(input.phase, AppPhase::InGame) || input.user_hidden {
        return hidden_locked_action();
    }

    match input.game_window {
        GameWindowState::UnsupportedPlatform => OverlayAction {
            should_show: true,
            anchor_rect: None,
            next_mode: input.overlay_mode,
            next_overlay_had_focus: false,
            click_through: matches!(input.overlay_mode, OverlayInteractionMode::Locked),
        },
        GameWindowState::NotFound | GameWindowState::Minimized => hidden_locked_action(),
        GameWindowState::Visible {
            rect,
            focused,
            overlay_focused,
        } => evaluate_visible_game_window(input, rect, focused, overlay_focused),
    }
}

const fn evaluate_visible_game_window(
    input: OverlayPolicyInput,
    rect: WindowRect,
    focused: bool,
    overlay_focused: bool,
) -> OverlayAction {
    if !rect.is_usable() {
        return hidden_locked_action();
    }
    let keep_visible = focused
        || (!matches!(input.overlay_mode, OverlayInteractionMode::Locked) && overlay_focused);
    if !keep_visible {
        return hidden_locked_action();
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
    let click_through = matches!(next_mode, OverlayInteractionMode::Locked);
    let next_overlay_had_focus = !click_through && (overlay_focused || input.overlay_had_focus);
    OverlayAction {
        should_show: true,
        anchor_rect: Some(rect),
        next_mode,
        next_overlay_had_focus,
        click_through,
    }
}

#[must_use]
pub fn is_league_game_executable(path: &str) -> bool {
    let trimmed = path.trim().trim_matches('"');
    let file_name = trimmed.rsplit(['\\', '/']).next().unwrap_or(trimmed);
    file_name.eq_ignore_ascii_case("League of Legends.exe")
}

#[cfg(test)]
mod tests {
    use scio_core::config::DataSourceMode;
    use scio_core::state::{AppPhase, OverlayInteractionMode};

    use super::{
        GameWindowState, OverlayPolicyInput, WindowRect, evaluate_overlay_policy,
        is_league_game_executable,
    };

    const RECT_1440P: WindowRect = WindowRect {
        x: 1920,
        y: 0,
        width: 2560,
        height: 1440,
    };

    #[test]
    fn hides_and_locks_on_alt_tab_and_loading_screen() {
        let base = OverlayPolicyInput {
            data_source: DataSourceMode::Live,
            phase: AppPhase::InGame,
            user_hidden: false,
            mock_visible: false,
            overlay_mode: OverlayInteractionMode::Edit,
            overlay_had_focus: true,
            game_window: GameWindowState::Visible {
                rect: RECT_1440P,
                focused: false,
                overlay_focused: false,
            },
        };
        let alt_tab = evaluate_overlay_policy(base);
        assert!(!alt_tab.should_show);
        assert_eq!(alt_tab.next_mode, OverlayInteractionMode::Locked);
        assert!(alt_tab.click_through);

        let loading = evaluate_overlay_policy(OverlayPolicyInput {
            phase: AppPhase::Client,
            game_window: GameWindowState::Visible {
                rect: RECT_1440P,
                focused: true,
                overlay_focused: false,
            },
            ..base
        });
        assert!(!loading.should_show);
        assert!(loading.anchor_rect.is_none());
    }

    #[test]
    fn anchors_on_game_focus_and_relocks_after_interactive_return() {
        let unlocked = evaluate_overlay_policy(OverlayPolicyInput {
            data_source: DataSourceMode::Live,
            phase: AppPhase::InGame,
            user_hidden: false,
            mock_visible: false,
            overlay_mode: OverlayInteractionMode::Interactive,
            overlay_had_focus: false,
            game_window: GameWindowState::Visible {
                rect: RECT_1440P,
                focused: true,
                overlay_focused: false,
            },
        });
        assert!(unlocked.should_show);
        assert_eq!(unlocked.anchor_rect, Some(RECT_1440P));
        assert_eq!(unlocked.next_mode, OverlayInteractionMode::Interactive);
        assert!(!unlocked.click_through);

        let on_overlay = evaluate_overlay_policy(OverlayPolicyInput {
            data_source: DataSourceMode::Live,
            phase: AppPhase::InGame,
            user_hidden: false,
            mock_visible: false,
            overlay_mode: OverlayInteractionMode::Interactive,
            overlay_had_focus: false,
            game_window: GameWindowState::Visible {
                rect: RECT_1440P,
                focused: false,
                overlay_focused: true,
            },
        });
        assert!(on_overlay.should_show);
        assert!(on_overlay.next_overlay_had_focus);

        let back_to_game = evaluate_overlay_policy(OverlayPolicyInput {
            data_source: DataSourceMode::Live,
            phase: AppPhase::InGame,
            user_hidden: false,
            mock_visible: false,
            overlay_mode: OverlayInteractionMode::Interactive,
            overlay_had_focus: true,
            game_window: GameWindowState::Visible {
                rect: RECT_1440P,
                focused: true,
                overlay_focused: false,
            },
        });
        assert!(back_to_game.should_show);
        assert_eq!(back_to_game.next_mode, OverlayInteractionMode::Locked);
        assert!(back_to_game.click_through);
    }

    #[test]
    fn matches_only_league_game_executable() {
        assert!(is_league_game_executable(
            r"C:\Riot Games\League of Legends\Game\League of Legends.exe"
        ));
        assert!(is_league_game_executable("league of legends.exe"));
        assert!(!is_league_game_executable(
            r"C:\Riot Games\League of Legends\LeagueClientUx.exe"
        ));
        assert!(!is_league_game_executable(
            r"C:\Riot Games\League of Legends\LeagueClient.exe"
        ));
    }

    #[test]
    fn handles_mock_user_hidden_minimized_and_unusable_rects() {
        let live_base = OverlayPolicyInput {
            data_source: DataSourceMode::Live,
            phase: AppPhase::InGame,
            user_hidden: false,
            mock_visible: false,
            overlay_mode: OverlayInteractionMode::Locked,
            overlay_had_focus: false,
            game_window: GameWindowState::Visible {
                rect: RECT_1440P,
                focused: true,
                overlay_focused: false,
            },
        };
        let mock_hidden = evaluate_overlay_policy(OverlayPolicyInput {
            data_source: DataSourceMode::Mock,
            overlay_mode: OverlayInteractionMode::Edit,
            game_window: GameWindowState::NotFound,
            ..live_base
        });
        assert!(
            !mock_hidden.should_show && mock_hidden.next_mode == OverlayInteractionMode::Locked
        );

        let mock_visible = evaluate_overlay_policy(OverlayPolicyInput {
            data_source: DataSourceMode::Mock,
            mock_visible: true,
            overlay_mode: OverlayInteractionMode::Edit,
            game_window: GameWindowState::NotFound,
            ..live_base
        });
        assert!(mock_visible.should_show && !mock_visible.click_through);

        assert!(
            !evaluate_overlay_policy(OverlayPolicyInput {
                user_hidden: true,
                ..live_base
            })
            .should_show
        );
        assert!(
            !evaluate_overlay_policy(OverlayPolicyInput {
                game_window: GameWindowState::Minimized,
                ..live_base
            })
            .should_show
        );
        assert!(
            !evaluate_overlay_policy(OverlayPolicyInput {
                game_window: GameWindowState::Visible {
                    rect: WindowRect {
                        x: 0,
                        y: 0,
                        width: 160,
                        height: 28,
                    },
                    focused: true,
                    overlay_focused: false,
                },
                ..live_base
            })
            .should_show
        );
    }
}
