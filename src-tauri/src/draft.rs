use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use scio_core::engine::draft::{
    DraftCoach, DraftInputs, DraftStats, build_draft_coach, pool_champions,
};
use scio_core::lcu::records::PersonalRecord;
use scio_core::meta::types::{ChampionMatchups, LaneRole, WinRateStat, elo_tier_slug};
use scio_core::state::{AppSnapshot, GameMode};
use tauri::{AppHandle, State};
use tokio::task::JoinSet;
use tracing::info;

use crate::{
    AppController, ResolvedChampSelectMeta, emit_snapshot, mark_live_champ_select_import,
    read_champ_select_import_state, resolve_champ_select_context, validate_live_import_target,
};

const DRAFT_STATS_TTL: Duration = Duration::from_mins(30);
const PERSONAL_TTL: Duration = Duration::from_mins(10);
const FAILURE_TTL: Duration = Duration::from_mins(1);

type MatchupKey = (u32, LaneRole, &'static str);

#[derive(Debug)]
struct Timed<T> {
    value: Option<T>,
    stored_at: Instant,
}

impl<T> Timed<T> {
    fn now(value: Option<T>) -> Self {
        Self {
            value,
            stored_at: Instant::now(),
        }
    }

    fn is_fresh(&self, ttl: Duration) -> bool {
        let ttl = if self.value.is_some() {
            ttl
        } else {
            FAILURE_TTL
        };
        self.stored_at.elapsed() < ttl
    }
}

#[derive(Debug, Default)]
pub(crate) struct DraftStatsCache {
    matchups: BTreeMap<MatchupKey, Timed<ChampionMatchups>>,
    aram: Option<Timed<BTreeMap<u32, WinRateStat>>>,
    personal: Option<Timed<BTreeMap<u32, PersonalRecord>>>,
}

impl DraftStatsCache {
    async fn aram_win_rates(&mut self, controller: &AppController) -> BTreeMap<u32, WinRateStat> {
        if !self
            .aram
            .as_ref()
            .is_some_and(|entry| entry.is_fresh(DRAFT_STATS_TTL))
        {
            let fetched = controller.meta_service.fetch_aram_win_rates().await.ok();
            self.aram = Some(Timed::now(fetched));
        }
        self.aram
            .as_ref()
            .and_then(|entry| entry.value.clone())
            .unwrap_or_default()
    }

    async fn personal_records(
        &mut self,
        controller: &AppController,
    ) -> BTreeMap<u32, PersonalRecord> {
        if self
            .personal
            .as_ref()
            .is_none_or(|entry| entry.stored_at.elapsed() >= PERSONAL_TTL)
        {
            let fetched = controller
                .coordinator
                .lock()
                .await
                .personal_records()
                .await
                .ok();
            self.personal = Some(Timed::now(fetched));
        }
        self.personal
            .as_ref()
            .and_then(|entry| entry.value.clone())
            .unwrap_or_default()
    }

    async fn pool_matchups(
        &mut self,
        controller: &AppController,
        champion_ids: &[u32],
        resolved: &ResolvedChampSelectMeta,
    ) -> BTreeMap<u32, ChampionMatchups> {
        let (role, elo) = (resolved.role, resolved.elo);
        let key = |id: u32| (id, role, elo_tier_slug(elo));
        let mut tasks = JoinSet::new();
        for &id in champion_ids {
            let cached = self.matchups.get(&key(id));
            if !cached.is_some_and(|entry| entry.is_fresh(DRAFT_STATS_TTL)) {
                let service = controller.meta_service.clone();
                let _ = tasks
                    .spawn(async move { (id, service.fetch_matchups(id, role, elo).await.ok()) });
            }
        }
        while let Some(done) = tasks.join_next().await {
            if let Ok((id, fetched)) = done {
                let _ = self.matchups.insert(key(id), Timed::now(fetched));
            }
        }
        champion_ids
            .iter()
            .filter_map(|&id| Some((id, self.matchups.get(&key(id))?.value.clone()?)))
            .collect()
    }
}

#[tauri::command]
pub(crate) async fn get_draft_coach(
    controller: State<'_, AppController>,
    opponent_override: Option<String>,
    role_override: Option<LaneRole>,
) -> Result<DraftCoach, String> {
    let (_, mode, cs_opt, pool) = read_champ_select_import_state(&controller)?;
    let Some(cs) = cs_opt else {
        return Err(String::from("aucune sélection de champion active"));
    };
    let resolved = resolve_champ_select_context(
        &controller,
        &cs,
        mode,
        &pool,
        (opponent_override.as_deref(), role_override),
    )?;
    let champion_ids: Vec<u32> = pool_champions(&resolved.db, &pool, resolved.role)
        .iter()
        .map(|profile| profile.id)
        .collect();
    let stats = draft_stats(&controller, mode, &champion_ids, &resolved).await;
    Ok(build_draft_coach(
        &cs,
        mode,
        DraftInputs {
            db: &resolved.db,
            pool: &pool,
            stats: &stats,
            opponent_override: opponent_override.as_deref(),
            role_override,
        },
    ))
}

async fn draft_stats(
    controller: &AppController,
    mode: GameMode,
    champion_ids: &[u32],
    resolved: &ResolvedChampSelectMeta,
) -> DraftStats {
    if resolved.local_only {
        return DraftStats::default();
    }
    let mut cache = controller.draft_stats.lock().await;
    let stats = if matches!(mode, GameMode::Aram | GameMode::AramMayhem) {
        DraftStats {
            aram_win_rates: cache.aram_win_rates(controller).await,
            ..DraftStats::default()
        }
    } else {
        DraftStats {
            pool_matchups: cache
                .pool_matchups(controller, champion_ids, resolved)
                .await,
            personal: cache.personal_records(controller).await,
            ..DraftStats::default()
        }
    };
    drop(cache);
    stats
}

#[tauri::command]
pub(crate) async fn import_summoner_spells(
    app: AppHandle,
    controller: State<'_, AppController>,
    spells: [u32; 2],
    expected_champion_id: u32,
) -> Result<AppSnapshot, String> {
    let (is_mock, _, cs_opt, _) = read_champ_select_import_state(&controller)?;
    if is_mock {
        let snapshot = controller
            .with_runtime(|rt| {
                let next = rt.mock.simulate_summoner_spells_import(spells);
                Ok(rt.machine.transition_to(next)?.clone())
            })
            .map_err(|err| err.to_string())?;
        emit_snapshot(&app, &snapshot)?;
        return Ok(snapshot);
    }

    let cs = validate_live_import_target(
        cs_opt,
        Some(expected_champion_id),
        "sélectionnez d'abord un champion avant d'importer les sorts",
    )?;
    controller
        .coordinator
        .lock()
        .await
        .import_summoner_spells(spells)
        .await
        .map_err(|err| err.to_string())?;
    let (snapshot, changed) = mark_live_champ_select_import(
        &controller,
        cs.local_champion_id,
        String::from("Sorts d'invocateur importés dans le client"),
        |active_cs| active_cs.spells = spells,
    )?;
    info!(?spells, "sorts d'invocateur importés sur clic explicite");
    if changed {
        emit_snapshot(&app, &snapshot)?;
    }
    Ok(snapshot)
}
