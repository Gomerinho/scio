pub mod fallback;
pub mod health;
pub mod lolalytics;
pub mod mayhem;
pub mod opgg;
pub mod snapshot;
pub mod types;
pub mod ugg;

use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use crate::config::EloBracket;
use crate::data::types::PatchDatabase;
use crate::error::CoreError;
use crate::http::{BoxFuture, HttpClient};
use crate::meta::fallback::{LcuRuneProvider, NoopLcuRuneProvider, build_fallback_meta};
use crate::meta::health::{HealthLog, MetaHealthReport, ProviderHealth, ResolutionSource};
use crate::meta::lolalytics::LolalyticsProvider;
use crate::meta::mayhem::{has_augment_stats, synergies_for, synergies_from_stats};
use crate::meta::opgg::OpGgProvider;
use crate::meta::snapshot::SnapshotStore;
use crate::meta::types::{
    AugmentSynergy, BuildVariant, ChampionMatchups, ItemSlot, LaneRole, META_CACHE_SCHEMA_VERSION,
    MetaBuildData, MetaQuery, MetaSource, WinRateStat, elo_tier_slug, weighted_meta_score,
};
use crate::meta::ugg::UggProvider;
use crate::{is_file_fresh, sanitize_patch_slug};

pub trait MetaProvider: Send + Sync + fmt::Debug {
    fn fetch_meta<'a>(
        &'a self,
        query: &'a MetaQuery,
    ) -> BoxFuture<'a, Result<MetaBuildData, CoreError>>;
}

pub const DEFAULT_META_CACHE_TTL: Duration = Duration::from_hours(6);

#[derive(Debug, Clone)]
pub struct MetaService {
    cache_dir: PathBuf,
    snapshot: SnapshotStore,
    opgg: OpGgProvider,
    lolalytics: Arc<dyn MetaProvider>,
    ugg: UggProvider,
    health: HealthLog,
    lcu_runes: Arc<dyn LcuRuneProvider>,
    cache_ttl: Duration,
}

impl MetaService {
    #[must_use]
    pub fn new(cache_dir: PathBuf, http: Arc<dyn HttpClient>) -> Self {
        let snapshot = SnapshotStore::new(&cache_dir, Arc::clone(&http));
        let opgg = OpGgProvider::new(Arc::clone(&http));
        let ugg = UggProvider::new(Arc::clone(&http));
        let lolalytics: Arc<dyn MetaProvider> = Arc::new(LolalyticsProvider::new(http));
        let lcu_runes: Arc<dyn LcuRuneProvider> = Arc::new(NoopLcuRuneProvider);
        Self {
            cache_dir,
            snapshot,
            opgg,
            lolalytics,
            ugg,
            health: HealthLog::default(),
            lcu_runes,
            cache_ttl: DEFAULT_META_CACHE_TTL,
        }
    }

    #[must_use]
    pub fn with_lcu_runes(mut self, lcu_runes: Arc<dyn LcuRuneProvider>) -> Self {
        self.lcu_runes = lcu_runes;
        self
    }

    #[must_use]
    pub const fn with_cache_ttl(mut self, ttl: Duration) -> Self {
        self.cache_ttl = ttl;
        self
    }

    pub async fn fetch_matchups(
        &self,
        champion_id: u32,
        role: LaneRole,
        elo: EloBracket,
    ) -> Result<ChampionMatchups, CoreError> {
        if let Some(snap) = self.snapshot.loaded()
            && let Some(matchups) = snap.lookup_matchups(champion_id, role, elo)
        {
            return Ok(matchups);
        }
        self.opgg.fetch_matchups(champion_id, role, elo).await
    }

    pub async fn fetch_aram_win_rates(&self) -> Result<BTreeMap<u32, WinRateStat>, CoreError> {
        if let Some(snap) = self.snapshot.loaded()
            && !snap.aram_win_rates.is_empty()
        {
            return Ok(snap.aram_win_rates.clone());
        }
        self.opgg.fetch_aram_win_rates().await
    }

    #[must_use]
    pub fn cache_path_for(&self, query: &MetaQuery) -> PathBuf {
        let safe_patch = sanitize_patch_slug(&query.patch);
        let opp_suffix = query
            .opponent_id
            .map_or_else(String::new, |opp| format!("_vs_{opp}"));
        let filename = format!(
            "meta_{safe_patch}_{}_{}_{}{opp_suffix}.json",
            query.champion_id,
            query.role.cache_slug(),
            elo_tier_slug(query.elo),
        );
        self.cache_dir.join(filename)
    }

    pub async fn resolve_meta(
        &self,
        query: &MetaQuery,
        db: Option<&PatchDatabase>,
    ) -> MetaBuildData {
        let cacheable_query = can_disk_cache_query(query, db);
        let cache_path = self.cache_path_for(query);
        let stale_fallback = if cacheable_query {
            match load_meta_cache(&cache_path, self.cache_ttl) {
                CachedMeta::Fresh(cached) => return cached,
                CachedMeta::Stale(stale) => Some(stale),
                CachedMeta::Miss => None,
            }
        } else {
            None
        };

        if let Some(from_snapshot) = self.resolve_from_snapshot(query, db).await {
            return from_snapshot;
        }

        let (opgg_res, lola_res, augment_synergies) = tokio::join!(
            self.opgg.fetch_meta(query),
            self.lolalytics.fetch_meta(query),
            self.augment_synergies(query, db)
        );

        self.health.record("OP.GG", &opgg_res);
        self.health.record("Lolalytics", &lola_res);
        let stale_synergies = stale_fallback
            .as_ref()
            .map(|stale| stale.augment_synergies.clone())
            .filter(|synergies| has_augment_stats(synergies));
        let mut resolved = self
            .combine_providers((opgg_res, lola_res), stale_fallback, query, db)
            .await;
        let effective = match resolved.source {
            MetaSource::LcuFallback | MetaSource::LocalPreset => ResolutionSource::Fallback,
            _ => ResolutionSource::Scraping,
        };
        self.health.record_source(effective);

        let augments_ready = query.role != LaneRole::AramMayhem || augment_synergies.is_some();
        if query.role.is_aram_like() {
            resolved.augment_synergies = augment_synergies
                .or(stale_synergies)
                .unwrap_or_else(|| synergies_for(&query.champion_key, db));
        }

        if cacheable_query
            && augments_ready
            && resolved.source == MetaSource::Composite
            && resolved.schema_version >= META_CACHE_SCHEMA_VERSION
        {
            let serialized_ok = serde_json::to_string(&resolved);
            if let Ok(payload) = serialized_ok {
                let _ = crate::write_atomic(&cache_path, &payload);
            }
        }

        resolved
    }

    #[must_use]
    pub fn provider_health(&self) -> Vec<ProviderHealth> {
        self.health.snapshot()
    }

    #[must_use]
    pub fn health_report(&self) -> MetaHealthReport {
        self.health.report()
    }

    async fn resolve_from_snapshot(
        &self,
        query: &MetaQuery,
        db: Option<&PatchDatabase>,
    ) -> Option<MetaBuildData> {
        let snap = self
            .snapshot
            .get_for_patch(&query.patch, self.cache_ttl, &self.health)
            .await?;
        let mut data = snap.lookup(query)?;
        if data.source == MetaSource::Lolalytics {
            data = enrich_with_fallback(data, query, db, self.lcu_runes.as_ref());
        }
        if query.role.is_aram_like() && data.augment_synergies.is_empty() {
            data.augment_synergies = synergies_for(&query.champion_key, db);
        }
        self.health.record_source(ResolutionSource::Snapshot);
        Some(data)
    }

    async fn fetch_ugg(&self, query: &MetaQuery) -> Option<MetaBuildData> {
        let result = self.ugg.fetch_meta(query).await;
        self.health.record("U.GG", &result);
        result.ok()
    }

    async fn combine_providers(
        &self,
        results: (
            Result<MetaBuildData, CoreError>,
            Result<MetaBuildData, CoreError>,
        ),
        stale: Option<MetaBuildData>,
        query: &MetaQuery,
        db: Option<&PatchDatabase>,
    ) -> MetaBuildData {
        let usable_stale = stale
            .as_ref()
            .is_some_and(|data| data.schema_version >= META_CACHE_SCHEMA_VERSION);
        match results {
            (Ok(opgg_data), Ok(lola_data)) => merge_opgg_and_lolalytics(opgg_data, lola_data),
            (Ok(opgg_data), Err(_)) => match stale.filter(|_| usable_stale) {
                Some(stale) => merge_partial_with_stale(opgg_data, stale, MetaSource::OpGg),
                None => opgg_data,
            },
            (Err(_), Ok(lola_data)) => match stale.filter(|_| usable_stale) {
                Some(stale) => merge_partial_with_stale(stale, lola_data, MetaSource::Lolalytics),
                None => match self.fetch_ugg(query).await {
                    Some(ugg_data) => {
                        merge_partial_with_stale(ugg_data, lola_data, MetaSource::Ugg)
                    }
                    None => enrich_with_fallback(lola_data, query, db, self.lcu_runes.as_ref()),
                },
            },
            (Err(_), Err(_)) => match stale {
                Some(stale) if usable_stale => stale,
                other => self
                    .fetch_ugg(query)
                    .await
                    .or(other)
                    .unwrap_or_else(|| build_fallback_meta(query, db, self.lcu_runes.as_ref())),
            },
        }
    }

    async fn augment_synergies(
        &self,
        query: &MetaQuery,
        db: Option<&PatchDatabase>,
    ) -> Option<Vec<AugmentSynergy>> {
        let database = db.filter(|_| query.role == LaneRole::AramMayhem)?;
        let stats = self
            .opgg
            .fetch_mayhem_augments(&query.champion_key)
            .await
            .ok()?;
        Some(synergies_from_stats(&stats, database)).filter(|found| !found.is_empty())
    }
}

fn can_disk_cache_query(query: &MetaQuery, db: Option<&PatchDatabase>) -> bool {
    let concrete_patch =
        !query.patch.is_empty() && query.patch != "latest" && query.patch != "offline";
    concrete_patch && (!query.role.is_aram_like() || db.is_some())
}

#[must_use]
pub fn merge_opgg_and_lolalytics(mut opgg: MetaBuildData, lola: MetaBuildData) -> MetaBuildData {
    opgg.schema_version = META_CACHE_SCHEMA_VERSION;
    opgg.source = MetaSource::Composite;
    opgg.baseline_win_rate = lola.baseline_win_rate;
    opgg.ranking = opgg.ranking.or(lola.ranking);
    for (slot, stats) in lola.slot_priors {
        let _ = opgg.slot_priors.insert(slot, stats);
    }
    if opgg.rune_pages.is_empty() && !lola.rune_pages.is_empty() {
        opgg.rune_pages = lola.rune_pages;
        opgg.rune_page = opgg.rune_pages.first().cloned();
    }
    merge_build_variants(&mut opgg, lola.build_variants);
    if opgg.core_items.is_empty() {
        opgg.core_items = opgg
            .build_variants
            .first()
            .map_or(lola.core_items, |v| v.core_items.clone());
    }
    opgg
}

fn merge_build_variants(target: &mut MetaBuildData, extras: Vec<BuildVariant>) {
    for mut variant in extras {
        if target.build_variants.len() >= 3 {
            break;
        }
        if target
            .build_variants
            .iter()
            .any(|existing| existing.core_items == variant.core_items)
        {
            continue;
        }
        if variant.starter_items.is_empty() {
            variant.starter_items.clone_from(&target.starter_items);
        }
        if variant.summoner_spells.is_none() {
            variant.summoner_spells = target.summoner_spells;
        }
        let idx = target.build_variants.len();
        variant.label = if idx == 0 {
            String::from("Recommandé")
        } else {
            format!("Alternative #{}", idx + 1)
        };
        target.build_variants.push(variant);
    }
}

fn merge_partial_with_stale(
    opgg: MetaBuildData,
    lola: MetaBuildData,
    source: MetaSource,
) -> MetaBuildData {
    let mut merged = merge_opgg_and_lolalytics(opgg, lola);
    merged.source = source;
    merged
}

fn enrich_with_fallback(
    mut lola: MetaBuildData,
    query: &MetaQuery,
    db: Option<&PatchDatabase>,
    lcu: &dyn LcuRuneProvider,
) -> MetaBuildData {
    let fb = build_fallback_meta(query, db, lcu);
    if lola.rune_pages.is_empty() {
        lola.rune_pages = fb.rune_pages;
    }
    if lola.rune_page.is_none() {
        lola.rune_page = lola.rune_pages.first().cloned().or(fb.rune_page);
    }
    if lola.starter_items.is_empty() {
        lola.starter_items = fb.starter_items;
    }
    if lola.core_items.is_empty() {
        lola.core_items = fb.core_items;
    }
    if lola.skill_priority.is_empty() {
        lola.skill_priority = fb.skill_priority;
    }
    if lola.summoner_spells.is_none() {
        lola.summoner_spells = fb.summoner_spells;
    }
    for variant in &mut lola.build_variants {
        if variant.starter_items.is_empty() {
            variant.starter_items.clone_from(&lola.starter_items);
        }
        if variant.summoner_spells.is_none() {
            variant.summoner_spells = lola.summoner_spells;
        }
    }
    if lola.build_variants.is_empty() {
        lola.build_variants = fb.build_variants;
    }
    lola
}

enum CachedMeta {
    Fresh(MetaBuildData),
    Stale(MetaBuildData),
    Miss,
}

fn load_meta_cache(path: &Path, ttl: Duration) -> CachedMeta {
    let Ok(raw) = fs::read_to_string(path) else {
        return CachedMeta::Miss;
    };
    let Ok(mut data) = serde_json::from_str::<MetaBuildData>(&raw) else {
        return CachedMeta::Miss;
    };
    let legacy = data.schema_version < META_CACHE_SCHEMA_VERSION;
    if data.rune_pages.is_empty()
        && let Some(page) = data.rune_page.clone()
    {
        data.rune_pages.push(page);
    }
    if data.build_variants.is_empty() && !data.core_items.is_empty() {
        let boots: Vec<u32> = data
            .slot_priors
            .get(&ItemSlot::Boots)
            .map_or_default(|list| list.iter().take(2).map(|st| st.item_id).collect());
        data.build_variants.push(BuildVariant {
            label: String::from("Recommandé"),
            starter_items: data.starter_items.clone(),
            boots_items: boots,
            core_items: data.core_items.clone(),
            summoner_spells: data.summoner_spells,
            win_rate: data.baseline_win_rate,
            pick_rate: 0.0,
            games: 0,
            score: weighted_meta_score(data.baseline_win_rate, 0.0, 0, data.baseline_win_rate),
        });
    }
    if !legacy && is_file_fresh(path, ttl) {
        CachedMeta::Fresh(data)
    } else {
        CachedMeta::Stale(data)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::{MetaService, can_disk_cache_query};
    use crate::config::EloBracket;
    use crate::data::types::{
        AramBalanceModifiers, AugmentEntry, AugmentRarity, ChampionArchetype, ChampionBaseStats,
        ChampionProfile, DamageProfile, PatchDatabase, ScalingCurve,
    };
    use crate::error::CoreError;
    use crate::http::{BoxFuture, HttpClient};
    use crate::meta::fallback::LcuRuneProvider;
    use crate::meta::health::{HealthStatus, ResolutionSource};
    use crate::meta::lolalytics::LolalyticsProvider;
    use crate::meta::mayhem::synergies_for;
    use crate::meta::opgg::OpGgProvider;
    use crate::meta::snapshot::{
        MetaSnapshot, SNAPSHOT_SCHEMA_VERSION, SNAPSHOT_URL, encode_gzip, snapshot_key,
        unix_now_secs,
    };
    use crate::meta::types::{
        ChampionMatchups, CounterMatchup, DEFAULT_BAYESIAN_PRIOR_WEIGHT, ItemSlot, LaneRole,
        META_CACHE_SCHEMA_VERSION, MetaQuery, MetaSource, RunePageRecommendation, SkillKey,
        WinRateStat, bayesian_smooth_win_rate,
    };
    use crate::meta::ugg::UggProvider;

    #[derive(Debug)]
    struct CountingStubHttp {
        routes: BTreeMap<String, String>,
        bytes_routes: BTreeMap<String, Vec<u8>>,
        delay: std::time::Duration,
        calls: AtomicUsize,
    }

    impl CountingStubHttp {
        fn new(routes: BTreeMap<String, String>) -> Self {
            Self {
                routes,
                bytes_routes: BTreeMap::new(),
                delay: std::time::Duration::ZERO,
                calls: AtomicUsize::new(0),
            }
        }

        fn with_bytes(mut self, url: &str, bytes: Vec<u8>) -> Self {
            let _ = self.bytes_routes.insert(url.to_owned(), bytes);
            self
        }

        const fn with_delay(mut self, delay: std::time::Duration) -> Self {
            self.delay = delay;
            self
        }
    }

    impl HttpClient for CountingStubHttp {
        fn get_text<'a>(&'a self, url: &'a str) -> BoxFuture<'a, Result<String, CoreError>> {
            let _ = self.calls.fetch_add(1, Ordering::Relaxed);
            let delay = self.delay;
            let reply = self
                .routes
                .get(url)
                .cloned()
                .ok_or_else(|| CoreError::Http {
                    url: url.to_owned(),
                    message: String::from("erreur réseau simulée"),
                });
            Box::pin(async move {
                if !delay.is_zero() {
                    tokio::time::sleep(delay).await;
                }
                reply
            })
        }

        fn get_bytes<'a>(&'a self, url: &'a str) -> BoxFuture<'a, Result<Vec<u8>, CoreError>> {
            let _ = self.calls.fetch_add(1, Ordering::Relaxed);
            let delay = self.delay;
            let reply = self
                .bytes_routes
                .get(url)
                .cloned()
                .or_else(|| self.routes.get(url).map(|text| text.as_bytes().to_vec()))
                .ok_or_else(|| CoreError::Http {
                    url: url.to_owned(),
                    message: String::from("erreur réseau simulée"),
                });
            Box::pin(async move {
                if !delay.is_zero() {
                    tokio::time::sleep(delay).await;
                }
                reply
            })
        }
    }

    #[derive(Debug)]
    struct StubLcuRunes;

    impl LcuRuneProvider for StubLcuRunes {
        fn recommended_runes(&self, _query: &MetaQuery) -> Option<RunePageRecommendation> {
            Some(RunePageRecommendation {
                name: String::from("LCU Recommandé — Ahri"),
                primary_style_id: 8100,
                sub_style_id: 8200,
                selected_perk_ids: vec![8112, 8139, 8140, 8106, 8210, 8226],
                stat_shard_ids: vec![5005, 5008, 5001],
                win_rate: 0.51,
                pick_rate: 0.65,
                games: 400,
                score: 0.55,
                matchup_specific: false,
            })
        }
    }

    fn sample_query(role: LaneRole, opponent_id: Option<u32>) -> MetaQuery {
        MetaQuery {
            patch: String::from("16.23.1"),
            champion_id: 103,
            champion_key: String::from("Ahri"),
            role,
            elo: EloBracket::EmeraldPlus,
            opponent_id,
        }
    }

    fn sample_opgg_json() -> String {
        String::from(
            r#"{
              "data": {
                "summary": {"average_stats": {"win_rate": 0.512}},
                "summoner_spells": [{"ids": [4, 14], "play": 9000, "win": 4600, "pick_rate": 0.72}],
                "starter_items": [{"ids": [1056, 2003], "play": 12000, "win": 6100, "pick_rate": 0.96}],
                "boots": [{"ids": [3020], "play": 7000, "win": 3650, "pick_rate": 0.58}],
                "core_items": [{"ids": [3118, 4645, 3157], "play": 5000, "win": 2650, "pick_rate": 0.25}],
                "last_items": [{"ids": [3089], "play": 2000, "win": 1180, "pick_rate": 0.14}],
                "rune_pages": [{
                  "builds": [{
                    "primary_page_id": 8100,
                    "secondary_page_id": 8200,
                    "primary_rune_ids": [8112, 8139, 8140, 8106],
                    "secondary_rune_ids": [8210, 8226],
                    "stat_mod_ids": [5005, 5008, 5001],
                    "play": 4911,
                    "win": 2568,
                    "pick_rate": 0.76
                  }]
                }],
                "skill_masteries": [{
                  "ids": ["Q", "W", "E"],
                  "builds": [{"order": ["W", "Q", "E", "Q", "Q", "R"]}]
                }],
                "counters": [
                  {"champion_id": 517, "play": 1500, "win": 690},
                  {"champion_id": 134, "play": 1200, "win": 620}
                ]
              }
            }"#,
        )
    }

    fn sample_lolalytics_html() -> String {
        String::from(
            r#"<!doctype html><html><script type="qwik/json">{
              "objs": [
                {"avgWr": "1", "boots": "2", "item1": "5", "item2": "8", "item3": "b"},
                51.5,
                ["3", "4"],
                [3020, 53.6, 56.2, 88532, 13],
                [3111, 51.1, 10.6, 16692, 13],
                ["6", "7"],
                [3118, 53.0, 62.5, 98502, 11],
                [3100, 65.0, 0.12, 12, 12],
                ["9"],
                [4645, 52.8, 36.5, 57441, 20],
                0,
                ["c"],
                [3157, 56.4, 21.3, 33545, 27]
              ]
            }</script></html>"#,
        )
    }

    fn champ_fix(
        id: u32,
        key: &str,
        archetype: ChampionArchetype,
        physical: f32,
        magic: f32,
    ) -> ChampionProfile {
        ChampionProfile {
            id,
            key: String::from(key),
            name: String::from(key),
            archetypes: vec![archetype],
            primary_role: None,
            damage_profile: DamageProfile {
                physical,
                magic,
                true_dmg: 0.02,
            },
            scaling: ScalingCurve::default(),
            aram_modifiers: AramBalanceModifiers::default(),
            base_stats: ChampionBaseStats::default(),
        }
    }

    fn aug_fix(
        id: u32,
        api_name: &str,
        name: &str,
        rarity: AugmentRarity,
        desc: &str,
    ) -> AugmentEntry {
        AugmentEntry {
            id,
            api_name: String::from(api_name),
            name: String::from(name),
            rarity,
            description: String::from(desc),
            tags: Vec::new(),
            is_aram_mayhem: true,
            icon: String::new(),
        }
    }

    fn sample_mayhem_db() -> PatchDatabase {
        let champions = BTreeMap::from([
            (
                222,
                champ_fix(222, "Jinx", ChampionArchetype::Marksman, 0.88, 0.10),
            ),
            (
                103,
                champ_fix(103, "Ahri", ChampionArchetype::Mage, 0.15, 0.83),
            ),
        ]);
        let augments = BTreeMap::from([
            (
                1,
                aug_fix(
                    1,
                    "ARAM_JeweledGauntlet",
                    "Gantelet précieux",
                    AugmentRarity::Prismatic,
                    "Vos compétences peuvent infliger des coups critiques. +25% chances de coup critique.",
                ),
            ),
            (
                2,
                aug_fix(
                    2,
                    "ARAM_TapDancer",
                    "Danse effrénée",
                    AugmentRarity::Prismatic,
                    "Vos attaques vous octroient vitesse de déplacement et vitesse d'attaque.",
                ),
            ),
            (
                3,
                aug_fix(
                    3,
                    "ARAM_ADAPt",
                    "Adaptation",
                    AugmentRarity::Silver,
                    "Convertit les dégâts d'attaque bonus en puissance bonus.",
                ),
            ),
        ]);
        PatchDatabase {
            patch: String::from("16.23.1"),
            locale: String::from("fr_FR"),
            complete: true,
            items: BTreeMap::new(),
            champions,
            augments,
        }
    }

    #[test]
    fn bayesian_smoothing_shrinks_small_samples_toward_prior() {
        let noisy_small = bayesian_smooth_win_rate(0.65, 12, 0.515, DEFAULT_BAYESIAN_PRIOR_WEIGHT);
        let solid_large =
            bayesian_smooth_win_rate(0.53, 98_502, 0.515, DEFAULT_BAYESIAN_PRIOR_WEIGHT);
        assert!(noisy_small < 0.525);
        assert!(solid_large > noisy_small);
        assert!((solid_large - 0.53).abs() < 0.002);
    }

    #[test]
    fn lolalytics_url_maps_monkey_king_to_wukong() {
        let mut wukong = sample_query(LaneRole::Jungle, None);
        wukong.champion_id = 62;
        wukong.champion_key = String::from("MonkeyKing");
        assert_eq!(
            LolalyticsProvider::build_url(&wukong),
            "https://lolalytics.com/lol/wukong/build/?lane=jungle&tier=emerald_plus"
        );
    }

    #[test]
    fn mayhem_scoring_separates_spell_crit_from_marksman_augments() {
        let db = sample_mayhem_db();
        let jinx = synergies_for("Jinx", Some(&db));
        assert_eq!(jinx[0].api_name, "ARAM_TapDancer");
        let jinx_jg = jinx
            .iter()
            .find(|a| a.api_name == "ARAM_JeweledGauntlet")
            .map(|a| a.synergy_score);
        let ahri = synergies_for("Ahri", Some(&db));
        let ahri_jg = ahri
            .iter()
            .find(|a| a.api_name == "ARAM_JeweledGauntlet")
            .map(|a| a.synergy_score);
        assert!(ahri_jg > jinx_jg);
    }

    #[test]
    fn opgg_late_items_exclude_picks_already_counted_in_core() -> Result<(), CoreError> {
        let raw = r#"{"data":{
            "core_items":[{"ids":[3118,4645,3157],"play":500,"win":260,"pick_rate":0.5}],
            "last_items":[
                {"ids":[4645],"play":400,"win":210,"pick_rate":0.4},
                {"ids":[3089],"play":300,"win":160,"pick_rate":0.3}
            ]}}"#;
        let meta = OpGgProvider::parse_response(raw, &sample_query(LaneRole::Mid, None))?;
        let late: Vec<u32> = meta.slot_priors[&ItemSlot::Slot4]
            .iter()
            .map(|stat| stat.item_id)
            .collect();
        assert_eq!(late, [3089]);
        Ok(())
    }

    #[test]
    fn opgg_ranking_ignored_when_champion_is_served_at_another_role() -> Result<(), CoreError> {
        let raw = r#"{"data":{"summary":{
            "average_stats":{"tier":1,"rank":1,"play":356068},
            "positions":[{"name":"MID"}]
        }}}"#;
        let top = OpGgProvider::parse_response(raw, &sample_query(LaneRole::Top, None))?;
        assert!(top.ranking.is_none());
        let mid = OpGgProvider::parse_response(raw, &sample_query(LaneRole::Mid, None))?;
        assert_eq!(mid.ranking.map(|ranking| ranking.tier), Some(1));
        let aram = r#"{"data":{"summary":{
            "positions":null,
            "average_stats":{"tier":2,"rank":21,"play":119014}
        }}}"#;
        let aram = OpGgProvider::parse_response(aram, &sample_query(LaneRole::AramMayhem, None))?;
        let ranking = aram.ranking;
        assert_eq!(ranking.as_ref().map(|r| r.tier), Some(2));
        assert_eq!(ranking.map(|r| r.rank), Some(21));
        Ok(())
    }

    #[tokio::test]
    async fn composite_merges_opgg_and_lolalytics_and_caches_per_patch() -> Result<(), CoreError> {
        let dir = tempfile::tempdir()?;
        let query = sample_query(LaneRole::Mid, Some(134));
        let mut routes = BTreeMap::new();
        let _ = routes.insert(OpGgProvider::build_url(&query), sample_opgg_json());
        let _ = routes.insert(
            LolalyticsProvider::build_url(&query),
            sample_lolalytics_html(),
        );

        let http = Arc::new(CountingStubHttp::new(routes));
        let http_dyn: Arc<dyn HttpClient> = Arc::<CountingStubHttp>::clone(&http);
        let service = MetaService::new(dir.path().to_path_buf(), http_dyn);

        let meta = service.resolve_meta(&query, None).await;
        assert_eq!(meta.source, MetaSource::Composite);
        assert_eq!(meta.core_items, vec![3118, 4645, 3157]);
        assert_eq!(
            meta.skill_priority,
            vec![SkillKey::Q, SkillKey::W, SkillKey::E]
        );
        assert_eq!(meta.summoner_spells, Some([4, 14]));
        assert!(meta.rune_page.as_ref().is_some_and(|r| r.matchup_specific));
        assert_eq!(meta.counters.first().map(|c| c.champion_id), Some(517));

        let slot1 = meta
            .slot_priors
            .get(&ItemSlot::Slot1)
            .ok_or(CoreError::OfflineCacheUnavailable)?;
        assert_eq!(slot1[0].item_id, 3118);
        assert!(slot1[0].smoothed_win_rate > slot1[1].smoothed_win_rate);

        let calls_after_first = http.calls.load(Ordering::Relaxed);
        let cached = service.resolve_meta(&query, None).await;
        assert_eq!(cached.core_items, meta.core_items);
        assert_eq!(http.calls.load(Ordering::Relaxed), calls_after_first);
        Ok(())
    }

    #[tokio::test]
    async fn aram_augment_scores_come_from_opgg_mayhem_page() -> Result<(), CoreError> {
        let dir = tempfile::tempdir()?;
        let query = sample_query(LaneRole::AramMayhem, None);
        let page = r#"<script>self.__next_f.push([1,"a:{\"data\":[]}\n"])</script><script>self.__next_f.push([1,"46:[\"$\",{\"data\":[{\"id\":3,\"tier\":0,\"performance\":92.31,"])</script><script>self.__next_f.push([1,"\"popular\":2.21,\"name\":\"ADAPt\",\"desc\":\"a \\\"b\\\"\"},{\"id\":2,\"tier\":5,\"performance\":170,\"popular\":0,\"name\":\"Tap Dancer\"}]}]\n"])</script>"#;
        let db = sample_mayhem_db();
        let service = |routes: &BTreeMap<String, String>| {
            MetaService::new(
                dir.path().to_path_buf(),
                Arc::new(CountingStubHttp::new(routes.clone())),
            )
            .with_cache_ttl(std::time::Duration::ZERO)
        };
        let mut routes = BTreeMap::from([
            (OpGgProvider::build_url(&query), sample_opgg_json()),
            (
                LolalyticsProvider::build_url(&query),
                sample_lolalytics_html(),
            ),
        ]);
        let without_page = service(&routes);
        let heuristic = without_page.resolve_meta(&query, Some(&db)).await;
        assert_eq!(heuristic.source, MetaSource::Composite);
        assert!(!without_page.cache_path_for(&query).exists());

        let _ = routes.insert(
            OpGgProvider::mayhem_augments_url(&query.champion_key),
            String::from(page),
        );
        let meta = service(&routes).resolve_meta(&query, Some(&db)).await;
        let ranked: Vec<&str> = meta
            .augment_synergies
            .iter()
            .map(|syn| syn.api_name.as_str())
            .collect();
        assert_eq!(ranked, ["ARAM_ADAPt", "ARAM_TapDancer"]);
        assert!(meta.augment_synergies[0].reason.starts_with("N° 1/"));

        let offline = service(&BTreeMap::new())
            .resolve_meta(&query, Some(&db))
            .await;
        assert_eq!(offline.augment_synergies, meta.augment_synergies);
        Ok(())
    }

    #[tokio::test]
    async fn partial_and_latest_queries_do_not_poison_disk_cache() -> Result<(), CoreError> {
        let dir = tempfile::tempdir()?;
        let query = sample_query(LaneRole::Mid, None);
        let mut routes = BTreeMap::new();
        let _ = routes.insert(
            LolalyticsProvider::build_url(&query),
            sample_lolalytics_html(),
        );
        let http = Arc::new(CountingStubHttp::new(routes));
        let service = MetaService::new(dir.path().to_path_buf(), http);

        let partial = service.resolve_meta(&query, None).await;
        assert_eq!(partial.source, MetaSource::Lolalytics);
        assert!(partial.rune_page.is_some());
        assert!(!service.cache_path_for(&query).exists());

        let mut latest_query = query.clone();
        latest_query.patch = String::from("latest");
        assert!(!can_disk_cache_query(&latest_query, None));
        let _ = service.resolve_meta(&latest_query, None).await;
        assert!(!service.cache_path_for(&latest_query).exists());

        let mut offline_query = query;
        offline_query.patch = String::from("offline");
        assert!(!can_disk_cache_query(&offline_query, None));
        let _ = service.resolve_meta(&offline_query, None).await;
        assert!(!service.cache_path_for(&offline_query).exists());
        Ok(())
    }

    #[tokio::test]
    async fn fallback_uses_lcu_runes_and_presets_when_external_providers_fail()
    -> Result<(), CoreError> {
        let dir = tempfile::tempdir()?;
        let http = Arc::new(CountingStubHttp::new(BTreeMap::new()));
        let service =
            MetaService::new(dir.path().to_path_buf(), http).with_lcu_runes(Arc::new(StubLcuRunes));

        let query = sample_query(LaneRole::AramMayhem, None);
        let fallback = service.resolve_meta(&query, None).await;
        assert_eq!(fallback.source, MetaSource::LcuFallback);
        assert_ne!(fallback.core_items.len(), 0);
        assert!(fallback.slot_priors.contains_key(&ItemSlot::Boots));
        assert!(
            fallback
                .rune_page
                .as_ref()
                .is_some_and(|r| r.name.contains("LCU Recommandé"))
        );
        assert_ne!(fallback.augment_synergies.len(), 0);
        Ok(())
    }

    #[tokio::test]
    async fn expired_meta_cache_refreshes_online_and_serves_stale_when_offline()
    -> Result<(), CoreError> {
        let dir = tempfile::tempdir()?;
        let query = sample_query(LaneRole::Mid, None);
        let mut routes = BTreeMap::new();
        let _ = routes.insert(OpGgProvider::build_url(&query), sample_opgg_json());
        let _ = routes.insert(
            LolalyticsProvider::build_url(&query),
            sample_lolalytics_html(),
        );
        let online_http = Arc::new(CountingStubHttp::new(routes));
        let online = MetaService::new(
            dir.path().to_path_buf(),
            Arc::<CountingStubHttp>::clone(&online_http),
        )
        .with_cache_ttl(std::time::Duration::ZERO);

        let first = online.resolve_meta(&query, None).await;
        assert_eq!(first.source, MetaSource::Composite);
        let after_first = online_http.calls.load(Ordering::Relaxed);

        let refreshed = online.resolve_meta(&query, None).await;
        assert_eq!(refreshed.source, MetaSource::Composite);
        assert!(online_http.calls.load(Ordering::Relaxed) > after_first);

        let offline = MetaService::new(
            dir.path().to_path_buf(),
            Arc::new(CountingStubHttp::new(BTreeMap::new())),
        )
        .with_cache_ttl(std::time::Duration::ZERO);
        let stale = offline.resolve_meta(&query, None).await;
        assert_eq!(stale.source, MetaSource::Composite);
        assert_eq!(stale.core_items, first.core_items);

        let mut lola_only_routes = BTreeMap::new();
        let _ = lola_only_routes.insert(
            LolalyticsProvider::build_url(&query),
            sample_lolalytics_html(),
        );
        let partial = MetaService::new(
            dir.path().to_path_buf(),
            Arc::new(CountingStubHttp::new(lola_only_routes)),
        )
        .with_cache_ttl(std::time::Duration::ZERO);
        let merged = partial.resolve_meta(&query, None).await;
        assert_eq!(merged.source, MetaSource::Lolalytics);
        assert_eq!(merged.summoner_spells, Some([4, 14]));
        assert_eq!(merged.counters.first().map(|c| c.champion_id), Some(517));
        Ok(())
    }

    #[test]
    fn matchups_are_not_truncated_and_aram_stats_skip_null_entries() -> Result<(), CoreError> {
        let counters: Vec<String> = (1..=15)
            .map(|id| format!(r#"{{"champion_id":{id},"play":100,"win":45}}"#))
            .collect();
        let raw = format!(
            r#"{{"data":{{"summary":{{"average_stats":{{"win_rate":0.5,"play":9000}}}},"counters":[{}]}}}}"#,
            counters.join(",")
        );
        let matchups = OpGgProvider::parse_matchups(&raw, 103)?;
        assert_eq!((matchups.matchups.len(), matchups.games), (15, 9000));
        assert!(matchups.matchups.iter().all(|m| m.win_rate < 0.5));

        let aram = OpGgProvider::parse_aram_win_rates(
            r#"{"data":[{"id":1,"average_stats":{"play":500,"win_rate":0.53}},{"id":2,"average_stats":null}]}"#,
        )?;
        assert_eq!(aram.len(), 1);
        assert_eq!(aram.get(&1).map(|stat| stat.games), Some(500));
        Ok(())
    }

    fn multi_opgg_payload() -> &'static str {
        r#"{
          "data": {
            "summary": {"average_stats": {"win_rate": 0.54}},
            "summoner_spells": [
              {"ids": [4, 12], "play": 1, "win": 1, "pick_rate": 0.01},
              {"ids": [4, 14], "play": 2000, "win": 1060, "pick_rate": 0.68}
            ],
            "starter_items": [
              {"ids": [1082], "play": 1, "win": 1, "pick_rate": 0.01},
              {"ids": [1036, 1036, 1056, 2003], "play": 900, "win": 560, "pick_rate": 0.006},
              {"ids": [1056, 2003], "play": 2000, "win": 1060, "pick_rate": 0.85}
            ],
            "boots": [
              {"ids": [3009], "play": 1, "win": 1, "pick_rate": 0.01},
              {"ids": [3020], "play": 2000, "win": 1060, "pick_rate": 0.62},
              {"ids": [3158], "play": 1500, "win": 780, "pick_rate": 0.28}
            ],
            "core_items": [
              {"ids": [3100, 3089, 3157], "play": 1, "win": 1, "pick_rate": 0.001},
              {"ids": [3118, 4645, 3157], "play": 2000, "win": 1060, "pick_rate": 0.42},
              {"ids": [6655, 4645, 3089], "play": 1400, "win": 730, "pick_rate": 0.28},
              {"ids": [6653, 3157, 3089], "play": 900, "win": 465, "pick_rate": 0.16}
            ],
            "rune_pages": [{"builds": [
              {"primary_page_id": 8200, "secondary_page_id": 8300, "primary_rune_ids": [8214, 8226, 8210, 8237], "secondary_rune_ids": [8304, 8345], "stat_mod_ids": [5005, 5008, 5001], "play": 1, "win": 1, "pick_rate": 0.001},
              {"primary_page_id": 8100, "secondary_page_id": 8200, "primary_rune_ids": [8112, 8139, 8140, 8106], "secondary_rune_ids": [8210, 8226], "stat_mod_ids": [5005, 5008, 5001], "play": 2000, "win": 1060, "pick_rate": 0.52},
              {"primary_page_id": 8200, "secondary_page_id": 8100, "primary_rune_ids": [8229, 8226, 8210, 8237], "secondary_rune_ids": [8139, 8106], "stat_mod_ids": [5005, 5008, 5001], "play": 1200, "win": 624, "pick_rate": 0.30},
              {"primary_page_id": 8000, "secondary_page_id": 8400, "primary_rune_ids": [8010, 9111, 9104, 8299], "secondary_rune_ids": [8473, 8451], "stat_mod_ids": [5005, 5008, 5001], "play": 700, "win": 360, "pick_rate": 0.15}
            ]}],
            "counters": [
              {"champion_id": 90, "play": 1, "win": 0},
              {"champion_id": 517, "play": 2000, "win": 940}
            ]
          }
        }"#
    }

    #[test]
    fn weighted_scoring_ranks_established_options_above_one_game_hundred_wr()
    -> Result<(), CoreError> {
        let query = sample_query(LaneRole::Mid, None);
        let parsed = OpGgProvider::parse_response(multi_opgg_payload(), &query)?;

        assert_eq!(parsed.rune_pages.len(), 3);
        assert_eq!(parsed.rune_pages[0].games, 2000);
        assert_eq!(parsed.rune_pages[0].primary_style_id, 8100);
        assert_ne!(parsed.rune_pages[0].name, parsed.rune_pages[1].name);

        assert_eq!(parsed.build_variants.len(), 3);
        assert_eq!(parsed.build_variants[0].core_items, vec![3118, 4645, 3157]);
        assert_eq!(parsed.build_variants[0].games, 2000);
        assert_eq!(parsed.starter_items, vec![1056, 2003]);
        assert_eq!(parsed.summoner_spells, Some([4, 14]));

        let slot1 = parsed
            .slot_priors
            .get(&ItemSlot::Slot1)
            .ok_or(CoreError::OfflineCacheUnavailable)?;
        assert_eq!(slot1[0].item_id, 3118);

        assert_eq!(parsed.counters[0].champion_id, 517);
        assert_eq!(parsed.counters[0].games, 2000);
        assert!(parsed.counters[0].score > parsed.counters[1].score);
        Ok(())
    }

    #[test]
    fn lolalytics_parses_multi_builds_and_multi_runes_with_weighted_score() -> Result<(), CoreError>
    {
        let html = r#"<!doctype html><html><script type="qwik/json">{
          "objs": [
            {"avgWr": "1", "boots": "2", "item1": "4", "item2": "8", "item3": "a", "runePages": "c"},
            51.0,
            ["3"],
            [3020, 53.0, 60.0, 5000, 12],
            ["5", "6", "7"],
            [3100, 100.0, 0.1, 1, 12],
            [3118, 53.0, 48.0, 2000, 11],
            [6655, 52.2, 31.0, 1400, 11],
            ["9"],
            [4645, 53.5, 42.0, 1900, 18],
            ["b"],
            [3157, 55.0, 28.0, 1300, 25],
            ["d", "e"],
            [8200, 8300, [8214, 8226, 8210, 8237, 8304, 8345], [5005, 5008, 5001], 100.0, 0.1, 1],
            [8100, 8200, [8112, 8139, 8140, 8106, 8210, 8226], [5005, 5008, 5001], 53.0, 55.0, 2000]
          ]
        }</script></html>"#;
        let query = sample_query(LaneRole::Mid, None);
        let parsed = LolalyticsProvider::parse_html(html, &query)?;

        assert_eq!(parsed.build_variants.len(), 3);
        assert_eq!(parsed.build_variants[0].core_items, vec![3118, 4645, 3157]);
        assert_eq!(parsed.build_variants[1].core_items, vec![6655, 4645, 3157]);
        assert_eq!(parsed.rune_pages.len(), 2);
        assert_eq!(parsed.rune_pages[0].primary_style_id, 8100);
        assert_eq!(parsed.rune_pages[0].games, 2000);
        assert!(parsed.rune_pages[1].pick_rate < 0.01);
        Ok(())
    }

    #[tokio::test]
    async fn legacy_v1_meta_cache_migrates_offline_and_refreshes_online() -> Result<(), CoreError> {
        let dir = tempfile::tempdir()?;
        let query = sample_query(LaneRole::AramMayhem, None);
        let offline = MetaService::new(
            dir.path().to_path_buf(),
            Arc::new(CountingStubHttp::new(BTreeMap::new())),
        );
        let cache_path = offline.cache_path_for(&query);
        let v1_json = r#"{
          "source": "composite",
          "patch": "16.23.1",
          "championId": 103,
          "role": "aramMayhem",
          "elo": "emeraldPlus",
          "opponentId": null,
          "baselineWinRate": 0.51,
          "starterItems": [1056],
          "coreItems": [3118, 4645],
          "slotPriors": {},
          "runePage": {
            "name": "OP.GG Ahri (mayhem)",
            "primaryStyleId": 8100,
            "subStyleId": 8200,
            "selectedPerkIds": [8112, 8139, 8140, 8106, 8210, 8226],
            "statShardIds": [5005, 5008, 5001],
            "winRate": 0.52,
            "pickRate": 0.6,
            "matchupSpecific": false
          },
          "skillPriority": ["Q", "W", "E"],
          "skillOrder": ["Q"],
          "summonerSpells": [4, 32],
          "counters": [],
          "augmentSynergies": []
        }"#;
        std::fs::write(&cache_path, v1_json)?;

        let db = sample_mayhem_db();
        let migrated = offline.resolve_meta(&query, Some(&db)).await;
        assert_eq!(migrated.rune_pages.len(), 1);
        assert_eq!(migrated.build_variants.len(), 1);
        assert!(migrated.build_variants[0].pick_rate.abs() < f32::EPSILON);
        assert_ne!(migrated.augment_synergies.len(), 0);

        let mut routes = BTreeMap::new();
        let _ = routes.insert(OpGgProvider::build_url(&query), sample_opgg_json());
        let _ = routes.insert(
            LolalyticsProvider::build_url(&query),
            sample_lolalytics_html(),
        );
        let online = MetaService::new(
            dir.path().to_path_buf(),
            Arc::new(CountingStubHttp::new(routes)),
        );
        let refreshed = online.resolve_meta(&query, Some(&db)).await;
        assert_eq!(refreshed.schema_version, META_CACHE_SCHEMA_VERSION);
        assert_eq!(refreshed.source, MetaSource::Composite);
        Ok(())
    }

    fn sample_ugg_json() -> String {
        String::from(
            r#"{"12":{"17":{"5":[[
              [100,55,8100,8200,[8112,8139,8140,8106,8210,8226]],
              [90,50,[4,14]],
              [80,44,[1056,2003]],
              [70,40,[3118,3158,3100]],
              [60,35,["W","Q","E","Q","Q","R"],"QWE"],
              [[[3157,10,18]],[[3089,4,6]],[]],
              [40,80],false,[95,50,["5005","5008","5001"]]],"ts"]}}}"#,
        )
    }

    #[tokio::test]
    async fn broken_opgg_is_reported_and_ugg_replaces_it() -> Result<(), CoreError> {
        let dir = tempfile::tempdir()?;
        let query = sample_query(LaneRole::Mid, None);
        let mut routes = BTreeMap::new();
        let _ = routes.insert(
            OpGgProvider::build_url(&query),
            String::from("{\"oups\": 1}"),
        );
        let _ = routes.insert(UggProvider::build_url(&query)?, sample_ugg_json());
        let service = MetaService::new(
            dir.path().to_path_buf(),
            Arc::new(CountingStubHttp::new(routes.clone())),
        );
        let only_ugg = service.resolve_meta(&query, None).await;
        assert_eq!(only_ugg.source, MetaSource::Ugg);
        assert_eq!(only_ugg.core_items, vec![3118, 3100, 3157]);
        let health = service.provider_health();
        let status_of = |name: &str| health.iter().find(|h| h.provider == name).map(|h| h.status);
        assert_eq!(status_of("OP.GG"), Some(HealthStatus::Broken));
        assert_eq!(status_of("Lolalytics"), Some(HealthStatus::Network));
        assert_eq!(status_of("U.GG"), Some(HealthStatus::Ok));

        let _ = routes.insert(
            LolalyticsProvider::build_url(&query),
            sample_lolalytics_html(),
        );
        let merged_service = MetaService::new(
            dir.path().to_path_buf(),
            Arc::new(CountingStubHttp::new(routes)),
        );
        let merged = merged_service.resolve_meta(&query, None).await;
        assert_eq!(merged.source, MetaSource::Ugg);
        assert!(!merged_service.cache_path_for(&query).exists());
        Ok(())
    }

    #[tokio::test]
    async fn ugg_is_not_fetched_when_opgg_works() -> Result<(), CoreError> {
        let dir = tempfile::tempdir()?;
        let query = sample_query(LaneRole::Mid, None);
        let mut routes = BTreeMap::new();
        let _ = routes.insert(OpGgProvider::build_url(&query), sample_opgg_json());
        let service = MetaService::new(
            dir.path().to_path_buf(),
            Arc::new(CountingStubHttp::new(routes)),
        );
        let _ = service.resolve_meta(&query, None).await;
        assert!(
            service
                .provider_health()
                .iter()
                .all(|h| h.provider != "U.GG")
        );
        Ok(())
    }

    fn sample_snapshot_fixture(patch: &str, age_secs: u64) -> Result<MetaSnapshot, CoreError> {
        let base_query = sample_query(LaneRole::Mid, None);
        let mut entry = OpGgProvider::parse_response(&sample_opgg_json(), &base_query)?;
        entry.source = MetaSource::Composite;
        let key = snapshot_key(103, LaneRole::Mid, EloBracket::EmeraldPlus);
        let matchup = ChampionMatchups {
            champion_id: 103,
            win_rate: 0.512,
            games: 9000,
            matchups: vec![CounterMatchup {
                champion_id: 517,
                win_rate: 0.46,
                pick_rate: 0.08,
                games: 1500,
                score: 0.45,
            }],
        };
        Ok(MetaSnapshot {
            schema_version: SNAPSHOT_SCHEMA_VERSION,
            patch: patch.to_owned(),
            generated_at: unix_now_secs().saturating_sub(age_secs),
            entries: BTreeMap::from([(key.clone(), entry)]),
            matchups: BTreeMap::from([(key, matchup)]),
            aram_win_rates: BTreeMap::from([(
                103,
                WinRateStat {
                    win_rate: 0.52,
                    games: 4000,
                },
            )]),
        })
    }

    #[tokio::test]
    async fn snapshot_serves_champ_select_without_scraping_any_provider() -> Result<(), CoreError> {
        let dir = tempfile::tempdir()?;
        let snap = sample_snapshot_fixture("16.23.1", 120)?;
        let http = Arc::new(
            CountingStubHttp::new(BTreeMap::new()).with_bytes(SNAPSHOT_URL, encode_gzip(&snap)?),
        );
        let service = MetaService::new(
            dir.path().to_path_buf(),
            Arc::<CountingStubHttp>::clone(&http),
        );

        let resolved = service
            .resolve_meta(&sample_query(LaneRole::Mid, Some(517)), None)
            .await;
        assert_eq!(resolved.source, MetaSource::Composite);
        assert_eq!(resolved.core_items, vec![3118, 4645, 3157]);
        assert_eq!(resolved.opponent_id, Some(517));

        let report = service.health_report();
        assert_eq!(report.active_source, Some(ResolutionSource::Snapshot));
        assert!(report.snapshot_age_secs.is_some_and(|age| age >= 120));
        assert_eq!(report.snapshot_patch.as_deref(), Some("16.23.1"));
        assert!(report.providers.iter().all(|p| p.provider == "Snapshot"));

        let matchups = service
            .fetch_matchups(103, LaneRole::Mid, EloBracket::EmeraldPlus)
            .await?;
        assert_eq!(
            (matchups.games, matchups.matchups[0].champion_id),
            (9000, 517)
        );
        let aram_wr = service.fetch_aram_win_rates().await?;
        assert_eq!(aram_wr.get(&103).map(|stat| stat.games), Some(4000));
        assert_eq!(http.calls.load(Ordering::Relaxed), 1);
        Ok(())
    }

    #[tokio::test]
    async fn mismatched_or_expired_snapshot_falls_back_to_scraping() -> Result<(), CoreError> {
        let dir = tempfile::tempdir()?;
        let query = sample_query(LaneRole::Mid, None);
        let entry = OpGgProvider::parse_response(&sample_opgg_json(), &query)?;
        let stale_snap = MetaSnapshot {
            schema_version: SNAPSHOT_SCHEMA_VERSION,
            patch: String::from("16.22.1"),
            generated_at: unix_now_secs(),
            entries: BTreeMap::from([(
                snapshot_key(103, LaneRole::Mid, EloBracket::EmeraldPlus),
                entry,
            )]),
            matchups: BTreeMap::new(),
            aram_win_rates: BTreeMap::new(),
        };
        let routes = BTreeMap::from([
            (OpGgProvider::build_url(&query), sample_opgg_json()),
            (
                LolalyticsProvider::build_url(&query),
                sample_lolalytics_html(),
            ),
        ]);
        let http = Arc::new(
            CountingStubHttp::new(routes).with_bytes(SNAPSHOT_URL, encode_gzip(&stale_snap)?),
        );
        let service = MetaService::new(dir.path().to_path_buf(), http);

        let resolved = service.resolve_meta(&query, None).await;
        assert_eq!(resolved.source, MetaSource::Composite);
        let report = service.health_report();
        assert_eq!(report.active_source, Some(ResolutionSource::Scraping));
        assert!(report.snapshot_age_secs.is_none());
        Ok(())
    }

    #[tokio::test]
    async fn concurrent_cold_start_downloads_snapshot_once_and_enriches_lolalytics_only()
    -> Result<(), CoreError> {
        let dir = tempfile::tempdir()?;
        let q1 = sample_query(LaneRole::Mid, Some(134));
        let q2 = MetaQuery {
            champion_id: 134,
            champion_key: String::from("Syndra"),
            opponent_id: None,
            ..q1.clone()
        };
        let ahri = OpGgProvider::parse_response(&sample_opgg_json(), &q1)?;
        let syndra = LolalyticsProvider::parse_html(&sample_lolalytics_html(), &q2)?;
        let snap = MetaSnapshot {
            schema_version: SNAPSHOT_SCHEMA_VERSION,
            patch: String::from("16.23.1"),
            generated_at: unix_now_secs().saturating_sub(30),
            entries: BTreeMap::from([
                (
                    snapshot_key(103, LaneRole::Mid, EloBracket::EmeraldPlus),
                    ahri,
                ),
                (
                    snapshot_key(134, LaneRole::Mid, EloBracket::EmeraldPlus),
                    syndra,
                ),
            ]),
            matchups: BTreeMap::new(),
            aram_win_rates: BTreeMap::new(),
        };
        let http = Arc::new(
            CountingStubHttp::new(BTreeMap::new())
                .with_bytes(SNAPSHOT_URL, encode_gzip(&snap)?)
                .with_delay(std::time::Duration::from_millis(40)),
        );
        let service = MetaService::new(
            dir.path().to_path_buf(),
            Arc::<CountingStubHttp>::clone(&http),
        );

        let (m1, m2) = tokio::join!(
            service.resolve_meta(&q1, None),
            service.resolve_meta(&q2, None)
        );
        assert_eq!(http.calls.load(Ordering::Relaxed), 1);
        assert_eq!(m1.core_items, vec![3118, 4645, 3157]);
        assert_ne!(m2.starter_items.len(), 0);
        assert!(m2.summoner_spells.is_some());
        assert_eq!(
            service.health_report().active_source,
            Some(ResolutionSource::Snapshot)
        );
        Ok(())
    }

    #[tokio::test]
    async fn offline_disk_snapshot_reports_age_and_patch_change_clears_it() -> Result<(), CoreError>
    {
        let dir = tempfile::tempdir()?;
        let query = sample_query(LaneRole::Mid, None);
        let entry = OpGgProvider::parse_response(&sample_opgg_json(), &query)?;
        let snap = MetaSnapshot {
            schema_version: SNAPSHOT_SCHEMA_VERSION,
            patch: String::from("16.23.1"),
            generated_at: unix_now_secs().saturating_sub(300),
            entries: BTreeMap::from([(
                snapshot_key(103, LaneRole::Mid, EloBracket::EmeraldPlus),
                entry,
            )]),
            matchups: BTreeMap::new(),
            aram_win_rates: BTreeMap::from([(
                103,
                WinRateStat {
                    win_rate: 0.53,
                    games: 2000,
                },
            )]),
        };
        std::fs::write(
            dir.path().join("meta-snapshot.json.gz"),
            encode_gzip(&snap)?,
        )?;

        let offline = MetaService::new(
            dir.path().to_path_buf(),
            Arc::new(CountingStubHttp::new(BTreeMap::new())),
        )
        .with_cache_ttl(std::time::Duration::ZERO);
        let from_disk = offline.resolve_meta(&query, None).await;
        assert_eq!(from_disk.core_items, vec![3118, 4645, 3157]);
        let report = offline.health_report();
        assert_eq!(report.active_source, Some(ResolutionSource::Snapshot));
        assert!(report.snapshot_age_secs.is_some_and(|age| age >= 300));
        assert_eq!(report.snapshot_patch.as_deref(), Some("16.23.1"));

        let mut next_patch = query;
        next_patch.patch = String::from("16.24.1");
        let _ = offline.resolve_meta(&next_patch, None).await;
        assert!(offline.health_report().snapshot_age_secs.is_none());
        assert!(offline.fetch_aram_win_rates().await.is_err());
        Ok(())
    }

    #[tokio::test]
    async fn corrupt_gzip_snapshot_reports_broken_and_falls_back_to_scraping()
    -> Result<(), CoreError> {
        let dir = tempfile::tempdir()?;
        let query = sample_query(LaneRole::Mid, None);
        let http = Arc::new(
            CountingStubHttp::new(BTreeMap::from([
                (OpGgProvider::build_url(&query), sample_opgg_json()),
                (
                    LolalyticsProvider::build_url(&query),
                    sample_lolalytics_html(),
                ),
            ]))
            .with_bytes(SNAPSHOT_URL, vec![0x1f, 0x8b, 0x08, 0x00, 0xff]),
        );
        let svc = MetaService::new(dir.path().to_path_buf(), http);
        let fallback = svc.resolve_meta(&query, None).await;
        assert_eq!(fallback.source, MetaSource::Composite);
        let snap_status = svc
            .provider_health()
            .into_iter()
            .find(|h| h.provider == "Snapshot")
            .map(|h| h.status);
        assert_eq!(snap_status, Some(HealthStatus::Broken));
        Ok(())
    }
}
