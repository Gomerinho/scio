use std::collections::{BTreeMap, BTreeSet};
use std::ops::RangeInclusive;

use serde::{Deserialize, Deserializer};
use serde_json::Value;

use super::{mode_from_label, mode_from_queue_id};
use crate::data::types::GameMap;
use crate::live_client::non_negative_f64_to_u32;
use crate::memory::{EogStats, HistoryGame, MatchOutcome, ScoreLine};
use crate::meta::types::LaneRole;

pub(super) const EOG_ENDPOINT: &str = "/lol-end-of-game/v1/eog-stats-block";
pub(super) const HISTORY_ENDPOINT: &str =
    "/lol-match-history/v1/products/lol/current-user/matches?begIndex=0&endIndex=99";
const SMITE_SPELL_ID: u32 = 11;
const MATCHED_GAME_TYPE: &str = "MATCHED_GAME";
const MIN_HISTORY_DURATION_SEC: u32 = 300;
const FULL_GAME_PLAYERS: usize = 10;
const BOT_QUEUE_IDS: RangeInclusive<i64> = 800..=899;

pub(super) fn game_endpoint(game_id: i64) -> String {
    format!("/lol-match-history/v1/games/{game_id}")
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct EogWire {
    game_id: i64,
    game_length: f64,
    game_mode: String,
    game_type: String,
    queue_type: String,
    game_ended_in_early_surrender: bool,
    local_player: EogPlayer,
    #[serde(deserialize_with = "null_default")]
    teams: Vec<EogTeam>,
}

fn null_default<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: Default + Deserialize<'de>,
{
    Option::<T>::deserialize(deserializer).map(Option::unwrap_or_default)
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct EogPlayer {
    champion_id: u32,
    #[serde(deserialize_with = "null_default")]
    champion_name: String,
    #[serde(deserialize_with = "null_default")]
    puuid: String,
    #[serde(deserialize_with = "null_default")]
    riot_id_game_name: String,
    #[serde(deserialize_with = "null_default")]
    summoner_name: String,
    #[serde(deserialize_with = "null_default")]
    detected_team_position: String,
    #[serde(deserialize_with = "null_default")]
    items: Vec<u32>,
    #[serde(deserialize_with = "null_default")]
    stats: BTreeMap<String, f64>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct EogTeam {
    is_player_team: bool,
    is_winning_team: bool,
    #[serde(deserialize_with = "null_default")]
    players: Vec<EogPlayer>,
}

impl EogPlayer {
    fn stat(&self, key: &str) -> f64 {
        self.stats.get(key).copied().unwrap_or(0.0)
    }

    fn known(&self, key: &str) -> Option<u32> {
        self.stats.get(key).copied().map(non_negative_f64_to_u32)
    }

    fn line(&self, ally: bool, local: bool) -> ScoreLine {
        let name = if self.riot_id_game_name.is_empty() {
            self.summoner_name.clone()
        } else {
            self.riot_id_game_name.clone()
        };
        ScoreLine {
            champion_id: self.champion_id,
            champion: self.champion_name.clone(),
            name,
            ally,
            local,
            level: small(self.stat("LEVEL")),
            kills: small(self.stat("CHAMPIONS_KILLED")),
            deaths: small(self.stat("NUM_DEATHS")),
            assists: small(self.stat("ASSISTS")),
            creep_score: small(self.stat("MINIONS_KILLED") + self.stat("NEUTRAL_MINIONS_KILLED")),
            damage_to_champions: non_negative_f64_to_u32(
                self.stat("TOTAL_DAMAGE_DEALT_TO_CHAMPIONS"),
            ),
            damage_taken: non_negative_f64_to_u32(self.stat("TOTAL_DAMAGE_TAKEN")),
            gold: non_negative_f64_to_u32(self.stat("GOLD_EARNED")),
            vision_score: small(self.stat("VISION_SCORE")),
            items: self.items.iter().copied().filter(|&id| id > 0).collect(),
            role: LaneRole::parse_rift_role(&self.detected_team_position),
            damage_mitigated: self.known("TOTAL_DAMAGE_SELF_MITIGATED"),
            ally_healing: self
                .known("TOTAL_HEAL_ON_TEAMMATES")
                .zip(self.known("TOTAL_DAMAGE_SHIELDED_ON_TEAMMATES"))
                .map(|(healed, shielded)| healed.saturating_add(shielded)),
            damage_to_objectives: self.known("TOTAL_DAMAGE_DEALT_TO_OBJECTIVES"),
            ..ScoreLine::default()
        }
    }
}

impl EogWire {
    #[must_use]
    pub fn into_stats(self) -> Option<EogStats> {
        if self.game_id <= 0 {
            return None;
        }
        let stat = |key: &str| self.local_player.stats.get(key).copied().unwrap_or(0.0);
        let creep_score = non_negative_f64_to_u32(stat("MINIONS_KILLED"))
            .saturating_add(non_negative_f64_to_u32(stat("NEUTRAL_MINIONS_KILLED")));
        let outcome = match self.teams.iter().find(|team| team.is_player_team) {
            Some(team) if team.is_winning_team => MatchOutcome::Win,
            Some(_) => MatchOutcome::Loss,
            None if stat("WIN") >= 1.0 => MatchOutcome::Win,
            None if stat("LOSE") >= 1.0 => MatchOutcome::Loss,
            None => MatchOutcome::Unknown,
        };
        let scoreboard = self.scoreboard();
        Some(EogStats {
            game_id: self.game_id,
            champion_id: self.local_player.champion_id,
            duration_sec: non_negative_f64_to_u32(self.game_length),
            outcome,
            kills: small(stat("CHAMPIONS_KILLED")),
            deaths: small(stat("NUM_DEATHS")),
            assists: small(stat("ASSISTS")),
            creep_score: u16::try_from(creep_score).unwrap_or(u16::MAX),
            counts: !self.game_ended_in_early_surrender
                && self.game_type == MATCHED_GAME_TYPE
                && !self.queue_type.to_ascii_uppercase().contains("BOT")
                && mode_from_label(&self.game_mode).is_some(),
            scoreboard,
        })
    }

    fn scoreboard(&self) -> Vec<ScoreLine> {
        let me = &self.local_player;
        let by_puuid = !me.puuid.is_empty()
            && self
                .teams
                .iter()
                .any(|t| t.is_player_team && t.players.iter().any(|p| p.puuid == me.puuid));
        let mut local_found = false;
        let mut lines = Vec::new();
        for team in &self.teams {
            for player in &team.players {
                let local = !local_found
                    && team.is_player_team
                    && if by_puuid {
                        player.puuid == me.puuid
                    } else {
                        player.champion_id == me.champion_id
                    };
                local_found |= local;
                lines.push(player.line(team.is_player_team, local));
            }
        }
        lines
    }
}

fn small(value: f64) -> u16 {
    u16::try_from(non_negative_f64_to_u32(value)).unwrap_or(u16::MAX)
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct HistoryWire {
    games: HistoryGames,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct HistoryGames {
    games: Vec<HistoryEntry>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct HistoryEntry {
    game_id: i64,
    queue_id: i64,
    game_creation: i64,
    game_duration: f64,
    participants: Vec<HistoryParticipant>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct HistoryParticipant {
    champion_id: u32,
    spell1_id: u32,
    spell2_id: u32,
    stats: HistoryStats,
    timeline: HistoryTimeline,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct HistoryStats {
    win: Option<bool>,
    kills: u16,
    deaths: u16,
    assists: u16,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct HistoryTimeline {
    lane: String,
    role: String,
}

impl HistoryWire {
    pub(super) fn game_ids(&self) -> BTreeSet<i64> {
        self.games.games.iter().map(|game| game.game_id).collect()
    }

    #[must_use]
    pub fn into_games(self) -> Vec<HistoryGame> {
        self.games
            .games
            .into_iter()
            .filter_map(HistoryEntry::into_game)
            .collect()
    }
}

impl HistoryEntry {
    fn into_game(self) -> Option<HistoryGame> {
        let mode = mode_from_queue_id(self.queue_id)?;
        let duration_sec = non_negative_f64_to_u32(self.game_duration);
        if duration_sec < MIN_HISTORY_DURATION_SEC {
            return None;
        }
        let me = self.participants.first()?;
        let role = (GameMap::from_game_mode(mode) == GameMap::SummonersRift)
            .then(|| history_role(me))
            .flatten();
        let outcome = match me.stats.win {
            Some(true) => MatchOutcome::Win,
            Some(false) => MatchOutcome::Loss,
            None => MatchOutcome::Unknown,
        };
        Some(HistoryGame {
            game_id: self.game_id,
            ended_at_ms: self.game_creation + i64::from(duration_sec) * 1000,
            mode,
            champion_id: me.champion_id,
            role,
            outcome,
            duration_sec,
            kills: me.stats.kills,
            deaths: me.stats.deaths,
            assists: me.stats.assists,
        })
    }
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct GameWire {
    game_id: i64,
    queue_id: i64,
    game_mode: String,
    game_type: String,
    game_duration: f64,
    participants: Vec<GameParticipant>,
    participant_identities: Vec<GameIdentity>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct GameIdentity {
    participant_id: u32,
    player: GamePlayer,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct GamePlayer {
    puuid: Option<String>,
    game_name: Option<String>,
    summoner_name: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct GameParticipant {
    participant_id: u32,
    team_id: u32,
    champion_id: u32,
    stats: BTreeMap<String, Value>,
}

impl GamePlayer {
    fn name(&self) -> String {
        [&self.game_name, &self.summoner_name]
            .into_iter()
            .flatten()
            .find(|name| !name.is_empty())
            .cloned()
            .unwrap_or_default()
    }
}

impl GameParticipant {
    fn known(&self, key: &str) -> Option<u32> {
        self.stats
            .get(key)
            .and_then(Value::as_f64)
            .map(non_negative_f64_to_u32)
    }

    fn count(&self, key: &str) -> u16 {
        u16::try_from(self.known(key).unwrap_or_default()).unwrap_or(u16::MAX)
    }

    fn flag(&self, key: &str) -> Option<bool> {
        self.stats.get(key).and_then(Value::as_bool)
    }

    fn line(&self, name: String, me: &Self) -> ScoreLine {
        ScoreLine {
            champion_id: self.champion_id,
            name,
            ally: self.team_id == me.team_id,
            local: self.participant_id == me.participant_id,
            level: self.count("champLevel"),
            kills: self.count("kills"),
            deaths: self.count("deaths"),
            assists: self.count("assists"),
            creep_score: self
                .count("totalMinionsKilled")
                .saturating_add(self.count("neutralMinionsKilled")),
            damage_to_champions: self
                .known("totalDamageDealtToChampions")
                .unwrap_or_default(),
            damage_taken: self.known("totalDamageTaken").unwrap_or_default(),
            gold: self.known("goldEarned").unwrap_or_default(),
            vision_score: self.count("visionScore"),
            items: (0..=6)
                .filter_map(|slot| self.known(&format!("item{slot}")))
                .filter(|&id| id > 0)
                .collect(),
            damage_mitigated: self.known("damageSelfMitigated"),
            damage_to_objectives: self.known("damageDealtToObjectives"),
            ..ScoreLine::default()
        }
    }
}

impl GameWire {
    #[must_use]
    pub fn into_stats(self, my_puuid: &str) -> Option<EogStats> {
        let classified = !self.game_type.is_empty() && mode_from_label(&self.game_mode).is_some();
        if !classified || self.participants.len() < FULL_GAME_PLAYERS {
            return None;
        }
        let my_id = self
            .participant_identities
            .iter()
            .find(|identity| identity.player.puuid.as_deref() == Some(my_puuid))?
            .participant_id;
        let me = self
            .participants
            .iter()
            .find(|participant| participant.participant_id == my_id)?;
        let name = |participant: &GameParticipant| {
            self.participant_identities
                .iter()
                .find(|identity| identity.participant_id == participant.participant_id)
                .map_or_default(|identity| identity.player.name())
        };
        let scoreboard: Vec<ScoreLine> = self
            .participants
            .iter()
            .map(|participant| participant.line(name(participant), me))
            .collect();
        let mine = scoreboard.iter().find(|line| line.local)?;
        Some(EogStats {
            game_id: self.game_id,
            champion_id: mine.champion_id,
            duration_sec: non_negative_f64_to_u32(self.game_duration),
            outcome: match me.flag("win") {
                Some(true) => MatchOutcome::Win,
                Some(false) => MatchOutcome::Loss,
                None => MatchOutcome::Unknown,
            },
            kills: mine.kills,
            deaths: mine.deaths,
            assists: mine.assists,
            creep_score: mine.creep_score,
            counts: self.game_type == MATCHED_GAME_TYPE
                && !BOT_QUEUE_IDS.contains(&self.queue_id)
                && me.flag("gameEndedInEarlySurrender") != Some(true),
            scoreboard,
        })
    }
}

fn history_role(participant: &HistoryParticipant) -> Option<LaneRole> {
    if participant.spell1_id == SMITE_SPELL_ID || participant.spell2_id == SMITE_SPELL_ID {
        return Some(LaneRole::Jungle);
    }
    let lane = participant.timeline.lane.to_ascii_uppercase();
    match lane.as_str() {
        "TOP" => Some(LaneRole::Top),
        "MID" | "MIDDLE" => Some(LaneRole::Mid),
        "JUNGLE" => Some(LaneRole::Jungle),
        "BOTTOM" | "BOT" => {
            if participant
                .timeline
                .role
                .to_ascii_uppercase()
                .contains("SUPPORT")
            {
                Some(LaneRole::Support)
            } else {
                Some(LaneRole::Bottom)
            }
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{EogWire, GameWire, HistoryWire};
    use crate::error::CoreError;
    use crate::memory::{EogStats, MatchOutcome};
    use crate::meta::types::LaneRole;
    use crate::state::GameMode;

    #[test]
    fn eog_wire_parses_stats_and_filters_non_counted_games() -> Result<(), CoreError> {
        let s = serde_json::from_str::<EogWire>(r#"{"gameId":7312345678,"gameLength":1710,"gameMode":"CLASSIC","gameType":"MATCHED_GAME","queueType":"RANKED_SOLO_5x5","gameEndedInEarlySurrender":false,"localPlayer":{"championId":103,"stats":{"CHAMPIONS_KILLED":7.0,"NUM_DEATHS":2,"ASSISTS":11,"MINIONS_KILLED":180,"NEUTRAL_MINIONS_KILLED":12,"WIN":1,"LOSE":0}},"teams":[{"isPlayerTeam":false,"isWinningTeam":false},{"isPlayerTeam":true,"isWinningTeam":true}]}"#)?
            .into_stats().ok_or(CoreError::OfflineCacheUnavailable)?;
        assert_eq!(
            (s.game_id, s.champion_id, s.duration_sec, s.outcome),
            (7_312_345_678, 103, 1710, MatchOutcome::Win)
        );
        assert_eq!(
            (
                s.kills,
                s.deaths,
                s.assists,
                s.creep_score,
                s.counts,
                s.scoreboard.len()
            ),
            (7, 2, 11, 192, true, 0)
        );
        for (gt, q) in [("CUSTOM_GAME", "NORMAL"), ("MATCHED_GAME", "BOT_5x5")] {
            let raw = format!(
                r#"{{"gameId":9,"gameMode":"CLASSIC","gameType":"{gt}","queueType":"{q}"}}"#
            );
            assert!(
                serde_json::from_str::<EogWire>(&raw)?
                    .into_stats()
                    .is_some_and(|x| !x.counts)
            );
        }
        let early = serde_json::from_str::<EogWire>(r#"{"gameId":9,"gameLength":200,"gameMode":"CLASSIC","gameType":"MATCHED_GAME","gameEndedInEarlySurrender":true,"localPlayer":{"championId":1,"stats":{"LOSE":1}}}"#)?.into_stats();
        assert!(
            early
                .as_ref()
                .is_some_and(|x| !x.counts && x.outcome == MatchOutcome::Loss)
        );
        assert!(
            serde_json::from_str::<EogWire>("{}")?
                .into_stats()
                .is_none()
        );
        Ok(())
    }

    #[test]
    fn eog_scoreboard_marks_local_player_and_tolerates_nulls() -> Result<(), CoreError> {
        let b1 = serde_json::from_str::<EogWire>(r#"{"gameId":5,"localPlayer":{"championId":103,"puuid":"me"},"teams":[{"isPlayerTeam":false,"players":[{"championId":238,"championName":"Zed","riotIdGameName":"Rival","items":[3142,0,6692],"stats":{"CHAMPIONS_KILLED":4,"TOTAL_DAMAGE_DEALT_TO_CHAMPIONS":18000.0}}]},{"isPlayerTeam":true,"players":[{"championId":103,"championName":"Ahri","puuid":"other","summonerName":"Ami"},{"championId":103,"championName":"Ahri","puuid":"me","riotIdGameName":"Moi","stats":{"MINIONS_KILLED":150,"NEUTRAL_MINIONS_KILLED":8,"VISION_SCORE":21}}]}]}"#)?
            .into_stats().map_or_default(|x| x.scoreboard);
        assert_eq!(
            (
                b1.len(),
                b1[0].ally,
                b1[0].kills,
                b1[0].damage_to_champions,
                b1[0].items.as_slice()
            ),
            (3, false, 4, 18_000, &[3142, 6692][..])
        );
        assert_eq!(
            (
                b1[1].name.as_str(),
                b1[1].local,
                b1[2].name.as_str(),
                b1[2].local
            ),
            ("Ami", false, "Moi", true)
        );
        assert_eq!(
            (b1[2].ally, b1[2].creep_score, b1[2].vision_score),
            (true, 158, 21)
        );

        let b2 = serde_json::from_str::<EogWire>(r#"{"gameId":6,"localPlayer":{"championId":103,"puuid":"me","items":null},"teams":[{"isPlayerTeam":true,"players":[{"championId":64,"puuid":null,"summonerName":null,"items":null},{"championId":103,"puuid":"anonymized","riotIdGameName":"Moi"}]}]}"#)?
            .into_stats().map_or_default(|x| x.scoreboard);
        assert_eq!(
            (b2.len(), b2[0].local, b2[1].name.as_str(), b2[1].local),
            (2, false, "Moi", true)
        );
        Ok(())
    }

    #[test]
    fn history_maps_roles_modes_and_skips_short_or_unknown_games() -> Result<(), CoreError> {
        let body = r#"{"games":{"games":[{"gameId":1,"queueId":420,"gameCreation":1700000000000,"gameDuration":1800,"participants":[{"championId":64,"spell1Id":4,"spell2Id":11,"stats":{"win":true},"timeline":{"lane":"NONE","role":"NONE"}}]},{"gameId":2,"queueId":420,"gameCreation":1700000100000,"gameDuration":1500,"participants":[{"championId":22,"spell1Id":4,"spell2Id":7,"stats":{"win":false},"timeline":{"lane":"BOTTOM","role":"DUO_SUPPORT"}}]},{"gameId":3,"queueId":450,"gameCreation":1700000200000,"gameDuration":900,"participants":[{"championId":22,"stats":{"win":true},"timeline":{"lane":"MIDDLE","role":"SOLO"}}]},{"gameId":4,"queueId":420,"gameCreation":1700000300000,"gameDuration":200,"participants":[{"championId":22}]},{"gameId":5,"queueId":9999,"gameCreation":1700000400000,"gameDuration":1500,"participants":[{"championId":22}]}]}}"#;
        let g = serde_json::from_str::<HistoryWire>(body)?.into_games();
        assert_eq!(g.len(), 3);
        assert_eq!(
            (g[0].role, g[0].ended_at_ms, g[0].outcome),
            (Some(LaneRole::Jungle), 1_700_001_800_000, MatchOutcome::Win)
        );
        assert_eq!(
            (g[1].role, g[1].outcome, g[2].mode, g[2].role),
            (
                Some(LaneRole::Support),
                MatchOutcome::Loss,
                GameMode::Aram,
                None
            )
        );
        Ok(())
    }

    #[test]
    fn eog_lines_keep_role_and_tell_missing_stats_from_zero() -> Result<(), CoreError> {
        let lines = serde_json::from_str::<EogWire>(r#"{"gameId":5,"localPlayer":{"championId":16},"teams":[{"isPlayerTeam":true,"players":[{"championId":16,"detectedTeamPosition":"UTILITY","stats":{"TOTAL_DAMAGE_SELF_MITIGATED":9000,"TOTAL_HEAL_ON_TEAMMATES":12000,"TOTAL_DAMAGE_SHIELDED_ON_TEAMMATES":3000,"TOTAL_DAMAGE_DEALT_TO_OBJECTIVES":0}},{"championId":103,"detectedTeamPosition":null}]}]}"#)?
            .into_stats().map_or_default(|x| x.scoreboard);
        let read = |at: usize| {
            let line = &lines[at];
            (
                line.role,
                line.damage_mitigated,
                line.ally_healing,
                line.damage_to_objectives,
            )
        };
        assert_eq!(
            read(0),
            (Some(LaneRole::Support), Some(9000), Some(15_000), Some(0))
        );
        assert_eq!(read(1), (None, None, None, None));
        Ok(())
    }

    const ARAM_DETAIL: &str = r#""queueId":450,"gameMode":"ARAM","gameType":"MATCHED_GAME""#;

    fn game_detail(
        header: &str,
        players: u32,
        my_puuid: &str,
    ) -> Result<Option<EogStats>, CoreError> {
        let participants = (1..=players)
            .map(|id| {
                let team = if id <= 5 { 100 } else { 200 };
                let win = id > 5;
                format!(r#"{{"participantId":{id},"teamId":{team},"championId":{id},"stats":{{"win":{win},"kills":{id},"deaths":2,"assists":3,"totalMinionsKilled":100,"neutralMinionsKilled":7,"totalDamageDealtToChampions":18000,"damageSelfMitigated":9000,"goldEarned":11000,"visionScore":20,"item0":3031,"item1":0,"item6":3340}}}}"#)
            })
            .collect::<Vec<_>>()
            .join(",");
        let identities = (1..=players)
            .map(|id| format!(r#"{{"participantId":{id},"player":{{"puuid":"p{id}","gameName":"Joueur {id}","summonerName":null}}}}"#))
            .collect::<Vec<_>>()
            .join(",");
        let body = format!(
            r#"{{"gameId":77,{header},"gameDuration":1200,"participants":[{participants}],"participantIdentities":[{identities}]}}"#
        );
        Ok(serde_json::from_str::<GameWire>(&body)?.into_stats(my_puuid))
    }

    #[test]
    fn game_detail_rebuilds_the_scoreboard_from_my_side() -> Result<(), CoreError> {
        let stats =
            game_detail(ARAM_DETAIL, 10, "p7")?.ok_or(CoreError::OfflineCacheUnavailable)?;
        assert_eq!(
            (stats.game_id, stats.champion_id, stats.outcome, stats.kills),
            (77, 7, MatchOutcome::Win, 7)
        );
        assert!(stats.counts);
        assert_eq!(stats.creep_score, 107);
        let me = &stats.scoreboard[6];
        assert_eq!(
            (me.local, me.ally, me.name.as_str(), me.items.as_slice()),
            (true, true, "Joueur 7", &[3031, 3340][..])
        );
        assert_eq!((me.damage_mitigated, me.ally_healing), (Some(9000), None));
        assert_eq!(stats.scoreboard.iter().filter(|line| line.ally).count(), 5);

        assert_eq!(game_detail(ARAM_DETAIL, 1, "p1")?, None);
        assert_eq!(game_detail(ARAM_DETAIL, 10, "inconnu")?, None);
        Ok(())
    }

    #[test]
    fn game_detail_counts_like_the_end_screen_and_gives_up_when_unclassified()
    -> Result<(), CoreError> {
        for (queue, mode, kind, counts) in [
            (700, "CLASSIC", "MATCHED_GAME", Some(true)),
            (9999, "CLASSIC", "MATCHED_GAME", Some(true)),
            (890, "CLASSIC", "MATCHED_GAME", Some(false)),
            (0, "CLASSIC", "CUSTOM_GAME", Some(false)),
            (420, "CLASSIC", "", None),
            (1700, "CHERRY", "MATCHED_GAME", None),
        ] {
            let header = format!(r#""queueId":{queue},"gameMode":"{mode}","gameType":"{kind}""#);
            let stats = game_detail(&header, 10, "p7")?;
            assert_eq!(stats.map(|stats| stats.counts), counts, "{header}");
        }
        Ok(())
    }
}
