use std::fmt::{self, Write as _};

use serde::{Deserialize, Serialize};

use crate::error::CoreError;
use crate::memory::HistoryGame;

pub(super) const CURRENT_SUMMONER_ENDPOINT: &str = "/lol-summoner/v1/current-summoner";
const SOLO_QUEUE: &str = "RANKED_SOLO_5x5";
const FLEX_QUEUE: &str = "RANKED_FLEX_SR";
const PROFILE_GAMES: u32 = 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Tier {
    Iron,
    Bronze,
    Silver,
    Gold,
    Platinum,
    Emerald,
    Diamond,
    Master,
    Grandmaster,
    Challenger,
}

impl Tier {
    fn parse(raw: &str) -> Option<Self> {
        match raw.to_ascii_uppercase().as_str() {
            "IRON" => Some(Self::Iron),
            "BRONZE" => Some(Self::Bronze),
            "SILVER" => Some(Self::Silver),
            "GOLD" => Some(Self::Gold),
            "PLATINUM" => Some(Self::Platinum),
            "EMERALD" => Some(Self::Emerald),
            "DIAMOND" => Some(Self::Diamond),
            "MASTER" => Some(Self::Master),
            "GRANDMASTER" => Some(Self::Grandmaster),
            "CHALLENGER" => Some(Self::Challenger),
            _ => None,
        }
    }

    const fn has_divisions(self) -> bool {
        !matches!(self, Self::Master | Self::Grandmaster | Self::Challenger)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Rank {
    pub tier: Tier,
    pub division: Option<u8>,
    pub lp: u32,
    pub wins: u32,
    pub losses: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerProfile {
    pub riot_id: String,
    pub solo: Option<Rank>,
    pub flex: Option<Rank>,
    pub games: Vec<HistoryGame>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RiotId {
    game_name: String,
    tag_line: String,
}

impl RiotId {
    pub fn parse(raw: &str) -> Result<Self, CoreError> {
        let invalid = || CoreError::InvalidRiotId {
            raw: raw.trim().to_owned(),
        };
        let (name, tag) = raw.split_once('#').ok_or_else(invalid)?;
        let (name, tag) = (name.trim(), tag.trim());
        if name.is_empty() || tag.is_empty() || tag.contains('#') {
            return Err(invalid());
        }
        Ok(Self {
            game_name: name.to_owned(),
            tag_line: tag.to_owned(),
        })
    }

    pub(super) fn lookup_endpoint(&self) -> String {
        format!(
            "/lol-summoner/v1/summoners?name={}",
            percent_encode(&self.to_string())
        )
    }
}

impl fmt::Display for RiotId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}#{}", self.game_name, self.tag_line)
    }
}

fn percent_encode(raw: &str) -> String {
    raw.bytes().fold(String::new(), |mut out, byte| {
        if byte.is_ascii_alphanumeric() || b"-_.~".contains(&byte) {
            out.push(char::from(byte));
        } else {
            let _ = write!(out, "%{byte:02X}");
        }
        out
    })
}

pub(super) fn ranked_endpoint(puuid: &str) -> String {
    format!("/lol-ranked/v1/ranked-stats/{puuid}")
}

pub(super) fn history_endpoint(puuid: &str) -> String {
    format!(
        "/lol-match-history/v1/products/lol/{puuid}/matches?begIndex=0&endIndex={}",
        PROFILE_GAMES - 1
    )
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub(super) struct SummonerWire {
    pub(super) puuid: String,
    game_name: String,
    tag_line: String,
}

impl SummonerWire {
    pub(super) fn into_profile(
        self,
        ranked: &RankedWire,
        games: Vec<HistoryGame>,
    ) -> PlayerProfile {
        PlayerProfile {
            riot_id: format!("{}#{}", self.game_name, self.tag_line),
            solo: ranked.solo(),
            flex: ranked.flex(),
            games,
        }
    }
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub(super) struct RankedWire {
    queues: Vec<QueueWire>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct QueueWire {
    queue_type: String,
    tier: String,
    division: String,
    league_points: u32,
    wins: u32,
    losses: u32,
}

impl RankedWire {
    pub(super) fn solo(&self) -> Option<Rank> {
        self.rank(SOLO_QUEUE)
    }

    pub(super) fn flex(&self) -> Option<Rank> {
        self.rank(FLEX_QUEUE)
    }

    fn rank(&self, queue_type: &str) -> Option<Rank> {
        self.queues
            .iter()
            .find(|queue| queue.queue_type == queue_type)
            .and_then(QueueWire::rank)
    }
}

impl QueueWire {
    fn rank(&self) -> Option<Rank> {
        let tier = Tier::parse(&self.tier)?;
        let division = if tier.has_divisions() {
            Some(parse_division(&self.division)?)
        } else {
            None
        };
        Some(Rank {
            tier,
            division,
            lp: self.league_points,
            wins: self.wins,
            losses: self.losses,
        })
    }
}

fn parse_division(raw: &str) -> Option<u8> {
    match raw {
        "I" => Some(1),
        "II" => Some(2),
        "III" => Some(3),
        "IV" => Some(4),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{Rank, RankedWire, RiotId, SummonerWire, Tier};
    use crate::error::CoreError;

    #[test]
    fn ranked_stats_give_solo_and_flex_with_apex_tiers_and_unranked() -> Result<(), CoreError> {
        let ranked = serde_json::from_str::<RankedWire>(
            r#"{"queues":[
                {"queueType":"RANKED_SOLO_5x5","tier":"GOLD","division":"II","leaguePoints":45,"wins":30,"losses":25,"isProvisional":false},
                {"queueType":"RANKED_FLEX_SR","tier":"MASTER","division":"NA","leaguePoints":120,"wins":80,"losses":60},
                {"queueType":"RANKED_TFT","tier":"DIAMOND","division":"I","leaguePoints":10}
            ]}"#,
        )?;
        let profile = SummonerWire::default().into_profile(&ranked, Vec::new());
        assert_eq!(
            profile.solo,
            Some(Rank {
                tier: Tier::Gold,
                division: Some(2),
                lp: 45,
                wins: 30,
                losses: 25,
            })
        );
        assert_eq!(
            profile.flex.map(|rank| (rank.tier, rank.division, rank.lp)),
            Some((Tier::Master, None, 120))
        );

        for body in [
            r#"{"queues":[{"queueType":"RANKED_SOLO_5x5","tier":"","division":"NA"}]}"#,
            r#"{"queues":[{"queueType":"RANKED_SOLO_5x5","tier":"NONE","division":"NA"}]}"#,
            r#"{"queues":[{"queueType":"RANKED_SOLO_5x5","tier":"GOLD","division":"NA"}]}"#,
            "{}",
        ] {
            let unranked = serde_json::from_str::<RankedWire>(body)?;
            assert_eq!(
                SummonerWire::default()
                    .into_profile(&unranked, Vec::new())
                    .solo,
                None
            );
        }
        Ok(())
    }

    #[test]
    fn riot_id_parses_trims_and_encodes_for_lookup() -> Result<(), CoreError> {
        let id = RiotId::parse("  Le Joueur # EUW ")?;
        assert_eq!(id.to_string(), "Le Joueur#EUW");
        assert_eq!(
            id.lookup_endpoint(),
            "/lol-summoner/v1/summoners?name=Le%20Joueur%23EUW"
        );
        assert_eq!(
            RiotId::parse("Élise#FR1")?.lookup_endpoint(),
            "/lol-summoner/v1/summoners?name=%C3%89lise%23FR1"
        );
        for raw in ["Faker", "#KR1", "Faker#", "  ", "a#b#c"] {
            assert!(RiotId::parse(raw).is_err(), "{raw}");
        }
        Ok(())
    }
}
