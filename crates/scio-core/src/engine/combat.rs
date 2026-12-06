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
    use crate::data::builtin::{builtin_fallback_db, parse_compact_items};
    use crate::data::semantics::ItemSemantics;
    use crate::state::ItemSnapshot;

    const TEST_ITEMS: &str = "\
9001|Armure|L|0|0|*||armor=50
9002|Vie|L|0|0|*||hp=200
9003|AP|L|0|0|*||ap=100
9100|Mur|L|0|0|*||hp=1000,armor=100,mr=120
9200|Composant|L|0|0|*||ap=40
9201|Upgrade|L|0|0|*|9200|ap=100
9300|PenComp|L|0|0|*||apen=0.18
9301|PenUp|L|0|0|*|9300|apen=0.35
3036|Dominik|L|0|0|*||ad=45,crit=0.25,apen=0.35
6676|Collectionneur|L|0|0|*||ad=60,crit=0.25,leth=12
3135|Bâton du vide|L|0|0|*||ap=95,mpen_pct=0.40
4645|Flamme-ombre|L|0|0|*||ap=110,mpen_flat=15
3089|Rabadon|L|0|0|*||ap=130
3091|Au bout du rouleau|L|0|0|*||as=0.50,mr=45";

    fn test_db() -> PatchDatabase {
        let mut db = builtin_fallback_db();
        db.items
            .extend(parse_compact_items(TEST_ITEMS, &ItemSemantics::default()));
        db
    }

    fn snap() -> ChampionStatsSnapshot {
        ChampionStatsSnapshot {
            attack_damage: 100.0,
            ability_power: 100.0,
            attack_speed: 1.0,
            crit_damage: 1.75,
            max_health: 2000.0,
            armor: 100.0,
            magic_resist: 100.0,
            ..ChampionStatsSnapshot::default()
        }
    }

    fn mk_player(ch: &str, team: &str, local: bool, items: &[u32]) -> PlayerSnapshot {
        PlayerSnapshot {
            champion: String::from(ch),
            team: String::from(team),
            role: String::from("MIDDLE"),
            level: 11,
            items: items
                .iter()
                .map(|&id| ItemSnapshot {
                    id,
                    ..ItemSnapshot::default()
                })
                .collect(),
            is_local_player: local,
            ..PlayerSnapshot::default()
        }
    }

    fn mk_game(
        loc: (&str, &[u32]),
        st: Option<ChampionStatsSnapshot>,
        foes: &[(&str, &[u32])],
    ) -> InGameState {
        let mut players = vec![mk_player(loc.0, "ORDER", true, loc.1)];
        players.extend(foes.iter().map(|&(c, i)| mk_player(c, "CHAOS", false, i)));
        InGameState {
            game_time_sec: 900,
            active_champion: String::from(loc.0),
            free_item_slots: 3,
            players,
            champion_stats: st,
            ..InGameState::default()
        }
    }

    fn gain_of(
        db: &PatchDatabase,
        loc: (&str, &[u32]),
        st: ChampionStatsSnapshot,
        foes: &[(&str, &[u32])],
        target: (f32, u32),
    ) -> Option<CombatGain> {
        let th = EnemyThreatProfile {
            physical_share: target.0,
            magic_share: 1.0 - target.0,
            ..EnemyThreatProfile::default()
        };
        let item = db.item(target.1).cloned().unwrap_or_default();
        CombatModel::new(&mk_game(loc, Some(st), foes), db, &th).map(|c| c.gain(&item, db))
    }

    #[test]
    fn ehp_and_prerequisites_match_expected_math() {
        let db = test_db();
        let foes = [("Zed", &[][..])];
        let a = gain_of(&db, ("Jinx", &[]), snap(), &foes, (1.0, 9001)).map_or(f32::NAN, |g| g.ehp);
        let h = gain_of(&db, ("Jinx", &[]), snap(), &foes, (1.0, 9002)).map_or(f32::NAN, |g| g.ehp);
        assert!((a - 0.25).abs() < 1e-3 && (h - 0.10).abs() < 1e-3);
        let hi = ChampionStatsSnapshot {
            max_health: 3000.0,
            ..snap()
        };
        assert!(
            gain_of(&db, ("Jinx", &[]), hi, &foes, (1.0, 9001)).map(|g| g.ehp)
                > gain_of(&db, ("Jinx", &[]), hi, &foes, (1.0, 9002)).map(|g| g.ehp)
        );

        let th = EnemyThreatProfile::default();
        assert!(CombatModel::new(&mk_game(("Jinx", &[]), None, &foes), &db, &th).is_none());
        assert!(CombatModel::new(&mk_game(("Jinx", &[]), Some(snap()), &[]), &db, &th).is_none());
    }

    #[test]
    fn penetration_and_target_profiles_rank_correctly() {
        let db = test_db();
        let wall: &[u32] = &[9100, 9100];
        let mixed = [("Zed", wall), ("Soraka", &[][..])];
        let dom = gain_of(&db, ("Jinx", &[]), snap(), &mixed, (0.5, 3036));
        let col = gain_of(&db, ("Jinx", &[]), snap(), &mixed, (0.5, 6676));
        assert!(dom.and_then(|g| g.dps_vs_tanks) > col.and_then(|g| g.dps_vs_tanks));
        assert!(col.and_then(|g| g.dps_vs_carries) > dom.and_then(|g| g.dps_vs_carries));

        let tank_foe = [("Ornn", wall)];
        let soft_foe = [("Soraka", &[][..])];
        assert!(
            gain_of(&db, ("Ahri", &[]), snap(), &tank_foe, (0.5, 3135)).map(|g| g.dps)
                > gain_of(&db, ("Ahri", &[]), snap(), &tank_foe, (0.5, 4645)).map(|g| g.dps)
        );
        assert!(
            gain_of(&db, ("Ahri", &[]), snap(), &soft_foe, (0.5, 4645)).map(|g| g.dps)
                > gain_of(&db, ("Ahri", &[]), snap(), &soft_foe, (0.5, 3135)).map(|g| g.dps)
        );

        let base = ChampionStatsSnapshot {
            attack_damage: 250.0,
            ability_power: 0.0,
            ..snap()
        };
        let crit = ChampionStatsSnapshot {
            crit_chance: 0.5,
            ..base
        };
        assert!(
            gain_of(&db, ("Zed", &[]), crit, &soft_foe, (0.5, 3091)).map(|g| g.dps)
                > gain_of(&db, ("Zed", &[]), base, &soft_foe, (0.5, 3091)).map(|g| g.dps)
        );
    }

    #[test]
    fn rabadon_components_and_consumed_penetration_scale_accurately() {
        let db = test_db();
        let soft = [("Soraka", &[][..])];
        assert!(
            gain_of(&db, ("Ahri", &[3089]), snap(), &soft, (0.5, 9003)).map(|g| g.dps)
                > gain_of(&db, ("Ahri", &[]), snap(), &soft, (0.5, 9003)).map(|g| g.dps)
        );
        assert!(
            gain_of(&db, ("Ahri", &[]), snap(), &soft, (0.5, 3089)).map(|g| g.dps)
                > gain_of(&db, ("Ahri", &[]), snap(), &soft, (0.5, 9003)).map(|g| g.dps)
        );
        assert!(
            gain_of(&db, ("Ahri", &[9200]), snap(), &soft, (0.5, 9201)).map(|g| g.dps)
                < gain_of(&db, ("Ahri", &[]), snap(), &soft, (0.5, 9201)).map(|g| g.dps)
        );

        let aa = [("Aatrox", &[9100][..])];
        let comp =
            gain_of(&db, ("Jinx", &[]), snap(), &aa, (0.5, 9300)).map_or(f32::NAN, |g| g.dps);
        let dir = gain_of(&db, ("Jinx", &[]), snap(), &aa, (0.5, 9301)).map_or(f32::NAN, |g| g.dps);
        let up = gain_of(
            &db,
            ("Jinx", &[9300]),
            ChampionStatsSnapshot {
                armor_pen_pct: 0.18,
                ..snap()
            },
            &aa,
            (0.5, 9301),
        )
        .map_or(f32::NAN, |g| g.dps);
        assert!((up - ((1.0 + dir) / (1.0 + comp) - 1.0)).abs() < 0.01);
    }

    #[test]
    fn summary_formats_groups_and_drops_sub_percent_gains() {
        let g = |t: Option<f32>, c: Option<f32>, ehp: f32| CombatGain {
            dps: 0.1,
            dps_vs_tanks: t,
            dps_vs_carries: c,
            ehp,
        };
        let (void, flame, thorn) = (
            g(Some(0.19), Some(0.12), 0.0),
            g(Some(0.05), Some(0.11), 0.0),
            g(None, None, 0.22),
        );
        assert_eq!(
            combat_summary([("Bâton du vide", &void)].into_iter(), false).as_deref(),
            Some("Bâton du vide +19\u{202f}% DPS vs tanks, +12\u{202f}% vs carrys")
        );
        assert_eq!(
            combat_summary(
                [
                    ("Bâton du vide", &void),
                    ("Flamme-ombre", &g(None, Some(0.2), 0.0))
                ]
                .into_iter(),
                false
            )
            .as_deref(),
            Some("Bâton du vide +19\u{202f}% DPS vs tanks · Flamme-ombre +20\u{202f}% vs carrys")
        );
        assert_eq!(
            combat_summary(
                [
                    ("Flamme-ombre", &flame),
                    ("Mou", &g(None, Some(0.004), 0.0))
                ]
                .into_iter(),
                false
            )
            .as_deref(),
            Some("Flamme-ombre +5\u{202f}% DPS vs tanks, +11\u{202f}% vs carrys")
        );
        assert_eq!(
            combat_summary(
                [("Mou", &g(Some(0.004), Some(0.002), 0.0))].into_iter(),
                false
            ),
            None
        );
        assert_eq!(
            combat_summary([("Cotte épineuse", &thorn)].into_iter(), true).as_deref(),
            Some("Cotte épineuse +22\u{202f}% EHP")
        );
    }
}
