use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use crate::error::CoreError;
use crate::http::ReqwestHttpClient;
use crate::write_atomic_bytes;

const MAX_PATH_LEN: usize = 256;
const MAX_SEGMENTS: usize = 16;
const MAX_ICON_BYTES: usize = 2 * 1024 * 1024;
const REFRESH_AFTER: Duration = Duration::from_hours(720);
const PRUNE_AFTER: Duration = Duration::from_hours(1440);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IconMime {
    Png,
    Jpeg,
}

impl IconMime {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Png => "image/png",
            Self::Jpeg => "image/jpeg",
        }
    }

    fn of_bytes(bytes: &[u8]) -> Option<Self> {
        if bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
            Some(Self::Png)
        } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
            Some(Self::Jpeg)
        } else {
            None
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IconTarget {
    pub url: String,
    pub file: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IconImage {
    pub bytes: Vec<u8>,
    pub mime: IconMime,
}

#[derive(Debug, Clone)]
pub struct IconCache {
    dir: PathBuf,
}

fn valid_segment(segment: &str) -> bool {
    !segment.is_empty()
        && segment != "."
        && segment != ".."
        && segment
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}

fn valid_extension(last: &str) -> bool {
    last.rsplit_once('.')
        .is_some_and(|(_, ext)| ext.eq_ignore_ascii_case("png") || ext.eq_ignore_ascii_case("jpg"))
}

fn age_of(path: &Path) -> Option<Duration> {
    fs::metadata(path)
        .and_then(|meta| meta.modified())
        .ok()
        .and_then(|modified| SystemTime::now().duration_since(modified).ok())
}

impl IconCache {
    #[must_use]
    pub const fn new(dir: PathBuf) -> Self {
        Self { dir }
    }

    #[must_use]
    pub fn target(&self, request_path: &str) -> Option<IconTarget> {
        if request_path.len() > MAX_PATH_LEN {
            return None;
        }
        let (origin, rest) = request_path.strip_prefix('/')?.split_once('/')?;
        let base = match origin {
            "ddragon" => "https://ddragon.leagueoflegends.com/cdn",
            "cdragon" => "https://raw.communitydragon.org/latest",
            _ => return None,
        };
        let segments: Vec<&str> = rest.split('/').collect();
        let last = segments.last()?;
        if segments.len() > MAX_SEGMENTS
            || !segments.iter().all(|s| valid_segment(s))
            || !valid_extension(last)
        {
            return None;
        }
        let mut file = self.dir.join(origin);
        file.extend(&segments);
        Some(IconTarget {
            url: format!("{base}/{rest}"),
            file,
        })
    }

    #[must_use]
    pub fn read_cached(&self, target: &IconTarget) -> Option<IconImage> {
        let bytes = fs::read(&target.file).ok()?;
        let mime = IconMime::of_bytes(&bytes)?;
        Some(IconImage { bytes, mime })
    }

    #[must_use]
    pub fn is_stale(target: &IconTarget) -> bool {
        age_of(&target.file).is_none_or(|age| age >= REFRESH_AFTER)
    }

    pub fn store(&self, target: &IconTarget, bytes: Vec<u8>) -> Result<IconImage, CoreError> {
        let invalid = |reason: &str| CoreError::InvalidPayload {
            source_name: "icône",
            reason: reason.to_owned(),
        };
        if bytes.len() > MAX_ICON_BYTES {
            return Err(invalid("taille excessive"));
        }
        let mime = IconMime::of_bytes(&bytes).ok_or_else(|| invalid("format non reconnu"))?;
        write_atomic_bytes(&target.file, &bytes)?;
        Ok(IconImage { bytes, mime })
    }

    pub async fn load(&self, http: &ReqwestHttpClient, target: &IconTarget) -> Option<IconImage> {
        let cached = self.read_cached(target);
        if cached.is_some() && !Self::is_stale(target) {
            return cached;
        }
        let fetched = http
            .get_bytes(&target.url)
            .await
            .ok()
            .and_then(|bytes| self.store(target, bytes).ok());
        fetched.or(cached)
    }

    pub fn prune(&self) {
        prune_dir(&self.dir);
    }
}

fn prune_dir(dir: &Path) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for path in entries.filter_map(|entry| entry.ok().map(|e| e.path())) {
        if path.is_dir() {
            prune_dir(&path);
        } else if age_of(&path).is_some_and(|age| age >= PRUNE_AFTER) {
            let _ = fs::remove_file(&path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    const PNG: [u8; 12] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 0];

    fn cache() -> Result<(tempfile::TempDir, IconCache), std::io::Error> {
        let dir = tempfile::tempdir()?;
        let cache = IconCache::new(dir.path().to_path_buf());
        Ok((dir, cache))
    }

    fn target(cache: &IconCache, path: &str) -> Result<IconTarget, String> {
        cache
            .target(path)
            .ok_or_else(|| format!("chemin refusé : {path}"))
    }

    fn set_age(path: &Path, age: Duration) -> std::io::Result<()> {
        let file = fs::File::options().write(true).open(path)?;
        file.set_modified(SystemTime::now() - age)
    }

    #[test]
    fn maps_known_origins() -> TestResult {
        let (_dir, cache) = cache()?;
        let ddragon = target(&cache, "/ddragon/16.23.1/img/item/3089.png")?;
        assert_eq!(
            ddragon.url,
            "https://ddragon.leagueoflegends.com/cdn/16.23.1/img/item/3089.png"
        );
        let cdragon = target(&cache, "/cdragon/plugins/a/b.JPG")?;
        assert_eq!(
            cdragon.url,
            "https://raw.communitydragon.org/latest/plugins/a/b.JPG"
        );
        Ok(())
    }

    #[test]
    fn refuses_hostile_paths() -> TestResult {
        let (_dir, cache) = cache()?;
        for path in [
            "/ddragon/../etc/passwd.png",
            "/ddragon/a/./b.png",
            "/ddragon/a//b.png",
            "/ddragon/%2e%2e/b.png",
            "/ddragon/a%2fb.png",
            "/ddragon/a\\b.png",
            "/ddragon/https:/evil.com/b.png",
            "/ddragon/a/b.svg",
            "/ddragon/a/b",
            "/ddragon/",
            "/other/a.png",
            "ddragon/a.png",
            "/ddragon/a?x=1.png",
        ] {
            assert!(cache.target(path).is_none(), "{path}");
        }
        let long = format!("/ddragon/{}.png", "a".repeat(300));
        assert!(cache.target(&long).is_none());
        Ok(())
    }

    #[test]
    fn store_checks_magic_and_size() -> TestResult {
        let (_dir, cache) = cache()?;
        let icon = target(&cache, "/ddragon/a/b.png")?;
        assert!(cache.store(&icon, b"<html>".to_vec()).is_err());
        assert!(cache.store(&icon, vec![0xFF; MAX_ICON_BYTES + 1]).is_err());
        let image = cache.store(&icon, PNG.to_vec())?;
        assert_eq!(image.mime, IconMime::Png);
        assert_eq!(cache.read_cached(&icon), Some(image));
        Ok(())
    }

    #[test]
    fn staleness_follows_file_age() -> TestResult {
        let (_dir, cache) = cache()?;
        let icon = target(&cache, "/ddragon/a/b.png")?;
        assert!(IconCache::is_stale(&icon));
        let _ = cache.store(&icon, PNG.to_vec())?;
        assert!(!IconCache::is_stale(&icon));
        set_age(&icon.file, REFRESH_AFTER + Duration::from_secs(60))?;
        assert!(IconCache::is_stale(&icon));
        assert!(cache.read_cached(&icon).is_some());
        Ok(())
    }

    #[test]
    fn prune_removes_only_old_files() -> TestResult {
        let (_dir, cache) = cache()?;
        let old = target(&cache, "/ddragon/a/old.png")?;
        let recent = target(&cache, "/ddragon/a/new.png")?;
        let _ = cache.store(&old, PNG.to_vec())?;
        let _ = cache.store(&recent, PNG.to_vec())?;
        set_age(&old.file, PRUNE_AFTER + Duration::from_secs(60))?;
        cache.prune();
        assert!(!old.file.exists());
        assert!(recent.file.exists());
        Ok(())
    }
}
