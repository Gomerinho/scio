#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::fs;
use std::io::{self, Write};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use scio_core::config::EloBracket;
use scio_core::data::DataSyncService;
use scio_core::data::types::{ChampionProfile, PatchDatabase};
use scio_core::error::CoreError;
use scio_core::http::{HttpClient, ReqwestHttpClient};
use scio_core::meta::lolalytics::LolalyticsProvider;
use scio_core::meta::mayhem::{synergies_for, synergies_from_stats};
use scio_core::meta::opgg::OpGgProvider;
use scio_core::meta::snapshot::{
    MetaSnapshot, SNAPSHOT_SCHEMA_VERSION, SnapshotCoverage, has_meaningful_build, snapshot_key,
    unix_now_secs, validate_snapshot, write_snapshot_file,
};
use scio_core::meta::types::{ChampionMatchups, LaneRole, MetaBuildData, MetaQuery, MetaSource};
use scio_core::meta::ugg::UggProvider;
use scio_core::meta::{MetaProvider, merge_opgg_and_lolalytics};
use tokio::task::JoinSet;

const DEFAULT_OUTPUT: &str = "meta-snapshot.json.gz";
const DEFAULT_CONCURRENCY: usize = 8;
const MAX_CONCURRENCY: usize = 32;
const HTTP_TIMEOUT: Duration = Duration::from_secs(20);
const RETRY_DELAY: Duration = Duration::from_millis(400);

const RIFT_ROLES: [LaneRole; 5] = [
    LaneRole::Top,
    LaneRole::Jungle,
    LaneRole::Mid,
    LaneRole::Bottom,
    LaneRole::Support,
];

const ELO_BRACKETS: [EloBracket; 3] = [
    EloBracket::EmeraldPlus,
    EloBracket::Gold,
    EloBracket::AllRanks,
];

struct CliArgs {
    output: PathBuf,
    concurrency: usize,
    patch: Option<String>,
}

impl Default for CliArgs {
    fn default() -> Self {
        Self {
            output: PathBuf::from(DEFAULT_OUTPUT),
            concurrency: DEFAULT_CONCURRENCY,
            patch: None,
        }
    }
}

fn parse_args(args: impl IntoIterator<Item = String>) -> io::Result<CliArgs> {
    let mut out = CliArgs::default();
    let mut iter = args.into_iter();
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--output" => {
                let raw = iter.next().ok_or_else(|| {
                    io::Error::new(io::ErrorKind::InvalidInput, "--output requiert un chemin")
                })?;
                out.output = PathBuf::from(raw);
            }
            "--concurrency" => {
                let raw = iter.next().ok_or_else(|| {
                    io::Error::new(
                        io::ErrorKind::InvalidInput,
                        "--concurrency requiert un entier",
                    )
                })?;
                let parsed = raw.parse::<usize>().map_err(|_| {
                    io::Error::new(io::ErrorKind::InvalidInput, "--concurrency invalide")
                })?;
                if parsed == 0 || parsed > MAX_CONCURRENCY {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidInput,
                        format!("--concurrency doit être entre 1 et {MAX_CONCURRENCY}"),
                    ));
                }
                out.concurrency = parsed;
            }
            "--patch" => {
                let raw = iter.next().ok_or_else(|| {
                    io::Error::new(io::ErrorKind::InvalidInput, "--patch requiert une version")
                })?;
                out.patch = Some(raw);
            }
            _ => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    format!("argument inconnu : {arg}"),
                ));
            }
        }
    }
    Ok(out)
}

#[derive(Clone)]
struct Scraper {
    http: Arc<dyn HttpClient>,
    opgg: OpGgProvider,
    lolalytics: LolalyticsProvider,
}

#[derive(Default)]
struct ModeHits {
    any: bool,
    opgg: bool,
    lolalytics: bool,
}

#[derive(Default)]
struct ChampionOutcome {
    entries: Vec<(String, MetaBuildData)>,
    matchups: Vec<(String, ChampionMatchups)>,
    rift: ModeHits,
    aram: ModeHits,
    mayhem_hit: bool,
}

enum UggCache {
    Unfetched,
    Unavailable,
    Loaded(String),
}

struct QueryOutcome {
    build: Option<MetaBuildData>,
    matchups: Option<ChampionMatchups>,
    opgg_hit: bool,
    lolalytics_hit: bool,
}

fn is_retryable_http(err: &CoreError) -> bool {
    matches!(
        err,
        CoreError::Http { message, .. }
            if !message.contains("statut HTTP 404") && !message.contains("statut HTTP 400")
    )
}

async fn retry_once<T, F, Fut>(mut op: F) -> Result<T, CoreError>
where
    F: FnMut() -> Fut,
    Fut: Future<Output = Result<T, CoreError>>,
{
    match op().await {
        Err(ref err) if is_retryable_http(err) => {
            tokio::time::sleep(RETRY_DELAY).await;
            op().await
        }
        other => other,
    }
}

fn combine_scraped(
    opgg: Option<MetaBuildData>,
    lolalytics: Option<MetaBuildData>,
    ugg: Option<MetaBuildData>,
) -> Option<MetaBuildData> {
    match (opgg, lolalytics) {
        (Some(opgg_data), Some(lola_data)) => Some(merge_opgg_and_lolalytics(opgg_data, lola_data)),
        (Some(opgg_data), None) => Some(opgg_data),
        (None, Some(lola_data)) => Some(match ugg {
            Some(ugg_data) => {
                let mut merged = merge_opgg_and_lolalytics(ugg_data, lola_data);
                merged.source = MetaSource::Ugg;
                merged
            }
            None => lola_data,
        }),
        (None, None) => ugg,
    }
}

impl Scraper {
    fn new(http: &Arc<dyn HttpClient>) -> Self {
        Self {
            http: Arc::clone(http),
            opgg: OpGgProvider::new(Arc::clone(http)),
            lolalytics: LolalyticsProvider::new(Arc::clone(http)),
        }
    }

    async fn fetch_ugg_cached(
        &self,
        query: &MetaQuery,
        raw_cache: &mut UggCache,
    ) -> Option<MetaBuildData> {
        if matches!(raw_cache, UggCache::Unfetched) {
            let fetched = match UggProvider::build_url(query) {
                Ok(url) => retry_once(|| self.http.get_text(&url)).await.ok(),
                Err(_) => None,
            };
            *raw_cache = fetched.map_or(UggCache::Unavailable, UggCache::Loaded);
        }
        let UggCache::Loaded(raw) = raw_cache else {
            return None;
        };
        UggProvider::parse_response(raw, query)
            .ok()
            .filter(has_meaningful_build)
    }

    async fn fetch_combined(&self, query: &MetaQuery, ugg_cache: &mut UggCache) -> QueryOutcome {
        let (opgg_res, lola_res) = tokio::join!(
            retry_once(|| self.opgg.fetch_meta_with_matchups(query)),
            retry_once(|| self.lolalytics.fetch_meta(query)),
        );
        let (opgg_data, matchups) = match opgg_res {
            Ok((meta, table)) if has_meaningful_build(&meta) => (Some(meta), table),
            _ => (None, None),
        };
        let lola_data = lola_res.ok().filter(has_meaningful_build);
        let opgg_hit = opgg_data.is_some();
        let lolalytics_hit = lola_data.is_some();
        let ugg_data = if opgg_data.is_none() {
            self.fetch_ugg_cached(query, ugg_cache).await
        } else {
            None
        };
        QueryOutcome {
            build: combine_scraped(opgg_data, lola_data, ugg_data),
            matchups,
            opgg_hit,
            lolalytics_hit,
        }
    }

    async fn scrape_champion(
        &self,
        champ: &ChampionProfile,
        db: &PatchDatabase,
    ) -> ChampionOutcome {
        let mut out = ChampionOutcome::default();
        let mut ugg_rift_raw = UggCache::Unfetched;
        for role in RIFT_ROLES {
            for elo in ELO_BRACKETS {
                let query = MetaQuery {
                    patch: db.patch.clone(),
                    champion_id: champ.id,
                    champion_key: champ.key.clone(),
                    role,
                    elo,
                    opponent_id: None,
                };
                let result = self.fetch_combined(&query, &mut ugg_rift_raw).await;
                out.rift.opgg |= result.opgg_hit;
                out.rift.lolalytics |= result.lolalytics_hit;
                let key = snapshot_key(champ.id, role, elo);
                if let Some(table) = result.matchups {
                    out.matchups.push((key.clone(), table));
                }
                if let Some(data) = result.build {
                    out.rift.any = true;
                    out.entries.push((key, data));
                }
            }
        }
        self.append_aram(champ, db, &mut out).await;
        out
    }

    async fn append_aram(
        &self,
        champ: &ChampionProfile,
        db: &PatchDatabase,
        out: &mut ChampionOutcome,
    ) {
        let aram_query = MetaQuery {
            patch: db.patch.clone(),
            champion_id: champ.id,
            champion_key: champ.key.clone(),
            role: LaneRole::Aram,
            elo: EloBracket::AllRanks,
            opponent_id: None,
        };
        let mut ugg_aram_raw = UggCache::Unfetched;
        let (result, mayhem_stats) = tokio::join!(
            self.fetch_combined(&aram_query, &mut ugg_aram_raw),
            retry_once(|| self.opgg.fetch_mayhem_augments(&champ.key)),
        );
        out.aram.opgg = result.opgg_hit;
        out.aram.lolalytics = result.lolalytics_hit;
        let mayhem_synergies = mayhem_stats
            .ok()
            .map(|stats| synergies_from_stats(&stats, db))
            .filter(|found| !found.is_empty());
        out.mayhem_hit = mayhem_synergies.is_some();
        let Some(mut aram_data) = result.build else {
            return;
        };
        out.aram.any = true;
        let mut mayhem_data = aram_data.clone();
        aram_data.augment_synergies = synergies_for(&champ.key, Some(db));
        out.entries.push((
            snapshot_key(champ.id, LaneRole::Aram, EloBracket::AllRanks),
            aram_data,
        ));
        mayhem_data.role = LaneRole::AramMayhem;
        mayhem_data.augment_synergies =
            mayhem_synergies.unwrap_or_else(|| synergies_for(&champ.key, Some(db)));
        out.entries.push((
            snapshot_key(champ.id, LaneRole::AramMayhem, EloBracket::AllRanks),
            mayhem_data,
        ));
    }
}

async fn build_snapshot(
    db: Arc<PatchDatabase>,
    http: Arc<dyn HttpClient>,
    concurrency: usize,
) -> Result<(MetaSnapshot, SnapshotCoverage), CoreError> {
    let scraper = Scraper::new(&http);
    let aram_win_rates = retry_once(|| scraper.opgg.fetch_aram_win_rates())
        .await
        .unwrap_or_default();
    let mut entries = BTreeMap::new();
    let mut matchups = BTreeMap::new();
    let mut coverage = SnapshotCoverage::default();
    let mut pending = db.champions.values().cloned();
    let mut tasks = JoinSet::new();

    loop {
        while tasks.len() < concurrency {
            let Some(champ) = pending.next() else {
                break;
            };
            let task_scraper = scraper.clone();
            let task_db = Arc::clone(&db);
            let _ =
                tasks.spawn(async move { task_scraper.scrape_champion(&champ, &task_db).await });
        }
        let Some(joined) = tasks.join_next().await else {
            break;
        };
        if let Ok(outcome) = joined {
            record_outcome(outcome, &mut entries, &mut matchups, &mut coverage);
        }
    }

    let snapshot = MetaSnapshot {
        schema_version: SNAPSHOT_SCHEMA_VERSION,
        patch: db.patch.clone(),
        generated_at: unix_now_secs(),
        entries,
        matchups,
        aram_win_rates,
    };
    let has_mayhem = db.augments.values().any(|aug| aug.is_aram_mayhem);
    validate_snapshot(&snapshot, coverage, db.champions.len(), has_mayhem)?;
    Ok((snapshot, coverage))
}

fn record_outcome(
    outcome: ChampionOutcome,
    entries: &mut BTreeMap<String, MetaBuildData>,
    matchups: &mut BTreeMap<String, ChampionMatchups>,
    coverage: &mut SnapshotCoverage,
) {
    let inc = |flag: bool, counter: &mut usize| {
        if flag {
            *counter = counter.saturating_add(1);
        }
    };
    inc(outcome.rift.any, &mut coverage.rift_champions);
    inc(outcome.aram.any, &mut coverage.aram_champions);
    inc(outcome.rift.opgg, &mut coverage.opgg_rift_champions);
    inc(outcome.aram.opgg, &mut coverage.opgg_aram_champions);
    inc(
        outcome.rift.lolalytics,
        &mut coverage.lolalytics_rift_champions,
    );
    inc(
        outcome.aram.lolalytics,
        &mut coverage.lolalytics_aram_champions,
    );
    inc(outcome.mayhem_hit, &mut coverage.mayhem_champions);
    for (key, data) in outcome.entries {
        let _ = entries.insert(key, data);
    }
    for (key, table) in outcome.matchups {
        let _ = matchups.insert(key, table);
    }
}

async fn run(args: &CliArgs) -> Result<(), Box<dyn std::error::Error>> {
    let http: Arc<dyn HttpClient> = Arc::new(ReqwestHttpClient::new(HTTP_TIMEOUT)?);
    let cache_dir = std::env::temp_dir().join(format!("scio-meta-snap-{}", std::process::id()));
    let sync = DataSyncService::new(cache_dir.clone(), Arc::clone(&http))?;
    let (db, _) = sync.sync(args.patch.as_deref()).await?;
    let total = db.champions.len();
    let result = build_snapshot(Arc::new(db), http, args.concurrency).await;
    let _ = fs::remove_dir_all(&cache_dir);
    let (snapshot, coverage) = result?;
    let size = write_snapshot_file(&args.output, &snapshot)?;
    let _ = writeln!(
        io::stderr(),
        "meta-snapshot OK: patch={} entries={} matchups={} rift={}/{total} aram={}/{total} opgg=({}/{}) lola=({}/{}) mayhem={} size={size}B",
        snapshot.patch,
        snapshot.entries.len(),
        snapshot.matchups.len(),
        coverage.rift_champions,
        coverage.aram_champions,
        coverage.opgg_rift_champions,
        coverage.opgg_aram_champions,
        coverage.lolalytics_rift_champions,
        coverage.lolalytics_aram_champions,
        coverage.mayhem_champions,
    );
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args = parse_args(std::env::args().skip(1))?;
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    rt.block_on(run(&args))
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::path::PathBuf;
    use std::sync::{Arc, Mutex};

    use scio_core::config::EloBracket;
    use scio_core::data::types::{
        AramBalanceModifiers, AugmentEntry, AugmentRarity, ChampionArchetype, ChampionBaseStats,
        ChampionProfile, DamageProfile, PatchDatabase, ScalingCurve,
    };
    use scio_core::error::CoreError;
    use scio_core::http::{BoxFuture, HttpClient};
    use scio_core::meta::lolalytics::LolalyticsProvider;
    use scio_core::meta::opgg::OpGgProvider;
    use scio_core::meta::snapshot::snapshot_key;
    use scio_core::meta::types::{LaneRole, MetaQuery, MetaSource};
    use scio_core::meta::ugg::UggProvider;

    use super::{build_snapshot, parse_args};

    const ARAM_WR_URL: &str = "https://lol-api-champion.op.gg/api/global/champions/aram?tier=all";

    #[derive(Debug)]
    struct StubHttp {
        routes: BTreeMap<String, String>,
        hits: Mutex<BTreeMap<String, usize>>,
    }

    impl StubHttp {
        fn new(routes: BTreeMap<String, String>) -> Self {
            Self {
                routes,
                hits: Mutex::new(BTreeMap::new()),
            }
        }

        fn hits_for(&self, url: &str) -> usize {
            self.hits
                .lock()
                .ok()
                .and_then(|map| map.get(url).copied())
                .unwrap_or(0)
        }
    }

    impl HttpClient for StubHttp {
        fn get_text<'a>(&'a self, url: &'a str) -> BoxFuture<'a, Result<String, CoreError>> {
            if let Ok(mut map) = self.hits.lock() {
                let count = map.entry(url.to_owned()).or_insert(0);
                *count = count.saturating_add(1);
            }
            let reply = self
                .routes
                .get(url)
                .cloned()
                .ok_or_else(|| CoreError::Http {
                    url: url.to_owned(),
                    message: String::from("statut HTTP 404"),
                });
            Box::pin(async move { reply })
        }
    }

    fn sample_db() -> PatchDatabase {
        let champ = ChampionProfile {
            id: 103,
            key: String::from("Ahri"),
            name: String::from("Ahri"),
            archetypes: vec![ChampionArchetype::Mage],
            primary_role: Some(LaneRole::Mid),
            damage_profile: DamageProfile {
                physical: 0.15,
                magic: 0.83,
                true_dmg: 0.02,
            },
            scaling: ScalingCurve::default(),
            aram_modifiers: AramBalanceModifiers::default(),
            base_stats: ChampionBaseStats::default(),
        };
        let aug = AugmentEntry {
            id: 3,
            api_name: String::from("ARAM_ADAPt"),
            name: String::from("Adaptation"),
            rarity: AugmentRarity::Silver,
            description: String::new(),
            tags: Vec::new(),
            is_aram_mayhem: true,
            icon: String::new(),
        };
        PatchDatabase {
            patch: String::from("16.23.1"),
            locale: String::from("fr_FR"),
            complete: true,
            items: BTreeMap::new(),
            champions: BTreeMap::from([(103, champ)]),
            augments: BTreeMap::from([(3, aug)]),
        }
    }

    fn sample_opgg() -> String {
        let counters: Vec<String> = (1..=15)
            .map(|id| format!(r#"{{"champion_id":{id},"play":100,"win":45}}"#))
            .collect();
        format!(
            r#"{{"data":{{"summary":{{"average_stats":{{"win_rate":0.51,"play":9000}}}},
              "starter_items":[{{"ids":[1056],"play":1000,"win":510,"pick_rate":0.8}}],
              "core_items":[{{"ids":[3118,4645,3157],"play":1000,"win":520,"pick_rate":0.4}}],
              "counters":[{}]}}}}"#,
            counters.join(",")
        )
    }

    fn sample_lola() -> String {
        String::from(
            r#"<script type="qwik/json">{"objs":[
              {"avgWr":"1","boots":"2","item1":"4"},51.5,["3"],[3020,53.0,55.0,5000,12],["5"],[3118,53.2,60.0,6000,11]
            ]}</script>"#,
        )
    }

    fn sample_mayhem() -> String {
        String::from(
            r#"<script>self.__next_f.push([1,"46:[\"$\",{\"data\":[{\"id\":3,\"tier\":0,\"performance\":92.3,\"popular\":2.2,\"name\":\"ADAPt\"}]}]\n"])</script>"#,
        )
    }

    fn sample_aram_wr() -> String {
        String::from(r#"{"data":[{"id":103,"average_stats":{"play":500,"win_rate":0.53}}]}"#)
    }

    #[test]
    fn cli_args_parse_and_validate_concurrency() -> std::io::Result<()> {
        let parsed = parse_args([
            String::from("--output"),
            String::from("out.json.gz"),
            String::from("--concurrency"),
            String::from("4"),
            String::from("--patch"),
            String::from("16.23.1"),
        ])?;
        assert_eq!(parsed.output, PathBuf::from("out.json.gz"));
        assert_eq!(parsed.concurrency, 4);
        assert_eq!(parsed.patch.as_deref(), Some("16.23.1"));
        assert!(parse_args([String::from("--concurrency"), String::from("0")]).is_err());
        Ok(())
    }

    #[tokio::test]
    async fn build_snapshot_stores_full_matchups_caches_ugg_and_rejects_broken_mode()
    -> Result<(), CoreError> {
        let db = Arc::new(sample_db());
        let mid = MetaQuery {
            patch: String::from("16.23.1"),
            champion_id: 103,
            champion_key: String::from("Ahri"),
            role: LaneRole::Mid,
            elo: EloBracket::EmeraldPlus,
            opponent_id: None,
        };
        let aram = MetaQuery {
            role: LaneRole::Aram,
            elo: EloBracket::AllRanks,
            ..mid.clone()
        };
        let aram_only = BTreeMap::from([
            (String::from(ARAM_WR_URL), sample_aram_wr()),
            (OpGgProvider::build_url(&aram), sample_opgg()),
            (LolalyticsProvider::build_url(&aram), sample_lola()),
            (OpGgProvider::mayhem_augments_url("Ahri"), sample_mayhem()),
        ]);
        let mut full_routes = aram_only.clone();
        let _ = full_routes.insert(OpGgProvider::build_url(&mid), sample_opgg());
        let _ = full_routes.insert(LolalyticsProvider::build_url(&mid), sample_lola());
        let http = Arc::new(StubHttp::new(full_routes));
        let (snap, cov) = build_snapshot(Arc::clone(&db), Arc::<StubHttp>::clone(&http), 2).await?;
        assert_eq!(
            (cov.rift_champions, cov.aram_champions, cov.mayhem_champions),
            (1, 1, 1)
        );
        let mid_key = snapshot_key(103, LaneRole::Mid, EloBracket::EmeraldPlus);
        assert_eq!(
            snap.entries.get(&mid_key).map(|d| d.source),
            Some(MetaSource::Composite)
        );
        let matchups = snap
            .matchups
            .get(&mid_key)
            .ok_or(CoreError::OfflineCacheUnavailable)?;
        assert_eq!((matchups.games, matchups.matchups.len()), (9000, 15));
        assert!(snap.entries.contains_key(&snapshot_key(
            103,
            LaneRole::AramMayhem,
            EloBracket::AllRanks
        )));
        assert_eq!(http.hits_for(&UggProvider::build_url(&mid)?), 1);
        assert!(
            build_snapshot(db, Arc::new(StubHttp::new(aram_only)), 2)
                .await
                .is_err()
        );
        Ok(())
    }
}
