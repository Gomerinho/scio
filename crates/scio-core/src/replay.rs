use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{self, BufRead, BufReader, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError, SyncSender};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use flate2::Compression;
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use serde::{Deserialize, Serialize};

use crate::error::CoreError;
use crate::http::{BoxFuture, HttpMethod, LocalApiClient, LocalRequest, LocalResponse};
use crate::lcu::item_sets::now_epoch_ms;

const APP_IDENTIFIER: &str = "dev.gomerinho.scio";
const REPLAY_PREFIX: &str = "replay-";
const REPLAY_EXTENSION: &str = ".jsonl.gz";
const LEGACY_CLEANUP_MARKER: &str = "replays-cleaned";
const MAX_REPLAY_FILES: usize = 20;
const RECORDER_QUEUE_CAPACITY: usize = 256;
const SESSION_IDLE_TIMEOUT: Duration = Duration::from_secs(60);
const FLUSH_EVERY_LINES: u8 = 5;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecordedExchange {
    pub t_ms: u64,
    pub method: String,
    pub path: String,
    pub status: u16,
    pub body: String,
}

#[derive(Debug)]
struct CapturedGet {
    at: Instant,
    path: String,
    status: u16,
    body: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SessionSignal {
    ChampSelect,
    LiveInGame,
    LcuInProgress,
    GameEnded,
    ClientIdle,
    Other,
}

struct ActiveSession {
    started_at: Instant,
    saw_in_game: bool,
    lines_since_flush: u8,
    encoder: GzEncoder<BufWriter<File>>,
}

struct SessionWriter {
    dir: PathBuf,
    next_seq: u64,
    ended_game: bool,
    active: Option<ActiveSession>,
}

impl SessionWriter {
    const fn new(dir: PathBuf) -> Self {
        Self {
            dir,
            next_seq: 0,
            ended_game: false,
            active: None,
        }
    }

    fn handle(&mut self, item: &CapturedGet) {
        match classify_signal(item) {
            SessionSignal::ChampSelect => {
                self.ended_game = false;
                if self.active.as_ref().is_some_and(|sess| sess.saw_in_game) {
                    self.finish_active();
                }
                if self.active.is_none() {
                    self.open_session(item.at);
                }
                self.write_item(item);
            }
            SessionSignal::LiveInGame => {
                self.ended_game = false;
                self.record_in_game(item);
            }
            SessionSignal::LcuInProgress => {
                if !self.ended_game {
                    self.record_in_game(item);
                }
            }
            SessionSignal::GameEnded => {
                self.ended_game = true;
                if let Some(sess) = self.active.as_mut() {
                    sess.saw_in_game = true;
                    self.write_item(item);
                    self.finish_active();
                }
            }
            SessionSignal::ClientIdle => {
                self.ended_game = false;
                self.finish_active();
            }
            SessionSignal::Other => {
                if self.active.is_some() {
                    self.write_item(item);
                }
            }
        }
    }

    fn record_in_game(&mut self, item: &CapturedGet) {
        if self.active.is_none() {
            self.open_session(item.at);
        }
        if let Some(sess) = self.active.as_mut() {
            sess.saw_in_game = true;
        }
        self.write_item(item);
    }

    fn open_session(&mut self, started_at: Instant) {
        if fs::create_dir_all(&self.dir).is_err() {
            return;
        }
        let seq = self.next_seq;
        self.next_seq = self.next_seq.saturating_add(1);
        let stamp = now_epoch_ms();
        let pid = std::process::id();
        let file_path = self.dir.join(format!(
            "{REPLAY_PREFIX}{stamp:016}-{pid}-{seq:06}{REPLAY_EXTENSION}"
        ));
        let Ok(file) = File::create(&file_path) else {
            return;
        };
        let encoder = GzEncoder::new(BufWriter::new(file), Compression::fast());
        self.active = Some(ActiveSession {
            started_at,
            saw_in_game: false,
            lines_since_flush: 0,
            encoder,
        });
        prune_old_replays(&self.dir, MAX_REPLAY_FILES);
    }

    fn write_item(&mut self, item: &CapturedGet) {
        let Some(sess) = self.active.as_mut() else {
            return;
        };
        let t_ms = u64::try_from(
            item.at
                .saturating_duration_since(sess.started_at)
                .as_millis(),
        )
        .unwrap_or(u64::MAX);
        let exchange = RecordedExchange {
            t_ms,
            method: String::from("GET"),
            path: item.path.clone(),
            status: item.status,
            body: item.body.clone(),
        };
        if write_exchange_line(&mut sess.encoder, &exchange).is_err() {
            self.finish_active();
            return;
        }
        sess.lines_since_flush = sess.lines_since_flush.saturating_add(1);
        if sess.lines_since_flush >= FLUSH_EVERY_LINES {
            let _ = sess.encoder.flush();
            sess.lines_since_flush = 0;
        }
    }

    fn finish_active(&mut self) {
        if let Some(sess) = self.active.take()
            && let Ok(mut writer) = sess.encoder.finish()
        {
            let _ = writer.flush();
        }
    }
}

#[derive(Debug)]
pub struct RecordingLocalClient {
    inner: Arc<dyn LocalApiClient>,
    tx: Option<SyncSender<CapturedGet>>,
    worker: Option<JoinHandle<()>>,
}

impl RecordingLocalClient {
    #[must_use]
    pub fn new(inner: Arc<dyn LocalApiClient>, replays_dir: PathBuf) -> Self {
        let (tx, rx) = mpsc::sync_channel::<CapturedGet>(RECORDER_QUEUE_CAPACITY);
        let worker = thread::Builder::new()
            .name(String::from("scio-replay-writer"))
            .spawn(move || {
                let mut writer = SessionWriter::new(replays_dir);
                loop {
                    match rx.recv_timeout(SESSION_IDLE_TIMEOUT) {
                        Ok(item) => writer.handle(&item),
                        Err(RecvTimeoutError::Timeout) => writer.finish_active(),
                        Err(RecvTimeoutError::Disconnected) => {
                            writer.finish_active();
                            break;
                        }
                    }
                }
            })
            .ok();
        let tx_opt = worker.as_ref().map(|_| tx);
        Self {
            inner,
            tx: tx_opt,
            worker,
        }
    }
}

impl Drop for RecordingLocalClient {
    fn drop(&mut self) {
        self.tx = None;
        if let Some(handle) = self.worker.take() {
            let _ = handle.join();
        }
    }
}

impl LocalApiClient for RecordingLocalClient {
    fn send<'a>(
        &'a self,
        req: LocalRequest<'a>,
    ) -> BoxFuture<'a, Result<LocalResponse, CoreError>> {
        let record_path = (req.method == HttpMethod::Get)
            .then(|| extract_recordable_path(req.url))
            .flatten();
        let fut = self.inner.send(req);
        Box::pin(async move {
            let result = fut.await;
            if let (Some(path), Ok(resp)) = (record_path, &result)
                && let Some(tx) = &self.tx
            {
                let _ = tx.try_send(CapturedGet {
                    at: Instant::now(),
                    path,
                    status: resp.status,
                    body: resp.body.clone(),
                });
            }
            result
        })
    }
}

#[derive(Debug, Clone)]
pub struct ReplayTape {
    by_path: BTreeMap<String, Vec<RecordedExchange>>,
    total_entries: usize,
}

impl ReplayTape {
    pub fn load(path: &Path) -> Result<Self, CoreError> {
        let file = File::open(path)?;
        let decoder = GzDecoder::new(BufReader::new(file));
        let lines = BufReader::new(decoder).lines();
        let mut by_path: BTreeMap<String, Vec<RecordedExchange>> = BTreeMap::new();
        let mut total_entries = 0_usize;

        for line_res in lines {
            let line = match line_res {
                Ok(line) => line,
                Err(err) if err.kind() == io::ErrorKind::UnexpectedEof && total_entries > 0 => {
                    break;
                }
                Err(err) => return Err(err.into()),
            };
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            let exchange: RecordedExchange = serde_json::from_str(trimmed)?;
            total_entries = total_entries.saturating_add(1);
            by_path
                .entry(exchange.path.clone())
                .or_default()
                .push(exchange);
        }

        for entries in by_path.values_mut() {
            entries.sort_by_key(|ex| ex.t_ms);
        }

        Ok(Self {
            by_path,
            total_entries,
        })
    }

    #[must_use]
    pub fn response_at(&self, path: &str, elapsed_ms: u64) -> Option<&RecordedExchange> {
        let entries = self.by_path.get(path)?;
        let idx = entries.partition_point(|ex| ex.t_ms <= elapsed_ms);
        idx.checked_sub(1).and_then(|last| entries.get(last))
    }

    #[must_use]
    pub const fn len(&self) -> usize {
        self.total_entries
    }

    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.total_entries == 0
    }
}

#[derive(Debug)]
pub struct ReplayLocalClient {
    tape: ReplayTape,
    clock_ms: AtomicU64,
}

impl ReplayLocalClient {
    #[must_use]
    pub const fn new(tape: ReplayTape) -> Self {
        Self {
            tape,
            clock_ms: AtomicU64::new(0),
        }
    }

    pub fn load(path: &Path) -> Result<Self, CoreError> {
        Ok(Self::new(ReplayTape::load(path)?))
    }

    pub fn set_time_ms(&self, t_ms: u64) {
        self.clock_ms.store(t_ms, Ordering::Relaxed);
    }

    #[must_use]
    pub fn time_ms(&self) -> u64 {
        self.clock_ms.load(Ordering::Relaxed)
    }

    #[must_use]
    pub const fn tape(&self) -> &ReplayTape {
        &self.tape
    }
}

impl LocalApiClient for ReplayLocalClient {
    fn send<'a>(
        &'a self,
        req: LocalRequest<'a>,
    ) -> BoxFuture<'a, Result<LocalResponse, CoreError>> {
        let method = req.method;
        let url_owned = req.url.to_owned();
        let path_opt = extract_path_and_query(req.url);
        let now_ms = self.time_ms();
        let found = (method == HttpMethod::Get)
            .then_some(path_opt)
            .flatten()
            .and_then(|path| self.tape.response_at(&path, now_ms))
            .map(|ex| LocalResponse {
                status: ex.status,
                body: ex.body.clone(),
            });

        Box::pin(async move {
            found.ok_or_else(|| CoreError::Http {
                url: url_owned,
                message: String::from("aucune réponse enregistrée à cet instant"),
            })
        })
    }
}

#[must_use]
pub fn requested_replays_dir() -> Option<PathBuf> {
    std::env::var_os("SCIO_REPLAY_DIR")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

#[must_use]
pub fn default_replays_dir() -> Option<PathBuf> {
    if let Some(custom) = requested_replays_dir() {
        return Some(custom);
    }
    #[cfg(windows)]
    {
        std::env::var_os("LOCALAPPDATA")
            .filter(|v| !v.is_empty())
            .map(|dir| PathBuf::from(dir).join(APP_IDENTIFIER).join("replays"))
    }
    #[cfg(not(windows))]
    {
        if let Some(xdg) = std::env::var_os("XDG_DATA_HOME").filter(|v| !v.is_empty()) {
            return Some(PathBuf::from(xdg).join(APP_IDENTIFIER).join("replays"));
        }
        std::env::var_os("HOME")
            .filter(|v| !v.is_empty())
            .map(|home| {
                PathBuf::from(home)
                    .join(".local")
                    .join("share")
                    .join(APP_IDENTIFIER)
                    .join("replays")
            })
    }
}

pub fn latest_replay_file(dir: &Path) -> io::Result<Option<PathBuf>> {
    let files = list_replays_newest_first(dir)?;
    Ok(files.into_iter().next())
}

fn write_exchange_line<W: Write>(writer: &mut W, exchange: &RecordedExchange) -> io::Result<()> {
    let line = serde_json::to_vec(exchange).map_err(io::Error::other)?;
    writer.write_all(&line)?;
    writer.write_all(b"\n")
}

fn extract_path_and_query(url: &str) -> Option<String> {
    let parsed = reqwest::Url::parse(url).ok()?;
    let mut out = parsed.path().to_owned();
    if let Some(query) = parsed.query() {
        out.push('?');
        out.push_str(query);
    }
    Some(out)
}

fn extract_recordable_path(url: &str) -> Option<String> {
    let path = extract_path_and_query(url)?;
    (path.starts_with("/lol-") || path.starts_with("/liveclientdata/")).then_some(path)
}

fn classify_signal(item: &CapturedGet) -> SessionSignal {
    if !(200..300).contains(&item.status) {
        return SessionSignal::Other;
    }
    if item.path == "/liveclientdata/allgamedata" {
        return if has_game_end_event(&item.body) {
            SessionSignal::GameEnded
        } else {
            SessionSignal::LiveInGame
        };
    }
    if item.path == "/lol-champ-select/v1/session" {
        return SessionSignal::ChampSelect;
    }
    if item.path == "/lol-gameflow/v1/gameflow-phase"
        && let Ok(phase) = serde_json::from_str::<String>(&item.body)
    {
        return match phase.as_str() {
            "ChampSelect" => SessionSignal::ChampSelect,
            "GameStart" | "InProgress" | "Reconnect" => SessionSignal::LcuInProgress,
            "None" | "Lobby" | "Matchmaking" | "ReadyCheck" => SessionSignal::ClientIdle,
            _ => SessionSignal::Other,
        };
    }
    SessionSignal::Other
}

fn has_game_end_event(body: &str) -> bool {
    body.contains(r#""EventName":"GameEnd""#) || body.contains(r#""EventName": "GameEnd""#)
}

fn list_replays_newest_first(dir: &Path) -> io::Result<Vec<PathBuf>> {
    let entries = match fs::read_dir(dir) {
        Ok(read) => read,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(err) => return Err(err),
    };
    let mut files: Vec<(SystemTime, String, PathBuf)> = Vec::new();
    for entry_res in entries {
        let Ok(entry) = entry_res else {
            continue;
        };
        let path = entry.path();
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if !name.ends_with(REPLAY_EXTENSION) || !path.is_file() {
            continue;
        }
        let mtime = entry
            .metadata()
            .and_then(|meta| meta.modified())
            .unwrap_or(UNIX_EPOCH);
        files.push((mtime, name.to_owned(), path));
    }
    files.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.cmp(&a.1)));
    Ok(files.into_iter().map(|(_, _, path)| path).collect())
}

fn prune_old_replays(dir: &Path, max_files: usize) {
    let Ok(files) = list_replays_newest_first(dir) else {
        return;
    };
    for stale in files.into_iter().skip(max_files) {
        let _ = fs::remove_file(stale);
    }
}

pub fn clean_legacy_replays_once(dir: &Path, keep: bool) -> io::Result<()> {
    let marker = dir.with_file_name(LEGACY_CLEANUP_MARKER);
    if marker.try_exists()? {
        return Ok(());
    }
    if !keep {
        for file in list_replays_newest_first(dir)? {
            let recorded = file
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with(REPLAY_PREFIX));
            if recorded {
                fs::remove_file(file)?;
            }
        }
        let _ = fs::remove_dir(dir);
    }
    File::create(marker).map(drop)
}

#[cfg(test)]
mod tests {
    use std::io::Write;
    use std::path::PathBuf;
    use std::sync::Arc;

    use flate2::Compression;
    use flate2::read::GzDecoder;
    use flate2::write::GzEncoder;

    use super::{
        LEGACY_CLEANUP_MARKER, MAX_REPLAY_FILES, RecordedExchange, RecordingLocalClient,
        ReplayLocalClient, ReplayTape, clean_legacy_replays_once, latest_replay_file,
        list_replays_newest_first, write_exchange_line,
    };
    use crate::connector::{LiveConnectorCoordinator, apply_live_snapshot};
    use crate::data::builtin::builtin_fallback_db;
    use crate::error::CoreError;
    use crate::http::{BoxFuture, HttpMethod, LocalApiClient, LocalRequest, LocalResponse};
    use crate::memory::MatchOutcome;
    use crate::state::{AppPhase, GameMode, StateMachine};

    #[derive(Debug)]
    struct EchoClient;

    impl LocalApiClient for EchoClient {
        fn send<'a>(
            &'a self,
            req: LocalRequest<'a>,
        ) -> BoxFuture<'a, Result<LocalResponse, CoreError>> {
            let body = req.json_body.unwrap_or("{}").to_owned();
            Box::pin(async move { Ok(LocalResponse { status: 200, body }) })
        }
    }

    async fn send(
        c: &RecordingLocalClient,
        method: HttpMethod,
        url: &str,
        body: &str,
    ) -> Result<(), CoreError> {
        let _ = c
            .send(LocalRequest {
                method,
                url,
                basic_auth: Some(("riot", "super_secret_lockfile_pw")),
                json_body: Some(body),
            })
            .await?;
        Ok(())
    }

    #[test]
    fn legacy_cleanup_runs_once_and_spares_other_files() -> Result<(), CoreError> {
        let recorded = "replay-0001766700000000-42-000000.jsonl.gz";
        let kept = "ma-partie.jsonl.gz";
        for keep in [false, true] {
            let root = tempfile::tempdir()?;
            let dir = root.path().join("replays");
            std::fs::create_dir(&dir)?;
            std::fs::write(dir.join(recorded), "")?;
            std::fs::write(dir.join(kept), "")?;
            clean_legacy_replays_once(&dir, keep)?;
            assert_eq!(dir.join(recorded).exists(), keep);
            assert!(dir.join(kept).exists());

            std::fs::write(dir.join(recorded), "")?;
            clean_legacy_replays_once(&dir, false)?;
            assert!(dir.join(recorded).exists());
        }
        let root = tempfile::tempdir()?;
        clean_legacy_replays_once(&root.path().join("replays"), false)?;
        assert!(root.path().join(LEGACY_CLEANUP_MARKER).exists());
        Ok(())
    }

    #[tokio::test]
    async fn recorder_filters_strips_secrets_and_caps_files() -> Result<(), CoreError> {
        let dir = tempfile::tempdir()?;
        let rec = RecordingLocalClient::new(Arc::new(EchoClient), dir.path().to_path_buf());
        let phase = "https://127.0.0.1:54321/lol-gameflow/v1/gameflow-phase";
        let live = "https://127.0.0.1:2999/liveclientdata/allgamedata";
        let pages = "https://127.0.0.1:54321/lol-perks/v1/pages";
        let sel = "https://127.0.0.1:54321/lol-champ-select/v1/session/my-selection";
        let end = r#"{"events":{"Events":[{"EventName":"GameEnd"}]}}"#;
        for _ in 0..21 {
            send(&rec, HttpMethod::Get, phase, r#""ChampSelect""#).await?;
            send(&rec, HttpMethod::Get, phase, r#""Lobby""#).await?;
        }
        for (m, u, b) in [
            (HttpMethod::Get, phase, r#""Lobby""#),
            (HttpMethod::Get, phase, r#""ChampSelect""#),
            (HttpMethod::Put, pages, r#"{"imported":true}"#),
            (HttpMethod::Post, pages, r#"{"created":true}"#),
            (HttpMethod::Patch, sel, r#"{"spell1Id":4}"#),
            (HttpMethod::Get, live, r#"{"gameData":{}}"#),
            (HttpMethod::Get, live, end),
            (HttpMethod::Get, phase, r#""InProgress""#),
            (HttpMethod::Get, live, end),
            (HttpMethod::Get, phase, r#""InProgress""#),
        ] {
            send(&rec, m, u, b).await?;
        }
        drop(rec);

        assert_eq!(
            list_replays_newest_first(dir.path())?.len(),
            MAX_REPLAY_FILES
        );
        let latest = latest_replay_file(dir.path())?.ok_or(CoreError::OfflineCacheUnavailable)?;
        assert_eq!(ReplayTape::load(&latest)?.len(), 3);
        let mut decoded = String::new();
        let _ = std::io::Read::read_to_string(
            &mut GzDecoder::new(std::fs::read(&latest)?.as_slice()),
            &mut decoded,
        )?;
        for bad in [
            "super_secret_lockfile_pw",
            "Authorization",
            "\"PUT\"",
            "\"POST\"",
            "\"PATCH\"",
            "Lobby",
            "InProgress",
        ] {
            assert!(!decoded.contains(bad));
        }
        Ok(())
    }

    #[test]
    fn replay_tape_recovers_flushed_lines_from_truncated_gzip() -> Result<(), CoreError> {
        let dir = tempfile::tempdir()?;
        let crashed = dir.path().join("crashed.jsonl.gz");
        let mut enc = GzEncoder::new(Vec::new(), Compression::fast());
        for (t_ms, body) in [(0, r#""ChampSelect""#), (1000, r#""InProgress""#)] {
            write_exchange_line(
                &mut enc,
                &RecordedExchange {
                    t_ms,
                    method: String::from("GET"),
                    path: String::from("/lol-gameflow/v1/gameflow-phase"),
                    status: 200,
                    body: String::from(body),
                },
            )?;
        }
        enc.flush()?;
        std::fs::write(&crashed, enc.get_ref())?;
        let tape = ReplayTape::load(&crashed)?;
        assert_eq!(
            (
                tape.len(),
                tape.response_at("/lol-gameflow/v1/gameflow-phase", 1000)
                    .map(|e| e.body.as_str())
            ),
            (2, Some(r#""InProgress""#))
        );
        Ok(())
    }

    #[tokio::test]
    async fn replay_fixture_drives_connector_to_coherent_in_game_snapshots() -> Result<(), CoreError>
    {
        let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/replays/sample-rift.jsonl.gz");
        let client = Arc::new(ReplayLocalClient::load(&fixture)?);
        let mut ts: Vec<u64> = client
            .tape()
            .by_path
            .values()
            .flat_map(|v| v.iter().map(|e| e.t_ms))
            .collect();
        ts.sort_unstable();
        ts.dedup();
        assert!(ts.len() >= 5);

        let dir = tempfile::tempdir()?;
        let lock = dir.path().join("lockfile");
        std::fs::write(&lock, "LeagueClient:1:54321:replay:https")?;
        let db = builtin_fallback_db();
        let mut coord = LiveConnectorCoordinator::new(
            Arc::<ReplayLocalClient>::clone(&client),
            Some(lock),
            None,
        );
        let (mut sm, mut saw_cs, mut times) = (StateMachine::default(), false, Vec::new());

        for t_ms in ts {
            client.set_time_ms(t_ms);
            let next = coord.poll_next(sm.snapshot(), Some(&db)).await;
            let _ = apply_live_snapshot(&mut sm, next)?;
            let snap = sm.snapshot();
            if snap.phase == AppPhase::ChampSelect
                && let Some(cs) = &snap.champ_select
            {
                assert_eq!(
                    (
                        snap.game_mode,
                        cs.local_champion.as_str(),
                        cs.detected_opponent.as_str()
                    ),
                    (Some(GameMode::RankedSolo), "Ahri", "Syndra")
                );
                saw_cs = true;
            }
            if snap.phase == AppPhase::InGame
                && let Some(ig) = &snap.in_game
            {
                assert!(ig.active_champion == "Ahri" && !ig.objectives.is_empty());
                times.push((
                    ig.game_time_sec,
                    ig.current_gold,
                    ig.events_summary.ally_dragons,
                ));
            }
        }
        assert!(
            saw_cs
                && times == [(420, 1350, 0), (780, 1650, 1)]
                && coord.live_outcome() == MatchOutcome::Win
        );
        Ok(())
    }
}
