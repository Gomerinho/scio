#![deny(unsafe_code)]

use std::str::FromStr;

use scio_core::config::HotkeyConfig;
use scio_core::state::{AppPhase, OverlayInteractionMode};
use tauri::{AppHandle, Emitter as _, Manager};
use tauri_plugin_autostart::ManagerExt as _;
use tauri_plugin_global_shortcut::{
    GlobalShortcutExt as _, Shortcut, ShortcutEvent, ShortcutState,
};
use tracing::{info, warn};

use crate::AppController;
use crate::window::{
    emit_current_overlay_status, is_scio_window_focused, set_overlay_interaction_mode,
    toggle_overlay_visibility,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HotkeyAction {
    ToggleOverlay,
    ToggleEdit,
    ToggleInteractive,
    EnemyFlash(u8),
}

const FLASH_TIMER_EVENT: &str = "scio://flash-timer";
const FLASH_ROLE_COUNT: u8 = 5;

pub fn normalize_shortcut_spec(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(String::from("raccourci vide"));
    }
    let mut modifiers = Vec::new();
    let mut main_key: Option<String> = None;
    for part in trimmed.split('+') {
        let token = part.trim();
        if token.is_empty() {
            return Err(format!("raccourci mal formé « {raw} »"));
        }
        match token.to_ascii_lowercase().as_str() {
            "ctrl" | "control" => push_unique(&mut modifiers, "Control"),
            "alt" | "option" => push_unique(&mut modifiers, "Alt"),
            "shift" => push_unique(&mut modifiers, "Shift"),
            "meta" | "super" | "cmd" | "command" => push_unique(&mut modifiers, "Super"),
            _ => {
                if main_key.is_some() {
                    return Err(format!("plusieurs touches principales dans « {raw} »"));
                }
                main_key = Some(token.to_owned());
            }
        }
    }
    let Some(key) = main_key else {
        return Err(format!("aucune touche principale dans « {raw} »"));
    };
    modifiers.push(key);
    Ok(modifiers.join("+"))
}

fn push_unique(list: &mut Vec<String>, item: &str) {
    if !list.iter().any(|existing| existing == item) {
        list.push(String::from(item));
    }
}

pub fn parse_shortcut_spec(raw: &str) -> Result<Shortcut, String> {
    let normalized = normalize_shortcut_spec(raw)?;
    Shortcut::from_str(&normalized).map_err(|err| format!("raccourci invalide « {raw} » : {err}"))
}

#[cfg(any(windows, test))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyChord {
    pub modifiers: u8,
    pub virtual_key: u16,
}

#[cfg(any(windows, test))]
pub const CHORD_CTRL: u8 = 1;
#[cfg(any(windows, test))]
pub const CHORD_ALT: u8 = 2;
#[cfg(any(windows, test))]
pub const CHORD_SHIFT: u8 = 4;
#[cfg(any(windows, test))]
pub const CHORD_SUPER: u8 = 8;

#[cfg(any(windows, test))]
#[must_use]
pub fn parse_key_chord(raw: &str) -> Option<KeyChord> {
    let normalized = normalize_shortcut_spec(raw).ok()?;
    let mut modifiers = 0;
    let mut virtual_key = None;
    for token in normalized.split('+') {
        match token {
            "Control" => modifiers |= CHORD_CTRL,
            "Alt" => modifiers |= CHORD_ALT,
            "Shift" => modifiers |= CHORD_SHIFT,
            "Super" => modifiers |= CHORD_SUPER,
            key => virtual_key = virtual_key_code(key),
        }
    }
    Some(KeyChord {
        modifiers,
        virtual_key: virtual_key?,
    })
}

#[cfg(any(windows, test))]
fn virtual_key_code(key: &str) -> Option<u16> {
    let upper = key.to_ascii_uppercase();
    if upper == "SPACE" {
        return Some(0x20);
    }
    if let Some(function_index) = upper
        .strip_prefix('F')
        .and_then(|digits| digits.parse::<u16>().ok())
        .filter(|index| (1..=24).contains(index))
    {
        return Some(0x6F + function_index);
    }
    let mut chars = upper.chars();
    match (chars.next(), chars.next()) {
        (Some(single), None) if single.is_ascii_alphanumeric() => {
            u16::try_from(u32::from(single)).ok()
        }
        _ => None,
    }
}

#[cfg(windows)]
fn handled_by_keyboard_hook(raw: &str) -> bool {
    parse_key_chord(raw).is_some()
}

#[cfg(not(windows))]
const fn handled_by_keyboard_hook(_raw: &str) -> bool {
    false
}

fn hotkey_specs(config: &HotkeyConfig, in_game: bool) -> Vec<(HotkeyAction, String)> {
    let mut specs = vec![
        (HotkeyAction::ToggleOverlay, config.toggle_overlay.clone()),
        (HotkeyAction::ToggleEdit, config.edit_layout.clone()),
        (
            HotkeyAction::ToggleInteractive,
            config.interactive_unlock.clone(),
        ),
    ];
    if config.flash_timers && in_game {
        let taken: Vec<String> = specs
            .iter()
            .filter_map(|(_, raw)| normalize_shortcut_spec(raw).ok())
            .collect();
        for role in 0..FLASH_ROLE_COUNT {
            let spec = format!("Alt+{}", role + 1);
            if !taken.contains(&spec) {
                specs.push((HotkeyAction::EnemyFlash(role), spec));
            }
        }
    }
    specs
}

pub fn resync_flash_hotkeys(app: &AppHandle, prev: AppPhase, next: AppPhase) {
    if (prev == AppPhase::InGame) == (next == AppPhase::InGame) {
        return;
    }
    let Some(controller) = app.try_state::<AppController>() else {
        return;
    };
    let Ok(hotkeys) = controller.with_runtime(|rt| Ok(rt.config.hotkeys.clone())) else {
        return;
    };
    if !hotkeys.flash_timers {
        return;
    }
    if let Err(err) = sync_global_hotkeys(app, &hotkeys) {
        warn!(%err, "resynchronisation des raccourcis flash incomplète");
    }
}

pub fn sync_global_hotkeys(app: &AppHandle, config: &HotkeyConfig) -> Result<(), String> {
    let manager = app.global_shortcut();
    if let Err(err) = manager.unregister_all() {
        warn!(%err, "échec de libération des raccourcis globaux");
    }

    let in_game = app.try_state::<AppController>().is_some_and(|controller| {
        controller
            .with_runtime(|rt| Ok(rt.machine.snapshot().phase == AppPhase::InGame))
            .unwrap_or(false)
    });
    let specs = hotkey_specs(config, in_game);
    #[cfg(windows)]
    crate::window::win32::set_keyboard_hook_bindings(
        specs
            .iter()
            .filter_map(|(action, raw)| parse_key_chord(raw).map(|chord| (chord, *action)))
            .collect(),
    );
    let mut bound = Vec::with_capacity(specs.len());
    let mut bound_labels = Vec::with_capacity(specs.len());
    let mut failures = Vec::new();
    for (action, raw) in &specs {
        let (action, raw) = (*action, raw.as_str());
        match parse_shortcut_spec(raw) {
            Ok(shortcut) => match manager.register(shortcut) {
                Ok(()) => {
                    bound.push((shortcut.id(), action));
                    bound_labels.push(raw.to_owned());
                }
                Err(err) => {
                    warn!(shortcut = raw, %err, "enregistrement raccourci global refusé");
                    failures
                        .extend((!handled_by_keyboard_hook(raw)).then(|| format!("{raw} ({err})")));
                }
            },
            Err(reason) => {
                warn!(shortcut = raw, %reason, "raccourci global ignoré");
                failures.push(reason);
            }
        }
    }

    let hotkey_error = (!failures.is_empty())
        .then(|| format!("raccourcis globaux indisponibles : {}", failures.join(", ")));
    if !bound_labels.is_empty() {
        info!(shortcuts = %bound_labels.join(", "), "raccourcis globaux enregistrés");
    }
    if let Some(controller) = app.try_state::<AppController>() {
        let _ = controller.with_runtime(|rt| {
            rt.registered_hotkeys = bound;
            rt.overlay.hotkey_error.clone_from(&hotkey_error);
            Ok(())
        });
    }
    emit_current_overlay_status(app);
    hotkey_error.map_or(Ok(()), Err)
}

pub fn handle_global_shortcut(app: &AppHandle, shortcut: &Shortcut, event: ShortcutEvent) {
    if event.state != ShortcutState::Pressed {
        return;
    }
    let Some(controller) = app.try_state::<AppController>() else {
        return;
    };
    let action = controller
        .with_runtime(|rt| {
            Ok(rt
                .registered_hotkeys
                .iter()
                .find(|(id, _)| *id == shortcut.id())
                .map(|(_, act)| *act))
        })
        .ok()
        .flatten();
    if let Some(act) = action {
        let handle = app.clone();
        drop(tauri::async_runtime::spawn(async move {
            run_hotkey_action(&handle, act);
        }));
    }
}

pub fn run_hotkey_action(app: &AppHandle, act: HotkeyAction) {
    let Some(controller) = app.try_state::<AppController>() else {
        return;
    };
    let Ok(current_mode) = controller.with_runtime(|rt| Ok(rt.overlay.mode)) else {
        return;
    };
    info!(action = ?act, "raccourci global déclenché");
    let allow_preview = is_scio_window_focused(app);
    match act {
        HotkeyAction::EnemyFlash(role) => {
            if let Err(err) = app.emit(FLASH_TIMER_EVENT, role) {
                warn!(%err, "diffusion du timer flash impossible");
            }
        }
        HotkeyAction::ToggleOverlay => {
            if let Err(err) = toggle_overlay_visibility(app, allow_preview) {
                warn!(%err, "bascule overlay via raccourci impossible");
            }
        }
        HotkeyAction::ToggleEdit => {
            let next = if current_mode == OverlayInteractionMode::Edit {
                OverlayInteractionMode::Locked
            } else {
                OverlayInteractionMode::Edit
            };
            if let Err(err) = set_overlay_interaction_mode(app, next, allow_preview) {
                warn!(%err, "bascule mode édition via raccourci impossible");
            }
        }
        HotkeyAction::ToggleInteractive => {
            let next = if current_mode == OverlayInteractionMode::Interactive {
                OverlayInteractionMode::Locked
            } else {
                OverlayInteractionMode::Interactive
            };
            if let Err(err) = set_overlay_interaction_mode(app, next, allow_preview) {
                warn!(%err, "bascule mode interactif via raccourci impossible");
            }
        }
    }
}

pub fn sync_autostart_on_boot(app: &AppHandle, desired: bool) {
    let manager = app.autolaunch();
    match manager.is_enabled() {
        Ok(current) if current == desired => {}
        Ok(_) => {
            if let Err(err) = apply_autostart(app, desired) {
                warn!(%err, desired, "synchronisation autostart impossible au démarrage");
            }
        }
        Err(err) => warn!(%err, "lecture état autostart impossible"),
    }
}

pub fn apply_autostart(app: &AppHandle, enabled: bool) -> Result<(), String> {
    let manager = app.autolaunch();
    let res = if enabled {
        manager.enable()
    } else {
        manager.disable()
    };
    res.map_err(|err| format!("échec mise à jour démarrage automatique : {err}"))?;
    info!(enabled, "démarrage automatique synchronisé");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{
        CHORD_ALT, CHORD_CTRL, CHORD_SHIFT, CHORD_SUPER, normalize_shortcut_spec, parse_key_chord,
        parse_shortcut_spec,
    };

    #[test]
    fn normalizes_valid_shortcuts_and_rejects_malformed_specs() {
        assert_eq!(normalize_shortcut_spec("F8").as_deref(), Ok("F8"));
        assert_eq!(
            normalize_shortcut_spec("Alt+Shift+E").as_deref(),
            Ok("Alt+Shift+E")
        );
        assert_eq!(
            normalize_shortcut_spec("Ctrl+Meta+C").as_deref(),
            Ok("Control+Super+C")
        );

        for spec in ["F8", "Alt+Shift+E", "Alt+Shift+C", "Ctrl+Meta+K"] {
            assert!(parse_shortcut_spec(spec).is_ok(), "{spec}");
        }
        for invalid in ["", "Ctrl+Shift", "Ctrl+Alt+C+D", "Alt++"] {
            assert!(parse_shortcut_spec(invalid).is_err(), "{invalid}");
        }
    }

    #[test]
    fn maps_shortcuts_to_windows_virtual_keys() {
        let chord = |spec: &str| parse_key_chord(spec).map(|c| (c.modifiers, c.virtual_key));
        assert_eq!(chord("F8"), Some((0, 0x77)));
        assert_eq!(chord("F24"), Some((0, 0x87)));
        assert_eq!(chord("Alt+Shift+c"), Some((CHORD_ALT | CHORD_SHIFT, 0x43)));
        assert_eq!(chord("Ctrl+Meta+7"), Some((CHORD_CTRL | CHORD_SUPER, 0x37)));
        assert_eq!(chord("Shift+Space"), Some((CHORD_SHIFT, 0x20)));
        for unsupported in ["F25", "ArrowUp", "Ctrl+Shift", ""] {
            assert_eq!(chord(unsupported), None, "{unsupported}");
        }
    }
}
