use std::collections::BTreeMap;
use std::fs;
use std::hint;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::config::AiProvider;
use crate::error::CoreError;

const ENVELOPE_VERSION: u8 = 1;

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
#[serde(deny_unknown_fields)]
struct StoredSecrets {
    #[serde(default)]
    keys: BTreeMap<String, String>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct EncryptedEnvelope {
    version: u8,
    encoding: String,
    ciphertext: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(untagged)]
enum PersistedSecrets {
    Encrypted(EncryptedEnvelope),
    Plaintext(StoredSecrets),
}

trait SecretProtector {
    fn encoding(&self) -> Option<&'static str>;
    fn protect(&self, plaintext: &[u8]) -> Result<Vec<u8>, CoreError>;
    fn unprotect(&self, encoding: &str, ciphertext: &[u8]) -> Result<Vec<u8>, CoreError>;
}

struct OsSecretProtector;

#[cfg(windows)]
mod platform {
    use std::ptr;
    use std::slice;

    use windows::Win32::Foundation::{HLOCAL, LocalFree};
    use windows::Win32::Security::Cryptography::{
        CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData,
    };
    use windows::core::PCWSTR;

    use super::{OsSecretProtector, SecretProtector, scrub_bytes};
    use crate::error::CoreError;

    const DPAPI_ENCODING: &str = "dpapi";
    const DPAPI_ENTROPY: &[u8; 32] = b"dev.gomerinho.scio.ai-secrets.v1";

    struct LocalBlob(CRYPT_INTEGER_BLOB);

    impl LocalBlob {
        fn bytes(&self) -> &[u8] {
            if self.0.pbData.is_null() || self.0.cbData == 0 {
                return &[];
            }
            let len = usize::try_from(self.0.cbData).unwrap_or(0);
            unsafe { slice::from_raw_parts(self.0.pbData, len) }
        }
    }

    impl Drop for LocalBlob {
        fn drop(&mut self) {
            if !self.0.pbData.is_null() {
                if let Ok(len) = usize::try_from(self.0.cbData)
                    && len > 0
                {
                    unsafe {
                        ptr::write_bytes(self.0.pbData, 0, len);
                    }
                }
                let _ = unsafe { LocalFree(Some(HLOCAL(self.0.pbData.cast()))) };
                self.0.pbData = ptr::null_mut();
                self.0.cbData = 0;
            }
        }
    }

    fn make_blob(buf: &mut [u8], label: &str) -> Result<CRYPT_INTEGER_BLOB, CoreError> {
        let cb_data = u32::try_from(buf.len()).map_err(|_| CoreError::InvalidPayload {
            source_name: "ai_secret",
            reason: format!("{label} invalide pour DPAPI"),
        })?;
        Ok(CRYPT_INTEGER_BLOB {
            cbData: cb_data,
            pbData: buf.as_mut_ptr(),
        })
    }

    impl SecretProtector for OsSecretProtector {
        fn encoding(&self) -> Option<&'static str> {
            Some(DPAPI_ENCODING)
        }

        fn protect(&self, plaintext: &[u8]) -> Result<Vec<u8>, CoreError> {
            let mut input_buf = plaintext.to_vec();
            let input_blob = make_blob(&mut input_buf, "payload")?;
            let mut entropy_buf = *DPAPI_ENTROPY;
            let entropy_blob = make_blob(&mut entropy_buf, "entropie")?;
            let mut out = LocalBlob(CRYPT_INTEGER_BLOB::default());
            let res = unsafe {
                CryptProtectData(
                    &raw const input_blob,
                    PCWSTR::null(),
                    Some(&raw const entropy_blob),
                    None,
                    None,
                    CRYPTPROTECT_UI_FORBIDDEN,
                    &raw mut out.0,
                )
            };
            scrub_bytes(&mut input_buf);
            res.map_err(|err| CoreError::InvalidPayload {
                source_name: "ai_secret",
                reason: format!("chiffrement DPAPI échoué : {err}"),
            })?;
            Ok(out.bytes().to_vec())
        }

        fn unprotect(&self, encoding: &str, ciphertext: &[u8]) -> Result<Vec<u8>, CoreError> {
            if encoding != DPAPI_ENCODING {
                return Err(CoreError::InvalidPayload {
                    source_name: "ai_secret",
                    reason: format!("chiffrement non supporté : {encoding}"),
                });
            }
            if ciphertext.is_empty() {
                return Err(CoreError::InvalidPayload {
                    source_name: "ai_secret",
                    reason: String::from("payload DPAPI vide"),
                });
            }
            let mut input_buf = ciphertext.to_vec();
            let input_blob = make_blob(&mut input_buf, "payload")?;
            let mut entropy_buf = *DPAPI_ENTROPY;
            let entropy_blob = make_blob(&mut entropy_buf, "entropie")?;
            let mut out = LocalBlob(CRYPT_INTEGER_BLOB::default());
            unsafe {
                CryptUnprotectData(
                    &raw const input_blob,
                    None,
                    Some(&raw const entropy_blob),
                    None,
                    None,
                    CRYPTPROTECT_UI_FORBIDDEN,
                    &raw mut out.0,
                )
            }
            .map_err(|err| CoreError::InvalidPayload {
                source_name: "ai_secret",
                reason: format!("déchiffrement DPAPI échoué : {err}"),
            })?;
            Ok(out.bytes().to_vec())
        }
    }
}

#[cfg(not(windows))]
#[deny(unsafe_code)]
mod platform {
    use super::{OsSecretProtector, SecretProtector};
    use crate::error::CoreError;

    impl SecretProtector for OsSecretProtector {
        fn encoding(&self) -> Option<&'static str> {
            None
        }

        fn protect(&self, plaintext: &[u8]) -> Result<Vec<u8>, CoreError> {
            Ok(plaintext.to_vec())
        }

        fn unprotect(&self, encoding: &str, _ciphertext: &[u8]) -> Result<Vec<u8>, CoreError> {
            Err(CoreError::InvalidPayload {
                source_name: "ai_secret",
                reason: format!("chiffrement {encoding} indisponible sur cette plateforme"),
            })
        }
    }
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
    let store = load_store_with(path, &OsSecretProtector)?;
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
    let mut store = load_store_for_write(path, &OsSecretProtector)?;
    let _ = store.keys.insert(String::from(slot), trimmed.to_owned());
    save_store_with(path, &store, &OsSecretProtector)?;
    Ok(status_from_map(&store.keys))
}

pub fn clear_api_key(path: &Path, provider: AiProvider) -> Result<SecretStatus, CoreError> {
    let Some(slot) = provider_secret_key(provider) else {
        return load_secret_status(path);
    };
    let mut store = load_store_for_write(path, &OsSecretProtector)?;
    let _ = store.keys.remove(slot);
    save_store_with(path, &store, &OsSecretProtector)?;
    Ok(status_from_map(&store.keys))
}

pub fn read_api_key(path: &Path, provider: AiProvider) -> Result<Option<String>, CoreError> {
    let Some(slot) = provider_secret_key(provider) else {
        return Ok(None);
    };
    let store = load_store_with(path, &OsSecretProtector)?;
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

fn scrub_bytes(buf: &mut [u8]) {
    buf.fill(0);
    let _ = hint::black_box(buf);
}

fn load_store_for_write(
    path: &Path,
    protector: &dyn SecretProtector,
) -> Result<StoredSecrets, CoreError> {
    match load_store_with(path, protector) {
        Ok(store) => Ok(store),
        Err(CoreError::InvalidPayload { .. } | CoreError::Json(_)) => Ok(StoredSecrets::default()),
        Err(err) => Err(err),
    }
}

fn load_store_with(
    path: &Path,
    protector: &dyn SecretProtector,
) -> Result<StoredSecrets, CoreError> {
    if !path.exists() {
        return Ok(StoredSecrets::default());
    }
    let raw = fs::read_to_string(path)?;
    match serde_json::from_str::<PersistedSecrets>(&raw)? {
        PersistedSecrets::Encrypted(envelope) => {
            if envelope.version != ENVELOPE_VERSION {
                return Err(CoreError::InvalidPayload {
                    source_name: "ai_secret",
                    reason: format!("version de chiffrement inconnue : {}", envelope.version),
                });
            }
            let cipher = hex_decode(&envelope.ciphertext)?;
            let mut plain = protector.unprotect(&envelope.encoding, &cipher)?;
            let parsed = serde_json::from_slice(&plain);
            scrub_bytes(&mut plain);
            Ok(parsed?)
        }
        PersistedSecrets::Plaintext(store) => {
            if protector.encoding().is_some() {
                save_store_with(path, &store, protector)?;
            }
            Ok(store)
        }
    }
}

fn save_store_with(
    path: &Path,
    store: &StoredSecrets,
    protector: &dyn SecretProtector,
) -> Result<(), CoreError> {
    let payload = if let Some(encoding) = protector.encoding() {
        let mut plain = serde_json::to_vec(store)?;
        let cipher = protector.protect(&plain);
        scrub_bytes(&mut plain);
        let envelope = EncryptedEnvelope {
            version: ENVELOPE_VERSION,
            encoding: String::from(encoding),
            ciphertext: hex_encode(&cipher?),
        };
        serde_json::to_string(&envelope)?
    } else {
        serde_json::to_string(store)?
    };
    crate::write_atomic_restricted(path, &payload)
}

fn hex_encode(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &byte in bytes {
        out.push(char::from(DIGITS[usize::from(byte >> 4)]));
        out.push(char::from(DIGITS[usize::from(byte & 0x0f)]));
    }
    out
}

const fn hex_nibble(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

fn hex_decode(raw: &str) -> Result<Vec<u8>, CoreError> {
    let (pairs, remainder) = raw.as_bytes().as_chunks::<2>();
    if !remainder.is_empty() {
        return Err(CoreError::InvalidPayload {
            source_name: "ai_secret",
            reason: String::from("longueur hexadécimale invalide"),
        });
    }
    let mut out = Vec::with_capacity(pairs.len());
    for &[hi_raw, lo_raw] in pairs {
        let (Some(hi), Some(lo)) = (hex_nibble(hi_raw), hex_nibble(lo_raw)) else {
            return Err(CoreError::InvalidPayload {
                source_name: "ai_secret",
                reason: String::from("caractère hexadécimal invalide"),
            });
        };
        out.push((hi << 4) | lo);
    }
    Ok(out)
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
    use std::collections::BTreeMap;
    use std::fs;

    use super::{
        SecretProtector, StoredSecrets, clear_api_key, load_secret_status, load_store_with,
        read_api_key, save_store_with, set_api_key,
    };
    use crate::config::AiProvider;
    use crate::error::CoreError;

    struct XorTestProtector;

    impl SecretProtector for XorTestProtector {
        fn encoding(&self) -> Option<&'static str> {
            Some("test-xor")
        }

        fn protect(&self, plaintext: &[u8]) -> Result<Vec<u8>, CoreError> {
            Ok(plaintext.iter().map(|b| b ^ 0x5A).collect())
        }

        fn unprotect(&self, encoding: &str, ciphertext: &[u8]) -> Result<Vec<u8>, CoreError> {
            if encoding != "test-xor" {
                return Err(CoreError::InvalidPayload {
                    source_name: "ai_secret",
                    reason: format!("encodage inattendu : {encoding}"),
                });
            }
            Ok(ciphertext.iter().map(|b| b ^ 0x5A).collect())
        }
    }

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

        #[cfg(windows)]
        {
            let raw_disk = fs::read_to_string(&path)?;
            assert!(!raw_disk.contains("AIzaSyTestSecret9876"));
            assert!(raw_disk.contains(r#""encoding":"dpapi""#));
        }

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            let mode = fs::metadata(&path)?.permissions().mode() & 0o777;
            assert_eq!(mode, 0o600);
        }

        let cleared = clear_api_key(&path, AiProvider::GeminiFlashLite)?;
        assert!(!cleared.gemini_configured);
        assert!(read_api_key(&path, AiProvider::GeminiFlashLite)?.is_none());
        Ok(())
    }

    #[test]
    fn encrypted_envelope_migrates_legacy_plaintext_and_rejects_corrupted_payload()
    -> Result<(), CoreError> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("ai_secrets.json");

        fs::write(
            &path,
            r#"{"keys":{"geminiFlashLite":"AIzaLegacySecret4321"}}"#,
        )?;

        let loaded = load_store_with(&path, &XorTestProtector)?;
        assert_eq!(
            loaded.keys.get("geminiFlashLite").map(String::as_str),
            Some("AIzaLegacySecret4321")
        );

        let migrated_raw = fs::read_to_string(&path)?;
        assert!(!migrated_raw.contains("AIzaLegacySecret4321"));
        assert!(migrated_raw.contains(r#""encoding":"test-xor""#));

        let reloaded = load_store_with(&path, &XorTestProtector)?;
        assert_eq!(
            reloaded.keys.get("geminiFlashLite").map(String::as_str),
            Some("AIzaLegacySecret4321")
        );

        let mut next = StoredSecrets {
            keys: BTreeMap::from([(String::from("jev"), String::from("jev_live_token_99"))]),
        };
        save_store_with(&path, &next, &XorTestProtector)?;
        let raw_after_save = fs::read_to_string(&path)?;
        assert!(!raw_after_save.contains("jev_live_token_99"));
        next = load_store_with(&path, &XorTestProtector)?;
        assert_eq!(
            next.keys.get("jev").map(String::as_str),
            Some("jev_live_token_99")
        );

        fs::write(
            &path,
            r#"{"version":1,"encoding":"dpapi","ciphertext":"zzzz"}"#,
        )?;
        assert!(matches!(
            load_store_with(&path, &XorTestProtector),
            Err(CoreError::InvalidPayload { .. })
        ));

        fs::write(&path, r#"{"version":1,"encoding":"test-xor"}"#)?;
        assert!(matches!(
            load_store_with(&path, &XorTestProtector),
            Err(CoreError::Json(_))
        ));
        Ok(())
    }

    #[test]
    fn set_and_clear_recover_from_undecryptable_secret_file() -> Result<(), CoreError> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("ai_secrets.json");

        fs::write(
            &path,
            r#"{"version":1,"encoding":"dpapi","ciphertext":"deadbeef"}"#,
        )?;
        assert!(load_secret_status(&path).is_err());

        let saved = set_api_key(&path, AiProvider::GeminiFlashLite, "AIzaRecoveredKey1234")?;
        assert!(saved.gemini_configured);
        assert_eq!(saved.gemini_hint, "AIz•••1234");
        assert_eq!(
            read_api_key(&path, AiProvider::GeminiFlashLite)?.as_deref(),
            Some("AIzaRecoveredKey1234")
        );

        fs::write(&path, "{not-valid-json")?;
        let cleared = clear_api_key(&path, AiProvider::GeminiFlashLite)?;
        assert!(!cleared.gemini_configured);
        assert!(read_api_key(&path, AiProvider::GeminiFlashLite)?.is_none());
        Ok(())
    }

    #[cfg(windows)]
    #[test]
    fn windows_dpapi_migrates_legacy_plaintext_file() -> Result<(), CoreError> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("ai_secrets.json");
        fs::write(
            &path,
            r#"{"keys":{"openAiCompatible":"gsk_legacy_plain_7788"}}"#,
        )?;

        let status = load_secret_status(&path)?;
        assert!(status.open_ai_configured);
        assert_eq!(status.open_ai_hint, "gsk•••7788");

        let disk = fs::read_to_string(&path)?;
        assert!(!disk.contains("gsk_legacy_plain_7788"));
        assert!(disk.contains(r#""encoding":"dpapi""#));
        assert_eq!(
            read_api_key(&path, AiProvider::OpenAiCompatible)?.as_deref(),
            Some("gsk_legacy_plain_7788")
        );
        Ok(())
    }
}
