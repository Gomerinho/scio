use serde::{Deserialize, Serialize};

use crate::data::augment_rules::{AugmentLink, augment_link};
use crate::data::types::{
    AugmentEntry, AugmentRarity, ChampionArchetype, ChampionProfile, PatchDatabase,
    normalize_lookup,
};
use crate::engine::threat::EnemyThreatProfile;
use crate::meta::opgg::OpGgAugment;
use crate::meta::types::AugmentSynergy;
use crate::state::MayhemAugmentSnapshot;

const REROLL_SCORE_THRESHOLD: f32 = 6.7;
const OPGG_PERFORMANCE_AT_FULL_WIN_RATE: f32 = 170.0;
const PLAUSIBLE_AVERAGE: std::ops::RangeInclusive<f32> = 0.3..=0.7;
const AVERAGE_AUGMENT_SCORE: f32 = 6.2;
const UNPLAYED_AUGMENT_SCORE: f32 = 4.0;
const SCORE_PER_WIN_RATE_POINT: f32 = 0.4;
const PICK_RATE_PRIOR: f32 = 0.15;
const MAX_POPULARITY_BONUS: f32 = 0.5;
const FULL_POPULARITY_PICK_RATE: f32 = 2.0;
const UNKNOWN_AUGMENT_MAX_SCORE: f32 = 5.0;
const COMBO_BONUS: f32 = 1.0;
const EXTRA_COMBO_BONUS: f32 = 0.4;
const CONFLICT_PENALTY: f32 = 1.5;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MayhemAugmentEvaluation {
    pub id: String,
    pub name: String,
    pub rarity: String,
    pub tier: String,
    pub score: f32,
    pub rank: Option<u16>,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MayhemPickAdvice {
    pub evaluations: Vec<MayhemAugmentEvaluation>,
    pub best_index: Option<usize>,
    pub should_reroll: bool,
    pub reroll_indices: Vec<usize>,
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
    let picks: f32 = stats.iter().map(|stat| stat.popular).sum();
    let wins: f32 = stats
        .iter()
        .map(|stat| stat.popular * stat.performance)
        .sum();
    let average = if picks > 0.0 {
        wins / picks / OPGG_PERFORMANCE_AT_FULL_WIN_RATE
    } else {
        0.5
    };
    if !PLAUSIBLE_AVERAGE.contains(&average) {
        return Vec::new();
    }
    let mut synergies: Vec<AugmentSynergy> = stats
        .iter()
        .filter_map(|stat| {
            Some(synergy_from_stat(
                *stat,
                db.augments.get(&stat.id)?,
                average,
            ))
        })
        .collect();
    synergies.sort_by(|a, b| b.synergy_score.total_cmp(&a.synergy_score));
    rank_by_rarity(&mut synergies);
    synergies
}

fn synergy_from_stat(stat: OpGgAugment, aug: &AugmentEntry, average: f32) -> AugmentSynergy {
    let win_rate =
        (stat.popular > 0.0).then_some(stat.performance / OPGG_PERFORMANCE_AT_FULL_WIN_RATE);
    let score = win_rate.map_or(UNPLAYED_AUGMENT_SCORE, |wr| {
        let trust = stat.popular / (stat.popular + PICK_RATE_PRIOR);
        let gain = (wr - average) * 100.0 * trust;
        let popularity = (stat.popular / FULL_POPULARITY_PICK_RATE).sqrt().min(1.0);
        gain.mul_add(
            SCORE_PER_WIN_RATE_POINT,
            popularity.mul_add(MAX_POPULARITY_BONUS, AVERAGE_AUGMENT_SCORE),
        )
        .clamp(1.0, 10.0)
    });
    AugmentSynergy {
        augment_id: Some(aug.id),
        api_name: aug.api_name.clone(),
        name: aug.name.clone(),
        rarity: Some(aug.rarity),
        rank: None,
        tier: String::from(tier_for_score(score)),
        synergy_score: score,
        pick_rate: stat.popular,
        win_rate,
        reason: String::from("Presque jamais choisie sur ce champion"),
    }
}

fn rank_by_rarity(synergies: &mut [AugmentSynergy]) {
    for rarity in [
        AugmentRarity::Prismatic,
        AugmentRarity::Gold,
        AugmentRarity::Silver,
    ] {
        let mut played: Vec<&mut AugmentSynergy> = synergies
            .iter_mut()
            .filter(|syn| syn.rarity == Some(rarity) && syn.win_rate.is_some())
            .collect();
        let total = played.len();
        for (rank, syn) in (1_u16..).zip(&mut played) {
            let wr = syn.win_rate.unwrap_or_default() * 100.0;
            syn.rank = Some(rank);
            syn.reason = format!(
                "N° {rank}/{total} en {} · WR {wr:.1}\u{202f}% · {:.1}\u{202f}% des choix",
                rarity.label(),
                syn.pick_rate
            );
        }
    }
}

#[must_use]
pub fn evaluate_offered_augments(
    champion_name: &str,
    offered: &[MayhemAugmentSnapshot],
    picked: &[MayhemAugmentSnapshot],
    rerolls: (u8, &[bool]),
    context: (
        Option<&EnemyThreatProfile>,
        Option<&PatchDatabase>,
        &[AugmentSynergy],
    ),
) -> MayhemPickAdvice {
    let (threat, db, synergies) = context;
    let profile = db.and_then(|database| database.champion_by_name(champion_name));
    let evaluations: Vec<MayhemAugmentEvaluation> = offered
        .iter()
        .map(|aug| {
            if aug.id.is_empty() {
                return reading_evaluation(aug);
            }
            let haystack = format!("{} {} {}", aug.id, aug.name, aug.summary).to_lowercase();
            let base = known_base(aug, synergies).unwrap_or_else(|| {
                let (score, reason) = heuristic_base(aug, &haystack, profile);
                if has_augment_stats(synergies) {
                    (
                        score.min(UNKNOWN_AUGMENT_MAX_SCORE),
                        String::from("Pas de stats OP.GG"),
                        None,
                    )
                } else {
                    (score, reason, None)
                }
            });
            score_offered_one((aug, &haystack), base, picked, threat)
        })
        .collect();

    let best = evaluations
        .iter()
        .enumerate()
        .filter(|(_, item)| !item.id.is_empty())
        .max_by(|(_, a), (_, b)| a.score.total_cmp(&b.score))
        .map(|(idx, item)| (idx, item.score, item.name.as_str()));
    let (should_reroll, reroll_indices, reroll_reason) = reroll_advice(&evaluations, best, rerolls);
    let best_index = best.map(|(idx, ..)| idx);

    MayhemPickAdvice {
        evaluations,
        best_index,
        should_reroll,
        reroll_indices,
        reroll_reason,
    }
}

fn reading_evaluation(aug: &MayhemAugmentSnapshot) -> MayhemAugmentEvaluation {
    MayhemAugmentEvaluation {
        id: String::new(),
        name: aug.name.clone(),
        rarity: String::new(),
        tier: String::from(tier_for_score(1.0)),
        score: 1.0,
        rank: None,
        reason: String::from("Lecture en cours"),
    }
}

fn card_list(indices: &[usize]) -> String {
    let numbers: Vec<String> = indices.iter().map(|idx| (idx + 1).to_string()).collect();
    match numbers.split_last() {
        Some((last, rest)) if !rest.is_empty() => {
            format!("les cartes {} et {last}", rest.join(", "))
        }
        _ => format!("la carte {}", numbers.join("")),
    }
}

fn reroll_advice(
    evaluations: &[MayhemAugmentEvaluation],
    best: Option<(usize, f32, &str)>,
    rerolls: (u8, &[bool]),
) -> (bool, Vec<usize>, String) {
    let (rerolls_remaining, available) = rerolls;
    let Some((best_idx, best_score, best_name)) = best else {
        let note = if evaluations.is_empty() {
            "Saisis les 3 augments proposées"
        } else {
            "Lecture des augments en cours"
        };
        return (false, Vec::new(), String::from(note));
    };
    let keep = format!("{best_name} ({best_score:.1}/10)");
    let weak = best_score < REROLL_SCORE_THRESHOLD;
    if available.is_empty() {
        return if rerolls_remaining > 0 && weak {
            (
                true,
                Vec::new(),
                format!(
                    "Meilleur choix faible ({best_score:.1}/10) — Reroll conseillé ({rerolls_remaining} restant)"
                ),
            )
        } else {
            (false, Vec::new(), format!("Garder : {keep}"))
        };
    }
    let others: Vec<usize> = evaluations
        .iter()
        .zip(available)
        .enumerate()
        .filter(|(idx, (item, free))| *idx != best_idx && **free && !item.id.is_empty())
        .map(|(idx, _)| idx)
        .collect();
    if !others.is_empty() {
        let reason = format!("Relance {} (gratuit), garde {keep}", card_list(&others));
        return (false, others, reason);
    }
    if weak && available.get(best_idx) == Some(&true) {
        let reason = format!(
            "Meilleur choix faible ({best_score:.1}/10) — relance {} (gratuit)",
            card_list(&[best_idx])
        );
        return (true, vec![best_idx], reason);
    }
    (false, Vec::new(), format!("Garder : {keep}"))
}

fn known_base(
    aug: &MayhemAugmentSnapshot,
    synergies: &[AugmentSynergy],
) -> Option<(f32, String, Option<u16>)> {
    let (id, name) = (&aug.id, &aug.name);
    let known = synergies
        .iter()
        .filter(|syn| syn.api_name == *id || syn.name == *name)
        .max_by(|a, b| a.pick_rate.total_cmp(&b.pick_rate))?;
    Some((known.synergy_score, known.reason.clone(), known.rank))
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
    base: (f32, String, Option<u16>),
    picked: &[MayhemAugmentSnapshot],
    threat: Option<&EnemyThreatProfile>,
) -> MayhemAugmentEvaluation {
    let (aug, haystack) = offered;
    let (mut score, mut reason, rank) = base;

    if let Some((delta, why)) = combo_adjustment(aug, picked) {
        score += delta;
        reason = why;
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
        rank,
        reason,
    }
}

fn combo_adjustment(
    aug: &MayhemAugmentSnapshot,
    picked: &[MayhemAugmentSnapshot],
) -> Option<(f32, String)> {
    let mut combos = Vec::new();
    for partner in picked {
        match augment_link(&partner.id, &aug.id) {
            Some(AugmentLink::Conflict(label)) => {
                return Some((
                    -CONFLICT_PENALTY,
                    format!("Conflit avec {} : {label}", partner.name),
                ));
            }
            Some(AugmentLink::Combo(label)) => combos.push((label, partner.name.as_str())),
            None => {}
        }
    }
    let (&(label, name), others) = combos.split_first()?;
    let bonus = others
        .iter()
        .fold(COMBO_BONUS, |total, _| total + EXTRA_COMBO_BONUS);
    let reason = if others.is_empty() {
        format!("Combo {label} avec {name}")
    } else {
        format!("Combo {label} avec {name} (+{})", others.len())
    };
    Some((bonus, reason))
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
        rarity: Some(aug.rarity),
        tier: String::from(tier_for_score(score)),
        synergy_score: score,
        reason: String::from(reason),
        ..AugmentSynergy::default()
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
        let stat = |id, performance, popular| OpGgAugment {
            id,
            performance,
            popular,
        };
        let stats = [
            stat(1001, 90.0, 3.0),
            stat(1002, 80.0, 2.0),
            stat(1003, 170.0, 0.0),
        ];
        let synergies = synergies_from_stats(&stats, &db);
        let (top, shared) = (&synergies[0], &synergies[1]);
        assert_eq!(top.augment_id, Some(1001));
        assert!(
            top.win_rate
                .is_some_and(|wr| (wr - 90.0 / 170.0).abs() < 1e-6)
        );
        assert!((synergies[2].synergy_score - 4.0).abs() < f32::EPSILON);
        assert_eq!(synergies[2].rank, None);
        let lucky = synergies_from_stats(&[stats[0], stat(1002, 170.0, 0.001)], &db);
        assert_eq!(lucky[0].augment_id, Some(1001));
        let rescaled = synergies_from_stats(&[stat(1001, 48.0, 3.0)], &db);
        assert_eq!(rescaled, Vec::new());

        let offer = [
            aug(&shared.api_name, &shared.name, "Or", ""),
            aug(&top.api_name, &top.name, "Or", ""),
            aug("inconnu", "Inconnu", "Prismatique", "vitesse d'attaque"),
        ];
        let advice =
            evaluate_offered_augments("Jinx", &offer, &[], (0, &[]), (None, Some(&db), &synergies));
        assert_eq!(advice.best_index, Some(1));
        assert!((advice.evaluations[0].score - shared.synergy_score).abs() < f32::EPSILON);
        assert!((advice.evaluations[1].score - top.synergy_score).abs() < f32::EPSILON);
        assert!((advice.evaluations[2].score - 5.0).abs() < f32::EPSILON);
    }

    #[test]
    fn picked_augments_stack_combos_and_flag_conflicts() {
        let picked = vec![
            aug(
                "ARAM_JeweledGauntlet",
                "Gantelet précieux",
                "Prismatique",
                "",
            ),
            aug("ARAM_ADAPt", "ADAPt", "Or", ""),
            aug("ARAM_Eureka", "Eurêka", "Or", ""),
        ];
        let offer = vec![
            aug("ARAM_ItsCritical", "C'est critique", "Argent", ""),
            aug("ARAM_escAPADe", "Conversion physique", "Or", ""),
            aug("ARAM_WitchfulThinking", "Pensée magique", "Argent", ""),
        ];
        let advice = evaluate_offered_augments("Lux", &offer, &picked, (0, &[]), (None, None, &[]));
        let reasons: Vec<&str> = advice
            .evaluations
            .iter()
            .map(|e| e.reason.as_str())
            .collect();
        assert_eq!(
            reasons,
            [
                "Combo crit sur sorts avec Gantelet précieux",
                "Conflit avec ADAPt : conversions opposées",
                "Combo puissance avec ADAPt (+1)",
            ]
        );
        assert_eq!(advice.best_index, Some(2));
        assert!(advice.evaluations[1].score < 5.6);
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

        let strong = evaluate_offered_augments(
            "Jinx",
            &strong_offer,
            &picked,
            (2, &[]),
            (None, Some(&db), &[]),
        );
        assert_eq!(strong.best_index, Some(1));
        assert!(!strong.should_reroll);
        assert!(strong.evaluations[1].score > strong.evaluations[0].score);
    }

    #[test]
    fn legacy_reroll_rule_applies_when_cards_are_unknown() {
        let db = builtin_fallback_db();
        let picked = vec![aug(
            "tap_dancer",
            "Danseur de claquettes",
            "Prismatique",
            "Vitesse de déplacement et vitesse d'attaque",
        )];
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
        let weak = evaluate_offered_augments(
            "Jinx",
            &weak_offer,
            &picked,
            (2, &[]),
            (None, Some(&db), &[]),
        );
        assert!(weak.should_reroll);
        assert!(weak.reroll_reason.contains("Reroll"));

        let no_rerolls = evaluate_offered_augments(
            "Jinx",
            &weak_offer,
            &picked,
            (0, &[]),
            (None, Some(&db), &[]),
        );
        assert!(!no_rerolls.should_reroll);
    }

    #[test]
    fn per_card_rerolls_skip_the_best_card_and_ignore_unread_slots() {
        let db = builtin_fallback_db();
        let offer = vec![
            aug(
                "witchful_thinking",
                "Pensée magique",
                "Argent",
                "+70 puissance",
            ),
            aug("dual_wield", "Ambidextrie", "Prismatique", "Double attaque"),
            aug("", "Lecture…", "", ""),
        ];
        let ctx = (None, Some(&db), &[][..]);
        let free = evaluate_offered_augments("Jinx", &offer, &[], (3, &[true, true, true]), ctx);
        assert_eq!(free.best_index, Some(1));
        assert_eq!(free.reroll_indices, vec![0]);
        assert!(!free.should_reroll);
        assert!(free.reroll_reason.contains("Relance la carte 1"));
        assert!((free.evaluations[2].score - 1.0).abs() < f32::EPSILON);
        assert_eq!(free.evaluations[2].reason, "Lecture en cours");

        let spent = evaluate_offered_augments("Jinx", &offer, &[], (1, &[false, true, false]), ctx);
        assert!(spent.reroll_indices.is_empty() && !spent.should_reroll);

        let weak = vec![
            aug(
                "witchful_thinking",
                "Pensée magique",
                "Argent",
                "+70 puissance",
            ),
            aug(
                "celestial_body",
                "Corps céleste",
                "Or",
                "-10 % dégâts infligés",
            ),
        ];
        let last = evaluate_offered_augments("Jinx", &weak, &[], (1, &[true, false]), ctx);
        assert_eq!(last.reroll_indices, vec![last.best_index.unwrap_or(9)]);
        assert!(last.should_reroll);
    }
}
