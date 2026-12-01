use std::collections::BTreeMap;
use std::sync::LazyLock;

use serde::Deserialize;

use crate::error::CoreError;

const EMBEDDED_TRAITS: &str = include_str!("../../../../rules/champion_traits.toml");

static TRAITS: LazyLock<BTreeMap<String, ChampionTraits>> =
    LazyLock::new(|| parse_champion_traits(EMBEDDED_TRAITS).unwrap_or_default());

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ChampionTraits {
    pub healing: f32,
    pub shielding: f32,
    pub hard_cc: f32,
    pub suppression: f32,
    pub poke: f32,
    pub aoe: f32,
}

impl Default for ChampionTraits {
    fn default() -> Self {
        Self {
            healing: 0.0,
            shielding: 0.0,
            hard_cc: 0.15,
            suppression: 0.0,
            poke: 0.10,
            aoe: 0.0,
        }
    }
}

fn parse_champion_traits(raw: &str) -> Result<BTreeMap<String, ChampionTraits>, CoreError> {
    Ok(toml::from_str(raw)?)
}

#[must_use]
pub fn champion_traits(normalized_key: &str) -> ChampionTraits {
    TRAITS.get(normalized_key).copied().unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::builtin::builtin_fallback_db;
    use crate::data::types::normalize_lookup;

    #[test]
    fn embedded_toml_covers_every_builtin_champion_within_bounds() -> Result<(), CoreError> {
        let parsed = parse_champion_traits(EMBEDDED_TRAITS)?;
        for champion in builtin_fallback_db().champions.values() {
            assert!(
                parsed.contains_key(&normalize_lookup(&champion.key)),
                "{}",
                champion.key
            );
        }
        for t in parsed.values() {
            for v in [
                t.healing,
                t.shielding,
                t.hard_cc,
                t.suppression,
                t.poke,
                t.aoe,
            ] {
                assert!((0.0..=1.0).contains(&v));
            }
        }
        Ok(())
    }

    #[test]
    fn keeps_known_kit_values() {
        assert!((champion_traits("soraka").healing - 0.85).abs() < f32::EPSILON);
        assert!((champion_traits("malzahar").suppression - 0.95).abs() < f32::EPSILON);
        assert_eq!(champion_traits("inconnu"), ChampionTraits::default());
    }

    #[test]
    fn rejects_unknown_fields() {
        assert!(parse_champion_traits("x = { flying = 1.0 }").is_err());
    }
}
