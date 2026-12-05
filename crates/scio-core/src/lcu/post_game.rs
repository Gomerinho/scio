use std::collections::BTreeMap;

use serde::{Deserialize, Deserializer};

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
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct HistoryTimeline {
    lane: String,
    role: String,
}

impl HistoryWire {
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
    use super::{EogWire, HistoryWire};
    use crate::error::CoreError;
    use crate::memory::MatchOutcome;
    use crate::meta::types::LaneRole;
    use crate::state::GameMode;

    #[test]
    fn eog_block_yields_stats_with_float_values() -> Result<(), CoreError> {
        let body = r#"{"gameId": 7312345678, "gameLength": 1710, "gameMode": "CLASSIC",
            "gameType": "MATCHED_GAME", "queueType": "RANKED_SOLO_5x5",
            "gameEndedInEarlySurrender": false,
            "localPlayer": {"championId": 103, "stats": {"CHAMPIONS_KILLED": 7.0, "NUM_DEATHS": 2,
                "ASSISTS": 11, "MINIONS_KILLED": 180, "NEUTRAL_MINIONS_KILLED": 12, "WIN": 1, "LOSE": 0}},
            "teams": [{"isPlayerTeam": false, "isWinningTeam": false},
                {"isPlayerTeam": true, "isWinningTeam": true}]}"#;
        let stats = serde_json::from_str::<EogWire>(body)?.into_stats();
        let stats = stats.ok_or_else(|| CoreError::LcuUnavailable {
            reason: String::from("eog"),
        })?;
        assert_eq!(stats.game_id, 7_312_345_678);
        assert_eq!(stats.champion_id, 103);
        assert_eq!(stats.duration_sec, 1710);
        assert_eq!(stats.outcome, MatchOutcome::Win);
        assert_eq!((stats.kills, stats.deaths, stats.assists), (7, 2, 11));
        assert_eq!(stats.creep_score, 192);
        assert!(stats.counts);
        assert_eq!(stats.scoreboard.len(), 0);
        Ok(())
    }

    #[test]
    fn eog_scoreboard_lists_both_teams_and_marks_the_local_player() -> Result<(), CoreError> {
        let body = r#"{"gameId": 5, "localPlayer": {"championId": 103, "puuid": "me"},
            "teams": [
              {"isPlayerTeam": false, "players": [{"championId": 238, "championName": "Zed",
                "riotIdGameName": "Rival", "items": [3142, 0, 6692],
                "stats": {"CHAMPIONS_KILLED": 4, "TOTAL_DAMAGE_DEALT_TO_CHAMPIONS": 18000.0}}]},
              {"isPlayerTeam": true, "players": [
                {"championId": 103, "championName": "Ahri", "puuid": "other", "summonerName": "Ami"},
                {"championId": 103, "championName": "Ahri", "puuid": "me", "riotIdGameName": "Moi",
                 "stats": {"MINIONS_KILLED": 150, "NEUTRAL_MINIONS_KILLED": 8, "VISION_SCORE": 21}}]}]}"#;
        let board = serde_json::from_str::<EogWire>(body)?
            .into_stats()
            .map_or_default(|s| s.scoreboard);
        assert_eq!(board.len(), 3);
        assert_eq!(
            (board[0].ally, board[0].kills, board[0].items.clone()),
            (false, 4, vec![3142, 6692])
        );
        assert_eq!(board[0].damage_to_champions, 18_000);
        assert_eq!((board[1].name.as_str(), board[1].local), ("Ami", false));
        let me = &board[2];
        assert_eq!((me.name.as_str(), me.local, me.ally), ("Moi", true, true));
        assert_eq!((me.creep_score, me.vision_score), (158, 21));
        Ok(())
    }

    #[test]
    fn eog_tolerates_nulls_and_finds_me_by_champion_when_puuid_misses() -> Result<(), CoreError> {
        let body = r#"{"gameId": 6, "localPlayer": {"championId": 103, "puuid": "me", "items": null},
            "teams": [{"isPlayerTeam": true, "players": [
                {"championId": 64, "puuid": null, "summonerName": null, "items": null},
                {"championId": 103, "puuid": "anonymized", "riotIdGameName": "Moi"}]}]}"#;
        let board = serde_json::from_str::<EogWire>(body)?
            .into_stats()
            .map_or_default(|s| s.scoreboard);
        assert_eq!(board.len(), 2);
        assert!(!board[0].local);
        assert_eq!((board[1].name.as_str(), board[1].local), ("Moi", true));
        Ok(())
    }

    #[test]
    fn eog_of_custom_and_bot_games_does_not_count() -> Result<(), CoreError> {
        for (game_type, queue) in [("CUSTOM_GAME", "NORMAL"), ("MATCHED_GAME", "BOT_5x5")] {
            let body = format!(
                r#"{{"gameId": 9, "gameMode": "CLASSIC", "gameType": "{game_type}", "queueType": "{queue}"}}"#
            );
            let stats = serde_json::from_str::<EogWire>(&body)?.into_stats();
            assert!(stats.is_some_and(|s| !s.counts));
        }
        Ok(())
    }

    #[test]
    fn eog_early_surrender_does_not_count_and_falls_back_on_stats() -> Result<(), CoreError> {
        let body = r#"{"gameId": 9, "gameLength": 200, "gameMode": "CLASSIC",
            "gameType": "MATCHED_GAME", "gameEndedInEarlySurrender": true,
            "localPlayer": {"championId": 1, "stats": {"LOSE": 1}}}"#;
        let stats = serde_json::from_str::<EogWire>(body)?.into_stats();
        assert!(stats.as_ref().is_some_and(|s| !s.counts));
        assert_eq!(stats.map(|s| s.outcome), Some(MatchOutcome::Loss));
        assert!(
            serde_json::from_str::<EogWire>("{}")?
                .into_stats()
                .is_none()
        );
        Ok(())
    }

    #[test]
    fn history_maps_roles_modes_and_skips_short_or_unknown_games() -> Result<(), CoreError> {
        let body = r#"{"games": {"games": [
            {"gameId": 1, "queueId": 420, "gameCreation": 1700000000000, "gameDuration": 1800,
             "participants": [{"championId": 64, "spell1Id": 4, "spell2Id": 11,
                "stats": {"win": true}, "timeline": {"lane": "NONE", "role": "NONE"}}]},
            {"gameId": 2, "queueId": 420, "gameCreation": 1700000100000, "gameDuration": 1500,
             "participants": [{"championId": 22, "spell1Id": 4, "spell2Id": 7,
                "stats": {"win": false}, "timeline": {"lane": "BOTTOM", "role": "DUO_SUPPORT"}}]},
            {"gameId": 3, "queueId": 450, "gameCreation": 1700000200000, "gameDuration": 900,
             "participants": [{"championId": 22, "stats": {"win": true},
                "timeline": {"lane": "MIDDLE", "role": "SOLO"}}]},
            {"gameId": 4, "queueId": 420, "gameCreation": 1700000300000, "gameDuration": 200,
             "participants": [{"championId": 22}]},
            {"gameId": 5, "queueId": 9999, "gameCreation": 1700000400000, "gameDuration": 1500,
             "participants": [{"championId": 22}]}]}}"#;
        let games = serde_json::from_str::<HistoryWire>(body)?.into_games();
        assert_eq!(games.len(), 3);
        assert_eq!(games[0].role, Some(LaneRole::Jungle));
        assert_eq!(games[0].ended_at_ms, 1_700_001_800_000);
        assert_eq!(games[0].outcome, MatchOutcome::Win);
        assert_eq!(games[1].role, Some(LaneRole::Support));
        assert_eq!(games[1].outcome, MatchOutcome::Loss);
        assert_eq!(games[2].mode, GameMode::Aram);
        assert_eq!(games[2].role, None);
        Ok(())
    }
}
