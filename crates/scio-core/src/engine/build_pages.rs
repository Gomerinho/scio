use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::data::types::{FunctionalTag, GameMap, ItemEntry, ItemTier, PatchDatabase};
use crate::engine::build_insight::{BuildInsight, describe_build_variants, page_name};
use crate::engine::champ_select::{ResolvedItemRef, resolve_item, resolve_items};
use crate::engine::evidence::{
    ItemEvidence, StatAxes, champion_item_pool, kit_fit, stacked_source, stat_axes,
    weigh_candidates,
};
use crate::engine::items::{
    SNOWBALL_ONLY_ITEM, is_bootless_champion, is_tier2_boots_candidate, slot_from_completed_count,
};
use crate::meta::types::{BuildVariant, ItemSlot, MetaBuildData, count_to_f32};

const MAX_PAGES: usize = 3;
const PAGE_ITEMS: usize = 5;
const REP_ITEMS: usize = 3;
const MIN_FAMILY_GAMES: u32 = 100;
const MIN_FAMILY_PERCENT: u64 = 3;
const MIN_ALTERNATIVE_SHARE: f32 = 0.10;
const MIN_SITUATIONAL_PICK: f32 = 0.005;
const MIN_GENERIC_PICK: f32 = 0.02;
const MAX_ALTERNATIVES: usize = 2;
const POSITIONAL_SLOTS: usize = 2;
const ARAM_STARTING_GOLD: u32 = 1400;
const RIFT_STARTING_GOLD: u32 = 500;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PageAlternative {
    pub item: ResolvedItemRef,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PageSlot {
    pub item: ResolvedItemRef,
    pub alternatives: Vec<PageAlternative>,
}

impl PageSlot {
    #[must_use]
    pub fn is_filled(&self, owned: &BTreeSet<u32>) -> bool {
        owned.contains(&self.item.id)
            || self
                .alternatives
                .iter()
                .any(|alt| owned.contains(&alt.item.id))
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BuildPage {
    pub id: String,
    pub name: String,
    pub win_rate: f32,
    pub pick_rate: f32,
    pub games: u32,
    pub starter_items: Vec<ResolvedItemRef>,
    pub boots: Option<PageSlot>,
    pub items: Vec<PageSlot>,
    pub summoner_spells: Option<[u32; 2]>,
    pub insight: BuildInsight,
}

struct Path {
    items: Vec<u32>,
    games: u32,
    wins: f32,
}

struct Family {
    paths: Vec<Path>,
}

#[derive(Debug, Clone, Copy)]
pub struct ActivePage<'a> {
    pub page: &'a BuildPage,
    pub explicit: bool,
}

struct Scored {
    family: Family,
    win_rate: f32,
    pick_rate: f32,
    score: f32,
}

impl Family {
    fn rep(&self) -> Vec<u32> {
        self.paths
            .first()
            .map_or_default(|path| path.items.iter().copied().take(REP_ITEMS).collect())
    }

    fn games(&self) -> u32 {
        self.paths
            .iter()
            .map(|path| path.games)
            .fold(0, u32::saturating_add)
    }

    fn wins(&self) -> f32 {
        self.paths.iter().map(|path| path.wins).sum()
    }

    fn members(&self) -> BTreeSet<u32> {
        self.paths
            .iter()
            .flat_map(|path| path.items.iter().copied())
            .collect()
    }

    fn accepts(&self, path: &Path) -> bool {
        let rep = self.rep();
        path.items
            .iter()
            .take(REP_ITEMS)
            .filter(|id| rep.contains(id))
            .count()
            >= 2
    }
}

fn is_page_item(db: &PatchDatabase, id: u32) -> bool {
    id != SNOWBALL_ONLY_ITEM
        && db
            .item(id)
            .is_some_and(|entry| entry.tier == ItemTier::Legendary)
}

fn legendary_items(ids: &[u32], db: &PatchDatabase, map: GameMap) -> Vec<u32> {
    let mut out = Vec::new();
    for id in ids.iter().map(|&id| stacked_source(id)) {
        if !out.contains(&id) && is_page_item(db, id) && db.can_purchase_item(id, &[], map).is_ok()
        {
            out.push(id);
        }
    }
    out
}

fn normalized_paths(raw: Vec<(&[u32], u32, f32)>, db: &PatchDatabase, map: GameMap) -> Vec<Path> {
    let mut paths: Vec<Path> = raw
        .into_iter()
        .filter_map(|(ids, games, wins)| {
            let items = legendary_items(ids, db, map);
            (!items.is_empty()).then_some(Path { items, games, wins })
        })
        .collect();
    if paths.iter().any(|path| path.items.len() >= 2) {
        paths.retain(|path| path.items.len() >= 2);
    }
    paths.sort_by_key(|path| Reverse(path.games));
    paths
}

fn source_paths(meta: &MetaBuildData, db: &PatchDatabase, map: GameMap) -> Vec<Path> {
    let from_paths = normalized_paths(
        meta.core_paths
            .iter()
            .map(|path| (path.items.as_slice(), path.games, count_to_f32(path.wins)))
            .collect(),
        db,
        map,
    );
    if !from_paths.is_empty() {
        return from_paths;
    }
    let from_variants = normalized_paths(
        meta.build_variants
            .iter()
            .map(|variant| {
                let wins = variant.win_rate * count_to_f32(variant.games);
                (variant.core_items.as_slice(), variant.games, wins)
            })
            .collect(),
        db,
        map,
    );
    if !from_variants.is_empty() {
        return from_variants;
    }
    normalized_paths(vec![(meta.core_items.as_slice(), 0, 0.0)], db, map)
}

fn group_families(paths: Vec<Path>) -> Vec<Family> {
    let mut families: Vec<Family> = Vec::new();
    for path in paths {
        match families.iter_mut().find(|family| family.accepts(&path)) {
            Some(family) => family.paths.push(path),
            None => families.push(Family { paths: vec![path] }),
        }
    }
    families
}

fn opening_scores(
    families: &[Family],
    meta: &MetaBuildData,
    db: &PatchDatabase,
) -> BTreeMap<u32, f32> {
    let mut candidates: BTreeSet<u32> = meta
        .slot_priors
        .get(&ItemSlot::Slot1)
        .into_iter()
        .flatten()
        .map(|stat| stat.item_id)
        .collect();
    candidates.extend(
        families
            .iter()
            .filter_map(|family| family.rep().first().copied()),
    );
    let mut scores = BTreeMap::new();
    for (raw, evidence) in weigh_candidates(meta, db, &[], &candidates, ItemSlot::Slot1) {
        let entry = scores.entry(stacked_source(raw)).or_insert(0.0_f32);
        *entry = entry.max(evidence.score());
    }
    scores
}

fn rank_families(families: Vec<Family>, meta: &MetaBuildData, db: &PatchDatabase) -> Vec<Scored> {
    let baseline = meta.baseline_win_rate;
    let openings = opening_scores(&families, meta, db);
    let total = families
        .iter()
        .map(Family::games)
        .fold(0, u32::saturating_add);
    let mut kept: Vec<Scored> = families
        .into_iter()
        .enumerate()
        .filter(|(idx, family)| {
            let games = family.games();
            *idx == 0
                || total == 0
                || (games >= MIN_FAMILY_GAMES
                    && u64::from(games) * 100 >= u64::from(total) * MIN_FAMILY_PERCENT)
        })
        .map(|(_, family)| {
            let games = family.games();
            let (win_rate, pick_rate) = if total == 0 {
                (baseline, 0.0)
            } else {
                (
                    family.wins() / count_to_f32(games.max(1)),
                    count_to_f32(games) / count_to_f32(total),
                )
            };
            let score = family
                .rep()
                .first()
                .and_then(|id| openings.get(id))
                .copied()
                .unwrap_or_default();
            Scored {
                family,
                win_rate,
                pick_rate,
                score,
            }
        })
        .collect();
    kept.sort_by(|a, b| {
        b.score
            .total_cmp(&a.score)
            .then_with(|| b.family.games().cmp(&a.family.games()))
    });
    kept.truncate(MAX_PAGES);
    kept
}

fn reason_label(db: &PatchDatabase, id: u32) -> Option<&'static str> {
    let tags = &db.item(id)?.tags;
    let has = |tag: FunctionalTag| tags.contains(&tag);
    let labels = [
        (has(FunctionalTag::Stasis), "Stase"),
        (has(FunctionalTag::AntiBurstAp), "Anti-AP"),
        (has(FunctionalTag::AntiBurstAd), "Anti-AD"),
        (has(FunctionalTag::AntiHeal), "Anti-soin"),
        (has(FunctionalTag::AntiShield), "Anti-bouclier"),
        (has(FunctionalTag::AntiMr), "Anti-RM"),
        (has(FunctionalTag::AntiArmor), "Anti-armure"),
        (has(FunctionalTag::AntiHpTank), "Anti-tanks PV"),
        (has(FunctionalTag::AntiCrit), "Anti-crit"),
        (
            has(FunctionalTag::AntiCc)
                || has(FunctionalTag::SpellShield)
                || has(FunctionalTag::Tenacity),
            "Anti-CC",
        ),
        (has(FunctionalTag::LifestealSustain), "Sustain"),
    ];
    labels
        .into_iter()
        .find_map(|(matched, label)| matched.then_some(label))
}

fn alternative(db: &PatchDatabase, id: u32, share: f32) -> PageAlternative {
    let reason = reason_label(db, id).map_or_else(
        || format!("Variante · {:.0}\u{202f}% joué", (share * 100.0).round()),
        String::from,
    );
    PageAlternative {
        item: resolve_item(db, id),
        reason,
    }
}

fn boots_slot(meta: &MetaBuildData, db: &PatchDatabase, map: GameMap) -> Option<PageSlot> {
    if db
        .champion_by_id(meta.champion_id)
        .is_some_and(|champ| is_bootless_champion(&champ.key))
    {
        return None;
    }
    let ids: BTreeSet<u32> = meta
        .slot_priors
        .get(&ItemSlot::Boots)
        .into_iter()
        .flatten()
        .map(|stat| stat.item_id)
        .filter(|&id| {
            is_tier2_boots_candidate(id, db) && db.can_purchase_item(id, &[], map).is_ok()
        })
        .collect();
    let mut ranked: Vec<(u32, ItemEvidence)> =
        weigh_candidates(meta, db, &[], &ids, ItemSlot::Boots)
            .into_iter()
            .collect();
    ranked.sort_by(|a, b| b.1.score().total_cmp(&a.1.score()).then(a.0.cmp(&b.0)));
    let mut ranked = ranked.into_iter();
    let (best, _) = ranked.next()?;
    Some(PageSlot {
        item: resolve_item(db, best),
        alternatives: ranked
            .take(MAX_ALTERNATIVES)
            .map(|(id, evidence)| alternative(db, id, evidence.pick_rate))
            .collect(),
    })
}

struct Ranked {
    item: u32,
    pick_rate: f32,
    score: f32,
}

struct Planner<'a> {
    meta: &'a MetaBuildData,
    db: &'a PatchDatabase,
    map: GameMap,
    family: &'a Family,
    base: BTreeSet<u32>,
    excluded: BTreeSet<u32>,
}

impl<'a> Planner<'a> {
    fn new(
        source: (&'a MetaBuildData, &'a PatchDatabase, GameMap),
        family: &'a Family,
        excluded: BTreeSet<u32>,
    ) -> Self {
        let (meta, db, map) = source;
        let mut base: BTreeSet<u32> = champion_item_pool(meta).into_iter().flatten().collect();
        for slot in [ItemSlot::Slot3, ItemSlot::Slot4, ItemSlot::Slot5] {
            base.extend(
                meta.slot_priors
                    .get(&slot)
                    .into_iter()
                    .flatten()
                    .map(|stat| stat.item_id),
            );
        }
        base.extend(meta.core_items.iter().copied());
        base.extend(family.members());
        Self {
            meta,
            db,
            map,
            family,
            base,
            excluded,
        }
    }

    fn axes_of(&self, ids: &[u32]) -> StatAxes {
        axes_of(ids, self.db)
    }

    fn rank(&self, chosen: &[u32]) -> Vec<Ranked> {
        let eligible: BTreeSet<u32> = self
            .base
            .iter()
            .copied()
            .filter(|&raw| {
                let id = stacked_source(raw);
                !chosen.contains(&id)
                    && !self.excluded.contains(&id)
                    && is_page_item(self.db, id)
                    && self.db.can_purchase_item(id, chosen, self.map).is_ok()
            })
            .collect();
        let slot = slot_from_completed_count(chosen.len());
        let axes = self.axes_of(chosen);
        let mut ranked: Vec<Ranked> = weigh_candidates(self.meta, self.db, chosen, &eligible, slot)
            .into_iter()
            .map(|(raw, evidence)| {
                let item = stacked_source(raw);
                Ranked {
                    item,
                    pick_rate: evidence.pick_rate,
                    score: evidence.score() * kit_fit(&axes, &self.axes_of(&[item])),
                }
            })
            .collect();
        ranked.sort_by(|a, b| b.score.total_cmp(&a.score).then(a.item.cmp(&b.item)));
        let mut seen = BTreeSet::new();
        ranked.retain(|entry| seen.insert(entry.item));
        ranked
    }

    fn fill(&self) -> Vec<u32> {
        let mut chosen = self.family.rep();
        while chosen.len() < PAGE_ITEMS {
            let Some(best) = self.rank(&chosen).into_iter().next() else {
                break;
            };
            chosen.push(best.item);
        }
        chosen
    }

    fn positional(&self, idx: usize, owned: &[u32]) -> Vec<(u32, f32)> {
        let total = count_to_f32(self.family.games());
        let mut by_item: BTreeMap<u32, u32> = BTreeMap::new();
        for path in &self.family.paths {
            if let Some(&id) = path.items.get(idx) {
                let games = by_item.entry(id).or_default();
                *games = games.saturating_add(path.games);
            }
        }
        let mut seen: Vec<(u32, f32)> = by_item
            .into_iter()
            .map(|(id, games)| (id, count_to_f32(games) / total.max(1.0)))
            .filter(|&(id, share)| {
                total > 0.0
                    && share >= MIN_ALTERNATIVE_SHARE
                    && self.db.can_purchase_item(id, owned, self.map).is_ok()
            })
            .collect();
        seen.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        seen
    }

    fn alternatives(
        &self,
        idx: usize,
        ids: &[u32],
        used: &mut BTreeSet<u32>,
    ) -> Vec<PageAlternative> {
        let owned = ids.get(..idx).unwrap_or_default();
        let candidates: Vec<(u32, f32)> = if idx < POSITIONAL_SLOTS {
            self.positional(idx, owned)
        } else {
            self.rank(owned)
                .into_iter()
                .map(|entry| (entry.item, entry.pick_rate))
                .collect()
        };
        let mut out = Vec::new();
        for (id, share) in candidates {
            let floor = if reason_label(self.db, id).is_some() {
                MIN_SITUATIONAL_PICK
            } else {
                MIN_GENERIC_PICK
            };
            if out.len() < MAX_ALTERNATIVES && share >= floor && used.insert(id) {
                out.push(alternative(self.db, id, share));
            }
        }
        out
    }

    fn slots(&self, ids: &[u32]) -> Vec<PageSlot> {
        let mut used: BTreeSet<u32> = ids.iter().copied().collect();
        ids.iter()
            .enumerate()
            .map(|(idx, &id)| PageSlot {
                item: resolve_item(self.db, id),
                alternatives: self.alternatives(idx, ids, &mut used),
            })
            .collect()
    }
}

fn excluded_items(reps: &[Vec<u32>], idx: usize, family: &Family) -> BTreeSet<u32> {
    let members = family.members();
    reps.iter()
        .enumerate()
        .filter(|(other, _)| *other != idx)
        .flat_map(|(_, rep)| rep.iter().copied())
        .filter(|id| !members.contains(id))
        .collect()
}

fn disambiguate_names(pages: &mut [BuildPage]) {
    let names: Vec<String> = pages.iter().map(|page| page.name.clone()).collect();
    let item_ids: Vec<BTreeSet<u32>> = pages
        .iter()
        .map(|page| {
            let core = page.items.iter().take(REP_ITEMS);
            core.map(|slot| slot.item.id).collect()
        })
        .collect();
    for (idx, page) in pages.iter_mut().enumerate() {
        let rivals: Vec<usize> = names
            .iter()
            .enumerate()
            .filter(|&(other, name)| other != idx && *name == page.name)
            .map(|(other, _)| other)
            .collect();
        if rivals.is_empty() {
            continue;
        }
        let distinct = page
            .items
            .iter()
            .find(|slot| {
                rivals
                    .iter()
                    .all(|&other| !item_ids[other].contains(&slot.item.id))
            })
            .or_else(|| page.items.first())
            .map(|slot| slot.item.name.clone());
        if let Some(item_name) = distinct {
            page.name = format!("{} · {item_name}", names[idx]);
        }
    }
}

fn describe_pages(pages: &mut [BuildPage], db: &PatchDatabase) {
    let variants: Vec<BuildVariant> = pages
        .iter()
        .map(|page| BuildVariant {
            label: page.name.clone(),
            starter_items: Vec::new(),
            boots_items: Vec::new(),
            core_items: page.items.iter().map(|slot| slot.item.id).collect(),
            summoner_spells: None,
            win_rate: page.win_rate,
            pick_rate: page.pick_rate,
            games: page.games,
            score: 0.0,
        })
        .collect();
    for (page, insight) in pages.iter_mut().zip(describe_build_variants(&variants, db)) {
        page.insight = insight;
    }
}

fn axes_of(ids: &[u32], db: &PatchDatabase) -> StatAxes {
    let mut total = StatAxes::default();
    for entry in ids.iter().filter_map(|&id| db.item(id)) {
        for (sum, value) in total.iter_mut().zip(stat_axes(&entry.stats)) {
            *sum += value;
        }
    }
    total
}

const DARK_SEAL_ID: u32 = 1082;

const fn is_build_component(entry: &ItemEntry) -> bool {
    matches!(entry.tier, ItemTier::Basic | ItemTier::Epic) && entry.id != DARK_SEAL_ID
}

fn starter_candidates(meta: &MetaBuildData) -> Vec<&[u32]> {
    if !meta.starter_options.is_empty() {
        return meta.starter_options.iter().map(Vec::as_slice).collect();
    }
    let mut out = Vec::new();
    if !meta.starter_items.is_empty() {
        out.push(meta.starter_items.as_slice());
    }
    for variant in &meta.build_variants {
        if !variant.starter_items.is_empty() && !out.contains(&variant.starter_items.as_slice()) {
            out.push(variant.starter_items.as_slice());
        }
    }
    out
}

fn starter_combo_score(
    candidate: (&[u32], usize),
    page: (&[u32], &StatAxes),
    db: &PatchDatabase,
    map: GameMap,
) -> Option<f32> {
    let (combo, rank) = candidate;
    let (page_items, page_axes) = page;
    if combo.is_empty() {
        return None;
    }
    let budget = match map {
        GameMap::SummonersRift => RIFT_STARTING_GOLD,
        GameMap::HowlingAbyss => ARAM_STARTING_GOLD,
    };
    let cost: u32 = combo
        .iter()
        .filter_map(|&id| db.item(id))
        .map(|entry| entry.gold.total)
        .sum();
    if cost > budget {
        return None;
    }
    let first_item = page_items.first().copied();
    let mut fit = 0.0_f32;
    let mut has_item = false;
    for &id in combo {
        let Some(entry) = db.item(id) else {
            continue;
        };
        if entry.tier == ItemTier::Consumable {
            continue;
        }
        if !entry.gold.purchasable || !entry.maps.allows(map) {
            return None;
        }
        if entry.tier == ItemTier::Boots {
            continue;
        }
        has_item = true;
        if is_build_component(entry) {
            let score = if first_item.is_some_and(|first| db.is_recipe_component(first, id)) {
                2.0
            } else if page_items
                .iter()
                .any(|&item| db.is_recipe_component(item, id))
            {
                1.2
            } else {
                return None;
            };
            fit = fit.max(score);
        } else {
            fit = fit.max(kit_fit(page_axes, &stat_axes(&entry.stats)));
        }
    }
    let base = if has_item { fit } else { 0.1 };
    let rank_bonus = 0.05 / (1.0 + f32::from(u8::try_from(rank).unwrap_or(u8::MAX)));
    Some(base + rank_bonus)
}

fn aram_component_fallback(first_item: Option<u32>, db: &PatchDatabase, map: GameMap) -> Vec<u32> {
    if map != GameMap::HowlingAbyss {
        return Vec::new();
    }
    let Some(entry) = first_item.and_then(|id| db.item(id)) else {
        return Vec::new();
    };
    entry
        .from
        .iter()
        .filter_map(|&id| db.item(id))
        .filter(|comp| {
            comp.gold.purchasable && comp.maps.allows(map) && comp.gold.total <= ARAM_STARTING_GOLD
        })
        .max_by(|a, b| {
            a.gold
                .total
                .cmp(&b.gold.total)
                .then_with(|| a.component_spike_score.total_cmp(&b.component_spike_score))
                .then_with(|| b.id.cmp(&a.id))
        })
        .map_or_else(Vec::new, |comp| vec![comp.id])
}

fn page_starters(
    page_items: &[u32],
    meta: &MetaBuildData,
    db: &PatchDatabase,
    map: GameMap,
) -> Vec<u32> {
    let page_axes = axes_of(page_items, db);
    let best = starter_candidates(meta)
        .into_iter()
        .enumerate()
        .filter_map(|(rank, combo)| {
            starter_combo_score((combo, rank), (page_items, &page_axes), db, map)
                .map(|score| (score, combo))
        })
        .max_by(|a, b| a.0.total_cmp(&b.0));
    best.map_or_else(
        || aram_component_fallback(page_items.first().copied(), db, map),
        |(_, combo)| combo.to_vec(),
    )
}

#[must_use]
pub fn build_pages(meta: &MetaBuildData, db: &PatchDatabase, map: GameMap) -> Vec<BuildPage> {
    let ranked = rank_families(group_families(source_paths(meta, db, map)), meta, db);
    let boots = boots_slot(meta, db, map);
    let reps: Vec<Vec<u32>> = ranked.iter().map(|scored| scored.family.rep()).collect();
    let mut pages: Vec<BuildPage> = ranked
        .iter()
        .enumerate()
        .map(|(idx, scored)| {
            let excluded = excluded_items(&reps, idx, &scored.family);
            let planner = Planner::new((meta, db, map), &scored.family, excluded);
            let rep = scored.family.rep();
            let filled = planner.fill();
            let starters = page_starters(&filled, meta, db, map);
            BuildPage {
                id: rep
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join("-"),
                name: page_name(&rep, db),
                win_rate: scored.win_rate,
                pick_rate: scored.pick_rate,
                games: scored.family.games(),
                starter_items: resolve_items(db, &starters),
                boots: boots.clone(),
                items: planner.slots(&filled),
                summoner_spells: meta.summoner_spells,
                insight: BuildInsight::default(),
            }
        })
        .collect();
    disambiguate_names(&mut pages);
    describe_pages(&mut pages, db);
    pages
}

#[must_use]
pub fn find_page<'a>(pages: &'a [BuildPage], id: &str) -> Option<&'a BuildPage> {
    pages.iter().find(|page| page.id == id).or_else(|| {
        let wanted: Vec<&str> = id.split('-').collect();
        pages.iter().find(|page| {
            page.id
                .split('-')
                .filter(|part| wanted.contains(part))
                .count()
                >= 2
        })
    })
}

#[must_use]
pub fn active_page<'a>(
    pages: &'a [BuildPage],
    chosen_id: Option<&str>,
    owned_ids: &[u32],
) -> Option<ActivePage<'a>> {
    if let Some(page) = chosen_id.and_then(|id| find_page(pages, id)) {
        return Some(ActivePage {
            page,
            explicit: true,
        });
    }
    let owned: BTreeSet<u32> = owned_ids.iter().map(|&id| stacked_source(id)).collect();
    pages
        .iter()
        .min_by_key(|page| {
            Reverse(
                page.items
                    .iter()
                    .filter(|slot| owned.contains(&slot.item.id))
                    .count(),
            )
        })
        .map(|page| ActivePage {
            page,
            explicit: false,
        })
}
