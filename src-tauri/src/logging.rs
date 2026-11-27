#![deny(unsafe_code)]

use std::fs;
use std::path::Path;

use tracing_appender::non_blocking::WorkerGuard;
use tracing_appender::rolling::{Builder, Rotation};
use tracing_subscriber::EnvFilter;

use crate::error::AppError;

#[derive(Debug)]
pub struct LogGuard {
    _worker: WorkerGuard,
}

pub fn init(log_dir: &Path) -> Result<LogGuard, AppError> {
    fs::create_dir_all(log_dir)?;
    let appender = Builder::new()
        .rotation(Rotation::DAILY)
        .filename_prefix("scio")
        .filename_suffix("log")
        .max_log_files(7)
        .build(log_dir)
        .map_err(|err| AppError::LogInit(err.to_string()))?;

    let (non_blocking, worker) = tracing_appender::non_blocking(appender);
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));

    let _ = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(non_blocking)
        .with_ansi(false)
        .try_init();

    Ok(LogGuard { _worker: worker })
}
