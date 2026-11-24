use std::io::{self, Read, Write};
use std::net::{TcpListener, TcpStream};

use scio_core::config::AppConfig;
use scio_core::mock::MockEngine;
use scio_core::state::{AppSnapshot, MockScenarioId, StateMachine};
use serde::Deserialize;

#[derive(Default)]
struct DevRuntime {
    machine: StateMachine,
    mock: MockEngine,
    config: AppConfig,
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

fn handle_post(rt: &mut DevRuntime, path: &str, body: &str) -> (u16, String) {
    match path {
        "/config" => match serde_json::from_str::<AppConfig>(body) {
            Ok(mut next) => {
                next.overlay.opacity = next.overlay.opacity.clamp(0.35, 1.0);
                rt.config = next;
                json_ok(&rt.config)
            }
            Err(err) => (400, format!(r#"{{"error":"{err}"}}"#)),
        },
        "/mock/scenario" => match serde_json::from_str::<ScenarioPayload>(body) {
            Ok(payload) => {
                let next = rt.mock.load_scenario(payload.scenario);
                apply_snapshot(rt, next)
            }
            Err(err) => (400, format!(r#"{{"error":"{err}"}}"#)),
        },
        "/mock/advance" => match serde_json::from_str::<AdvancePayload>(body) {
            Ok(payload) => {
                let next = rt.mock.advance_time(payload.delta_sec);
                apply_snapshot(rt, next)
            }
            Err(err) => (400, format!(r#"{{"error":"{err}"}}"#)),
        },
        "/mock/back" => match serde_json::from_str::<BackPayload>(body) {
            Ok(payload) => {
                let next = rt.mock.simulate_back(payload.gold);
                apply_snapshot(rt, next)
            }
            Err(err) => (400, format!(r#"{{"error":"{err}"}}"#)),
        },
        "/mock/import-runes" => {
            let next = rt.mock.simulate_rune_import();
            apply_snapshot(rt, next)
        }
        "/mock/reroll-augments" => {
            let next = rt.mock.simulate_mayhem_reroll();
            apply_snapshot(rt, next)
        }
        _ => (404, String::from(r#"{"error":"route inconnue"}"#)),
    }
}

fn route(rt: &mut DevRuntime, method: &str, path: &str, body: &str) -> (u16, String) {
    match (method, path) {
        ("GET", "/snapshot") => json_ok(rt.machine.snapshot()),
        ("GET", "/config") => json_ok(&rt.config),
        ("POST", _) => handle_post(rt, path, body),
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
    fn http_routes_drive_mock_scenarios() {
        let mut rt = DevRuntime::default();
        let (status, body) = route(
            &mut rt,
            "POST",
            "/mock/scenario",
            r#"{"scenario":"inGameRift"}"#,
        );
        assert_eq!(status, 200);
        assert!(body.contains(r#""phase":"inGame""#));

        let (back_status, back_body) = route(&mut rt, "POST", "/mock/back", r#"{"gold":1950}"#);
        assert_eq!(back_status, 200);
        assert!(back_body.contains(r#""currentGold":1950"#));

        let (missing_status, _) = route(&mut rt, "GET", "/unknown", "");
        assert_eq!(missing_status, 404);
    }
}
