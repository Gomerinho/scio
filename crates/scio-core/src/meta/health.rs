use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::error::CoreError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum HealthStatus {
    Ok,
    Network,
    Broken,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderHealth {
    pub provider: String,
    pub status: HealthStatus,
    pub detail: String,
    pub checked_at: u64,
}

#[derive(Debug, Clone, Default)]
pub struct HealthLog {
    entries: Arc<Mutex<Vec<ProviderHealth>>>,
}

impl HealthLog {
    pub fn record<T>(&self, provider: &str, result: &Result<T, CoreError>) {
        let (status, detail) = match result {
            Ok(_) => (HealthStatus::Ok, String::new()),
            Err(CoreError::Http { message, .. }) => (HealthStatus::Network, message.clone()),
            Err(err) => (HealthStatus::Broken, err.to_string()),
        };
        let entry = ProviderHealth {
            provider: provider.to_owned(),
            status,
            detail,
            checked_at: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |elapsed| elapsed.as_secs()),
        };
        let Ok(mut entries) = self.entries.lock() else {
            return;
        };
        match entries.iter_mut().find(|known| known.provider == provider) {
            Some(known) => *known = entry,
            None => entries.push(entry),
        }
    }

    #[must_use]
    pub fn snapshot(&self) -> Vec<ProviderHealth> {
        self.entries
            .lock()
            .map_or_default(|entries| entries.clone())
    }
}
