use serde::{Deserialize, Serialize};

use crate::data::types::{
    AugmentEntry, AugmentRarity, ChampionArchetype, ChampionProfile, PatchDatabase,
    normalize_lookup,
};
use crate::engine::threat::EnemyThreatProfile;
use crate::meta::opgg::OpGgAugment;
use crate::meta::types::AugmentSynergy;
use crate::state::MayhemAugmentSnapshot;

const REROLL_SCORE_THRESHOLD: f32 = 7.0;
const OPGG_EVEN_PERFORMANCE: f32 = 85.0;
const OPGG_PERFORMANCE_PER_POINT: f32 = 20.0;
const OPGG_MAX_PERFORMANCE_SHIFT: f32 = 0.9;
const UNKNOWN_AUGMENT_MAX_SCORE: f32 = 5.0;
pub const SHARED_ICON_SEPARATOR: &str = " / ";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MayhemAugmentEvaluation {
    pub id: String,
    pub name: String,
    pub rarity: String,
    pub tier: String,
    pub score: f32,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MayhemPickAdvice {
    pub evaluations: Vec<MayhemAugmentEvaluation>,
    pub best_index: Option<usize>,
    pub should_reroll: bool,
    pub reroll_reason: String,
}

#[must_use]
pub fn synergies_for(champion_key: &str, db: Option<&PatchDatabase>) -> Vec<AugmentSynergy> {
    if let Some(database) = db
        && let Some(profile) = database.champion_by_name(champion_key)
    {
        let computed = compute_local_synergies(profile, database);
        if !computed.is_empty() {
            return computed;
        }
    }

    curated_fallback_synergies(champion_key)
}

#[must_use]
pub fn has_augment_stats(synergies: &[AugmentSynergy]) -> bool {
    synergies.iter().any(|syn| syn.pick_rate > 0.0)
}

#[must_use]
pub fn synergies_from_stats(stats: &[OpGgAugment], db: &PatchDatabase) -> Vec<AugmentSynergy> {
    let mut synergies: Vec<AugmentSynergy> = stats
        .iter()
        .filter_map(|stat| Some(synergy_from_stat(*stat, db.augments.get(&stat.id)?)))
        .collect();
    synergies.sort_by(|a, b| b.synergy_score.total_cmp(&a.synergy_score));
    synergies
}

fn synergy_from_stat(stat: OpGgAugment, aug: &AugmentEntry) -> AugmentSynergy {
    let shift = if stat.popular > 0.0 {
        ((stat.performance - OPGG_EVEN_PERFORMANCE) / OPGG_PERFORMANCE_PER_POINT)
            .clamp(-OPGG_MAX_PERFORMANCE_SHIFT, OPGG_MAX_PERFORMANCE_SHIFT)
    } else {
        0.0
    };
    let score = 9.0 - f32::from(stat.tier.min(5)) + shift;
    let rank = match stat.tier {
        0 => String::from("OP"),
        tier => tier.to_string(),
    };
    AugmentSynergy {
        augment_id: Some(aug.id),
        api_name: aug.api_name.clone(),
        name: aug.name.clone(),
        tier: String::from(tier_for_score(score)),
        synergy_score: score,
        pick_rate: stat.popular,
        reason: format!("OP.GG : tier {rank}, {:.1} % des choix", stat.popular),
    }
}

#[must_use]
pub fn evaluate_offered_augments(
    champion_name: &str,
    offered: &[MayhemAugmentSnapshot],
    picked: &[MayhemAugmentSnapshot],
    rerolls_remaining: u8,
    context: (
        Option<&EnemyThreatProfile>,
        Option<&PatchDatabase>,
        &[AugmentSynergy],
    ),
) -> MayhemPickAdvice {
    let (threat, db, synergies) = context;
    let profile = db.and_then(|database| database.champion_by_name(champion_name));
    let picked_norms: Vec<String> = picked
        .iter()
        .map(|aug| normalize_lookup(&format!("{} {}", aug.id, aug.name)))
        .collect();

    let evaluations: Vec<MayhemAugmentEvaluation> = offered
        .iter()
        .map(|aug| {
            let haystack = format!("{} {} {}", aug.id, aug.name, aug.summary).to_lowercase();
            let base = known_base(aug, synergies).unwrap_or_else(|| {
                let (score, reason) = heuristic_base(aug, &haystack, profile);
                if has_augment_stats(synergies) {
                    (
                        score.min(UNKNOWN_AUGMENT_MAX_SCORE),
                        String::from("Pas de stats OP.GG"),
                    )
                } else {
                    (score, reason)
                }
            });
            score_offered_one((aug, &haystack), base, &picked_norms, threat)
        })
        .collect();

    let best = evaluations
        .iter()
        .enumerate()
        .max_by(|(_, a), (_, b)| a.score.total_cmp(&b.score));
    let best_index = best.map(|(idx, _)| idx);
    let best_score = best.map_or(0.0, |(_, item)| item.score);

    let (should_reroll, reroll_reason) = if evaluations.is_empty() {
        (false, String::from("Saisis les 3 augments proposées"))
    } else if rerolls_remaining > 0 && best_score < REROLL_SCORE_THRESHOLD {
        (
            true,
            format!(
                "Meilleur choix faible ({best_score:.1}/10) — Reroll conseillé ({rerolls_remaining} restant)"
            ),
        )
    } else if let Some((_, top)) = best {
        (
            false,
            format!("Garder : {} ({:.1}/10)", top.name, top.score),
        )
    } else {
        (false, String::new())
    };

    MayhemPickAdvice {
        evaluations,
        best_index,
        should_reroll,
        reroll_reason,
    }
}

fn known_base(aug: &MayhemAugmentSnapshot, synergies: &[AugmentSynergy]) -> Option<(f32, String)> {
    let names: Vec<&str> = aug.name.split(SHARED_ICON_SEPARATOR).collect();
    let known = synergies
        .iter()
        .filter(|syn| syn.api_name == aug.id || names.contains(&syn.name.as_str()))
        .max_by(|a, b| a.pick_rate.total_cmp(&b.pick_rate))?;
    let reason = if names.len() > 1 {
        format!("Icône partagée, note de {} • {}", known.name, known.reason)
    } else {
        known.reason.clone()
    };
    Some((known.synergy_score, reason))
}

fn heuristic_base(
    aug: &MayhemAugmentSnapshot,
    haystack: &str,
    profile: Option<&ChampionProfile>,
) -> (f32, String) {
    let (mut bonus, mut reason) = profile.map_or((1.0, "Synergie ARAM: Mayhem"), |champ| {
        archetype_synergy_bonus(champ, haystack)
    });
    let is_carry = profile.is_some_and(|p| {
        p.archetypes.contains(&ChampionArchetype::Marksman)
            || p.archetypes.contains(&ChampionArchetype::Assassin)
    });
    if is_carry && (haystack.contains("-10 % dégâts") || haystack.contains("-10% dégâts")) {
        bonus -= 1.6;
        reason = "Malus dégâts pénalisant pour carry";
    }
    (
        rarity_base_from_label(&aug.tier) + bonus,
        String::from(reason),
    )
}

fn score_offered_one(
    offered: (&MayhemAugmentSnapshot, &str),
    base: (f32, String),
    picked_norms: &[String],
    threat: Option<&EnemyThreatProfile>,
) -> MayhemAugmentEvaluation {
    let (aug, haystack) = offered;
    let (mut score, mut reason) = base;

    let own_norm = normalize_lookup(&format!("{} {}", aug.id, aug.name));
    let has_combo = picked_norms
        .iter()
        .any(|p| is_combo_pair(p, &own_norm, haystack));
    if has_combo {
        score += 1.0;
        reason = String::from("Combo fort avec augment acquise");
    }
    if let Some(th) = threat
        && (th.burst_ad >= 0.55 || th.burst_ap >= 0.55)
        && (haystack.contains("pv") || haystack.contains("bouclier") || haystack.contains("portée"))
    {
        score += 0.45;
    }

    score = score.clamp(1.0, 10.0);
    MayhemAugmentEvaluation {
        id: aug.id.clone(),
        name: aug.name.clone(),
        rarity: aug.tier.clone(),
        tier: String::from(tier_for_score(score)),
        score,
        reason,
    }
}

fn is_combo_pair(picked: &str, offered: &str, offered_text: &str) -> bool {
    let as_combo = (picked.contains("tapdancer") || picked.contains("claquettes"))
        && (offered.contains("dualwield")
            || offered.contains("scoped")
            || offered.contains("lightning")
            || offered_text.contains("vitesse d'attaque")
            || offered_text.contains("portée d'attaque"));
    let crit_combo = (picked.contains("jeweled") || picked.contains("gantelet"))
        && (offered.contains("vulnerability") || offered.contains("eureka"));
    as_combo || crit_combo
}

fn rarity_base_from_label(label: &str) -> f32 {
    let norm = normalize_lookup(label);
    if norm.contains("prism") {
        6.4
    } else if norm.contains("or") || norm.contains("gold") {
        5.6
    } else {
        5.0
    }
}

const fn tier_for_score(score: f32) -> &'static str {
    if score >= 8.4 {
        "S+"
    } else if score >= 7.4 {
        "S"
    } else if score >= 6.4 {
        "A"
    } else if score >= 5.2 {
        "B"
    } else {
        "C"
    }
}

fn compute_local_synergies(profile: &ChampionProfile, db: &PatchDatabase) -> Vec<AugmentSynergy> {
    let mut scored: Vec<AugmentSynergy> = db
        .augments
        .values()
        .filter(|aug| aug.is_aram_mayhem)
        .map(|aug| score_augment_for_champion(profile, aug))
        .collect();

    if scored.is_empty() {
        scored = db
            .augments
            .values()
            .map(|aug| score_augment_for_champion(profile, aug))
            .collect();
    }

    scored.sort_by(|a, b| b.synergy_score.total_cmp(&a.synergy_score));
    scored.truncate(12);
    scored
}

fn score_augment_for_champion(profile: &ChampionProfile, aug: &AugmentEntry) -> AugmentSynergy {
    let haystack = format!("{} {} {}", aug.api_name, aug.name, aug.description).to_lowercase();
    let rarity_base = match aug.rarity {
        AugmentRarity::Prismatic => 6.4,
        AugmentRarity::Gold => 5.6,
        AugmentRarity::Silver => 5.0,
    };

    let (bonus, reason) = archetype_synergy_bonus(profile, &haystack);
    let score = (rarity_base + bonus).clamp(1.0, 10.0);

    AugmentSynergy {
        augment_id: Some(aug.id),
        api_name: aug.api_name.clone(),
        name: aug.name.clone(),
        tier: String::from(tier_for_score(score)),
        synergy_score: score,
        pick_rate: 0.0,
        reason: String::from(reason),
    }
}

const MARKSMAN_TERMS: &[&str] = &[
    "vitesse d'attaque",
    "portée d'attaque",
    "vos attaques",
    "double attaque",
    "tempo mortel",
    "à l'impact",
    "onhit",
    "tapdancer",
    "dualwield",
    "scoped",
    "scopiest",
    "typhoon",
];
const MAGE_TERMS: &[&str] = &[
    "puissance",
    "accélération de compétence",
    "dégâts magiques",
    "compétences peuvent infliger",
    "compétences appliquent",
    "brûlure",
    "mana",
    "eurêka",
    "archimage",
    "jeweled",
];
const TANK_TERMS: &[&str] = &[
    "de pv",
    "pv max",
    "armure",
    "résistance magique",
    "immobilis",
    "colosse",
    "immol",
    "goliath",
];
const SUPPORT_TERMS: &[&str] = &[
    "soins et boucliers",
    "sur un allié",
    "accélération de compétence",
    "vos soins",
];
const AD_TERMS: &[&str] = &[
    "dégâts d'attaque",
    "létalité",
    "vol de vie",
    "pénétration d'armure",
    "conquérant",
];

fn archetype_synergy_bonus(profile: &ChampionProfile, text: &str) -> (f32, &'static str) {
    let is_marksman = profile.archetypes.contains(&ChampionArchetype::Marksman);
    let is_mage = profile.archetypes.contains(&ChampionArchetype::Mage)
        || profile.damage_profile.magic >= 0.6;
    let is_tank = profile.archetypes.contains(&ChampionArchetype::Tank);
    let is_support = profile.archetypes.contains(&ChampionArchetype::Support);
    let spell_crit = text.contains("compétences peuvent infliger") || text.contains("jeweled");

    let rules: [(bool, f32, &str, &[&str]); 5] = [
        (
            is_marksman && !spell_crit,
            2.6,
            "Forte synergie DPS / portée carry",
            MARKSMAN_TERMS,
        ),
        (
            is_mage,
            2.5,
            "Synergie dégâts magiques et haste",
            MAGE_TERMS,
        ),
        (is_tank, 2.4, "Synergie tankiness et frontline", TANK_TERMS),
        (
            is_support,
            2.4,
            "Synergie utilitaire soins / boucliers",
            SUPPORT_TERMS,
        ),
        (
            profile.damage_profile.physical >= 0.6,
            2.2,
            "Synergie scaling AD",
            AD_TERMS,
        ),
    ];
    for (enabled, bonus, reason, terms) in rules {
        if enabled && terms.iter().any(|pat| text.contains(pat)) {
            return (bonus, reason);
        }
    }
    (0.6, "Synergie généraliste ARAM: Mayhem")
}

fn curated_fallback_synergies(champion_key: &str) -> Vec<AugmentSynergy> {
    let key = normalize_lookup(champion_key);
    let presets: &[(&str, &str, &str, f32, &str)] = match key.as_str() {
        "jinx" | "kaisa" | "caitlyn" | "kogmaw" => &[
            (
                "ARAM_TapDancer",
                "Danseur de claquettes",
                "S+",
                9.4,
                "Vitesse d'attaque et kiting infinis",
            ),
            (
                "ARAM_ScopedWeapons",
                "Armes à lunette",
                "S",
                8.8,
                "Portée d'attaque critique en teamfight",
            ),
            (
                "ARAM_SymphonyOfWar",
                "Symphonie de la guerre",
                "A",
                8.0,
                "Tempo mortel + Conquérant cumulés",
            ),
        ],
        _ => &[
            (
                "ARAM_JeweledGauntlet",
                "Gantelet précieux",
                "S",
                8.8,
                "Permet aux compétences d'infliger des coups critiques",
            ),
            (
                "ARAM_Eureka",
                "Eurêka",
                "S",
                8.4,
                "Convertit la puissance en accélération de compétence",
            ),
            (
                "ARAM_ADAPt",
                "Adaptation",
                "A",
                7.6,
                "Flexibilité de scaling selon le build",
            ),
        ],
    };

    presets
        .iter()
        .map(|(api, name, tier, score, reason)| AugmentSynergy {
            api_name: String::from(*api),
            name: String::from(*name),
            tier: String::from(*tier),
            synergy_score: *score,
            reason: String::from(*reason),
            ..AugmentSynergy::default()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{evaluate_offered_augments, synergies_from_stats};
    use crate::data::builtin::builtin_fallback_db;
    use crate::meta::opgg::OpGgAugment;
    use crate::state::MayhemAugmentSnapshot;

    fn aug(id: &str, name: &str, tier: &str, summary: &str) -> MayhemAugmentSnapshot {
        MayhemAugmentSnapshot {
            id: String::from(id),
            name: String::from(name),
            tier: String::from(tier),
            summary: String::from(summary),
        }
    }

    #[test]
    fn opgg_stats_spread_scores_and_settle_shared_icons() {
        let db = builtin_fallback_db();
        let stat = |id, tier, performance, popular| OpGgAugment {
            id,
            tier,
            performance,
            popular,
        };
        let stats = [
            stat(1001, 0, 90.0, 3.0),
            stat(1002, 4, 170.0, 0.1),
            stat(1003, 5, 170.0, 0.0),
        ];
        let synergies = synergies_from_stats(&stats, &db);
        let (top, shared) = (&synergies[0], &synergies[1]);
        assert_eq!(top.augment_id, Some(1001));
        assert!((synergies[2].synergy_score - 4.0).abs() < f32::EPSILON);

        let offer = [
            aug(&shared.api_name, &shared.name, "Or", ""),
            aug(
                &shared.api_name,
                &format!("{} / {}", shared.name, top.name),
                "Or",
                "",
            ),
            aug("inconnu", "Inconnu", "Prismatique", "vitesse d'attaque"),
        ];
        let advice =
            evaluate_offered_augments("Jinx", &offer, &[], 0, (None, Some(&db), &synergies));
        assert_eq!(advice.best_index, Some(1));
        assert!((advice.evaluations[0].score - shared.synergy_score).abs() < f32::EPSILON);
        assert!((advice.evaluations[1].score - top.synergy_score).abs() < f32::EPSILON);
        assert!(advice.evaluations[1].reason.contains(&top.name));
        assert!((advice.evaluations[2].score - 5.0).abs() < f32::EPSILON);
    }

    #[test]
    fn offered_augments_rank_combo_and_recommend_reroll_on_weak_rolls() {
        let db = builtin_fallback_db();
        let picked = vec![aug(
            "tap_dancer",
            "Danseur de claquettes",
            "Prismatique",
            "Vitesse de déplacement et vitesse d'attaque",
        )];
        let strong_offer = vec![
            aug(
                "celestial_body",
                "Corps céleste",
                "Or",
                "+1 000 PV, -10 % dégâts infligés",
            ),
            aug(
                "dual_wield",
                "Ambidextrie",
                "Prismatique",
                "Double attaque à effets réduits",
            ),
            aug(
                "witchful_thinking",
                "Pensée magique",
                "Argent",
                "+70 puissance",
            ),
        ];

        let strong =
            evaluate_offered_augments("Jinx", &strong_offer, &picked, 2, (None, Some(&db), &[]));
        assert_eq!(strong.best_index, Some(1));
        assert!(!strong.should_reroll);
        assert!(strong.evaluations[1].score > strong.evaluations[0].score);

        let weak_offer = vec![
            aug(
                "celestial_body",
                "Corps céleste",
                "Or",
                "+1 000 PV, -10 % dégâts infligés",
            ),
            aug(
                "witchful_thinking",
                "Pensée magique",
                "Argent",
                "+70 puissance",
            ),
            aug(
                "first_aid_kit",
                "Trousse de secours",
                "Argent",
                "+25 % soins sur un allié",
            ),
        ];
        let weak =
            evaluate_offered_augments("Jinx", &weak_offer, &picked, 2, (None, Some(&db), &[]));
        assert!(weak.should_reroll);
        assert!(weak.reroll_reason.contains("Reroll"));

        let no_rerolls =
            evaluate_offered_augments("Jinx", &weak_offer, &picked, 0, (None, Some(&db), &[]));
        assert!(!no_rerolls.should_reroll);
    }
}
