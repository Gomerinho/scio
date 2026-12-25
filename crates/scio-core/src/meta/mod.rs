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
use crate::meta::fallback::{build_fallback_meta, build_offline_meta};
use crate::meta::health::{HealthLog, MetaHealthReport, ProviderHealth, ResolutionSource};
use crate::meta::lolalytics::LolalyticsProvider;
use crate::meta::mayhem::{has_augment_stats, synergies_for, synergies_from_stats};
use crate::meta::opgg::OpGgProvider;
use crate::meta::snapshot::{MetaSnapshot, SnapshotStore};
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
    cache_ttl: Duration,
}

impl MetaService {
    #[must_use]
    pub fn new(cache_dir: PathBuf, http: Arc<dyn HttpClient>) -> Self {
        let snapshot = SnapshotStore::new(&cache_dir, Arc::clone(&http));
        let opgg = OpGgProvider::new(Arc::clone(&http));
        let ugg = UggProvider::new(Arc::clone(&http));
        let lolalytics: Arc<dyn MetaProvider> = Arc::new(LolalyticsProvider::new(http));
        Self {
            cache_dir,
            snapshot,
            opgg,
            lolalytics,
            ugg,
            health: HealthLog::default(),
            cache_ttl: DEFAULT_META_CACHE_TTL,
        }
    }

    #[must_use]
    pub const fn with_cache_ttl(mut self, ttl: Duration) -> Self {
        self.cache_ttl = ttl;
        self
    }

    #[must_use]
    pub fn with_snapshot_http(mut self, http: Arc<dyn HttpClient>) -> Self {
        self.snapshot.set_http(http);
        self
    }

    pub async fn preload(&self, patch: &str) {
        self.snapshot
            .preload(patch, self.cache_ttl, &self.health)
            .await;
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
            MetaSource::LocalPreset => ResolutionSource::Fallback,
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

    pub async fn snapshot_for(&self, patch: &str) -> Option<Arc<MetaSnapshot>> {
        self.snapshot
            .get_for_patch(patch, self.cache_ttl, &self.health)
            .await
    }

    async fn resolve_from_snapshot(
        &self,
        query: &MetaQuery,
        db: Option<&PatchDatabase>,
    ) -> Option<MetaBuildData> {
        let snap = self.snapshot_for(&query.patch).await?;
        let mut data = snap.lookup(query)?;
        if data.source == MetaSource::Lolalytics {
            data = enrich_with_fallback(data, query, db);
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
                    None => enrich_with_fallback(lola_data, query, db),
                },
            },
            (Err(_), Err(_)) => match stale {
                Some(stale) if usable_stale => stale,
                other => self
                    .fetch_ugg(query)
                    .await
                    .or(other)
                    .unwrap_or_else(|| build_offline_meta(query, db)),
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
) -> MetaBuildData {
    let fb = build_fallback_meta(query, db);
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
    use std::path::Path;
    use std::sync::Arc;
    use std::time::Duration;

    use super::{MetaService, can_disk_cache_query};
    use crate::config::EloBracket;
    use crate::data::types::{AugmentEntry, AugmentRarity, PatchDatabase};
    use crate::error::CoreError;
    use crate::http::StubHttp;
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
        META_CACHE_SCHEMA_VERSION, MetaBuildData, MetaQuery, MetaSource, SkillKey, WinRateStat,
        bayesian_smooth_win_rate,
    };
    use crate::meta::ugg::UggProvider;

    const SAMPLE_OPGG: &str = r#"{"data":{"summary":{"average_stats":{"win_rate":0.512}},"summoner_spells":[{"ids":[4,14],"play":9000,"win":4600,"pick_rate":0.72}],"starter_items":[{"ids":[1056,2003],"play":12000,"win":6100,"pick_rate":0.96}],"boots":[{"ids":[3020],"play":7000,"win":3650,"pick_rate":0.58}],"core_items":[{"ids":[3118,4645,3157],"play":5000,"win":2650,"pick_rate":0.25}],"last_items":[{"ids":[3089],"play":2000,"win":1180,"pick_rate":0.14}],"rune_pages":[{"builds":[{"primary_page_id":8100,"secondary_page_id":8200,"primary_rune_ids":[8112,8139,8140,8106],"secondary_rune_ids":[8210,8226],"stat_mod_ids":[5005,5008,5001],"play":4911,"win":2568,"pick_rate":0.76}]}],"skill_masteries":[{"ids":["Q","W","E"],"builds":[{"order":["W","Q","E","Q","Q","R"]}]}],"counters":[{"champion_id":517,"play":1500,"win":690},{"champion_id":134,"play":1200,"win":620}]}}"#;
    const SAMPLE_LOLA: &str = r#"<!doctype html><html><script type="qwik/json">{"objs":[{"avgWr":"1","boots":"2","item1":"5","item2":"8","item3":"b"},51.5,["3","4"],[3020,53.6,56.2,88532,13],[3111,51.1,10.6,16692,13],["6","7"],[3118,53.0,62.5,98502,11],[3100,65.0,0.12,12,12],["9"],[4645,52.8,36.5,57441,20],0,["c"],[3157,56.4,21.3,33545,27]]}</script></html>"#;
    const SAMPLE_UGG: &str = r#"{"12":{"17":{"5":[[[100,55,8100,8200,[8112,8139,8140,8106,8210,8226]],[90,50,[4,14]],[80,44,[1056,2003]],[70,40,[3118,3158,3100]],[60,35,["W","Q","E","Q","Q","R"],"QWE"],[[[3157,10,18]],[[3089,4,6]],[]],[40,80],false,[95,50,["5005","5008","5001"]]],"ts"]}}}"#;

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

    fn both_routes(q: &MetaQuery) -> BTreeMap<String, String> {
        BTreeMap::from([
            (OpGgProvider::build_url(q), String::from(SAMPLE_OPGG)),
            (LolalyticsProvider::build_url(q), String::from(SAMPLE_LOLA)),
        ])
    }

    fn svc(dir: &Path, http: Arc<StubHttp>) -> MetaService {
        MetaService::new(dir.to_path_buf(), http)
    }

    fn sample_mayhem_db() -> PatchDatabase {
        let mut db = crate::data::builtin::builtin_fallback_db();
        db.patch = String::from("16.23.1");
        db.complete = true;
        db.augments = [
            (1, "ARAM_JeweledGauntlet", "Gantelet précieux", AugmentRarity::Prismatic, "Vos compétences peuvent infliger des coups critiques. +25% chances de coup critique."),
            (2, "ARAM_TapDancer", "Danse effrénée", AugmentRarity::Prismatic, "Vos attaques vous octroient vitesse de déplacement et vitesse d'attaque."),
            (3, "ARAM_ADAPt", "Adaptation", AugmentRarity::Silver, "Convertit les dégâts d'attaque bonus en puissance bonus."),
        ]
        .into_iter()
        .map(|(id, api, name, rarity, desc)| (id, AugmentEntry { id, api_name: api.into(), name: name.into(), rarity, description: desc.into(), tags: Vec::new(), is_aram_mayhem: true, icon: String::new() }))
        .collect();
        db
    }

    fn mk_snap(patch: &str, age: u64, entries: Vec<(String, MetaBuildData)>) -> MetaSnapshot {
        MetaSnapshot {
            schema_version: SNAPSHOT_SCHEMA_VERSION,
            patch: patch.to_owned(),
            generated_at: unix_now_secs().saturating_sub(age),
            entries: entries.into_iter().collect(),
            matchups: BTreeMap::new(),
            aram_win_rates: BTreeMap::new(),
        }
    }

    #[test]
    fn bayesian_url_mayhem_and_opgg_parsers_work() -> Result<(), CoreError> {
        let small = bayesian_smooth_win_rate(0.65, 12, 0.515, DEFAULT_BAYESIAN_PRIOR_WEIGHT);
        let large = bayesian_smooth_win_rate(0.53, 98_502, 0.515, DEFAULT_BAYESIAN_PRIOR_WEIGHT);
        assert!(small < 0.525 && large > small && (large - 0.53).abs() < 0.002);

        let wukong = MetaQuery {
            champion_id: 62,
            champion_key: String::from("MonkeyKing"),
            ..sample_query(LaneRole::Jungle, None)
        };
        assert_eq!(
            LolalyticsProvider::build_url(&wukong),
            "https://lolalytics.com/lol/wukong/build/?lane=jungle&tier=emerald_plus"
        );

        let db = sample_mayhem_db();
        let (jinx, ahri) = (
            synergies_for("Jinx", Some(&db)),
            synergies_for("Ahri", Some(&db)),
        );
        assert_eq!(jinx[0].api_name, "ARAM_TapDancer");
        let jg = |list: &[crate::meta::types::AugmentSynergy]| {
            list.iter()
                .find(|a| a.api_name == "ARAM_JeweledGauntlet")
                .map(|a| a.synergy_score)
        };
        assert!(jg(&ahri) > jg(&jinx));

        let late_raw = r#"{"data":{"core_items":[{"ids":[3118,4645,3157],"play":500,"win":260,"pick_rate":0.5}],"last_items":[{"ids":[4645],"play":400,"win":210,"pick_rate":0.4},{"ids":[3089],"play":300,"win":160,"pick_rate":0.3}]}}"#;
        let late: Vec<u32> =
            OpGgProvider::parse_response(late_raw, &sample_query(LaneRole::Mid, None))?.slot_priors
                [&ItemSlot::Slot4]
                .iter()
                .map(|s| s.item_id)
                .collect();
        assert_eq!(late, [3089]);

        let pos_raw = r#"{"data":{"summary":{"average_stats":{"tier":3,"rank":36,"play":296321,"win_rate":0.49},"positions":[{"name":"SUPPORT","stats":{"play":163627,"win_rate":0.48,"tier_data":{"tier":3,"rank":27}}},{"name":"MID","stats":{"play":108309,"win_rate":0.5,"tier_data":{"tier":2,"rank":18}}}]}}}"#;
        assert!(
            OpGgProvider::parse_response(pos_raw, &sample_query(LaneRole::Top, None))?
                .ranking
                .is_none()
        );
        assert_eq!(
            OpGgProvider::parse_response(pos_raw, &sample_query(LaneRole::Mid, None))?
                .ranking
                .map(|r| (r.tier, r.rank, r.games, r.win_rate)),
            Some((2, 18, 108_309, Some(0.5)))
        );
        let aram_raw = r#"{"data":{"summary":{"positions":null,"average_stats":{"tier":2,"rank":21,"play":119014}}}}"#;
        let rk = OpGgProvider::parse_response(aram_raw, &sample_query(LaneRole::AramMayhem, None))?
            .ranking;
        assert_eq!(rk.map(|r| (r.tier, r.rank)), Some((2, 21)));
        Ok(())
    }

    #[test]
    fn opgg_weighted_scoring_and_matchups_rank_established_options() -> Result<(), CoreError> {
        let counters: Vec<String> = (1..=15)
            .map(|id| format!(r#"{{"champion_id":{id},"play":100,"win":45}}"#))
            .collect();
        let raw = format!(
            r#"{{"data":{{"summary":{{"average_stats":{{"win_rate":0.5,"play":9000}}}},"counters":[{}]}}}}"#,
            counters.join(",")
        );
        let mu = OpGgProvider::parse_matchups(&raw, 103)?;
        assert_eq!((mu.matchups.len(), mu.games), (15, 9000));
        assert!(mu.matchups.iter().all(|m| m.win_rate < 0.5));
        let aram = OpGgProvider::parse_aram_win_rates(
            r#"{"data":[{"id":1,"average_stats":{"play":500,"win_rate":0.53}},{"id":2,"average_stats":null}]}"#,
        )?;
        assert_eq!((aram.len(), aram.get(&1).map(|s| s.games)), (1, Some(500)));

        let multi = r#"{"data":{"summary":{"average_stats":{"win_rate":0.54}},"summoner_spells":[{"ids":[4,12],"play":1,"win":1,"pick_rate":0.01},{"ids":[4,14],"play":2000,"win":1060,"pick_rate":0.68}],"starter_items":[{"ids":[1082],"play":1,"win":1,"pick_rate":0.01},{"ids":[1036,1036,1056,2003],"play":900,"win":560,"pick_rate":0.006},{"ids":[1056,2003],"play":2000,"win":1060,"pick_rate":0.85}],"boots":[{"ids":[3009],"play":1,"win":1,"pick_rate":0.01},{"ids":[3020],"play":2000,"win":1060,"pick_rate":0.62},{"ids":[3158],"play":1500,"win":780,"pick_rate":0.28}],"core_items":[{"ids":[3100,3089,3157],"play":1,"win":1,"pick_rate":0.001},{"ids":[3118,4645,3157],"play":2000,"win":1060,"pick_rate":0.42},{"ids":[6655,4645,3089],"play":1400,"win":730,"pick_rate":0.28},{"ids":[6653,3157,3089],"play":900,"win":465,"pick_rate":0.16}],"rune_pages":[{"builds":[{"primary_page_id":8200,"secondary_page_id":8300,"primary_rune_ids":[8214,8226,8210,8237],"secondary_rune_ids":[8304,8345],"stat_mod_ids":[5005,5008,5001],"play":1,"win":1,"pick_rate":0.001},{"primary_page_id":8100,"secondary_page_id":8200,"primary_rune_ids":[8112,8139,8140,8106],"secondary_rune_ids":[8210,8226],"stat_mod_ids":[5005,5008,5001],"play":2000,"win":1060,"pick_rate":0.52},{"primary_page_id":8200,"secondary_page_id":8100,"primary_rune_ids":[8229,8226,8210,8237],"secondary_rune_ids":[8139,8106],"stat_mod_ids":[5005,5008,5001],"play":1200,"win":624,"pick_rate":0.30},{"primary_page_id":8000,"secondary_page_id":8400,"primary_rune_ids":[8010,9111,9104,8299],"secondary_rune_ids":[8473,8451],"stat_mod_ids":[5005,5008,5001],"play":700,"win":360,"pick_rate":0.15}]}],"counters":[{"champion_id":90,"play":1,"win":0},{"champion_id":517,"play":2000,"win":940}]}}"#;
        let p = OpGgProvider::parse_response(multi, &sample_query(LaneRole::Mid, None))?;
        assert_eq!(
            (
                p.rune_pages.len(),
                p.rune_pages[0].games,
                p.rune_pages[0].primary_style_id
            ),
            (3, 2000, 8100)
        );
        assert_ne!(p.rune_pages[0].name, p.rune_pages[1].name);
        assert_eq!(
            (
                p.build_variants.len(),
                p.build_variants[0].games,
                p.summoner_spells
            ),
            (3, 2000, Some([4, 14]))
        );
        assert_eq!(
            (&p.build_variants[0].core_items, &p.starter_items),
            (&vec![3118, 4645, 3157], &vec![1056, 2003])
        );
        assert_eq!(
            p.slot_priors
                .get(&ItemSlot::Slot1)
                .ok_or(CoreError::OfflineCacheUnavailable)?[0]
                .item_id,
            3118
        );
        assert_eq!(
            (p.counters[0].champion_id, p.counters[0].games),
            (517, 2000)
        );
        assert!(p.counters[0].score > p.counters[1].score);
        Ok(())
    }

    #[test]
    fn lolalytics_weighted_scoring_ranks_established_options() -> Result<(), CoreError> {
        let html = r#"<!doctype html><html><script type="qwik/json">{"objs":[{"avgWr":"1","boots":"2","item1":"4","item2":"8","item3":"a","runePages":"c"},51.0,["3"],[3020,53.0,60.0,5000,12],["5","6","7"],[3100,100.0,0.1,1,12],[3118,53.0,48.0,2000,11],[6655,52.2,31.0,1400,11],["9"],[4645,53.5,42.0,1900,18],["b"],[3157,55.0,28.0,1300,25],["d","e"],[8200,8300,[8214,8226,8210,8237,8304,8345],[5005,5008,5001],100.0,0.1,1],[8100,8200,[8112,8139,8140,8106,8210,8226],[5005,5008,5001],53.0,55.0,2000]]}</script></html>"#;
        let lp = LolalyticsProvider::parse_html(html, &sample_query(LaneRole::Mid, None))?;
        assert_eq!(
            (
                lp.build_variants.len(),
                lp.rune_pages.len(),
                lp.rune_pages[0].primary_style_id,
                lp.rune_pages[0].games
            ),
            (3, 2, 8100, 2000)
        );
        assert_eq!(
            (
                &lp.build_variants[0].core_items,
                &lp.build_variants[1].core_items
            ),
            (&vec![3118, 4645, 3157], &vec![6655, 4645, 3157])
        );
        assert!(lp.rune_pages[1].pick_rate < 0.01);
        Ok(())
    }

    #[tokio::test]
    async fn composite_merges_and_caches_results() -> Result<(), CoreError> {
        let dir = tempfile::tempdir()?;
        let q = sample_query(LaneRole::Mid, Some(134));
        let http = Arc::new(StubHttp::new(both_routes(&q)));
        let s = svc(dir.path(), Arc::<StubHttp>::clone(&http));
        let meta = s.resolve_meta(&q, None).await;
        assert_eq!(
            (
                meta.source,
                meta.summoner_spells,
                meta.counters.first().map(|c| c.champion_id)
            ),
            (MetaSource::Composite, Some([4, 14]), Some(517))
        );
        assert!((meta.baseline_win_rate - 0.512).abs() < f32::EPSILON);
        assert_eq!(
            (&meta.core_items, &meta.skill_priority),
            (
                &vec![3118, 4645, 3157],
                &vec![SkillKey::Q, SkillKey::W, SkillKey::E]
            )
        );
        assert!(meta.rune_page.as_ref().is_some_and(|r| r.matchup_specific));
        let s1 = meta
            .slot_priors
            .get(&ItemSlot::Slot1)
            .ok_or(CoreError::OfflineCacheUnavailable)?;
        assert!(s1[0].item_id == 3118 && s1[0].smoothed_win_rate > s1[1].smoothed_win_rate);
        let calls = http.call_count();
        assert_eq!(s.resolve_meta(&q, None).await.core_items, meta.core_items);
        assert_eq!(http.call_count(), calls);
        Ok(())
    }

    #[tokio::test]
    async fn partial_cache_guards_and_fallback_presets_work() -> Result<(), CoreError> {
        let dir = tempfile::tempdir()?;
        let qm = sample_query(LaneRole::Mid, None);
        let lola = svc(
            dir.path(),
            Arc::new(StubHttp::new(BTreeMap::from([(
                LolalyticsProvider::build_url(&qm),
                String::from(SAMPLE_LOLA),
            )]))),
        );
        let part = lola.resolve_meta(&qm, None).await;
        assert!(
            part.source == MetaSource::Lolalytics
                && part.rune_page.is_some()
                && !lola.cache_path_for(&qm).exists()
        );
        for bad_patch in ["latest", "offline"] {
            let mut bq = qm.clone();
            bq.patch = String::from(bad_patch);
            assert!(!can_disk_cache_query(&bq, None));
            let _ = lola.resolve_meta(&bq, None).await;
            assert!(!lola.cache_path_for(&bq).exists());
        }
        let fb = svc(dir.path(), Arc::new(StubHttp::new(BTreeMap::new())))
            .resolve_meta(&sample_query(LaneRole::AramMayhem, None), None)
            .await;
        assert!(
            fb.source == MetaSource::LocalPreset
                && !fb.core_items.is_empty()
                && fb.slot_priors.contains_key(&ItemSlot::Boots)
                && fb.rune_page.is_some()
                && !fb.augment_synergies.is_empty()
        );
        Ok(())
    }

    #[tokio::test]
    async fn aram_mayhem_page_enriches_and_caches_synergies() -> Result<(), CoreError> {
        let dir = tempfile::tempdir()?;
        let q = sample_query(LaneRole::AramMayhem, None);
        let page = r#"<script>self.__next_f.push([1,"a:{\"data\":[]}\n"])</script><script>self.__next_f.push([1,"46:[\"$\",{\"data\":[{\"id\":3,\"tier\":0,\"performance\":92.31,"])</script><script>self.__next_f.push([1,"\"popular\":2.21,\"name\":\"ADAPt\",\"desc\":\"a \\\"b\\\"\"},{\"id\":2,\"tier\":5,\"performance\":170,\"popular\":0,\"name\":\"Tap Dancer\"}]}]\n"])</script>"#;
        let db = sample_mayhem_db();
        let mk = |r: &BTreeMap<String, String>| {
            svc(dir.path(), Arc::new(StubHttp::new(r.clone()))).with_cache_ttl(Duration::ZERO)
        };
        let mut routes = both_routes(&q);
        let no_pg = mk(&routes);
        assert!(
            no_pg.resolve_meta(&q, Some(&db)).await.source == MetaSource::Composite
                && !no_pg.cache_path_for(&q).exists()
        );
        let _ = routes.insert(
            OpGgProvider::mayhem_augments_url(&q.champion_key),
            String::from(page),
        );
        let meta = mk(&routes).resolve_meta(&q, Some(&db)).await;
        let names: Vec<&str> = meta
            .augment_synergies
            .iter()
            .map(|s| s.api_name.as_str())
            .collect();
        assert_eq!(names, ["ARAM_ADAPt", "ARAM_TapDancer"]);
        assert!(meta.augment_synergies[0].reason.starts_with("N° 1/"));
        assert_eq!(
            mk(&BTreeMap::new())
                .resolve_meta(&q, Some(&db))
                .await
                .augment_synergies,
            meta.augment_synergies
        );
        Ok(())
    }

    #[tokio::test]
    async fn expired_cache_refreshes_and_preserves_stale_fields() -> Result<(), CoreError> {
        let dir = tempfile::tempdir()?;
        let qm = sample_query(LaneRole::Mid, None);
        let oh = Arc::new(StubHttp::new(both_routes(&qm)));
        let online = svc(dir.path(), Arc::<StubHttp>::clone(&oh)).with_cache_ttl(Duration::ZERO);
        let first = online.resolve_meta(&qm, None).await;
        let c1 = oh.call_count();
        assert!(
            first.source == MetaSource::Composite
                && online.resolve_meta(&qm, None).await.source == MetaSource::Composite
                && oh.call_count() > c1
        );
        let stale = svc(dir.path(), Arc::new(StubHttp::new(BTreeMap::new())))
            .with_cache_ttl(Duration::ZERO)
            .resolve_meta(&qm, None)
            .await;
        assert_eq!(
            (stale.source, stale.core_items),
            (MetaSource::Composite, first.core_items)
        );
        let merged = svc(
            dir.path(),
            Arc::new(StubHttp::new(BTreeMap::from([(
                LolalyticsProvider::build_url(&qm),
                String::from(SAMPLE_LOLA),
            )]))),
        )
        .with_cache_ttl(Duration::ZERO)
        .resolve_meta(&qm, None)
        .await;
        assert_eq!(
            (
                merged.source,
                merged.summoner_spells,
                merged.counters.first().map(|c| c.champion_id)
            ),
            (MetaSource::Lolalytics, Some([4, 14]), Some(517))
        );
        Ok(())
    }

    #[tokio::test]
    async fn v1_cache_migrates_and_ugg_fallback_handles_broken_opgg() -> Result<(), CoreError> {
        let dir = tempfile::tempdir()?;
        let qa = sample_query(LaneRole::AramMayhem, None);
        let off = svc(dir.path(), Arc::new(StubHttp::new(BTreeMap::new())));
        let v1 = r#"{"source":"composite","patch":"16.23.1","championId":103,"role":"aramMayhem","elo":"emeraldPlus","opponentId":null,"baselineWinRate":0.51,"starterItems":[1056],"coreItems":[3118,4645],"slotPriors":{},"runePage":{"name":"OP.GG Ahri","primaryStyleId":8100,"subStyleId":8200,"selectedPerkIds":[8112,8139,8140,8106,8210,8226],"statShardIds":[5005,5008,5001],"winRate":0.52,"pickRate":0.6,"matchupSpecific":false},"skillPriority":["Q","W","E"],"skillOrder":["Q"],"summonerSpells":[4,32],"counters":[],"augmentSynergies":[]}"#;
        std::fs::write(off.cache_path_for(&qa), v1)?;
        let db = sample_mayhem_db();
        let mig = off.resolve_meta(&qa, Some(&db)).await;
        assert!(
            mig.rune_pages.len() == 1
                && mig.build_variants.len() == 1
                && mig.build_variants[0].pick_rate.abs() < f32::EPSILON
                && !mig.augment_synergies.is_empty()
        );
        let ref_m = svc(dir.path(), Arc::new(StubHttp::new(both_routes(&qa))))
            .resolve_meta(&qa, Some(&db))
            .await;
        assert_eq!(
            (ref_m.schema_version, ref_m.source),
            (META_CACHE_SCHEMA_VERSION, MetaSource::Composite)
        );

        let dir2 = tempfile::tempdir()?;
        let q = sample_query(LaneRole::Mid, None);
        let mut r = BTreeMap::from([
            (OpGgProvider::build_url(&q), String::from(r#"{"oups":1}"#)),
            (UggProvider::build_url(&q)?, String::from(SAMPLE_UGG)),
        ]);
        let s1 = svc(dir2.path(), Arc::new(StubHttp::new(r.clone())));
        let ugg = s1.resolve_meta(&q, None).await;
        assert_eq!(
            (ugg.source, ugg.core_items),
            (MetaSource::Ugg, vec![3118, 3100, 3157])
        );
        let h = s1.provider_health();
        let st = |n: &str| h.iter().find(|x| x.provider == n).map(|x| x.status);
        assert_eq!(
            (st("OP.GG"), st("Lolalytics"), st("U.GG")),
            (
                Some(HealthStatus::Broken),
                Some(HealthStatus::Network),
                Some(HealthStatus::Ok)
            )
        );
        let _ = r.insert(LolalyticsProvider::build_url(&q), String::from(SAMPLE_LOLA));
        let s2 = svc(dir2.path(), Arc::new(StubHttp::new(r)));
        assert!(
            s2.resolve_meta(&q, None).await.source == MetaSource::Ugg
                && !s2.cache_path_for(&q).exists()
        );

        let ok_op = svc(
            dir2.path(),
            Arc::new(StubHttp::new(BTreeMap::from([(
                OpGgProvider::build_url(&q),
                String::from(SAMPLE_OPGG),
            )]))),
        );
        let _ = ok_op.resolve_meta(&q, None).await;
        assert!(ok_op.provider_health().iter().all(|x| x.provider != "U.GG"));
        Ok(())
    }

    #[tokio::test]
    async fn snapshot_serves_champ_select_matchups_and_aram() -> Result<(), CoreError> {
        let dir = tempfile::tempdir()?;
        let mut entry =
            OpGgProvider::parse_response(SAMPLE_OPGG, &sample_query(LaneRole::Mid, None))?;
        entry.source = MetaSource::Composite;
        let key = snapshot_key(103, LaneRole::Mid, EloBracket::EmeraldPlus);
        let mut snap = mk_snap("16.23.1", 120, vec![(key.clone(), entry)]);
        let _ = snap.matchups.insert(
            key,
            ChampionMatchups {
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
            },
        );
        let _ = snap.aram_win_rates.insert(
            103,
            WinRateStat {
                win_rate: 0.52,
                games: 4000,
            },
        );
        let http =
            Arc::new(StubHttp::new(BTreeMap::new()).with_bytes(SNAPSHOT_URL, encode_gzip(&snap)?));
        let s = svc(dir.path(), Arc::<StubHttp>::clone(&http));
        let res = s
            .resolve_meta(&sample_query(LaneRole::Mid, Some(517)), None)
            .await;
        assert_eq!(
            (res.source, res.core_items, res.opponent_id),
            (MetaSource::Composite, vec![3118, 4645, 3157], Some(517))
        );
        let rep = s.health_report();
        assert!(
            rep.active_source == Some(ResolutionSource::Snapshot)
                && rep.snapshot_age_secs.is_some_and(|a| a >= 120)
                && rep.snapshot_patch.as_deref() == Some("16.23.1")
                && rep.providers.iter().all(|p| p.provider == "Snapshot")
        );
        let mu = s
            .fetch_matchups(103, LaneRole::Mid, EloBracket::EmeraldPlus)
            .await?;
        assert_eq!(
            (
                mu.games,
                mu.matchups[0].champion_id,
                s.fetch_aram_win_rates().await?.get(&103).map(|x| x.games),
                http.call_count()
            ),
            (9000, 517, Some(4000), 1)
        );
        Ok(())
    }

    #[tokio::test]
    async fn snapshot_deduplicates_concurrent_cold_start_fetches() -> Result<(), CoreError> {
        let dir = tempfile::tempdir()?;
        let q1 = sample_query(LaneRole::Mid, Some(134));
        let q2 = MetaQuery {
            champion_id: 134,
            champion_key: String::from("Syndra"),
            opponent_id: None,
            ..q1.clone()
        };
        let snap = mk_snap(
            "16.23.1",
            30,
            vec![
                (
                    snapshot_key(103, LaneRole::Mid, EloBracket::EmeraldPlus),
                    OpGgProvider::parse_response(SAMPLE_OPGG, &q1)?,
                ),
                (
                    snapshot_key(134, LaneRole::Mid, EloBracket::EmeraldPlus),
                    LolalyticsProvider::parse_html(SAMPLE_LOLA, &q2)?,
                ),
            ],
        );
        let h = Arc::new(
            StubHttp::new(BTreeMap::new())
                .with_bytes(SNAPSHOT_URL, encode_gzip(&snap)?)
                .with_delay(Duration::from_millis(40)),
        );
        let s = svc(dir.path(), Arc::<StubHttp>::clone(&h));
        let (m1, m2) = tokio::join!(s.resolve_meta(&q1, None), s.resolve_meta(&q2, None));
        assert!(
            h.call_count() == 1
                && m1.core_items == [3118, 4645, 3157]
                && !m2.starter_items.is_empty()
                && m2.summoner_spells.is_some()
                && s.health_report().active_source == Some(ResolutionSource::Snapshot)
        );
        Ok(())
    }

    #[tokio::test]
    async fn snapshot_mismatch_and_corrupt_gzip_fall_back_to_scraping() -> Result<(), CoreError> {
        let dir = tempfile::tempdir()?;
        let q = sample_query(LaneRole::Mid, None);
        let entry = OpGgProvider::parse_response(SAMPLE_OPGG, &q)?;
        let stale = mk_snap(
            "16.22.1",
            0,
            vec![(
                snapshot_key(103, LaneRole::Mid, EloBracket::EmeraldPlus),
                entry,
            )],
        );
        let s1 = svc(
            dir.path(),
            Arc::new(StubHttp::new(both_routes(&q)).with_bytes(SNAPSHOT_URL, encode_gzip(&stale)?)),
        );
        assert!(
            s1.resolve_meta(&q, None).await.source == MetaSource::Composite
                && s1.health_report().active_source == Some(ResolutionSource::Scraping)
                && s1.health_report().snapshot_age_secs.is_none()
        );
        let dir2 = tempfile::tempdir()?;
        let bad = svc(
            dir2.path(),
            Arc::new(
                StubHttp::new(both_routes(&q))
                    .with_bytes(SNAPSHOT_URL, vec![0x1f, 0x8b, 0x08, 0x00, 0xff]),
            ),
        );
        assert_eq!(
            bad.resolve_meta(&q, None).await.source,
            MetaSource::Composite
        );
        assert_eq!(
            bad.provider_health()
                .into_iter()
                .find(|h| h.provider == "Snapshot")
                .map(|h| h.status),
            Some(HealthStatus::Broken)
        );
        Ok(())
    }

    #[tokio::test]
    async fn snapshot_disk_cache_serves_offline_and_clears_on_patch_change() -> Result<(), CoreError>
    {
        let dir = tempfile::tempdir()?;
        let q = sample_query(LaneRole::Mid, None);
        let entry = OpGgProvider::parse_response(SAMPLE_OPGG, &q)?;
        let mut disk = mk_snap(
            "16.23.1",
            300,
            vec![(
                snapshot_key(103, LaneRole::Mid, EloBracket::EmeraldPlus),
                entry,
            )],
        );
        let _ = disk.aram_win_rates.insert(
            103,
            WinRateStat {
                win_rate: 0.53,
                games: 2000,
            },
        );
        std::fs::write(
            dir.path().join("meta-snapshot.json.gz"),
            encode_gzip(&disk)?,
        )?;
        let off = svc(dir.path(), Arc::new(StubHttp::new(BTreeMap::new())))
            .with_cache_ttl(Duration::ZERO);
        assert_eq!(
            off.resolve_meta(&q, None).await.core_items,
            [3118, 4645, 3157]
        );
        let rep = off.health_report();
        assert!(
            rep.active_source == Some(ResolutionSource::Snapshot)
                && rep.snapshot_age_secs.is_some_and(|a| a >= 300)
                && rep.snapshot_patch.as_deref() == Some("16.23.1")
        );
        let _ = off
            .resolve_meta(
                &MetaQuery {
                    patch: String::from("16.24.1"),
                    ..q
                },
                None,
            )
            .await;
        assert!(
            off.health_report().snapshot_age_secs.is_none()
                && off.fetch_aram_win_rates().await.is_err()
        );
        Ok(())
    }
}
