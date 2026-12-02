use std::sync::LazyLock;

use serde::Deserialize;

use crate::data::types::{ChampionArchetype, normalize_lookup};
use crate::error::CoreError;

const EMBEDDED_RULES: &str = include_str!("../../../../rules/augment_synergies.toml");

static RULES: LazyLock<AugmentRules> =
    LazyLock::new(|| parse_augment_rules(EMBEDDED_RULES).unwrap_or_default());

#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct AugmentRules {
    combos: Vec<AugmentGroup>,
    conflicts: Vec<AugmentGroup>,
    pivots: Vec<AugmentPivot>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct AugmentGroup {
    label: String,
    core: Vec<String>,
    with: Vec<String>,
}

impl AugmentGroup {
    fn links(&self, a: &str, b: &str) -> bool {
        let is_core = |key: &str| self.core.iter().any(|k| k == key);
        let is_member = |key: &str| is_core(key) || self.with.iter().any(|k| k == key);
        a != b && is_member(a) && is_member(b) && (is_core(a) || is_core(b))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum OffensiveStat {
    Magic,
    Physical,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AugmentPivot {
    augments: Vec<String>,
    pub items: Vec<u32>,
    pub strength: f32,
    pub archetypes: Vec<ChampionArchetype>,
    pub converts_to: Option<OffensiveStat>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AugmentLink {
    Combo(&'static str),
    Conflict(&'static str),
}

fn parse_augment_rules(raw: &str) -> Result<AugmentRules, CoreError> {
    Ok(toml::from_str(raw)?)
}

fn augment_key(id: &str) -> String {
    normalize_lookup(id.strip_prefix("ARAM_").unwrap_or(id))
}

#[must_use]
pub fn augment_link(picked_id: &str, offered_id: &str) -> Option<AugmentLink> {
    let rules: &'static AugmentRules = &RULES;
    let (a, b) = (augment_key(picked_id), augment_key(offered_id));
    let label = |groups: &'static [AugmentGroup]| {
        groups
            .iter()
            .find(|group| group.links(&a, &b))
            .map(|group| group.label.as_str())
    };
    label(&rules.conflicts)
        .map(AugmentLink::Conflict)
        .or_else(|| label(&rules.combos).map(AugmentLink::Combo))
}

pub fn augment_pivots(augment_id: &str) -> impl Iterator<Item = &'static AugmentPivot> {
    let rules: &'static AugmentRules = &RULES;
    let key = augment_key(augment_id);
    rules
        .pivots
        .iter()
        .filter(move |pivot| pivot.augments.contains(&key))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_rules_parse_with_bounded_strengths() -> Result<(), CoreError> {
        let rules = parse_augment_rules(EMBEDDED_RULES)?;
        assert!(rules.combos.len() >= 6 && !rules.conflicts.is_empty());
        for pivot in &rules.pivots {
            assert!((0.0..=1.0).contains(&pivot.strength));
            assert!(!pivot.items.is_empty() || pivot.converts_to.is_some());
        }
        assert!(parse_augment_rules("[[combos]]\nflying = 1").is_err());
        Ok(())
    }

    #[test]
    fn links_live_and_builtin_ids_and_prefers_conflicts() {
        assert_eq!(
            augment_link("ARAM_TapDancer", "dual_wield"),
            Some(AugmentLink::Combo("vitesse d'attaque"))
        );
        assert_eq!(
            augment_link("jeweled_gauntlet", "ARAM_ItsCritical"),
            Some(AugmentLink::Combo("crit sur sorts"))
        );
        assert_eq!(augment_link("ARAM_ItsCritical", "ARAM_Zealot"), None);
        assert_eq!(augment_link("ARAM_Deft", "ARAM_Deft"), None);
        assert_eq!(
            augment_link("ARAM_ADAPt", "ARAM_escAPADe"),
            Some(AugmentLink::Conflict("conversions opposées"))
        );
        assert!(augment_pivots("ARAM_Quest_SteelYourHeart").any(|p| p.items.contains(&3084)));
    }
}
