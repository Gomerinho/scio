#![deny(unsafe_code)]

use std::str::FromStr;

use scio_core::config::HotkeyConfig;
use scio_core::state::OverlayInteractionMode;
use tauri::{AppHandle, Manager};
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
}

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

pub fn sync_global_hotkeys(app: &AppHandle, config: &HotkeyConfig) -> Result<(), String> {
    let manager = app.global_shortcut();
    if let Err(err) = manager.unregister_all() {
        warn!(%err, "échec de libération des raccourcis globaux");
    }

    let specs = [
        (HotkeyAction::ToggleOverlay, config.toggle_overlay.as_str()),
        (HotkeyAction::ToggleEdit, config.edit_layout.as_str()),
        (
            HotkeyAction::ToggleInteractive,
            config.interactive_unlock.as_str(),
        ),
    ];
    let mut bound = Vec::with_capacity(specs.len());
    let mut bound_labels = Vec::with_capacity(specs.len());
    let mut failures = Vec::new();
    for (action, raw) in specs {
        match parse_shortcut_spec(raw) {
            Ok(shortcut) => match manager.register(shortcut) {
                Ok(()) => {
                    bound.push((shortcut.id(), action));
                    bound_labels.push(raw.to_owned());
                }
                Err(err) => {
                    warn!(shortcut = raw, %err, "enregistrement raccourci global refusé");
                    failures.push(format!("{raw} ({err})"));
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
            let found = rt
                .registered_hotkeys
                .iter()
                .find(|(id, _)| *id == shortcut.id())
                .map(|(_, act)| *act);
            Ok((found, rt.overlay.mode))
        })
        .ok();
    let Some((Some(act), current_mode)) = action else {
        return;
    };
    let allow_preview = is_scio_window_focused(app);
    match act {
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
    use super::{normalize_shortcut_spec, parse_shortcut_spec};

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
}
