use crate::data::traits::champion_traits;
use crate::data::types::{
    ChampionArchetype, ChampionProfile, DamageProfile, FunctionalTag, GameMap, PatchDatabase,
    normalize_lookup,
};
use crate::engine::gold::{normalize_role, resolve_ally_team};
use crate::engine::threat::{
    EnemyEval, evaluate_player, match_averages, normalize_damage_profile, player_item_stats,
};
use crate::state::{InGameState, PlayerSnapshot};

const CARRY_MIN_THREAT: f32 = 0.45;
const AOE_APPLICATOR_MIN: f32 = 0.6;
const THORNMAIL_LINE: [u32; 2] = [3075, 3076];
const ANTI_HEAL_APPLICATORS: [u32; 2] = [3011, 3165];
const AUTO_ATTACKER_PHYSICAL_MIN: f32 = 0.5;
const AUTO_ATTACKER_SPEED_MIN: f32 = 0.25;

#[derive(Debug, Clone, PartialEq)]
pub struct AllyCarry {
    pub champion: String,
    pub threat_score: f32,
    pub damage_profile: DamageProfile,
    pub is_auto_attacker: bool,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct AllyProfile {
    pub anti_heal_covered: bool,
    pub damage: DamageProfile,
    pub carry: Option<AllyCarry>,
}

struct Ally<'a> {
    player: &'a PlayerSnapshot,
    profile: Option<&'a ChampionProfile>,
    eval: EnemyEval,
}

#[must_use]
pub fn compute_ally_profile(
    in_game: &InGameState,
    db: &PatchDatabase,
    map: GameMap,
) -> AllyProfile {
    let ally_team = resolve_ally_team(&in_game.players);
    let averages = match_averages(&in_game.players, db);
    let allies: Vec<Ally<'_>> = in_game
        .players
        .iter()
        .filter(|p| p.team.eq_ignore_ascii_case(ally_team))
        .map(|player| Ally {
            player,
            profile: db.champion_by_name(&player.champion),
            eval: evaluate_player(player, db, in_game.game_time_sec, map, averages),
        })
        .collect();

    AllyProfile {
        anti_heal_covered: anti_heal_covered(&allies, db),
        damage: team_damage(&allies),
        carry: pick_carry(&allies, db),
    }
}

fn team_damage(allies: &[Ally<'_>]) -> DamageProfile {
    let weighted = allies.iter().fold(
        DamageProfile {
            physical: 0.0,
            magic: 0.0,
            true_dmg: 0.0,
        },
        |acc, ally| {
            let w = ally.eval.raw_weight;
            let dp = ally.eval.summary.damage_profile;
            DamageProfile {
                physical: dp.physical.mul_add(w, acc.physical),
                magic: dp.magic.mul_add(w, acc.magic),
                true_dmg: dp.true_dmg.mul_add(w, acc.true_dmg),
            }
        },
    );
    normalize_damage_profile(weighted)
}

fn anti_heal_covered(allies: &[Ally<'_>], db: &PatchDatabase) -> bool {
    let mut owners = 0_u8;
    for ally in allies.iter().filter(|a| !a.player.is_local_player) {
        if !owns_anti_heal(ally.player, db, |_| true) {
            continue;
        }
        owners = owners.saturating_add(1);
        if is_applicator(ally, db) {
            return true;
        }
    }
    owners >= 2
}

fn owns_anti_heal(
    player: &PlayerSnapshot,
    db: &PatchDatabase,
    filter: impl Fn(u32) -> bool,
) -> bool {
    player.items.iter().any(|snap| {
        filter(snap.id)
            && db
                .item(snap.id)
                .is_some_and(|entry| entry.tags.contains(&FunctionalTag::AntiHeal))
    })
}

fn is_applicator(ally: &Ally<'_>, db: &PatchDatabase) -> bool {
    if !owns_anti_heal(ally.player, db, |id| !THORNMAIL_LINE.contains(&id)) {
        return false;
    }
    let key = normalize_lookup(
        ally.profile
            .map_or(ally.player.champion.as_str(), |p| p.key.as_str()),
    );
    normalize_role(&ally.player.role) == "UTILITY"
        || champion_traits(&key).aoe >= AOE_APPLICATOR_MIN
        || ally
            .player
            .items
            .iter()
            .any(|snap| ANTI_HEAL_APPLICATORS.contains(&snap.id))
}

fn pick_carry(allies: &[Ally<'_>], db: &PatchDatabase) -> Option<AllyCarry> {
    let best = allies
        .iter()
        .filter(|a| !a.player.is_local_player)
        .filter(|a| normalize_role(&a.player.role) != "UTILITY")
        .filter(|a| {
            a.profile
                .and_then(|p| p.archetypes.first())
                .is_none_or(|first| *first != ChampionArchetype::Tank)
        })
        .max_by(|a, b| {
            a.eval
                .summary
                .threat_score
                .total_cmp(&b.eval.summary.threat_score)
        })?;
    let threat_score = best.eval.summary.threat_score;
    if threat_score < CARRY_MIN_THREAT {
        return None;
    }
    let damage_profile = best.eval.summary.damage_profile;
    let is_marksman = best
        .profile
        .is_some_and(|p| p.archetypes.contains(&ChampionArchetype::Marksman));
    let is_auto_attacker = is_marksman
        || (damage_profile.physical >= AUTO_ATTACKER_PHYSICAL_MIN
            && player_item_stats(best.player, db).attack_speed >= AUTO_ATTACKER_SPEED_MIN);
    Some(AllyCarry {
        champion: best.player.champion.clone(),
        threat_score,
        damage_profile,
        is_auto_attacker,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::builtin::builtin_fallback_db;
    use crate::state::{ItemSnapshot, MatchEventsSummary};

    fn player(champion: &str, role: &str, kda: (u16, u16), items: &[u32]) -> PlayerSnapshot {
        PlayerSnapshot {
            champion: String::from(champion),
            team: String::from("ORDER"),
            role: String::from(role),
            level: 12,
            kills: kda.0,
            deaths: kda.1,
            assists: 0,
            creep_score: 0,
            summoners: [String::new(), String::new()],
            items: items
                .iter()
                .map(|&id| ItemSnapshot {
                    id,
                    name: String::new(),
                    total_gold: 0,
                })
                .collect(),
            equipped_gold: 0,
            is_local_player: false,
            keystone_rune: None,
            secondary_rune_tree: None,
            is_dead: false,
            respawn_timer_sec: 0,
        }
    }

    fn state(players: Vec<PlayerSnapshot>) -> InGameState {
        InGameState {
            rune_perk_ids: Vec::new(),
            game_time_sec: 1200,
            active_champion: String::from("Ahri"),
            current_gold: 0,
            free_item_slots: 0,
            at_fountain: false,
            in_combat: false,
            is_dead: false,
            team_gold_diff: 0,
            players,
            objectives: Vec::new(),
            events_summary: MatchEventsSummary::default(),
            aram_modifiers: None,
            mayhem: None,
            champion_stats: None,
            skill_ranks: None,
            active_timers: Vec::new(),
            spike_alerts: Vec::new(),
            timeline: Vec::new(),
        }
    }

    fn local(items: &[u32]) -> PlayerSnapshot {
        PlayerSnapshot {
            is_local_player: true,
            ..player("Ahri", "MIDDLE", (2, 2), items)
        }
    }

    fn profile(players: Vec<PlayerSnapshot>) -> AllyProfile {
        compute_ally_profile(
            &state(players),
            &builtin_fallback_db(),
            GameMap::SummonersRift,
        )
    }

    #[test]
    fn anti_heal_needs_two_owners_or_one_support() {
        let one = profile(vec![local(&[]), player("Zed", "JUNGLE", (2, 2), &[3123])]);
        assert!(!one.anti_heal_covered);

        let two = profile(vec![
            local(&[]),
            player("Zed", "JUNGLE", (2, 2), &[3123]),
            player("Jinx", "BOTTOM", (2, 2), &[3123]),
        ]);
        assert!(two.anti_heal_covered);

        let support = profile(vec![
            local(&[]),
            player("Soraka", "UTILITY", (0, 2), &[3123]),
        ]);
        assert!(support.anti_heal_covered);
    }

    #[test]
    fn anti_heal_ignores_local_player_and_lone_thornmail() {
        let own = profile(vec![
            local(&[3123]),
            player("Zed", "JUNGLE", (2, 2), &[3123]),
        ]);
        assert!(!own.anti_heal_covered);

        let thorn = profile(vec![
            local(&[]),
            player("Soraka", "UTILITY", (0, 2), &[3075]),
        ]);
        assert!(!thorn.anti_heal_covered);

        let two_thorns = profile(vec![
            local(&[]),
            player("Zed", "JUNGLE", (2, 2), &[3075]),
            player("Jinx", "BOTTOM", (2, 2), &[3076]),
        ]);
        assert!(two_thorns.anti_heal_covered);
    }

    #[test]
    fn carry_is_fed_non_local_non_support_ally() {
        let result = profile(vec![
            local(&[3031, 3031, 3031]),
            player("Soraka", "UTILITY", (12, 0), &[3031, 3031, 3031]),
            player("Jinx", "BOTTOM", (11, 1), &[3031, 3031, 3031]),
            player("Zed", "JUNGLE", (0, 6), &[]),
        ]);
        let carry = result.carry;
        assert_eq!(carry.as_ref().map(|c| c.champion.as_str()), Some("Jinx"));
        assert!(carry.is_some_and(|c| c.is_auto_attacker));
    }

    #[test]
    fn no_carry_when_nobody_is_fed() {
        let result = profile(vec![
            local(&[3031, 3031, 3031]),
            player("Zed", "JUNGLE", (0, 8), &[]),
        ]);
        assert!(result.carry.is_none());
    }

    #[test]
    fn detects_mostly_physical_team() {
        let result = profile(vec![
            local(&[3031]),
            player("Jinx", "BOTTOM", (3, 1), &[3031]),
            player("Zed", "JUNGLE", (3, 1), &[3031]),
            player("Yasuo", "MIDDLE", (3, 1), &[3031]),
            player("Aatrox", "TOP", (3, 1), &[3031]),
        ]);
        assert!(result.damage.physical >= 0.85, "{:?}", result.damage);
    }
}
