use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::error::CoreError;

const SUMMONERS_RIFT_MAP_ID: u32 = 11;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PersonalRecord {
    pub games: u32,
    pub wins: u32,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct MatchHistory {
    games: MatchList,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct MatchList {
    games: Vec<MatchEntry>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct MatchEntry {
    map_id: u32,
    participants: Vec<MatchParticipant>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct MatchParticipant {
    champion_id: u32,
    stats: MatchStats,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct MatchStats {
    win: bool,
}

pub(crate) fn parse_personal_records(
    body: &str,
) -> Result<BTreeMap<u32, PersonalRecord>, CoreError> {
    let history: MatchHistory = serde_json::from_str(body)?;
    let mut records: BTreeMap<u32, PersonalRecord> = BTreeMap::new();
    for entry in history
        .games
        .games
        .iter()
        .filter(|entry| entry.map_id == SUMMONERS_RIFT_MAP_ID)
    {
        let Some(player) = entry.participants.first() else {
            continue;
        };
        if player.champion_id == 0 {
            continue;
        }
        let record = records.entry(player.champion_id).or_default();
        record.games += 1;
        record.wins += u32::from(player.stats.win);
    }
    Ok(records)
}

#[cfg(test)]
mod tests {
    use super::{PersonalRecord, parse_personal_records};
    use crate::error::CoreError;

    #[test]
    fn personal_records_count_only_rift_games_for_the_first_participant() -> Result<(), CoreError> {
        let body = r#"{"games":{"games":[
            {"mapId":11,"participants":[{"championId":103,"stats":{"win":true}},{"championId":1,"stats":{"win":false}}]},
            {"mapId":11,"participants":[{"championId":103,"stats":{"win":false}}]},
            {"mapId":12,"participants":[{"championId":103,"stats":{"win":true}}]},
            {"mapId":11,"participants":[{"championId":222,"stats":{"win":true}}]}
        ]}}"#;
        let records = parse_personal_records(body)?;
        assert_eq!(
            records.get(&103),
            Some(&PersonalRecord { games: 2, wins: 1 })
        );
        assert_eq!(
            records.get(&222),
            Some(&PersonalRecord { games: 1, wins: 1 })
        );
        assert_eq!(records.len(), 2);
        Ok(())
    }
}
