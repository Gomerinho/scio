use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::data::augment_rules::{OffensiveStat, augment_pivots};
use crate::data::types::{
    ChampionArchetype, ChampionProfile, DamageProfile, ExclusivityGroup, FunctionalTag, GameMap,
    ItemEntry, ItemTier, PatchDatabase,
};
use crate::engine::allies::AllyProfile;
use crate::engine::build_pages::ActivePage;
use crate::engine::combat::{CombatGain, CombatModel, combat_summary};
use crate::engine::components::recipe_purchase_delta;
use crate::engine::evidence::{
    ItemEvidence, StatAxes, augment_axes, augment_synergy, champion_axes, champion_item_pool,
    crit_share, durability_share, kit_fit, offense_fit, owned_axes, stacked_source, stat_axes,
    weigh_candidates,
};
use crate::engine::gold::normalize_role;
use crate::engine::swap::{SellAdvice, swap_advice};
use crate::engine::threat::{EnemyThreatProfile, EnemyThreatSummary};
use crate::meta::types::{ItemSlot, MetaBuildData};
use crate::state::{InGameState, MayhemAugmentSnapshot};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScoredItemRecommendation {
    pub item_id: u32,
    pub name: String,
    pub total_gold: u32,
    pub remaining_cost: u32,
    pub score: f32,
    pub core_wr_score: f32,
    pub threat_match_score: f32,
    pub progress_bonus: f32,
    pub slot_win_rate: Option<f32>,
    pub short_reason: String,
    pub detailed_reason: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SittingComponentKind {
    AntiHeal,
    Hexdrinker,
    SeekersArmguard,
    QuicksilverSash,
    EarlyMana,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SittingComponentRecommendation {
    pub kind: SittingComponentKind,
    pub item_id: u32,
    pub name: String,
    pub remaining_cost: u32,
    pub priority: f32,
    pub short_reason: String,
    pub upgrades_into: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlannedItem {
    pub item_id: u32,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EnemyCounters {
    pub champion: String,
    pub items: Vec<PlannedItem>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemizationAdvice {
    pub target_slot: ItemSlot,
    pub planned_item: Option<PlannedItem>,
    pub recommended_items: Vec<ScoredItemRecommendation>,
    pub boots_recommendation: Option<ScoredItemRecommendation>,
    pub boots_candidates: Vec<ScoredItemRecommendation>,
    pub boots_due: bool,
    pub sitting_components: Vec<SittingComponentRecommendation>,
    pub sell_advice: Option<SellAdvice>,
    pub combat_summary: Option<String>,
    #[serde(default)]
    pub enemy_counters: Vec<EnemyCounters>,
}

#[derive(Debug, Clone, Copy)]
pub struct ItemizationContext<'a> {
    pub in_game: &'a InGameState,
    pub map: GameMap,
    pub threat: &'a EnemyThreatProfile,
    pub allies: &'a AllyProfile,
    pub combat: Option<&'a CombatModel>,
    pub lane_diff: i32,
    pub meta: &'a MetaBuildData,
    pub page: Option<ActivePage<'a>>,
}

pub(super) const SNOWBALL_ONLY_ITEM: u32 = 3041;
const GUARDIAN_ANGEL_ITEM: u32 = 3026;
const RANDUIN_ITEM: u32 = 3143;
const JAKSHO_ITEM: u32 = 6665;
const KAENIC_ITEM: u32 = 2504;
const TERMINUS_ITEM: u32 = 3302;
const TERMINUS_MAX_RESISTS: f32 = 48.0;
const PURE_DEFENSE_SHARE: f32 = 0.70;
const COHERENCE_DEFENSE_SHARE: f32 = 0.55;
const BRUISER_DURABILITY_SHARE: f32 = 0.22;
const MAGE_TANK_DURABILITY_SHARE: f32 = 0.35;
const ASSASSIN_LETHALITY_FLOOR: f32 = 18.0;
const CRIT_CARRY_FLOOR: f32 = 0.50;
const AUTO_ATTACKER_AS_FLOOR: f32 = 0.20;
const CRIT_CAP_THRESHOLD: f32 = 0.99;
const MAX_BUILD_SLOTS: usize = 6;
const RECOMMENDED_LIMIT: usize = 5;
const COUNTERS_PER_ENEMY: usize = 2;
const ANSWER_FLOOR: f32 = 0.20;
const AUGMENT_WEIGHT: f32 = 0.10;
const PIVOT_BONUS: f32 = 0.25;
const CONVERSION_PENALTY: f32 = 0.5;
const HINT_ONLY_PRIORITY: f32 = 0.60;
pub(super) const SOLID_POPULARITY: f32 = 0.30;
const MIN_SITTING_PICK_RATE: f32 = 0.05;
const MAX_DEFENSIVE_SITTING_LEGENDARIES: usize = 2;
const NEXT_PAGE_ITEM_BONUS: f32 = 0.15;
const LATE_EXPLICIT_PAGE_BONUS: f32 = 0.06;
const LATE_INFERRED_PAGE_BONUS: f32 = 0.05;
const INFERRED_NEXT_ITEM_BONUS: f32 = 0.10;
const LATER_PAGE_ITEM_BONUS: f32 = 0.12;
const PAGE_ALTERNATIVE_BONUS: f32 = 0.06;
const PAGE_BOOTS_BONUS: f32 = 0.12;
const COMBAT_SHARE: f32 = 0.20;
const REFERENCE_GOLD: f32 = 3000.0;
const MIN_COMBAT_PEAK: f32 = 0.05;
const DURABLE_BUILD: f32 = 0.5;
const SUMMARY_TOP_ITEMS: usize = 3;
const JAKSHO_MULTIPLIER_COVERED: f32 = 0.65;
const MISMATCHED_DEFENSE_FACTOR: f32 = 0.85;
const ALLY_WEIGHT: f32 = 0.20;
const ALLY_REASON_MIN: f32 = 0.08;
const TEAM_SKEW: f32 = 0.85;
const HYBRID_SHARE: f32 = 0.30;
const CARRY_CC_MIN: f32 = 0.50;
const COVERED_ANTI_HEAL: f32 = 0.35;
const COMMIT_GOLD: u32 = 800;
const OFF_PAGE_COMMIT_TENTHS: u32 = 6;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DamageAffinity {
    Magic,
    Physical,
    Hybrid,
    Tank,
    Support,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct ChampionIdentity {
    affinity: DamageAffinity,
    primary: Option<ChampionArchetype>,
    secondary: Option<ChampionArchetype>,
    natural_damage: DamageProfile,
    protects_carry: bool,
    converted: bool,
}

impl ChampionIdentity {
    fn has_archetype(self, archetype: ChampionArchetype) -> bool {
        self.primary == Some(archetype) || self.secondary == Some(archetype)
    }

    fn is_marksman(self) -> bool {
        self.has_archetype(ChampionArchetype::Marksman)
    }

    fn is_assassin(self) -> bool {
        self.has_archetype(ChampionArchetype::Assassin)
    }

    fn is_fighter_or_tank(self) -> bool {
        self.has_archetype(ChampionArchetype::Fighter)
            || self.has_archetype(ChampionArchetype::Tank)
    }

    pub(super) fn with_augments(mut self, picked: &[MayhemAugmentSnapshot]) -> Self {
        let affinity = match picked
            .iter()
            .flat_map(|aug| augment_pivots(&aug.id))
            .find_map(|pivot| pivot.converts_to)
        {
            Some(OffensiveStat::Magic) => DamageAffinity::Magic,
            Some(OffensiveStat::Physical) => DamageAffinity::Physical,
            None => return self,
        };
        if self.affinity != affinity
            && matches!(
                self.affinity,
                DamageAffinity::Magic | DamageAffinity::Physical | DamageAffinity::Hybrid
            )
        {
            self.affinity = affinity;
            self.converted = true;
        }
        self
    }

    fn opposes_conversion(self, entry: &ItemEntry) -> bool {
        let s = &entry.stats;
        self.converted
            && match self.affinity {
                DamageAffinity::Magic => s.ap < 30.0 && (s.ad >= 1.0 || s.crit_chance > 0.0),
                _ => s.ap >= 1.0 && s.ad < 1.0,
            }
    }
}

pub(super) fn picked_augments(in_game: &InGameState) -> &[MayhemAugmentSnapshot] {
    in_game
        .mayhem
        .as_ref()
        .map_or(&[], |mayhem| mayhem.picked_augments.as_slice())
}

#[derive(Debug, Default)]
struct AugmentPivots {
    items: BTreeMap<u32, (f32, String)>,
    conversion: Option<(f32, String)>,
}

impl AugmentPivots {
    fn new(picked: &[MayhemAugmentSnapshot], identity: ChampionIdentity) -> Self {
        let mut pivots = Self::default();
        for aug in picked {
            let fitting = augment_pivots(&aug.id).filter(|pivot| {
                pivot.archetypes.is_empty()
                    || pivot.archetypes.iter().any(|&a| identity.has_archetype(a))
            });
            for pivot in fitting {
                if pivot.converts_to.is_some() && identity.converted {
                    pivots.conversion = Some((pivot.strength, aug.name.clone()));
                }
                for &id in &pivot.items {
                    if pivots
                        .items
                        .get(&id)
                        .is_none_or(|(s, _)| pivot.strength > *s)
                    {
                        let _ = pivots.items.insert(id, (pivot.strength, aug.name.clone()));
                    }
                }
            }
        }
        pivots
    }

    fn get(&self, entry: &ItemEntry, identity: ChampionIdentity) -> Option<(f32, &str)> {
        self.items
            .get(&entry.id)
            .or_else(|| {
                self.conversion
                    .as_ref()
                    .filter(|_| is_situational_fit(entry, identity))
            })
            .map(|(strength, name)| (*strength, name.as_str()))
    }
}

#[derive(Debug)]
pub(super) struct ScorePoolParams<'a> {
    pub identity: ChampionIdentity,
    pub slot: ItemSlot,
    pub evidence: &'a BTreeMap<u32, ItemEvidence>,
    pub combat_edges: &'a BTreeMap<u32, f32>,
    pub is_boots: bool,
    pub limit: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum ThreatNeed {
    AntiAp,
    AntiAd,
    AntiCrit,
    AntiCc,
    AntiHeal,
    AntiShield,
    AntiHpTank,
    AntiArmor,
    AntiMr,
    Revive,
    BootsOffense,
}

#[derive(Debug, Clone, Copy)]
struct ThreatHit {
    need: ThreatNeed,
    score: f32,
    label: &'static str,
}

#[derive(Debug)]
pub(super) struct BuildContext {
    axes: StatAxes,
    owned_axes: StatAxes,
    owned_legendaries: usize,
    owned_durability_share: f32,
    owned_on_hit: usize,
    owned_attack_speed: f32,
    owned_crit: f32,
    is_assassin_build: bool,
    bonus_resists: f32,
    augments: StatAxes,
    pivots: AugmentPivots,
    covered: BTreeSet<ThreatNeed>,
    covered_factor: f32,
    page: PagePlan,
}

#[derive(Debug, Default)]
struct PagePlan {
    next: Option<PlannedItem>,
    later: BTreeSet<u32>,
    alternatives: BTreeSet<u32>,
    members: BTreeSet<u32>,
    boots: Option<u32>,
    name: String,
    explicit: bool,
}

impl PagePlan {
    fn new(active: Option<ActivePage<'_>>, owned_ids: &[u32]) -> Self {
        let Some(ActivePage { page, explicit }) = active else {
            return Self::default();
        };
        let owned: BTreeSet<u32> = owned_ids.iter().map(|&id| stacked_source(id)).collect();
        let mut pending = page.items.iter().filter(|slot| !slot.is_filled(&owned));
        let next = pending.next().map(|slot| PlannedItem {
            item_id: slot.item.id,
            name: slot.item.name.clone(),
        });
        Self {
            next,
            later: pending.map(|slot| slot.item.id).collect(),
            alternatives: page
                .items
                .iter()
                .flat_map(|slot| slot.alternatives.iter().map(|alt| alt.item.id))
                .collect(),
            members: page.items.iter().map(|slot| slot.item.id).collect(),
            boots: page.boots.as_ref().map(|slot| slot.item.id),
            name: page.name.clone(),
            explicit,
        }
    }

    fn planned(&self, build_complete: bool) -> Option<PlannedItem> {
        self.next
            .clone()
            .filter(|_| self.explicit && !build_complete)
    }

    fn is_next(&self, id: u32) -> bool {
        self.next
            .as_ref()
            .is_some_and(|next| next.item_id == stacked_source(id))
    }

    fn bonus(&self, id: u32, slot: ItemSlot, is_boots: bool) -> f32 {
        let id = stacked_source(id);
        let late_slot = matches!(slot, ItemSlot::Slot4 | ItemSlot::Slot5);
        if !self.explicit {
            if is_boots || !self.is_next(id) {
                return 0.0;
            }
            return if late_slot {
                LATE_INFERRED_PAGE_BONUS
            } else {
                INFERRED_NEXT_ITEM_BONUS
            };
        }
        if is_boots {
            return if self.boots == Some(id) {
                PAGE_BOOTS_BONUS
            } else {
                0.0
            };
        }
        if late_slot {
            return if self.is_next(id) {
                LATE_EXPLICIT_PAGE_BONUS
            } else if self.later.contains(&id) || self.alternatives.contains(&id) {
                LATE_EXPLICIT_PAGE_BONUS * 0.5
            } else {
                0.0
            };
        }
        if self.is_next(id) {
            NEXT_PAGE_ITEM_BONUS
        } else if self.later.contains(&id) {
            LATER_PAGE_ITEM_BONUS
        } else if self.alternatives.contains(&id) {
            PAGE_ALTERNATIVE_BONUS
        } else {
            0.0
        }
    }

    fn min_commit_gold(&self, id: u32, total_gold: u32) -> u32 {
        let source = stacked_source(id);
        if !self.explicit || self.members.contains(&source) {
            COMMIT_GOLD
        } else if self.alternatives.contains(&source) {
            total_gold.div_ceil(2)
        } else {
            total_gold
                .saturating_mul(OFF_PAGE_COMMIT_TENTHS)
                .div_ceil(10)
        }
    }
}

#[derive(Debug, Clone)]
struct ThreatEval {
    score: f32,
    matched_count: u8,
    top_reason: Option<&'static str>,
    second_reason: Option<&'static str>,
    needs: Vec<ThreatNeed>,
}

#[must_use]
pub fn recommend_items(ctx: &ItemizationContext<'_>, db: &PatchDatabase) -> ItemizationAdvice {
    let local_player = ctx.in_game.players.iter().find(|p| p.is_local_player);
    let owned_ids: Vec<u32> =
        local_player.map_or_default(|p| p.items.iter().map(|it| it.id).collect());
    let local_role = local_player.map_or("", |p| p.role.as_str());
    let champ = db.champion_by_name(&ctx.in_game.active_champion);
    let identity = resolve_identity(champ, &owned_ids, local_role, db)
        .with_augments(picked_augments(ctx.in_game));
    let pool = champion_item_pool(ctx.meta);

    let completed_legendaries = count_completed_legendaries(&owned_ids, db);
    let target_slot = slot_from_completed_count(completed_legendaries);
    let build_complete = is_build_complete(ctx, &owned_ids, local_role, db);
    let build = build_context(ctx, db, &owned_ids, identity);
    let candidates = if build_complete {
        BTreeSet::new()
    } else {
        collect_legendary_candidates(ctx, db, &owned_ids, &build, (identity, pool.as_ref()))
    };
    let evidence = weigh_candidates(ctx.meta, db, &owned_ids, &candidates, target_slot);
    let (recommended_items, combat_summary, enemy_counters) = score_legendaries(
        ctx,
        db,
        (&owned_ids, &build),
        (identity, target_slot),
        (&candidates, &evidence),
    );

    let boots_candidates = if build_complete {
        Vec::new()
    } else {
        score_boots(ctx, db, (&owned_ids, &build), (identity, pool.as_ref()))
    };
    let boots_recommendation = boots_candidates.first().cloned();
    let boots_due = completed_legendaries >= 1
        && boots_recommendation.is_some()
        && !is_in_progress(recommended_items.first(), &build.page);

    let level = local_player.map_or(1, |p| p.level);
    let first_id = recommended_items.first().map(|r| r.item_id);
    let sitting_components = if build_complete {
        Vec::new()
    } else {
        detect_sitting_components(
            ctx,
            db,
            &owned_ids,
            (identity, level, completed_legendaries),
            (first_id, pool.as_ref(), &evidence),
        )
    };

    ItemizationAdvice {
        target_slot,
        planned_item: build.page.planned(build_complete),
        combat_summary,
        recommended_items,
        boots_recommendation,
        boots_candidates,
        boots_due,
        sitting_components,
        sell_advice: build_complete.then(|| swap_advice(ctx, db)).flatten(),
        enemy_counters,
    }
}

fn is_in_progress(item: Option<&ScoredItemRecommendation>, page: &PagePlan) -> bool {
    item.is_some_and(|r| committed_gold(r, page.min_commit_gold(r.item_id, r.total_gold)) > 0)
}

fn score_legendaries(
    ctx: &ItemizationContext<'_>,
    db: &PatchDatabase,
    state: (&[u32], &BuildContext),
    target: (ChampionIdentity, ItemSlot),
    pool: (&BTreeSet<u32>, &BTreeMap<u32, ItemEvidence>),
) -> (
    Vec<ScoredItemRecommendation>,
    Option<String>,
    Vec<EnemyCounters>,
) {
    let (identity, slot) = target;
    let (candidates, evidence) = pool;
    let combat = CombatOutlook::new(ctx, db, (candidates, identity), &state.1.axes);
    let params = ScorePoolParams {
        identity,
        slot,
        evidence,
        combat_edges: &combat.edges,
        is_boots: false,
        limit: usize::MAX,
    };
    let mut items = score_candidate_pool(ctx, db, state, &params);
    let counters = enemy_counters(ctx, db, (state.1, &params), &items);
    items.truncate(RECOMMENDED_LIMIT);
    let summary = combat.summary(&items, db);
    (items, summary, counters)
}

fn enemy_needs(enemy: &EnemyThreatSummary) -> Vec<ThreatNeed> {
    let mut needs = Vec::new();
    if enemy.damage_profile.magic >= 0.5 {
        needs.extend([ThreatNeed::AntiAp, ThreatNeed::Revive]);
    }
    if enemy.damage_profile.physical >= 0.5 {
        needs.extend([ThreatNeed::AntiAd, ThreatNeed::AntiCrit]);
    }
    for tag in &enemy.tags {
        match tag.as_str() {
            "Soin élevé" => needs.push(ThreatNeed::AntiHeal),
            "Tank PV" => needs.push(ThreatNeed::AntiHpTank),
            "Suppression" => needs.push(ThreatNeed::AntiCc),
            _ => {}
        }
    }
    needs
}

fn enemy_counters(
    ctx: &ItemizationContext<'_>,
    db: &PatchDatabase,
    scoring: (&BuildContext, &ScorePoolParams<'_>),
    pool: &[ScoredItemRecommendation],
) -> Vec<EnemyCounters> {
    let (build, params) = scoring;
    let answers: Vec<(&ScoredItemRecommendation, Vec<ThreatNeed>)> = pool
        .iter()
        .filter_map(|item| {
            let entry = db.item(item.item_id)?;
            Some((item, compute_threat_match(entry, ctx, params, build).needs))
        })
        .collect();
    ctx.threat
        .enemies
        .iter()
        .map(|enemy| {
            let needs = enemy_needs(enemy);
            EnemyCounters {
                champion: enemy.champion.clone(),
                items: answers
                    .iter()
                    .filter(|(_, met)| met.iter().any(|need| needs.contains(need)))
                    .take(COUNTERS_PER_ENEMY)
                    .map(|(item, _)| PlannedItem {
                        item_id: item.item_id,
                        name: item.name.clone(),
                    })
                    .collect(),
            }
        })
        .collect()
}

const fn committed_gold(item: &ScoredItemRecommendation, min_gold: u32) -> u32 {
    let spent = item.total_gold.saturating_sub(item.remaining_cost);
    if spent > 0 && spent >= min_gold {
        spent
    } else {
        0
    }
}

#[derive(Default)]
struct CombatOutlook {
    gains: BTreeMap<u32, CombatGain>,
    edges: BTreeMap<u32, f32>,
    durable: bool,
}

impl CombatOutlook {
    fn new(
        ctx: &ItemizationContext<'_>,
        db: &PatchDatabase,
        pool: (&BTreeSet<u32>, ChampionIdentity),
        axes: &StatAxes,
    ) -> Self {
        let (candidates, identity) = pool;
        let Some(model) = ctx
            .combat
            .filter(|_| identity.affinity != DamageAffinity::Support)
        else {
            return Self::default();
        };
        let durability = durability_share(axes);
        let entries = || candidates.iter().filter_map(|&id| db.item(id));
        let gains: BTreeMap<u32, CombatGain> = entries()
            .map(|entry| (entry.id, model.gain(entry, db)))
            .collect();
        let values: BTreeMap<u32, f32> = entries()
            .filter_map(|entry| {
                let gain = gains.get(&entry.id)?;
                let value = durability.mul_add(gain.ehp, (1.0 - durability) * gain.dps);
                let cost = u16::try_from(entry.gold.total.max(1)).unwrap_or(u16::MAX);
                Some((entry.id, value.max(0.0) * REFERENCE_GOLD / f32::from(cost)))
            })
            .collect();
        let peak = values.values().copied().fold(MIN_COMBAT_PEAK, f32::max);
        Self {
            gains,
            edges: values
                .into_iter()
                .map(|(id, value)| (id, value / peak))
                .collect(),
            durable: durability >= DURABLE_BUILD,
        }
    }

    fn summary(&self, items: &[ScoredItemRecommendation], db: &PatchDatabase) -> Option<String> {
        let top_is_defensive = items.first().is_some_and(|top| {
            top.threat_match_score >= 0.25
                && db
                    .item(top.item_id)
                    .is_some_and(|e| e.stats.armor >= 25.0 || e.stats.mr >= 25.0)
        });
        combat_summary(
            items
                .iter()
                .take(SUMMARY_TOP_ITEMS)
                .filter_map(|item| Some((item.name.as_str(), self.gains.get(&item.item_id)?))),
            self.durable || top_is_defensive,
        )
    }
}

fn soften_fringe_sittings(
    sittings: &mut [SittingComponentRecommendation],
    evidence: &BTreeMap<u32, ItemEvidence>,
) {
    for sitting in sittings {
        let min_pick = if sitting.kind == SittingComponentKind::AntiHeal {
            0.0
        } else {
            MIN_SITTING_PICK_RATE
        };
        let solid = sitting
            .upgrades_into
            .and_then(|id| evidence.get(&id))
            .is_some_and(|e| e.popularity >= SOLID_POPULARITY && e.pick_rate >= min_pick);
        if !solid {
            sitting.priority = sitting.priority.min(HINT_ONLY_PRIORITY);
        }
    }
}

fn is_build_complete(
    ctx: &ItemizationContext<'_>,
    owned_ids: &[u32],
    role: &str,
    db: &PatchDatabase,
) -> bool {
    let permanent = owned_ids
        .iter()
        .filter(|&&id| {
            db.item(id).is_some_and(|e| {
                e.tier == ItemTier::Legendary || e.exclusivity.contains(&ExclusivityGroup::Support)
            })
        })
        .count();
    let has_boots = owned_ids.iter().any(|&id| is_completed_boots(id, db));
    let boots_have_own_slot = ctx.map == GameMap::SummonersRift && normalize_role(role) == "BOTTOM";
    let boots_slot = usize::from(has_boots && !boots_have_own_slot);
    permanent + boots_slot >= MAX_BUILD_SLOTS
}

pub(super) fn build_context(
    ctx: &ItemizationContext<'_>,
    db: &PatchDatabase,
    owned_ids: &[u32],
    identity: ChampionIdentity,
) -> BuildContext {
    let (owned, owned_legendaries) = owned_axes(db, owned_ids);
    let axes = champion_axes(ctx.meta, db, (&owned, owned_legendaries));
    let owned_durability_share = durability_share(&owned);
    let mut covered = BTreeSet::new();
    let mut owned_on_hit = 0_usize;
    let mut owned_attack_speed = 0.0_f32;
    let mut owned_lethality = 0.0_f32;
    let mut owned_crit = 0.0_f32;
    for entry in owned_ids.iter().filter_map(|&id| db.item(id)) {
        owned_attack_speed += entry.stats.attack_speed;
        owned_lethality += entry.stats.lethality;
        owned_crit += entry.stats.crit_chance;
        if entry.tier == ItemTier::Legendary {
            if entry.tags.contains(&FunctionalTag::OnHit) {
                owned_on_hit += 1;
            }
            collect_covered_matches(entry, ctx.threat, identity, &mut covered);
        }
    }
    let champ_name = ctx.in_game.active_champion.trim();
    let crit_mult =
        if champ_name.eq_ignore_ascii_case("yasuo") || champ_name.eq_ignore_ascii_case("yone") {
            2.0
        } else {
            1.0
        };
    let effective_crit = owned_crit * crit_mult;
    let is_assassin_build = owned_lethality >= ASSASSIN_LETHALITY_FLOOR
        || (identity.primary == Some(ChampionArchetype::Assassin)
            && owned_on_hit < 2
            && effective_crit < CRIT_CARRY_FLOOR
            && owned_durability_share < BRUISER_DURABILITY_SHARE);
    BuildContext {
        axes,
        owned_axes: owned,
        owned_legendaries,
        owned_durability_share,
        owned_on_hit,
        owned_attack_speed,
        owned_crit: effective_crit,
        is_assassin_build,
        bonus_resists: owned_bonus_resists(owned_ids, db),
        augments: augment_axes(picked_augments(ctx.in_game)),
        pivots: AugmentPivots::new(picked_augments(ctx.in_game), identity),
        covered,
        covered_factor: durability_share(&axes).mul_add(0.75, 0.25),
        page: PagePlan::new(ctx.page, owned_ids),
    }
}

fn collect_covered_matches(
    entry: &ItemEntry,
    threat: &EnemyThreatProfile,
    identity: ChampionIdentity,
    covered: &mut BTreeSet<ThreatNeed>,
) {
    let mut defensive = Vec::new();
    collect_defensive_matches(entry, threat, &mut defensive);
    let has_armor = entry.stats.armor >= 25.0 || entry.tags.contains(&FunctionalTag::Stasis);
    let has_mr = entry.stats.mr >= 25.0 || entry.tags.contains(&FunctionalTag::SpellShield);
    covered.extend(defensive.into_iter().map(|hit| hit.need).filter(|&need| {
        (need != ThreatNeed::AntiAd || has_armor) && (need != ThreatNeed::AntiAp || has_mr)
    }));
    let mut offensive = Vec::new();
    collect_offensive_matches(entry, threat, identity, false, &mut offensive);
    covered.extend(offensive.into_iter().map(|hit| hit.need));
}

fn owned_bonus_resists(owned_ids: &[u32], db: &PatchDatabase) -> f32 {
    let stat_resists: f32 = owned_ids
        .iter()
        .filter_map(|&id| db.item(id))
        .map(|entry| entry.stats.armor + entry.stats.mr)
        .sum();
    let terminus = if owned_ids.contains(&TERMINUS_ITEM) {
        TERMINUS_MAX_RESISTS
    } else {
        0.0
    };
    stat_resists + terminus
}

const fn threat_weight(slot: ItemSlot) -> f32 {
    match slot {
        ItemSlot::Slot1 => 0.08,
        ItemSlot::Slot2 => 0.20,
        ItemSlot::Slot3 | ItemSlot::Boots => 0.48,
        ItemSlot::Slot4 => 0.56,
        ItemSlot::Slot5 => 0.64,
    }
}

pub(super) const fn slot_from_completed_count(count: usize) -> ItemSlot {
    match count {
        0 => ItemSlot::Slot1,
        1 => ItemSlot::Slot2,
        2 => ItemSlot::Slot3,
        3 => ItemSlot::Slot4,
        _ => ItemSlot::Slot5,
    }
}

pub(super) fn count_completed_legendaries(owned_ids: &[u32], db: &PatchDatabase) -> usize {
    owned_ids
        .iter()
        .filter(|&&id| db.item(id).is_some_and(|e| e.tier == ItemTier::Legendary))
        .count()
}

fn is_completed_boots(item_id: u32, db: &PatchDatabase) -> bool {
    db.item(item_id).is_some_and(|e| {
        e.tier == ItemTier::Boots && e.id != 1001 && e.id != 2422 && !e.from.is_empty()
    })
}

pub(super) fn is_tier2_boots_candidate(item_id: u32, db: &PatchDatabase) -> bool {
    db.item(item_id)
        .is_some_and(|e| e.tier == ItemTier::Boots && e.from.contains(&1001))
}

pub(super) fn resolve_identity(
    champ: Option<&ChampionProfile>,
    owned_ids: &[u32],
    role: &str,
    db: &PatchDatabase,
) -> ChampionIdentity {
    let archetypes = champ.map_or(&[][..], |c| c.archetypes.as_slice());
    let is_mage = archetypes.contains(&ChampionArchetype::Mage);
    let primary = archetypes.first().copied();

    let (mut magic_stat, mut physical_stat, mut heal_shield) = (0.0_f32, 0.0_f32, 0.0_f32);
    for &id in owned_ids {
        if let Some(entry) = db.item(id) {
            magic_stat += entry.stats.ap;
            physical_stat += entry.stats.ad;
            heal_shield += entry.stats.heal_shield_power;
        }
    }

    let base_magic = champ.map_or(0.5, |c| c.damage_profile.magic);
    let base_phys = champ.map_or(0.5, |c| c.damage_profile.physical);
    let norm_role = normalize_role(role);
    let support_build = norm_role == "UTILITY"
        || (norm_role.is_empty() && (heal_shield > 0.0 || magic_stat < 120.0));
    let affinity = if primary == Some(ChampionArchetype::Support) && support_build {
        DamageAffinity::Support
    } else if primary == Some(ChampionArchetype::Tank) && magic_stat < 80.0 && physical_stat < 60.0
    {
        DamageAffinity::Tank
    } else if magic_stat >= 60.0 && physical_stat >= 40.0 {
        DamageAffinity::Hybrid
    } else if magic_stat >= 60.0 || (physical_stat < 40.0 && (is_mage || base_magic >= 0.58)) {
        DamageAffinity::Magic
    } else if physical_stat >= 40.0 || base_phys >= 0.55 {
        DamageAffinity::Physical
    } else {
        DamageAffinity::Hybrid
    };

    ChampionIdentity {
        affinity,
        primary,
        secondary: archetypes.get(1).copied(),
        natural_damage: champ.map_or_else(DamageProfile::default, |c| c.damage_profile),
        protects_carry: affinity == DamageAffinity::Tank
            || norm_role == "UTILITY"
            || archetypes.contains(&ChampionArchetype::Support),
        converted: false,
    }
}

fn score_candidate_pool(
    ctx: &ItemizationContext<'_>,
    db: &PatchDatabase,
    state: (&[u32], &BuildContext),
    params: &ScorePoolParams<'_>,
) -> Vec<ScoredItemRecommendation> {
    let mut scored: Vec<ScoredItemRecommendation> = params
        .evidence
        .iter()
        .filter_map(|(&id, evidence)| score_candidate(ctx, db, state, params, (id, evidence)))
        .collect();

    let commitment = |item: &ScoredItemRecommendation| {
        if params.is_boots {
            0
        } else {
            committed_gold(
                item,
                state.1.page.min_commit_gold(item.item_id, item.total_gold),
            )
        }
    };
    scored.sort_by(|a, b| {
        commitment(b)
            .cmp(&commitment(a))
            .then_with(|| b.score.total_cmp(&a.score))
            .then_with(|| a.item_id.cmp(&b.item_id))
    });
    scored.truncate(params.limit);
    if let Some(first) = scored.first_mut().filter(|item| commitment(item) > 0) {
        first.short_reason = String::from("Item en cours");
    }
    scored
}

pub(super) fn score_candidate(
    ctx: &ItemizationContext<'_>,
    db: &PatchDatabase,
    state: (&[u32], &BuildContext),
    params: &ScorePoolParams<'_>,
    candidate: (u32, &ItemEvidence),
) -> Option<ScoredItemRecommendation> {
    let (owned_ids, build) = state;
    let (id, evidence) = candidate;
    let entry = db.item(id)?;
    let remaining = db.remaining_cost(id, owned_ids)?;
    let axes = stat_axes(&entry.stats);
    let fit = threat_fit(&axes, build, params);
    let mut threat = compute_threat_match(entry, ctx, params, build);
    threat.score *= fit;
    let coherence = build_coherence(id, &axes, build, params)
        * mismatched_defense_factor(entry, ctx.threat, params.is_boots);
    let (core_wr, augment_part, pivot) =
        augment_pivot(entry, (&axes, build), params, evidence.score() * coherence);
    let threat_part = threat_weight(params.slot) * threat.score;
    let page_part = build.page.bonus(id, params.slot, params.is_boots)
        + popularity_gap(params, build, id, core_wr);
    let combat_part = COMBAT_SHARE
        * threat_weight(params.slot)
        * params.combat_edges.get(&id).copied().unwrap_or(0.0);
    let ally = ally_match(entry, ctx, params.identity);
    let ally_part = ally.as_ref().map_or(0.0, |(score, _)| ALLY_WEIGHT * score);
    let progress = if params.is_boots {
        0.0
    } else {
        compute_progress_bonus(entry.gold.total, remaining)
    };
    let ally_reason = ally
        .map(|(_, reason)| reason)
        .filter(|_| ally_part >= ALLY_REASON_MIN && ally_part > threat_part);
    let (short_reason, detailed_reason) = format_item_reasons(
        entry,
        &threat,
        evidence,
        ctx.threat,
        (threat_part, ally_reason),
    );
    let short_reason = lead_reason(short_reason, (id, evidence), (build, params), pivot);

    Some(ScoredItemRecommendation {
        item_id: id,
        name: entry.name.clone(),
        total_gold: entry.gold.total,
        remaining_cost: remaining,
        score: (core_wr
            + threat_part
            + combat_part
            + ally_part
            + augment_part
            + progress
            + page_part)
            .clamp(0.0, 1.5),
        core_wr_score: core_wr,
        threat_match_score: threat.score,
        progress_bonus: progress,
        slot_win_rate: evidence.win_rate,
        short_reason,
        detailed_reason,
    })
}

fn lead_reason(
    reason: String,
    candidate: (u32, &ItemEvidence),
    plan: (&BuildContext, &ScorePoolParams<'_>),
    pivot: Option<&str>,
) -> String {
    let ((id, evidence), (build, params)) = (candidate, plan);
    if let Some(name) = pivot {
        return format!("Pivot {name}");
    }
    if !params.is_boots && build.page.is_next(id) && reason == popularity_label(evidence) {
        return format!("Suite du build {}", build.page.name);
    }
    reason
}

fn augment_pivot<'b>(
    entry: &ItemEntry,
    item: (&StatAxes, &'b BuildContext),
    params: &ScorePoolParams<'_>,
    core_wr: f32,
) -> (f32, f32, Option<&'b str>) {
    let (axes, build) = item;
    let synergy = AUGMENT_WEIGHT * augment_synergy(&build.augments, axes);
    if params.is_boots {
        return (core_wr, synergy, None);
    }
    let core_wr = if params.identity.opposes_conversion(entry) {
        core_wr * CONVERSION_PENALTY
    } else {
        core_wr
    };
    let Some((strength, name)) = build.pivots.get(entry, params.identity) else {
        return (core_wr, synergy, None);
    };
    let gap = evidence_peak(params, core_wr) - core_wr;
    (
        core_wr,
        strength.mul_add(gap + PIVOT_BONUS, synergy),
        Some(name),
    )
}

fn evidence_peak(params: &ScorePoolParams<'_>, floor: f32) -> f32 {
    params
        .evidence
        .values()
        .map(ItemEvidence::score)
        .fold(floor, f32::max)
}

fn popularity_gap(
    params: &ScorePoolParams<'_>,
    build: &BuildContext,
    id: u32,
    core_wr: f32,
) -> f32 {
    if params.is_boots
        || matches!(params.slot, ItemSlot::Slot4 | ItemSlot::Slot5)
        || !build.page.explicit
        || !build.page.is_next(id)
    {
        return 0.0;
    }
    evidence_peak(params, core_wr) - core_wr
}

fn is_auto_attacker(build: &BuildContext, identity: ChampionIdentity) -> bool {
    !build.is_assassin_build
        && identity.affinity != DamageAffinity::Magic
        && (build.owned_attack_speed >= AUTO_ATTACKER_AS_FLOOR || identity.is_marksman())
}

fn fold_attack_speed(mut axes: StatAxes) -> StatAxes {
    axes[1] += axes[2];
    axes[2] = 0.0;
    axes
}

fn mismatched_defense_factor(
    entry: &ItemEntry,
    threat: &EnemyThreatProfile,
    is_boots: bool,
) -> f32 {
    if is_boots || entry.id == GUARDIAN_ANGEL_ITEM || entry.tags.contains(&FunctionalTag::Stasis) {
        return 1.0;
    }
    let armor_only = entry.stats.armor >= 30.0 && entry.stats.mr < 1.0;
    let mr_only = entry.stats.mr >= 30.0 && entry.stats.armor < 1.0;
    if (armor_only && threat.magic_share >= 0.65 && threat.burst_ad < 0.35)
        || (mr_only && threat.physical_share >= 0.65 && threat.burst_ap < 0.35)
    {
        MISMATCHED_DEFENSE_FACTOR
    } else {
        1.0
    }
}

fn pure_defense_capstone_fit(
    build: &BuildContext,
    identity: ChampionIdentity,
    slot: ItemSlot,
) -> f32 {
    let magic_bruiser_floor = if identity.is_fighter_or_tank() {
        BRUISER_DURABILITY_SHARE
    } else {
        MAGE_TANK_DURABILITY_SHARE
    };
    if (identity.affinity == DamageAffinity::Support && !identity.is_fighter_or_tank())
        || build.is_assassin_build
        || (identity.affinity == DamageAffinity::Magic
            && build.owned_durability_share < magic_bruiser_floor)
    {
        return 0.0;
    }
    let durable_or_onhit = build.owned_durability_share >= BRUISER_DURABILITY_SHARE
        || build.owned_on_hit >= 2
        || identity.affinity == DamageAffinity::Tank;
    match slot {
        ItemSlot::Slot4 if durable_or_onhit => 0.85,
        ItemSlot::Slot5 if durable_or_onhit => 1.0,
        ItemSlot::Slot5 => 0.85,
        _ => 0.0,
    }
}

fn threat_fit(item_axes: &StatAxes, build: &BuildContext, params: &ScorePoolParams<'_>) -> f32 {
    if params.is_boots {
        return 1.0;
    }
    let base_fit = if is_auto_attacker(build, params.identity) {
        kit_fit(
            &fold_attack_speed(build.axes),
            &fold_attack_speed(*item_axes),
        )
    } else {
        kit_fit(&build.axes, item_axes)
    };
    if durability_share(item_axes) < PURE_DEFENSE_SHARE {
        return base_fit;
    }
    let floor = match params.slot {
        ItemSlot::Slot3 => (durability_share(&build.axes) * 2.0).min(1.0),
        other => pure_defense_capstone_fit(build, params.identity, other),
    };
    base_fit.max(floor)
}

fn build_coherence(
    id: u32,
    item_axes: &StatAxes,
    build: &BuildContext,
    params: &ScorePoolParams<'_>,
) -> f32 {
    if params.is_boots
        || build.owned_legendaries < 2
        || durability_share(item_axes) >= COHERENCE_DEFENSE_SHARE
        || (params.slot != ItemSlot::Slot5
            && build.page.explicit
            && build.page.members.contains(&stacked_source(id)))
    {
        return 1.0;
    }
    let mut ref_axes = build.owned_axes;
    let crit_capped = build.owned_crit >= CRIT_CAP_THRESHOLD;
    if crit_capped {
        ref_axes[3] = 0.0;
    }
    let fit = if is_auto_attacker(build, params.identity) {
        offense_fit(&fold_attack_speed(ref_axes), &fold_attack_speed(*item_axes))
    } else {
        offense_fit(&ref_axes, item_axes)
    };
    let base = fit.map_or(1.0, |v| v.mul_add(0.45, 0.55));
    let crit_penalty = if crit_capped {
        crit_share(item_axes).mul_add(-0.65, 1.0)
    } else {
        1.0
    };
    base * crit_penalty
}

pub(super) fn collect_legendary_candidates(
    ctx: &ItemizationContext<'_>,
    db: &PatchDatabase,
    owned_ids: &[u32],
    build: &BuildContext,
    champion: (ChampionIdentity, Option<&BTreeSet<u32>>),
) -> BTreeSet<u32> {
    let (identity, pool) = champion;
    let known = ctx
        .meta
        .core_items
        .iter()
        .copied()
        .chain(ctx.meta.slot_priors.values().flatten().map(|s| s.item_id));
    let situational = || {
        db.purchasable_items(ctx.map)
            .into_iter()
            .filter(move |entry| is_situational_fit(entry, identity))
            .map(|entry| entry.id)
    };
    let mut ids: BTreeSet<u32> =
        pool.map_or_else(|| known.chain(situational()).collect(), Clone::clone);
    if build.pivots.conversion.is_some() {
        ids.extend(situational());
    }
    ids.extend(build.pivots.items.keys());
    ids.extend(late_defensive_candidates(ctx, build, identity));
    ids.extend(ctx.page.into_iter().flat_map(|active| {
        active.page.items.iter().flat_map(|slot| {
            std::iter::once(slot.item.id).chain(slot.alternatives.iter().map(|alt| alt.item.id))
        })
    }));

    ids.into_iter()
        .filter(|&id| {
            id != SNOWBALL_ONLY_ITEM
                && db.item(id).is_some_and(|e| e.tier == ItemTier::Legendary)
                && db.can_purchase_item(id, owned_ids, ctx.map).is_ok()
        })
        .collect()
}

fn late_defensive_candidates(
    ctx: &ItemizationContext<'_>,
    build: &BuildContext,
    identity: ChampionIdentity,
) -> Vec<u32> {
    let slot = slot_from_completed_count(build.owned_legendaries);
    if pure_defense_capstone_fit(build, identity, slot) <= 0.0 {
        return Vec::new();
    }
    let mut extra = Vec::new();
    let threat = ctx.threat;
    if threat.crit_dps >= 0.62 && threat.physical_share >= 0.58 {
        extra.push(RANDUIN_ITEM);
    }
    let heavy_damage = threat.physical_share >= 0.68
        || threat.burst_ad >= 0.55
        || threat.magic_share >= 0.65
        || threat.burst_ap >= 0.55
        || (threat.burst_ad >= 0.42 && threat.burst_ap >= 0.42);
    if heavy_damage
        && (build.bonus_resists >= 40.0 || build.owned_durability_share >= BRUISER_DURABILITY_SHARE)
    {
        extra.push(JAKSHO_ITEM);
    }
    if threat.magic_share >= 0.68
        && (threat.burst_ap >= 0.55 || threat.poke >= 0.55)
        && (identity.affinity == DamageAffinity::Tank
            || !build.covered.contains(&ThreatNeed::AntiAp))
    {
        extra.push(KAENIC_ITEM);
    }
    extra
}

fn is_situational_fit(entry: &ItemEntry, identity: ChampionIdentity) -> bool {
    if entry.tags.is_empty() && entry.stats.armor_pen_pct < 0.15 && entry.stats.magic_pen_pct < 0.15
    {
        return false;
    }
    let s = &entry.stats;
    match identity.affinity {
        DamageAffinity::Magic => {
            s.ad < 1.0 && s.crit_chance < 0.01 && s.lethality < 1.0 && s.ap >= 30.0
        }
        DamageAffinity::Physical => {
            if s.ap >= 20.0 && s.ad < 1.0 {
                return false;
            }
            if identity.is_marksman() {
                s.ad >= 25.0 || s.attack_speed >= 0.20 || s.crit_chance >= 0.15
            } else if identity.is_assassin() {
                s.ad >= 30.0 || s.lethality >= 8.0
            } else {
                s.ad >= 25.0 || (s.hp >= 250.0 && (s.armor >= 30.0 || s.mr >= 30.0))
            }
        }
        DamageAffinity::Hybrid => s.ap >= 30.0 || s.ad >= 25.0 || s.attack_speed >= 0.25,
        DamageAffinity::Tank => {
            s.crit_chance < 0.01
                && s.lethality < 1.0
                && s.ap < 40.0
                && (s.hp >= 200.0 || s.armor >= 35.0 || s.mr >= 35.0)
        }
        DamageAffinity::Support => {
            s.heal_shield_power > 0.0
                || s.mana_regen_pct >= 0.50
                || entry.tags.contains(&FunctionalTag::AntiHeal)
                || entry.tags.contains(&FunctionalTag::AntiCc)
                || (s.hp >= 200.0 && (s.armor >= 20.0 || s.mr >= 20.0))
        }
    }
}

pub(super) fn is_bootless_champion(name: &str) -> bool {
    name.trim().eq_ignore_ascii_case("cassiopeia")
}

fn score_boots(
    ctx: &ItemizationContext<'_>,
    db: &PatchDatabase,
    state: (&[u32], &BuildContext),
    champion: (ChampionIdentity, Option<&BTreeSet<u32>>),
) -> Vec<ScoredItemRecommendation> {
    if is_bootless_champion(&ctx.in_game.active_champion) {
        return Vec::new();
    }
    let (owned_ids, _) = state;
    let (identity, pool) = champion;
    if owned_ids.iter().any(|&id| is_completed_boots(id, db)) {
        return Vec::new();
    }
    let mut ids = BTreeSet::new();
    if let Some(stats) = ctx.meta.slot_priors.get(&ItemSlot::Boots) {
        for stat in stats {
            let _ = ids.insert(stat.item_id);
        }
    }
    for entry in db.purchasable_items(ctx.map) {
        if is_tier2_boots_candidate(entry.id, db) && is_boots_fit(entry, identity) {
            let _ = ids.insert(entry.id);
        }
    }

    let allow_steelcaps = ctx.threat.physical_share >= 0.65
        || ctx.threat.crit_dps >= 0.60
        || ctx.threat.burst_ad >= 0.55;
    let allow_mercs = ctx.threat.hard_cc >= 0.62
        || (ctx.threat.magic_share >= 0.65 && ctx.threat.burst_ap >= 0.50);
    let valid: BTreeSet<u32> = ids
        .into_iter()
        .filter(|&id| {
            let defensive_override = (id == 3047 && allow_steelcaps) || (id == 3111 && allow_mercs);
            is_tier2_boots_candidate(id, db)
                && (defensive_override || pool.is_none_or(|p| p.contains(&id)))
                && db.can_purchase_item(id, owned_ids, ctx.map).is_ok()
        })
        .collect();

    let evidence = weigh_candidates(ctx.meta, db, owned_ids, &valid, ItemSlot::Boots);
    score_candidate_pool(
        ctx,
        db,
        state,
        &ScorePoolParams {
            identity,
            slot: ItemSlot::Boots,
            evidence: &evidence,
            combat_edges: &BTreeMap::new(),
            is_boots: true,
            limit: 3,
        },
    )
}

fn is_boots_fit(entry: &ItemEntry, identity: ChampionIdentity) -> bool {
    match entry.id {
        3020 => matches!(
            identity.affinity,
            DamageAffinity::Magic | DamageAffinity::Hybrid
        ),
        3006 => identity.is_marksman() || identity.affinity == DamageAffinity::Hybrid,
        3047 | 3111 | 3009 | 3158 => true,
        _ => entry.stats.move_speed_flat >= 40.0,
    }
}

const PROGRESS_GOLD_SCALE: f32 = 3000.0;

fn compute_progress_bonus(total_gold: u32, remaining_cost: u32) -> f32 {
    if total_gold == 0 || remaining_cost >= total_gold {
        return 0.0;
    }
    let spent = f32::from(u16::try_from(total_gold - remaining_cost).unwrap_or(u16::MAX));
    ((spent / PROGRESS_GOLD_SCALE) * 0.22).clamp(0.0, 0.22)
}

fn compute_threat_match(
    entry: &ItemEntry,
    ctx: &ItemizationContext<'_>,
    params: &ScorePoolParams<'_>,
    build: &BuildContext,
) -> ThreatEval {
    let mut hits: Vec<ThreatHit> = Vec::new();
    collect_defensive_matches(entry, ctx.threat, &mut hits);
    if entry.id == GUARDIAN_ANGEL_ITEM
        && params.slot == ItemSlot::Slot5
        && ctx.threat.burst_ap >= 0.55
        && !hits.iter().any(|h| h.need == ThreatNeed::AntiAd)
    {
        hits.push(ThreatHit {
            need: ThreatNeed::Revive,
            score: ctx.threat.burst_ap * 0.52,
            label: "Anti-burst",
        });
    }
    collect_offensive_matches(
        entry,
        ctx.threat,
        params.identity,
        params.is_boots,
        &mut hits,
    );
    let covered_factor = if entry.id == JAKSHO_ITEM
        && build.bonus_resists >= 40.0
        && build.owned_durability_share < BRUISER_DURABILITY_SHARE
    {
        build.covered_factor.max(JAKSHO_MULTIPLIER_COVERED)
    } else {
        build.covered_factor
    };
    for hit in &mut hits {
        if hit.need == ThreatNeed::AntiHeal && ctx.allies.anti_heal_covered {
            hit.score *= COVERED_ANTI_HEAL;
        }
        if build.covered.contains(&hit.need) {
            hit.score *= covered_factor;
        }
    }

    hits.sort_by(|a, b| b.score.total_cmp(&a.score));
    let strong_hits = u8::try_from(hits.iter().filter(|h| h.score >= 0.34).count()).unwrap_or(0);
    let primary = hits.first().map_or(0.0, |h| h.score);
    let secondary = hits.get(1).map_or(0.0, |h| h.score);
    let dual_bonus = if strong_hits >= 2 { 0.12 } else { 0.0 };
    let resist_synergy = if entry.id == JAKSHO_ITEM && primary > 0.0 && build.bonus_resists >= 40.0
    {
        (build.bonus_resists / 100.0).clamp(0.0, 1.0) * 0.14
    } else {
        0.0
    };
    let score = (0.85_f32.mul_add(primary, 0.24_f32.mul_add(secondary, dual_bonus))
        + resist_synergy)
        .clamp(0.0, 1.0);

    ThreatEval {
        score,
        matched_count: strong_hits,
        top_reason: hits.first().map(|h| h.label),
        second_reason: hits.get(1).map(|h| h.label),
        needs: strong_needs(&hits),
    }
}

fn strong_needs(hits: &[ThreatHit]) -> Vec<ThreatNeed> {
    hits.iter()
        .filter(|h| h.score >= ANSWER_FLOOR)
        .map(|h| h.need)
        .collect()
}

fn ally_match(
    entry: &ItemEntry,
    ctx: &ItemizationContext<'_>,
    identity: ChampionIdentity,
) -> Option<(f32, String)> {
    let carry = identity
        .protects_carry
        .then(|| carry_match(entry, ctx.allies, ctx.threat))
        .flatten();
    let team = team_damage_match(entry, ctx.allies.damage, identity.natural_damage)
        .map(|(score, label)| (score, String::from(label)));
    [carry, team]
        .into_iter()
        .flatten()
        .max_by(|a, b| a.0.abs().total_cmp(&b.0.abs()))
}

fn team_damage_match(
    entry: &ItemEntry,
    team: DamageProfile,
    natural: DamageProfile,
) -> Option<(f32, &'static str)> {
    let total = (team.physical + team.magic).max(0.001);
    let has = |tag: FunctionalTag| entry.tags.contains(&tag);
    if team.physical / total >= TEAM_SKEW {
        if has(FunctionalTag::AllyPhysicalAmp) {
            return Some((0.60, "Équipe AD"));
        }
        if entry.stats.ap >= 40.0 && natural.magic >= HYBRID_SHARE {
            return Some((0.50, "Pivot AP"));
        }
    } else if team.magic / total >= TEAM_SKEW {
        if has(FunctionalTag::AllyMagicAmp) {
            return Some((0.60, "Équipe AP"));
        }
        if entry.stats.ad >= 25.0 && natural.physical >= HYBRID_SHARE {
            return Some((0.50, "Pivot AD"));
        }
    }
    None
}

fn carry_match(
    entry: &ItemEntry,
    allies: &AllyProfile,
    threat: &EnemyThreatProfile,
) -> Option<(f32, String)> {
    let carry = allies.carry.as_ref()?;
    let has = |tag: FunctionalTag| entry.tags.contains(&tag);
    let control = threat.hard_cc.max(threat.suppression);
    let buff = |suits: bool| if suits { 1.0 } else { -0.5 };
    let (fit, verb) = if has(FunctionalTag::CarryProtection) {
        (0.9, "Protège")
    } else if has(FunctionalTag::CarryAttackBuff) {
        (buff(carry.is_auto_attacker), "Renforce")
    } else if has(FunctionalTag::CarryMagicBuff) {
        (buff(carry.damage_profile.magic >= 0.5), "Renforce")
    } else if has(FunctionalTag::CarryCleanse) && control >= CARRY_CC_MIN {
        (control, "Purge")
    } else {
        return None;
    };
    Some((
        fit * carry.threat_score,
        format!("{verb} {}", carry.champion),
    ))
}

fn collect_defensive_matches(
    entry: &ItemEntry,
    threat: &EnemyThreatProfile,
    hits: &mut Vec<ThreatHit>,
) {
    let has = |tag: FunctionalTag| entry.tags.contains(&tag);
    if (has(FunctionalTag::AntiBurstAp) || entry.stats.mr >= 25.0)
        && (threat.burst_ap >= 0.42 || threat.magic_share >= 0.56)
    {
        let level = threat.burst_ap.max(threat.magic_share * 0.90);
        hits.push(ThreatHit {
            need: ThreatNeed::AntiAp,
            score: level * 0.88,
            label: "Anti-AP",
        });
    }
    let anti_ad_ready = (has(FunctionalTag::AntiBurstAd) && threat.burst_ad >= 0.42)
        || ((has(FunctionalTag::Stasis) || entry.stats.armor >= 25.0)
            && (threat.burst_ad >= 0.42 || threat.physical_share >= 0.60));
    if anti_ad_ready {
        let level = threat.burst_ad.max(threat.physical_share * 0.88);
        let label = if has(FunctionalTag::Stasis) {
            "Stase AD"
        } else {
            "Anti-AD"
        };
        hits.push(ThreatHit {
            need: ThreatNeed::AntiAd,
            score: level * 0.88,
            label,
        });
    }
    if (has(FunctionalTag::AntiCrit) || has(FunctionalTag::AttackSpeedSlow))
        && threat.crit_dps >= 0.45
    {
        hits.push(ThreatHit {
            need: ThreatNeed::AntiCrit,
            score: threat.crit_dps * 0.84,
            label: "Anti-crit",
        });
    }
    if (has(FunctionalTag::AntiCc)
        || has(FunctionalTag::Tenacity)
        || has(FunctionalTag::SpellShield))
        && (threat.hard_cc >= 0.50 || threat.suppression >= 0.60)
    {
        let level = threat.hard_cc.max(threat.suppression);
        hits.push(ThreatHit {
            need: ThreatNeed::AntiCc,
            score: level * 0.82,
            label: "Anti-CC",
        });
    }
}

fn collect_offensive_matches(
    entry: &ItemEntry,
    threat: &EnemyThreatProfile,
    identity: ChampionIdentity,
    is_boots: bool,
    hits: &mut Vec<ThreatHit>,
) {
    let has = |tag: FunctionalTag| entry.tags.contains(&tag);
    if has(FunctionalTag::AntiHeal) && threat.healing >= 0.45 {
        hits.push(ThreatHit {
            need: ThreatNeed::AntiHeal,
            score: threat.healing * 0.94,
            label: "Anti-soin",
        });
    }
    if has(FunctionalTag::AntiShield) && threat.shielding >= 0.50 {
        hits.push(ThreatHit {
            need: ThreatNeed::AntiShield,
            score: threat.shielding * 0.90,
            label: "Anti-bouclier",
        });
    }
    if (has(FunctionalTag::AntiHpTank) || has(FunctionalTag::Burn)) && threat.hp_stacking >= 0.45 {
        hits.push(ThreatHit {
            need: ThreatNeed::AntiHpTank,
            score: threat.hp_stacking * 0.90,
            label: "Anti-tanks PV",
        });
    }
    if (has(FunctionalTag::AntiArmor) || entry.stats.armor_pen_pct >= 0.20)
        && threat.armor_stacking >= 0.42
    {
        hits.push(ThreatHit {
            need: ThreatNeed::AntiArmor,
            score: threat.armor_stacking * 0.88,
            label: "Armure",
        });
    }
    if (has(FunctionalTag::AntiMr) || entry.stats.magic_pen_pct >= 0.20)
        && threat.mr_stacking >= 0.42
    {
        hits.push(ThreatHit {
            need: ThreatNeed::AntiMr,
            score: threat.mr_stacking * 0.88,
            label: "Péné RM",
        });
    }
    if is_boots {
        collect_offensive_boots_match(entry, threat, identity, hits);
    }
}

fn collect_offensive_boots_match(
    entry: &ItemEntry,
    threat: &EnemyThreatProfile,
    identity: ChampionIdentity,
    hits: &mut Vec<ThreatHit>,
) {
    let calm_defense = threat.burst_ad < 0.45 && threat.burst_ap < 0.45 && threat.hard_cc < 0.55;
    if entry.id == 3020 && identity.affinity == DamageAffinity::Magic && threat.mr_stacking < 0.50 {
        if calm_defense {
            hits.push(ThreatHit {
                need: ThreatNeed::BootsOffense,
                score: 0.62,
                label: "Burst magique",
            });
        }
    } else if entry.id == 3006 && identity.is_marksman() {
        if calm_defense {
            hits.push(ThreatHit {
                need: ThreatNeed::BootsOffense,
                score: 0.62,
                label: "DPS attaque",
            });
        }
    } else if entry.id == 3158 && calm_defense {
        hits.push(ThreatHit {
            need: ThreatNeed::BootsOffense,
            score: 0.46,
            label: "Tempo sorts",
        });
    } else if entry.id == 3009 && threat.poke >= 0.55 {
        hits.push(ThreatHit {
            need: ThreatNeed::BootsOffense,
            score: threat.poke * 0.65,
            label: "Mobilité",
        });
    }
}

fn format_item_reasons(
    entry: &ItemEntry,
    eval: &ThreatEval,
    evidence: &ItemEvidence,
    threat: &EnemyThreatProfile,
    adjustments: (f32, Option<String>),
) -> (String, String) {
    let (threat_part, ally_reason) = adjustments;
    let popularity = popularity_label(evidence);
    let short_reason = ally_reason
        .or_else(|| {
            (threat_part >= 0.10)
                .then(|| build_threat_reason(eval, threat))
                .flatten()
        })
        .unwrap_or_else(|| popularity.clone());
    let lead = if short_reason == popularity || evidence.win_rate.is_none() {
        short_reason.clone()
    } else {
        format!("{short_reason} ({popularity})")
    };
    let detailed_reason = if entry.passive_summary.is_empty() {
        lead
    } else {
        format!("{lead} — {}", entry.passive_summary)
    };
    (short_reason, detailed_reason)
}

pub(super) fn popularity_label(evidence: &ItemEvidence) -> String {
    let Some(win_rate) = evidence.win_rate else {
        return String::from("Core champion");
    };
    let pick = (evidence.pick_rate * 100.0).round();
    let wr = (win_rate * 100.0).round();
    format!("Joué {pick:.0}\u{202f}% · WR {wr:.0}\u{202f}%")
}

fn build_threat_reason(eval: &ThreatEval, threat: &EnemyThreatProfile) -> Option<String> {
    let first = eval.top_reason?;
    if eval.matched_count >= 2
        && let Some(second) = eval.second_reason
    {
        return Some(format!("{first} + {second}"));
    }
    if first == "Anti-AP" {
        let pct = (threat.magic_share * 100.0).round();
        if let Some(primary) = &threat.primary_threat
            && primary.damage_profile.magic >= 0.50
        {
            return Some(format!(
                "{pct:.0}\u{202f}% AP · {} {}/{}",
                primary.champion, primary.kills, primary.deaths
            ));
        }
        return Some(format!("{pct:.0}\u{202f}% dégâts AP"));
    }
    if (first == "Anti-AD" || first == "Stase AD")
        && let Some(primary) = &threat.primary_threat
        && primary.damage_profile.physical >= 0.50
    {
        return Some(format!("{first} • {}", primary.champion));
    }
    Some(String::from(first))
}

fn detect_sitting_components(
    ctx: &ItemizationContext<'_>,
    db: &PatchDatabase,
    owned_ids: &[u32],
    player_state: (ChampionIdentity, u8, usize),
    targets: (
        Option<u32>,
        Option<&BTreeSet<u32>>,
        &BTreeMap<u32, ItemEvidence>,
    ),
) -> Vec<SittingComponentRecommendation> {
    let (identity, level, completed_legendaries) = player_state;
    let (top_target, pool, evidence) = targets;
    let mut out: Vec<SittingComponentRecommendation> = [
        maybe_anti_heal_sitting(ctx, db, owned_ids, (identity, pool)),
        maybe_hexdrinker_sitting(
            ctx,
            db,
            owned_ids,
            (identity, completed_legendaries, top_target),
        ),
        maybe_seekers_sitting(
            ctx,
            db,
            owned_ids,
            (identity, completed_legendaries, top_target),
        ),
        maybe_qss_sitting(ctx, db, owned_ids, identity, level),
    ]
    .into_iter()
    .flatten()
    .filter(|sitting| {
        sitting.kind == SittingComponentKind::AntiHeal
            || fits_champion_pool(pool, sitting.item_id, sitting.upgrades_into)
    })
    .collect();
    if pool.is_some() {
        soften_fringe_sittings(&mut out, evidence);
    }
    if completed_legendaries == 0
        && let Some(mana) = maybe_early_mana_sitting(ctx, db, owned_ids, top_target)
    {
        out.push(mana);
    }

    out.sort_by(|a, b| {
        b.priority
            .total_cmp(&a.priority)
            .then_with(|| a.item_id.cmp(&b.item_id))
    });
    out
}

fn fits_champion_pool(pool: Option<&BTreeSet<u32>>, item_id: u32, upgrade: Option<u32>) -> bool {
    pool.is_none_or(|p| p.contains(&item_id) || upgrade.is_some_and(|u| p.contains(&u)))
}

fn build_sitting(
    ctx: &ItemizationContext<'_>,
    db: &PatchDatabase,
    owned_ids: &[u32],
    spec: (SittingComponentKind, u32, f32, Option<u32>),
    short_reason: String,
) -> Option<SittingComponentRecommendation> {
    let (kind, item_id, priority, upgrades_into) = spec;
    if owned_ids.contains(&item_id) || db.can_purchase_item(item_id, owned_ids, ctx.map).is_err() {
        return None;
    }
    let entry = db.item(item_id)?;
    let (remaining_cost, slot_delta, _) = recipe_purchase_delta(db, item_id, owned_ids)?;
    if i16::from(ctx.in_game.free_item_slots) < i16::from(slot_delta) {
        return None;
    }
    Some(SittingComponentRecommendation {
        kind,
        item_id,
        name: entry.name.clone(),
        remaining_cost,
        priority: priority.clamp(0.0, 1.0),
        short_reason,
        upgrades_into,
    })
}

fn maybe_anti_heal_sitting(
    ctx: &ItemizationContext<'_>,
    db: &PatchDatabase,
    owned_ids: &[u32],
    champion: (ChampionIdentity, Option<&BTreeSet<u32>>),
) -> Option<SittingComponentRecommendation> {
    let (identity, pool) = champion;
    if ctx.threat.healing < 0.48 {
        return None;
    }
    let already_has = owned_ids.iter().any(|&id| {
        db.item(id)
            .is_some_and(|e| e.tags.contains(&FunctionalTag::AntiHeal))
    });
    if already_has {
        return None;
    }
    let (magic, tank, mortal, chempunk) = ((3916, 3165), (3076, 3075), (3123, 3033), (3123, 6609));
    let preference = match identity.affinity {
        DamageAffinity::Magic | DamageAffinity::Support => [magic, tank, chempunk, mortal],
        DamageAffinity::Tank => [tank, chempunk, mortal, magic],
        DamageAffinity::Physical | DamageAffinity::Hybrid if identity.is_marksman() => {
            [mortal, chempunk, tank, magic]
        }
        DamageAffinity::Physical | DamageAffinity::Hybrid => [chempunk, mortal, tank, magic],
    };
    let (comp_id, upgrade_id) = preference
        .into_iter()
        .find(|&(comp, upgrade)| {
            fits_champion_pool(pool, comp, Some(upgrade))
                && db.can_purchase_item(upgrade, owned_ids, ctx.map).is_ok()
        })
        .map(|(comp, upgrade)| (comp, Some(upgrade)))
        .or_else(|| {
            preference
                .into_iter()
                .find(|&(comp, upgrade)| fits_champion_pool(pool, comp, Some(upgrade)))
                .map(|(comp, _)| (comp, None))
        })?;
    let needed = ctx.threat.healing.mul_add(0.45, 0.50);
    let (priority, reason) = if ctx.allies.anti_heal_covered {
        (needed * 0.5, "Anti-heal déjà pris par l'équipe")
    } else {
        (needed, "Anti-heal 800g")
    };
    build_sitting(
        ctx,
        db,
        owned_ids,
        (
            SittingComponentKind::AntiHeal,
            comp_id,
            priority,
            upgrade_id,
        ),
        String::from(reason),
    )
}

fn maybe_hexdrinker_sitting(
    ctx: &ItemizationContext<'_>,
    db: &PatchDatabase,
    owned_ids: &[u32],
    state: (ChampionIdentity, usize, Option<u32>),
) -> Option<SittingComponentRecommendation> {
    let (identity, completed_legendaries, top_target) = state;
    if !matches!(
        identity.affinity,
        DamageAffinity::Physical | DamageAffinity::Hybrid
    ) || (completed_legendaries > MAX_DEFENSIVE_SITTING_LEGENDARIES && top_target != Some(3156))
    {
        return None;
    }
    let ap_pressure = ctx.threat.burst_ap >= 0.48
        || (ctx.threat.magic_share >= 0.56
            && (ctx.lane_diff <= -350 || ctx.threat.burst_ap >= 0.35));
    if !ap_pressure || owned_ids.contains(&3156) {
        return None;
    }
    let priority = ctx
        .threat
        .burst_ap
        .max(ctx.threat.magic_share)
        .mul_add(0.35, 0.58);
    build_sitting(
        ctx,
        db,
        owned_ids,
        (SittingComponentKind::Hexdrinker, 3155, priority, Some(3156)),
        String::from("Tampon anti-burst AP"),
    )
}

fn maybe_seekers_sitting(
    ctx: &ItemizationContext<'_>,
    db: &PatchDatabase,
    owned_ids: &[u32],
    state: (ChampionIdentity, usize, Option<u32>),
) -> Option<SittingComponentRecommendation> {
    let (identity, completed_legendaries, top_target) = state;
    if !matches!(
        identity.affinity,
        DamageAffinity::Magic | DamageAffinity::Hybrid
    ) || (completed_legendaries > MAX_DEFENSIVE_SITTING_LEGENDARIES && top_target != Some(3157))
        || ctx.threat.burst_ad < 0.48
        || owned_ids.contains(&3157)
    {
        return None;
    }
    let priority = ctx.threat.burst_ad.mul_add(0.32, 0.60);
    build_sitting(
        ctx,
        db,
        owned_ids,
        (
            SittingComponentKind::SeekersArmguard,
            2420,
            priority,
            Some(3157),
        ),
        String::from("Stase anti-assassin AD"),
    )
}

fn maybe_qss_sitting(
    ctx: &ItemizationContext<'_>,
    db: &PatchDatabase,
    owned_ids: &[u32],
    identity: ChampionIdentity,
    level: u8,
) -> Option<SittingComponentRecommendation> {
    if level < 6 || matches!(identity.affinity, DamageAffinity::Tank) || owned_ids.contains(&3139) {
        return None;
    }
    if ctx.threat.suppression < 0.65 && ctx.threat.hard_cc < 0.78 {
        return None;
    }
    let priority = if ctx.threat.suppression >= 0.65 {
        0.92
    } else {
        0.70
    };
    let upgrade = (identity.affinity == DamageAffinity::Physical).then_some(3139);
    build_sitting(
        ctx,
        db,
        owned_ids,
        (
            SittingComponentKind::QuicksilverSash,
            3140,
            priority,
            upgrade,
        ),
        String::from("Purge suppression / CC"),
    )
}

fn planned_slot2(ctx: &ItemizationContext<'_>, anchor: u32) -> Option<u32> {
    let anchor = stacked_source(anchor);
    if let Some(active) = ctx.page {
        return active
            .page
            .items
            .first()
            .filter(|slot| slot.item.id == anchor)
            .and_then(|_| active.page.items.get(1))
            .map(|slot| slot.item.id);
    }
    ctx.meta
        .core_items
        .first()
        .filter(|&&first| stacked_source(first) == anchor)
        .and_then(|_| ctx.meta.core_items.get(1).copied())
}

fn maybe_early_mana_sitting(
    ctx: &ItemizationContext<'_>,
    db: &PatchDatabase,
    owned_ids: &[u32],
    top_target: Option<u32>,
) -> Option<SittingComponentRecommendation> {
    if owned_ids.contains(&3802) || owned_ids.contains(&3070) {
        return None;
    }
    let anchor = top_target.or_else(|| ctx.meta.core_items.first().copied())?;
    if db.is_recipe_component(anchor, 3802) {
        return build_sitting(
            ctx,
            db,
            owned_ids,
            (SittingComponentKind::EarlyMana, 3802, 0.72, Some(anchor)),
            String::from("Spike mana early"),
        );
    }
    let tear_upgrade = [Some(anchor), planned_slot2(ctx, anchor)]
        .into_iter()
        .flatten()
        .find(|&id| {
            db.is_recipe_component(id, 3070) && db.can_purchase_item(id, owned_ids, ctx.map).is_ok()
        });
    if let Some(upgrade) = tear_upgrade {
        return build_sitting(
            ctx,
            db,
            owned_ids,
            (SittingComponentKind::EarlyMana, 3070, 0.70, Some(upgrade)),
            String::from("Stack Larme tôt"),
        );
    }
    None
}
