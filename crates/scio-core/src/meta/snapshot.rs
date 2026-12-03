use std::borrow::Cow;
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
const MAX_SNAPSHOT_UNCOMPRESSED_BYTES: u64 = 64 * 1024 * 1024;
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
    crate::write_atomic_bytes(path, &gz)?;
    Ok(gz.len())
}

pub fn decode_snapshot(bytes: &[u8]) -> Result<MetaSnapshot, CoreError> {
    let payload = if bytes.starts_with(&GZIP_MAGIC) {
        let mut decoder = GzDecoder::new(bytes).take(MAX_SNAPSHOT_UNCOMPRESSED_BYTES + 1);
        let mut out = Vec::new();
        let _ = decoder.read_to_end(&mut out)?;
        if u64::try_from(out.len()).unwrap_or(u64::MAX) > MAX_SNAPSHOT_UNCOMPRESSED_BYTES {
            return Err(CoreError::InvalidPayload {
                source_name: "Snapshot",
                reason: String::from("snapshot décompressé trop volumineux"),
            });
        }
        Cow::Owned(out)
    } else {
        Cow::Borrowed(bytes)
    };
    serde_json::from_slice(&payload).map_err(|err| CoreError::InvalidPayload {
        source_name: "Snapshot",
        reason: err.to_string(),
    })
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
    last_failure: Option<Instant>,
    in_flight: bool,
}

struct InFlightGuard(Arc<Mutex<SnapshotState>>);

impl Drop for InFlightGuard {
    fn drop(&mut self) {
        if let Ok(mut guard) = self.0.lock() {
            guard.in_flight = false;
        }
    }
}

enum RemoteClaim {
    Acquired(InFlightGuard),
    Wait,
    Cooldown,
}

#[derive(Debug, Clone)]
pub(crate) struct SnapshotStore {
    cache_path: PathBuf,
    url: String,
    http: Arc<dyn HttpClient>,
    state: Arc<Mutex<SnapshotState>>,
}

impl SnapshotStore {
    pub(crate) fn new(cache_dir: &Path, http: Arc<dyn HttpClient>) -> Self {
        Self {
            cache_path: cache_dir.join(SNAPSHOT_CACHE_FILENAME),
            url: String::from(SNAPSHOT_URL),
            http,
            state: Arc::new(Mutex::new(SnapshotState::default())),
        }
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
        loop {
            let now = unix_now_secs();
            if let Some(mem) = self.fresh_memory(patch, cache_ttl, now, health) {
                return Some(mem);
            }
            match self.try_claim_remote(cache_ttl) {
                RemoteClaim::Wait => {
                    tokio::time::sleep(IN_FLIGHT_POLL_INTERVAL).await;
                }
                RemoteClaim::Cooldown => {
                    return self.use_disk_fallback(patch, now, cache_ttl, health);
                }
                RemoteClaim::Acquired(guard) => {
                    let result = self.load_or_fetch(patch, now, cache_ttl, health).await;
                    drop(guard);
                    return result;
                }
            }
        }
    }

    async fn load_or_fetch(
        &self,
        patch: &str,
        now: u64,
        cache_ttl: Duration,
        health: &HealthLog,
    ) -> Option<Arc<MetaSnapshot>> {
        let disk = self.read_disk(patch, now);
        if let Some(ref snap) = disk
            && is_file_fresh(&self.cache_path, cache_ttl)
        {
            self.activate_loaded(Arc::clone(snap), cache_ttl, health, true);
            return Some(Arc::clone(snap));
        }
        if let Some(remote) = self.fetch_remote(patch, now, cache_ttl, health).await {
            return Some(remote);
        }
        self.record_failure();
        if let Some(snap) = disk {
            let retry_ttl = cache_ttl.min(SNAPSHOT_RETRY_COOLDOWN);
            self.activate_loaded(Arc::clone(&snap), retry_ttl, health, false);
            return Some(snap);
        }
        self.clear_loaded(health);
        None
    }

    fn use_disk_fallback(
        &self,
        patch: &str,
        now: u64,
        cache_ttl: Duration,
        health: &HealthLog,
    ) -> Option<Arc<MetaSnapshot>> {
        let snap = self.read_disk(patch, now)?;
        let retry_ttl = cache_ttl.min(SNAPSHOT_RETRY_COOLDOWN);
        self.activate_loaded(Arc::clone(&snap), retry_ttl, health, false);
        Some(snap)
    }

    fn fresh_memory(
        &self,
        patch: &str,
        ttl: Duration,
        now: u64,
        health: &HealthLog,
    ) -> Option<Arc<MetaSnapshot>> {
        let loaded = self.state.lock().ok()?.loaded.clone()?;
        let (snap, fresh_until) = loaded;
        if !snap.is_usable_for(patch, now) {
            self.clear_loaded(health);
            return None;
        }
        if ttl.is_zero() || Instant::now() >= fresh_until {
            return None;
        }
        Some(snap)
    }

    fn read_disk(&self, patch: &str, now: u64) -> Option<Arc<MetaSnapshot>> {
        let bytes = fs::read(&self.cache_path).ok()?;
        let snap = decode_snapshot(&bytes).ok()?;
        snap.is_usable_for(patch, now).then(|| Arc::new(snap))
    }

    fn try_claim_remote(&self, cache_ttl: Duration) -> RemoteClaim {
        let Ok(mut guard) = self.state.lock() else {
            return RemoteClaim::Cooldown;
        };
        if guard.in_flight {
            return RemoteClaim::Wait;
        }
        if !cache_ttl.is_zero()
            && guard
                .last_failure
                .is_some_and(|at| at.elapsed() < SNAPSHOT_RETRY_COOLDOWN)
        {
            return RemoteClaim::Cooldown;
        }
        guard.in_flight = true;
        drop(guard);
        RemoteClaim::Acquired(InFlightGuard(Arc::clone(&self.state)))
    }

    fn record_failure(&self) {
        if let Ok(mut guard) = self.state.lock() {
            guard.last_failure = Some(Instant::now());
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

    async fn fetch_remote(
        &self,
        patch: &str,
        now: u64,
        cache_ttl: Duration,
        health: &HealthLog,
    ) -> Option<Arc<MetaSnapshot>> {
        let bytes = match self.http.get_bytes(&self.url).await {
            Ok(bytes) => bytes,
            Err(err) => {
                health.record::<()>("Snapshot", &Err(err));
                return None;
            }
        };
        let snap = match decode_snapshot(&bytes) {
            Ok(snap) => snap,
            Err(err) => {
                health.record::<()>("Snapshot", &Err(err));
                return None;
            }
        };
        if let Err(rejection) = snap.check_usability(patch, now) {
            health.record_status("Snapshot", rejection.status(), rejection.detail());
            return None;
        }
        let _ = crate::write_atomic_bytes(&self.cache_path, &bytes);
        let arc = Arc::new(snap);
        self.activate_loaded(Arc::clone(&arc), cache_ttl, health, true);
        Some(arc)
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

    use super::{
        MetaSnapshot, SNAPSHOT_MAX_AGE, SNAPSHOT_SCHEMA_VERSION, SnapshotCoverage,
        SnapshotRejection, decode_snapshot, encode_gzip, snapshot_key, validate_snapshot,
    };
    use crate::config::EloBracket;
    use crate::error::CoreError;
    use crate::meta::types::{LaneRole, MetaBuildData, MetaQuery, MetaSource, WinRateStat};

    fn sample_build(champion_id: u32, role: LaneRole, elo: EloBracket) -> MetaBuildData {
        let mut data = MetaBuildData::empty_for(&MetaQuery {
            patch: String::from("16.23.1"),
            champion_id,
            champion_key: String::from("Ahri"),
            role,
            elo,
            opponent_id: None,
        });
        data.source = MetaSource::Composite;
        data.core_items = vec![3118, 4645, 3157];
        data
    }

    fn sample_snapshot(generated_at: u64) -> MetaSnapshot {
        let mut entries = BTreeMap::new();
        let _ = entries.insert(
            snapshot_key(103, LaneRole::Mid, EloBracket::EmeraldPlus),
            sample_build(103, LaneRole::Mid, EloBracket::EmeraldPlus),
        );
        let _ = entries.insert(
            snapshot_key(103, LaneRole::AramMayhem, EloBracket::EmeraldPlus),
            sample_build(103, LaneRole::AramMayhem, EloBracket::AllRanks),
        );
        MetaSnapshot {
            schema_version: SNAPSHOT_SCHEMA_VERSION,
            patch: String::from("16.23.1"),
            generated_at,
            entries,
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
    fn gzip_roundtrip_and_aram_key_normalization_work() -> Result<(), CoreError> {
        let snap = sample_snapshot(1_800_000_000);
        let gz = encode_gzip(&snap)?;
        assert_eq!(&gz[..2], &[0x1f, 0x8b]);
        let decoded = decode_snapshot(&gz)?;
        assert_eq!(decoded, snap);

        assert_eq!(
            snapshot_key(103, LaneRole::Aram, EloBracket::EmeraldPlus),
            snapshot_key(103, LaneRole::Aram, EloBracket::Gold)
        );
        assert_ne!(
            snapshot_key(103, LaneRole::Mid, EloBracket::EmeraldPlus),
            snapshot_key(103, LaneRole::Mid, EloBracket::Gold)
        );
        Ok(())
    }

    #[test]
    fn usability_rejects_wrong_schema_wrong_patch_and_expired_snapshot() {
        let now = 1_800_000_000;
        let mut snap = sample_snapshot(now - 60);
        assert!(snap.check_usability("16.23.1", now).is_ok());
        assert!(snap.check_usability("16.23.714.2312", now).is_ok());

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
    }

    #[test]
    fn validation_rejects_broken_rift_or_aram_provider_or_empty_win_rates() {
        let snap = sample_snapshot(1_800_000_000);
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
                false,
            )
            .is_ok()
        );

        let mut no_aram_wr = snap;
        no_aram_wr.aram_win_rates.clear();
        assert!(validate_snapshot(&no_aram_wr, good, 10, true).is_err());
    }
}
