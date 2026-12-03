#![cfg_attr(not(windows), forbid(unsafe_code))]

pub mod ai;
pub mod augment_vision;
pub mod config;
pub mod connector;
pub mod data;
pub mod engine;
pub mod error;
pub mod http;
pub mod lcu;
pub mod live_client;
pub mod memory;
pub mod meta;
pub mod mock;
pub mod replay;
pub mod secrets;
pub mod state;

use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use crate::error::CoreError;

static TMP_SEQ: AtomicU64 = AtomicU64::new(0);

pub(crate) fn write_atomic(path: &Path, content: &str) -> Result<(), CoreError> {
    write_atomic_inner(path, content.as_bytes(), false)
}

pub(crate) fn write_atomic_bytes(path: &Path, content: &[u8]) -> Result<(), CoreError> {
    write_atomic_inner(path, content, false)
}

pub(crate) fn write_atomic_restricted(path: &Path, content: &str) -> Result<(), CoreError> {
    write_atomic_inner(path, content.as_bytes(), true)
}

fn write_atomic_inner(path: &Path, content: &[u8], restricted: bool) -> Result<(), CoreError> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let file_name = path.file_name().and_then(|n| n.to_str()).unwrap_or("scio");
    let tmp_path = path.with_file_name(format!(".{file_name}.{pid}.{seq}.tmp"));
    if let Err(err) = write_temp_file(&tmp_path, content, restricted) {
        let _ = fs::remove_file(&tmp_path);
        return Err(err);
    }
    if let Err(err) = fs::rename(&tmp_path, path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(err.into());
    }
    Ok(())
}

fn write_temp_file(path: &Path, content: &[u8], restricted: bool) -> Result<(), CoreError> {
    #[cfg(unix)]
    if restricted {
        use std::io::Write as _;
        use std::os::unix::fs::OpenOptionsExt as _;
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(path)?;
        file.write_all(content)?;
        return Ok(());
    }
    let _ = restricted;
    fs::write(path, content)?;
    Ok(())
}

pub(crate) fn is_file_fresh(path: &Path, ttl: Duration) -> bool {
    if ttl.is_zero() {
        return false;
    }
    fs::metadata(path)
        .and_then(|meta| meta.modified())
        .ok()
        .and_then(|modified| modified.elapsed().ok())
        .is_some_and(|age| age < ttl)
}

pub(crate) fn sanitize_patch_slug(patch: &str) -> String {
    patch
        .chars()
        .filter(|ch| ch.is_ascii_alphanumeric() || *ch == '.' || *ch == '-' || *ch == '_')
        .collect()
}
