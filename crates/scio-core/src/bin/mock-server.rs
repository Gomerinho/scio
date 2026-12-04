#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::io::{self, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use scio_core::ai::build_advisor;
use scio_core::ai::context::{build_augment_context, build_match_context};
use scio_core::ai::coordinator::AiCoordinator;
use scio_core::ai::types::DecisionAdvisor;
use scio_core::config::{AiProvider, AppConfig};
use scio_core::connector::{LiveConnectorCoordinator, apply_live_snapshot};
use scio_core::data::builtin::builtin_fallback_db;
use scio_core::data::icons::icon_manifest;
use scio_core::data::types::{AugmentPool, GameMap, PatchDatabase};
use scio_core::engine::draft::{DraftInputs, DraftStats, build_draft_coach};
use scio_core::engine::threat::compute_enemy_threat;
use scio_core::engine::{
    BuildChoice, ChampSelectContext, build_champ_select_bundle, evaluate_match_for_target,
    meta_query_for_match, resolve_lane_role,
};
use scio_core::http::{AiHttpClient, JsonHttpClient};
use scio_core::lcu::types::ImportRunesRequest;
use scio_core::meta::fallback::{NoopLcuRuneProvider, build_fallback_meta};
use scio_core::meta::mayhem::{evaluate_offered_augments, synergies_for};
use scio_core::meta::types::{LaneRole, MetaBuildData, MetaQuery};
use scio_core::mock::{MockEngine, overlay_preview};
use scio_core::replay::{ReplayLocalClient, ReplayTape, default_replays_dir, latest_replay_file};
use scio_core::secrets::{provider_secret_key, status_from_map};
use scio_core::state::{
    AppSnapshot, GameMode, MayhemAugmentSnapshot, MayhemStateSnapshot, MockScenarioId, StateMachine,
};
use serde::Deserialize;

struct ReplaySession {
    client: Arc<ReplayLocalClient>,
    coordinator: LiveConnectorCoordinator,
    started_at: Instant,
    speed: f64,
}

impl ReplaySession {
    fn new(tape: ReplayTape, speed: f64, lockfile_path: PathBuf) -> io::Result<Self> {
        std::fs::write(&lockfile_path, "LeagueClient:1:1421:replay:http")?;
        let client = Arc::new(ReplayLocalClient::new(tape));
        let coordinator = LiveConnectorCoordinator::new(
            Arc::<ReplayLocalClient>::clone(&client),
            Some(lockfile_path),
            None,
        );
        Ok(Self {
            client,
            coordinator,
            started_at: Instant::now(),
            speed,
        })
    }

    fn elapsed_ms(&self) -> u64 {
        let scaled = self.started_at.elapsed().mul_f64(self.speed);
        u64::try_from(scaled.as_millis()).unwrap_or(u64::MAX)
    }

    fn response_at(&self, path: &str, elapsed_ms: u64) -> Option<(u16, String)> {
        self.client
            .tape()
            .response_at(path, elapsed_ms)
            .map(|ex| (ex.status, ex.body.clone()))
    }
}

struct DevRuntime {
    machine: StateMachine,
    mock: MockEngine,
    config: AppConfig,
    build_choice: BuildChoice,
    db: PatchDatabase,
    secrets: BTreeMap<String, String>,
    ai: AiCoordinator,
    ai_http: Arc<dyn JsonHttpClient>,
    tokio_rt: tokio::runtime::Runtime,
    replay: Option<ReplaySession>,
}

impl DevRuntime {
    fn with_replay(replay: Option<ReplaySession>) -> io::Result<Self> {
        let ai_http: Arc<dyn JsonHttpClient> = Arc::new(
            AiHttpClient::new(Duration::from_millis(1_600))
                .map_err(|err| io::Error::other(err.to_string()))?,
        );
        let tokio_rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?;
        Ok(Self {
            machine: StateMachine::default(),
            mock: MockEngine::default(),
            config: AppConfig::default(),
            build_choice: BuildChoice::default(),
            db: builtin_fallback_db(),
            secrets: BTreeMap::new(),
            ai: AiCoordinator::default(),
            ai_http,
            tokio_rt,
            replay,
        })
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ScenarioPayload {
    scenario: MockScenarioId,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AdvancePayload {
    delta_sec: u32,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct BackPayload {
    gold: u32,
}

#[derive(Deserialize)]
struct SpellsPayload {
    spells: [u32; 2],
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ChampSelectPayload {
    #[serde(default)]
    opponent_override: Option<String>,
    #[serde(default)]
    role_override: Option<LaneRole>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AugmentSearchPayload {
    query: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct MayhemEvalPayload {
    offered: Vec<MayhemAugmentSnapshot>,
    picked: Vec<MayhemAugmentSnapshot>,
    rerolls_remaining: u8,
    #[serde(default)]
    reroll_available: Vec<bool>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SecretSetPayload {
    provider: AiProvider,
    api_key: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SecretClearPayload {
    provider: AiProvider,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AiMatchPayload {
    #[serde(default)]
    force: bool,
}

#[derive(Deserialize)]
struct OverlayPreviewPayload {
    aram: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AiAugmentsPayload {
    offered: Vec<MayhemAugmentSnapshot>,
    picked: Vec<MayhemAugmentSnapshot>,
    rerolls_remaining: u8,
    #[serde(default)]
    force: bool,
}

fn json_ok<T: serde::Serialize>(value: &T) -> (u16, String) {
    serde_json::to_string(value).map_or_else(
        |err| (500, format!(r#"{{"error":"{err}"}}"#)),
        |body| (200, body),
    )
}

fn apply_snapshot(rt: &mut DevRuntime, next: AppSnapshot) -> (u16, String) {
    if !StateMachine::can_transition(rt.machine.snapshot().phase, next.phase) {
        let _ = rt.machine.reset_to_idle();
    }
    let previous = rt.machine.snapshot().phase;
    match rt.machine.transition_to(next) {
        Ok(snapshot) => {
            let _ = rt.build_choice.reconcile(previous, snapshot);
            json_ok(snapshot)
        }
        Err(err) => (400, format!(r#"{{"error":"{err}"}}"#)),
    }
}

fn handle_overlay_preview(rt: &DevRuntime, body: &str) -> (u16, String) {
    match serde_json::from_str::<OverlayPreviewPayload>(body) {
        Ok(payload) => json_ok(&overlay_preview(
            payload.aram,
            &rt.db,
            rt.config.elo_bracket,
        )),
        Err(err) => (400, format!(r#"{{"error":"{err}"}}"#)),
    }
}

fn handle_decision(rt: &DevRuntime) -> (u16, String) {
    let snap = rt.machine.snapshot();
    let Some(in_game) = snap.in_game.as_ref() else {
        return json_ok(&Option::<()>::None);
    };
    let mode = snap.game_mode.unwrap_or(GameMode::RankedSolo);
    let query = meta_query_for_match(
        in_game,
        mode,
        rt.db.patch.clone(),
        rt.config.elo_bracket,
        &rt.db,
    );
    let mut meta = build_fallback_meta(&query, Some(&rt.db), &NoopLcuRuneProvider);
    if query.role.is_aram_like() {
        meta.augment_synergies = synergies_for(&query.champion_key, Some(&rt.db));
    }
    let selection = rt.build_choice.selection(query.champion_id);
    json_ok(&evaluate_match_for_target(
        in_game, mode, &rt.db, &meta, selection,
    ))
}

fn build_dev_advisor(rt: &DevRuntime) -> Option<Box<dyn DecisionAdvisor>> {
    let secret = provider_secret_key(rt.config.ai.provider)
        .and_then(|slot| rt.secrets.get(slot))
        .map(String::as_str);
    build_advisor(&rt.config.ai, secret, Arc::clone(&rt.ai_http), true)
        .ok()
        .flatten()
}

fn handle_ai_match(rt: &mut DevRuntime, body: &str) -> (u16, String) {
    let payload: AiMatchPayload =
        serde_json::from_str(body).unwrap_or(AiMatchPayload { force: false });
    let snap = rt.machine.snapshot();
    let Some(in_game) = snap.in_game.as_ref() else {
        return json_ok(&Option::<()>::None);
    };
    let mode = snap.game_mode.unwrap_or(GameMode::RankedSolo);
    let query = meta_query_for_match(
        in_game,
        mode,
        rt.db.patch.clone(),
        rt.config.elo_bracket,
        &rt.db,
    );
    let meta = build_fallback_meta(&query, Some(&rt.db), &NoopLcuRuneProvider);
    let selection = rt.build_choice.selection(query.champion_id);
    let decision = evaluate_match_for_target(in_game, mode, &rt.db, &meta, selection);
    let ctx = build_match_context(in_game, mode, &decision, &rt.db);
    let advisor = build_dev_advisor(rt);
    match rt.tokio_rt.block_on(rt.ai.advise_match(
        &ctx,
        &rt.config.ai,
        advisor.as_deref(),
        payload.force,
    )) {
        Ok(envelope) => json_ok(&envelope),
        Err(err) => (400, format!(r#"{{"error":"{err}"}}"#)),
    }
}

fn handle_ai_augments(rt: &mut DevRuntime, body: &str) -> (u16, String) {
    let payload: AiAugmentsPayload = match serde_json::from_str(body) {
        Ok(parsed) => parsed,
        Err(err) => return (400, format!(r#"{{"error":"{err}"}}"#)),
    };
    let snap = rt.machine.snapshot();
    let in_game = snap.in_game.as_ref();
    let mode = snap.game_mode.unwrap_or(GameMode::AramMayhem);
    let threat = in_game.map(|ig| compute_enemy_threat(ig, &rt.db, GameMap::from_game_mode(mode)));
    let champ = in_game.map_or("Jinx", |ig| ig.active_champion.as_str());
    let available = in_game
        .and_then(|ig| ig.mayhem.as_ref())
        .map_or_default(MayhemStateSnapshot::available_rerolls);
    let local = evaluate_offered_augments(
        champ,
        &payload.offered,
        &payload.picked,
        (payload.rerolls_remaining, &available),
        (threat.as_ref(), Some(&rt.db), &[]),
    );
    let ctx = build_augment_context(
        in_game,
        &payload.offered,
        &payload.picked,
        payload.rerolls_remaining,
        (&local, threat.as_ref(), &rt.db),
    );
    let advisor = build_dev_advisor(rt);
    match rt.tokio_rt.block_on(rt.ai.advise_augments(
        &ctx,
        &rt.config.ai,
        advisor.as_deref(),
        payload.force,
    )) {
        Ok(envelope) => json_ok(&envelope),
        Err(err) => (400, format!(r#"{{"error":"{err}"}}"#)),
    }
}

fn fallback_meta_for(
    rt: &DevRuntime,
    champ_id: u32,
    key: String,
    role: LaneRole,
    opp: Option<u32>,
) -> MetaBuildData {
    let query = MetaQuery {
        patch: rt.db.patch.clone(),
        champion_id: champ_id,
        champion_key: key,
        role,
        elo: rt.config.elo_bracket,
        opponent_id: opp,
    };
    if champ_id == 0 {
        return MetaBuildData::empty_for(&query);
    }
    let mut meta = build_fallback_meta(&query, Some(&rt.db), &NoopLcuRuneProvider);
    if role.is_aram_like() {
        meta.augment_synergies = synergies_for(&query.champion_key, Some(&rt.db));
    }
    meta
}

fn handle_augment_ranking(rt: &DevRuntime) -> (u16, String) {
    let synergies = rt
        .machine
        .snapshot()
        .in_game
        .as_ref()
        .map_or_default(|ig| synergies_for(&ig.active_champion, Some(&rt.db)));
    json_ok(&synergies)
}

fn handle_draft_coach(rt: &DevRuntime, body: &str) -> (u16, String) {
    let payload: ChampSelectPayload = serde_json::from_str(body).unwrap_or_default();
    let snap = rt.machine.snapshot();
    let coach = snap.champ_select.as_ref().map(|cs| {
        build_draft_coach(
            cs,
            snap.game_mode.unwrap_or(GameMode::RankedSolo),
            DraftInputs {
                db: &rt.db,
                pool: &rt.config.champion_pool,
                stats: &DraftStats::default(),
                opponent_override: payload.opponent_override.as_deref(),
                role_override: payload.role_override,
            },
        )
    });
    json_ok(&coach)
}

fn handle_champ_select_bundle(rt: &DevRuntime, body: &str) -> (u16, String) {
    let payload: ChampSelectPayload = serde_json::from_str(body).unwrap_or_default();
    let snap = rt.machine.snapshot();
    let Some(cs) = snap.champ_select.as_ref() else {
        return json_ok(&Option::<()>::None);
    };
    let mode = snap.game_mode.unwrap_or(GameMode::RankedSolo);
    let champ_profile = rt
        .db
        .champion_by_id(cs.local_champion_id)
        .or_else(|| rt.db.champion_by_name(&cs.local_champion));
    let (role, _) = resolve_lane_role(
        mode,
        &cs.assigned_role,
        payload.role_override,
        (
            &cs.local_champion,
            champ_profile,
            Some(&rt.config.champion_pool),
        ),
    );
    let override_id = payload
        .opponent_override
        .as_deref()
        .and_then(|name| rt.db.champion_by_name(name))
        .map(|champ| champ.id);
    let effective_opp = override_id.or(cs.detected_opponent_id);
    let local_meta = fallback_meta_for(
        rt,
        cs.local_champion_id,
        cs.local_champion.clone(),
        role,
        effective_opp,
    );
    let opp_meta = effective_opp
        .filter(|_| !role.is_aram_like())
        .map(|opp_id| {
            let opp_key = rt
                .db
                .champion_by_id(opp_id)
                .map_or_else(|| cs.detected_opponent.clone(), |c| c.key.clone());
            fallback_meta_for(rt, opp_id, opp_key, role, None)
        });
    let ctx = ChampSelectContext {
        db: &rt.db,
        pool: &rt.config.champion_pool,
        opponent_override: payload.opponent_override.as_deref(),
        role_override: payload.role_override,
        flash_key: rt.config.flash_key,
    };
    json_ok(&build_champ_select_bundle(
        cs,
        mode,
        local_meta,
        opp_meta.as_ref(),
        ctx,
    ))
}

fn handle_mock_post(rt: &mut DevRuntime, path: &str, body: &str) -> Option<(u16, String)> {
    match path {
        "/mock/scenario" => Some(match serde_json::from_str::<ScenarioPayload>(body) {
            Ok(payload) => {
                rt.ai.reset();
                rt.build_choice = BuildChoice::default();
                let next = rt.mock.load_scenario(payload.scenario);
                apply_snapshot(rt, next)
            }
            Err(err) => (400, format!(r#"{{"error":"{err}"}}"#)),
        }),
        "/mock/advance" => Some(match serde_json::from_str::<AdvancePayload>(body) {
            Ok(payload) => {
                let next = rt.mock.advance_time(payload.delta_sec);
                apply_snapshot(rt, next)
            }
            Err(err) => (400, format!(r#"{{"error":"{err}"}}"#)),
        }),
        "/mock/back" => Some(match serde_json::from_str::<BackPayload>(body) {
            Ok(payload) => {
                let next = rt.mock.simulate_back(payload.gold);
                apply_snapshot(rt, next)
            }
            Err(err) => (400, format!(r#"{{"error":"{err}"}}"#)),
        }),
        "/mock/combat" => {
            let next = rt.mock.toggle_combat();
            Some(apply_snapshot(rt, next))
        }
        "/mock/import-runes" => {
            let parsed: ImportRunesRequest = serde_json::from_str(body).unwrap_or_default();
            let next = rt.mock.simulate_rune_import(parsed.page.as_ref());
            Some(apply_snapshot(rt, next))
        }
        "/mock/import-item-set" => {
            let title = rt
                .machine
                .snapshot()
                .champ_select
                .as_ref()
                .map(|cs| format!("Scio • {}", cs.local_champion));
            let next = rt.mock.simulate_item_set_import(title.as_deref());
            Some(apply_snapshot(rt, next))
        }
        "/mock/import-spells" => {
            let payload: SpellsPayload = match serde_json::from_str(body) {
                Ok(payload) => payload,
                Err(err) => return Some((400, format!(r#"{{"error":"{err}"}}"#))),
            };
            let next = rt.mock.simulate_summoner_spells_import(payload.spells);
            Some(apply_snapshot(rt, next))
        }
        "/mock/reroll-augments" => {
            let next = rt.mock.simulate_mayhem_reroll();
            Some(apply_snapshot(rt, next))
        }
        _ => None,
    }
}

fn handle_secret_post(rt: &mut DevRuntime, path: &str, body: &str) -> Option<(u16, String)> {
    match path {
        "/secrets/set" => Some(match serde_json::from_str::<SecretSetPayload>(body) {
            Ok(payload) => {
                if let Some(slot) = provider_secret_key(payload.provider) {
                    let _ = rt
                        .secrets
                        .insert(String::from(slot), payload.api_key.trim().to_owned());
                }
                rt.ai.invalidate_cache();
                json_ok(&status_from_map(&rt.secrets))
            }
            Err(err) => (400, format!(r#"{{"error":"{err}"}}"#)),
        }),
        "/secrets/clear" => Some(match serde_json::from_str::<SecretClearPayload>(body) {
            Ok(payload) => {
                if let Some(slot) = provider_secret_key(payload.provider) {
                    let _ = rt.secrets.remove(slot);
                }
                rt.ai.invalidate_cache();
                json_ok(&status_from_map(&rt.secrets))
            }
            Err(err) => (400, format!(r#"{{"error":"{err}"}}"#)),
        }),
        _ => None,
    }
}

fn handle_build_choice(rt: &mut DevRuntime, body: &str) -> (u16, String) {
    match serde_json::from_str::<BuildChoice>(body) {
        Ok(choice) => {
            rt.build_choice = choice.for_match(rt.machine.snapshot(), &rt.db);
            json_ok(&rt.build_choice)
        }
        Err(err) => (400, format!(r#"{{"error":"{err}"}}"#)),
    }
}

fn handle_data_post(rt: &mut DevRuntime, path: &str, body: &str) -> (u16, String) {
    if let Some(resp) = handle_secret_post(rt, path, body) {
        return resp;
    }
    match path {
        "/config" => match serde_json::from_str::<AppConfig>(body) {
            Ok(mut next) => {
                next.sanitize();
                if let Err(err) = next.validate() {
                    return (400, format!(r#"{{"error":"{err}"}}"#));
                }
                rt.config = next;
                json_ok(&rt.config)
            }
            Err(err) => (400, format!(r#"{{"error":"{err}"}}"#)),
        },
        "/build-choice" => handle_build_choice(rt, body),
        "/decision" => handle_decision(rt),
        "/overlay/preview" => handle_overlay_preview(rt, body),
        "/ai/match" => handle_ai_match(rt, body),
        "/ai/augments" => handle_ai_augments(rt, body),
        "/champ-select/bundle" => handle_champ_select_bundle(rt, body),
        "/draft-coach" => handle_draft_coach(rt, body),
        "/augments/search" => match serde_json::from_str::<AugmentSearchPayload>(body) {
            Ok(payload) => {
                let hits: Vec<_> = rt
                    .db
                    .search_augments(&payload.query, Some(AugmentPool::Mayhem))
                    .into_iter()
                    .take(12)
                    .cloned()
                    .collect();
                json_ok(&hits)
            }
            Err(err) => (400, format!(r#"{{"error":"{err}"}}"#)),
        },
        "/augments/ranking" => handle_augment_ranking(rt),
        "/mayhem/evaluate" => match serde_json::from_str::<MayhemEvalPayload>(body) {
            Ok(payload) => {
                let champ = rt
                    .machine
                    .snapshot()
                    .in_game
                    .as_ref()
                    .map_or("Jinx", |ig| ig.active_champion.as_str());
                let advice = evaluate_offered_augments(
                    champ,
                    &payload.offered,
                    &payload.picked,
                    (payload.rerolls_remaining, &payload.reroll_available),
                    (None, Some(&rt.db), &[]),
                );
                json_ok(&advice)
            }
            Err(err) => (400, format!(r#"{{"error":"{err}"}}"#)),
        },
        _ => (404, String::from(r#"{"error":"route inconnue"}"#)),
    }
}

fn sync_replay_snapshot(rt: &mut DevRuntime, elapsed_ms: u64) {
    let Some(replay) = rt.replay.as_mut() else {
        return;
    };
    replay.client.set_time_ms(elapsed_ms);
    let current = rt.machine.snapshot().clone();
    let next = rt
        .tokio_rt
        .block_on(replay.coordinator.poll_next(&current, Some(&rt.db)));
    let prev_phase = rt.machine.snapshot().phase;
    if apply_live_snapshot(&mut rt.machine, next).is_ok_and(|changed| changed) {
        let _ = rt.build_choice.reconcile(prev_phase, rt.machine.snapshot());
    }
}

fn route(rt: &mut DevRuntime, method: &str, path: &str, body: &str) -> (u16, String) {
    route_at(rt, method, path, body, None)
}

fn route_at(
    rt: &mut DevRuntime,
    method: &str,
    path: &str,
    body: &str,
    elapsed_override: Option<u64>,
) -> (u16, String) {
    if let Some(replay) = rt.replay.as_ref() {
        let elapsed_ms = elapsed_override.unwrap_or_else(|| replay.elapsed_ms());
        if method == "GET"
            && let Some(resp) = replay.response_at(path, elapsed_ms)
        {
            return resp;
        }
        if matches!(
            path,
            "/snapshot"
                | "/decision"
                | "/champ-select/bundle"
                | "/draft-coach"
                | "/ai/match"
                | "/ai/augments"
                | "/augments/ranking"
                | "/mayhem/evaluate"
        ) {
            sync_replay_snapshot(rt, elapsed_ms);
        }
    }
    match (method, path) {
        ("GET", "/snapshot") => json_ok(rt.machine.snapshot()),
        ("GET", "/config") => json_ok(&rt.config),
        ("GET", "/build-choice") => json_ok(&rt.build_choice),
        ("GET", "/secrets") => json_ok(&status_from_map(&rt.secrets)),
        ("GET", "/icons") => json_ok(&icon_manifest(&rt.db)),
        ("GET", "/champions") => {
            let mut names: Vec<String> = rt
                .db
                .champions
                .values()
                .map(|champ| champ.name.clone())
                .collect();
            names.sort();
            json_ok(&names)
        }
        ("POST", _) => {
            handle_mock_post(rt, path, body).unwrap_or_else(|| handle_data_post(rt, path, body))
        }
        _ => (404, String::from(r#"{"error":"route inconnue"}"#)),
    }
}

fn parse_content_length(headers: &str) -> usize {
    headers
        .lines()
        .find_map(|line| {
            let (name, value) = line.split_once(':')?;
            if name.eq_ignore_ascii_case("content-length") {
                value.trim().parse::<usize>().ok()
            } else {
                None
            }
        })
        .unwrap_or(0)
}

fn read_http_request(stream: &mut TcpStream) -> io::Result<(String, String, String)> {
    let mut buffer = Vec::new();
    let mut chunk = [0_u8; 1024];
    let header_end = loop {
        let read = stream.read(&mut chunk)?;
        if read == 0 {
            return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "eof"));
        }
        buffer.extend_from_slice(&chunk[..read]);
        if let Some(pos) = buffer.windows(4).position(|win| win == b"\r\n\r\n") {
            break pos + 4;
        }
        if buffer.len() > 65_536 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "header trop grand",
            ));
        }
    };

    let head = String::from_utf8_lossy(&buffer[..header_end]).into_owned();
    let content_len = parse_content_length(&head);
    while buffer.len().saturating_sub(header_end) < content_len {
        let read = stream.read(&mut chunk)?;
        if read == 0 {
            break;
        }
        buffer.extend_from_slice(&chunk[..read]);
    }

    let first_line = head.lines().next().unwrap_or("");
    let mut parts = first_line.split_whitespace();
    let method = String::from(parts.next().unwrap_or(""));
    let path = String::from(parts.next().unwrap_or(""));
    let body_end = (header_end + content_len).min(buffer.len());
    let body = String::from_utf8_lossy(&buffer[header_end..body_end]).into_owned();
    Ok((method, path, body))
}

fn write_http_response(stream: &mut TcpStream, status: u16, body: &str) -> io::Result<()> {
    let reason = match status {
        200..=299 => "OK",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        _ => "Internal Server Error",
    };
    let response = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(response.as_bytes())
}

struct ServerArgs {
    replay_path: Option<PathBuf>,
    replay_latest: bool,
    speed: f64,
}

fn parse_args<I: IntoIterator<Item = String>>(args: I) -> io::Result<ServerArgs> {
    let mut out = ServerArgs {
        replay_path: None,
        replay_latest: false,
        speed: 1.0,
    };
    let mut iter = args.into_iter();
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--" => {}
            "--replay" => {
                let value = iter.next().ok_or_else(|| {
                    io::Error::new(io::ErrorKind::InvalidInput, "--replay requiert un chemin")
                })?;
                out.replay_path = Some(PathBuf::from(value));
                out.replay_latest = false;
            }
            "--replay-latest" => {
                out.replay_latest = true;
            }
            "--speed" => {
                let raw = iter.next().ok_or_else(|| {
                    io::Error::new(io::ErrorKind::InvalidInput, "--speed requiert un nombre")
                })?;
                let speed = raw
                    .parse::<f64>()
                    .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "--speed invalide"))?;
                if !speed.is_finite() || speed <= 0.0 || speed > 1000.0 {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidInput,
                        "--speed doit être compris entre 0 et 1000",
                    ));
                }
                out.speed = speed;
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

fn resolve_replay_path(args: &ServerArgs) -> io::Result<Option<PathBuf>> {
    if let Some(path) = &args.replay_path {
        return Ok(Some(path.clone()));
    }
    if !args.replay_latest {
        return Ok(None);
    }
    let dir = default_replays_dir()
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "dossier replays introuvable"))?;
    latest_replay_file(&dir)?.map(Some).ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::NotFound,
            format!("aucun enregistrement trouvé dans {}", dir.display()),
        )
    })
}

fn main() -> io::Result<()> {
    let args = parse_args(std::env::args().skip(1))?;
    let replay = match resolve_replay_path(&args)? {
        Some(path) => {
            let tape = ReplayTape::load(&path).map_err(|err| io::Error::other(err.to_string()))?;
            let lockfile = std::env::temp_dir().join("scio-replay.lockfile");
            Some(ReplaySession::new(tape, args.speed, lockfile)?)
        }
        None => None,
    };
    let listener = TcpListener::bind("127.0.0.1:1421")?;
    let mut runtime = DevRuntime::with_replay(replay)?;
    for stream in listener.incoming() {
        let Ok(mut conn) = stream else {
            continue;
        };
        let Ok((method, path, body)) = read_http_request(&mut conn) else {
            continue;
        };
        let (status, payload) = route(&mut runtime, &method, &path, &body);
        let _ = write_http_response(&mut conn, status, &payload);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use scio_core::replay::ReplayTape;

    use super::{DevRuntime, ReplaySession, parse_args, route, route_at};

    #[test]
    fn http_routes_drive_mock_scenarios_and_decisions() -> std::io::Result<()> {
        let mut rt = DevRuntime::with_replay(None)?;
        let (cs_status, _) = route(
            &mut rt,
            "POST",
            "/mock/scenario",
            r#"{"scenario":"champSelectRanked"}"#,
        );
        assert_eq!(cs_status, 200);
        let (bundle_status, bundle_body) = route(
            &mut rt,
            "POST",
            "/champ-select/bundle",
            r#"{"opponentOverride":"Zed"}"#,
        );
        assert_eq!(bundle_status, 200);
        assert!(bundle_body.contains(r#""opponentName":"Zed""#));

        let (status, body) = route(
            &mut rt,
            "POST",
            "/mock/scenario",
            r#"{"scenario":"inGameRift"}"#,
        );
        assert_eq!(status, 200);
        assert!(body.contains(r#""phase":"inGame""#));

        let (dec_status, dec_body) =
            route(&mut rt, "POST", "/decision", r#"{"targetItemId":null}"#);
        assert_eq!(dec_status, 200);
        assert!(dec_body.contains(r#""backBasket""#));
        assert!(dec_body.contains(r#""enemySummoners""#));
        let (ai_status, ai_body) = route(
            &mut rt,
            "POST",
            "/ai/match",
            r#"{"targetItemId":null,"force":true}"#,
        );
        assert_eq!(ai_status, 200);
        assert!(ai_body.contains(r#""advice""#));
        assert!(ai_body.contains(r#""budget""#));

        let (aug_status, aug_body) = route(
            &mut rt,
            "POST",
            "/augments/search",
            r#"{"query":"claquettes"}"#,
        );
        assert_eq!(aug_status, 200);
        assert!(aug_body.contains("Danseur de claquettes"));

        let (missing_status, _) = route(&mut rt, "GET", "/unknown", "");
        assert_eq!(missing_status, 404);
        Ok(())
    }

    #[test]
    fn http_routes_store_the_build_choice() -> std::io::Result<()> {
        let mut rt = DevRuntime::with_replay(None)?;
        let (set_status, _) = route(
            &mut rt,
            "POST",
            "/build-choice",
            r#"{"championId":103,"pageId":"1-2-3","targetItemId":null}"#,
        );
        assert_eq!(set_status, 200);
        let (_, stored) = route(&mut rt, "GET", "/build-choice", "");
        assert!(stored.contains(r#""pageId":"1-2-3""#));
        Ok(())
    }

    #[test]
    fn http_routes_support_role_override_and_item_set_import() -> std::io::Result<()> {
        let mut rt = DevRuntime::with_replay(None)?;
        let (cs_status, _) = route(
            &mut rt,
            "POST",
            "/mock/scenario",
            r#"{"scenario":"champSelectRanked"}"#,
        );
        assert_eq!(cs_status, 200);
        let (bundle_status, bundle_body) = route(
            &mut rt,
            "POST",
            "/champ-select/bundle",
            r#"{"opponentOverride":"Zed","roleOverride":"top"}"#,
        );
        assert_eq!(bundle_status, 200);
        assert!(bundle_body.contains(r#""resolvedRole":"top""#));
        assert!(bundle_body.contains(r#""roleOverridden":true"#));

        let (set_status, set_body) = route(
            &mut rt,
            "POST",
            "/mock/import-item-set",
            r#"{"variantLabel":"Alternative #2"}"#,
        );
        assert_eq!(set_status, 200);
        assert!(set_body.contains(r#""itemSetImported":true"#));
        Ok(())
    }

    #[test]
    fn cli_args_parse_replay_and_validate_speed() -> std::io::Result<()> {
        let args = parse_args([
            String::from("--replay"),
            String::from("game.jsonl.gz"),
            String::from("--speed"),
            String::from("4"),
        ])?;
        assert_eq!(args.replay_path, Some(PathBuf::from("game.jsonl.gz")));
        assert!((args.speed - 4.0).abs() < f64::EPSILON);
        assert!(parse_args([String::from("--speed"), String::from("0")]).is_err());
        Ok(())
    }

    #[test]
    fn replay_mode_serves_timed_endpoints_and_snapshots() -> std::io::Result<()> {
        let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/replays/sample-rift.jsonl.gz");
        let tape =
            ReplayTape::load(&fixture).map_err(|err| std::io::Error::other(err.to_string()))?;
        let lock_dir = tempfile::tempdir()?;
        let mut rt = DevRuntime::with_replay(Some(ReplaySession::new(
            tape,
            1.0,
            lock_dir.path().join("lockfile"),
        )?))?;

        let phase = route_at(
            &mut rt,
            "GET",
            "/lol-gameflow/v1/gameflow-phase",
            "",
            Some(150),
        );
        assert_eq!((phase.0, phase.1.as_str()), (200, r#""ChampSelect""#));
        assert_eq!(
            route_at(&mut rt, "GET", "/liveclientdata/allgamedata", "", Some(150)).0,
            404
        );
        let cs_snap = route_at(&mut rt, "GET", "/snapshot", "", Some(150));
        assert!(cs_snap.0 == 200 && cs_snap.1.contains(r#""phase":"champSelect""#));

        let live = route_at(
            &mut rt,
            "GET",
            "/liveclientdata/allgamedata",
            "",
            Some(6000),
        );
        assert!(live.0 == 200 && live.1.contains("780.0"));

        let ig = route_at(&mut rt, "GET", "/snapshot", "", Some(6000));
        assert!(
            ig.0 == 200
                && ig.1.contains(r#""phase":"inGame""#)
                && ig.1.contains(r#""activeChampion":"Ahri""#)
        );

        let dec = route_at(&mut rt, "POST", "/decision", "{}", Some(6000));
        assert!(dec.0 == 200 && dec.1.contains(r#""backBasket""#));
        Ok(())
    }
}
