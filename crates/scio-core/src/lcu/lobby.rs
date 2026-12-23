use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::profile::Rank;

pub(super) const SESSION_ENDPOINT: &str = "/lol-gameflow/v1/session";
const FLEX_QUEUE_ID: i64 = 440;
const MIN_SHARED_GAMES: usize = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Party {
    pub id: u8,
    pub size: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Grouping {
    Alone,
    #[serde(untagged)]
    Party(Party),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LobbyPlayer {
    pub riot_id: String,
    pub champion_id: u32,
    pub rank: Option<Rank>,
    pub rank_read: bool,
    pub party: Option<Grouping>,
    pub local: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Lobby {
    pub game_id: i64,
    pub allies: Vec<LobbyPlayer>,
    pub enemies: Vec<LobbyPlayer>,
    pub complete: bool,
}

impl Lobby {
    #[must_use]
    pub fn reads(&self) -> usize {
        self.allies
            .iter()
            .chain(&self.enemies)
            .map(|player| usize::from(player.rank_read) + usize::from(player.party.is_some()))
            .sum()
    }
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub(super) struct SessionWire {
    game_data: Option<SessionGameWire>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct SessionGameWire {
    game_id: Option<i64>,
    queue: Option<QueueIdWire>,
    team_one: Option<Vec<SeatWire>>,
    team_two: Option<Vec<SeatWire>>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct QueueIdWire {
    id: Option<i64>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub(super) struct SeatWire {
    puuid: Option<String>,
    champion_id: Option<u32>,
    game_name: Option<String>,
    tag_line: Option<String>,
    summoner_name: Option<String>,
}

#[derive(Debug)]
pub(super) struct Teams {
    pub(super) game_id: i64,
    pub(super) flex: bool,
    pub(super) seats: [Vec<SeatWire>; 2],
}

impl SessionWire {
    pub(super) fn into_teams(self) -> Option<Teams> {
        let game = self.game_data?;
        let game_id = game.game_id.filter(|&id| id > 0)?;
        let one = game.team_one.unwrap_or_default();
        let two = game.team_two.unwrap_or_default();
        if one.is_empty() && two.is_empty() {
            return None;
        }
        Some(Teams {
            game_id,
            flex: game.queue.and_then(|queue| queue.id) == Some(FLEX_QUEUE_ID),
            seats: [one, two],
        })
    }
}

impl SeatWire {
    pub(super) fn puuid(&self) -> Option<&str> {
        self.puuid.as_deref().filter(|puuid| !puuid.is_empty())
    }

    fn riot_id(&self) -> String {
        match (self.game_name.as_deref(), self.tag_line.as_deref()) {
            (Some(name), Some(tag)) if !name.is_empty() && !tag.is_empty() => {
                format!("{name}#{tag}")
            }
            _ => self.summoner_name.clone().unwrap_or_default(),
        }
    }
}

#[derive(Debug)]
pub(super) struct Scouted {
    pub(super) seat: SeatWire,
    pub(super) rank: Option<Rank>,
    pub(super) rank_read: bool,
    pub(super) recent_games: Option<BTreeSet<i64>>,
}

impl Scouted {
    fn settled(&self) -> bool {
        self.seat.puuid().is_none() || (self.rank_read && self.recent_games.is_some())
    }
}

pub(super) fn build_lobby(game_id: i64, my_puuid: &str, teams: [Vec<Scouted>; 2]) -> Lobby {
    let [one, two] = teams;
    let mine_is_two = two.iter().any(|s| s.seat.puuid() == Some(my_puuid));
    let found_me = mine_is_two || one.iter().any(|s| s.seat.puuid() == Some(my_puuid));
    let complete = found_me && one.iter().chain(&two).all(Scouted::settled);
    let (allies, enemies) = if mine_is_two { (two, one) } else { (one, two) };
    let mut next_party = 0;
    let allies = team_players(allies, my_puuid, &mut next_party);
    let enemies = team_players(enemies, my_puuid, &mut next_party);
    Lobby {
        game_id,
        allies,
        enemies,
        complete,
    }
}

fn team_players(team: Vec<Scouted>, my_puuid: &str, next_party: &mut u8) -> Vec<LobbyPlayer> {
    let unread = BTreeSet::new();
    let roots = party_roots(
        &team
            .iter()
            .map(|scouted| scouted.recent_games.as_ref().unwrap_or(&unread))
            .collect::<Vec<_>>(),
    );
    let mut sizes: BTreeMap<usize, u8> = BTreeMap::new();
    for &root in &roots {
        *sizes.entry(root).or_default() += 1;
    }
    let mut ids: BTreeMap<usize, u8> = BTreeMap::new();
    team.into_iter()
        .zip(roots)
        .map(|(scouted, root)| {
            let size = sizes.get(&root).copied().unwrap_or(1);
            let party = scouted.recent_games.is_some().then(|| {
                if size == 1 {
                    return Grouping::Alone;
                }
                Grouping::Party(Party {
                    id: *ids.entry(root).or_insert_with(|| {
                        let id = *next_party;
                        *next_party += 1;
                        id
                    }),
                    size,
                })
            });
            LobbyPlayer {
                riot_id: scouted.seat.riot_id(),
                champion_id: scouted.seat.champion_id.unwrap_or_default(),
                local: scouted.seat.puuid() == Some(my_puuid),
                rank: scouted.rank,
                rank_read: scouted.rank_read,
                party,
            }
        })
        .collect()
}

fn party_roots(histories: &[&BTreeSet<i64>]) -> Vec<usize> {
    let mut parent: Vec<usize> = (0..histories.len()).collect();
    for (i, mine) in histories.iter().enumerate() {
        for (j, theirs) in histories.iter().enumerate().skip(i + 1) {
            if mine.intersection(theirs).count() >= MIN_SHARED_GAMES {
                let (a, b) = (root_of(&parent, i), root_of(&parent, j));
                if let Some(slot) = parent.get_mut(a.max(b)) {
                    *slot = a.min(b);
                }
            }
        }
    }
    (0..histories.len()).map(|i| root_of(&parent, i)).collect()
}

fn root_of(parent: &[usize], mut node: usize) -> usize {
    while let Some(&up) = parent.get(node) {
        if up == node {
            break;
        }
        node = up;
    }
    node
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::{Grouping, Party, Scouted, SeatWire, build_lobby};
    use crate::error::CoreError;

    fn seat(puuid: &str, games: &[i64]) -> Scouted {
        Scouted {
            seat: SeatWire {
                puuid: Some(puuid.to_owned()),
                game_name: Some(puuid.to_owned()),
                tag_line: Some(String::from("EUW")),
                ..SeatWire::default()
            },
            rank: None,
            rank_read: true,
            recent_games: Some(games.iter().copied().collect::<BTreeSet<_>>()),
        }
    }

    const fn group(id: u8, size: u8) -> Grouping {
        Grouping::Party(Party { id, size })
    }

    fn parties(players: &[super::LobbyPlayer]) -> Vec<Option<Grouping>> {
        players.iter().map(|player| player.party).collect()
    }

    #[test]
    fn groups_need_two_shared_games_and_chain_through_a_common_mate() {
        let allies = vec![
            seat("me", &[1, 2, 3]),
            seat("duo", &[1, 2, 9]),
            seat("solo", &[3, 40]),
            seat("a", &[50, 51, 60]),
            seat("b", &[60, 61, 51]),
        ];
        let enemies = vec![
            seat("x", &[70, 71, 80]),
            seat("y", &[71, 90]),
            seat("z", &[70, 71, 72, 73]),
            seat("w", &[72, 73]),
            seat("v", &[]),
        ];
        let lobby = build_lobby(7, "me", [enemies, allies]);

        assert_eq!(lobby.allies[0].riot_id, "me#EUW");
        assert!(lobby.allies[0].local && lobby.complete);
        assert_eq!(
            parties(&lobby.allies),
            [
                Some(group(0, 2)),
                Some(group(0, 2)),
                Some(Grouping::Alone),
                Some(group(1, 2)),
                Some(group(1, 2)),
            ]
        );
        assert_eq!(
            parties(&lobby.enemies),
            [
                Some(group(2, 3)),
                Some(Grouping::Alone),
                Some(group(2, 3)),
                Some(group(2, 3)),
                Some(Grouping::Alone),
            ]
        );
    }

    #[test]
    fn a_five_stack_is_one_party() {
        let shared = [10, 11];
        let team = || {
            ["p1", "p2", "p3", "p4", "p5"]
                .into_iter()
                .map(|p| seat(p, &shared))
                .collect::<Vec<_>>()
        };
        let lobby = build_lobby(7, "p1", [team(), Vec::new()]);
        assert!(
            lobby
                .allies
                .iter()
                .all(|player| player.party == Some(group(0, 5)))
        );
        assert_eq!(lobby.enemies, Vec::new());
    }

    #[test]
    fn an_unread_mate_is_not_reported_as_alone() {
        let unread = Scouted {
            recent_games: None,
            ..seat("t3", &[])
        };
        let team = vec![seat("me", &[1, 2]), seat("duo", &[1, 2]), unread];
        let lobby = build_lobby(7, "me", [team, vec![seat("x", &[1, 2])]]);
        assert_eq!(
            parties(&lobby.allies),
            [Some(group(0, 2)), Some(group(0, 2)), None]
        );
        assert_eq!(parties(&lobby.enemies), [Some(Grouping::Alone)]);
        assert_eq!((lobby.complete, lobby.reads()), (false, 7));
    }

    #[test]
    fn a_grouping_is_stored_as_a_word_or_a_party() -> Result<(), CoreError> {
        for (grouping, json) in [
            (Some(Grouping::Alone), r#""alone""#),
            (Some(group(1, 3)), r#"{"id":1,"size":3}"#),
            (None, "null"),
        ] {
            assert_eq!(serde_json::to_string(&grouping)?, json);
            assert_eq!(serde_json::from_str::<Option<Grouping>>(json)?, grouping);
        }
        Ok(())
    }

    #[test]
    fn a_lobby_is_complete_only_when_every_visible_player_was_read() {
        let masked = || Scouted {
            seat: SeatWire::default(),
            rank: None,
            rank_read: false,
            recent_games: None,
        };
        let unread = || Scouted {
            rank_read: false,
            ..seat("x", &[1])
        };
        let complete = |me: &str, foe: Scouted| {
            build_lobby(7, me, [vec![seat("me", &[1])], vec![foe]]).complete
        };
        assert!(complete("me", masked()));
        assert!(!complete("me", unread()));
        assert!(!complete("", seat("x", &[1])));
    }
}
