use std::sync::OnceLock;

use serde::Serialize;
use tauri::ipc::Channel;
use tauri::{AppHandle, State, WebviewWindow};
use tauri_plugin_updater::{Update, UpdaterExt};
use tracing::info;

use crate::AppController;

static AUTO_CHECK_RESULT: OnceLock<Option<UpdateInfo>> = OnceLock::new();

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    current_version: String,
    version: String,
    notes: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateProgress {
    downloaded: u64,
    total: Option<u64>,
}

fn ensure_supported_install() -> Result<(), String> {
    if cfg!(debug_assertions) {
        return Err(String::from(
            "Mises à jour automatiques désactivées en mode développement.",
        ));
    }
    if !cfg!(windows) {
        return Err(String::from(
            "Mises à jour automatiques disponibles uniquement avec l'installeur Windows.",
        ));
    }
    let installed =
        std::env::current_exe().is_ok_and(|exe| exe.with_file_name("uninstall.exe").is_file());
    if installed {
        Ok(())
    } else {
        Err(String::from(
            "Version portable : téléchargez la nouvelle archive depuis GitHub Releases.",
        ))
    }
}

fn ensure_phase_allows_update(controller: &AppController) -> Result<(), String> {
    let phase = controller
        .with_runtime(|rt| Ok(rt.machine.snapshot().phase))
        .map_err(|err| err.to_string())?;
    if phase.allows_update() {
        Ok(())
    } else {
        Err(String::from(
            "Mise à jour reportée : revenez au client ou à l'accueil après la partie.",
        ))
    }
}

fn describe_error(err: &tauri_plugin_updater::Error) -> String {
    match err {
        tauri_plugin_updater::Error::Reqwest(_) | tauri_plugin_updater::Error::Network(_) => {
            String::from("Réseau indisponible : impossible de joindre GitHub Releases.")
        }
        tauri_plugin_updater::Error::ReleaseNotFound => {
            String::from("Aucune release publiée sur GitHub pour le moment.")
        }
        other => format!("Mise à jour impossible : {other}"),
    }
}

async fn find_update(
    app: &AppHandle,
    window: &WebviewWindow,
    controller: &AppController,
) -> Result<Option<Update>, String> {
    if window.label() != "main" {
        return Err(String::from(
            "Mises à jour réservées à la fenêtre principale.",
        ));
    }
    ensure_supported_install()?;
    ensure_phase_allows_update(controller)?;
    let updater = app.updater().map_err(|err| describe_error(&err))?;
    updater.check().await.map_err(|err| describe_error(&err))
}

#[tauri::command]
pub async fn check_for_update(
    app: AppHandle,
    window: WebviewWindow,
    controller: State<'_, AppController>,
    automatic: bool,
) -> Result<Option<UpdateInfo>, String> {
    let auto_check_enabled = controller
        .with_runtime(|rt| Ok(rt.config.auto_check_updates))
        .map_err(|err| err.to_string())?;
    if automatic {
        if !auto_check_enabled {
            return Ok(None);
        }
        if let Some(cached) = AUTO_CHECK_RESULT.get() {
            return Ok(cached.clone());
        }
    }
    let info = find_update(&app, &window, &controller)
        .await?
        .map(|update| UpdateInfo {
            current_version: update.current_version,
            version: update.version,
            notes: update.body,
        });
    if automatic {
        let _ = AUTO_CHECK_RESULT.set(info.clone());
    }
    Ok(info)
}

#[tauri::command]
pub async fn install_update(
    app: AppHandle,
    window: WebviewWindow,
    controller: State<'_, AppController>,
    on_progress: Channel<UpdateProgress>,
) -> Result<(), String> {
    let update = find_update(&app, &window, &controller)
        .await?
        .ok_or_else(|| String::from("Scio est déjà à jour."))?;
    let mut downloaded = 0_u64;
    let bytes = update
        .download(
            |chunk, total| {
                downloaded = downloaded.saturating_add(u64::try_from(chunk).unwrap_or(u64::MAX));
                let _ = on_progress.send(UpdateProgress { downloaded, total });
            },
            || {},
        )
        .await
        .map_err(|err| describe_error(&err))?;
    ensure_phase_allows_update(&controller)?;
    info!(version = %update.version, "installation de la mise à jour");
    update.install(bytes).map_err(|err| describe_error(&err))?;
    app.restart()
}
