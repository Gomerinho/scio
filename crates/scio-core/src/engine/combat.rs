use crate::data::types::{
    ChampionArchetype, ChampionBaseStats, DamageProfile, ItemEntry, NormalizedStats, PatchDatabase,
};
use crate::engine::components::consume_recipe_owned;
use crate::engine::threat::{EnemyThreatProfile, player_damage_profile, player_item_stats};
use crate::state::{ChampionStatsSnapshot, InGameState, PlayerSnapshot};

const SPELL_CYCLE_SEC: f32 = 3.0;
const HASTE_UPTAKE: f32 = 0.5;
const TRUE_DPS: f32 = 40.0;
const MAX_ATTACK_SPEED: f32 = 2.5;
const TANK_ITEM_HP: f32 = 800.0;
const TANK_ITEM_RESISTS: f32 = 90.0;
const BURN_SHARE_PER_SEC: f32 = 0.015;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CombatGain {
    pub dps: f32,
    pub dps_vs_tanks: Option<f32>,
    pub dps_vs_carries: Option<f32>,
    pub ehp: f32,
}

#[derive(Debug, Clone, Copy)]
struct Passive {
    all: f32,
    magic: f32,
    true_dmg: f32,
    spells: f32,
    ap_total: f32,
    armor_shred: f32,
    mr_shred: f32,
    crit_damage: f32,
    on_hit_physical: f32,
    on_hit_physical_target_hp: f32,
    on_hit_magic: f32,
    on_hit_magic_ap: f32,
    burn: f32,
}

impl Default for Passive {
    fn default() -> Self {
        Self {
            all: 1.0,
            magic: 1.0,
            true_dmg: 1.0,
            spells: 1.0,
            ap_total: 1.0,
            armor_shred: 1.0,
            mr_shred: 1.0,
            crit_damage: 0.0,
            on_hit_physical: 0.0,
            on_hit_physical_target_hp: 0.0,
            on_hit_magic: 0.0,
            on_hit_magic_ap: 0.0,
            burn: 0.0,
        }
    }
}

impl Passive {
    fn merge(self, other: Self) -> Self {
        Self {
            all: self.all * other.all,
            magic: self.magic * other.magic,
            true_dmg: self.true_dmg * other.true_dmg,
            spells: self.spells * other.spells,
            ap_total: self.ap_total * other.ap_total,
            armor_shred: self.armor_shred * other.armor_shred,
            mr_shred: self.mr_shred * other.mr_shred,
            crit_damage: self.crit_damage + other.crit_damage,
            on_hit_physical: self.on_hit_physical + other.on_hit_physical,
            on_hit_physical_target_hp: self.on_hit_physical_target_hp
                + other.on_hit_physical_target_hp,
            on_hit_magic: self.on_hit_magic + other.on_hit_magic,
            on_hit_magic_ap: self.on_hit_magic_ap + other.on_hit_magic_ap,
            burn: self.burn + other.burn,
        }
    }
}

fn passive(id: u32) -> Passive {
    match id {
        3089 => Passive {
            ap_total: 1.30,
            ..Passive::default()
        },
        4645 => Passive {
            magic: 1.07,
            true_dmg: 1.07,
            ..Passive::default()
        },
        6676 => Passive {
            all: 1.05,
            ..Passive::default()
        },
        4633 => Passive {
            all: 1.06,
            ..Passive::default()
        },
        3071 => Passive {
            armor_shred: 0.76,
            ..Passive::default()
        },
        8010 => Passive {
            mr_shred: 0.78,
            ..Passive::default()
        },
        8020 => Passive {
            magic: 1.12,
            ..Passive::default()
        },
        3031 => Passive {
            crit_damage: 0.30,
            ..Passive::default()
        },
        6653 => Passive {
            magic: 1.06,
            burn: BURN_SHARE_PER_SEC,
            ..Passive::default()
        },
        3161 => Passive {
            spells: 1.10,
            ..Passive::default()
        },
        _ => on_hit_passive(id),
    }
}

fn on_hit_passive(id: u32) -> Passive {
    match id {
        3153 => Passive {
            on_hit_physical_target_hp: 0.035,
            ..Passive::default()
        },
        3115 => Passive {
            on_hit_magic: 15.0,
            on_hit_magic_ap: 0.15,
            ..Passive::default()
        },
        3124 | 3302 => Passive {
            on_hit_magic: 30.0,
            ..Passive::default()
        },
        3091 => Passive {
            on_hit_magic: 45.0,
            ..Passive::default()
        },
        6672 => Passive {
            on_hit_physical: 45.0,
            ..Passive::default()
        },
        _ => Passive::default(),
    }
}

fn passives_of(ids: &[u32]) -> Passive {
    ids.iter()
        .fold(Passive::default(), |acc, &id| acc.merge(passive(id)))
}

#[derive(Debug, Clone, Copy)]
struct Build {
    stats: ChampionStatsSnapshot,
    passive: Passive,
}

#[derive(Debug, Clone, Copy)]
struct Target {
    hp: f32,
    armor: f32,
    mr: f32,
    is_tank: bool,
}

#[derive(Debug, Clone, Copy)]
struct Shares {
    auto_uptake: f32,
    auto_physical: f32,
    spell_physical: f32,
    magic: f32,
    true_dmg: f32,
}

#[derive(Debug, Clone)]
pub struct CombatModel {
    snapshot: ChampionStatsSnapshot,
    owned: Vec<u32>,
    level: f32,
    base_attack_speed: f32,
    shares: Shares,
    incoming: DamageProfile,
    targets: Vec<Target>,
}

fn stat_at_level(base: f32, per_level: f32, level: f32) -> f32 {
    let steps = level - 1.0;
    (per_level * steps).mul_add(0.0175_f32.mul_add(steps, 0.7025), base)
}

const fn auto_share(archetype: Option<ChampionArchetype>) -> f32 {
    match archetype {
        Some(ChampionArchetype::Marksman) => 0.85,
        Some(ChampionArchetype::Fighter | ChampionArchetype::Tank) => 0.5,
        Some(ChampionArchetype::Assassin) => 0.3,
        Some(ChampionArchetype::Mage | ChampionArchetype::Support) => 0.1,
        None => 0.4,
    }
}

fn effective_auto_share(
    archetype: Option<ChampionArchetype>,
    snapshot: &ChampionStatsSnapshot,
    damage: &DamageProfile,
) -> f32 {
    let base = auto_share(archetype);
    if damage.physical >= 0.50 && (snapshot.crit_chance >= 0.50 || snapshot.attack_speed >= 1.45) {
        base.max(0.75)
    } else {
        base
    }
}

fn build_target(enemy: &PlayerSnapshot, db: &PatchDatabase) -> Target {
    let profile = db.champion_by_name(&enemy.champion);
    let base: ChampionBaseStats = profile.map_or_else(ChampionBaseStats::default, |p| p.base_stats);
    let level = f32::from(enemy.level.max(1));
    let items = player_item_stats(enemy, db);
    let is_tank = profile.is_some_and(|p| p.archetypes.contains(&ChampionArchetype::Tank))
        || items.hp >= TANK_ITEM_HP
        || items.armor + items.mr >= TANK_ITEM_RESISTS;
    Target {
        hp: stat_at_level(base.hp, base.hp_per_level, level) + items.hp,
        armor: stat_at_level(base.armor, base.armor_per_level, level) + items.armor,
        mr: stat_at_level(base.mr, base.mr_per_level, level) + items.mr,
        is_tank,
    }
}

fn mean(values: impl Iterator<Item = f32>) -> Option<f32> {
    let (sum, count) = values.fold((0.0_f32, 0.0_f32), |(s, n), v| (s + v, n + 1.0));
    (count > 0.0).then(|| sum / count)
}

fn mitigation(resist: f32, shred: f32, pen_pct: f32, pen_flat: f32) -> f32 {
    let effective = (resist * shred).mul_add(1.0 - pen_pct, -pen_flat).max(0.0);
    100.0 / (100.0 + effective)
}

impl CombatModel {
    #[must_use]
    pub fn new(
        in_game: &InGameState,
        db: &PatchDatabase,
        threat: &EnemyThreatProfile,
    ) -> Option<Self> {
        let snapshot = in_game.champion_stats?;
        let local = in_game.players.iter().find(|p| p.is_local_player)?;
        let targets: Vec<Target> = in_game
            .players
            .iter()
            .filter(|p| !p.team.eq_ignore_ascii_case(&local.team))
            .map(|enemy| build_target(enemy, db))
            .collect();
        if targets.is_empty() {
            return None;
        }
        let profile = db.champion_by_name(&local.champion);
        let damage = player_damage_profile(local, db);
        let auto = effective_auto_share(
            profile.and_then(|p| p.archetypes.first().copied()),
            &snapshot,
            &damage,
        );
        Some(Self {
            snapshot,
            owned: local.items.iter().map(|item| item.id).collect(),
            level: f32::from(local.level.max(1)),
            base_attack_speed: profile.map_or_else(
                || ChampionBaseStats::default().attack_speed,
                |p| p.base_stats.attack_speed,
            ),
            shares: Shares {
                auto_uptake: auto,
                auto_physical: damage.physical * auto,
                spell_physical: damage.physical * (1.0 - auto),
                magic: damage.magic,
                true_dmg: damage.true_dmg,
            },
            incoming: DamageProfile {
                physical: threat.physical_share,
                magic: threat.magic_share,
                true_dmg: threat.true_share,
            },
            targets,
        })
    }

    #[must_use]
    pub fn gain(&self, entry: &ItemEntry, db: &PatchDatabase) -> CombatGain {
        let before = Build {
            stats: self.snapshot,
            passive: passives_of(&self.owned),
        };
        let (kept, consumed_ids) = self.split_owned(entry, db);
        let consumed: Vec<&ItemEntry> = consumed_ids.iter().filter_map(|&id| db.item(id)).collect();
        let mut after_ids = kept;
        after_ids.push(entry.id);
        let after_passive = passives_of(&after_ids);
        let after = Build {
            stats: self.stats_after((entry, &consumed), &before, after_passive),
            passive: after_passive,
        };

        let gains: Vec<(bool, f32)> = self
            .targets
            .iter()
            .map(|target| {
                let now = self.damage_per_second(&before, target).max(f32::EPSILON);
                (
                    target.is_tank,
                    self.damage_per_second(&after, target) / now - 1.0,
                )
            })
            .collect();
        CombatGain {
            dps: mean(gains.iter().map(|&(_, g)| g)).unwrap_or(0.0),
            dps_vs_tanks: mean(gains.iter().filter(|(t, _)| *t).map(|&(_, g)| g)),
            dps_vs_carries: mean(gains.iter().filter(|(t, _)| !*t).map(|&(_, g)| g)),
            ehp: self.effective_hp(&after.stats) / self.effective_hp(&before.stats) - 1.0,
        }
    }

    fn split_owned(&self, entry: &ItemEntry, db: &PatchDatabase) -> (Vec<u32>, Vec<u32>) {
        let mut pool = self.owned.clone();
        let _ = consume_recipe_owned(db, entry.id, &mut pool, 0);
        let mut remaining = pool.clone();
        let mut consumed = Vec::new();
        for &id in &self.owned {
            match remaining.iter().position(|&kept| kept == id) {
                Some(pos) => {
                    let _ = remaining.swap_remove(pos);
                }
                None => consumed.push(id),
            }
        }
        (pool, consumed)
    }

    fn stats_after(
        &self,
        (entry, consumed): (&ItemEntry, &[&ItemEntry]),
        before: &Build,
        after_passive: Passive,
    ) -> ChampionStatsSnapshot {
        let mut stats = before.stats;
        let mut raw_ap = stats.ability_power / before.passive.ap_total;
        let mut apply = |item: &NormalizedStats, gained: bool| {
            let signed = |value: f32| if gained { value } else { -value };
            raw_ap += signed(item.ap);
            stats.attack_damage += signed(item.ad);
            stats.max_health += signed(item.hp);
            stats.armor += signed(item.armor);
            stats.magic_resist += signed(item.mr);
            stats.attack_speed += signed(item.attack_speed * self.base_attack_speed);
            stats.crit_chance += signed(item.crit_chance);
            stats.ability_haste += signed(item.ability_haste);
            stats.lethality += signed(item.lethality);
            stats.magic_pen_flat += signed(item.magic_pen_flat);
        };
        apply(&entry.stats, true);
        for owned in consumed {
            apply(&owned.stats, false);
        }
        for owned in consumed {
            stats.armor_pen_pct = unstack_percent(stats.armor_pen_pct, owned.stats.armor_pen_pct);
            stats.magic_pen_pct = unstack_percent(stats.magic_pen_pct, owned.stats.magic_pen_pct);
        }
        stats.ability_power = raw_ap * after_passive.ap_total;
        stats.crit_damage += after_passive.crit_damage - before.passive.crit_damage;
        stats.armor_pen_pct = stack_percent(stats.armor_pen_pct, entry.stats.armor_pen_pct);
        stats.magic_pen_pct = stack_percent(stats.magic_pen_pct, entry.stats.magic_pen_pct);
        stats
    }

    fn damage_per_second(&self, build: &Build, target: &Target) -> f32 {
        let (s, p) = (&build.stats, &build.passive);
        let haste = 1.0 + HASTE_UPTAKE * s.ability_haste / 100.0;
        let attack_speed = s.attack_speed.min(MAX_ATTACK_SPEED);
        let crit = s.crit_chance.min(1.0);
        let auto = s.attack_damage * attack_speed * crit.mul_add(s.crit_damage - 1.0, 1.0);
        let spell_physical = (s.attack_damage + 4.0_f32.mul_add(self.level, 60.0)) * haste
            / SPELL_CYCLE_SEC
            * p.spells;
        let spell_magic = (s.ability_power + 14.0_f32.mul_add(self.level, 100.0)) * haste
            / SPELL_CYCLE_SEC
            * p.spells;
        let hits = attack_speed * self.shares.auto_uptake;
        let on_hit_physical = hits
            * p.on_hit_physical_target_hp
                .mul_add(target.hp, p.on_hit_physical);
        let on_hit_magic = hits * p.on_hit_magic_ap.mul_add(s.ability_power, p.on_hit_magic);
        let burn = p.burn * target.hp;

        let physical = self
            .shares
            .spell_physical
            .mul_add(spell_physical, self.shares.auto_physical * auto)
            + on_hit_physical;
        let magic = self.shares.magic.mul_add(spell_magic, on_hit_magic) + burn;
        let physical_taken =
            physical * mitigation(target.armor, p.armor_shred, s.armor_pen_pct, s.lethality);
        let magic_taken =
            magic * p.magic * mitigation(target.mr, p.mr_shred, s.magic_pen_pct, s.magic_pen_flat);
        let true_taken = self.shares.true_dmg * TRUE_DPS * p.true_dmg;
        (physical_taken + magic_taken + true_taken) * p.all
    }

    fn effective_hp(&self, stats: &ChampionStatsSnapshot) -> f32 {
        let taken = self.incoming.physical * 100.0 / (100.0 + stats.armor)
            + self.incoming.magic * 100.0 / (100.0 + stats.magic_resist)
            + self.incoming.true_dmg;
        stats.max_health / taken.max(f32::EPSILON)
    }
}

fn stack_percent(current: f32, added: f32) -> f32 {
    (1.0 - current).mul_add(-(1.0 - added), 1.0)
}

fn unstack_percent(current: f32, removed: f32) -> f32 {
    (1.0 - (1.0 - current) / (1.0 - removed).max(f32::EPSILON)).max(0.0)
}

fn rounded_percent(gain: f32) -> Option<f32> {
    let percent = (gain * 100.0).round();
    (percent >= 1.0).then_some(percent)
}

fn best_of<'a>(
    items: &[(&'a str, &CombatGain)],
    pick: impl Fn(&CombatGain) -> Option<f32>,
) -> Option<(&'a str, f32)> {
    items
        .iter()
        .filter_map(|&(name, gain)| pick(gain).map(|value| (name, value)))
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .and_then(|(name, value)| rounded_percent(value).map(|percent| (name, percent)))
}

#[must_use]
pub fn combat_summary<'a>(
    items: impl Iterator<Item = (&'a str, &'a CombatGain)>,
    durable: bool,
) -> Option<String> {
    let items: Vec<(&str, &CombatGain)> = items.collect();
    if durable {
        return best_of(&items, |g| Some(g.ehp))
            .map(|(name, percent)| format!("{name} +{percent:.0}\u{202f}% EHP"));
    }
    let tanks = best_of(&items, |g| g.dps_vs_tanks);
    let carries = best_of(&items, |g| g.dps_vs_carries);
    match (tanks, carries) {
        (Some((tank, t)), Some((carry, c))) if tank == carry => Some(format!(
            "{tank} +{t:.0}\u{202f}% DPS vs tanks, +{c:.0}\u{202f}% vs carrys"
        )),
        (Some((tank, t)), Some((carry, c))) => Some(format!(
            "{tank} +{t:.0}\u{202f}% DPS vs tanks · {carry} +{c:.0}\u{202f}% vs carrys"
        )),
        (Some((tank, t)), None) => Some(format!("{tank} +{t:.0}\u{202f}% DPS vs tanks")),
        (None, Some((carry, c))) => Some(format!("{carry} +{c:.0}\u{202f}% DPS vs carrys")),
        (None, None) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::builtin::builtin_fallback_db;
    use crate::state::{ItemSnapshot, MatchEventsSummary};

    const BASE_ITEM: u32 = 3135;

    fn custom_item(db: &mut PatchDatabase, id: u32, stats: NormalizedStats, from: Vec<u32>) {
        let mut entry = db.items.get(&BASE_ITEM).cloned().unwrap_or_else(blank_item);
        entry.id = id;
        entry.stats = stats;
        entry.from = from;
        let _ = db.items.insert(id, entry);
    }

    fn blank_item() -> ItemEntry {
        ItemEntry {
            id: 0,
            name: String::new(),
            tier: crate::data::types::ItemTier::Legendary,
            gold: crate::data::types::ItemGold::default(),
            maps: crate::data::types::MapMask::default(),
            from: Vec::new(),
            into: Vec::new(),
            stats: NormalizedStats::default(),
            exclusivity: Vec::new(),
            tags: Vec::new(),
            passive_summary: String::new(),
            component_spike_score: 0.0,
            sheet: crate::data::types::ItemSheet::default(),
        }
    }

    fn named(db: &mut PatchDatabase, id: u32, name: &str, stats: NormalizedStats) {
        custom_item(db, id, stats, Vec::new());
        if let Some(entry) = db.items.get_mut(&id) {
            entry.name = String::from(name);
        }
    }

    fn player(champion: &str, team: &str, local: bool, items: &[u32]) -> PlayerSnapshot {
        PlayerSnapshot {
            champion: String::from(champion),
            team: String::from(team),
            role: String::from("MIDDLE"),
            level: 11,
            kills: 0,
            deaths: 0,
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
            is_local_player: local,
            keystone_rune: None,
            secondary_rune_tree: None,
            is_dead: false,
            respawn_timer_sec: 0,
        }
    }

    fn snapshot() -> ChampionStatsSnapshot {
        ChampionStatsSnapshot {
            attack_damage: 100.0,
            ability_power: 100.0,
            attack_speed: 1.0,
            crit_chance: 0.0,
            crit_damage: 1.75,
            ability_haste: 0.0,
            max_health: 2000.0,
            armor: 100.0,
            magic_resist: 100.0,
            lethality: 0.0,
            armor_pen_pct: 0.0,
            magic_pen_flat: 0.0,
            magic_pen_pct: 0.0,
        }
    }

    fn game(
        local: (&str, &[u32]),
        stats: Option<ChampionStatsSnapshot>,
        enemies: &[(&str, &[u32])],
    ) -> InGameState {
        let mut players = vec![player(local.0, "ORDER", true, local.1)];
        players.extend(
            enemies
                .iter()
                .map(|&(champion, items)| player(champion, "CHAOS", false, items)),
        );
        InGameState {
            rune_perk_ids: Vec::new(),
            game_time_sec: 900,
            active_champion: String::from(local.0),
            current_gold: 0,
            free_item_slots: 3,
            at_fountain: false,
            in_combat: false,
            is_dead: false,
            team_gold_diff: 0,
            players,
            objectives: Vec::new(),
            events_summary: MatchEventsSummary::default(),
            aram_modifiers: None,
            mayhem: None,
            skill_ranks: None,
            active_timers: Vec::new(),
            spike_alerts: Vec::new(),
            timeline: Vec::new(),
            champion_stats: stats,
        }
    }

    fn threat(physical: f32, magic: f32) -> EnemyThreatProfile {
        EnemyThreatProfile {
            physical_share: physical,
            magic_share: magic,
            true_share: 0.0,
            ..EnemyThreatProfile::default()
        }
    }

    fn entry(db: &PatchDatabase, id: u32) -> ItemEntry {
        db.item(id).cloned().unwrap_or_else(blank_item)
    }

    fn near(actual: f32, expected: f32) {
        assert!(
            (actual - expected).abs() < 1e-3,
            "attendu {expected}, obtenu {actual}"
        );
    }

    fn db_with_items() -> PatchDatabase {
        let mut db = builtin_fallback_db();
        named(
            &mut db,
            9001,
            "Armure",
            NormalizedStats {
                armor: 50.0,
                ..NormalizedStats::default()
            },
        );
        named(
            &mut db,
            9002,
            "Vie",
            NormalizedStats {
                hp: 200.0,
                ..NormalizedStats::default()
            },
        );
        named(
            &mut db,
            9100,
            "Mur",
            NormalizedStats {
                hp: 1000.0,
                armor: 100.0,
                mr: 120.0,
                ..NormalizedStats::default()
            },
        );
        db
    }

    fn model(
        db: &PatchDatabase,
        local: (&str, &[u32]),
        stats: ChampionStatsSnapshot,
        enemies: &[(&str, &[u32])],
        threat: &EnemyThreatProfile,
    ) -> Option<CombatModel> {
        CombatModel::new(&game(local, Some(stats), enemies), db, threat)
    }

    #[test]
    fn ehp_gain_matches_hand_computation_for_armor_and_hp() {
        let db = db_with_items();
        let combat = model(
            &db,
            ("Jinx", &[]),
            snapshot(),
            &[("Zed", &[])],
            &threat(1.0, 0.0),
        );
        let armor = combat.as_ref().map(|c| c.gain(&entry(&db, 9001), &db).ehp);
        let health = combat.as_ref().map(|c| c.gain(&entry(&db, 9002), &db).ehp);
        near(armor.unwrap_or(f32::NAN), 0.25);
        near(health.unwrap_or(f32::NAN), 0.10);
    }

    #[test]
    fn armor_beats_health_against_full_ad_team_when_health_is_high() {
        let db = db_with_items();
        let stats = ChampionStatsSnapshot {
            max_health: 3000.0,
            ..snapshot()
        };
        let combat = model(
            &db,
            ("Jinx", &[]),
            stats,
            &[("Zed", &[])],
            &threat(1.0, 0.0),
        );
        let armor = combat.as_ref().map(|c| c.gain(&entry(&db, 9001), &db).ehp);
        let health = combat.as_ref().map(|c| c.gain(&entry(&db, 9002), &db).ehp);
        assert!(armor > health);
    }

    fn dominik_and_collector(db: &mut PatchDatabase) {
        named(
            db,
            3036,
            "Dominik",
            NormalizedStats {
                ad: 45.0,
                crit_chance: 0.25,
                armor_pen_pct: 0.35,
                ..NormalizedStats::default()
            },
        );
        named(
            db,
            6676,
            "Collectionneur",
            NormalizedStats {
                ad: 60.0,
                crit_chance: 0.25,
                lethality: 12.0,
                ..NormalizedStats::default()
            },
        );
    }

    #[test]
    fn dominik_wins_on_tanks_and_collector_on_squishies() {
        let mut db = db_with_items();
        dominik_and_collector(&mut db);
        let wall: &[u32] = &[9100, 9100];
        let combat = model(
            &db,
            ("Jinx", &[]),
            snapshot(),
            &[("Zed", wall), ("Soraka", &[])],
            &threat(0.5, 0.5),
        );
        let dominik = combat.as_ref().map(|c| c.gain(&entry(&db, 3036), &db));
        let collector = combat.as_ref().map(|c| c.gain(&entry(&db, 6676), &db));
        let tanks = |g: Option<CombatGain>| g.and_then(|g| g.dps_vs_tanks);
        let carries = |g: Option<CombatGain>| g.and_then(|g| g.dps_vs_carries);
        assert!(tanks(dominik) > tanks(collector));
        assert!(carries(collector) > carries(dominik));
    }

    #[test]
    fn void_staff_beats_shadowflame_on_high_mr_and_the_reverse_on_low_mr() {
        let mut db = db_with_items();
        named(
            &mut db,
            3135,
            "Bâton du vide",
            NormalizedStats {
                ap: 95.0,
                magic_pen_pct: 0.40,
                ..NormalizedStats::default()
            },
        );
        named(
            &mut db,
            4645,
            "Flamme-ombre",
            NormalizedStats {
                ap: 110.0,
                magic_pen_flat: 15.0,
                ..NormalizedStats::default()
            },
        );
        let wall: &[u32] = &[9100, 9100];
        let dps = |enemy: &[(&str, &[u32])]| {
            let combat = model(&db, ("Ahri", &[]), snapshot(), enemy, &threat(0.5, 0.5));
            let void = combat.as_ref().map(|c| c.gain(&entry(&db, 3135), &db).dps);
            let flame = combat.as_ref().map(|c| c.gain(&entry(&db, 4645), &db).dps);
            (void, flame)
        };
        let (void_high, flame_high) = dps(&[("Ornn", wall)]);
        assert!(void_high > flame_high);
        let (void_low, flame_low) = dps(&[("Soraka", &[])]);
        assert!(flame_low > void_low);
    }

    #[test]
    fn rabadon_amplifies_ap_items_bought_after_it() {
        let mut db = db_with_items();
        named(
            &mut db,
            3089,
            "Rabadon",
            NormalizedStats {
                ap: 130.0,
                ..NormalizedStats::default()
            },
        );
        named(
            &mut db,
            9003,
            "AP",
            NormalizedStats {
                ap: 100.0,
                ..NormalizedStats::default()
            },
        );
        let gain = |owned: &[u32], id: u32| {
            model(
                &db,
                ("Ahri", owned),
                snapshot(),
                &[("Soraka", &[])],
                &threat(0.5, 0.5),
            )
            .map(|c| c.gain(&entry(&db, id), &db).dps)
        };
        assert!(gain(&[3089], 9003) > gain(&[], 9003));
        assert!(gain(&[], 3089) > gain(&[], 9003));
    }

    #[test]
    fn owned_component_reduces_the_gain_of_its_legendary() {
        let mut db = db_with_items();
        named(
            &mut db,
            9200,
            "Composant",
            NormalizedStats {
                ap: 40.0,
                ..NormalizedStats::default()
            },
        );
        custom_item(
            &mut db,
            9201,
            NormalizedStats {
                ap: 100.0,
                ..NormalizedStats::default()
            },
            vec![9200],
        );
        let gain = |owned: &[u32]| {
            model(
                &db,
                ("Ahri", owned),
                snapshot(),
                &[("Soraka", &[])],
                &threat(0.5, 0.5),
            )
            .map(|c| c.gain(&entry(&db, 9201), &db).dps)
        };
        assert!(gain(&[9200]) < gain(&[]));
    }

    #[test]
    fn consumed_penetration_component_does_not_stack_with_its_upgrade() {
        let mut db = db_with_items();
        let pen = |armor_pen_pct: f32| NormalizedStats {
            armor_pen_pct,
            ..NormalizedStats::default()
        };
        custom_item(&mut db, 9300, pen(0.18), Vec::new());
        custom_item(&mut db, 9301, pen(0.35), vec![9300]);
        let gain = |owned: &[u32], armor_pen_pct: f32, id: u32| {
            model(
                &db,
                ("Jinx", owned),
                ChampionStatsSnapshot {
                    armor_pen_pct,
                    ..snapshot()
                },
                &[("Aatrox", &[9100])],
                &threat(0.5, 0.5),
            )
            .map_or(f32::NAN, |c| c.gain(&entry(&db, id), &db).dps)
        };
        let component = gain(&[], 0.0, 9300);
        let direct = gain(&[], 0.0, 9301);
        let expected = (1.0 + direct) / (1.0 + component) - 1.0;
        assert!((gain(&[9300], 0.18, 9301) - expected).abs() < 0.01);
    }

    #[test]
    fn model_requires_stats_local_player_and_enemies() {
        let db = db_with_items();
        let profile = EnemyThreatProfile::default();
        let enemies: &[(&str, &[u32])] = &[("Zed", &[])];
        assert!(CombatModel::new(&game(("Jinx", &[]), None, enemies), &db, &profile).is_none());
        assert!(
            CombatModel::new(&game(("Jinx", &[]), Some(snapshot()), &[]), &db, &profile).is_none()
        );
    }

    #[test]
    fn summary_formats_groups_and_drops_sub_percent_gains() {
        let gain = |tanks: Option<f32>, carries: Option<f32>, ehp: f32| CombatGain {
            dps: 0.1,
            dps_vs_tanks: tanks,
            dps_vs_carries: carries,
            ehp,
        };
        let void = gain(Some(0.19), Some(0.12), 0.0);
        let flame = gain(Some(0.05), Some(0.11), 0.0);
        let thorn = gain(None, None, 0.22);
        let both = [("Bâton du vide", &void)];
        assert_eq!(
            combat_summary(both.into_iter(), false).as_deref(),
            Some("Bâton du vide +19\u{202f}% DPS vs tanks, +12\u{202f}% vs carrys")
        );
        let split = [
            ("Bâton du vide", &void),
            ("Flamme-ombre", &gain(None, Some(0.2), 0.0)),
        ];
        assert_eq!(
            combat_summary(split.into_iter(), false).as_deref(),
            Some("Bâton du vide +19\u{202f}% DPS vs tanks · Flamme-ombre +20\u{202f}% vs carrys")
        );
        let only_carry = [
            ("Flamme-ombre", &flame),
            ("Mou", &gain(None, Some(0.004), 0.0)),
        ];
        assert_eq!(
            combat_summary(only_carry.into_iter(), false).as_deref(),
            Some("Flamme-ombre +5\u{202f}% DPS vs tanks, +11\u{202f}% vs carrys")
        );
        let weak = [("Mou", &gain(Some(0.004), Some(0.002), 0.0))];
        assert_eq!(combat_summary(weak.into_iter(), false), None);
        let durable = [("Cotte épineuse", &thorn)];
        assert_eq!(
            combat_summary(durable.into_iter(), true).as_deref(),
            Some("Cotte épineuse +22\u{202f}% EHP")
        );
    }

    #[test]
    fn crit_assassin_gets_auto_attacker_share_for_on_hit_items() {
        let mut db = db_with_items();
        named(
            &mut db,
            3091,
            "Au bout du rouleau",
            NormalizedStats {
                attack_speed: 0.50,
                mr: 45.0,
                ..NormalizedStats::default()
            },
        );
        let base_stats = ChampionStatsSnapshot {
            attack_damage: 250.0,
            ability_power: 0.0,
            attack_speed: 1.0,
            crit_chance: 0.0,
            ..snapshot()
        };
        let crit_stats = ChampionStatsSnapshot {
            crit_chance: 0.5,
            ..base_stats
        };
        let eval = |stats| {
            model(
                &db,
                ("Zed", &[]),
                stats,
                &[("Soraka", &[])],
                &threat(0.5, 0.5),
            )
            .map(|c| c.gain(&entry(&db, 3091), &db).dps)
        };
        assert!(eval(crit_stats) > eval(base_stats));
    }
}
