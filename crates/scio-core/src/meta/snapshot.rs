use std::collections::BTreeMap;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use flate2::Compression;
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use serde::{Deserialize, Serialize};

use crate::config::EloBracket;
use crate::data::patches_same_cycle;
use crate::error::CoreError;
use crate::http::HttpClient;
use crate::is_file_fresh;
use crate::meta::health::{HealthLog, HealthStatus};
use crate::meta::types::{
    ChampionMatchups, LaneRole, META_CACHE_SCHEMA_VERSION, MetaBuildData, MetaQuery, WinRateStat,
    elo_tier_slug,
};

pub const SNAPSHOT_URL: &str =
    "https://github.com/Gomerinho/scio/releases/download/meta-snapshot/meta-snapshot.json.gz";
pub const SNAPSHOT_SCHEMA_VERSION: u8 = META_CACHE_SCHEMA_VERSION;
pub const SNAPSHOT_MAX_AGE: Duration = Duration::from_hours(72);

const SNAPSHOT_CACHE_FILENAME: &str = "meta-snapshot.json.gz";
const SNAPSHOT_RETRY_COOLDOWN: Duration = Duration::from_mins(5);
const IN_FLIGHT_POLL_INTERVAL: Duration = Duration::from_millis(20);
const FOREGROUND_WAIT: Duration = if cfg!(test) {
    Duration::from_millis(500)
} else {
    Duration::from_secs(10)
};
const MAX_SNAPSHOT_UNCOMPRESSED_BYTES: u64 = 256 * 1024 * 1024;
const GZIP_MAGIC: [u8; 2] = [0x1f, 0x8b];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MetaSnapshot {
    pub schema_version: u8,
    pub patch: String,
    pub generated_at: u64,
    #[serde(default)]
    pub entries: BTreeMap<String, MetaBuildData>,
    #[serde(default)]
    pub matchups: BTreeMap<String, ChampionMatchups>,
    #[serde(default)]
    pub aram_win_rates: BTreeMap<u32, WinRateStat>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SnapshotCoverage {
    pub rift_champions: usize,
    pub aram_champions: usize,
    pub opgg_rift_champions: usize,
    pub opgg_aram_champions: usize,
    pub lolalytics_rift_champions: usize,
    pub lolalytics_aram_champions: usize,
    pub mayhem_champions: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SnapshotRejection {
    SchemaMismatch { found: u8, expected: u8 },
    PatchMismatch { found: String, expected: String },
    Expired { age_secs: u64 },
}

impl SnapshotRejection {
    const fn status(&self) -> HealthStatus {
        match self {
            Self::SchemaMismatch { .. } => HealthStatus::Broken,
            Self::PatchMismatch { .. } | Self::Expired { .. } => HealthStatus::Network,
        }
    }

    fn detail(&self) -> String {
        match self {
            Self::SchemaMismatch { found, expected } => {
                format!("schéma v{found} incompatible (attendu v{expected})")
            }
            Self::PatchMismatch { found, expected } => {
                format!("patch {found} différent de {expected}")
            }
            Self::Expired { age_secs } => {
                format!("snapshot périmé ({} h)", age_secs / 3_600)
            }
        }
    }
}

#[must_use]
pub fn snapshot_key(champion_id: u32, role: LaneRole, elo: EloBracket) -> String {
    let tier = if role.is_aram_like() {
        "all"
    } else {
        elo_tier_slug(elo)
    };
    format!("{champion_id}:{}:{tier}", role.cache_slug())
}

#[must_use]
pub fn has_meaningful_build(data: &MetaBuildData) -> bool {
    !data.core_items.is_empty() || !data.slot_priors.is_empty()
}

pub fn encode_gzip(snapshot: &MetaSnapshot) -> Result<Vec<u8>, CoreError> {
    let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
    serde_json::to_writer(&mut encoder, snapshot)?;
    encoder.flush()?;
    Ok(encoder.finish()?)
}

pub fn write_snapshot_file(path: &Path, snapshot: &MetaSnapshot) -> Result<usize, CoreError> {
    let gz = encode_gzip(snapshot)?;
    let _ = decode_snapshot(&gz)?;
    crate::write_atomic_bytes(path, &gz)?;
    Ok(gz.len())
}

pub fn decode_snapshot(bytes: &[u8]) -> Result<MetaSnapshot, CoreError> {
    decode_within(bytes, MAX_SNAPSHOT_UNCOMPRESSED_BYTES)
}

fn decode_within(bytes: &[u8], max_bytes: u64) -> Result<MetaSnapshot, CoreError> {
    let invalid = |reason: String| CoreError::InvalidPayload {
        source_name: "Snapshot",
        reason,
    };
    if !bytes.starts_with(&GZIP_MAGIC) {
        return serde_json::from_slice(bytes).map_err(|err| invalid(err.to_string()));
    }
    let size_hint = bytes
        .last_chunk::<4>()
        .map_or(0, |tail| u64::from(u32::from_le_bytes(*tail)))
        .min(max_bytes);
    let mut json = Vec::with_capacity(usize::try_from(size_hint).unwrap_or(0));
    let read = GzDecoder::new(bytes)
        .take(max_bytes + 1)
        .read_to_end(&mut json)
        .map_err(|err| invalid(err.to_string()))?;
    if read as u64 > max_bytes {
        return Err(invalid(String::from(
            "snapshot décompressé trop volumineux",
        )));
    }
    serde_json::from_slice(&json).map_err(|err| invalid(err.to_string()))
}

fn require_coverage(label: &str, found: usize, total: usize, min: usize) -> Result<(), CoreError> {
    if found < min {
        return Err(CoreError::InvalidPayload {
            source_name: "Snapshot",
            reason: format!("{label} incomplet : {found}/{total} (min {min})"),
        });
    }
    Ok(())
}

pub fn validate_snapshot(
    snapshot: &MetaSnapshot,
    coverage: SnapshotCoverage,
    total_champions: usize,
    require_mayhem: bool,
) -> Result<(), CoreError> {
    let invalid = |reason: String| CoreError::InvalidPayload {
        source_name: "Snapshot",
        reason,
    };
    if snapshot.schema_version != SNAPSHOT_SCHEMA_VERSION {
        return Err(invalid(format!(
            "schéma v{} invalide (attendu v{SNAPSHOT_SCHEMA_VERSION})",
            snapshot.schema_version
        )));
    }
    if snapshot.patch.trim().is_empty() || snapshot.entries.is_empty() {
        return Err(invalid(String::from("patch ou entrées vides")));
    }
    let min = (total_champions.saturating_mul(4) / 5).max(1);
    require_coverage(
        "couverture Faille",
        coverage.rift_champions,
        total_champions,
        min,
    )?;
    require_coverage(
        "couverture ARAM",
        coverage.aram_champions,
        total_champions,
        min,
    )?;
    require_coverage(
        "OP.GG Faille",
        coverage.opgg_rift_champions,
        total_champions,
        min,
    )?;
    require_coverage(
        "OP.GG ARAM",
        coverage.opgg_aram_champions,
        total_champions,
        min,
    )?;
    require_coverage(
        "Lolalytics Faille",
        coverage.lolalytics_rift_champions,
        total_champions,
        min,
    )?;
    require_coverage(
        "Lolalytics ARAM",
        coverage.lolalytics_aram_champions,
        total_champions,
        min,
    )?;
    if snapshot.aram_win_rates.is_empty() {
        return Err(invalid(String::from("winrates ARAM OP.GG vides")));
    }
    if require_mayhem && coverage.mayhem_champions == 0 {
        return Err(invalid(String::from("provider OP.GG Mayhem vide")));
    }
    Ok(())
}

impl MetaSnapshot {
    pub fn check_usability(
        &self,
        client_patch: &str,
        now_secs: u64,
    ) -> Result<(), SnapshotRejection> {
        if self.schema_version != SNAPSHOT_SCHEMA_VERSION {
            return Err(SnapshotRejection::SchemaMismatch {
                found: self.schema_version,
                expected: SNAPSHOT_SCHEMA_VERSION,
            });
        }
        if !patches_same_cycle(&self.patch, client_patch) {
            return Err(SnapshotRejection::PatchMismatch {
                found: self.patch.clone(),
                expected: client_patch.to_owned(),
            });
        }
        let age_secs = now_secs.saturating_sub(self.generated_at);
        if age_secs > SNAPSHOT_MAX_AGE.as_secs() {
            return Err(SnapshotRejection::Expired { age_secs });
        }
        Ok(())
    }

    #[must_use]
    pub fn is_usable_for(&self, client_patch: &str, now_secs: u64) -> bool {
        self.check_usability(client_patch, now_secs).is_ok()
    }

    #[must_use]
    pub fn lookup(&self, query: &MetaQuery) -> Option<MetaBuildData> {
        let key = snapshot_key(query.champion_id, query.role, query.elo);
        let mut data = self.entries.get(&key)?.clone();
        data.patch.clone_from(&query.patch);
        data.elo = query.elo;
        data.opponent_id = query.opponent_id;
        Some(data)
    }

    #[must_use]
    pub fn lookup_matchups(
        &self,
        champion_id: u32,
        role: LaneRole,
        elo: EloBracket,
    ) -> Option<ChampionMatchups> {
        let key = snapshot_key(champion_id, role, elo);
        self.matchups.get(&key).cloned()
    }
}

#[derive(Debug, Default)]
struct SnapshotState {
    loaded: Option<(Arc<MetaSnapshot>, Instant)>,
    last_failure: Option<(String, Instant)>,
    refresh_started: Option<Instant>,
}

struct RefreshGuard(Arc<Mutex<SnapshotState>>);

impl Drop for RefreshGuard {
    fn drop(&mut self) {
        if let Ok(mut guard) = self.0.lock() {
            guard.refresh_started = None;
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) struct SnapshotStore {
    cache_path: PathBuf,
    url: String,
    http: Arc<dyn HttpClient>,
    state: Arc<Mutex<SnapshotState>>,
    rejected_disk: Arc<Mutex<Option<(String, SystemTime)>>>,
}

impl SnapshotStore {
    pub(crate) fn new(cache_dir: &Path, http: Arc<dyn HttpClient>) -> Self {
        Self {
            cache_path: cache_dir.join(SNAPSHOT_CACHE_FILENAME),
            url: String::from(SNAPSHOT_URL),
            http,
            state: Arc::new(Mutex::new(SnapshotState::default())),
            rejected_disk: Arc::default(),
        }
    }

    pub(crate) fn set_http(&mut self, http: Arc<dyn HttpClient>) {
        self.http = http;
    }

    pub(crate) fn loaded(&self) -> Option<Arc<MetaSnapshot>> {
        let now = unix_now_secs();
        let (snap, _) = self.state.lock().ok()?.loaded.clone()?;
        let age = now.saturating_sub(snap.generated_at);
        (age <= SNAPSHOT_MAX_AGE.as_secs()).then_some(snap)
    }

    pub(crate) async fn get_for_patch(
        &self,
        patch: &str,
        cache_ttl: Duration,
        health: &HealthLog,
    ) -> Option<Arc<MetaSnapshot>> {
        self.preload(patch, cache_ttl, health).await;
        if let Some((snap, stale)) = self.memory(patch, cache_ttl, health) {
            if stale {
                let _ = self.start_refresh(patch, cache_ttl, health);
            }
            return Some(snap);
        }
        let asked = Instant::now();
        for _ in 0..2 {
            if !self.start_refresh(patch, cache_ttl, health) {
                return None;
            }
            while asked.elapsed() < FOREGROUND_WAIT
                && self
                    .refresh_started()
                    .is_some_and(|at| at.elapsed() < FOREGROUND_WAIT)
            {
                tokio::time::sleep(IN_FLIGHT_POLL_INTERVAL).await;
            }
            if let Some((snap, _)) = self.memory(patch, cache_ttl, health) {
                return Some(snap);
            }
        }
        None
    }

    async fn preload(&self, patch: &str, cache_ttl: Duration, health: &HealthLog) {
        if self.memory(patch, cache_ttl, health).is_some() {
            return;
        }
        let (store, patch, health) = (self.clone(), patch.to_owned(), health.clone());
        let _ =
            tokio::task::spawn_blocking(move || store.load_disk(&patch, cache_ttl, &health)).await;
    }

    fn load_disk(&self, patch: &str, cache_ttl: Duration, health: &HealthLog) {
        let Ok(mut rejected) = self.rejected_disk.lock() else {
            return;
        };
        if self.memory(patch, cache_ttl, health).is_some() {
            return;
        }
        let Ok(modified) = fs::metadata(&self.cache_path).and_then(|meta| meta.modified()) else {
            return;
        };
        if rejected
            .as_ref()
            .is_some_and(|(known, at)| known == patch && *at == modified)
        {
            return;
        }
        let Ok(bytes) = fs::read(&self.cache_path) else {
            return;
        };
        let snap = decode_snapshot(&bytes)
            .ok()
            .filter(|snap| snap.is_usable_for(patch, unix_now_secs()));
        drop(bytes);
        let Some(snap) = snap else {
            *rejected = Some((patch.to_owned(), modified));
            return;
        };
        let fresh = is_file_fresh(&self.cache_path, cache_ttl);
        let ttl = if fresh { cache_ttl } else { Duration::ZERO };
        self.activate_loaded(Arc::new(snap), ttl, health, fresh);
    }

    fn memory(
        &self,
        patch: &str,
        ttl: Duration,
        health: &HealthLog,
    ) -> Option<(Arc<MetaSnapshot>, bool)> {
        let (snap, fresh_until) = self.state.lock().ok()?.loaded.clone()?;
        if !snap.is_usable_for(patch, unix_now_secs()) {
            self.clear_loaded(health);
            return None;
        }
        Some((snap, ttl.is_zero() || Instant::now() >= fresh_until))
    }

    fn refresh_started(&self) -> Option<Instant> {
        self.state.lock().ok()?.refresh_started
    }

    fn start_refresh(&self, patch: &str, cache_ttl: Duration, health: &HealthLog) -> bool {
        let Ok(mut guard) = self.state.lock() else {
            return false;
        };
        if guard.refresh_started.is_some() {
            return true;
        }
        if !cache_ttl.is_zero()
            && guard.last_failure.as_ref().is_some_and(|(failed, at)| {
                failed == patch && at.elapsed() < SNAPSHOT_RETRY_COOLDOWN
            })
        {
            return false;
        }
        guard.refresh_started = Some(Instant::now());
        drop(guard);
        let running = RefreshGuard(Arc::clone(&self.state));
        let (store, patch, health) = (self.clone(), patch.to_owned(), health.clone());
        drop(tokio::spawn(async move {
            let _running = running;
            if !store.fetch_remote(&patch, cache_ttl, &health).await {
                store.record_failure(patch);
            }
        }));
        true
    }

    fn record_failure(&self, patch: String) {
        if let Ok(mut guard) = self.state.lock() {
            guard.last_failure = Some((patch, Instant::now()));
        }
    }

    fn activate_loaded(
        &self,
        snap: Arc<MetaSnapshot>,
        ttl: Duration,
        health: &HealthLog,
        mark_ok: bool,
    ) {
        if mark_ok {
            health.record_status("Snapshot", HealthStatus::Ok, String::new());
        }
        health.record_snapshot_meta(snap.patch.clone(), snap.generated_at);
        if let Ok(mut guard) = self.state.lock() {
            guard.loaded = Some((snap, Instant::now() + ttl));
            if mark_ok {
                guard.last_failure = None;
            }
        }
    }

    fn clear_loaded(&self, health: &HealthLog) {
        health.clear_snapshot_meta();
        if let Ok(mut guard) = self.state.lock() {
            guard.loaded = None;
        }
    }

    async fn fetch_remote(&self, patch: &str, cache_ttl: Duration, health: &HealthLog) -> bool {
        let bytes = match self.http.get_bytes(&self.url).await {
            Ok(bytes) => bytes,
            Err(err) => {
                health.record::<()>("Snapshot", &Err(err));
                return false;
            }
        };
        let (store, patch, health) = (self.clone(), patch.to_owned(), health.clone());
        tokio::task::spawn_blocking(move || {
            let snap = match decode_snapshot(&bytes) {
                Ok(snap) => snap,
                Err(err) => {
                    health.record::<()>("Snapshot", &Err(err));
                    return false;
                }
            };
            if let Err(rejection) = snap.check_usability(&patch, unix_now_secs()) {
                health.record_status("Snapshot", rejection.status(), rejection.detail());
                return false;
            }
            let _ = crate::write_atomic_bytes(&store.cache_path, &bytes);
            store.activate_loaded(Arc::new(snap), cache_ttl, &health, true);
            true
        })
        .await
        .unwrap_or(false)
    }
}

#[must_use]
pub fn unix_now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs())
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::path::Path;
    use std::sync::Arc;
    use std::time::{Duration, Instant, SystemTime};

    use super::{
        FOREGROUND_WAIT, MetaSnapshot, SNAPSHOT_CACHE_FILENAME, SNAPSHOT_MAX_AGE,
        SNAPSHOT_SCHEMA_VERSION, SNAPSHOT_URL, SnapshotCoverage, SnapshotRejection, SnapshotStore,
        decode_snapshot, decode_within, encode_gzip, snapshot_key, unix_now_secs,
        validate_snapshot,
    };
    use crate::config::EloBracket;
    use crate::error::CoreError;
    use crate::http::StubHttp;
    use crate::meta::health::HealthLog;
    use crate::meta::types::{LaneRole, MetaBuildData, MetaQuery, MetaSource, WinRateStat};

    fn sample_snapshot(generated_at: u64) -> MetaSnapshot {
        let mk = |role: LaneRole, elo: EloBracket| {
            let mut d = MetaBuildData::empty_for(&MetaQuery {
                patch: String::from("16.23.1"),
                champion_id: 103,
                champion_key: String::from("Ahri"),
                role,
                elo,
                opponent_id: None,
            });
            d.source = MetaSource::Composite;
            d.core_items = vec![3118, 4645, 3157];
            d
        };
        MetaSnapshot {
            schema_version: SNAPSHOT_SCHEMA_VERSION,
            patch: String::from("16.23.1"),
            generated_at,
            entries: BTreeMap::from([
                (
                    snapshot_key(103, LaneRole::Mid, EloBracket::EmeraldPlus),
                    mk(LaneRole::Mid, EloBracket::EmeraldPlus),
                ),
                (
                    snapshot_key(103, LaneRole::AramMayhem, EloBracket::EmeraldPlus),
                    mk(LaneRole::AramMayhem, EloBracket::AllRanks),
                ),
            ]),
            matchups: BTreeMap::new(),
            aram_win_rates: BTreeMap::from([(
                103,
                WinRateStat {
                    win_rate: 0.51,
                    games: 1000,
                },
            )]),
        }
    }

    #[test]
    fn snapshot_roundtrip_and_usability_checks_work() -> Result<(), CoreError> {
        let now = 1_800_000_000;
        let mut snap = sample_snapshot(now - 60);
        let gz = encode_gzip(&snap)?;
        assert_eq!(
            (&gz[..2], decode_snapshot(&gz)?),
            (&[0x1f, 0x8b][..], snap.clone())
        );
        assert_eq!(
            snapshot_key(103, LaneRole::Aram, EloBracket::EmeraldPlus),
            snapshot_key(103, LaneRole::Aram, EloBracket::Gold)
        );
        assert_ne!(
            snapshot_key(103, LaneRole::Mid, EloBracket::EmeraldPlus),
            snapshot_key(103, LaneRole::Mid, EloBracket::Gold)
        );
        assert!(
            snap.check_usability("16.23.1", now).is_ok()
                && snap.check_usability("16.23.714.2312", now).is_ok()
        );
        assert!(matches!(
            snap.check_usability("16.24.1", now),
            Err(SnapshotRejection::PatchMismatch { .. })
        ));
        snap.generated_at = now - SNAPSHOT_MAX_AGE.as_secs() - 1;
        assert!(matches!(
            snap.check_usability("16.23.1", now),
            Err(SnapshotRejection::Expired { .. })
        ));
        snap.generated_at = now - 10;
        snap.schema_version = SNAPSHOT_SCHEMA_VERSION.saturating_add(1);
        assert!(matches!(
            snap.check_usability("16.23.1", now),
            Err(SnapshotRejection::SchemaMismatch { .. })
        ));
        Ok(())
    }

    #[test]
    fn snapshot_size_limit_applies_to_uncompressed_bytes() -> Result<(), CoreError> {
        let snap = sample_snapshot(1_800_000_000);
        let gz = encode_gzip(&snap)?;
        let size = u64::try_from(serde_json::to_vec(&snap)?.len()).unwrap_or(u64::MAX);
        assert_eq!(decode_within(&gz, size)?, snap);
        assert!(matches!(
            decode_within(&gz, size - 1),
            Err(CoreError::InvalidPayload { reason, .. }) if reason.contains("trop volumineux")
        ));
        Ok(())
    }

    #[test]
    fn snapshot_validation_rejects_broken_provider_or_empty_win_rates() {
        let mut snap = sample_snapshot(1_800_000_000);
        let good = SnapshotCoverage {
            rift_champions: 8,
            aram_champions: 8,
            opgg_rift_champions: 8,
            opgg_aram_champions: 8,
            lolalytics_rift_champions: 8,
            lolalytics_aram_champions: 8,
            mayhem_champions: 4,
        };
        assert!(validate_snapshot(&snap, good, 10, true).is_ok());
        for broken in [
            SnapshotCoverage {
                opgg_rift_champions: 0,
                ..good
            },
            SnapshotCoverage {
                opgg_aram_champions: 0,
                ..good
            },
            SnapshotCoverage {
                lolalytics_rift_champions: 0,
                ..good
            },
            SnapshotCoverage {
                mayhem_champions: 0,
                ..good
            },
        ] {
            assert!(validate_snapshot(&snap, broken, 10, true).is_err());
        }
        assert!(
            validate_snapshot(
                &snap,
                SnapshotCoverage {
                    mayhem_champions: 0,
                    ..good
                },
                10,
                false
            )
            .is_ok()
        );
        snap.aram_win_rates.clear();
        assert!(validate_snapshot(&snap, good, 10, true).is_err());
    }

    const TTL: Duration = Duration::from_hours(6);
    const PATCH: &str = "16.23.1";

    fn write_disk(dir: &Path, snap: &MetaSnapshot, file_age: Duration) -> Result<(), CoreError> {
        let path = dir.join(SNAPSHOT_CACHE_FILENAME);
        std::fs::write(&path, encode_gzip(snap)?)?;
        std::fs::File::options()
            .write(true)
            .open(path)?
            .set_modified(SystemTime::now() - file_age)?;
        Ok(())
    }

    fn remote(snap: &MetaSnapshot, delay: Duration) -> Result<Arc<StubHttp>, CoreError> {
        let stub = StubHttp::new(BTreeMap::new()).with_bytes(SNAPSHOT_URL, encode_gzip(snap)?);
        Ok(Arc::new(stub.with_delay(delay)))
    }

    async fn settle(store: &SnapshotStore) {
        while store.refresh_started().is_some() {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    }

    #[tokio::test]
    async fn stale_copy_is_served_at_once_and_swapped_by_a_single_refresh() -> Result<(), CoreError>
    {
        let dir = tempfile::tempdir()?;
        let now = unix_now_secs();
        let (old, new) = (sample_snapshot(now - 30_000), sample_snapshot(now - 60));
        write_disk(dir.path(), &old, TTL * 2)?;
        let http = remote(&new, FOREGROUND_WAIT / 2)?;
        let store = SnapshotStore::new(dir.path(), Arc::<StubHttp>::clone(&http));
        let health = HealthLog::default();
        let start = Instant::now();
        let (first, second) = tokio::join!(
            store.get_for_patch(PATCH, TTL, &health),
            store.get_for_patch(PATCH, TTL, &health)
        );
        assert!(start.elapsed() < FOREGROUND_WAIT / 2);
        assert_eq!(
            (
                first.map(|s| s.generated_at),
                second.map(|s| s.generated_at)
            ),
            (Some(old.generated_at), Some(old.generated_at))
        );
        settle(&store).await;
        let swapped = store.get_for_patch(PATCH, TTL, &health).await;
        assert_eq!(
            (swapped.map(|s| s.generated_at), http.call_count()),
            (Some(new.generated_at), 1)
        );
        Ok(())
    }

    #[tokio::test]
    async fn failed_refresh_keeps_the_stale_copy_and_cools_down() -> Result<(), CoreError> {
        let dir = tempfile::tempdir()?;
        let old = sample_snapshot(unix_now_secs() - 30_000);
        write_disk(dir.path(), &old, TTL * 2)?;
        let http = Arc::new(StubHttp::new(BTreeMap::new()));
        let store = SnapshotStore::new(dir.path(), Arc::<StubHttp>::clone(&http));
        let health = HealthLog::default();
        for _ in 0..3 {
            let served = store.get_for_patch(PATCH, TTL, &health).await;
            assert_eq!(served.map(|s| s.generated_at), Some(old.generated_at));
            settle(&store).await;
        }
        assert_eq!(http.call_count(), 1);
        Ok(())
    }

    #[tokio::test]
    async fn other_patch_or_expired_copy_is_never_served_nor_decoded_twice() -> Result<(), CoreError>
    {
        let now = unix_now_secs();
        let mut other_patch = sample_snapshot(now - 60);
        other_patch.patch = String::from("16.22.1");
        let expired = sample_snapshot(now - SNAPSHOT_MAX_AGE.as_secs() - 60);
        for unusable in [other_patch, expired] {
            let dir = tempfile::tempdir()?;
            write_disk(dir.path(), &unusable, Duration::ZERO)?;
            let store = SnapshotStore::new(dir.path(), Arc::new(StubHttp::new(BTreeMap::new())));
            let health = HealthLog::default();
            assert!(store.get_for_patch(PATCH, TTL, &health).await.is_none());
            assert!(store.loaded().is_none());

            let path = dir.path().join(SNAPSHOT_CACHE_FILENAME);
            let modified = std::fs::metadata(&path)?.modified()?;
            std::fs::write(&path, encode_gzip(&sample_snapshot(now))?)?;
            let file = std::fs::File::options().write(true).open(&path)?;
            file.set_modified(modified)?;
            assert!(store.get_for_patch(PATCH, TTL, &health).await.is_none());
            file.set_modified(modified + Duration::from_secs(1))?;
            assert!(store.get_for_patch(PATCH, TTL, &health).await.is_some());
        }
        Ok(())
    }

    #[tokio::test]
    async fn slow_first_download_stops_blocking_and_lands_later() -> Result<(), CoreError> {
        let dir = tempfile::tempdir()?;
        let new = sample_snapshot(unix_now_secs() - 60);
        let http = remote(&new, FOREGROUND_WAIT * 2)?;
        let store = SnapshotStore::new(dir.path(), Arc::<StubHttp>::clone(&http));
        let health = HealthLog::default();
        assert!(store.get_for_patch(PATCH, TTL, &health).await.is_none());
        let start = Instant::now();
        assert!(store.get_for_patch(PATCH, TTL, &health).await.is_none());
        assert!(start.elapsed() < FOREGROUND_WAIT / 2);
        settle(&store).await;
        let landed = store.get_for_patch(PATCH, TTL, &health).await;
        assert_eq!(
            (landed.map(|s| s.generated_at), http.call_count()),
            (Some(new.generated_at), 1)
        );
        Ok(())
    }

    #[tokio::test]
    async fn refresh_for_the_old_patch_does_not_block_the_new_one() -> Result<(), CoreError> {
        let now = unix_now_secs();
        let mut new = sample_snapshot(now - 60);
        new.patch = String::from("16.24.1");
        for wait_for_refresh in [true, false] {
            let dir = tempfile::tempdir()?;
            let old = sample_snapshot(now - 30_000);
            write_disk(dir.path(), &old, TTL * 2)?;
            let http = remote(&new, FOREGROUND_WAIT / 5)?;
            let store = SnapshotStore::new(dir.path(), Arc::<StubHttp>::clone(&http));
            let health = HealthLog::default();
            let stale = store.get_for_patch(PATCH, TTL, &health).await;
            assert_eq!(stale.map(|s| s.generated_at), Some(old.generated_at));
            if wait_for_refresh {
                settle(&store).await;
                let kept = store.get_for_patch(PATCH, TTL, &health).await;
                assert_eq!(kept.map(|s| s.generated_at), Some(old.generated_at));
                assert_eq!(http.call_count(), 1);
            }
            let served = store.get_for_patch(&new.patch, TTL, &health).await;
            assert_eq!(served.map(|s| s.generated_at), Some(new.generated_at));
            assert_eq!(http.call_count(), 2);
        }
        Ok(())
    }
}
