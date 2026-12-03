use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};

use crate::error::CoreError;
use crate::meta::snapshot::unix_now_secs;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum HealthStatus {
    Ok,
    Network,
    Broken,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ResolutionSource {
    Snapshot,
    Scraping,
    Fallback,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderHealth {
    pub provider: String,
    pub status: HealthStatus,
    pub detail: String,
    pub checked_at: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MetaHealthReport {
    pub active_source: Option<ResolutionSource>,
    pub snapshot_age_secs: Option<u64>,
    pub snapshot_patch: Option<String>,
    pub providers: Vec<ProviderHealth>,
}

#[derive(Debug, Default)]
struct HealthState {
    entries: Vec<ProviderHealth>,
    active_source: Option<ResolutionSource>,
    snapshot_patch: Option<String>,
    snapshot_generated_at: Option<u64>,
}

#[derive(Debug, Clone, Default)]
pub struct HealthLog {
    state: Arc<Mutex<HealthState>>,
}

impl HealthLog {
    pub fn record<T>(&self, provider: &str, result: &Result<T, CoreError>) {
        let (status, detail) = match result {
            Ok(_) => (HealthStatus::Ok, String::new()),
            Err(CoreError::Http { message, .. }) => (HealthStatus::Network, message.clone()),
            Err(err) => (HealthStatus::Broken, err.to_string()),
        };
        self.record_status(provider, status, detail);
    }

    pub fn record_status(&self, provider: &str, status: HealthStatus, detail: String) {
        let entry = ProviderHealth {
            provider: provider.to_owned(),
            status,
            detail,
            checked_at: unix_now_secs(),
        };
        let Ok(mut state) = self.state.lock() else {
            return;
        };
        match state
            .entries
            .iter_mut()
            .find(|known| known.provider == provider)
        {
            Some(known) => *known = entry,
            None => state.entries.push(entry),
        }
    }

    pub fn record_source(&self, source: ResolutionSource) {
        if let Ok(mut state) = self.state.lock() {
            state.active_source = Some(source);
        }
    }

    pub fn record_snapshot_meta(&self, patch: String, generated_at: u64) {
        if let Ok(mut state) = self.state.lock() {
            state.snapshot_patch = Some(patch);
            state.snapshot_generated_at = Some(generated_at);
        }
    }

    pub fn clear_snapshot_meta(&self) {
        if let Ok(mut state) = self.state.lock() {
            state.snapshot_patch = None;
            state.snapshot_generated_at = None;
        }
    }

    #[must_use]
    pub fn snapshot(&self) -> Vec<ProviderHealth> {
        self.state
            .lock()
            .map_or_default(|state| state.entries.clone())
    }

    #[must_use]
    pub fn report(&self) -> MetaHealthReport {
        let now = unix_now_secs();
        let Ok(state) = self.state.lock() else {
            return MetaHealthReport {
                active_source: None,
                snapshot_age_secs: None,
                snapshot_patch: None,
                providers: Vec::new(),
            };
        };
        let snapshot_age_secs = state.snapshot_generated_at.map(|ts| now.saturating_sub(ts));
        MetaHealthReport {
            active_source: state.active_source,
            snapshot_age_secs,
            snapshot_patch: state.snapshot_patch.clone(),
            providers: state.entries.clone(),
        }
    }
}
