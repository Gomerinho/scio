use std::collections::BTreeMap;
use std::fmt;

use crate::data::types::{ChampionArchetype, PatchDatabase};
use crate::meta::types::{
    CounterMatchup, ItemSlot, LaneRole, MetaBuildData, MetaQuery, MetaSource,
    RunePageRecommendation, SkillKey, SlotItemStat,
};

pub trait LcuRuneProvider: Send + Sync + fmt::Debug {
    fn recommended_runes(&self, query: &MetaQuery) -> Option<RunePageRecommendation>;
}

#[derive(Debug, Default)]
pub struct NoopLcuRuneProvider;

impl LcuRuneProvider for NoopLcuRuneProvider {
    fn recommended_runes(&self, _query: &MetaQuery) -> Option<RunePageRecommendation> {
        None
    }
}

struct ArchetypePreset {
    starters: &'static [u32],
    boots: &'static [u32],
    core: &'static [u32],
    situational: &'static [u32],
    primary_style: u32,
    sub_style: u32,
    perks: &'static [u32],
    shards: &'static [u32],
    skill_priority: &'static [SkillKey],
    skill_order: &'static [SkillKey],
    rift_summoners: [u32; 2],
}

const MAGE_PRESET: ArchetypePreset = ArchetypePreset {
    starters: &[1056, 2003],
    boots: &[3020, 3158, 3111],
    core: &[3118, 4645, 3157],
    situational: &[3089, 3135, 3102, 3165, 6653],
    primary_style: 8100,
    sub_style: 8200,
    perks: &[8112, 8139, 8138, 8106, 8226, 8210],
    shards: &[5005, 5008, 5001],
    skill_priority: &[SkillKey::Q, SkillKey::W, SkillKey::E],
    skill_order: &[
        SkillKey::W,
        SkillKey::Q,
        SkillKey::E,
        SkillKey::Q,
        SkillKey::Q,
        SkillKey::R,
    ],
    rift_summoners: [4, 14],
};

const MARKSMAN_PRESET: ArchetypePreset = ArchetypePreset {
    starters: &[1055, 2003],
    boots: &[3006, 3047, 3111],
    core: &[3032, 3031, 3046],
    situational: &[3036, 3033, 3072, 6673, 3026],
    primary_style: 8000,
    sub_style: 8300,
    perks: &[8008, 8009, 9104, 8014, 8304, 8345],
    shards: &[5005, 5008, 5001],
    skill_priority: &[SkillKey::Q, SkillKey::W, SkillKey::E],
    skill_order: &[
        SkillKey::Q,
        SkillKey::W,
        SkillKey::E,
        SkillKey::Q,
        SkillKey::Q,
        SkillKey::R,
    ],
    rift_summoners: [4, 21],
};

const FIGHTER_PRESET: ArchetypePreset = ArchetypePreset {
    starters: &[1055, 2003],
    boots: &[3047, 3111, 3158],
    core: &[6610, 3071, 3053],
    situational: &[6333, 3156, 3026, 6609, 3065],
    primary_style: 8000,
    sub_style: 8400,
    perks: &[8010, 9111, 9104, 8299, 8473, 8451],
    shards: &[5005, 5008, 5001],
    skill_priority: &[SkillKey::Q, SkillKey::E, SkillKey::W],
    skill_order: &[
        SkillKey::Q,
        SkillKey::E,
        SkillKey::W,
        SkillKey::Q,
        SkillKey::Q,
        SkillKey::R,
    ],
    rift_summoners: [4, 12],
};

const ASSASSIN_PRESET: ArchetypePreset = ArchetypePreset {
    starters: &[1036, 2031],
    boots: &[3158, 3047, 3111],
    core: &[3142, 6692, 6694],
    situational: &[3814, 6695, 3156, 3026, 6609],
    primary_style: 8100,
    sub_style: 8000,
    perks: &[8112, 8143, 8138, 8106, 9111, 8014],
    shards: &[5008, 5008, 5001],
    skill_priority: &[SkillKey::Q, SkillKey::E, SkillKey::W],
    skill_order: &[
        SkillKey::Q,
        SkillKey::W,
        SkillKey::E,
        SkillKey::Q,
        SkillKey::Q,
        SkillKey::R,
    ],
    rift_summoners: [4, 14],
};

const TANK_PRESET: ArchetypePreset = ArchetypePreset {
    starters: &[1054, 2003],
    boots: &[3047, 3111, 3009],
    core: &[3068, 3075, 2504],
    situational: &[3143, 3110, 6665, 3065, 3083],
    primary_style: 8400,
    sub_style: 8300,
    perks: &[8437, 8446, 8429, 8451, 8345, 8347],
    shards: &[5007, 5001, 5001],
    skill_priority: &[SkillKey::Q, SkillKey::W, SkillKey::E],
    skill_order: &[
        SkillKey::Q,
        SkillKey::W,
        SkillKey::E,
        SkillKey::Q,
        SkillKey::Q,
        SkillKey::R,
    ],
    rift_summoners: [4, 12],
};

const SUPPORT_PRESET: ArchetypePreset = ArchetypePreset {
    starters: &[3865, 2003],
    boots: &[3158, 3009, 3111],
    core: &[3190, 3107, 3109],
    situational: &[3222, 6617, 3504, 2065, 3050],
    primary_style: 8400,
    sub_style: 8300,
    perks: &[8439, 8463, 8473, 8451, 8345, 8347],
    shards: &[5007, 5001, 5001],
    skill_priority: &[SkillKey::Q, SkillKey::E, SkillKey::W],
    skill_order: &[
        SkillKey::Q,
        SkillKey::E,
        SkillKey::W,
        SkillKey::Q,
        SkillKey::Q,
        SkillKey::R,
    ],
    rift_summoners: [4, 14],
};

#[must_use]
pub fn build_fallback_meta(
    query: &MetaQuery,
    db: Option<&PatchDatabase>,
    lcu: &dyn LcuRuneProvider,
) -> MetaBuildData {
    let archetype = infer_primary_archetype(query, db);
    let preset = preset_for_archetype(archetype);
    let map = query.role.map();

    let filter_valid = |ids: &[u32]| -> Vec<u32> {
        ids.iter()
            .copied()
            .filter(|id| {
                db.is_none_or(|database| {
                    database
                        .item(*id)
                        .is_some_and(|item| item.gold.purchasable && item.maps.allows(map))
                })
            })
            .collect()
    };

    let boots = filter_valid(preset.boots);
    let core = filter_valid(preset.core);
    let situational = filter_valid(preset.situational);
    let starters = filter_valid(preset.starters);
    let slot_priors = build_fallback_slot_priors(&boots, &core, &situational);

    let lcu_runes = lcu.recommended_runes(query);
    let source = if lcu_runes.is_some() {
        MetaSource::LcuFallback
    } else {
        MetaSource::LocalPreset
    };
    let rune_page = lcu_runes.or_else(|| Some(default_rune_page(preset, query, db)));
    let counters = fallback_counters(query.role, query.champion_id);

    let summoners = match query.role {
        LaneRole::Jungle => [4, 11],
        LaneRole::Aram | LaneRole::AramMayhem => [4, 32],
        _ => preset.rift_summoners,
    };

    MetaBuildData {
        source,
        patch: query.patch.clone(),
        champion_id: query.champion_id,
        role: query.role,
        elo: query.elo,
        opponent_id: query.opponent_id,
        baseline_win_rate: 0.50,
        starter_items: starters,
        core_items: core,
        slot_priors,
        rune_page,
        skill_priority: preset.skill_priority.to_vec(),
        skill_order: preset.skill_order.to_vec(),
        summoner_spells: Some(summoners),
        counters,
        augment_synergies: Vec::new(),
    }
}

fn build_fallback_slot_priors(
    boots: &[u32],
    core: &[u32],
    situational: &[u32],
) -> BTreeMap<ItemSlot, Vec<SlotItemStat>> {
    let mut slot_priors = BTreeMap::new();
    let _ = slot_priors.insert(ItemSlot::Boots, synthetic_priors(boots, 0.51));
    let _ = slot_priors.insert(
        ItemSlot::Slot1,
        synthetic_priors(&core[..core.len().min(1)], 0.52),
    );
    if core.len() >= 2 {
        let _ = slot_priors.insert(
            ItemSlot::Slot2,
            synthetic_priors(&core[1..core.len().min(2)], 0.52),
        );
    }
    let mut late_pool = core.get(2..).unwrap_or_default().to_vec();
    late_pool.extend_from_slice(situational);
    let late_stats = synthetic_priors(&late_pool, 0.51);
    let _ = slot_priors.insert(ItemSlot::Slot3, late_stats.clone());
    let _ = slot_priors.insert(ItemSlot::Slot4, late_stats.clone());
    let _ = slot_priors.insert(ItemSlot::Slot5, late_stats);
    slot_priors
}

fn infer_primary_archetype(query: &MetaQuery, db: Option<&PatchDatabase>) -> ChampionArchetype {
    if let Some(profile) = db.and_then(|database| {
        database
            .champion_by_id(query.champion_id)
            .or_else(|| database.champion_by_name(&query.champion_key))
    }) && let Some(&first) = profile.archetypes.first()
    {
        return first;
    }

    match query.role {
        LaneRole::Bottom => ChampionArchetype::Marksman,
        LaneRole::Support => ChampionArchetype::Support,
        LaneRole::Top | LaneRole::Jungle => ChampionArchetype::Fighter,
        LaneRole::Mid | LaneRole::Aram | LaneRole::AramMayhem => ChampionArchetype::Mage,
    }
}

const fn preset_for_archetype(archetype: ChampionArchetype) -> &'static ArchetypePreset {
    match archetype {
        ChampionArchetype::Mage => &MAGE_PRESET,
        ChampionArchetype::Marksman => &MARKSMAN_PRESET,
        ChampionArchetype::Fighter => &FIGHTER_PRESET,
        ChampionArchetype::Assassin => &ASSASSIN_PRESET,
        ChampionArchetype::Tank => &TANK_PRESET,
        ChampionArchetype::Support => &SUPPORT_PRESET,
    }
}

fn synthetic_priors(ids: &[u32], base_wr: f32) -> Vec<SlotItemStat> {
    ids.iter()
        .enumerate()
        .map(|(idx, &item_id)| {
            let decay = f32::from(u8::try_from(idx).unwrap_or(10)) * 0.005;
            let wr = (base_wr - decay).clamp(0.45, 0.55);
            SlotItemStat {
                item_id,
                raw_win_rate: wr,
                smoothed_win_rate: wr,
                pick_rate: decay.mul_add(-4.0, 0.40).clamp(0.05, 0.40),
                games: 0,
            }
        })
        .collect()
}

fn default_rune_page(
    preset: &ArchetypePreset,
    query: &MetaQuery,
    db: Option<&PatchDatabase>,
) -> RunePageRecommendation {
    let mut sub_style_id = preset.sub_style;
    let mut selected_perk_ids = preset.perks.to_vec();
    let mut stat_shard_ids = preset.shards.to_vec();
    let mut matchup_specific = false;
    let mut name = format!("Preset local — {}", query.champion_key);

    if let Some(opp_id) = query.opponent_id {
        matchup_specific = true;
        let opp_profile = db.and_then(|database| database.champion_by_id(opp_id));
        let opp_label = opp_profile.map_or_else(|| format!("#{opp_id}"), |p| p.name.clone());
        name = format!("Scio • {} vs {opp_label}", query.champion_key);
        if let Some(opp) = opp_profile
            && opp.archetypes.contains(&ChampionArchetype::Assassin)
        {
            sub_style_id = 8400;
            selected_perk_ids.truncate(4);
            selected_perk_ids.extend_from_slice(&[8473, 8451]);
            stat_shard_ids = vec![5005, 5001, 5001];
        } else if opp_profile.is_some_and(|opp| opp.damage_profile.magic >= 0.65) {
            stat_shard_ids = vec![5008, 5010, 5001];
        }
    }

    RunePageRecommendation {
        name,
        primary_style_id: preset.primary_style,
        sub_style_id,
        selected_perk_ids,
        stat_shard_ids,
        win_rate: 0.515,
        pick_rate: 0.48,
        matchup_specific,
    }
}

fn fallback_counters(role: LaneRole, champion_id: u32) -> Vec<CounterMatchup> {
    let entries: &[(u32, f32, u32)] = match role {
        LaneRole::Mid => &[
            (105, 0.455, 840),
            (517, 0.468, 1210),
            (61, 0.476, 980),
            (103, 0.482, 1450),
            (112, 0.488, 760),
            (238, 0.494, 1120),
        ],
        LaneRole::Top => &[
            (58, 0.462, 920),
            (266, 0.474, 1180),
            (516, 0.484, 670),
            (36, 0.491, 540),
        ],
        LaneRole::Jungle => &[(254, 0.466, 890), (234, 0.478, 1340)],
        LaneRole::Bottom => &[(222, 0.472, 1600), (145, 0.486, 1420)],
        LaneRole::Support => &[
            (111, 0.464, 1150),
            (412, 0.479, 1310),
            (117, 0.487, 940),
            (16, 0.493, 720),
        ],
        LaneRole::Aram | LaneRole::AramMayhem => &[],
    };

    entries
        .iter()
        .filter(|&&(id, _, _)| id != champion_id)
        .map(|&(id, win_rate, games)| CounterMatchup {
            champion_id: id,
            win_rate,
            games,
        })
        .collect()
}
