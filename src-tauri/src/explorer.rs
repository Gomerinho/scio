use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use scio_core::data::types::GameMap;
use scio_core::engine::explore::{
    ExploreInputs, ExploreSheet, IndexedChampion, build_explore_sheet, champion_index,
};
use scio_core::meta::types::{LaneRole, MetaQuery};
use serde::Serialize;
use tauri::{AppHandle, Manager, State};
use tracing::info;

use crate::{AppController, resolve_active_db, resolve_meta_with_policy};

const PREFETCH_PAUSE: Duration = Duration::from_secs(2);

static PREFETCH_GENERATION: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExploreResult {
    pub champion: String,
    pub champion_id: u32,
    pub opponent: Option<String>,
    pub opponent_id: Option<u32>,
    pub role: LaneRole,
    #[serde(flatten)]
    pub sheet: ExploreSheet,
}

#[tauri::command]
pub async fn explore_champion(
    controller: State<'_, AppController>,
    champion: String,
    opponent: Option<String>,
    role: LaneRole,
) -> Result<ExploreResult, String> {
    let (elo, patch, db, local_only) = resolve_active_db(&controller)?;
    let profile = db
        .champion_by_name(&champion)
        .ok_or_else(|| format!("champion inconnu : {champion}"))?;
    let rival = opponent
        .as_deref()
        .filter(|_| !role.is_aram_like())
        .and_then(|name| db.champion_by_name(name));
    let mut query = MetaQuery {
        patch,
        champion_id: profile.id,
        champion_key: profile.key.clone(),
        role,
        elo,
        opponent_id: None,
    };
    let base = resolve_meta_with_policy(&controller, &query, &db, local_only).await?;
    let matchup_meta = match rival {
        Some(rival) => {
            query.opponent_id = Some(rival.id);
            Some(resolve_meta_with_policy(&controller, &query, &db, local_only).await?)
        }
        None => None,
    };
    let matchups = if local_only || role.is_aram_like() {
        None
    } else {
        controller
            .meta_service
            .fetch_matchups(profile.id, role, elo)
            .await
            .ok()
    };
    let flash_key = controller
        .with_runtime(|rt| Ok(rt.config.flash_key))
        .map_err(|err| err.to_string())?;
    let sheet = build_explore_sheet(&ExploreInputs {
        db: &db,
        map: if role.is_aram_like() {
            GameMap::HowlingAbyss
        } else {
            GameMap::SummonersRift
        },
        base: &base,
        matchup_meta: matchup_meta.as_ref(),
        opponent_id: rival.map(|r| r.id),
        matchups: matchups.as_ref(),
        aram_modifiers: role.is_aram_like().then_some(profile.aram_modifiers),
        flash_key,
    });
    Ok(ExploreResult {
        champion: profile.name.clone(),
        champion_id: profile.id,
        opponent: rival.map(|r| r.name.clone()),
        opponent_id: rival.map(|r| r.id),
        role,
        sheet,
    })
}

#[tauri::command]
pub async fn list_champion_index(
    controller: State<'_, AppController>,
) -> Result<Vec<IndexedChampion>, String> {
    let (elo, patch, db, local_only) = resolve_active_db(&controller)?;
    let snapshot = if local_only {
        None
    } else {
        controller.meta_service.snapshot_for(&patch).await
    };
    Ok(champion_index(&db, snapshot.as_deref(), elo))
}

fn pool_queue(controller: &AppController) -> Option<Vec<(LaneRole, String)>> {
    controller
        .with_runtime(|rt| {
            let pool = &rt.config.champion_pool;
            let roles = [
                (LaneRole::Top, &pool.top),
                (LaneRole::Jungle, &pool.jungle),
                (LaneRole::Mid, &pool.mid),
                (LaneRole::Bottom, &pool.bottom),
                (LaneRole::Support, &pool.support),
            ];
            Ok(roles
                .into_iter()
                .flat_map(|(role, names)| names.iter().map(move |name| (role, name.clone())))
                .collect())
        })
        .ok()
}

fn may_prefetch(controller: &AppController, generation: u64) -> bool {
    PREFETCH_GENERATION.load(Ordering::Relaxed) == generation
        && controller
            .with_runtime(|rt| Ok(rt.machine.snapshot().phase.allows_update()))
            .unwrap_or(false)
}

async fn prefetch_one(controller: &AppController, role: LaneRole, name: &str) {
    let Ok((elo, patch, db, local_only)) = resolve_active_db(controller) else {
        return;
    };
    let Some(profile) = db.champion_by_name(name).filter(|_| !local_only) else {
        return;
    };
    let query = MetaQuery {
        patch,
        champion_id: profile.id,
        champion_key: profile.key.clone(),
        role,
        elo,
        opponent_id: None,
    };
    let _ = resolve_meta_with_policy(controller, &query, &db, local_only).await;
}

pub fn spawn_pool_prefetch(app: &AppHandle) {
    let generation = PREFETCH_GENERATION.fetch_add(1, Ordering::Relaxed) + 1;
    let app = app.clone();
    drop(tauri::async_runtime::spawn(async move {
        let controller = app.state::<AppController>();
        let Some(queue) = pool_queue(&controller) else {
            return;
        };
        for (role, name) in &queue {
            if !may_prefetch(&controller, generation) {
                return;
            }
            prefetch_one(&controller, *role, name).await;
            tokio::time::sleep(PREFETCH_PAUSE).await;
        }
        info!(count = queue.len(), "méta du Champion Pool préchargée");
    }));
}
