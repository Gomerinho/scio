use serde::Serialize;

use crate::data::traits::champion_traits;
use crate::data::types::{ChampionArchetype, ChampionProfile, normalize_lookup};

const STRONG_CC: f32 = 0.55;
const SIDE_SHARE: f32 = 0.30;
const MAIN_SHARE: f32 = 0.60;
const FRONTLINE_FILL: f32 = 0.6;
const FRONTLINE_TARGET: f32 = 1.0;
const MIN_KNOWN_ALLIES: usize = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum DraftNeed {
    Frontline,
    Physical,
    Magic,
    HardCc,
    Engage,
    Waveclear,
}

impl DraftNeed {
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Frontline => "Frontline",
            Self::Physical => "Dégâts AD",
            Self::Magic => "Dégâts AP",
            Self::HardCc => "CC durs",
            Self::Engage => "Engage",
            Self::Waveclear => "Waveclear",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DraftKit {
    pub physical: f32,
    pub magic: f32,
    pub frontline: f32,
    pub hard_cc: f32,
    pub poke: f32,
    pub engage: bool,
    pub waveclear: bool,
    pub archetypes: Vec<ChampionArchetype>,
}

impl DraftKit {
    #[must_use]
    pub fn is(&self, archetype: ChampionArchetype) -> bool {
        self.archetypes.contains(&archetype)
    }
}

#[must_use]
pub fn kit_for(profile: &ChampionProfile) -> DraftKit {
    let name = normalize_lookup(&profile.name);
    let traits = champion_traits(&normalize_lookup(&profile.key));
    let (physical, magic) = (
        profile.damage_profile.physical,
        profile.damage_profile.magic,
    );
    let total = physical + magic;
    let (physical, magic) = if total > 0.0 {
        (physical / total, magic / total)
    } else {
        (0.0, 0.0)
    };
    let frontline = profile
        .archetypes
        .iter()
        .map(|archetype| match archetype {
            ChampionArchetype::Tank => 1.0,
            ChampionArchetype::Fighter => 0.6,
            _ => 0.0,
        })
        .fold(0.0, f32::max);
    DraftKit {
        physical,
        magic,
        frontline,
        hard_cc: traits.hard_cc,
        poke: traits.poke,
        engage: is_engage(&name),
        waveclear: is_waveclear(&name),
        archetypes: profile.archetypes.clone(),
    }
}

fn is_engage(name: &str) -> bool {
    matches!(
        name,
        "leona"
            | "nautilus"
            | "amumu"
            | "sejuani"
            | "alistar"
            | "rell"
            | "malphite"
            | "zac"
            | "vi"
            | "jarvaniv"
            | "hecarim"
            | "ornn"
            | "galio"
            | "sion"
            | "maokai"
            | "wukong"
            | "skarner"
            | "rakan"
            | "blitzcrank"
            | "thresh"
            | "pantheon"
            | "camille"
            | "fiddlesticks"
            | "gragas"
            | "kled"
            | "nocturne"
            | "ksante"
            | "tahmkench"
            | "renekton"
            | "diana"
    )
}

fn is_waveclear(name: &str) -> bool {
    matches!(
        name,
        "anivia"
            | "malzahar"
            | "orianna"
            | "ziggs"
            | "xerath"
            | "veigar"
            | "viktor"
            | "syndra"
            | "lux"
            | "velkoz"
            | "hwei"
            | "cassiopeia"
            | "karthus"
            | "twistedfate"
            | "sivir"
            | "kogmaw"
            | "ezreal"
            | "jayce"
            | "corki"
            | "swain"
            | "aurelionsol"
            | "brand"
            | "zyra"
            | "heimerdinger"
            | "ryze"
            | "azir"
            | "ahri"
            | "lissandra"
    )
}

#[must_use]
pub fn kit_fills(kit: &DraftKit, need: DraftNeed) -> bool {
    match need {
        DraftNeed::Frontline => kit.frontline >= FRONTLINE_FILL,
        DraftNeed::Physical => kit.physical >= MAIN_SHARE,
        DraftNeed::Magic => kit.magic >= MAIN_SHARE,
        DraftNeed::HardCc => kit.hard_cc >= STRONG_CC,
        DraftNeed::Engage => kit.engage,
        DraftNeed::Waveclear => kit.waveclear,
    }
}

#[must_use]
pub fn missing_needs(allies: &[DraftKit], rift: bool) -> Vec<DraftNeed> {
    if allies.len() < MIN_KNOWN_ALLIES {
        return Vec::new();
    }
    let physical: f32 = allies.iter().map(|kit| kit.physical).sum();
    let magic: f32 = allies.iter().map(|kit| kit.magic).sum();
    let damage = physical + magic;
    let strong_cc = allies.iter().filter(|kit| kit.hard_cc >= STRONG_CC).count();
    let mut needs = Vec::new();
    if allies.iter().map(|kit| kit.frontline).sum::<f32>() < FRONTLINE_TARGET {
        needs.push(DraftNeed::Frontline);
    }
    if damage > 0.0 && physical / damage < SIDE_SHARE {
        needs.push(DraftNeed::Physical);
    }
    if damage > 0.0 && magic / damage < SIDE_SHARE {
        needs.push(DraftNeed::Magic);
    }
    if strong_cc < 2 {
        needs.push(DraftNeed::HardCc);
    }
    if !allies.iter().any(|kit| kit.engage) {
        needs.push(DraftNeed::Engage);
    }
    if rift && !allies.iter().any(|kit| kit.waveclear) {
        needs.push(DraftNeed::Waveclear);
    }
    needs
}
