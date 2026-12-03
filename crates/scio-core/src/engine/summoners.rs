use serde::{Deserialize, Serialize};

use crate::data::types::{GameMap, normalize_lookup};
use crate::engine::gold::resolve_ally_team;
use crate::state::{InGameState, PlayerSnapshot};

const LUCIDITY_BOOTS_IDS: [u32; 2] = [3158, 3171];
const LUCIDITY_SUMMONER_HASTE: u16 = 10;
const COSMIC_INSIGHT_HASTE: u16 = 18;
const ARAM_DEFAULT_SUMMONER_HASTE: u16 = 70;
const UNLEASHED_TP_TIME_SEC: u32 = 600;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SummonerSpellCooldown {
    pub name: String,
    pub base_cooldown_sec: u32,
    pub real_cooldown_sec: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EnemySummonerCooldowns {
    pub champion: String,
    pub role: String,
    pub has_lucidity_boots: bool,
    pub has_cosmic_insight: bool,
    pub aram_haste: u16,
    pub total_summoner_haste: u16,
    pub spells: [SummonerSpellCooldown; 2],
}

#[must_use]
pub fn compute_enemy_summoners(in_game: &InGameState, map: GameMap) -> Vec<EnemySummonerCooldowns> {
    let ally_team = resolve_ally_team(&in_game.players);
    let aram_haste = match (&in_game.aram_modifiers, map) {
        (Some(mods), _) => mods.summoner_haste,
        (None, GameMap::HowlingAbyss) => ARAM_DEFAULT_SUMMONER_HASTE,
        (None, GameMap::SummonersRift) => 0,
    };

    in_game
        .players
        .iter()
        .filter(|player| !player.team.eq_ignore_ascii_case(ally_team))
        .map(|enemy| compute_player_summoners(enemy, in_game.game_time_sec, aram_haste))
        .collect()
}

fn compute_player_summoners(
    player: &PlayerSnapshot,
    game_time_sec: u32,
    aram_haste: u16,
) -> EnemySummonerCooldowns {
    let has_lucidity_boots = player
        .items
        .iter()
        .any(|item| LUCIDITY_BOOTS_IDS.contains(&item.id));
    let has_cosmic_insight = detects_cosmic_insight(player);
    let total_summoner_haste = aram_haste
        .saturating_add(if has_lucidity_boots {
            LUCIDITY_SUMMONER_HASTE
        } else {
            0
        })
        .saturating_add(if has_cosmic_insight {
            COSMIC_INSIGHT_HASTE
        } else {
            0
        });

    let spell_one = build_spell_cd(&player.summoners[0], game_time_sec, total_summoner_haste);
    let spell_two = build_spell_cd(&player.summoners[1], game_time_sec, total_summoner_haste);

    EnemySummonerCooldowns {
        champion: player.champion.clone(),
        role: player.role.clone(),
        has_lucidity_boots,
        has_cosmic_insight,
        aram_haste,
        total_summoner_haste,
        spells: [spell_one, spell_two],
    }
}

fn build_spell_cd(name: &str, game_time_sec: u32, summoner_haste: u16) -> SummonerSpellCooldown {
    let base_cooldown_sec = base_cooldown_for_spell(name, game_time_sec);
    let real_cooldown_sec = apply_summoner_haste(base_cooldown_sec, summoner_haste);
    SummonerSpellCooldown {
        name: name.to_owned(),
        base_cooldown_sec,
        real_cooldown_sec,
    }
}

fn detects_cosmic_insight(player: &PlayerSnapshot) -> bool {
    let secondary_is_inspiration = player
        .secondary_rune_tree
        .as_deref()
        .is_some_and(|tree| normalize_lookup(tree).contains("inspiration"));
    let keystone_is_inspiration = player.keystone_rune.as_deref().is_some_and(|keystone| {
        let norm = normalize_lookup(keystone);
        norm.contains("premiercoup")
            || norm.contains("firststrike")
            || norm.contains("optimisationglaciale")
            || norm.contains("glacialaugment")
            || norm.contains("grimoire")
            || norm.contains("spellbook")
    });
    secondary_is_inspiration || keystone_is_inspiration
}

#[must_use]
pub fn base_cooldown_for_spell(name: &str, game_time_sec: u32) -> u32 {
    let norm = normalize_lookup(name);
    if norm.contains("sauteclair") || norm.contains("flash") {
        300
    } else if norm.contains("teleport") {
        if game_time_sec >= UNLEASHED_TP_TIME_SEC {
            240
        } else {
            300
        }
    } else if norm.contains("embrasement")
        || norm.contains("ignite")
        || norm.contains("barriere")
        || norm.contains("barrier")
    {
        180
    } else if norm.contains("chatiment") || norm.contains("smite") {
        90
    } else if norm.contains("marquage")
        || norm.contains("mark")
        || norm.contains("snowball")
        || norm.contains("bouledeneige")
    {
        80
    } else {
        240
    }
}

#[must_use]
pub fn apply_summoner_haste(base_cd_sec: u32, summoner_haste: u16) -> u32 {
    let denom = 100_u32.saturating_add(u32::from(summoner_haste));
    let scaled = base_cd_sec.saturating_mul(100);
    (scaled.saturating_add(denom / 2)) / denom
}

#[cfg(test)]
mod tests {
    use super::{apply_summoner_haste, base_cooldown_for_spell, compute_enemy_summoners};
    use crate::data::types::GameMap;
    use crate::state::{
        AramModifiersSnapshot, InGameState, ItemSnapshot, MatchEventsSummary, PlayerSnapshot,
    };

    fn test_player(
        champion: &str,
        team: &str,
        summoners: [&str; 2],
        items: Vec<ItemSnapshot>,
        is_local: bool,
    ) -> PlayerSnapshot {
        PlayerSnapshot {
            champion: String::from(champion),
            team: String::from(team),
            role: String::from("ARAM"),
            level: 13,
            kills: 5,
            deaths: 2,
            assists: 4,
            creep_score: 30,
            summoners: [String::from(summoners[0]), String::from(summoners[1])],
            items,
            equipped_gold: 900,
            is_local_player: is_local,
            keystone_rune: None,
            secondary_rune_tree: (!is_local).then(|| String::from("Inspiration")),
            is_dead: false,
            respawn_timer_sec: 0,
        }
    }

    #[test]
    fn summoner_cd_combines_lucidity_cosmic_and_aram_haste() {
        assert_eq!(apply_summoner_haste(300, 0), 300);
        assert_eq!(apply_summoner_haste(300, 10), 273);
        assert_eq!(apply_summoner_haste(300, 28), 234);
        assert_eq!(apply_summoner_haste(300, 80), 167);
        assert_eq!(base_cooldown_for_spell("Téléportation", 300), 300);
        assert_eq!(base_cooldown_for_spell("Téléportation", 700), 240);
        assert_eq!(base_cooldown_for_spell("Mark", 120), 80);
        assert_eq!(base_cooldown_for_spell("Boule de neige", 0), 80);

        let lucidity = ItemSnapshot {
            id: 3158,
            name: String::from("Bottes de lucidité"),
            total_gold: 900,
        };
        let game = InGameState {
            rune_perk_ids: Vec::new(),
            game_time_sec: 720,
            active_champion: String::from("Jinx"),
            current_gold: 1000,
            free_item_slots: 3,
            at_fountain: false,
            in_combat: false,
            is_dead: false,
            team_gold_diff: 0,
            players: vec![
                test_player("Jinx", "ORDER", ["Saut éclair", "Fantôme"], vec![], true),
                test_player(
                    "Zed",
                    "CHAOS",
                    ["Saut éclair", "Marquage"],
                    vec![lucidity],
                    false,
                ),
            ],
            objectives: Vec::new(),
            events_summary: MatchEventsSummary::default(),
            aram_modifiers: Some(AramModifiersSnapshot {
                dmg_dealt: 1.0,
                dmg_taken: 1.0,
                healing: 1.0,
                shielding: 1.0,
                ability_haste: 0,
                summoner_haste: 70,
            }),
            mayhem: None,
            skill_ranks: None,
            active_timers: Vec::new(),
            spike_alerts: Vec::new(),
            timeline: Vec::new(),
            champion_stats: None,
        };

        let result = compute_enemy_summoners(&game, GameMap::HowlingAbyss);
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].total_summoner_haste, 98);
        assert!(result[0].has_lucidity_boots && result[0].has_cosmic_insight);
        assert_eq!(result[0].spells[0].real_cooldown_sec, 152);
        assert_eq!(result[0].spells[1].real_cooldown_sec, 40);
    }
}
