use serde::{Deserialize, Serialize};

use crate::data::types::{
    ChampionArchetype, ChampionProfile, DamageProfile, ExclusivityGroup, FunctionalTag, GameMap,
    NormalizedStats, PatchDatabase, ScalingCurve, normalize_lookup,
};
use crate::engine::gold::{player_equipped_gold, resolve_ally_team};
use crate::state::{InGameState, PlayerSnapshot};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EnemyThreatSummary {
    pub champion: String,
    pub role: String,
    pub level: u8,
    pub kills: u16,
    pub deaths: u16,
    pub assists: u16,
    pub equipped_gold: u32,
    pub threat_score: f32,
    pub threat_weight: f32,
    pub damage_profile: DamageProfile,
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EnemyThreatProfile {
    pub magic_share: f32,
    pub physical_share: f32,
    pub true_share: f32,
    pub burst_ad: f32,
    pub burst_ap: f32,
    pub crit_dps: f32,
    pub hp_stacking: f32,
    pub armor_stacking: f32,
    pub mr_stacking: f32,
    pub healing: f32,
    pub shielding: f32,
    pub hard_cc: f32,
    pub suppression: f32,
    pub poke: f32,
    pub primary_threat: Option<EnemyThreatSummary>,
    pub secondary_threat: Option<EnemyThreatSummary>,
    pub enemies: Vec<EnemyThreatSummary>,
    pub alerts: Vec<String>,
}

impl Default for EnemyThreatProfile {
    fn default() -> Self {
        Self {
            magic_share: 0.5,
            physical_share: 0.5,
            true_share: 0.0,
            burst_ad: 0.0,
            burst_ap: 0.0,
            crit_dps: 0.0,
            hp_stacking: 0.0,
            armor_stacking: 0.0,
            mr_stacking: 0.0,
            healing: 0.0,
            shielding: 0.0,
            hard_cc: 0.0,
            suppression: 0.0,
            poke: 0.0,
            primary_threat: None,
            secondary_threat: None,
            enemies: Vec::new(),
            alerts: Vec::new(),
        }
    }
}

#[derive(Debug, Default)]
struct ItemStatAggregate {
    stats: NormalizedStats,
    has_on_hit_ap: bool,
    has_burn: bool,
    lifeline_items: u8,
    sustain_items: u8,
    shield_items: u8,
    heal_items: u8,
}

struct EnemyEval {
    summary: EnemyThreatSummary,
    raw_weight: f32,
    signals: EnemySignals,
}

#[derive(Debug, Default, Clone, Copy)]
struct EnemySignals {
    burst_ad: f32,
    burst_ap: f32,
    crit_dps: f32,
    hp_stacking: f32,
    armor_stacking: f32,
    mr_stacking: f32,
    healing: f32,
    shielding: f32,
    hard_cc: f32,
    suppression: f32,
    poke: f32,
}

#[must_use]
pub fn compute_enemy_threat(
    in_game: &InGameState,
    db: &PatchDatabase,
    map: GameMap,
) -> EnemyThreatProfile {
    let ally_team = resolve_ally_team(&in_game.players);
    let (avg_gold, avg_level) = match_averages(&in_game.players, db);

    let mut evals: Vec<EnemyEval> = in_game
        .players
        .iter()
        .filter(|p| !p.team.eq_ignore_ascii_case(ally_team))
        .map(|enemy| evaluate_enemy(enemy, db, in_game.game_time_sec, map, (avg_gold, avg_level)))
        .collect();

    if evals.is_empty() {
        return EnemyThreatProfile::default();
    }

    let weight_sum: f32 = evals.iter().map(|e| e.raw_weight).sum::<f32>().max(0.001);
    for eval in &mut evals {
        eval.summary.threat_weight = eval.raw_weight / weight_sum;
    }

    evals.sort_by(|a, b| b.summary.threat_score.total_cmp(&a.summary.threat_score));
    aggregate_profile(&evals)
}

fn match_averages(players: &[PlayerSnapshot], db: &PatchDatabase) -> (f32, f32) {
    if players.is_empty() {
        return (1000.0, 1.0);
    }
    let count_u32 = u32::try_from(players.len()).unwrap_or(10).max(1);
    let total_gold: u32 = players
        .iter()
        .map(|p| player_equipped_gold(p, db))
        .fold(0_u32, u32::saturating_add);
    let total_lvl: u32 = players.iter().map(|p| u32::from(p.level)).sum();
    let avg_gold = u32_to_f32(total_gold / count_u32).max(1000.0);
    let avg_lvl = (u32_to_f32(total_lvl) / u32_to_f32(count_u32)).max(1.0);
    (avg_gold, avg_lvl)
}

fn evaluate_enemy(
    enemy: &PlayerSnapshot,
    db: &PatchDatabase,
    game_time_sec: u32,
    map: GameMap,
    averages: (f32, f32),
) -> EnemyEval {
    let equipped_gold = player_equipped_gold(enemy, db);
    let profile = db.champion_by_name(&enemy.champion);
    let agg = aggregate_enemy_items(enemy, db);
    let damage_profile = dynamic_damage_profile(profile, &agg);
    let threat_score = compute_threat_score(
        enemy,
        equipped_gold,
        profile,
        game_time_sec,
        (map, averages.0, averages.1),
    );
    let norm_name = normalize_lookup(&enemy.champion);
    let signals = compute_enemy_signals(&norm_name, profile, &agg, &damage_profile);
    let tags = build_enemy_tags(&signals, &damage_profile, profile, &agg);

    let summary = EnemyThreatSummary {
        champion: enemy.champion.clone(),
        role: enemy.role.clone(),
        level: enemy.level,
        kills: enemy.kills,
        deaths: enemy.deaths,
        assists: enemy.assists,
        equipped_gold,
        threat_score,
        threat_weight: 0.0,
        damage_profile,
        tags,
    };

    EnemyEval {
        summary,
        raw_weight: threat_score.max(0.05).powf(1.4),
        signals,
    }
}

pub(super) fn player_damage_profile(player: &PlayerSnapshot, db: &PatchDatabase) -> DamageProfile {
    dynamic_damage_profile(
        db.champion_by_name(&player.champion),
        &aggregate_enemy_items(player, db),
    )
}

pub(super) fn player_item_stats(player: &PlayerSnapshot, db: &PatchDatabase) -> NormalizedStats {
    aggregate_enemy_items(player, db).stats
}

fn compute_threat_score(
    enemy: &PlayerSnapshot,
    equipped_gold: u32,
    profile: Option<&ChampionProfile>,
    game_time_sec: u32,
    context: (GameMap, f32, f32),
) -> f32 {
    let (map, avg_gold, avg_level) = context;
    let rel_gold = (u32_to_f32(equipped_gold) / avg_gold).clamp(0.4, 2.2);
    let gold_norm = ((rel_gold - 0.5) / 1.3).clamp(0.0, 1.0);

    let level_diff = f32::from(enemy.level) - avg_level;
    let level_norm = level_diff.mul_add(0.14, 0.5).clamp(0.0, 1.0);

    let kills = f32::from(enemy.kills);
    let assists = f32::from(enemy.assists);
    let deaths = f32::from(enemy.deaths);
    let kda = assists.mul_add(0.35, kills) / (deaths + 1.5);
    let net_kills = (kills - deaths).max(0.0);
    let snowball = net_kills.mul_add(0.04, kda / 5.0).clamp(0.0, 1.0);

    let curve = profile.map_or_else(ScalingCurve::default, |p| p.scaling);
    let scaling = scaling_factor(curve, game_time_sec, enemy.level, map);

    0.42_f32
        .mul_add(
            gold_norm,
            0.18_f32.mul_add(level_norm, 0.22_f32.mul_add(snowball, 0.18 * scaling)),
        )
        .clamp(0.0, 1.0)
}

fn scaling_factor(curve: ScalingCurve, game_time_sec: u32, level: u8, map: GameMap) -> f32 {
    let time_speed = if map == GameMap::HowlingAbyss {
        1.4
    } else {
        1.0
    };
    let minutes = u32_to_f32(game_time_sec) / 60.0;
    let time_progress = (minutes * time_speed / 28.0).clamp(0.0, 1.0);
    let level_progress = (f32::from(level.saturating_sub(1)) / 17.0).clamp(0.0, 1.0);
    let progress = 0.65_f32
        .mul_add(time_progress, 0.35 * level_progress)
        .clamp(0.0, 1.0);

    if progress <= 0.5 {
        let t = progress * 2.0;
        (curve.mid - curve.early).mul_add(t, curve.early)
    } else {
        let t = (progress - 0.5) * 2.0;
        (curve.late - curve.mid).mul_add(t, curve.mid)
    }
}

fn aggregate_enemy_items(enemy: &PlayerSnapshot, db: &PatchDatabase) -> ItemStatAggregate {
    let mut agg = ItemStatAggregate::default();
    for snap in &enemy.items {
        let Some(entry) = db.item(snap.id) else {
            continue;
        };
        add_stats(&mut agg.stats, &entry.stats);
        if entry.stats.ap >= 40.0
            && (entry.stats.attack_speed > 0.0 || entry.tags.contains(&FunctionalTag::OnHit))
        {
            agg.has_on_hit_ap = true;
        }
        if entry.tags.contains(&FunctionalTag::Burn) {
            agg.has_burn = true;
        }
        if entry.exclusivity.contains(&ExclusivityGroup::Lifeline) {
            agg.lifeline_items = agg.lifeline_items.saturating_add(1);
        }
        if entry.tags.contains(&FunctionalTag::LifestealSustain) {
            agg.sustain_items = agg.sustain_items.saturating_add(1);
        }
        if matches!(snap.id, 3040 | 3053 | 3121 | 3156 | 3190 | 6673 | 6692) {
            agg.shield_items = agg.shield_items.saturating_add(1);
        }
        if matches!(snap.id, 3065 | 3083 | 3107 | 6610 | 6617) {
            agg.heal_items = agg.heal_items.saturating_add(1);
        }
    }
    agg
}

fn add_stats(dst: &mut NormalizedStats, src: &NormalizedStats) {
    dst.ad += src.ad;
    dst.ap += src.ap;
    dst.hp += src.hp;
    dst.armor += src.armor;
    dst.mr += src.mr;
    dst.attack_speed += src.attack_speed;
    dst.crit_chance += src.crit_chance;
    dst.ability_haste += src.ability_haste;
    dst.lethality += src.lethality;
    dst.armor_pen_pct += src.armor_pen_pct;
    dst.magic_pen_flat += src.magic_pen_flat;
    dst.magic_pen_pct += src.magic_pen_pct;
    dst.lifesteal += src.lifesteal;
    dst.omnivamp += src.omnivamp;
    dst.heal_shield_power += src.heal_shield_power;
}

fn dynamic_damage_profile(
    profile: Option<&ChampionProfile>,
    agg: &ItemStatAggregate,
) -> DamageProfile {
    let base = profile.map_or_else(DamageProfile::default, |p| p.damage_profile);
    let s = &agg.stats;

    let on_hit_ap_bonus = if agg.has_on_hit_ap { 1150.0 } else { 0.0 };
    let burn_bonus = if agg.has_burn { 450.0 } else { 0.0 };
    let magic_power = s.ap.mul_add(
        21.75,
        s.magic_pen_flat.mul_add(
            35.0,
            s.magic_pen_pct
                .mul_add(2800.0, on_hit_ap_bonus + burn_bonus),
        ),
    );

    let as_phys_weight = if s.ap >= 60.0 { 450.0 } else { 1800.0 };
    let physical_power = s.ad.mul_add(
        35.0,
        s.lethality.mul_add(
            30.0,
            s.crit_chance.mul_add(
                4000.0,
                s.armor_pen_pct
                    .mul_add(2600.0, s.attack_speed * as_phys_weight),
            ),
        ),
    );

    let total_power = magic_power + physical_power;
    if total_power < 300.0 {
        return normalize_damage_profile(base);
    }

    let item_blend = (total_power / 4200.0).clamp(0.0, 0.85);
    let item_magic = magic_power / total_power;
    let item_phys = physical_power / total_power;
    let base_non_true = (base.physical + base.magic).max(0.01);
    let base_magic = base.magic / base_non_true;
    let base_phys = base.physical / base_non_true;

    let blended_magic = item_blend.mul_add(item_magic, (1.0 - item_blend) * base_magic);
    let blended_phys = item_blend.mul_add(item_phys, (1.0 - item_blend) * base_phys);
    let true_dmg = base.true_dmg.clamp(0.0, 0.35);
    let non_true = 1.0 - true_dmg;

    normalize_damage_profile(DamageProfile {
        physical: blended_phys * non_true,
        magic: blended_magic * non_true,
        true_dmg,
    })
}

fn normalize_damage_profile(dp: DamageProfile) -> DamageProfile {
    let sum = dp.physical + dp.magic + dp.true_dmg;
    if sum <= 0.001 {
        return DamageProfile::default();
    }
    DamageProfile {
        physical: (dp.physical / sum).clamp(0.0, 1.0),
        magic: (dp.magic / sum).clamp(0.0, 1.0),
        true_dmg: (dp.true_dmg / sum).clamp(0.0, 1.0),
    }
}

fn compute_enemy_signals(
    norm_name: &str,
    profile: Option<&ChampionProfile>,
    agg: &ItemStatAggregate,
    damage: &DamageProfile,
) -> EnemySignals {
    let archetypes = profile.map_or(&[][..], |p| p.archetypes.as_slice());
    let is_assassin = archetypes.contains(&ChampionArchetype::Assassin);
    let is_mage = archetypes.contains(&ChampionArchetype::Mage);
    let is_marksman = archetypes.contains(&ChampionArchetype::Marksman);
    let is_tank = archetypes.contains(&ChampionArchetype::Tank);
    let s = &agg.stats;

    let physical_burst = compute_burst_ad(is_assassin, damage.physical, s);
    let magic_burst = compute_burst_ap(is_mage || is_assassin, damage.magic, s);
    let crit_dps = compute_crit_dps(norm_name, is_marksman, s.crit_chance, s.attack_speed);
    let hp_stacking = compute_hp_signal(is_tank, s.hp);
    let armor_stacking = compute_resist_signal(is_tank, s.armor);
    let mr_stacking = compute_resist_signal(is_tank, s.mr);

    let kit_heal = kit_healing_score(norm_name);
    let item_heal = f32::from(agg.heal_items).mul_add(
        0.22,
        (s.lifesteal + s.omnivamp).mul_add(2.2, s.heal_shield_power * 1.6),
    ) + if agg.sustain_items > 0 { 0.15 } else { 0.0 };
    let healing = kit_heal
        .max(item_heal)
        .max(kit_heal.mul_add(0.7, item_heal * 0.6))
        .clamp(0.0, 1.0);

    let kit_shield = kit_shielding_score(norm_name);
    let item_shield = f32::from(agg.shield_items).mul_add(0.24, s.heal_shield_power * 1.8)
        + if agg.lifeline_items > 0 { 0.20 } else { 0.0 };
    let shielding = kit_shield
        .max(item_shield)
        .max(kit_shield.mul_add(0.7, item_shield * 0.6))
        .clamp(0.0, 1.0);

    let suppression = kit_suppression_score(norm_name);
    let hard_cc = kit_hard_cc_score(norm_name).max(suppression);
    let poke = kit_poke_score(norm_name);

    EnemySignals {
        burst_ad: physical_burst,
        burst_ap: magic_burst,
        crit_dps,
        hp_stacking,
        armor_stacking,
        mr_stacking,
        healing,
        shielding,
        hard_cc,
        suppression,
        poke,
    }
}

fn compute_burst_ad(is_assassin: bool, phys_share: f32, s: &NormalizedStats) -> f32 {
    if phys_share < 0.45 {
        return 0.0;
    }
    let base = if is_assassin { 0.45 } else { 0.10 };
    let from_items = (s.lethality / 25.0)
        .mul_add(0.55, (s.ad / 160.0) * 0.35)
        .clamp(0.0, 0.85);
    (base + from_items).min(1.0) * phys_share.max(0.5)
}

fn compute_burst_ap(is_caster: bool, magic_share: f32, s: &NormalizedStats) -> f32 {
    if magic_share < 0.45 {
        return 0.0;
    }
    let base = if is_caster { 0.38 } else { 0.08 };
    let from_items = (s.ap / 220.0)
        .mul_add(0.55, (s.magic_pen_flat / 25.0) * 0.30)
        .clamp(0.0, 0.85);
    (base + from_items).min(1.0) * magic_share.max(0.5)
}

fn compute_crit_dps(norm_name: &str, is_marksman: bool, crit: f32, attack_speed: f32) -> f32 {
    let melee_crit = matches!(
        norm_name,
        "yasuo" | "yone" | "tryndamere" | "gangplank" | "nilah"
    );
    let base = if is_marksman || melee_crit { 0.35 } else { 0.0 };
    let from_items = crit.mul_add(1.2, attack_speed * 0.35);
    (base + from_items).clamp(0.0, 1.0)
}

fn compute_hp_signal(is_tank: bool, bonus_hp: f32) -> f32 {
    let base = if is_tank { 0.25 } else { 0.0 };
    let from_hp = (bonus_hp / 1000.0).clamp(0.0, 0.90);
    (base + from_hp).clamp(0.0, 1.0)
}

fn compute_resist_signal(is_tank: bool, bonus_resist: f32) -> f32 {
    let base = if is_tank { 0.15 } else { 0.0 };
    let from_resist = (bonus_resist / 90.0).clamp(0.0, 0.95);
    (base + from_resist).clamp(0.0, 1.0)
}

fn aggregate_profile(evals: &[EnemyEval]) -> EnemyThreatProfile {
    let mut magic_share = 0.0_f32;
    let mut physical_share = 0.0_f32;
    let mut true_share = 0.0_f32;

    for eval in evals {
        let w = eval.summary.threat_weight;
        magic_share = w.mul_add(eval.summary.damage_profile.magic, magic_share);
        physical_share = w.mul_add(eval.summary.damage_profile.physical, physical_share);
        true_share = w.mul_add(eval.summary.damage_profile.true_dmg, true_share);
    }

    let dp = normalize_damage_profile(DamageProfile {
        physical: physical_share,
        magic: magic_share,
        true_dmg: true_share,
    });

    let physical_burst = aggregate_threat_signal(evals, |s| s.burst_ad);
    let magic_burst = aggregate_threat_signal(evals, |s| s.burst_ap);
    let crit_dps = aggregate_threat_signal(evals, |s| s.crit_dps);
    let hp_stacking = aggregate_stacking_signal(evals, |s| s.hp_stacking);
    let armor_stacking = aggregate_stacking_signal(evals, |s| s.armor_stacking);
    let mr_stacking = aggregate_stacking_signal(evals, |s| s.mr_stacking);
    let healing = aggregate_presence_signal(evals, |s| s.healing);
    let shielding = aggregate_presence_signal(evals, |s| s.shielding);
    let hard_cc = aggregate_presence_signal(evals, |s| s.hard_cc);
    let suppression = evals
        .iter()
        .map(|e| e.signals.suppression)
        .fold(0.0_f32, f32::max);
    let poke = aggregate_presence_signal(evals, |s| s.poke);

    let enemies: Vec<EnemyThreatSummary> = evals.iter().map(|e| e.summary.clone()).collect();
    let primary_threat = enemies.first().cloned();
    let secondary_threat = enemies.get(1).cloned();

    let mut profile = EnemyThreatProfile {
        magic_share: dp.magic,
        physical_share: dp.physical,
        true_share: dp.true_dmg,
        burst_ad: physical_burst,
        burst_ap: magic_burst,
        crit_dps,
        hp_stacking,
        armor_stacking,
        mr_stacking,
        healing,
        shielding,
        hard_cc,
        suppression,
        poke,
        primary_threat,
        secondary_threat,
        enemies,
        alerts: Vec::new(),
    };
    profile.alerts = build_global_alerts(&profile, evals);
    profile
}

fn aggregate_threat_signal(evals: &[EnemyEval], f: impl Fn(&EnemySignals) -> f32) -> f32 {
    let weighted_sum: f32 = evals
        .iter()
        .map(|e| e.summary.threat_weight * f(&e.signals))
        .sum();
    let peak = evals
        .iter()
        .map(|e| f(&e.signals) * e.summary.threat_score.clamp(0.45, 1.0))
        .fold(0.0_f32, f32::max);
    0.55_f32.mul_add(peak, 0.55 * weighted_sum).clamp(0.0, 1.0)
}

fn aggregate_stacking_signal(evals: &[EnemyEval], f: impl Fn(&EnemySignals) -> f32) -> f32 {
    let weighted_sum: f32 = evals
        .iter()
        .map(|e| e.summary.threat_weight * f(&e.signals))
        .sum();
    let strong_count = evals.iter().filter(|e| f(&e.signals) >= 0.55).count();
    let multi_bonus = match strong_count {
        0 => 0.0,
        1 => 0.15,
        2 => 0.42,
        _ => 0.60,
    };
    (weighted_sum + multi_bonus).clamp(0.0, 1.0)
}

fn aggregate_presence_signal(evals: &[EnemyEval], f: impl Fn(&EnemySignals) -> f32) -> f32 {
    let weighted_sum: f32 = evals
        .iter()
        .map(|e| e.summary.threat_weight * f(&e.signals))
        .sum();
    let max_val = evals.iter().map(|e| f(&e.signals)).fold(0.0_f32, f32::max);
    let strong_count = evals.iter().filter(|e| f(&e.signals) >= 0.55).count();
    let multi = if strong_count >= 2 { 0.18 } else { 0.0 };
    (0.55_f32.mul_add(max_val, 0.45 * weighted_sum) + multi).clamp(0.0, 1.0)
}

fn build_enemy_tags(
    signals: &EnemySignals,
    damage: &DamageProfile,
    profile: Option<&ChampionProfile>,
    agg: &ItemStatAggregate,
) -> Vec<String> {
    let mut tags = Vec::new();
    if let Some(base) = profile
        && base.damage_profile.physical >= 0.55
        && damage.magic >= 0.52
        && agg.stats.ap >= 60.0
    {
        tags.push(String::from("Build AP hybride"));
    }
    if signals.burst_ap >= 0.58 {
        tags.push(String::from("Burst AP"));
    }
    if signals.burst_ad >= 0.58 {
        tags.push(String::from("Burst AD"));
    }
    if signals.hp_stacking >= 0.60 {
        tags.push(String::from("Tank PV"));
    }
    if signals.healing >= 0.60 {
        tags.push(String::from("Soin élevé"));
    }
    if signals.suppression >= 0.70 {
        tags.push(String::from("Suppression"));
    }
    tags.truncate(3);
    tags
}

fn build_global_alerts(profile: &EnemyThreatProfile, evals: &[EnemyEval]) -> Vec<String> {
    let mut alerts = Vec::new();
    if profile.healing >= 0.50 {
        alerts.push(String::from("Anti-heal requis"));
    }
    let hp_tanks = evals
        .iter()
        .filter(|e| e.signals.hp_stacking >= 0.55)
        .count();
    if hp_tanks >= 2 {
        alerts.push(String::from("Double Tank HP"));
    } else if profile.hp_stacking >= 0.60 {
        alerts.push(String::from("Tank HP lourd"));
    }
    if profile.burst_ap >= 0.52 {
        alerts.push(String::from("Burst AP"));
    }
    if profile.burst_ad >= 0.52 {
        alerts.push(String::from("Burst AD"));
    }
    if profile.suppression >= 0.70 {
        alerts.push(String::from("QSS conseillée"));
    } else if profile.hard_cc >= 0.62 {
        alerts.push(String::from("CC durs"));
    }
    if profile.shielding >= 0.58 {
        alerts.push(String::from("Gros boucliers"));
    }
    alerts.truncate(4);
    alerts
}

fn kit_healing_score(name: &str) -> f32 {
    match name {
        "soraka" | "aatrox" | "drmundo" | "vladimir" | "warwick" | "briar" | "yuumi" => 0.85,
        "sylas" | "swain" | "zac" | "fiora" | "illaoi" | "olaf" | "kayn" | "sona" | "nami"
        | "milio" => 0.70,
        "darius" | "irelia" | "maokai" | "hecarim" | "trundle" | "volibear" | "taric" | "senna"
        | "samira" | "nilah" => 0.50,
        _ => 0.0,
    }
}

fn kit_shielding_score(name: &str) -> f32 {
    match name {
        "lulu" | "karma" | "janna" | "sett" | "tahmkench" | "ivern" | "seraphine" => 0.80,
        "mordekaiser" | "riven" | "shen" | "milio" | "lux" | "orianna" | "ambessa" | "sona" => 0.60,
        "nautilus" | "vi" | "volibear" | "camille" | "sion" | "yone" | "yasuo" | "thresh"
        | "morgana" => 0.38,
        _ => 0.0,
    }
}

fn kit_suppression_score(name: &str) -> f32 {
    match name {
        "malzahar" => 0.95,
        "skarner" => 0.90,
        "warwick" | "mordekaiser" => 0.85,
        "lissandra" => 0.60,
        _ => 0.0,
    }
}

pub(crate) fn kit_hard_cc_score(name: &str) -> f32 {
    match name {
        "leona" | "nautilus" | "amumu" | "sejuani" | "morgana" | "lissandra" | "alistar"
        | "maokai" | "rell" | "thresh" | "vi" => 0.80,
        "syndra" | "ahri" | "annie" | "lux" | "twistedfate" | "pantheon" | "renekton" | "zac"
        | "ornn" | "galio" | "veigar" | "neeko" | "braum" | "ashe" | "kennen" | "fiddlesticks"
        | "blitzcrank" | "pyke" | "rakan" | "vex" | "seraphine" | "zyra" | "bard" => 0.58,
        _ => 0.15,
    }
}

pub(crate) fn kit_poke_score(name: &str) -> f32 {
    match name {
        "xerath" | "lux" | "jayce" | "varus" | "ziggs" | "velkoz" | "zoe" | "ezreal" | "hwei" => {
            0.82
        }
        "nidalee" | "kogmaw" | "corki" | "caitlyn" | "karma" | "brand" | "jhin" | "viktor"
        | "syndra" => 0.55,
        _ => 0.10,
    }
}

fn u32_to_f32(val: u32) -> f32 {
    let high = f32::from(u16::try_from(val >> 16).unwrap_or(u16::MAX));
    let low = f32::from(u16::try_from(val & 0xFFFF).unwrap_or(u16::MAX));
    high.mul_add(65_536.0, low)
}
