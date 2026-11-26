use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::config::AiProvider;
use crate::error::CoreError;

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SecretStatus {
    pub gemini_configured: bool,
    pub gemini_hint: String,
    pub open_ai_configured: bool,
    pub open_ai_hint: String,
    pub jev_configured: bool,
    pub jev_hint: String,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct StoredSecrets {
    #[serde(default)]
    keys: BTreeMap<String, String>,
}

#[must_use]
pub const fn provider_secret_key(provider: AiProvider) -> Option<&'static str> {
    match provider {
        AiProvider::Off => None,
        AiProvider::GeminiFlashLite => Some("geminiFlashLite"),
        AiProvider::OpenAiCompatible => Some("openAiCompatible"),
        AiProvider::Jev => Some("jev"),
    }
}

pub fn load_secret_status(path: &Path) -> Result<SecretStatus, CoreError> {
    let store = load_store(path)?;
    Ok(status_from_map(&store.keys))
}

pub fn set_api_key(
    path: &Path,
    provider: AiProvider,
    api_key: &str,
) -> Result<SecretStatus, CoreError> {
    let Some(slot) = provider_secret_key(provider) else {
        return Err(CoreError::InvalidPayload {
            source_name: "ai_secret",
            reason: String::from("aucune clé requise lorsque l'IA est désactivée"),
        });
    };
    let trimmed = api_key.trim();
    if trimmed.is_empty() {
        return clear_api_key(path, provider);
    }
    let mut store = load_store(path)?;
    let _ = store.keys.insert(String::from(slot), trimmed.to_owned());
    save_store(path, &store)?;
    Ok(status_from_map(&store.keys))
}

pub fn clear_api_key(path: &Path, provider: AiProvider) -> Result<SecretStatus, CoreError> {
    let Some(slot) = provider_secret_key(provider) else {
        return load_secret_status(path);
    };
    let mut store = load_store(path)?;
    let _ = store.keys.remove(slot);
    save_store(path, &store)?;
    Ok(status_from_map(&store.keys))
}

pub fn read_api_key(path: &Path, provider: AiProvider) -> Result<Option<String>, CoreError> {
    let Some(slot) = provider_secret_key(provider) else {
        return Ok(None);
    };
    let store = load_store(path)?;
    Ok(store.keys.get(slot).cloned())
}

#[must_use]
pub fn status_from_map(keys: &BTreeMap<String, String>) -> SecretStatus {
    let hint_for = |slot: &str| -> (bool, String) {
        keys.get(slot)
            .filter(|k| !k.trim().is_empty())
            .map_or_else(|| (false, String::new()), |key| (true, mask_key(key)))
    };
    let (gemini_configured, gemini_hint) = hint_for("geminiFlashLite");
    let (open_ai_configured, open_ai_hint) = hint_for("openAiCompatible");
    let (jev_configured, jev_hint) = hint_for("jev");
    SecretStatus {
        gemini_configured,
        gemini_hint,
        open_ai_configured,
        open_ai_hint,
        jev_configured,
        jev_hint,
    }
}

fn load_store(path: &Path) -> Result<StoredSecrets, CoreError> {
    if !path.exists() {
        return Ok(StoredSecrets::default());
    }
    let raw = fs::read_to_string(path)?;
    Ok(serde_json::from_str(&raw)?)
}

fn save_store(path: &Path, store: &StoredSecrets) -> Result<(), CoreError> {
    // shortcut: stockage fichier local 0600, brancher DPAPI/Keyring OS en Phase 7
    let payload = serde_json::to_string(store)?;
    crate::write_atomic_restricted(path, &payload)
}

fn mask_key(key: &str) -> String {
    let chars: Vec<char> = key.chars().collect();
    if chars.len() <= 6 {
        return String::from("••••••");
    }
    let prefix: String = chars.iter().take(3).collect();
    let suffix: String = chars.iter().skip(chars.len() - 4).collect();
    format!("{prefix}•••{suffix}")
}

#[cfg(test)]
mod tests {
    use super::{clear_api_key, load_secret_status, read_api_key, set_api_key};
    use crate::config::AiProvider;
    use crate::error::CoreError;

    #[test]
    fn secret_store_masks_persists_restricts_mode_and_clears_keys() -> Result<(), CoreError> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("ai_secrets.json");

        let empty = load_secret_status(&path)?;
        assert!(!empty.gemini_configured);

        let saved = set_api_key(&path, AiProvider::GeminiFlashLite, "AIzaSyTestSecret9876")?;
        assert!(saved.gemini_configured);
        assert_eq!(saved.gemini_hint, "AIz•••9876");
        assert!(!saved.gemini_hint.contains("TestSecret"));
        assert_eq!(
            read_api_key(&path, AiProvider::GeminiFlashLite)?.as_deref(),
            Some("AIzaSyTestSecret9876")
        );

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            let mode = std::fs::metadata(&path)?.permissions().mode() & 0o777;
            assert_eq!(mode, 0o600);
        }

        let cleared = clear_api_key(&path, AiProvider::GeminiFlashLite)?;
        assert!(!cleared.gemini_configured);
        assert!(read_api_key(&path, AiProvider::GeminiFlashLite)?.is_none());
        Ok(())
    }
}
