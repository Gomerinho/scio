use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::error::CoreError;
use crate::meta::types::LaneRole;
use crate::state::GameMode;

pub(crate) const MAYHEM_MIN_AUGMENT_ID: u32 = 1000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum GameMap {
    SummonersRift,
    HowlingAbyss,
}

impl GameMap {
    #[must_use]
    pub const fn from_game_mode(mode: GameMode) -> Self {
        match mode {
            GameMode::RankedSolo | GameMode::RankedFlex | GameMode::NormalDraft => {
                Self::SummonersRift
            }
            GameMode::Aram | GameMode::AramMayhem => Self::HowlingAbyss,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MapMask {
    pub summoners_rift: bool,
    pub howling_abyss: bool,
}

impl MapMask {
    #[must_use]
    pub const fn allows(self, map: GameMap) -> bool {
        match map {
            GameMap::SummonersRift => self.summoners_rift,
            GameMap::HowlingAbyss => self.howling_abyss,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ItemTier {
    Starter,
    #[default]
    Basic,
    Epic,
    Legendary,
    Boots,
    Consumable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemGold {
    pub base: u32,
    pub total: u32,
    pub sell: u32,
    pub purchasable: bool,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct NormalizedStats {
    pub ad: f32,
    pub ap: f32,
    pub hp: f32,
    pub armor: f32,
    pub mr: f32,
    pub attack_speed: f32,
    pub crit_chance: f32,
    pub ability_haste: f32,
    pub lethality: f32,
    pub armor_pen_pct: f32,
    pub magic_pen_flat: f32,
    pub magic_pen_pct: f32,
    pub move_speed_flat: f32,
    pub move_speed_pct: f32,
    pub mana: f32,
    pub mana_regen_pct: f32,
    pub hp_regen_pct: f32,
    pub lifesteal: f32,
    pub omnivamp: f32,
    pub heal_shield_power: f32,
    pub tenacity: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ExclusivityGroup {
    Boots,
    Lifeline,
    LastWhisper,
    Blight,
    Hydra,
    Tear,
    Spellblade,
    Immolate,
    Support,
    Jungle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FunctionalTag {
    AntiHeal,
    AntiShield,
    AntiHpTank,
    AntiArmor,
    AntiMr,
    AntiBurstAd,
    AntiBurstAp,
    AntiCc,
    AntiCrit,
    Tenacity,
    Stasis,
    SpellShield,
    AttackSpeedSlow,
    ManaSustain,
    LifestealSustain,
    Burn,
    OnHit,
    Waveclear,
    Mobility,
    AllyPhysicalAmp,
    AllyMagicAmp,
    CarryAttackBuff,
    CarryMagicBuff,
    CarryProtection,
    CarryCleanse,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemEntry {
    pub id: u32,
    pub name: String,
    pub tier: ItemTier,
    pub gold: ItemGold,
    pub maps: MapMask,
    pub from: Vec<u32>,
    pub into: Vec<u32>,
    pub stats: NormalizedStats,
    pub exclusivity: Vec<ExclusivityGroup>,
    pub tags: Vec<FunctionalTag>,
    pub passive_summary: String,
    pub component_spike_score: f32,
    #[serde(default)]
    pub sheet: ItemSheet,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ItemSheet {
    pub stats: Vec<ItemStatLine>,
    pub effects: Vec<ItemEffect>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemCard {
    pub name: String,
    pub total_gold: u32,
    #[serde(flatten)]
    pub sheet: ItemSheet,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemStatLine {
    pub value: String,
    pub label: String,
    pub kind: Option<StatKind>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum StatKind {
    AttackDamage,
    AbilityPower,
    AdaptiveForce,
    Health,
    HealthRegen,
    Armor,
    MagicResist,
    AttackSpeed,
    CritChance,
    CritDamage,
    AbilityHaste,
    ArmorPen,
    MagicPen,
    MoveSpeed,
    Mana,
    ManaRegen,
    LifeSteal,
    Omnivamp,
    HealShieldPower,
    Tenacity,
    Range,
    Gold,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemEffect {
    pub name: String,
    pub text: String,
    pub active: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ChampionArchetype {
    Assassin,
    Fighter,
    Mage,
    Marksman,
    Support,
    Tank,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DamageProfile {
    pub physical: f32,
    pub magic: f32,
    pub true_dmg: f32,
}

impl Default for DamageProfile {
    fn default() -> Self {
        Self {
            physical: 0.5,
            magic: 0.5,
            true_dmg: 0.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScalingCurve {
    pub early: f32,
    pub mid: f32,
    pub late: f32,
}

impl Default for ScalingCurve {
    fn default() -> Self {
        Self {
            early: 0.5,
            mid: 0.5,
            late: 0.5,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AramBalanceModifiers {
    pub dmg_dealt: f32,
    pub dmg_taken: f32,
    pub healing: f32,
    pub shielding: f32,
    pub tenacity: f32,
    pub ability_haste: i16,
    pub attack_speed: f32,
    pub energy_regen: f32,
    pub summoner_haste: u16,
}

impl Default for AramBalanceModifiers {
    fn default() -> Self {
        Self {
            dmg_dealt: 1.0,
            dmg_taken: 1.0,
            healing: 1.0,
            shielding: 1.0,
            tenacity: 1.0,
            ability_haste: 0,
            attack_speed: 1.0,
            energy_regen: 1.0,
            summoner_haste: 70,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ChampionBaseStats {
    pub hp: f32,
    #[serde(alias = "hpperlevel")]
    pub hp_per_level: f32,
    pub armor: f32,
    #[serde(alias = "armorperlevel")]
    pub armor_per_level: f32,
    #[serde(alias = "spellblock")]
    pub mr: f32,
    #[serde(alias = "spellblockperlevel")]
    pub mr_per_level: f32,
    #[serde(alias = "attackspeed")]
    pub attack_speed: f32,
}

impl Default for ChampionBaseStats {
    fn default() -> Self {
        Self {
            hp: 615.0,
            hp_per_level: 104.0,
            armor: 30.0,
            armor_per_level: 4.5,
            mr: 31.0,
            mr_per_level: 1.5,
            attack_speed: 0.65,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChampionProfile {
    pub id: u32,
    pub key: String,
    pub name: String,
    pub archetypes: Vec<ChampionArchetype>,
    #[serde(default)]
    pub primary_role: Option<LaneRole>,
    pub damage_profile: DamageProfile,
    pub scaling: ScalingCurve,
    pub aram_modifiers: AramBalanceModifiers,
    #[serde(default)]
    pub base_stats: ChampionBaseStats,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AugmentRarity {
    Silver,
    Gold,
    Prismatic,
}

impl AugmentRarity {
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Prismatic => "Prismatique",
            Self::Gold => "Or",
            Self::Silver => "Argent",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AugmentEntry {
    pub id: u32,
    pub api_name: String,
    pub name: String,
    pub rarity: AugmentRarity,
    pub description: String,
    pub tags: Vec<String>,
    pub is_aram_mayhem: bool,
    #[serde(default)]
    pub icon: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AugmentPool {
    Mayhem,
    Arena,
}

impl AugmentEntry {
    #[must_use]
    pub const fn in_pool(&self, pool: AugmentPool) -> bool {
        match pool {
            AugmentPool::Mayhem => self.is_aram_mayhem,
            AugmentPool::Arena => !self.is_aram_mayhem,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PurchaseRejection {
    UnknownItem,
    NotPurchasable,
    WrongMap,
    AlreadyOwned,
    ExclusivityConflict {
        owned_id: u32,
        group: ExclusivityGroup,
    },
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PatchDatabase {
    pub patch: String,
    pub locale: String,
    #[serde(default)]
    pub complete: bool,
    pub items: BTreeMap<u32, ItemEntry>,
    pub champions: BTreeMap<u32, ChampionProfile>,
    pub augments: BTreeMap<u32, AugmentEntry>,
}

impl PatchDatabase {
    #[must_use]
    pub fn item(&self, id: u32) -> Option<&ItemEntry> {
        self.items.get(&id)
    }

    #[must_use]
    pub fn item_card(&self, id: u32) -> Option<ItemCard> {
        self.item(id).map(|item| ItemCard {
            name: item.name.clone(),
            total_gold: item.gold.total,
            sheet: item.sheet.clone(),
        })
    }

    #[must_use]
    pub fn has_item_sheets(&self) -> bool {
        self.items.values().any(|item| !item.sheet.stats.is_empty())
    }

    #[must_use]
    pub fn champion_by_id(&self, id: u32) -> Option<&ChampionProfile> {
        self.champions.get(&id)
    }

    #[must_use]
    pub fn champion_by_name(&self, name: &str) -> Option<&ChampionProfile> {
        let needle = normalized_champion_lookup(name);
        if needle.is_empty() {
            return None;
        }
        if let Some(found) = self.find_champion_by_normalized(&needle) {
            return Some(found);
        }
        let alias = canonical_champion_alias(&needle)?;
        self.find_champion_by_normalized(&normalize_lookup(alias))
    }

    fn find_champion_by_normalized(&self, needle: &str) -> Option<&ChampionProfile> {
        self.champions.values().find(|champ| {
            normalized_chars(&champ.key).eq(needle.chars())
                || normalized_chars(&champ.name).eq(needle.chars())
        })
    }

    #[must_use]
    pub fn purchasable_items(&self, map: GameMap) -> Vec<&ItemEntry> {
        self.items
            .values()
            .filter(|entry| entry.gold.purchasable && entry.maps.allows(map))
            .collect()
    }

    #[must_use]
    pub fn is_recipe_component(&self, target_id: u32, candidate_id: u32) -> bool {
        self.contains_component(target_id, candidate_id, 0)
    }

    fn contains_component(&self, current_id: u32, needle_id: u32, depth: u8) -> bool {
        if depth >= 6 {
            return false;
        }
        let Some(entry) = self.items.get(&current_id) else {
            return false;
        };
        entry.from.iter().any(|&child| {
            child == needle_id || self.contains_component(child, needle_id, depth + 1)
        })
    }

    pub fn can_purchase_item(
        &self,
        item_id: u32,
        owned_ids: &[u32],
        map: GameMap,
    ) -> Result<(), PurchaseRejection> {
        let entry = self
            .items
            .get(&item_id)
            .ok_or(PurchaseRejection::UnknownItem)?;
        if !entry.gold.purchasable {
            return Err(PurchaseRejection::NotPurchasable);
        }
        if !entry.maps.allows(map) {
            return Err(PurchaseRejection::WrongMap);
        }

        let unique_tier = matches!(
            entry.tier,
            ItemTier::Legendary | ItemTier::Boots | ItemTier::Starter
        );
        if unique_tier && owned_ids.contains(&item_id) {
            return Err(PurchaseRejection::AlreadyOwned);
        }

        if entry.exclusivity.is_empty() {
            return Ok(());
        }

        for &owned_id in owned_ids {
            if self.is_recipe_component(item_id, owned_id) {
                continue;
            }
            if let Some(owned) = self.items.get(&owned_id)
                && let Some(&group) = owned
                    .exclusivity
                    .iter()
                    .find(|group| entry.exclusivity.contains(group))
            {
                return Err(PurchaseRejection::ExclusivityConflict { owned_id, group });
            }
        }
        Ok(())
    }

    #[must_use]
    pub fn remaining_cost(&self, target_id: u32, owned_ids: &[u32]) -> Option<u32> {
        let target = self.items.get(&target_id)?;
        if owned_ids.contains(&target_id) {
            return Some(0);
        }
        let mut pool = owned_ids.to_vec();
        let owned_credit = self.owned_recipe_credit(target_id, &mut pool, 0);
        Some(target.gold.total.saturating_sub(owned_credit))
    }

    fn owned_recipe_credit(&self, item_id: u32, pool: &mut Vec<u32>, depth: u8) -> u32 {
        if depth >= 6 {
            return 0;
        }
        let Some(entry) = self.items.get(&item_id) else {
            return 0;
        };
        let mut credit = 0_u32;
        for &child_id in &entry.from {
            if consume_owned(pool, child_id) {
                let child_gold = self.items.get(&child_id).map_or(0, |it| it.gold.total);
                credit = credit.saturating_add(child_gold);
            } else {
                credit = credit.saturating_add(self.owned_recipe_credit(child_id, pool, depth + 1));
            }
        }
        credit
    }

    #[must_use]
    pub fn search_augments(&self, query: &str, pool: Option<AugmentPool>) -> Vec<&AugmentEntry> {
        let needle = normalize_lookup(query);
        self.augments
            .values()
            .filter(|aug| pool.is_none_or(|pool| aug.in_pool(pool)))
            .filter(|aug| {
                needle.is_empty()
                    || normalize_lookup(&aug.name).contains(&needle)
                    || normalize_lookup(&aug.api_name).contains(&needle)
            })
            .collect()
    }

    pub fn save_to_file(&self, path: &Path) -> Result<(), CoreError> {
        let serialized = serde_json::to_string(self)?;
        crate::write_atomic(path, &serialized)
    }

    pub fn load_from_file(path: &Path) -> Result<Self, CoreError> {
        let raw = fs::read_to_string(path)?;
        let mut db: Self = serde_json::from_str(&raw)?;
        for aug in db.augments.values_mut() {
            aug.is_aram_mayhem |= aug.id >= MAYHEM_MIN_AUGMENT_ID;
        }
        Ok(db)
    }
}

fn consume_owned(pool: &mut Vec<u32>, item_id: u32) -> bool {
    if let Some(pos) = pool.iter().position(|&id| id == item_id) {
        let _ = pool.swap_remove(pos);
        return true;
    }
    false
}

#[must_use]
pub fn normalize_lookup(input: &str) -> String {
    normalized_chars(input).collect()
}

fn normalized_chars(input: &str) -> impl Iterator<Item = char> + '_ {
    input
        .chars()
        .filter(|ch| ch.is_alphanumeric())
        .map(strip_french_accent)
}

#[must_use]
pub(crate) fn normalized_champion_lookup(input: &str) -> String {
    let mut normalized = normalize_lookup(input);
    if normalized.starts_with("gamecharacterdisplayname") {
        let _ = normalized.drain(.."gamecharacterdisplayname".len());
    }
    normalized
}

#[must_use]
pub(crate) fn canonical_champion_alias(normalized: &str) -> Option<&'static str> {
    match normalized {
        "gnarbig" | "megagnar" | "minignar" => Some("Gnar"),
        "kledrider" | "kledmount" | "kledskaarl" | "kledetskaarl" => Some("Kled"),
        "elisespider" | "elisehuman" | "spiderelise" => Some("Elise"),
        "nidaleecougar" | "nidaleehuman" | "cougarnidalee" => Some("Nidalee"),
        "shyvanadragon" | "dragonshyvana" => Some("Shyvana"),
        "kaynass" | "kaynassassin" | "kaynslayer" | "rhaast" | "shadowassassin"
        | "assassindelombre" => Some("Kayn"),
        "jayceranged" | "jaycemelee" => Some("Jayce"),
        "quinnvalor" => Some("Quinn"),
        "swaindemon" => Some("Swain"),
        "aniviaegg" | "eggnivia" | "oeufnivia" | "oufnivia" | "cryophoenixegg" => Some("Anivia"),
        "reksaiburrowed" => Some("Rek'Sai"),
        "ksanteallout" => Some("K'Sante"),
        "monkeyking" => Some("Wukong"),
        "nunuwillump" | "nunuetwillump" => Some("Nunu"),
        _ => None,
    }
}

#[must_use]
pub fn known_champion_primary_role(name_or_key: &str) -> Option<LaneRole> {
    let norm = normalized_champion_lookup(name_or_key);
    let canonical = canonical_champion_alias(&norm).map_or(norm, normalize_lookup);
    match canonical.as_str() {
        "aatrox" | "ambessa" | "camille" | "chogath" | "darius" | "drmundo" | "fiora"
        | "gangplank" | "garen" | "gnar" | "gragas" | "gwen" | "heimerdinger" | "illaoi"
        | "irelia" | "jax" | "jayce" | "kayle" | "kennen" | "kled" | "ksante" | "malphite"
        | "mordekaiser" | "nasus" | "olaf" | "ornn" | "pantheon" | "poppy" | "quinn"
        | "renekton" | "riven" | "rumble" | "sett" | "shen" | "singed" | "sion" | "tahmkench"
        | "teemo" | "trundle" | "tryndamere" | "urgot" | "volibear" | "yorick" => {
            Some(LaneRole::Top)
        }
        "amumu" | "belveth" | "briar" | "diana" | "elise" | "evelynn" | "fiddlesticks"
        | "graves" | "hecarim" | "ivern" | "jarvaniv" | "karthus" | "kayn" | "khazix"
        | "kindred" | "leesin" | "lillia" | "masteryi" | "nidalee" | "nocturne" | "nunu"
        | "rammus" | "reksai" | "rengar" | "sejuani" | "shaco" | "shyvana" | "skarner" | "udyr"
        | "vi" | "viego" | "warwick" | "wukong" | "xinzhao" | "zac" => Some(LaneRole::Jungle),
        "aphelios" | "ashe" | "caitlyn" | "corki" | "draven" | "ezreal" | "jhin" | "jinx"
        | "kaisa" | "kalista" | "kogmaw" | "lucian" | "missfortune" | "nilah" | "samira"
        | "sivir" | "smolder" | "tristana" | "twitch" | "varus" | "vayne" | "xayah" | "yunara"
        | "zeri" => Some(LaneRole::Bottom),
        "alistar" | "bard" | "blitzcrank" | "braum" | "janna" | "karma" | "leona" | "lulu"
        | "maokai" | "milio" | "morgana" | "nami" | "nautilus" | "pyke" | "rakan" | "rell"
        | "renataglasc" | "senna" | "seraphine" | "sona" | "soraka" | "taric" | "thresh"
        | "yuumi" | "zilean" | "zyra" => Some(LaneRole::Support),
        _ => None,
    }
}

fn strip_french_accent(ch: char) -> char {
    if ch.is_ascii() {
        return ch.to_ascii_lowercase();
    }
    let lower = ch.to_lowercase().next().unwrap_or(ch);
    match lower {
        'à' | 'â' | 'ä' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'î' | 'ï' => 'i',
        'ô' | 'ö' | 'œ' => 'o',
        'ù' | 'û' | 'ü' => 'u',
        'ç' => 'c',
        other => other,
    }
}
