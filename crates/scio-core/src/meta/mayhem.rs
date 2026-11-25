use crate::data::types::{
    AugmentEntry, AugmentRarity, ChampionArchetype, ChampionProfile, PatchDatabase,
    normalize_lookup,
};
use crate::meta::types::AugmentSynergy;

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
    let tier = if score >= 8.4 {
        "S+"
    } else if score >= 7.4 {
        "S"
    } else if score >= 6.4 {
        "A"
    } else {
        "B"
    };

    AugmentSynergy {
        augment_id: Some(aug.id),
        api_name: aug.api_name.clone(),
        name: aug.name.clone(),
        tier: String::from(tier),
        synergy_score: score,
        reason: String::from(reason),
    }
}

const MARKSMAN_TERMS: &[&str] = &[
    "vitesse d'attaque",
    "portée d'attaque",
    "vos attaques",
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
                "Danse effrénée",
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
                "Symphonie martiale",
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
            augment_id: None,
            api_name: String::from(*api),
            name: String::from(*name),
            tier: String::from(*tier),
            synergy_score: *score,
            reason: String::from(*reason),
        })
        .collect()
}
