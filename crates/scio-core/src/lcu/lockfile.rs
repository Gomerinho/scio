use std::ffi::{OsStr, OsString};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

const INSTALL_DIR_CACHE_TTL: Duration = Duration::from_secs(60);

struct InstallDirCache {
    program_data: OsString,
    checked_at: Instant,
    dir: Option<PathBuf>,
}

static INSTALL_DIR_CACHE: Mutex<Option<InstallDirCache>> = Mutex::new(None);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lockfile {
    pub process: String,
    pub pid: u32,
    pub port: u16,
    pub password: String,
    pub protocol: String,
}

impl Lockfile {
    #[must_use]
    pub fn parse(raw: &str) -> Option<Self> {
        let mut parts = raw.trim().split(':');
        let process = parts.next()?.trim();
        let pid = parts.next()?.trim().parse::<u32>().ok()?;
        let port = parts.next()?.trim().parse::<u16>().ok()?;
        let password = parts.next()?.trim();
        let protocol = parts.next()?.trim().to_ascii_lowercase();
        if parts.next().is_some()
            || process.is_empty()
            || port == 0
            || password.is_empty()
            || !matches!(protocol.as_str(), "https" | "http")
        {
            return None;
        }
        Some(Self {
            process: process.to_owned(),
            pid,
            port,
            password: password.to_owned(),
            protocol,
        })
    }

    #[must_use]
    pub fn base_url(&self) -> String {
        format!("{}://127.0.0.1:{}", self.protocol, self.port)
    }
}

#[must_use]
pub fn read_lockfile(path: &Path) -> Option<Lockfile> {
    let raw = fs::read_to_string(path).ok()?;
    Lockfile::parse(&raw)
}

#[must_use]
pub fn discover_lockfile(override_path: Option<&Path>) -> Option<(PathBuf, Lockfile)> {
    for candidate in candidate_lockfile_paths(override_path) {
        if let Some(lockfile) = read_lockfile(&candidate) {
            return Some((candidate, lockfile));
        }
    }
    None
}

#[must_use]
pub fn extract_install_path_from_yaml(raw: &str) -> Option<PathBuf> {
    for line in raw.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("product_install_full_path:") {
            let value = rest.trim().trim_matches(['\x22', '\x27']).trim();
            if !value.is_empty() {
                return Some(PathBuf::from(value));
            }
        }
    }
    None
}

fn candidate_lockfile_paths(override_path: Option<&Path>) -> Vec<PathBuf> {
    let mut paths = Vec::new();
    if let Some(path) = override_path.filter(|p| !p.as_os_str().is_empty()) {
        paths.push(path.to_path_buf());
    }
    if let Ok(env_path) = std::env::var("SCIO_LCU_LOCKFILE")
        && !env_path.trim().is_empty()
    {
        paths.push(PathBuf::from(env_path.trim()));
    }
    if let Some(install_dir) = riot_product_install_dir() {
        paths.push(install_dir.join("lockfile"));
    }
    for root in [
        r"C:\Riot Games\League of Legends\lockfile",
        r"D:\Riot Games\League of Legends\lockfile",
        r"E:\Riot Games\League of Legends\lockfile",
    ] {
        paths.push(PathBuf::from(root));
    }
    paths
}

fn riot_product_install_dir() -> Option<PathBuf> {
    let program_data =
        std::env::var_os("ProgramData").or_else(|| std::env::var_os("PROGRAMDATA"))?;
    riot_product_install_dir_for(&INSTALL_DIR_CACHE, &program_data)
}

fn riot_product_install_dir_for(
    cache: &Mutex<Option<InstallDirCache>>,
    program_data: &OsStr,
) -> Option<PathBuf> {
    if let Ok(guard) = cache.lock()
        && let Some(cached) = guard.as_ref()
        && cached.program_data == program_data
        && cached.checked_at.elapsed() < INSTALL_DIR_CACHE_TTL
    {
        return cached.dir.clone();
    }
    let settings_path = PathBuf::from(program_data)
        .join("Riot Games")
        .join("Metadata")
        .join("league_of_legends.live")
        .join("league_of_legends.live.product_settings.yaml");
    let dir = fs::read_to_string(settings_path)
        .ok()
        .and_then(|raw| extract_install_path_from_yaml(&raw));
    if let Ok(mut guard) = cache.lock() {
        *guard = Some(InstallDirCache {
            program_data: program_data.to_os_string(),
            checked_at: Instant::now(),
            dir: dir.clone(),
        });
    }
    dir
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::{
        Lockfile, discover_lockfile, extract_install_path_from_yaml, riot_product_install_dir_for,
    };
    use crate::error::CoreError;

    #[test]
    fn lockfile_parses_valid_and_rejects_malformed() {
        let parsed = Lockfile::parse("LeagueClient:12345:54321:secret_token:https\n");
        assert_eq!(
            parsed,
            Some(Lockfile {
                process: String::from("LeagueClient"),
                pid: 12345,
                port: 54321,
                password: String::from("secret_token"),
                protocol: String::from("https"),
            })
        );
        assert_eq!(
            parsed.as_ref().map(Lockfile::base_url).as_deref(),
            Some("https://127.0.0.1:54321")
        );

        assert!(Lockfile::parse("LeagueClient:12345:0:pass:https").is_none());
        assert!(Lockfile::parse("LeagueClient:12345:54321::https").is_none());
        assert!(Lockfile::parse("LeagueClient:12345:54321:pass:ftp").is_none());
        assert!(Lockfile::parse("incomplete:123").is_none());
    }

    #[test]
    fn yaml_install_path_and_override_discovery_work() -> Result<(), CoreError> {
        let yaml = "locale_data:\n  default_locale: fr_FR\nproduct_install_full_path: \"F:/Games/League of Legends\"\n";
        let extracted = extract_install_path_from_yaml(yaml);
        assert_eq!(
            extracted.as_ref().and_then(|p| p.to_str()),
            Some("F:/Games/League of Legends")
        );

        let dir = tempfile::tempdir()?;
        let path = dir.path().join("lockfile");
        std::fs::write(&path, "LeagueClient:42:60123:pass123:https")?;
        let found = discover_lockfile(Some(&path));
        assert!(found.is_some_and(|(p, lf)| p == path && lf.port == 60123));
        Ok(())
    }

    #[test]
    fn install_dir_cache_reuses_and_invalidates_on_program_data_change() -> Result<(), CoreError> {
        let write_settings = |root: &std::path::Path, install: &str| -> Result<(), CoreError> {
            let meta = root
                .join("Riot Games")
                .join("Metadata")
                .join("league_of_legends.live");
            std::fs::create_dir_all(&meta)?;
            std::fs::write(
                meta.join("league_of_legends.live.product_settings.yaml"),
                format!("product_install_full_path: \"{install}\"\n"),
            )?;
            Ok(())
        };

        let cache = Mutex::new(None);
        let dir_a = tempfile::tempdir()?;
        let dir_b = tempfile::tempdir()?;
        write_settings(dir_a.path(), "C:/Games/LoL-A")?;
        write_settings(dir_b.path(), "D:/Games/LoL-B")?;

        let first = riot_product_install_dir_for(&cache, dir_a.path().as_os_str());
        assert_eq!(
            first.as_deref().and_then(|p| p.to_str()),
            Some("C:/Games/LoL-A")
        );

        write_settings(dir_a.path(), "C:/Games/LoL-Changed")?;
        let cached = riot_product_install_dir_for(&cache, dir_a.path().as_os_str());
        assert_eq!(
            cached.as_deref().and_then(|p| p.to_str()),
            Some("C:/Games/LoL-A")
        );

        let second = riot_product_install_dir_for(&cache, dir_b.path().as_os_str());
        assert_eq!(
            second.as_deref().and_then(|p| p.to_str()),
            Some("D:/Games/LoL-B")
        );
        Ok(())
    }
}
