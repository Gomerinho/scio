use std::collections::{BTreeMap, BTreeSet};

use serde::Deserialize;

use crate::data::types::{ExclusivityGroup, FunctionalTag, NormalizedStats};
use crate::error::CoreError;

const EMBEDDED_SEMANTICS: &str = include_str!("../../../../rules/item_semantics.toml");

#[derive(Debug, Default, Deserialize)]
struct RawSemantics {
    #[serde(default)]
    exclusivity: BTreeMap<String, Vec<u32>>,
    #[serde(default)]
    tags: BTreeMap<String, Vec<u32>>,
    #[serde(default)]
    component_spikes: BTreeMap<String, f32>,
    #[serde(default)]
    passive_overrides: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Default)]
pub struct ItemSemantics {
    exclusivity: BTreeMap<u32, BTreeSet<ExclusivityGroup>>,
    tags: BTreeMap<u32, BTreeSet<FunctionalTag>>,
    component_spikes: BTreeMap<u32, f32>,
    passive_overrides: BTreeMap<u32, String>,
}

impl ItemSemantics {
    pub fn embedded() -> Result<Self, CoreError> {
        Self::from_toml(EMBEDDED_SEMANTICS)
    }

    pub fn from_toml(raw: &str) -> Result<Self, CoreError> {
        let parsed: RawSemantics = toml::from_str(raw)?;
        let mut out = Self::default();

        for (group_key, ids) in parsed.exclusivity {
            if let Some(group) = parse_exclusivity_group(&group_key) {
                for id in ids {
                    let _ = out.exclusivity.entry(id).or_default().insert(group);
                }
            }
        }

        for (tag_key, ids) in parsed.tags {
            if let Some(tag) = parse_functional_tag(&tag_key) {
                for id in ids {
                    let _ = out.tags.entry(id).or_default().insert(tag);
                }
            }
        }

        for (id_str, score) in parsed.component_spikes {
            if let Ok(id) = id_str.parse::<u32>() {
                let _ = out.component_spikes.insert(id, score.clamp(0.0, 1.0));
            }
        }

        for (id_str, summary) in parsed.passive_overrides {
            if let Ok(id) = id_str.parse::<u32>() {
                let _ = out.passive_overrides.insert(id, summary);
            }
        }

        Ok(out)
    }

    #[must_use]
    pub fn exclusivity_for(&self, item_id: u32) -> Vec<ExclusivityGroup> {
        self.exclusivity
            .get(&item_id)
            .map_or_default(|set| set.iter().copied().collect())
    }

    #[must_use]
    pub fn tags_for(&self, item_id: u32) -> Vec<FunctionalTag> {
        self.tags
            .get(&item_id)
            .map_or_default(|set| set.iter().copied().collect())
    }

    #[must_use]
    pub fn spike_score_for(&self, item_id: u32) -> Option<f32> {
        self.component_spikes.get(&item_id).copied()
    }

    #[must_use]
    pub fn passive_override_for(&self, item_id: u32) -> Option<&str> {
        self.passive_overrides.get(&item_id).map(String::as_str)
    }
}

fn parse_exclusivity_group(key: &str) -> Option<ExclusivityGroup> {
    match key {
        "boots" => Some(ExclusivityGroup::Boots),
        "lifeline" => Some(ExclusivityGroup::Lifeline),
        "last_whisper" => Some(ExclusivityGroup::LastWhisper),
        "blight" => Some(ExclusivityGroup::Blight),
        "hydra" => Some(ExclusivityGroup::Hydra),
        "tear" => Some(ExclusivityGroup::Tear),
        "spellblade" => Some(ExclusivityGroup::Spellblade),
        "immolate" => Some(ExclusivityGroup::Immolate),
        "support" => Some(ExclusivityGroup::Support),
        "jungle" => Some(ExclusivityGroup::Jungle),
        _ => None,
    }
}

fn parse_functional_tag(key: &str) -> Option<FunctionalTag> {
    match key {
        "anti_heal" => Some(FunctionalTag::AntiHeal),
        "anti_shield" => Some(FunctionalTag::AntiShield),
        "anti_hp_tank" => Some(FunctionalTag::AntiHpTank),
        "anti_armor" => Some(FunctionalTag::AntiArmor),
        "anti_mr" => Some(FunctionalTag::AntiMr),
        "anti_burst_ad" => Some(FunctionalTag::AntiBurstAd),
        "anti_burst_ap" => Some(FunctionalTag::AntiBurstAp),
        "anti_cc" => Some(FunctionalTag::AntiCc),
        "anti_crit" => Some(FunctionalTag::AntiCrit),
        "tenacity" => Some(FunctionalTag::Tenacity),
        "stasis" => Some(FunctionalTag::Stasis),
        "spell_shield" => Some(FunctionalTag::SpellShield),
        "attack_speed_slow" => Some(FunctionalTag::AttackSpeedSlow),
        "mana_sustain" => Some(FunctionalTag::ManaSustain),
        "lifesteal_sustain" => Some(FunctionalTag::LifestealSustain),
        "burn" => Some(FunctionalTag::Burn),
        "on_hit" => Some(FunctionalTag::OnHit),
        "waveclear" => Some(FunctionalTag::Waveclear),
        "mobility" => Some(FunctionalTag::Mobility),
        "ally_physical_amp" => Some(FunctionalTag::AllyPhysicalAmp),
        "ally_magic_amp" => Some(FunctionalTag::AllyMagicAmp),
        "carry_attack_buff" => Some(FunctionalTag::CarryAttackBuff),
        "carry_magic_buff" => Some(FunctionalTag::CarryMagicBuff),
        "carry_protection" => Some(FunctionalTag::CarryProtection),
        "carry_cleanse" => Some(FunctionalTag::CarryCleanse),
        _ => None,
    }
}

pub fn apply_fr_description_stats(description: &str, stats: &mut NormalizedStats) {
    let Some(start) = description.find("<stats>") else {
        return;
    };
    let rest = &description[start + "<stats>".len()..];
    let Some(end) = rest.find("</stats>") else {
        return;
    };
    let stats_block = &rest[..end];

    for raw_line in stats_block.split("<br>") {
        let cleaned = strip_html_tags(raw_line).to_lowercase();
        let Some((value, is_pct)) = parse_leading_number(&cleaned) else {
            continue;
        };
        apply_parsed_stat_line(&cleaned, value, is_pct, stats);
    }
}

fn apply_parsed_stat_line(line: &str, value: f32, is_pct: bool, stats: &mut NormalizedStats) {
    if line.contains("accélération de compétence") {
        stats.ability_haste = value;
    } else if line.contains("létalité") {
        stats.lethality = value;
    } else if line.contains("pénétration d'armure") && is_pct {
        stats.armor_pen_pct = value / 100.0;
    } else if line.contains("pénétration magique") {
        if is_pct {
            stats.magic_pen_pct = value / 100.0;
        } else {
            stats.magic_pen_flat = value;
        }
    } else if line.contains("omnivampirisme") {
        stats.omnivamp = value / 100.0;
    } else if line.contains("ténacité") {
        stats.tenacity = value / 100.0;
    } else if line.contains("soins et boucliers") {
        stats.heal_shield_power = value / 100.0;
    } else if line.contains("régénération de base du mana") {
        stats.mana_regen_pct = value / 100.0;
    } else if line.contains("régénération de base des pv") {
        stats.hp_regen_pct = value / 100.0;
    }
}

fn parse_leading_number(text: &str) -> Option<(f32, bool)> {
    let trimmed = text.trim_start();
    let num_start = trimmed.find(|ch: char| ch.is_ascii_digit())?;
    let tail = &trimmed[num_start..];
    let num_end = tail
        .find(|ch: char| !ch.is_ascii_digit() && ch != '.' && ch != ',')
        .unwrap_or(tail.len());
    let num_str = tail[..num_end].replace(',', ".");
    let value = num_str.parse::<f32>().ok()?;
    let is_pct = tail[num_end..].starts_with('%');
    Some((value, is_pct))
}

#[must_use]
pub fn strip_html_tags(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut in_tag = false;
    let mut last_was_space = true;

    for ch in input.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => {
                in_tag = false;
                if !last_was_space {
                    out.push(' ');
                    last_was_space = true;
                }
            }
            c if !in_tag => {
                let normalized = if c == '\u{00A0}' || c.is_whitespace() {
                    ' '
                } else {
                    c
                };
                if normalized == ' ' {
                    if !last_was_space {
                        out.push(' ');
                        last_was_space = true;
                    }
                } else {
                    out.push(normalized);
                    last_was_space = false;
                }
            }
            _ => {}
        }
    }
    out.trim().to_owned()
}

#[must_use]
pub fn extract_passive_summary(description: &str) -> String {
    let without_stats = match (description.find("<stats>"), description.find("</stats>")) {
        (Some(start), Some(end)) if end > start => {
            let mut buf = String::with_capacity(description.len());
            buf.push_str(&description[..start]);
            buf.push_str(&description[end + "</stats>".len()..]);
            buf
        }
        _ => description.to_owned(),
    };

    let cleaned = strip_html_tags(&without_stats);
    truncate_chars(&cleaned, 160)
}

#[must_use]
pub fn truncate_chars(text: &str, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        return text.to_owned();
    }
    let prefix: String = text.chars().take(max_chars.saturating_sub(1)).collect();
    format!("{}…", prefix.trim_end())
}
