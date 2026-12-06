use std::collections::{BTreeMap, BTreeSet};

use serde::Deserialize;
use serde_json::Value;

use crate::data::icons::normalize_cdragon_asset_path;
use crate::data::item_sheet::parse_item_sheet;
use crate::data::semantics::{
    ItemSemantics, apply_fr_description_stats, extract_passive_summary, strip_html_tags,
    truncate_chars,
};
use crate::data::types::{
    AramBalanceModifiers, AugmentEntry, AugmentRarity, ChampionArchetype, ChampionBaseStats,
    ChampionProfile, DamageProfile, ExclusivityGroup, FunctionalTag, ItemEntry, ItemGold, ItemTier,
    MAYHEM_MIN_AUGMENT_ID, MapMask, NormalizedStats, ScalingCurve, known_champion_primary_role,
    normalize_lookup,
};
use crate::error::CoreError;
use crate::meta::types::LaneRole;

#[derive(Debug, Deserialize)]
struct RawDDragonItemsResponse {
    data: BTreeMap<String, RawDDragonItem>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawDDragonItem {
    name: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    plaintext: String,
    #[serde(default)]
    from: Vec<String>,
    #[serde(default)]
    into: Vec<String>,
    #[serde(default)]
    maps: BTreeMap<String, bool>,
    gold: ItemGold,
    #[serde(default)]
    stats: BTreeMap<String, f32>,
    #[serde(default)]
    tags: Vec<String>,
    #[serde(default)]
    depth: Option<u8>,
    #[serde(default)]
    consumed: Option<bool>,
    #[serde(default)]
    required_champion: Option<String>,
    #[serde(default)]
    required_ally: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawCDragonItem {
    id: i64,
    #[serde(default)]
    description: String,
    #[serde(default)]
    from: Vec<i64>,
    #[serde(default)]
    to: Vec<i64>,
}

#[derive(Debug, Deserialize)]
struct RawDDragonChampionsResponse {
    data: BTreeMap<String, RawDDragonChampion>,
}

#[derive(Debug, Deserialize)]
struct RawDDragonChampion {
    id: String,
    key: String,
    name: String,
    #[serde(default)]
    tags: Vec<String>,
    #[serde(default)]
    info: RawChampionInfo,
    #[serde(default)]
    stats: ChampionBaseStats,
}

#[derive(Debug, Default, Deserialize)]
struct RawChampionInfo {
    #[serde(default)]
    attack: u8,
    #[serde(default)]
    magic: u8,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawMerakiChampion {
    #[serde(default)]
    adaptive_type: Option<String>,
    #[serde(default)]
    positions: Vec<String>,
    #[serde(default)]
    stats: Option<RawMerakiStats>,
}

#[derive(Debug, Default, Deserialize)]
struct RawMerakiStats {
    #[serde(rename = "aramDamageDealt")]
    damage_dealt: Option<RawMerakiStatVal>,
    #[serde(rename = "aramDamageTaken")]
    damage_taken: Option<RawMerakiStatVal>,
    #[serde(rename = "aramHealing")]
    healing: Option<RawMerakiStatVal>,
    #[serde(rename = "aramShielding")]
    shielding: Option<RawMerakiStatVal>,
    #[serde(rename = "aramTenacity")]
    tenacity: Option<RawMerakiStatVal>,
    #[serde(rename = "aramAbilityHaste")]
    ability_haste: Option<RawMerakiStatVal>,
    #[serde(rename = "aramAttackSpeed")]
    attack_speed: Option<RawMerakiStatVal>,
    #[serde(rename = "aramEnergyRegen")]
    energy_regen: Option<RawMerakiStatVal>,
}

#[derive(Debug, Deserialize)]
struct RawMerakiStatVal {
    #[serde(default)]
    flat: f32,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawCherryAugment {
    id: i64,
    #[serde(default)]
    augment_name_id: String,
    #[serde(rename = "nameTRA", default)]
    name_tra: String,
    #[serde(default)]
    summary_description: String,
    #[serde(default)]
    rarity: String,
    #[serde(default)]
    augment_display_tags: Vec<String>,
    #[serde(default)]
    augment_small_icon_path: String,
}

#[derive(Debug, Deserialize)]
struct RawArenaFile {
    #[serde(default)]
    augments: Vec<RawArenaAugment>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawArenaAugment {
    id: i64,
    #[serde(default)]
    api_name: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    desc: String,
    #[serde(default)]
    tooltip: String,
    #[serde(default)]
    rarity: u8,
    #[serde(default)]
    icon_small: String,
    #[serde(default)]
    data_values: BTreeMap<String, Value>,
}

pub fn parse_latest_patch(raw: &str) -> Result<String, CoreError> {
    parse_versions_list(raw)?
        .into_iter()
        .next()
        .ok_or_else(|| CoreError::InvalidPayload {
            source_name: "Data Dragon versions",
            reason: String::from("liste de versions vide"),
        })
}

pub fn parse_versions_list(raw: &str) -> Result<Vec<String>, CoreError> {
    let versions: Vec<String> = serde_json::from_str(raw)?;
    if versions.is_empty() {
        return Err(CoreError::InvalidPayload {
            source_name: "Data Dragon versions",
            reason: String::from("liste de versions vide"),
        });
    }
    Ok(versions)
}

pub fn parse_items(
    ddragon_raw: &str,
    cdragon_raw: Option<&str>,
    semantics: &ItemSemantics,
) -> Result<BTreeMap<u32, ItemEntry>, CoreError> {
    let parsed: RawDDragonItemsResponse = serde_json::from_str(ddragon_raw)?;
    let cdragon_map = parse_cdragon_items(cdragon_raw);
    let mut items = BTreeMap::new();

    for (id_str, raw) in parsed.data {
        let Ok(id) = id_str.parse::<u32>() else {
            continue;
        };
        if !is_standard_rift_or_aram_item(id, &raw) {
            continue;
        }
        let entry = build_item_entry(id, raw, cdragon_map.get(&id), semantics);
        let _ = items.insert(id, entry);
    }

    if items.is_empty() {
        return Err(CoreError::InvalidPayload {
            source_name: "Data Dragon items",
            reason: String::from("aucun item valide extrait"),
        });
    }
    Ok(items)
}

fn parse_cdragon_items(raw: Option<&str>) -> BTreeMap<u32, RawCDragonItem> {
    let Some(body) = raw else {
        return BTreeMap::new();
    };
    let Ok(list) = serde_json::from_str::<Vec<RawCDragonItem>>(body) else {
        return BTreeMap::new();
    };
    list.into_iter()
        .filter_map(|item| u32::try_from(item.id).ok().map(|id| (id, item)))
        .collect()
}

const ARAM_VARIANT_IDS: std::ops::Range<u32> = 120_000..130_000;

fn is_standard_rift_or_aram_item(id: u32, raw: &RawDDragonItem) -> bool {
    let is_variant_id = id >= 10_000 && !ARAM_VARIANT_IDS.contains(&id);
    if is_variant_id || raw.required_champion.is_some() || raw.required_ally.is_some() {
        return false;
    }
    let rift = raw.maps.get("11").copied().unwrap_or(false);
    let aram = raw.maps.get("12").copied().unwrap_or(false);
    rift || aram
}

fn build_item_entry(
    id: u32,
    raw: RawDDragonItem,
    cdragon: Option<&RawCDragonItem>,
    semantics: &ItemSemantics,
) -> ItemEntry {
    let maps = MapMask {
        summoners_rift: raw.maps.get("11").copied().unwrap_or(false),
        howling_abyss: raw.maps.get("12").copied().unwrap_or(false),
    };
    let from = resolve_recipe_ids(&raw.from, cdragon.map(|c| c.from.as_slice()));
    let into = resolve_recipe_ids(&raw.into, cdragon.map(|c| c.to.as_slice()));
    let description = if raw.description.is_empty() {
        cdragon.map_or("", |c| c.description.as_str())
    } else {
        raw.description.as_str()
    };

    let stats = build_normalized_stats(&raw.stats, description);
    let exclusivity = resolve_exclusivity(id, &raw.tags, semantics);
    let tags = resolve_functional_tags(id, &stats, semantics);
    let tier = classify_tier(&raw, &from, &into, &exclusivity);
    let passive_summary = resolve_passive_summary(id, description, &raw.plaintext, semantics);
    let component_spike_score = resolve_spike_score(id, tier, raw.gold.total, semantics);

    ItemEntry {
        id,
        name: raw.name,
        tier,
        gold: raw.gold,
        maps,
        from,
        into,
        stats,
        exclusivity,
        tags,
        passive_summary,
        component_spike_score,
        sheet: parse_item_sheet(description),
    }
}

fn resolve_recipe_ids(ddragon: &[String], cdragon: Option<&[i64]>) -> Vec<u32> {
    let parsed: Vec<u32> = ddragon
        .iter()
        .filter_map(|s| s.parse::<u32>().ok())
        .collect();
    if !parsed.is_empty() {
        return parsed;
    }
    cdragon.map_or_else(Vec::new, |ids| {
        ids.iter()
            .filter_map(|&val| u32::try_from(val).ok())
            .collect()
    })
}

fn build_normalized_stats(raw: &BTreeMap<String, f32>, description: &str) -> NormalizedStats {
    let mut stats = NormalizedStats {
        ad: raw.get("FlatPhysicalDamageMod").copied().unwrap_or(0.0),
        ap: raw.get("FlatMagicDamageMod").copied().unwrap_or(0.0),
        hp: raw.get("FlatHPPoolMod").copied().unwrap_or(0.0),
        armor: raw.get("FlatArmorMod").copied().unwrap_or(0.0),
        mr: raw.get("FlatSpellBlockMod").copied().unwrap_or(0.0),
        attack_speed: raw.get("PercentAttackSpeedMod").copied().unwrap_or(0.0),
        crit_chance: raw.get("FlatCritChanceMod").copied().unwrap_or(0.0),
        move_speed_flat: raw.get("FlatMovementSpeedMod").copied().unwrap_or(0.0),
        move_speed_pct: raw.get("PercentMovementSpeedMod").copied().unwrap_or(0.0),
        mana: raw.get("FlatMPPoolMod").copied().unwrap_or(0.0),
        lifesteal: raw.get("PercentLifeStealMod").copied().unwrap_or(0.0),
        ..NormalizedStats::default()
    };
    apply_fr_description_stats(description, &mut stats);
    stats
}

fn resolve_exclusivity(
    id: u32,
    raw_tags: &[String],
    semantics: &ItemSemantics,
) -> Vec<ExclusivityGroup> {
    let mut groups: BTreeSet<ExclusivityGroup> =
        semantics.exclusivity_for(id).into_iter().collect();
    if raw_tags.iter().any(|tag| tag == "Boots") {
        let _ = groups.insert(ExclusivityGroup::Boots);
    }
    if raw_tags.iter().any(|tag| tag == "Jungle") {
        let _ = groups.insert(ExclusivityGroup::Jungle);
    }
    groups.into_iter().collect()
}

fn resolve_functional_tags(
    id: u32,
    stats: &NormalizedStats,
    semantics: &ItemSemantics,
) -> Vec<FunctionalTag> {
    let mut tags: BTreeSet<FunctionalTag> = semantics.tags_for(id).into_iter().collect();
    if stats.tenacity > 0.0 {
        let _ = tags.insert(FunctionalTag::Tenacity);
    }
    if stats.armor_pen_pct >= 0.15 {
        let _ = tags.insert(FunctionalTag::AntiArmor);
    }
    if stats.magic_pen_pct >= 0.10 {
        let _ = tags.insert(FunctionalTag::AntiMr);
    }
    if stats.lifesteal > 0.0 || stats.omnivamp > 0.0 {
        let _ = tags.insert(FunctionalTag::LifestealSustain);
    }
    tags.into_iter().collect()
}

fn classify_tier(
    raw: &RawDDragonItem,
    from: &[u32],
    into: &[u32],
    exclusivity: &[ExclusivityGroup],
) -> ItemTier {
    if exclusivity.contains(&ExclusivityGroup::Boots) {
        return ItemTier::Boots;
    }
    let is_consumable = raw.consumed == Some(true)
        || raw
            .tags
            .iter()
            .any(|tag| tag == "Consumable" || tag == "Trinket");
    if is_consumable {
        return ItemTier::Consumable;
    }
    let is_starter = exclusivity.contains(&ExclusivityGroup::Jungle)
        || exclusivity.contains(&ExclusivityGroup::Support)
        || (from.is_empty()
            && into.is_empty()
            && raw.gold.total <= 950
            && raw.tags.iter().any(|tag| tag == "Lane"));
    if is_starter {
        return ItemTier::Starter;
    }
    if into.is_empty() && (raw.gold.total >= 1500 || raw.depth.unwrap_or(1) >= 3) {
        return ItemTier::Legendary;
    }
    if !from.is_empty() || raw.gold.total >= 800 {
        return ItemTier::Epic;
    }
    ItemTier::Basic
}

fn resolve_passive_summary(
    id: u32,
    description: &str,
    plaintext: &str,
    semantics: &ItemSemantics,
) -> String {
    if let Some(curated) = semantics.passive_override_for(id) {
        return curated.to_owned();
    }
    let extracted = extract_passive_summary(description);
    if !extracted.is_empty() {
        return extracted;
    }
    truncate_chars(plaintext.trim(), 160)
}

fn resolve_spike_score(id: u32, tier: ItemTier, total_gold: u32, semantics: &ItemSemantics) -> f32 {
    if let Some(score) = semantics.spike_score_for(id) {
        return score;
    }
    match tier {
        ItemTier::Epic => {
            if total_gold >= 1200 {
                0.65
            } else {
                0.55
            }
        }
        ItemTier::Basic => 0.35,
        ItemTier::Boots => 0.70,
        ItemTier::Legendary => 1.0,
        ItemTier::Starter => 0.50,
        ItemTier::Consumable => 0.25,
    }
}

pub fn parse_champions(
    ddragon_raw: &str,
    meraki_raw: Option<&str>,
) -> Result<BTreeMap<u32, ChampionProfile>, CoreError> {
    let parsed: RawDDragonChampionsResponse = serde_json::from_str(ddragon_raw)?;
    let meraki_map = parse_meraki_champions(meraki_raw);
    let mut champions = BTreeMap::new();

    for raw in parsed.data.into_values() {
        let Ok(id) = raw.key.parse::<u32>() else {
            continue;
        };
        let archetypes = raw
            .tags
            .iter()
            .filter_map(|tag| parse_archetype(tag))
            .collect::<Vec<_>>();
        let meraki = meraki_map.get(&normalize_lookup(&raw.id));
        let primary_role = meraki
            .and_then(|m| {
                m.positions
                    .iter()
                    .find_map(|pos| LaneRole::parse_rift_role(pos))
            })
            .or_else(|| known_champion_primary_role(&raw.id));
        let damage_profile = infer_damage_profile(&raw.info, &archetypes, meraki);
        let scaling = infer_scaling_curve(&raw.id, &archetypes);
        let aram_modifiers = extract_aram_modifiers(meraki);

        let _ = champions.insert(
            id,
            ChampionProfile {
                id,
                key: raw.id,
                name: raw.name,
                archetypes,
                primary_role,
                damage_profile,
                scaling,
                aram_modifiers,
                base_stats: raw.stats,
            },
        );
    }

    if champions.is_empty() {
        return Err(CoreError::InvalidPayload {
            source_name: "Data Dragon champions",
            reason: String::from("aucun champion valide extrait"),
        });
    }
    Ok(champions)
}

fn parse_meraki_champions(raw: Option<&str>) -> BTreeMap<String, RawMerakiChampion> {
    let Some(body) = raw else {
        return BTreeMap::new();
    };
    let Ok(map) = serde_json::from_str::<BTreeMap<String, RawMerakiChampion>>(body) else {
        return BTreeMap::new();
    };
    map.into_iter()
        .map(|(k, v)| (normalize_lookup(&k), v))
        .collect()
}

fn parse_archetype(tag: &str) -> Option<ChampionArchetype> {
    match tag {
        "Assassin" => Some(ChampionArchetype::Assassin),
        "Fighter" => Some(ChampionArchetype::Fighter),
        "Mage" => Some(ChampionArchetype::Mage),
        "Marksman" => Some(ChampionArchetype::Marksman),
        "Support" => Some(ChampionArchetype::Support),
        "Tank" => Some(ChampionArchetype::Tank),
        _ => None,
    }
}

fn infer_damage_profile(
    info: &RawChampionInfo,
    archetypes: &[ChampionArchetype],
    meraki: Option<&RawMerakiChampion>,
) -> DamageProfile {
    let attack = f32::from(info.attack);
    let magic = f32::from(info.magic);
    let total = attack + magic;
    let (mut physical, mut magic_share) = if total > 0.0 {
        (attack / total, magic / total)
    } else {
        (0.5, 0.5)
    };

    if let Some(adaptive) = meraki.and_then(|m| m.adaptive_type.as_deref()) {
        if adaptive == "MAGIC_DAMAGE" && magic_share < 0.65 {
            magic_share = 0.78;
            physical = 0.22;
        } else if adaptive == "PHYSICAL_DAMAGE" && physical < 0.65 {
            physical = 0.78;
            magic_share = 0.22;
        }
    }

    let true_dmg = if archetypes.contains(&ChampionArchetype::Fighter) {
        0.06
    } else {
        0.02
    };
    let scale = 1.0 - true_dmg;
    DamageProfile {
        physical: physical * scale,
        magic: magic_share * scale,
        true_dmg,
    }
}

fn infer_scaling_curve(key: &str, archetypes: &[ChampionArchetype]) -> ScalingCurve {
    let normalized = normalize_lookup(key);
    let hyper_late = matches!(
        normalized.as_str(),
        "kayle"
            | "kassadin"
            | "smolder"
            | "veigar"
            | "aurelionsol"
            | "jinx"
            | "vladimir"
            | "senna"
            | "gwen"
            | "masteryi"
            | "kogmaw"
            | "vayne"
            | "nasus"
    );
    if hyper_late {
        return ScalingCurve {
            early: 0.25,
            mid: 0.65,
            late: 0.98,
        };
    }
    let early_bully = matches!(
        normalized.as_str(),
        "renekton" | "leesin" | "draven" | "pantheon" | "elise" | "darius" | "kalista" | "nidalee"
    );
    if early_bully {
        return ScalingCurve {
            early: 0.92,
            mid: 0.68,
            late: 0.40,
        };
    }
    if archetypes.contains(&ChampionArchetype::Marksman) {
        return ScalingCurve {
            early: 0.40,
            mid: 0.72,
            late: 0.90,
        };
    }
    if archetypes.contains(&ChampionArchetype::Assassin) {
        return ScalingCurve {
            early: 0.72,
            mid: 0.85,
            late: 0.55,
        };
    }
    ScalingCurve {
        early: 0.55,
        mid: 0.70,
        late: 0.70,
    }
}

fn extract_aram_modifiers(meraki: Option<&RawMerakiChampion>) -> AramBalanceModifiers {
    let Some(stats) = meraki.and_then(|m| m.stats.as_ref()) else {
        return AramBalanceModifiers::default();
    };
    let mult = |opt: &Option<RawMerakiStatVal>| {
        opt.as_ref()
            .map_or(1.0, |v| if v.flat > 0.0 { v.flat } else { 1.0 })
    };
    let haste_f = stats.ability_haste.as_ref().map_or(0.0, |v| {
        if (v.flat - 1.0).abs() < 0.01 {
            0.0
        } else {
            v.flat
        }
    });
    let rounded = haste_f.round().clamp(-100.0, 100.0);
    let ability_haste = (-100_i16..=100)
        .find(|&n| (f32::from(n) - rounded).abs() < 0.5)
        .unwrap_or(0);

    AramBalanceModifiers {
        dmg_dealt: mult(&stats.damage_dealt),
        dmg_taken: mult(&stats.damage_taken),
        healing: mult(&stats.healing),
        shielding: mult(&stats.shielding),
        tenacity: mult(&stats.tenacity),
        ability_haste,
        attack_speed: mult(&stats.attack_speed),
        energy_regen: mult(&stats.energy_regen),
        summoner_haste: 70,
    }
}

#[must_use]
pub fn parse_augments(
    cherry_raw: Option<&str>,
    arena_raw: Option<&str>,
) -> BTreeMap<u32, AugmentEntry> {
    let mut augments = BTreeMap::new();
    let arena_descriptions = merge_arena_augments(arena_raw, &mut augments);
    merge_cherry_augments(cherry_raw, &arena_descriptions, &mut augments);
    augments
}

fn merge_arena_augments(
    arena_raw: Option<&str>,
    augments: &mut BTreeMap<u32, AugmentEntry>,
) -> BTreeMap<String, String> {
    let mut descriptions = BTreeMap::new();
    let Some(raw) = arena_raw else {
        return descriptions;
    };
    let Ok(parsed) = serde_json::from_str::<RawArenaFile>(raw) else {
        return descriptions;
    };
    for aug in parsed.augments {
        let Ok(id) = u32::try_from(aug.id) else {
            continue;
        };
        let description = render_augment_description(&aug.desc, &aug.tooltip, &aug.data_values);
        let norm_key = normalize_lookup(&aug.api_name);
        if !norm_key.is_empty() && !description.is_empty() {
            let _ = descriptions.insert(norm_key, description.clone());
        }
        let _ = augments.insert(
            id,
            AugmentEntry {
                id,
                api_name: aug.api_name,
                name: aug.name,
                rarity: rarity_from_u8(aug.rarity),
                description,
                tags: Vec::new(),
                is_aram_mayhem: false,
                icon: normalize_cdragon_asset_path(&aug.icon_small),
            },
        );
    }
    descriptions
}

fn merge_cherry_augments(
    cherry_raw: Option<&str>,
    arena_descriptions: &BTreeMap<String, String>,
    augments: &mut BTreeMap<u32, AugmentEntry>,
) {
    let Some(raw) = cherry_raw else {
        return;
    };
    let Ok(list) = serde_json::from_str::<Vec<RawCherryAugment>>(raw) else {
        return;
    };
    for aug in list {
        let Ok(id) = u32::try_from(aug.id) else {
            continue;
        };
        let base_key = normalize_lookup(
            aug.augment_name_id
                .strip_prefix("ARAM_")
                .unwrap_or(&aug.augment_name_id),
        );
        let cleaned_summary = strip_html_tags(&aug.summary_description);
        let description = if cleaned_summary.is_empty() {
            arena_descriptions
                .get(&base_key)
                .cloned()
                .unwrap_or_default()
        } else {
            truncate_chars(&cleaned_summary, 240)
        };
        let name = if aug.name_tra.is_empty() {
            aug.augment_name_id.clone()
        } else {
            aug.name_tra
        };
        let _ = augments.insert(
            id,
            AugmentEntry {
                id,
                api_name: aug.augment_name_id,
                name,
                rarity: rarity_from_str(&aug.rarity),
                description,
                tags: aug.augment_display_tags,
                is_aram_mayhem: id >= MAYHEM_MIN_AUGMENT_ID,
                icon: normalize_cdragon_asset_path(&aug.augment_small_icon_path),
            },
        );
    }
}

fn render_augment_description(
    desc: &str,
    tooltip: &str,
    values: &BTreeMap<String, Value>,
) -> String {
    let source = if desc.is_empty() { tooltip } else { desc };
    let mut rendered = source.to_owned();
    for (key, val) in values {
        let Some(num) = extract_arena_number(val) else {
            continue;
        };
        let placeholder = format!("@{key}@");
        let formatted = format_compact_float(num);
        rendered = rendered.replace(&placeholder, &formatted);
    }
    truncate_chars(&strip_html_tags(&rendered), 240)
}

fn extract_arena_number(val: &Value) -> Option<f32> {
    if let Ok(num) = serde_json::from_value::<f32>(val.clone()) {
        return Some(num);
    }
    let first = val.as_array()?.first()?;
    serde_json::from_value::<f32>(first.clone()).ok()
}

fn format_compact_float(value: f32) -> String {
    if (value - value.round()).abs() < 0.01 {
        format!("{:.0}", value.round())
    } else {
        format!("{value:.1}")
    }
}

const fn rarity_from_u8(code: u8) -> AugmentRarity {
    match code {
        0 => AugmentRarity::Silver,
        1 => AugmentRarity::Gold,
        _ => AugmentRarity::Prismatic,
    }
}

fn rarity_from_str(raw: &str) -> AugmentRarity {
    match raw {
        "kSilver" | "Silver" => AugmentRarity::Silver,
        "kGold" | "Gold" => AugmentRarity::Gold,
        _ => AugmentRarity::Prismatic,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DDRAGON: &str = r#"{"data":{
        "Garen":{"id":"Garen","key":"86","name":"Garen","tags":["Fighter"],
            "stats":{"hp":690,"hpperlevel":98,"armor":36,"armorperlevel":4.2,
            "spellblock":32,"spellblockperlevel":2.05,"attackspeed":0.625}},
        "Ahri":{"id":"Ahri","key":"103","name":"Ahri","tags":["Mage"]}}}"#;

    #[test]
    fn champion_base_stats_parse_or_fall_back_to_default() -> Result<(), CoreError> {
        let champions = parse_champions(DDRAGON, None)?;
        let garen = champions.get(&86).map(|c| c.base_stats);
        let ahri = champions.get(&103).map(|c| c.base_stats);
        assert_eq!(
            garen,
            Some(ChampionBaseStats {
                hp: 690.0,
                hp_per_level: 98.0,
                armor: 36.0,
                armor_per_level: 4.2,
                mr: 32.0,
                mr_per_level: 2.05,
                attack_speed: 0.625,
            })
        );
        assert_eq!(ahri, Some(ChampionBaseStats::default()));
        Ok(())
    }
}
