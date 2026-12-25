use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::time::Duration;

use tokio::task::JoinSet;

use super::LcuClient;
use super::lobby::{Scouted, SeatWire, Teams};
use super::lockfile::Lockfile;
use super::post_game::HistoryWire;
use super::profile::{Rank, RankedWire, history_endpoint, ranked_endpoint};
use crate::error::CoreError;

const PARALLEL_READS: usize = 4;
const QUICK_ANSWER: Duration = Duration::from_millis(250);

#[derive(Debug, Default)]
pub(super) struct LobbyReads {
    game_id: i64,
    ranks: BTreeMap<String, Option<Rank>>,
    games: BTreeMap<String, BTreeSet<i64>>,
    serial_client: Option<Lockfile>,
}

#[derive(Debug)]
enum Read {
    Rank(String),
    Games(String),
}

enum Answer {
    Rank(String, Option<Rank>),
    Games(String, BTreeSet<i64>),
}

async fn fetch(
    mut client: LcuClient,
    lockfile: Lockfile,
    read: Read,
    flex: bool,
) -> (Read, Result<Option<Answer>, CoreError>) {
    let answer = match &read {
        Read::Rank(puuid) => client
            .get_optional_json::<RankedWire>(&lockfile, &ranked_endpoint(puuid))
            .await
            .map(|wire| {
                wire.map(|wire| {
                    let rank = if flex { wire.flex() } else { wire.solo() };
                    Answer::Rank(puuid.clone(), rank)
                })
            }),
        Read::Games(puuid) => client
            .get_optional_json::<HistoryWire>(&lockfile, &history_endpoint(puuid))
            .await
            .map(|wire| wire.map(|wire| Answer::Games(puuid.clone(), wire.game_ids()))),
    };
    (read, answer)
}

impl LcuClient {
    fn lobby_reads(&self) -> std::sync::MutexGuard<'_, LobbyReads> {
        self.lobby_reads
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    pub(super) async fn scout(
        &self,
        lockfile: &Lockfile,
        teams: Teams,
        last_answer: Duration,
    ) -> [Vec<Scouted>; 2] {
        let (missing, parallel) = {
            let mut reads = self.lobby_reads();
            if reads.game_id != teams.game_id {
                reads.game_id = teams.game_id;
                reads.ranks.clear();
                reads.games.clear();
            }
            let mut missing = Vec::new();
            for puuid in teams.seats.iter().flatten().filter_map(SeatWire::puuid) {
                if !reads.ranks.contains_key(puuid) {
                    missing.push(Read::Rank(puuid.to_owned()));
                }
                if !reads.games.contains_key(puuid) {
                    missing.push(Read::Games(puuid.to_owned()));
                }
            }
            let allowed = reads.serial_client.as_ref() != Some(lockfile);
            drop(reads);
            (missing, allowed && last_answer < QUICK_ANSWER)
        };
        let width = if parallel { PARALLEL_READS } else { 1 };
        let (failed, answered) = self.read_all(lockfile, teams.flex, missing, width).await;
        if parallel && answered > 0 && !failed.is_empty() {
            let (_, recovered) = self.read_all(lockfile, teams.flex, failed, 1).await;
            if recovered > 0 {
                self.lobby_reads().serial_client = Some(lockfile.clone());
            }
        }
        let reads = self.lobby_reads();
        teams.seats.map(|seats| {
            seats
                .into_iter()
                .map(|seat| {
                    let rank = seat.puuid().and_then(|puuid| reads.ranks.get(puuid));
                    let games = seat.puuid().and_then(|puuid| reads.games.get(puuid));
                    Scouted {
                        rank_read: rank.is_some(),
                        rank: rank.copied().flatten(),
                        recent_games: games.cloned(),
                        seat,
                    }
                })
                .collect()
        })
    }

    async fn read_all(
        &self,
        lockfile: &Lockfile,
        flex: bool,
        reads: Vec<Read>,
        mut width: usize,
    ) -> (Vec<Read>, usize) {
        let mut queue = VecDeque::from(reads);
        let mut running = JoinSet::new();
        let (mut failed, mut answered) = (Vec::new(), 0);
        loop {
            while running.len() < width
                && let Some(read) = queue.pop_front()
            {
                let _ = running.spawn(fetch(self.clone(), lockfile.clone(), read, flex));
            }
            let Some(done) = running.join_next().await else {
                return (failed, answered);
            };
            let Ok((read, answer)) = done else {
                continue;
            };
            let Ok(answer) = answer else {
                width = 1;
                failed.push(read);
                continue;
            };
            answered += 1;
            match answer {
                Some(Answer::Rank(puuid, rank)) => {
                    let _ = self.lobby_reads().ranks.insert(puuid, rank);
                }
                Some(Answer::Games(puuid, games)) => {
                    let _ = self.lobby_reads().games.insert(puuid, games);
                }
                None => {}
            }
        }
    }
}
