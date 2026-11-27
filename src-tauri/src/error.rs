#![deny(unsafe_code)]

use scio_core::error::CoreError;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum AppError {
    #[error(transparent)]
    Core(#[from] CoreError),
    #[error("erreur I/O : {0}")]
    Io(#[from] std::io::Error),
    #[error("état interne verrouillé")]
    LockPoisoned,
    #[error("initialisation logs impossible : {0}")]
    LogInit(String),
    #[error("erreur Tauri : {0}")]
    Tauri(#[from] tauri::Error),
}
