use std::cmp::Reverse;
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use rusqlite::types::Type;
use rusqlite::{Connection, OptionalExtension, Row, named_params};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::data::types::{GameMap, PatchDatabase, normalize_lookup};
use crate::error::CoreError;
use crate::memory::audit::plan_adherence;
use crate::memory::{
    HistoryGame, MatchOutcome, MatchRecord, PersonalStats, PlanStats, PoolSuggestion, StatGroup,
    WinRate,
};
use crate::meta::types::LaneRole;
use crate::state::GameMode;

const NOTE_MAX_CHARS: usize = 280;
const ADOPT_WINDOW_MS: i64 = 15 * 60 * 1000;
const POOL_MIN_GAMES: u32 = 2;
const POOL_MAX_PER_ROLE: usize = 6;

const MIGRATIONS: [&str; 1] = ["
CREATE TABLE matches (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    game_id INTEGER UNIQUE,
    ended_at_ms INTEGER NOT NULL,
    mode TEXT NOT NULL,
    champion_id INTEGER NOT NULL,
    champion TEXT NOT NULL,
    role TEXT NOT NULL,
    opponent TEXT,
    outcome TEXT NOT NULL,
    duration_sec INTEGER NOT NULL,
    kills INTEGER NOT NULL,
    deaths INTEGER NOT NULL,
    assists INTEGER NOT NULL,
    creep_score INTEGER NOT NULL,
    page TEXT,
    augments TEXT NOT NULL,
    timeline TEXT,
    lesson TEXT
);
CREATE INDEX matches_ended_at ON matches (ended_at_ms);
CREATE TABLE matchup_notes (
    champion TEXT NOT NULL,
    opponent TEXT NOT NULL,
    note TEXT NOT NULL,
    PRIMARY KEY (champion, opponent)
);
"];

const MATCH_COLUMNS: &str = "id, game_id, ended_at_ms, mode, champion_id, champion, role, \
    opponent, outcome, duration_sec, kills, deaths, assists, creep_score, page, augments, \
    timeline, lesson";

#[derive(Debug)]
pub struct MemoryStore {
    conn: Connection,
}

fn tag<T: Serialize>(value: &T) -> Result<String, CoreError> {
    Ok(match serde_json::to_value(value)? {
        serde_json::Value::String(text) => text,
        other => other.to_string(),
    })
}

fn json_column<T: DeserializeOwned>(row: &Row<'_>, index: usize) -> rusqlite::Result<Option<T>> {
    let Some(raw) = row.get::<_, Option<String>>(index)? else {
        return Ok(None);
    };
    serde_json::from_str(&raw)
        .map(Some)
        .map_err(|err| conversion_error(index, err))
}

fn tag_column<T: DeserializeOwned>(row: &Row<'_>, index: usize) -> rusqlite::Result<T> {
    serde_json::from_value(serde_json::Value::String(row.get(index)?))
        .map_err(|err| conversion_error(index, err))
}

fn conversion_error(index: usize, err: serde_json::Error) -> rusqlite::Error {
    rusqlite::Error::FromSqlConversionFailure(index, Type::Text, Box::new(err))
}

fn read_record(row: &Row<'_>) -> rusqlite::Result<MatchRecord> {
    Ok(MatchRecord {
        id: row.get(0)?,
        game_id: row.get(1)?,
        ended_at_ms: row.get(2)?,
        mode: tag_column(row, 3)?,
        champion_id: row.get(4)?,
        champion: row.get(5)?,
        role: row.get(6)?,
        opponent: row.get(7)?,
        outcome: tag_column(row, 8)?,
        duration_sec: row.get(9)?,
        kills: row.get(10)?,
        deaths: row.get(11)?,
        assists: row.get(12)?,
        creep_score: row.get(13)?,
        page: row.get(14)?,
        augments: json_column(row, 15)?.unwrap_or_default(),
        timeline: json_column(row, 16)?.unwrap_or_default(),
        lesson: row.get(17)?,
    })
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct JudgedPurchase {
    recommended: Option<bool>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct TimelinePurchases {
    purchases: Vec<JudgedPurchase>,
}

struct StatRow {
    mode: GameMode,
    champion: String,
    win: bool,
    opponent: Option<String>,
    page: Option<String>,
    augments: Vec<String>,
    plan_followed: Option<bool>,
}

fn read_stat_row(row: &Row<'_>) -> rusqlite::Result<StatRow> {
    let timeline: Option<TimelinePurchases> = json_column(row, 6)?;
    let plan_followed = timeline
        .and_then(|tl| plan_adherence(tl.purchases.into_iter().map(|p| p.recommended)))
        .map(|(_, _, on_plan)| on_plan);
    Ok(StatRow {
        mode: tag_column(row, 0)?,
        champion: row.get(1)?,
        win: tag_column::<MatchOutcome>(row, 2)? == MatchOutcome::Win,
        opponent: row.get(3)?,
        page: row.get(4)?,
        augments: json_column(row, 5)?.unwrap_or_default(),
        plan_followed,
    })
}

type Tally = BTreeMap<(String, String), (u32, u32)>;

fn bump(tally: &mut Tally, champion: &str, subject: &str, win: bool) {
    let entry = tally
        .entry((champion.to_owned(), subject.to_owned()))
        .or_default();
    entry.0 += 1;
    entry.1 += u32::from(win);
}

fn win_rates(tally: Tally) -> Vec<WinRate> {
    let mut rates: Vec<WinRate> = tally
        .into_iter()
        .map(|((champion, subject), (games, wins))| WinRate {
            champion,
            subject,
            games,
            wins,
        })
        .collect();
    rates.sort_by(|a, b| {
        (Reverse(a.games), Reverse(a.wins), &a.champion, &a.subject).cmp(&(
            Reverse(b.games),
            Reverse(b.wins),
            &b.champion,
            &b.subject,
        ))
    });
    rates
}

#[derive(Default)]
struct GroupTally {
    champions: Tally,
    matchups: Tally,
    pages: Tally,
    augments: Tally,
    plan: PlanStats,
}

impl GroupTally {
    fn add(&mut self, row: &StatRow) {
        bump(&mut self.champions, &row.champion, "", row.win);
        if let Some(opponent) = &row.opponent {
            bump(&mut self.matchups, &row.champion, opponent, row.win);
        }
        if let Some(page) = &row.page {
            bump(&mut self.pages, &row.champion, page, row.win);
        }
        for augment in &row.augments {
            bump(&mut self.augments, "", augment, row.win);
        }
        if let Some(followed) = row.plan_followed {
            if followed {
                self.plan.followed_games += 1;
                self.plan.followed_wins += u32::from(row.win);
            } else {
                self.plan.ignored_games += 1;
                self.plan.ignored_wins += u32::from(row.win);
            }
        }
    }

    fn into_group(self) -> StatGroup {
        StatGroup {
            champions: win_rates(self.champions),
            matchups: win_rates(self.matchups),
            pages: win_rates(self.pages),
            augments: win_rates(self.augments),
            plan: self.plan,
        }
    }
}

fn migrate(conn: &mut Connection) -> Result<(), CoreError> {
    let found: i64 = conn.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    let known = i64::try_from(MIGRATIONS.len()).unwrap_or(i64::MAX);
    if found > known {
        return Err(CoreError::MemorySchemaTooNew { found, known });
    }
    let applied = usize::try_from(found).unwrap_or(0);
    for (index, sql) in MIGRATIONS.iter().enumerate().skip(applied) {
        let tx = conn.transaction()?;
        tx.execute_batch(sql)?;
        tx.pragma_update(
            None,
            "user_version",
            i64::try_from(index + 1).unwrap_or(i64::MAX),
        )?;
        tx.commit()?;
    }
    Ok(())
}

impl MemoryStore {
    pub fn open(path: &Path) -> Result<Self, CoreError> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut conn = Connection::open(path)?;
        migrate(&mut conn)?;
        Ok(Self { conn })
    }

    pub fn save_match(&self, record: &MatchRecord) -> Result<i64, CoreError> {
        let sql = "INSERT INTO matches (game_id, ended_at_ms, mode, champion_id, champion, role, \
            opponent, outcome, duration_sec, kills, deaths, assists, creep_score, page, augments, \
            timeline, lesson) VALUES (:game_id, :ended_at_ms, :mode, :champion_id, :champion, \
            :role, :opponent, :outcome, :duration_sec, :kills, :deaths, :assists, :creep_score, \
            :page, :augments, :timeline, :lesson) \
            ON CONFLICT(game_id) DO UPDATE SET ended_at_ms = excluded.ended_at_ms, \
            mode = excluded.mode, champion_id = excluded.champion_id, \
            champion = excluded.champion, role = excluded.role, opponent = excluded.opponent, \
            outcome = CASE WHEN excluded.outcome = 'unknown' THEN matches.outcome \
            ELSE excluded.outcome END, duration_sec = excluded.duration_sec, \
            kills = excluded.kills, deaths = excluded.deaths, assists = excluded.assists, \
            creep_score = excluded.creep_score, page = excluded.page, \
            augments = excluded.augments, timeline = excluded.timeline, \
            lesson = COALESCE(matches.lesson, excluded.lesson) \
            RETURNING id";
        let id = self.conn.query_row(
            sql,
            named_params! {
                ":game_id": record.game_id,
                ":ended_at_ms": record.ended_at_ms,
                ":mode": tag(&record.mode)?,
                ":champion_id": record.champion_id,
                ":champion": record.champion,
                ":role": record.role,
                ":opponent": record.opponent,
                ":outcome": tag(&record.outcome)?,
                ":duration_sec": record.duration_sec,
                ":kills": record.kills,
                ":deaths": record.deaths,
                ":assists": record.assists,
                ":creep_score": record.creep_score,
                ":page": record.page,
                ":augments": serde_json::to_string(&record.augments)?,
                ":timeline": serde_json::to_string(&record.timeline)?,
                ":lesson": record.lesson,
            },
            |row| row.get(0),
        )?;
        Ok(id)
    }

    pub fn latest_match(&self) -> Result<Option<MatchRecord>, CoreError> {
        let sql = format!(
            "SELECT {MATCH_COLUMNS} FROM matches WHERE timeline IS NOT NULL \
             ORDER BY ended_at_ms DESC, id DESC LIMIT 1"
        );
        Ok(self.conn.query_row(&sql, [], read_record).optional()?)
    }

    pub fn recent_matches(&self, limit: u32) -> Result<Vec<MatchRecord>, CoreError> {
        let sql = format!(
            "SELECT {MATCH_COLUMNS} FROM matches WHERE timeline IS NOT NULL \
             ORDER BY ended_at_ms DESC, id DESC LIMIT ?1"
        );
        let mut statement = self.conn.prepare(&sql)?;
        let rows = statement.query_map([limit], read_record)?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    pub fn match_by_id(&self, id: i64) -> Result<Option<MatchRecord>, CoreError> {
        let sql = format!("SELECT {MATCH_COLUMNS} FROM matches WHERE id = ?1");
        Ok(self.conn.query_row(&sql, [id], read_record).optional()?)
    }

    pub fn set_lesson(&self, id: i64, lesson: &str) -> Result<(), CoreError> {
        let _ = self.conn.execute(
            "UPDATE matches SET lesson = ?1 WHERE id = ?2",
            rusqlite::params![lesson, id],
        )?;
        Ok(())
    }

    pub fn note(&self, champion: &str, opponent: &str) -> Result<String, CoreError> {
        let found = self
            .conn
            .query_row(
                "SELECT note FROM matchup_notes WHERE champion = ?1 AND opponent = ?2",
                [normalize_lookup(champion), normalize_lookup(opponent)],
                |row| row.get(0),
            )
            .optional()?;
        Ok(found.unwrap_or_default())
    }

    pub fn noted_opponents(&self, champion: &str) -> Result<Vec<String>, CoreError> {
        let mut statement = self.conn.prepare(
            "SELECT opponent FROM matchup_notes WHERE champion = ?1 AND note <> '' \
             ORDER BY opponent",
        )?;
        let rows = statement.query_map([normalize_lookup(champion)], |row| row.get(0))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn set_note(
        &self,
        champion: &str,
        opponent: &str,
        text: &str,
    ) -> Result<String, CoreError> {
        let note: String = text.trim().chars().take(NOTE_MAX_CHARS).collect();
        let keys = [normalize_lookup(champion), normalize_lookup(opponent)];
        let _ = if note.is_empty() {
            self.conn.execute(
                "DELETE FROM matchup_notes WHERE champion = ?1 AND opponent = ?2",
                keys,
            )?
        } else {
            self.conn.execute(
                "INSERT INTO matchup_notes (champion, opponent, note) VALUES (?1, ?2, ?3) \
                 ON CONFLICT(champion, opponent) DO UPDATE SET note = excluded.note",
                rusqlite::params![keys[0], keys[1], note],
            )?
        };
        Ok(note)
    }

    pub fn personal_stats(&self) -> Result<PersonalStats, CoreError> {
        let mut statement = self.conn.prepare(
            "SELECT mode, champion, outcome, opponent, page, augments, timeline FROM matches \
             WHERE outcome IN ('win', 'loss')",
        )?;
        let rows = statement.query_map([], read_stat_row)?;
        let (mut rift, mut aram) = (GroupTally::default(), GroupTally::default());
        for row in rows {
            let game = row?;
            match GameMap::from_game_mode(game.mode) {
                GameMap::SummonersRift => rift.add(&game),
                GameMap::HowlingAbyss => aram.add(&game),
            }
        }
        Ok(PersonalStats {
            rift: rift.into_group(),
            aram: aram.into_group(),
        })
    }

    pub fn import_history(
        &mut self,
        games: &[HistoryGame],
        db: &PatchDatabase,
    ) -> Result<usize, CoreError> {
        let tx = self.conn.transaction()?;
        let mut inserted = 0;
        for game in games {
            let outcome = tag(&game.outcome)?;
            if sync_existing(&tx, game, &outcome)? {
                continue;
            }
            let Some(champion) = db.champion_by_id(game.champion_id) else {
                continue;
            };
            let role = game.role.as_ref().map(tag).transpose()?.unwrap_or_default();
            let _ = tx.execute(
                "INSERT INTO matches (game_id, ended_at_ms, mode, champion_id, champion, role, \
                 outcome, duration_sec, kills, deaths, assists, creep_score, augments) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 0, 0, 0, 0, '[]')",
                rusqlite::params![
                    game.game_id,
                    game.ended_at_ms,
                    tag(&game.mode)?,
                    game.champion_id,
                    champion.name,
                    role,
                    outcome,
                    game.duration_sec,
                ],
            )?;
            inserted += 1;
        }
        tx.commit()?;
        Ok(inserted)
    }
}

fn sync_existing(
    tx: &rusqlite::Transaction<'_>,
    game: &HistoryGame,
    outcome: &str,
) -> Result<bool, CoreError> {
    let known = tx.execute(
        "UPDATE matches SET outcome = CASE WHEN outcome = 'unknown' THEN ?2 ELSE outcome END \
         WHERE game_id = ?1",
        rusqlite::params![game.game_id, outcome],
    )?;
    if known > 0 {
        return Ok(true);
    }
    let adopted = tx.execute(
        "UPDATE matches SET game_id = ?1, \
         outcome = CASE WHEN outcome = 'unknown' THEN ?2 ELSE outcome END \
         WHERE id = (SELECT id FROM matches WHERE game_id IS NULL AND champion_id = ?3 \
         AND ABS(ended_at_ms - ?4) <= ?5 ORDER BY ABS(ended_at_ms - ?4) LIMIT 1)",
        rusqlite::params![
            game.game_id,
            outcome,
            game.champion_id,
            game.ended_at_ms,
            ADOPT_WINDOW_MS
        ],
    )?;
    Ok(adopted > 0)
}

#[must_use]
pub fn pool_suggestions(games: &[HistoryGame], db: &PatchDatabase) -> Vec<PoolSuggestion> {
    let mut tally: BTreeMap<(LaneRole, u32), (u32, u32)> = BTreeMap::new();
    for game in games {
        if let Some(role) = game.role {
            let entry = tally.entry((role, game.champion_id)).or_default();
            entry.0 += 1;
            entry.1 += u32::from(game.outcome == MatchOutcome::Win);
        }
    }
    let mut suggestions: Vec<PoolSuggestion> = tally
        .into_iter()
        .filter(|(_, (played, _))| *played >= POOL_MIN_GAMES)
        .filter_map(|((role, champion_id), (played, wins))| {
            Some(PoolSuggestion {
                role,
                champion: db.champion_by_id(champion_id)?.name.clone(),
                games: played,
                wins,
            })
        })
        .collect();
    suggestions.sort_by(|a, b| {
        (a.role, Reverse(a.games), Reverse(a.wins), &a.champion).cmp(&(
            b.role,
            Reverse(b.games),
            Reverse(b.wins),
            &b.champion,
        ))
    });
    let mut per_role: BTreeMap<LaneRole, usize> = BTreeMap::new();
    suggestions.retain(|suggestion| {
        let count = per_role.entry(suggestion.role).or_default();
        *count += 1;
        *count <= POOL_MAX_PER_ROLE
    });
    suggestions
}

#[cfg(test)]
mod tests {
    use rusqlite::Connection;

    use super::{MemoryStore, pool_suggestions};
    use crate::data::builtin::builtin_fallback_db;
    use crate::data::types::{
        AramBalanceModifiers, ChampionArchetype, ChampionBaseStats, ChampionProfile, DamageProfile,
        PatchDatabase, ScalingCurve,
    };
    use crate::error::CoreError;
    use crate::memory::{
        GoldPoint, HistoryGame, MatchOutcome, MatchRecord, MatchTimeline, PlanStats, Purchase,
    };
    use crate::meta::types::LaneRole;
    use crate::state::GameMode;

    fn db() -> PatchDatabase {
        let mut db = builtin_fallback_db();
        for (id, name) in [(103, "Ahri"), (64, "Lee Sin")] {
            let _ = db.champions.insert(
                id,
                ChampionProfile {
                    id,
                    key: String::from(name),
                    name: String::from(name),
                    archetypes: vec![ChampionArchetype::Mage],
                    primary_role: None,
                    damage_profile: DamageProfile::default(),
                    scaling: ScalingCurve::default(),
                    aram_modifiers: AramBalanceModifiers::default(),
                    base_stats: ChampionBaseStats::default(),
                },
            );
        }
        db
    }

    fn record(game_id: Option<i64>, ended_at_ms: i64, outcome: MatchOutcome) -> MatchRecord {
        MatchRecord {
            id: 0,
            game_id,
            ended_at_ms,
            mode: GameMode::RankedSolo,
            champion_id: 103,
            champion: String::from("Ahri"),
            role: String::from("MIDDLE"),
            opponent: Some(String::from("Zed")),
            outcome,
            duration_sec: 1700,
            kills: 5,
            deaths: 2,
            assists: 8,
            creep_score: 210,
            page: Some(String::from("Voie standard")),
            augments: Vec::new(),
            timeline: MatchTimeline {
                gold: vec![GoldPoint { sec: 60, diff: 120 }],
                ..MatchTimeline::default()
            },
            lesson: None,
        }
    }

    fn history(game_id: i64, champion_id: u32, ended_at_ms: i64, role: LaneRole) -> HistoryGame {
        HistoryGame {
            game_id,
            ended_at_ms,
            mode: GameMode::RankedSolo,
            champion_id,
            role: Some(role),
            outcome: MatchOutcome::Win,
            duration_sec: 1800,
        }
    }

    fn open(dir: &tempfile::TempDir) -> Result<MemoryStore, CoreError> {
        MemoryStore::open(&dir.path().join("nested").join("memory.db"))
    }

    #[test]
    fn reopening_keeps_data_and_newer_schema_is_refused() -> Result<(), CoreError> {
        let dir = tempfile::tempdir()?;
        let id = open(&dir)?.save_match(&record(Some(1), 1000, MatchOutcome::Win))?;
        let reopened = open(&dir)?;
        assert_eq!(
            reopened.match_by_id(id)?.map(|m| m.champion),
            Some(String::from("Ahri"))
        );
        drop(reopened);

        let path = dir.path().join("nested").join("memory.db");
        Connection::open(&path)?.pragma_update(None, "user_version", 99)?;
        assert!(matches!(
            MemoryStore::open(&path),
            Err(CoreError::MemorySchemaTooNew { found: 99, .. })
        ));
        Ok(())
    }

    #[test]
    fn recent_matches_are_newest_first_and_limited() -> Result<(), CoreError> {
        let dir = tempfile::tempdir()?;
        let store = open(&dir)?;
        for (game_id, ended_at_ms) in [(1, 3000), (2, 1000), (3, 2000)] {
            let _ = store.save_match(&record(Some(game_id), ended_at_ms, MatchOutcome::Win))?;
        }
        let ended: Vec<i64> = store
            .recent_matches(2)?
            .iter()
            .map(|m| m.ended_at_ms)
            .collect();
        assert_eq!(ended, vec![3000, 2000]);
        assert_eq!(store.recent_matches(10)?.len(), 3);
        Ok(())
    }

    #[test]
    fn save_is_idempotent_on_game_id_and_keeps_lesson() -> Result<(), CoreError> {
        let dir = tempfile::tempdir()?;
        let store = open(&dir)?;
        let first = store.save_match(&record(Some(7), 1000, MatchOutcome::Unknown))?;
        store.set_lesson(first, "Recule plus tôt.")?;
        let second = store.save_match(&record(Some(7), 2000, MatchOutcome::Win))?;
        assert_eq!(first, second);
        let latest = store.latest_match()?;
        assert_eq!(latest.as_ref().map(|m| m.outcome), Some(MatchOutcome::Win));
        assert_eq!(
            latest.and_then(|m| m.lesson),
            Some(String::from("Recule plus tôt."))
        );
        Ok(())
    }

    #[test]
    fn history_adopts_unidentified_match_and_never_duplicates() -> Result<(), CoreError> {
        let dir = tempfile::tempdir()?;
        let mut store = open(&dir)?;
        let db = db();
        let live_id = store.save_match(&record(None, 10_000_000, MatchOutcome::Unknown))?;
        let games = [
            history(500, 103, 10_000_000 + 5 * 60 * 1000, LaneRole::Mid),
            history(501, 64, 20_000_000, LaneRole::Jungle),
            history(502, 9999, 30_000_000, LaneRole::Top),
        ];
        assert_eq!(store.import_history(&games, &db)?, 1);
        assert_eq!(store.import_history(&games, &db)?, 0);
        let adopted = store.match_by_id(live_id)?;
        assert_eq!(adopted.as_ref().map(|m| m.game_id), Some(Some(500)));
        assert_eq!(adopted.map(|m| m.outcome), Some(MatchOutcome::Win));
        assert_eq!(store.latest_match()?.map(|m| m.id), Some(live_id));
        Ok(())
    }

    #[test]
    fn notes_are_trimmed_capped_normalised_and_deletable() -> Result<(), CoreError> {
        let dir = tempfile::tempdir()?;
        let store = open(&dir)?;
        assert_eq!(store.note("Lee Sin", "Elise")?, "");
        let long = format!("  {}  ", "a".repeat(400));
        assert_eq!(
            store.set_note("Lee Sin", "Elise", &long)?.chars().count(),
            280
        );
        assert_eq!(store.note("leesin", "ELISE")?.chars().count(), 280);
        assert_eq!(store.set_note("Lee Sin", "Elise", "  ")?, "");
        assert_eq!(store.note("Lee Sin", "Elise")?, "");
        let _ = store.set_note("Lee Sin", "Zed", "x")?;
        let _ = store.set_note("Lee Sin", "Elise", "y")?;
        let _ = store.set_note("Ahri", "Yasuo", "z")?;
        assert_eq!(store.noted_opponents("leesin")?, ["elise", "zed"]);
        Ok(())
    }

    #[test]
    fn personal_stats_group_by_map_and_skip_unknown_outcomes() -> Result<(), CoreError> {
        let dir = tempfile::tempdir()?;
        let store = open(&dir)?;
        let _ = store.save_match(&record(Some(1), 1000, MatchOutcome::Win))?;
        let _ = store.save_match(&record(Some(2), 2000, MatchOutcome::Loss))?;
        let _ = store.save_match(&record(Some(3), 3000, MatchOutcome::Unknown))?;
        let mut aram = record(Some(4), 4000, MatchOutcome::Win);
        aram.mode = GameMode::AramMayhem;
        aram.augments = vec![String::from("Mage de combat")];
        let _ = store.save_match(&aram)?;
        let stats = store.personal_stats()?;
        assert_eq!(
            (stats.rift.champions[0].games, stats.rift.champions[0].wins),
            (2, 1)
        );
        assert_eq!(stats.rift.matchups[0].subject, "Zed");
        assert_eq!(stats.rift.pages[0].subject, "Voie standard");
        assert_eq!(stats.rift.augments.len(), 0);
        assert_eq!(stats.aram.augments[0].subject, "Mage de combat");
        Ok(())
    }

    fn purchases_with(flags: &[Option<bool>]) -> Vec<Purchase> {
        flags
            .iter()
            .enumerate()
            .map(|(i, &recommended)| Purchase {
                sec: u32::try_from(i).unwrap_or(0) * 100,
                item_id: 3000 + u32::try_from(i).unwrap_or(0),
                name: String::from("Objet"),
                recommended,
            })
            .collect()
    }

    #[test]
    fn personal_stats_aggregate_plan_adherence_and_skip_unjudged_games() -> Result<(), CoreError> {
        let dir = tempfile::tempdir()?;
        let mut store = open(&dir)?;

        let mut followed_win = record(Some(1), 1000, MatchOutcome::Win);
        followed_win.timeline.purchases =
            purchases_with(&[Some(true), Some(true), Some(true), Some(false), None]);
        let _ = store.save_match(&followed_win)?;

        let mut followed_loss = record(Some(2), 2000, MatchOutcome::Loss);
        followed_loss.timeline.purchases =
            purchases_with(&[Some(true), Some(true), Some(true), Some(true)]);
        let _ = store.save_match(&followed_loss)?;

        let mut ignored_loss = record(Some(3), 3000, MatchOutcome::Loss);
        ignored_loss.timeline.purchases =
            purchases_with(&[Some(true), Some(false), Some(false), Some(false)]);
        let _ = store.save_match(&ignored_loss)?;

        let mut ignored_win = record(Some(4), 4000, MatchOutcome::Win);
        ignored_win.timeline.purchases =
            purchases_with(&[Some(false), Some(false), Some(true), Some(false)]);
        let _ = store.save_match(&ignored_win)?;

        let mut too_few = record(Some(5), 5000, MatchOutcome::Win);
        too_few.timeline.purchases = purchases_with(&[Some(true), Some(true), Some(true)]);
        let _ = store.save_match(&too_few)?;

        let _ = store.import_history(&[history(6, 103, 6000, LaneRole::Mid)], &db())?;

        let mut aram_followed = record(Some(7), 7000, MatchOutcome::Win);
        aram_followed.mode = GameMode::Aram;
        aram_followed.timeline.purchases =
            purchases_with(&[Some(true), Some(true), Some(true), Some(false)]);
        let _ = store.save_match(&aram_followed)?;

        let stats = store.personal_stats()?;
        assert_eq!(stats.rift.champions[0].games, 6);
        assert_eq!(
            stats.rift.plan,
            PlanStats {
                followed_games: 2,
                followed_wins: 1,
                ignored_games: 2,
                ignored_wins: 1,
            }
        );
        assert_eq!(
            stats.aram.plan,
            PlanStats {
                followed_games: 1,
                followed_wins: 1,
                ignored_games: 0,
                ignored_wins: 0,
            }
        );
        Ok(())
    }

    #[test]
    fn pool_suggestions_need_two_games_per_role() {
        let db = db();
        let games = [
            history(1, 103, 1, LaneRole::Mid),
            history(2, 103, 2, LaneRole::Mid),
            history(3, 64, 3, LaneRole::Jungle),
            history(4, 103, 4, LaneRole::Top),
        ];
        let suggestions = pool_suggestions(&games, &db);
        assert_eq!(suggestions.len(), 1);
        assert_eq!(
            (
                suggestions[0].role,
                suggestions[0].champion.as_str(),
                suggestions[0].games
            ),
            (LaneRole::Mid, "Ahri", 2)
        );
    }
}
