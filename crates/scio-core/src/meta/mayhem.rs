use std::collections::BTreeMap;
use std::sync::Arc;

use serde::Deserialize;

use crate::data::types::{
    AugmentEntry, AugmentRarity, ChampionArchetype, ChampionProfile, PatchDatabase,
    normalize_lookup,
};
use crate::http::HttpClient;
use crate::meta::types::AugmentSynergy;

#[derive(Debug, Deserialize)]
struct CommunityMayhemFeed {
    #[serde(default)]
    champions: BTreeMap<String, Vec<CommunityAugmentRecord>>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CommunityAugmentRecord {
    #[serde(default)]
    augment_id: Option<u32>,
    api_name: String,
    name: String,
    tier: String,
    synergy_score: f32,
    reason: String,
}

#[derive(Debug, Clone)]
pub struct MayhemSynergyProvider {
    http: Arc<dyn HttpClient>,
    feed_url: Option<String>,
}

impl MayhemSynergyProvider {
    #[must_use]
    pub const fn new(http: Arc<dyn HttpClient>, feed_url: Option<String>) -> Self {
        Self { http, feed_url }
    }

    pub async fn synergies_for(
        &self,
        champion_key: &str,
        db: Option<&PatchDatabase>,
    ) -> Vec<AugmentSynergy> {
        if let Some(url) = self.feed_url.as_deref()
            && let Ok(raw) = self.http.get_text(url).await
            && let Some(remote) = parse_community_feed(&raw, champion_key)
        {
            return remote;
        }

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
}

fn parse_community_feed(raw: &str, champion_key: &str) -> Option<Vec<AugmentSynergy>> {
    let feed: CommunityMayhemFeed = serde_json::from_str(raw).ok()?;
    let needle = normalize_lookup(champion_key);
    let list = feed
        .champions
        .into_iter()
        .find(|(key, _)| normalize_lookup(key) == needle)
        .map(|(_, entries)| entries)?;

    let mut out: Vec<AugmentSynergy> = list
        .into_iter()
        .map(|rec| AugmentSynergy {
            augment_id: rec.augment_id,
            api_name: rec.api_name,
            name: rec.name,
            tier: rec.tier,
            synergy_score: rec.synergy_score.clamp(0.0, 10.0),
            reason: rec.reason,
        })
        .collect();
    out.sort_by(|a, b| b.synergy_score.total_cmp(&a.synergy_score));
    Some(out)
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

fn archetype_synergy_bonus(profile: &ChampionProfile, text: &str) -> (f32, &'static str) {
    let is_marksman = profile.archetypes.contains(&ChampionArchetype::Marksman);
    let is_mage = profile.archetypes.contains(&ChampionArchetype::Mage)
        || profile.damage_profile.magic >= 0.6;
    let is_tank = profile.archetypes.contains(&ChampionArchetype::Tank);
    let is_support = profile.archetypes.contains(&ChampionArchetype::Support);

    if is_marksman
        && contains_any(
            text,
            &["crit", "vitesse d'attaque", "portée", "impact", "tap"],
        )
    {
        return (2.6, "Forte synergie DPS / portée carry");
    }
    if is_mage
        && contains_any(
            text,
            &[
                "puissance",
                "ap",
                "compétence",
                "accélération",
                "mana",
                "brûl",
            ],
        )
    {
        return (2.5, "Synergie dégâts magiques et haste");
    }
    if is_tank
        && contains_any(
            text,
            &["pv", "armure", "résistance", "bouclier", "coloss", "immol"],
        )
    {
        return (2.4, "Synergie tankiness et frontline");
    }
    if is_support && contains_any(text, &["soin", "bouclier", "allié", "accélération"]) {
        return (2.4, "Synergie utilitaire soins / boucliers");
    }
    if profile.damage_profile.physical >= 0.6
        && contains_any(text, &["dégâts d'attaque", "ad", "létalité", "vol de vie"])
    {
        return (2.2, "Synergie scaling AD");
    }
    (0.6, "Synergie généraliste ARAM: Mayhem")
}

fn contains_any(text: &str, patterns: &[&str]) -> bool {
    patterns.iter().any(|pat| text.contains(pat))
}

fn curated_fallback_synergies(champion_key: &str) -> Vec<AugmentSynergy> {
    let key = normalize_lookup(champion_key);
    let presets: &[(&str, &str, &str, f32, &str)] = match key.as_str() {
        "jinx" | "kaisa" | "caitlyn" | "kogmaw" => &[
            (
                "ARAM_TapDancer",
                "Claquettes",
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
                "Symphonie de guerre",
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
