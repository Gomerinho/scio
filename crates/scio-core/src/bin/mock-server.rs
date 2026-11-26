use std::collections::BTreeMap;
use std::io::{self, Read, Write};
use std::net::{TcpListener, TcpStream};

use scio_core::config::{AiProvider, AppConfig};
use scio_core::data::builtin::builtin_fallback_db;
use scio_core::data::types::PatchDatabase;
use scio_core::engine::{
    build_champ_select_bundle, evaluate_match_for_target, lane_role_from_mode, meta_query_for_match,
};
use scio_core::meta::fallback::{NoopLcuRuneProvider, build_fallback_meta};
use scio_core::meta::mayhem::{evaluate_offered_augments, synergies_for};
use scio_core::meta::types::{MetaQuery, RunePageRecommendation};
use scio_core::mock::MockEngine;
use scio_core::secrets::{SecretStatus, provider_secret_key};
use scio_core::state::{
    AppSnapshot, GameMode, MayhemAugmentSnapshot, MockScenarioId, StateMachine,
};
use serde::Deserialize;

struct DevRuntime {
    machine: StateMachine,
    mock: MockEngine,
    config: AppConfig,
    db: PatchDatabase,
    secrets: BTreeMap<String, String>,
}

impl Default for DevRuntime {
    fn default() -> Self {
        Self {
            machine: StateMachine::default(),
            mock: MockEngine::default(),
            config: AppConfig::default(),
            db: builtin_fallback_db(),
            secrets: BTreeMap::new(),
        }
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
#[serde(rename_all = "camelCase")]
struct DecisionPayload {
    #[serde(default)]
    target_item_id: Option<u32>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ChampSelectPayload {
    #[serde(default)]
    opponent_override: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ImportRunesPayload {
    #[serde(default)]
    page: Option<RunePageRecommendation>,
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
    match rt.machine.transition_to(next) {
        Ok(snapshot) => json_ok(snapshot),
        Err(err) => (400, format!(r#"{{"error":"{err}"}}"#)),
    }
}

fn handle_decision(rt: &DevRuntime, body: &str) -> (u16, String) {
    let payload: DecisionPayload = serde_json::from_str(body).unwrap_or(DecisionPayload {
        target_item_id: None,
    });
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
    let decision = evaluate_match_for_target(in_game, mode, &rt.db, &meta, payload.target_item_id);
    json_ok(&decision)
}

fn handle_champ_select_bundle(rt: &DevRuntime, body: &str) -> (u16, String) {
    let payload: ChampSelectPayload = serde_json::from_str(body).unwrap_or(ChampSelectPayload {
        opponent_override: None,
    });
    let snap = rt.machine.snapshot();
    let Some(cs) = snap.champ_select.as_ref() else {
        return json_ok(&Option::<()>::None);
    };
    let mode = snap.game_mode.unwrap_or(GameMode::RankedSolo);
    let role = lane_role_from_mode(mode, &cs.assigned_role);
    let override_id = payload
        .opponent_override
        .as_deref()
        .and_then(|name| rt.db.champion_by_name(name))
        .map(|champ| champ.id);
    let effective_opp = override_id.or(cs.detected_opponent_id);
    let local_query = MetaQuery {
        patch: rt.db.patch.clone(),
        champion_id: cs.local_champion_id,
        champion_key: cs.local_champion.clone(),
        role,
        elo: rt.config.elo_bracket,
        opponent_id: effective_opp,
    };
    let mut local_meta = build_fallback_meta(&local_query, Some(&rt.db), &NoopLcuRuneProvider);
    if role.is_aram_like() {
        local_meta.augment_synergies = synergies_for(&cs.local_champion, Some(&rt.db));
    }
    let opp_meta = effective_opp
        .filter(|_| !role.is_aram_like())
        .map(|opp_id| {
            let opp_key = rt
                .db
                .champion_by_id(opp_id)
                .map_or_else(|| cs.detected_opponent.clone(), |c| c.key.clone());
            build_fallback_meta(
                &MetaQuery {
                    patch: rt.db.patch.clone(),
                    champion_id: opp_id,
                    champion_key: opp_key,
                    role,
                    elo: rt.config.elo_bracket,
                    opponent_id: None,
                },
                Some(&rt.db),
                &NoopLcuRuneProvider,
            )
        });
    let bundle = build_champ_select_bundle(
        cs,
        mode,
        local_meta,
        opp_meta.as_ref(),
        (&rt.db, &rt.config.champion_pool, override_id),
    );
    json_ok(&bundle)
}

fn secret_status(secrets: &BTreeMap<String, String>) -> SecretStatus {
    let hint = |slot: &str| -> (bool, String) {
        secrets
            .get(slot)
            .filter(|v| !v.trim().is_empty())
            .map_or_else(
                || (false, String::new()),
                |_| (true, String::from("••••••")),
            )
    };
    let (gemini_configured, gemini_hint) = hint("geminiFlashLite");
    let (open_ai_configured, open_ai_hint) = hint("openAiCompatible");
    let (jev_configured, jev_hint) = hint("jev");
    SecretStatus {
        gemini_configured,
        gemini_hint,
        open_ai_configured,
        open_ai_hint,
        jev_configured,
        jev_hint,
    }
}

fn handle_mock_post(rt: &mut DevRuntime, path: &str, body: &str) -> Option<(u16, String)> {
    match path {
        "/mock/scenario" => Some(match serde_json::from_str::<ScenarioPayload>(body) {
            Ok(payload) => {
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
        "/mock/import-runes" => {
            let parsed: ImportRunesPayload =
                serde_json::from_str(body).unwrap_or(ImportRunesPayload { page: None });
            let custom_name = parsed.page.as_ref().map(|p| p.name.as_str());
            let next = rt.mock.simulate_rune_import_with_name(custom_name);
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
                json_ok(&secret_status(&rt.secrets))
            }
            Err(err) => (400, format!(r#"{{"error":"{err}"}}"#)),
        }),
        "/secrets/clear" => Some(match serde_json::from_str::<SecretClearPayload>(body) {
            Ok(payload) => {
                if let Some(slot) = provider_secret_key(payload.provider) {
                    let _ = rt.secrets.remove(slot);
                }
                json_ok(&secret_status(&rt.secrets))
            }
            Err(err) => (400, format!(r#"{{"error":"{err}"}}"#)),
        }),
        _ => None,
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
                rt.config = next;
                json_ok(&rt.config)
            }
            Err(err) => (400, format!(r#"{{"error":"{err}"}}"#)),
        },
        "/decision" => handle_decision(rt, body),
        "/champ-select/bundle" => handle_champ_select_bundle(rt, body),
        "/augments/search" => match serde_json::from_str::<AugmentSearchPayload>(body) {
            Ok(payload) => {
                let hits: Vec<_> = rt
                    .db
                    .search_augments(&payload.query, true)
                    .into_iter()
                    .take(12)
                    .cloned()
                    .collect();
                json_ok(&hits)
            }
            Err(err) => (400, format!(r#"{{"error":"{err}"}}"#)),
        },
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
                    payload.rerolls_remaining,
                    (None, Some(&rt.db)),
                );
                json_ok(&advice)
            }
            Err(err) => (400, format!(r#"{{"error":"{err}"}}"#)),
        },
        _ => (404, String::from(r#"{"error":"route inconnue"}"#)),
    }
}

fn route(rt: &mut DevRuntime, method: &str, path: &str, body: &str) -> (u16, String) {
    match (method, path) {
        ("GET", "/snapshot") => json_ok(rt.machine.snapshot()),
        ("GET", "/config") => json_ok(&rt.config),
        ("GET", "/secrets") => json_ok(&secret_status(&rt.secrets)),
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
        200 => "OK",
        400 => "Bad Request",
        404 => "Not Found",
        _ => "Internal Server Error",
    };
    let response = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(response.as_bytes())
}

fn main() -> io::Result<()> {
    let listener = TcpListener::bind("127.0.0.1:1421")?;
    let mut runtime = DevRuntime::default();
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
    use super::{DevRuntime, route};

    #[test]
    fn http_routes_drive_mock_scenarios_and_decisions() {
        let mut rt = DevRuntime::default();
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
    }
}
