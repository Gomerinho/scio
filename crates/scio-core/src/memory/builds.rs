use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::data::types::{GameMap, ItemTier, PatchDatabase};
use crate::memory::{MatchOutcome, MatchRecord, Purchase};

const PATH_LEN: usize = 3;
const MIN_PATH_GAMES: u32 = 2;
const MIN_DETOUR_GAMES: u32 = 3;
const MIN_TIMING_GAMES: usize = 3;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BuildPath {
    pub items: Vec<u32>,
    pub names: Vec<String>,
    pub games: u32,
    pub wins: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChampionBuilds {
    pub champion: String,
    pub games: u32,
    pub wins: u32,
    pub best: Option<BuildPath>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WinningDetour {
    pub champion: String,
    pub item_id: u32,
    pub item: String,
    pub games: u32,
    pub wins: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FirstItem {
    pub item_id: u32,
    pub item: String,
    pub sec: u32,
    pub average_sec: Option<u32>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BuildReview {
    pub match_id: Option<i64>,
    pub champions: Vec<ChampionBuilds>,
    pub detour: Option<WinningDetour>,
    pub milestones: Vec<Purchase>,
    pub first_item: Option<FirstItem>,
}

#[derive(Default)]
struct Tally {
    games: u32,
    wins: u32,
}

impl Tally {
    fn add(&mut self, won: bool) {
        self.games += 1;
        self.wins += u32::from(won);
    }

    fn beats(&self, other: &Self) -> bool {
        let (mine, theirs) = (
            u64::from(self.wins) * u64::from(other.games),
            u64::from(other.wins) * u64::from(self.games),
        );
        mine > theirs || (mine == theirs && self.games > other.games)
    }
}

fn tier_of(db: &PatchDatabase, id: u32) -> Option<ItemTier> {
    db.item(id).map(|entry| entry.tier)
}

fn legendaries<'a>(record: &'a MatchRecord, db: &PatchDatabase) -> Vec<&'a Purchase> {
    let mut seen: Vec<&Purchase> = Vec::new();
    for purchase in &record.timeline.purchases {
        if tier_of(db, purchase.item_id) == Some(ItemTier::Legendary)
            && !seen.iter().any(|p| p.item_id == purchase.item_id)
        {
            seen.push(purchase);
        }
    }
    seen
}

fn decided_rift(record: &MatchRecord) -> Option<bool> {
    let rift = GameMap::from_game_mode(record.mode) == GameMap::SummonersRift;
    match record.outcome {
        MatchOutcome::Win if rift => Some(true),
        MatchOutcome::Loss if rift => Some(false),
        _ => None,
    }
}

fn best_path(paths: BTreeMap<Vec<u32>, Tally>, db: &PatchDatabase) -> Option<BuildPath> {
    let mut best: Option<(Vec<u32>, Tally)> = None;
    for (items, tally) in paths {
        if tally.games >= MIN_PATH_GAMES && best.as_ref().is_none_or(|(_, b)| tally.beats(b)) {
            best = Some((items, tally));
        }
    }
    best.map(|(items, tally)| BuildPath {
        names: items
            .iter()
            .map(|&id| {
                db.item(id)
                    .map_or_else(|| id.to_string(), |item| item.name.clone())
            })
            .collect(),
        items,
        games: tally.games,
        wins: tally.wins,
    })
}

fn champion_builds(records: &[MatchRecord], db: &PatchDatabase) -> Vec<ChampionBuilds> {
    let mut by_champion: BTreeMap<&str, (Tally, BTreeMap<Vec<u32>, Tally>)> = BTreeMap::new();
    for record in records {
        let Some(won) = decided_rift(record) else {
            continue;
        };
        let (tally, paths) = by_champion.entry(record.champion.as_str()).or_default();
        tally.add(won);
        let path: Vec<u32> = legendaries(record, db)
            .iter()
            .take(PATH_LEN)
            .map(|p| p.item_id)
            .collect();
        if path.len() == PATH_LEN {
            paths.entry(path).or_default().add(won);
        }
    }
    let mut champions: Vec<ChampionBuilds> = by_champion
        .into_iter()
        .map(|(champion, (tally, paths))| ChampionBuilds {
            champion: String::from(champion),
            games: tally.games,
            wins: tally.wins,
            best: best_path(paths, db),
        })
        .collect();
    champions.sort_by_key(|c| std::cmp::Reverse(c.games));
    champions
}

fn winning_detour(records: &[MatchRecord], db: &PatchDatabase) -> Option<WinningDetour> {
    let mut detours: BTreeMap<(&str, u32), (&str, Tally)> = BTreeMap::new();
    for record in records {
        let Some(won) = decided_rift(record) else {
            continue;
        };
        for purchase in legendaries(record, db) {
            if purchase.recommended == Some(false) {
                let (_, tally) = detours
                    .entry((record.champion.as_str(), purchase.item_id))
                    .or_insert_with(|| (purchase.name.as_str(), Tally::default()));
                tally.add(won);
            }
        }
    }
    detours
        .into_iter()
        .filter(|(_, (_, t))| t.games >= MIN_DETOUR_GAMES && t.wins * 3 >= t.games * 2)
        .max_by_key(|(_, (_, t))| (t.wins, t.games))
        .map(|((champion, item_id), (item, tally))| WinningDetour {
            champion: String::from(champion),
            item_id,
            item: String::from(item),
            games: tally.games,
            wins: tally.wins,
        })
}

fn first_item(
    last: &MatchRecord,
    records: &[MatchRecord],
    db: &PatchDatabase,
) -> Option<FirstItem> {
    if GameMap::from_game_mode(last.mode) != GameMap::SummonersRift {
        return None;
    }
    let first = *legendaries(last, db).first()?;
    let others: Vec<u32> = records
        .iter()
        .filter(|r| r.id != last.id && r.champion == last.champion && decided_rift(r).is_some())
        .filter_map(|r| legendaries(r, db).first().map(|p| p.sec))
        .collect();
    let average_sec = (others.len() >= MIN_TIMING_GAMES)
        .then(|| others.iter().sum::<u32>() / u32::try_from(others.len()).unwrap_or(1));
    Some(FirstItem {
        item_id: first.item_id,
        item: first.name.clone(),
        sec: first.sec,
        average_sec,
    })
}

fn milestones(record: &MatchRecord, db: &PatchDatabase) -> Vec<Purchase> {
    let mut kept: Vec<Purchase> = Vec::new();
    for purchase in &record.timeline.purchases {
        let shown = matches!(
            tier_of(db, purchase.item_id),
            Some(ItemTier::Legendary | ItemTier::Boots)
        );
        if shown && !kept.iter().any(|p| p.item_id == purchase.item_id) {
            kept.push(purchase.clone());
        }
    }
    kept
}

#[must_use]
pub fn review(records: &[MatchRecord], db: &PatchDatabase) -> BuildReview {
    let last = records.first();
    BuildReview {
        match_id: last.map(|r| r.id),
        champions: champion_builds(records, db),
        detour: winning_detour(records, db),
        milestones: last.map_or_default(|r| milestones(r, db)),
        first_item: last.and_then(|r| first_item(r, records, db)),
    }
}

#[cfg(test)]
mod tests {
    use super::review;
    use crate::data::builtin::builtin_fallback_db;
    use crate::memory::{MatchOutcome, MatchRecord, MatchTimeline, Purchase};
    use crate::state::GameMode;

    const LUDEN: u32 = 6655;
    const SHADOWFLAME: u32 = 4645;
    const RABADON: u32 = 3089;
    const ZHONYA: u32 = 3157;
    const SORCERER: u32 = 3020;

    fn buy(sec: u32, item_id: u32, recommended: bool) -> Purchase {
        Purchase {
            sec,
            item_id,
            name: format!("item {item_id}"),
            recommended: Some(recommended),
        }
    }

    fn game(id: i64, outcome: MatchOutcome, purchases: Vec<Purchase>) -> MatchRecord {
        MatchRecord {
            id,
            game_id: None,
            ended_at_ms: 0,
            mode: GameMode::RankedSolo,
            champion_id: 103,
            champion: String::from("Ahri"),
            role: String::from("MIDDLE"),
            opponent: None,
            outcome,
            duration_sec: 1800,
            kills: 0,
            deaths: 0,
            assists: 0,
            creep_score: 0,
            page: None,
            augments: Vec::new(),
            timeline: MatchTimeline {
                purchases,
                ..MatchTimeline::default()
            },
            lesson: None,
        }
    }

    fn plan(first_sec: u32) -> Vec<Purchase> {
        vec![
            buy(500, SORCERER, true),
            buy(first_sec, LUDEN, true),
            buy(first_sec + 400, SHADOWFLAME, true),
            buy(first_sec + 800, RABADON, true),
        ]
    }

    fn detour() -> Vec<Purchase> {
        vec![
            buy(820, LUDEN, true),
            buy(1250, ZHONYA, false),
            buy(1610, SHADOWFLAME, true),
        ]
    }

    #[test]
    fn review_finds_the_winning_path_detour_and_first_item_timing() {
        let records = vec![
            game(10, MatchOutcome::Win, detour()),
            game(9, MatchOutcome::Win, plan(900)),
            game(8, MatchOutcome::Win, plan(900)),
            game(7, MatchOutcome::Loss, plan(1100)),
            game(6, MatchOutcome::Win, detour()),
            game(5, MatchOutcome::Win, detour()),
        ];
        let report = review(&records, &builtin_fallback_db());

        let ahri = report.champions.first().map(|c| (c.games, c.wins));
        assert_eq!(ahri, Some((6, 5)));
        let best = report.champions.first().and_then(|c| c.best.clone());
        assert_eq!(
            best.map(|b| (b.items, b.games, b.wins)),
            Some((vec![LUDEN, ZHONYA, SHADOWFLAME], 3, 3))
        );

        let found = report.detour.map(|d| (d.item_id, d.games, d.wins));
        assert_eq!(found, Some((ZHONYA, 3, 3)));

        let first = report.first_item.map(|f| (f.item_id, f.sec, f.average_sec));
        assert_eq!(first, Some((LUDEN, 820, Some(908))));

        assert_eq!(report.match_id, Some(10));
        let shown: Vec<u32> = report.milestones.iter().map(|p| p.item_id).collect();
        assert_eq!(shown, vec![LUDEN, ZHONYA, SHADOWFLAME]);
    }
}
