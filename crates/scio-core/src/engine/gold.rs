use serde::{Deserialize, Serialize};

use crate::data::types::{GameMap, PatchDatabase};
use crate::state::{InGameState, PlayerSnapshot};

const TRINKET_IDS: [u32; 4] = [2052, 3340, 3363, 3364];
const UNSPENT_ALERT_THRESHOLD: u32 = 1300;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerGoldBreakdown {
    pub champion: String,
    pub team: String,
    pub role: String,
    pub is_ally: bool,
    pub equipped_gold: u32,
    pub estimated_unspent_gold: u32,
    pub unspent_alert: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LaneGoldDiff {
    pub local_champion: String,
    pub opponent_champion: String,
    pub role: String,
    pub local_equipped_gold: u32,
    pub opponent_equipped_gold: u32,
    pub diff: i32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TeamGoldSummary {
    pub allies_equipped_gold: u32,
    pub enemies_equipped_gold: u32,
    pub team_gold_diff: i32,
    pub lane_diff: Option<LaneGoldDiff>,
    pub players: Vec<PlayerGoldBreakdown>,
}

#[must_use]
pub fn player_equipped_gold(player: &PlayerSnapshot, db: &PatchDatabase) -> u32 {
    player
        .items
        .iter()
        .filter(|it| !TRINKET_IDS.contains(&it.id))
        .map(|it| {
            db.item(it.id)
                .map_or(it.total_gold, |entry| entry.gold.total)
        })
        .fold(0_u32, u32::saturating_add)
}

#[must_use]
pub fn estimate_unspent_gold(
    player: &PlayerSnapshot,
    equipped_gold: u32,
    game_time_sec: u32,
    map: GameMap,
) -> u32 {
    let (start_gold, passive_gold) = match map {
        GameMap::SummonersRift => (
            500_u32,
            game_time_sec.saturating_sub(110).saturating_mul(204) / 100,
        ),
        GameMap::HowlingAbyss => (
            1400_u32,
            game_time_sec.saturating_sub(60).saturating_mul(550) / 100,
        ),
    };
    let cs_gold = u32::from(player.creep_score).saturating_mul(20);
    let kill_gold = u32::from(player.kills).saturating_mul(285);
    let assist_gold = u32::from(player.assists).saturating_mul(115);
    let support_income =
        if map == GameMap::SummonersRift && normalize_role(&player.role) == "UTILITY" {
            game_time_sec.min(1200)
        } else {
            0
        };
    let gross = start_gold
        .saturating_add(passive_gold)
        .saturating_add(cs_gold)
        .saturating_add(kill_gold)
        .saturating_add(assist_gold)
        .saturating_add(support_income);
    let net = gross.saturating_mul(90) / 100;
    net.saturating_sub(equipped_gold)
}

#[must_use]
pub fn compute_team_gold(
    in_game: &InGameState,
    db: &PatchDatabase,
    map: GameMap,
) -> TeamGoldSummary {
    let ally_team = resolve_ally_team(&in_game.players);
    let mut allies_equipped_gold = 0_u32;
    let mut enemies_equipped_gold = 0_u32;
    let mut players = Vec::with_capacity(in_game.players.len());

    for player in &in_game.players {
        let is_ally = player.team.eq_ignore_ascii_case(ally_team);
        let equipped_gold = player_equipped_gold(player, db);
        let estimated_unspent_gold = if player.is_local_player {
            in_game.current_gold
        } else {
            estimate_unspent_gold(player, equipped_gold, in_game.game_time_sec, map)
        };
        let unspent_alert = !is_ally && estimated_unspent_gold >= UNSPENT_ALERT_THRESHOLD;

        if is_ally {
            allies_equipped_gold = allies_equipped_gold.saturating_add(equipped_gold);
        } else {
            enemies_equipped_gold = enemies_equipped_gold.saturating_add(equipped_gold);
        }

        players.push(PlayerGoldBreakdown {
            champion: player.champion.clone(),
            team: player.team.clone(),
            role: player.role.clone(),
            is_ally,
            equipped_gold,
            estimated_unspent_gold,
            unspent_alert,
        });
    }

    let diff_i64 = i64::from(allies_equipped_gold) - i64::from(enemies_equipped_gold);
    let team_gold_diff = i32::try_from(diff_i64).unwrap_or(0);
    let lane_diff = find_lane_diff(&in_game.players, &players, map);

    TeamGoldSummary {
        allies_equipped_gold,
        enemies_equipped_gold,
        team_gold_diff,
        lane_diff,
        players,
    }
}

#[must_use]
pub(crate) fn resolve_ally_team(players: &[PlayerSnapshot]) -> &str {
    players
        .iter()
        .find(|p| p.is_local_player)
        .map_or("ORDER", |p| p.team.as_str())
}

#[must_use]
pub(crate) fn normalize_role(role: &str) -> &'static str {
    match role.trim().to_ascii_uppercase().as_str() {
        "TOP" => "TOP",
        "JUNGLE" | "JGL" => "JUNGLE",
        "MID" | "MIDDLE" => "MID",
        "BOTTOM" | "BOT" | "ADC" => "BOTTOM",
        "UTILITY" | "SUPPORT" | "SUP" => "UTILITY",
        _ => "",
    }
}

fn find_lane_diff(
    raw_players: &[PlayerSnapshot],
    breakdowns: &[PlayerGoldBreakdown],
    map: GameMap,
) -> Option<LaneGoldDiff> {
    if map != GameMap::SummonersRift {
        return None;
    }
    let local_idx = raw_players.iter().position(|p| p.is_local_player)?;
    let local = breakdowns.get(local_idx)?;
    let local_role = normalize_role(&local.role);
    if local_role.is_empty() {
        return None;
    }
    let opponent = breakdowns
        .iter()
        .find(|p| !p.is_ally && normalize_role(&p.role) == local_role)?;
    let diff_i64 = i64::from(local.equipped_gold) - i64::from(opponent.equipped_gold);

    Some(LaneGoldDiff {
        local_champion: local.champion.clone(),
        opponent_champion: opponent.champion.clone(),
        role: String::from(local_role),
        local_equipped_gold: local.equipped_gold,
        opponent_equipped_gold: opponent.equipped_gold,
        diff: i32::try_from(diff_i64).unwrap_or(0),
    })
}
