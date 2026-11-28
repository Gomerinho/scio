pub mod fallback;
pub mod lolalytics;
pub mod mayhem;
pub mod opgg;
pub mod types;

use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use crate::data::types::PatchDatabase;
use crate::error::CoreError;
use crate::http::{BoxFuture, HttpClient};
use crate::meta::fallback::{LcuRuneProvider, NoopLcuRuneProvider, build_fallback_meta};
use crate::meta::lolalytics::LolalyticsProvider;
use crate::meta::mayhem::synergies_for;
use crate::meta::opgg::OpGgProvider;
use crate::meta::types::{MetaBuildData, MetaQuery, MetaSource, elo_tier_slug};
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
    opgg: Arc<dyn MetaProvider>,
    lolalytics: Arc<dyn MetaProvider>,
    lcu_runes: Arc<dyn LcuRuneProvider>,
    cache_ttl: Duration,
}

impl MetaService {
    #[must_use]
    pub fn new(cache_dir: PathBuf, http: Arc<dyn HttpClient>) -> Self {
        let opgg: Arc<dyn MetaProvider> = Arc::new(OpGgProvider::new(Arc::clone(&http)));
        let lolalytics: Arc<dyn MetaProvider> = Arc::new(LolalyticsProvider::new(http));
        let lcu_runes: Arc<dyn LcuRuneProvider> = Arc::new(NoopLcuRuneProvider);
        Self {
            cache_dir,
            opgg,
            lolalytics,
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

        let (opgg_res, lola_res) = tokio::join!(
            self.opgg.fetch_meta(query),
            self.lolalytics.fetch_meta(query)
        );

        let mut resolved = match (opgg_res, lola_res) {
            (Ok(opgg_data), Ok(lola_data)) => merge_opgg_and_lolalytics(opgg_data, lola_data),
            (Ok(opgg_data), Err(_)) => match stale_fallback {
                Some(stale) => merge_partial_with_stale(opgg_data, stale, MetaSource::OpGg),
                None => opgg_data,
            },
            (Err(_), Ok(lola_data)) => match stale_fallback {
                Some(stale) => merge_partial_with_stale(stale, lola_data, MetaSource::Lolalytics),
                None => enrich_with_fallback(lola_data, query, db, self.lcu_runes.as_ref()),
            },
            (Err(_), Err(_)) => {
                if let Some(stale) = stale_fallback {
                    return stale;
                }
                build_fallback_meta(query, db, self.lcu_runes.as_ref())
            }
        };

        if query.role.is_aram_like() {
            resolved.augment_synergies = synergies_for(&query.champion_key, db);
        }

        if cacheable_query && resolved.source == MetaSource::Composite {
            let serialized_ok = serde_json::to_string(&resolved);
            if let Ok(payload) = serialized_ok {
                let _ = crate::write_atomic(&cache_path, &payload);
            }
        }

        resolved
    }
}

fn can_disk_cache_query(query: &MetaQuery, db: Option<&PatchDatabase>) -> bool {
    let concrete_patch =
        !query.patch.is_empty() && query.patch != "latest" && query.patch != "offline";
    concrete_patch && (!query.role.is_aram_like() || db.is_some())
}

fn merge_opgg_and_lolalytics(mut opgg: MetaBuildData, lola: MetaBuildData) -> MetaBuildData {
    opgg.source = MetaSource::Composite;
    opgg.baseline_win_rate = lola.baseline_win_rate;
    for (slot, stats) in lola.slot_priors {
        let _ = opgg.slot_priors.insert(slot, stats);
    }
    if opgg.core_items.is_empty() {
        opgg.core_items = lola.core_items;
    }
    opgg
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
    if lola.rune_page.is_none() {
        lola.rune_page = fb.rune_page;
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
    let Ok(data) = serde_json::from_str::<MetaBuildData>(&raw) else {
        return CachedMeta::Miss;
    };
    if is_file_fresh(path, ttl) {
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
        AramBalanceModifiers, AugmentEntry, AugmentRarity, ChampionArchetype, ChampionProfile,
        DamageProfile, PatchDatabase, ScalingCurve,
    };
    use crate::error::CoreError;
    use crate::http::{BoxFuture, HttpClient};
    use crate::meta::fallback::LcuRuneProvider;
    use crate::meta::lolalytics::LolalyticsProvider;
    use crate::meta::mayhem::synergies_for;
    use crate::meta::opgg::OpGgProvider;
    use crate::meta::types::{
        DEFAULT_BAYESIAN_PRIOR_WEIGHT, ItemSlot, LaneRole, MetaQuery, MetaSource,
        RunePageRecommendation, SkillKey, bayesian_smooth_win_rate,
    };

    #[derive(Debug)]
    struct CountingStubHttp {
        routes: BTreeMap<String, String>,
        calls: AtomicUsize,
    }

    impl CountingStubHttp {
        fn new(routes: BTreeMap<String, String>) -> Self {
            Self {
                routes,
                calls: AtomicUsize::new(0),
            }
        }
    }

    impl HttpClient for CountingStubHttp {
        fn get_text<'a>(&'a self, url: &'a str) -> BoxFuture<'a, Result<String, CoreError>> {
            let _ = self.calls.fetch_add(1, Ordering::Relaxed);
            let reply = self
                .routes
                .get(url)
                .cloned()
                .ok_or_else(|| CoreError::Http {
                    url: url.to_owned(),
                    message: String::from("erreur réseau simulée"),
                });
            Box::pin(async move { reply })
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
            damage_profile: DamageProfile {
                physical,
                magic,
                true_dmg: 0.02,
            },
            scaling: ScalingCurve::default(),
            aram_modifiers: AramBalanceModifiers::default(),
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
}
