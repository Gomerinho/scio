pub mod augment_rules;
pub mod builtin;
pub mod icon_cache;
pub mod icons;
pub mod item_sheet;
pub mod parsers;
pub mod semantics;
pub mod traits;
pub mod types;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::data::parsers::{
    parse_augments, parse_champions, parse_items, parse_latest_patch, parse_versions_list,
};
use crate::data::semantics::ItemSemantics;
use crate::data::types::{ChampionBaseStats, PatchDatabase};
use crate::error::CoreError;
use crate::http::HttpClient;
use crate::{is_file_fresh, sanitize_patch_slug};

const DDRAGON_VERSIONS_URL: &str = "https://ddragon.leagueoflegends.com/api/versions.json";
const CDRAGON_ITEMS_URL: &str = "https://raw.communitydragon.org/latest/plugins/rcp-be-lol-game-data/global/fr_fr/v1/items.json";
const CDRAGON_CHERRY_AUGMENTS_URL: &str = "https://raw.communitydragon.org/latest/plugins/rcp-be-lol-game-data/global/fr_fr/v1/cherry-augments.json";
const CDRAGON_ARENA_URL: &str = "https://raw.communitydragon.org/latest/cdragon/arena/fr_fr.json";
const MERAKI_CHAMPIONS_URL: &str =
    "https://cdn.merakianalytics.com/riot/lol/resources/latest/en-US/champions.json";
pub const DEFAULT_PATCH_CACHE_TTL: Duration = Duration::from_hours(24);
const MAX_RETAINED_PATCH_CACHES: usize = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SyncSource {
    RemoteSynced,
    PatchCacheHit,
    OfflineCacheFallback,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DataSyncStatus {
    pub patch: String,
    pub locale: String,
    pub complete: bool,
    pub source: SyncSource,
    pub item_count: usize,
    pub champion_count: usize,
    pub augment_count: usize,
    pub cache_path: String,
}

enum PatchPreference {
    Latest,
    Exact(String),
    Prefix(String),
}

#[derive(Debug, Clone)]
pub enum PatchSyncOutcome {
    Updated(Box<(PatchDatabase, DataSyncStatus)>),
    UpToDate,
    OfflineKeptLoaded,
}

#[derive(Debug, Clone)]
pub struct DataSyncService {
    cache_dir: PathBuf,
    http: Arc<dyn HttpClient>,
    semantics: ItemSemantics,
    cache_ttl: Duration,
}

impl DataSyncService {
    pub fn new(cache_dir: PathBuf, http: Arc<dyn HttpClient>) -> Result<Self, CoreError> {
        let semantics = ItemSemantics::embedded()?;
        Ok(Self {
            cache_dir,
            http,
            semantics,
            cache_ttl: DEFAULT_PATCH_CACHE_TTL,
        })
    }

    #[must_use]
    pub const fn with_cache_ttl(mut self, ttl: Duration) -> Self {
        self.cache_ttl = ttl;
        self
    }

    #[must_use]
    pub fn cache_path_for(&self, patch: &str) -> PathBuf {
        let safe_patch = sanitize_patch_slug(patch);
        self.cache_dir.join(format!("item_db_{safe_patch}.json"))
    }

    pub async fn sync(
        &self,
        preferred_patch: Option<&str>,
    ) -> Result<(PatchDatabase, DataSyncStatus), CoreError> {
        match self.sync_if_needed(preferred_patch, None).await? {
            PatchSyncOutcome::Updated(synced) => Ok(*synced),
            PatchSyncOutcome::UpToDate | PatchSyncOutcome::OfflineKeptLoaded => {
                self.load_offline_fallback()
            }
        }
    }

    pub async fn sync_if_needed(
        &self,
        preferred_patch: Option<&str>,
        loaded: Option<&PatchDatabase>,
    ) -> Result<PatchSyncOutcome, CoreError> {
        let preference = parse_patch_preference(preferred_patch)?;
        let Ok(patch) = self.resolve_patch(preference).await else {
            return if loaded.is_some() {
                Ok(PatchSyncOutcome::OfflineKeptLoaded)
            } else {
                self.load_offline_fallback()
                    .map(|synced| PatchSyncOutcome::Updated(Box::new(synced)))
            };
        };

        let target_cache = self.cache_path_for(&patch);
        if let Some(current) = loaded
            && current.patch == patch
            && is_patch_complete_with_stats(current)
            && is_file_fresh(&target_cache, self.cache_ttl)
        {
            return Ok(PatchSyncOutcome::UpToDate);
        }
        let cached = load_cached_patch(&target_cache, self.cache_ttl);
        if let CachedPatch::Fresh(db) = cached {
            let status = status_for(&db, SyncSource::PatchCacheHit, &target_cache);
            return Ok(PatchSyncOutcome::Updated(Box::new((db, status))));
        }

        let fallback_same_patch = match cached {
            CachedPatch::StaleOrPartial(db) => Some(db),
            CachedPatch::Fresh(_) | CachedPatch::Missing => None,
        };
        if let Ok(db) = self.download_and_compile(&patch).await {
            if !db.complete
                && let Some(prev) = fallback_same_patch.filter(|prev| prev.complete)
            {
                let status = status_for(&prev, SyncSource::OfflineCacheFallback, &target_cache);
                return Ok(PatchSyncOutcome::Updated(Box::new((prev, status))));
            }
            db.save_to_file(&target_cache)?;
            if db.complete {
                prune_stale_caches(&self.cache_dir, &patch);
            }
            let status = status_for(&db, SyncSource::RemoteSynced, &target_cache);
            return Ok(PatchSyncOutcome::Updated(Box::new((db, status))));
        }

        if let Some(db) = fallback_same_patch {
            let status = status_for(&db, SyncSource::OfflineCacheFallback, &target_cache);
            return Ok(PatchSyncOutcome::Updated(Box::new((db, status))));
        }
        if loaded.is_some() {
            Ok(PatchSyncOutcome::OfflineKeptLoaded)
        } else {
            self.load_offline_fallback()
                .map(|synced| PatchSyncOutcome::Updated(Box::new(synced)))
        }
    }

    pub fn load_latest_cached(&self) -> Result<(PatchDatabase, PathBuf), CoreError> {
        let mut candidates = list_cached_db_files(&self.cache_dir)?;
        candidates.sort_by(|a, b| compare_patch_versions(&b.0, &a.0));

        for (_, path) in candidates {
            if let Ok(db) = PatchDatabase::load_from_file(&path) {
                return Ok((db, path));
            }
        }
        Err(CoreError::OfflineCacheUnavailable)
    }

    fn load_offline_fallback(&self) -> Result<(PatchDatabase, DataSyncStatus), CoreError> {
        let (db, path) = self.load_latest_cached()?;
        let status = status_for(&db, SyncSource::OfflineCacheFallback, &path);
        Ok((db, status))
    }

    async fn resolve_patch(&self, preference: PatchPreference) -> Result<String, CoreError> {
        match preference {
            PatchPreference::Latest => {
                let raw = self.http.get_text(DDRAGON_VERSIONS_URL).await?;
                parse_latest_patch(&raw)
            }
            PatchPreference::Exact(patch) => Ok(patch),
            PatchPreference::Prefix(prefix) => {
                let raw = self.http.get_text(DDRAGON_VERSIONS_URL).await?;
                let versions = parse_versions_list(&raw)?;
                Ok(versions
                    .iter()
                    .find(|v| v.starts_with(&prefix))
                    .cloned()
                    .unwrap_or_else(|| versions[0].clone()))
            }
        }
    }

    async fn download_and_compile(&self, patch: &str) -> Result<PatchDatabase, CoreError> {
        let items_url =
            format!("https://ddragon.leagueoflegends.com/cdn/{patch}/data/fr_FR/item.json");
        let champs_url =
            format!("https://ddragon.leagueoflegends.com/cdn/{patch}/data/fr_FR/championFull.json");

        let (items_res, champs_res, cd_items_res, cherry_res, arena_res, meraki_res) = tokio::join!(
            self.http.get_text(&items_url),
            self.http.get_text(&champs_url),
            self.http.get_text(CDRAGON_ITEMS_URL),
            self.http.get_text(CDRAGON_CHERRY_AUGMENTS_URL),
            self.http.get_text(CDRAGON_ARENA_URL),
            self.http.get_text(MERAKI_CHAMPIONS_URL),
        );

        let items_raw = items_res?;
        let champs_raw = champs_res?;
        let items = parse_items(&items_raw, cd_items_res.ok().as_deref(), &self.semantics)?;
        let meraki_ok = meraki_res.is_ok();
        let cherry_ok = cherry_res.is_ok();
        let arena_ok = arena_res.is_ok();
        let champions = parse_champions(&champs_raw, meraki_res.ok().as_deref())?;
        let augments = parse_augments(cherry_res.ok().as_deref(), arena_res.ok().as_deref());
        let complete = meraki_ok && cherry_ok && arena_ok && !augments.is_empty();

        Ok(PatchDatabase {
            patch: patch.to_owned(),
            locale: String::from("fr_FR"),
            complete,
            items,
            champions,
            augments,
        })
    }
}

#[must_use]
pub fn status_for(db: &PatchDatabase, source: SyncSource, path: &Path) -> DataSyncStatus {
    DataSyncStatus {
        patch: db.patch.clone(),
        locale: db.locale.clone(),
        complete: db.complete,
        source,
        item_count: db.items.len(),
        champion_count: db.champions.len(),
        augment_count: db.augments.len(),
        cache_path: path.display().to_string(),
    }
}

enum CachedPatch {
    Fresh(PatchDatabase),
    StaleOrPartial(PatchDatabase),
    Missing,
}

fn is_patch_complete_with_stats(db: &PatchDatabase) -> bool {
    db.complete
        && db
            .champions
            .values()
            .any(|champion| champion.base_stats != ChampionBaseStats::default())
        && db.has_item_sheets()
}

fn load_cached_patch(path: &Path, ttl: Duration) -> CachedPatch {
    if !path.exists() {
        return CachedPatch::Missing;
    }
    let Ok(db) = PatchDatabase::load_from_file(path) else {
        return CachedPatch::Missing;
    };
    if is_patch_complete_with_stats(&db) && is_file_fresh(path, ttl) {
        CachedPatch::Fresh(db)
    } else {
        CachedPatch::StaleOrPartial(db)
    }
}

#[must_use]
pub fn patches_same_cycle(a: &str, b: &str) -> bool {
    let cycle = |raw: &str| -> Option<(u32, u32)> {
        let mut parts = raw.trim().split('.');
        let major = parts.next()?.parse::<u32>().ok()?;
        let minor = parts.next()?.parse::<u32>().ok()?;
        Some((major, minor))
    };
    match (cycle(a), cycle(b)) {
        (Some(left), Some(right)) => left == right,
        _ => false,
    }
}

fn prune_stale_caches(cache_dir: &Path, active_patch: &str) {
    let active_slug = sanitize_patch_slug(active_patch);
    if let Ok(mut dbs) = list_cached_db_files(cache_dir) {
        dbs.sort_by(|a, b| compare_patch_versions(&b.0, &a.0));
        let mut kept = 0_usize;
        for (patch, path) in dbs {
            if patch == active_slug || kept < MAX_RETAINED_PATCH_CACHES {
                kept = kept.saturating_add(1);
            } else {
                let _ = fs::remove_file(path);
            }
        }
    }

    let active_meta_prefix = format!("meta_{active_slug}_");
    let Ok(entries) = fs::read_dir(cache_dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if let Some(name) = path.file_name().and_then(|n| n.to_str())
            && name.starts_with("meta_")
            && path
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("json"))
            && !name.starts_with(&active_meta_prefix)
        {
            let _ = fs::remove_file(path);
        }
    }
}

fn parse_patch_preference(preferred: Option<&str>) -> Result<PatchPreference, CoreError> {
    let Some(raw) = preferred else {
        return Ok(PatchPreference::Latest);
    };
    let trimmed = raw.trim();
    let parts: Vec<&str> = trimmed.split('.').collect();
    let valid_numbers = parts.len() >= 2
        && parts.iter().all(|part| {
            !part.is_empty() && part.len() <= 6 && part.bytes().all(|b| b.is_ascii_digit())
        });
    if !valid_numbers {
        return Err(CoreError::InvalidPayload {
            source_name: "patch",
            reason: format!("version de patch invalide : {trimmed}"),
        });
    }
    if parts.len() == 3 {
        return Ok(PatchPreference::Exact(trimmed.to_owned()));
    }
    Ok(PatchPreference::Prefix(format!(
        "{}.{}.",
        parts[0], parts[1]
    )))
}

fn list_cached_db_files(dir: &Path) -> Result<Vec<(String, PathBuf)>, CoreError> {
    if !dir.exists() {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if let Some(name) = path.file_name().and_then(|n| n.to_str())
            && let Some(rest) = name.strip_prefix("item_db_")
            && let Some(patch) = rest.strip_suffix(".json")
        {
            out.push((patch.to_owned(), path));
        }
    }
    Ok(out)
}

fn compare_patch_versions(a: &str, b: &str) -> std::cmp::Ordering {
    let parse_parts = |s: &str| -> Vec<u32> {
        s.split('.')
            .map(|part| part.parse::<u32>().unwrap_or(0))
            .collect()
    };
    parse_parts(a).cmp(&parse_parts(b))
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::fs;
    use std::path::Path;
    use std::sync::Arc;

    use super::{DataSyncService, SyncSource};
    use crate::data::types::{
        AugmentPool, ChampionBaseStats, ExclusivityGroup, FunctionalTag, GameMap, ItemTier,
        PatchDatabase, PurchaseRejection,
    };
    use crate::error::CoreError;
    use crate::http::StubHttp;

    const CHERRY_URL: &str = "https://raw.communitydragon.org/latest/plugins/rcp-be-lol-game-data/global/fr_fr/v1/cherry-augments.json";

    fn sample_routes() -> BTreeMap<String, String> {
        let items = concat!(
            r#"{"data":{"#,
            r#""1001":{"name":"Bottes","description":"<stats><attention>+25</attention> vitesse de déplacement</stats>","into":["3020","3111"],"maps":{"11":true,"12":true},"gold":{"base":300,"total":300,"sell":210,"purchasable":true},"stats":{"FlatMovementSpeedMod":25},"tags":["Boots"]},"#,
            r#""3020":{"name":"Chaussures de sorcier","description":"<stats><attention>+12</attention> pénétration magique<br><attention>+45</attention> vitesse de déplacement</stats>","from":["1001"],"maps":{"11":true,"12":true},"gold":{"base":800,"total":1100,"sell":770,"purchasable":true},"stats":{"FlatMovementSpeedMod":45},"tags":["Boots","MagicPenetration"]},"#,
            r#""3111":{"name":"Sandales de Mercure","description":"<stats><attention>+20</attention> résistance magique<br><attention>+30%</attention> ténacité</stats>","from":["1001"],"maps":{"11":true,"12":true},"gold":{"base":550,"total":1250,"sell":875,"purchasable":true},"stats":{"FlatSpellBlockMod":20},"tags":["Boots","SpellBlock","Tenacity"]},"#,
            r#""1036":{"name":"Épée longue","description":"<stats><attention>+10</attention> dégâts d'attaque</stats>","into":["3155"],"maps":{"11":true,"12":true},"gold":{"base":350,"total":350,"sell":245,"purchasable":true},"stats":{"FlatPhysicalDamageMod":10},"tags":["Damage"]},"#,
            r#""1033":{"name":"Cape de néant","description":"<stats><attention>+20</attention> résistance magique</stats>","into":["3155"],"maps":{"11":true,"12":true},"gold":{"base":400,"total":400,"sell":280,"purchasable":true},"stats":{"FlatSpellBlockMod":20},"tags":["SpellBlock"]},"#,
            r#""3155":{"name":"Hexterminateur","description":"<stats><attention>+25</attention> dégâts d'attaque<br><attention>+25</attention> résistance magique</stats>","from":["1036","1033","1036"],"into":["3156"],"maps":{"11":true,"12":true},"gold":{"base":200,"total":1300,"sell":910,"purchasable":true},"stats":{"FlatPhysicalDamageMod":25,"FlatSpellBlockMod":25},"tags":["Damage","SpellBlock"]},"#,
            r#""3133":{"name":"Marteau de Caulfield","description":"<stats><attention>+20</attention> dégâts d'attaque<br><attention>+10</attention> accélération de compétence</stats>","from":["1036","1036"],"into":["3156"],"maps":{"11":true,"12":true},"gold":{"base":350,"total":1050,"sell":735,"purchasable":true},"stats":{"FlatPhysicalDamageMod":20},"tags":["Damage","AbilityHaste"]},"#,
            r#""3156":{"name":"Gueule de Malmortius","description":"<stats><attention>+60</attention> dégâts d'attaque<br><attention>+15</attention> accélération de compétence<br><attention>+40</attention> résistance magique</stats>","from":["3155","3133"],"maps":{"11":true,"12":true},"gold":{"base":750,"total":3100,"sell":2170,"purchasable":true},"stats":{"FlatPhysicalDamageMod":60,"FlatSpellBlockMod":40},"tags":["Damage","SpellBlock"]},"#,
            r#""3053":{"name":"Gage de Sterak","description":"<stats><attention>+400</attention> PV<br><attention>+20%</attention> ténacité</stats>","from":["1036"],"maps":{"11":true,"12":true},"gold":{"base":800,"total":3200,"sell":2240,"purchasable":true},"stats":{"FlatHPPoolMod":400},"tags":["Health","Damage","Tenacity"]},"#,
            r#""2051":{"name":"Corne du gardien","description":"<stats><attention>+150</attention> PV</stats>","maps":{"11":false,"12":true},"gold":{"base":950,"total":950,"sell":665,"purchasable":true},"stats":{"FlatHPPoolMod":150},"tags":["Health","Lane"]}}}"#
        );
        [
            ("https://ddragon.leagueoflegends.com/api/versions.json", r#"["16.23.1","16.22.1"]"#),
            ("https://ddragon.leagueoflegends.com/cdn/16.23.1/data/fr_FR/item.json", items),
            ("https://ddragon.leagueoflegends.com/cdn/16.23.1/data/fr_FR/championFull.json", r#"{"data":{"Ahri":{"id":"Ahri","key":"103","name":"Ahri","tags":["Mage","Assassin"],"info":{"attack":3,"magic":8},"stats":{"hp":590,"armor":21}},"Kayle":{"id":"Kayle","key":"10","name":"Kayle","tags":["Fighter","Support"],"info":{"attack":6,"magic":7}}}}"#),
            ("https://raw.communitydragon.org/latest/cdragon/arena/fr_fr.json", r#"{"augments":[{"id":1,"apiName":"ADAPt","name":"Adaptation","desc":"Convertit votre AD en <attention>@Ratio@%</attention> AP.","tooltip":"","rarity":0,"dataValues":{"Ratio":[150.0,150.0]}}]}"#),
            (CHERRY_URL, r#"[{"id":1205,"augmentNameId":"ARAM_ADAPt","nameTRA":"Adaptation","summaryDescription":"","rarity":"kSilver","augmentDisplayTags":["kGeneral"]},{"id":1328,"augmentNameId":"CriticalRhythm","nameTRA":"Rythme critique","summaryDescription":"","rarity":"kGold","augmentDisplayTags":[]}]"#),
            ("https://cdn.merakianalytics.com/riot/lol/resources/latest/en-US/champions.json", r#"{"Ahri":{"adaptiveType":"MAGIC_DAMAGE","stats":{"aramDamageDealt":{"flat":0.95},"aramDamageTaken":{"flat":1.05},"aramAbilityHaste":{"flat":10.0}}}}"#),
        ]
        .into_iter()
        .map(|(k, v)| (String::from(k), String::from(v)))
        .collect()
    }

    fn svc(dir: &Path, routes: BTreeMap<String, String>) -> Result<DataSyncService, CoreError> {
        DataSyncService::new(dir.to_path_buf(), Arc::new(StubHttp::new(routes)))
    }

    #[tokio::test]
    async fn sync_builds_db_enforces_exclusivity_and_handles_variants() -> Result<(), CoreError> {
        let dir = tempfile::tempdir()?;
        let online = svc(dir.path(), sample_routes())?;
        let (db, st) = online.sync(None).await?;
        assert_eq!(
            (st.patch.as_str(), st.complete, st.source, db.items.len()),
            ("16.23.1", true, SyncSource::RemoteSynced, 10)
        );
        let maw = db.item(3156).ok_or(CoreError::OfflineCacheUnavailable)?;
        assert!(
            maw.tier == ItemTier::Legendary
                && (maw.stats.ability_haste - 15.0).abs() < 0.01
                && maw.tags.contains(&FunctionalTag::AntiBurstAp)
                && maw.exclusivity.contains(&ExclusivityGroup::Lifeline)
        );
        assert_eq!(
            db.can_purchase_item(3156, &[3155], GameMap::SummonersRift),
            Ok(())
        );
        assert_eq!(
            db.can_purchase_item(3053, &[3155], GameMap::SummonersRift),
            Err(PurchaseRejection::ExclusivityConflict {
                owned_id: 3155,
                group: ExclusivityGroup::Lifeline
            })
        );
        assert_eq!(
            db.can_purchase_item(3111, &[3020], GameMap::SummonersRift),
            Err(PurchaseRejection::ExclusivityConflict {
                owned_id: 3020,
                group: ExclusivityGroup::Boots
            })
        );
        assert_eq!(
            (
                db.can_purchase_item(2051, &[], GameMap::SummonersRift),
                db.can_purchase_item(2051, &[], GameMap::HowlingAbyss)
            ),
            (Err(PurchaseRejection::WrongMap), Ok(()))
        );
        assert_eq!(
            (
                db.remaining_cost(3156, &[3155, 1036]),
                db.remaining_cost(3156, &[3156])
            ),
            (Some(1450), Some(0))
        );
        Ok(())
    }

    #[tokio::test]
    async fn mayhem_augments_and_aram_item_variants_resolve() -> Result<(), CoreError> {
        let dir = tempfile::tempdir()?;
        let (mut db, st) = svc(dir.path(), sample_routes())?.sync(None).await?;
        let mayhem_ids = |d: &PatchDatabase| {
            d.augments
                .values()
                .filter(|a| a.is_aram_mayhem)
                .map(|a| a.id)
                .collect::<Vec<_>>()
        };
        assert_eq!((db.augments.len(), mayhem_ids(&db)), (3, vec![1205, 1328]));
        for aug in db.augments.values_mut() {
            aug.is_aram_mayhem = aug.api_name.starts_with("ARAM_");
        }
        let path = std::path::PathBuf::from(st.cache_path);
        db.save_to_file(&path)?;
        assert_eq!(
            mayhem_ids(&PatchDatabase::load_from_file(&path)?),
            [1205, 1328]
        );

        let raw = r#"{"data":{"126697":{"name":"Orgueil","description":"","maps":{"12":true},"gold":{"base":2950,"total":2950,"sell":2065,"purchasable":true},"stats":{},"tags":["Damage"]},"226697":{"name":"Orgueil","description":"","maps":{"12":true},"gold":{"base":2950,"total":2950,"sell":2065,"purchasable":true},"stats":{},"tags":["Damage"]}}}"#;
        let parsed = super::parse_items(
            raw,
            None,
            &crate::data::semantics::ItemSemantics::embedded()?,
        )?;
        assert!(parsed.contains_key(&126_697) && !parsed.contains_key(&226_697));
        Ok(())
    }

    #[tokio::test]
    async fn sync_retries_incomplete_cache_skips_corrupt_and_validates_patch()
    -> Result<(), CoreError> {
        let dir = tempfile::tempdir()?;
        let mut partial = sample_routes();
        let _ = partial.remove(CHERRY_URL);
        assert!(!svc(dir.path(), partial)?.sync(None).await?.1.complete);

        let full = svc(dir.path(), sample_routes())?;
        let (up, ust) = full.sync(None).await?;
        assert_eq!(
            (
                ust.source,
                ust.complete,
                up.search_augments("adapt", Some(AugmentPool::Mayhem)).len()
            ),
            (SyncSource::RemoteSynced, true, 1)
        );
        assert_eq!(full.sync(None).await?.1.source, SyncSource::PatchCacheHit);

        let cp = full.cache_path_for("16.23.1");
        let mut legacy = PatchDatabase::load_from_file(&cp)?;
        for ch in legacy.champions.values_mut() {
            ch.base_stats = ChampionBaseStats::default();
        }
        legacy.save_to_file(&cp)?;
        assert_eq!(full.sync(None).await?.1.source, SyncSource::RemoteSynced);

        fs::write(dir.path().join("item_db_99.9.1.json"), "{corrupt")?;
        let (odb, ost) = svc(dir.path(), BTreeMap::new())?.sync(None).await?;
        assert_eq!(
            (ost.source, odb.patch.as_str()),
            (SyncSource::OfflineCacheFallback, "16.23.1")
        );

        for bad in ["../bad?x=1", ""] {
            assert!(matches!(
                full.sync(Some(bad)).await,
                Err(CoreError::InvalidPayload { .. })
            ));
        }
        assert_eq!(full.sync(Some("16.23.714.2312")).await?.1.patch, "16.23.1");
        Ok(())
    }

    #[tokio::test]
    async fn sync_refreshes_expired_cache_prunes_old_files_and_checks_cycle()
    -> Result<(), CoreError> {
        let dir = tempfile::tempdir()?;
        let (old_db, prev_db, old_m, cur_m) = (
            dir.path().join("item_db_16.20.1.json"),
            dir.path().join("item_db_16.22.1.json"),
            dir.path().join("meta_16.22.1_103_mid_emerald_plus.json"),
            dir.path().join("meta_16.23.1_103_mid_emerald_plus.json"),
        );
        for p in [&old_db, &prev_db, &old_m, &cur_m] {
            fs::write(p, "{}")?;
        }
        let online = svc(dir.path(), sample_routes())?.with_cache_ttl(std::time::Duration::ZERO);
        assert_eq!(online.sync(None).await?.1.source, SyncSource::RemoteSynced);
        assert!(!old_db.exists() && prev_db.exists() && !old_m.exists() && cur_m.exists());
        assert_eq!(online.sync(None).await?.1.source, SyncSource::RemoteSynced);

        let mut deg = sample_routes();
        let _ = deg.remove(CHERRY_URL);
        let (kdb, kst) = svc(dir.path(), deg)?
            .with_cache_ttl(std::time::Duration::ZERO)
            .sync(None)
            .await?;
        assert_eq!(
            (
                kst.source,
                kst.complete,
                kdb.complete,
                kdb.search_augments("adapt", Some(AugmentPool::Mayhem))
                    .len()
            ),
            (SyncSource::OfflineCacheFallback, true, true, 1)
        );
        assert!(
            super::patches_same_cycle("16.23.714.2312", "16.23.1")
                && !super::patches_same_cycle("16.24.100.1", "16.23.1")
        );
        Ok(())
    }

    #[tokio::test]
    async fn sync_if_needed_distinguishes_up_to_date_and_offline() -> Result<(), CoreError> {
        let dir = tempfile::tempdir()?;
        let fresh_svc = svc(dir.path(), sample_routes())?;
        let (loaded, _) = fresh_svc.sync(None).await?;
        assert!(matches!(
            fresh_svc.sync_if_needed(None, Some(&loaded)).await?,
            super::PatchSyncOutcome::UpToDate
        ));

        let offline_svc = svc(dir.path(), BTreeMap::new())?;
        assert!(matches!(
            offline_svc.sync_if_needed(None, Some(&loaded)).await?,
            super::PatchSyncOutcome::OfflineKeptLoaded
        ));
        Ok(())
    }
}
