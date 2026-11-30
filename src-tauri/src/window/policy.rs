#![deny(unsafe_code)]

use scio_core::config::{DataSourceMode, OverlayWidget};
use scio_core::state::{AppPhase, OverlayInteractionMode, OverlayVisibilityState};

use crate::window::hover::captures_clicks;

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
    pub hovered: Option<OverlayWidget>,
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

const fn is_click_through(mode: OverlayInteractionMode, hovered: Option<OverlayWidget>) -> bool {
    let capturing = match hovered {
        Some(widget) => captures_clicks(widget),
        None => false,
    };
    matches!(mode, OverlayInteractionMode::Locked) && !capturing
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

#[must_use]
pub const fn evaluate_overlay_policy(input: OverlayPolicyInput) -> OverlayAction {
    if !matches!(input.data_source, DataSourceMode::Live) {
        if !input.preview_visible {
            return hidden_locked_action(OverlayVisibilityState::Hidden);
        }
        return OverlayAction {
            should_show: true,
            visibility: OverlayVisibilityState::Preview,
            anchor_rect: None,
            next_mode: input.overlay_mode,
            next_overlay_had_focus: false,
            click_through: is_click_through(input.overlay_mode, input.hovered),
        };
    }

    if input.preview_visible {
        return OverlayAction {
            should_show: true,
            visibility: OverlayVisibilityState::Preview,
            anchor_rect: usable_game_rect(input.game_window),
            next_mode: input.overlay_mode,
            next_overlay_had_focus: false,
            click_through: is_click_through(input.overlay_mode, input.hovered),
        };
    }

    if !matches!(input.phase, AppPhase::InGame) || input.user_hidden {
        return hidden_locked_action(OverlayVisibilityState::Hidden);
    }

    match input.game_window {
        GameWindowState::UnsupportedPlatform => OverlayAction {
            should_show: true,
            visibility: OverlayVisibilityState::Visible,
            anchor_rect: None,
            next_mode: input.overlay_mode,
            next_overlay_had_focus: false,
            click_through: is_click_through(input.overlay_mode, input.hovered),
        },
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
        click_through: is_click_through(next_mode, if main_focused { None } else { input.hovered }),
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
    use scio_core::config::{DataSourceMode, OverlayWidget};
    use scio_core::state::{AppPhase, OverlayInteractionMode, OverlayVisibilityState};

    use super::{
        GameWindowState, InGameToggleOutcome, OverlayPolicyInput, WindowRect,
        evaluate_overlay_policy, is_league_game_executable, resolve_live_in_game_toggle,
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
        focused: bool,
        overlay_focused: bool,
        main_focused: bool,
    ) -> OverlayPolicyInput {
        OverlayPolicyInput {
            data_source: DataSourceMode::Live,
            phase: AppPhase::InGame,
            user_hidden: false,
            preview_visible: false,
            overlay_mode: mode,
            overlay_had_focus: false,
            hovered: None,
            game_window: GameWindowState::Visible {
                rect: RECT_1440P,
                focused,
                overlay_focused,
                main_focused,
            },
        }
    }

    #[test]
    fn hides_and_locks_on_alt_tab_and_loading_screen() {
        let base = OverlayPolicyInput {
            overlay_had_focus: true,
            ..live_input(OverlayInteractionMode::Edit, false, false, false)
        };
        let alt_tab = evaluate_overlay_policy(base);
        assert!(!alt_tab.should_show);
        assert_eq!(
            alt_tab.visibility,
            OverlayVisibilityState::WaitingForGameFocus
        );
        assert_eq!(alt_tab.next_mode, OverlayInteractionMode::Locked);
        assert!(alt_tab.click_through);

        let loading = evaluate_overlay_policy(OverlayPolicyInput {
            phase: AppPhase::Client,
            ..live_input(OverlayInteractionMode::Edit, true, false, false)
        });
        assert!(!loading.should_show);
        assert_eq!(loading.visibility, OverlayVisibilityState::Hidden);
        assert!(loading.anchor_rect.is_none());
    }

    #[test]
    fn switches_between_locked_interactive_and_edit_and_relocks_on_game_return() {
        let locked = evaluate_overlay_policy(live_input(
            OverlayInteractionMode::Locked,
            true,
            false,
            false,
        ));
        assert!(locked.should_show && locked.click_through);
        assert_eq!(locked.visibility, OverlayVisibilityState::Visible);
        assert_eq!(locked.anchor_rect, Some(RECT_1440P));

        let unlocked = evaluate_overlay_policy(live_input(
            OverlayInteractionMode::Interactive,
            true,
            false,
            false,
        ));
        assert!(unlocked.should_show && !unlocked.click_through);
        assert_eq!(unlocked.next_mode, OverlayInteractionMode::Interactive);

        let on_overlay = evaluate_overlay_policy(live_input(
            OverlayInteractionMode::Interactive,
            false,
            true,
            false,
        ));
        assert!(on_overlay.should_show && !on_overlay.click_through);
        assert!(on_overlay.next_overlay_had_focus);

        let back_to_game = evaluate_overlay_policy(OverlayPolicyInput {
            overlay_had_focus: true,
            ..live_input(OverlayInteractionMode::Interactive, true, false, false)
        });
        assert!(back_to_game.should_show && back_to_game.click_through);
        assert_eq!(back_to_game.next_mode, OverlayInteractionMode::Locked);

        let edit_stays_unlocked = evaluate_overlay_policy(OverlayPolicyInput {
            overlay_had_focus: true,
            ..live_input(OverlayInteractionMode::Edit, true, false, false)
        });
        assert!(edit_stays_unlocked.should_show && !edit_stays_unlocked.click_through);
        assert_eq!(edit_stays_unlocked.next_mode, OverlayInteractionMode::Edit);
    }

    #[test]
    fn locked_hover_captures_clicks_without_taking_focus() {
        let locked = live_input(OverlayInteractionMode::Locked, true, false, false);
        let on_summoners = evaluate_overlay_policy(OverlayPolicyInput {
            hovered: Some(OverlayWidget::Summoners),
            ..locked
        });
        assert!(!on_summoners.click_through && !on_summoners.focusable());
        assert!(!on_summoners.returns_focus_to_game(locked.game_window));

        let on_gold = evaluate_overlay_policy(OverlayPolicyInput {
            hovered: Some(OverlayWidget::GoldDiff),
            ..locked
        });
        assert!(on_gold.click_through);

        let over_main = evaluate_overlay_policy(OverlayPolicyInput {
            hovered: Some(OverlayWidget::Summoners),
            ..live_input(OverlayInteractionMode::Locked, false, false, true)
        });
        assert!(over_main.click_through);

        let stolen = live_input(OverlayInteractionMode::Locked, false, true, false);
        assert!(evaluate_overlay_policy(stolen).returns_focus_to_game(stolen.game_window));
        let editing = live_input(OverlayInteractionMode::Edit, false, true, false);
        assert!(!evaluate_overlay_policy(editing).returns_focus_to_game(editing.game_window));
    }

    #[test]
    fn keeps_overlay_visible_from_main_window_and_supports_preview_outside_game() {
        let from_main =
            evaluate_overlay_policy(live_input(OverlayInteractionMode::Edit, false, false, true));
        assert!(from_main.should_show && !from_main.click_through);
        assert_eq!(from_main.visibility, OverlayVisibilityState::Visible);
        assert_eq!(from_main.anchor_rect, Some(RECT_1440P));

        let preview_out_of_game = evaluate_overlay_policy(OverlayPolicyInput {
            data_source: DataSourceMode::Live,
            phase: AppPhase::Client,
            user_hidden: false,
            preview_visible: true,
            overlay_mode: OverlayInteractionMode::Edit,
            overlay_had_focus: false,
            hovered: None,
            game_window: GameWindowState::NotFound,
        });
        assert!(preview_out_of_game.should_show && !preview_out_of_game.click_through);
        assert_eq!(
            preview_out_of_game.visibility,
            OverlayVisibilityState::Preview
        );
        assert!(preview_out_of_game.anchor_rect.is_none());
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
        let live_base = live_input(OverlayInteractionMode::Locked, true, false, false);
        let mock_hidden = evaluate_overlay_policy(OverlayPolicyInput {
            data_source: DataSourceMode::Mock,
            overlay_mode: OverlayInteractionMode::Edit,
            game_window: GameWindowState::NotFound,
            ..live_base
        });
        assert!(
            !mock_hidden.should_show
                && mock_hidden.visibility == OverlayVisibilityState::Hidden
                && mock_hidden.next_mode == OverlayInteractionMode::Locked
        );

        let mock_visible = evaluate_overlay_policy(OverlayPolicyInput {
            data_source: DataSourceMode::Mock,
            preview_visible: true,
            overlay_mode: OverlayInteractionMode::Edit,
            game_window: GameWindowState::NotFound,
            ..live_base
        });
        assert!(
            mock_visible.should_show
                && !mock_visible.click_through
                && mock_visible.visibility == OverlayVisibilityState::Preview
        );

        let hidden = evaluate_overlay_policy(OverlayPolicyInput {
            user_hidden: true,
            ..live_base
        });
        assert!(!hidden.should_show && hidden.visibility == OverlayVisibilityState::Hidden);

        let minimized = evaluate_overlay_policy(OverlayPolicyInput {
            game_window: GameWindowState::Minimized,
            ..live_base
        });
        assert!(
            !minimized.should_show
                && minimized.visibility == OverlayVisibilityState::WaitingForGameFocus
        );

        let tiny = evaluate_overlay_policy(OverlayPolicyInput {
            game_window: GameWindowState::Visible {
                rect: WindowRect {
                    x: 0,
                    y: 0,
                    width: 160,
                    height: 28,
                },
                focused: true,
                overlay_focused: false,
                main_focused: false,
            },
            ..live_base
        });
        assert!(
            !tiny.should_show && tiny.visibility == OverlayVisibilityState::WaitingForGameFocus
        );
    }

    #[test]
    fn auto_hides_main_only_when_enabled_and_leaving_champ_select_for_game() {
        assert!(!should_auto_hide_main(
            false,
            AppPhase::ChampSelect,
            AppPhase::InGame
        ));
        assert!(!should_auto_hide_main(
            false,
            AppPhase::ChampSelect,
            AppPhase::Client
        ));
        assert!(should_auto_hide_main(
            true,
            AppPhase::ChampSelect,
            AppPhase::InGame
        ));
        assert!(should_auto_hide_main(
            true,
            AppPhase::ChampSelect,
            AppPhase::Client
        ));
        assert!(!should_auto_hide_main(
            true,
            AppPhase::Client,
            AppPhase::InGame
        ));
        assert!(!should_auto_hide_main(
            true,
            AppPhase::ChampSelect,
            AppPhase::Idle
        ));
    }

    #[test]
    fn live_in_game_toggle_opens_preview_when_unavailable_and_refocuses_from_tray() {
        assert_eq!(
            resolve_live_in_game_toggle(false, false, true, GameWindowState::Minimized),
            InGameToggleOutcome {
                user_hidden: false,
                preview_visible: true,
                refocus_game: false,
            }
        );
        assert_eq!(
            resolve_live_in_game_toggle(false, true, true, GameWindowState::Minimized),
            InGameToggleOutcome {
                user_hidden: true,
                preview_visible: false,
                refocus_game: false,
            }
        );
        let unfocused_game = GameWindowState::Visible {
            rect: RECT_1440P,
            focused: false,
            overlay_focused: false,
            main_focused: false,
        };
        assert_eq!(
            resolve_live_in_game_toggle(true, false, true, unfocused_game),
            InGameToggleOutcome {
                user_hidden: false,
                preview_visible: false,
                refocus_game: true,
            }
        );
        assert_eq!(
            resolve_live_in_game_toggle(false, false, false, unfocused_game),
            InGameToggleOutcome {
                user_hidden: true,
                preview_visible: false,
                refocus_game: false,
            }
        );
    }
}
