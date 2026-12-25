use std::collections::{BTreeMap, BTreeSet};

use crate::data::types::PatchDatabase;
use crate::engine::components::ComponentPriorityStep;
use crate::engine::{BuildPage, MatchDecision};
use crate::lcu::lobby::Lobby;
use crate::memory::{
    BufferDelay, DeathMark, EogStats, GoldPoint, IdleGoldSpan, LaneCs, MatchOutcome, MatchRecord,
    MatchTimeline, PostGame, Purchase, ScoreLine,
};
use crate::meta::types::LaneRole;
use crate::state::{GameMode, InGameState, PlayerSnapshot};

const GOLD_STEP_SEC: u32 = 30;
const NEW_GAME_REWIND_SEC: u32 = 30;
const IDLE_GOLD_THRESHOLD: u32 = 1500;
const MIN_PURCHASE_GOLD: u32 = 200;
const MAX_TICK_SEC: u32 = 5;
const PENDING_TICKS_BEFORE_GIVING_UP: u32 = 60;
const MIN_RECORDED_DURATION_SEC: u32 = 300;
const EOG_DURATION_SLACK_SEC: u32 = 60;
const LANE_CHECK_SEC: u32 = 600;
const LANE_CHECK_WINDOW_SEC: u32 = 90;
const LOBBY_READS_PER_GAME: u8 = 3;
const LOBBY_RETRY_SEC: u32 = 60;
const HISTORY_FALLBACK_AFTER_TICKS: u32 = 15;
const HISTORY_FALLBACK_EVERY_TICKS: u32 = 5;

#[derive(Debug, Default)]
pub struct MatchRecorder {
    draft: Option<Draft>,
    pending_ticks: u32,
    last_game_id: Option<i64>,
}

#[derive(Debug)]
struct Draft {
    mode: GameMode,
    last_sec: u32,
    last_diff: Option<i32>,
    prev_gold: u32,
    prev_items: Option<Vec<u32>>,
    idle_open: bool,
    advice: Option<BTreeSet<u32>>,
    sitting: Vec<(u32, String)>,
    buffers: BTreeMap<u32, (String, u32)>,
    gold: Vec<GoldPoint>,
    purchases: Vec<Purchase>,
    idle_gold: Vec<IdleGoldSpan>,
    events: Vec<crate::state::TimelineEvent>,
    deaths: Vec<DeathMark>,
    was_dead: bool,
    lane_cs: Option<LaneCs>,
    champion: String,
    role: String,
    opponent: Option<String>,
    page: Option<String>,
    augments: Vec<String>,
    kda: (u16, u16, u16),
    creep_score: u16,
    seats: Vec<Seat>,
    lobby: Option<Lobby>,
    lobby_reads_left: u8,
    next_lobby_read_sec: u32,
}

#[derive(Debug)]
struct Seat {
    ally: bool,
    champion: String,
    role: LaneRole,
}

impl Draft {
    const fn new(mode: GameMode) -> Self {
        Self {
            mode,
            last_sec: 0,
            last_diff: None,
            prev_gold: 0,
            prev_items: None,
            idle_open: false,
            advice: None,
            sitting: Vec::new(),
            buffers: BTreeMap::new(),
            gold: Vec::new(),
            purchases: Vec::new(),
            idle_gold: Vec::new(),
            events: Vec::new(),
            deaths: Vec::new(),
            was_dead: false,
            lane_cs: None,
            champion: String::new(),
            role: String::new(),
            opponent: None,
            page: None,
            augments: Vec::new(),
            kda: (0, 0, 0),
            creep_score: 0,
            seats: Vec::new(),
            lobby: None,
            lobby_reads_left: LOBBY_READS_PER_GAME,
            next_lobby_read_sec: 0,
        }
    }

    fn track_gold(&mut self, game: &InGameState) {
        let sec = game.game_time_sec;
        let step = sec / GOLD_STEP_SEC;
        if self
            .gold
            .last()
            .is_none_or(|p| p.sec / GOLD_STEP_SEC != step)
        {
            self.gold.push(GoldPoint {
                sec,
                diff: game.team_gold_diff,
            });
        }
        self.last_diff = Some(game.team_gold_diff);
    }

    fn track_idle_gold(&mut self, game: &InGameState) {
        if game.current_gold <= IDLE_GOLD_THRESHOLD {
            self.idle_open = false;
            return;
        }
        let sec = game.game_time_sec;
        match self.idle_gold.last_mut() {
            Some(span) if self.idle_open => {
                span.end_sec = sec;
                span.peak_gold = span.peak_gold.max(game.current_gold);
            }
            _ => {
                self.idle_gold.push(IdleGoldSpan {
                    start_sec: sec,
                    end_sec: sec,
                    peak_gold: game.current_gold,
                });
                self.idle_open = true;
            }
        }
    }

    fn track_purchases(&mut self, game: &InGameState, local: &PlayerSnapshot) {
        let ids: Vec<u32> = local.items.iter().map(|item| item.id).collect();
        if let Some(previous) = &self.prev_items
            && game.current_gold < self.prev_gold
        {
            let mut remaining = previous.clone();
            for item in &local.items {
                if let Some(pos) = remaining.iter().position(|&id| id == item.id) {
                    let _ = remaining.swap_remove(pos);
                } else if item.total_gold >= MIN_PURCHASE_GOLD {
                    self.purchases.push(Purchase {
                        sec: game.game_time_sec,
                        item_id: item.id,
                        name: item.name.clone(),
                        recommended: self.advice.as_ref().map(|set| set.contains(&item.id)),
                    });
                }
            }
        }
        self.prev_items = Some(ids);
    }

    fn track_buffers(&mut self, dt: u32, local: &PlayerSnapshot) {
        for (item_id, name) in &self.sitting {
            if local.items.iter().any(|item| item.id == *item_id) {
                continue;
            }
            let entry = self
                .buffers
                .entry(*item_id)
                .or_insert_with(|| (name.clone(), 0));
            entry.1 = entry.1.saturating_add(dt);
        }
    }

    fn track_deaths(&mut self, game: &InGameState, local: &PlayerSnapshot) {
        if local.is_dead && !self.was_dead {
            self.deaths.push(DeathMark {
                sec: game.game_time_sec,
                gold: game.current_gold,
            });
        }
        self.was_dead = local.is_dead;
    }

    fn track_lane(&mut self, game: &InGameState, local: &PlayerSnapshot) {
        let in_window =
            (LANE_CHECK_SEC..LANE_CHECK_SEC + LANE_CHECK_WINDOW_SEC).contains(&game.game_time_sec);
        if self.lane_cs.is_some() || !in_window || local.role.is_empty() {
            return;
        }
        self.lane_cs = game
            .players
            .iter()
            .find(|p| p.team != local.team && p.role == local.role)
            .map(|opponent| LaneCs {
                sec: game.game_time_sec,
                mine: local.creep_score,
                theirs: opponent.creep_score,
            });
    }

    fn track_identity(&mut self, game: &InGameState, local: Option<&PlayerSnapshot>) {
        let champion = local.map_or(game.active_champion.as_str(), |p| p.champion.as_str());
        if !champion.is_empty() {
            champion.clone_into(&mut self.champion);
        }
        if let Some(player) = local {
            self.role.clone_from(&player.role);
            self.kda = (player.kills, player.deaths, player.assists);
            self.creep_score = player.creep_score;
            self.seats = game
                .players
                .iter()
                .filter_map(|seat| {
                    Some(Seat {
                        ally: seat.team == player.team,
                        champion: seat.champion.clone(),
                        role: LaneRole::parse_rift_role(&seat.role)?,
                    })
                })
                .collect();
        }
        let picked = game
            .mayhem
            .as_ref()
            .map(|mayhem| &mayhem.picked_augments)
            .filter(|picked| !picked.is_empty());
        if let Some(picked) = picked {
            self.augments = picked.iter().map(|a| a.name.clone()).collect();
        }
        self.events.clone_from(&game.timeline);
    }

    fn scoreboard(&self, eog: &EogStats, db: Option<&PatchDatabase>) -> Vec<ScoreLine> {
        eog.scoreboard
            .iter()
            .map(|line| {
                let mut line = line.clone();
                if let Some(champion) = db.and_then(|db| db.champion_by_id(line.champion_id)) {
                    line.champion.clone_from(&champion.name);
                }
                line.role = line.role.or_else(|| self.seat_role(&line, db));
                let lobby = self.lobby.as_ref().filter(|l| l.game_id == eog.game_id);
                let seat = lobby.and_then(|lobby| {
                    let team = if line.ally {
                        &lobby.allies
                    } else {
                        &lobby.enemies
                    };
                    team.iter()
                        .find(|seat| seat.champion_id == line.champion_id)
                });
                if let Some(seat) = seat {
                    line.rank = seat.rank;
                    line.rank_read = seat.rank_read;
                    line.party = seat.party;
                    line.riot_id.clone_from(&seat.riot_id);
                }
                line
            })
            .collect()
    }

    fn seat_role(&self, line: &ScoreLine, db: Option<&PatchDatabase>) -> Option<LaneRole> {
        self.seats
            .iter()
            .filter(|seat| seat.ally == line.ally)
            .find(|seat| {
                db.and_then(|db| db.champion_by_name(&seat.champion))
                    .map_or_else(
                        || seat.champion == line.champion,
                        |champion| champion.id == line.champion_id,
                    )
            })
            .map(|seat| seat.role)
    }

    fn timeline(&mut self) -> MatchTimeline {
        if let Some(diff) = self.last_diff
            && self.gold.last().is_none_or(|p| p.sec < self.last_sec)
        {
            self.gold.push(GoldPoint {
                sec: self.last_sec,
                diff,
            });
        }
        MatchTimeline {
            gold: std::mem::take(&mut self.gold),
            purchases: std::mem::take(&mut self.purchases),
            idle_gold: std::mem::take(&mut self.idle_gold),
            buffers: self
                .buffers
                .iter()
                .filter(|(_, (_, sec))| *sec > 0)
                .map(|(item_id, (name, sec))| BufferDelay {
                    item_id: *item_id,
                    name: name.clone(),
                    outstanding_sec: *sec,
                })
                .collect(),
            events: std::mem::take(&mut self.events),
            deaths: std::mem::take(&mut self.deaths),
            lane_cs: self.lane_cs,
            scoreboard: Vec::new(),
        }
    }
}

impl MatchRecorder {
    pub fn observe(&mut self, mode: GameMode, game: &InGameState) {
        self.pending_ticks = 0;
        if self
            .draft
            .as_ref()
            .is_some_and(|d| game.game_time_sec + NEW_GAME_REWIND_SEC < d.last_sec)
        {
            self.draft = None;
        }
        let is_new = self.draft.is_none();
        let draft = self.draft.get_or_insert_with(|| Draft::new(mode));
        draft.mode = mode;
        let dt = if is_new {
            0
        } else {
            game.game_time_sec
                .saturating_sub(draft.last_sec)
                .min(MAX_TICK_SEC)
        };
        let local = game.players.iter().find(|p| p.is_local_player);
        draft.track_gold(game);
        draft.track_idle_gold(game);
        if let Some(player) = local {
            draft.track_purchases(game, player);
            draft.track_buffers(dt, player);
            draft.track_deaths(game, player);
            draft.track_lane(game, player);
        }
        draft.track_identity(game, local);
        draft.prev_gold = game.current_gold;
        draft.last_sec = game.game_time_sec;
    }

    pub fn note_decision(&mut self, decision: &MatchDecision) {
        let Some(draft) = self.draft.as_mut() else {
            return;
        };
        draft.advice = Some(advice_ids(decision));
        draft.sitting = decision
            .itemization
            .sitting_components
            .iter()
            .map(|c| (c.item_id, c.name.clone()))
            .collect();
        if let Some(lane) = &decision.gold.lane_diff {
            draft.opponent = Some(lane.opponent_champion.clone());
        }
        draft.page = active_page(decision).map(|page| page.name.clone());
    }

    pub const fn claim_lobby_read(&mut self) -> bool {
        let Some(draft) = self.draft.as_mut() else {
            return false;
        };
        if draft.lobby_reads_left == 0 || draft.last_sec < draft.next_lobby_read_sec {
            return false;
        }
        draft.lobby_reads_left -= 1;
        draft.next_lobby_read_sec = draft.last_sec + LOBBY_RETRY_SEC;
        true
    }

    pub fn note_lobby(&mut self, lobby: Lobby) {
        let Some(draft) = self.draft.as_mut() else {
            return;
        };
        if !lobby.allies.iter().any(|player| player.local) {
            return;
        }
        if lobby.complete {
            draft.lobby_reads_left = 0;
        }
        let known = draft
            .lobby
            .as_ref()
            .filter(|known| known.game_id == lobby.game_id)
            .map_or(0, Lobby::reads);
        if lobby.reads() >= known {
            draft.lobby = Some(lobby);
        }
    }

    #[must_use]
    pub fn history_fallback(&self) -> Option<i64> {
        let due = self.pending_ticks >= HISTORY_FALLBACK_AFTER_TICKS
            && self
                .pending_ticks
                .is_multiple_of(HISTORY_FALLBACK_EVERY_TICKS);
        let lobby = self.draft.as_ref()?.lobby.as_ref()?;
        due.then_some(lobby.game_id)
    }

    #[must_use]
    pub const fn is_pending(&self) -> bool {
        self.draft.is_some()
    }

    pub fn clear(&mut self) {
        self.draft = None;
        self.pending_ticks = 0;
    }

    pub fn settle(
        &mut self,
        post: &PostGame,
        live: MatchOutcome,
        db: Option<&PatchDatabase>,
        now_ms: i64,
    ) -> Option<MatchRecord> {
        let draft = self.draft.as_ref()?;
        match post {
            PostGame::Playing => {
                self.pending_ticks = 0;
                None
            }
            PostGame::Ended(eog)
                if self.last_game_id != Some(eog.game_id)
                    && db
                        .and_then(|db| db.champion_by_name(&draft.champion))
                        .is_none_or(|c| c.id == eog.champion_id)
                    && eog.duration_sec + EOG_DURATION_SLACK_SEC >= draft.last_sec =>
            {
                self.last_game_id = Some(eog.game_id);
                if eog.counts {
                    self.finish(Some(eog), live, db, now_ms)
                } else {
                    self.clear();
                    None
                }
            }
            PostGame::Pending | PostGame::Ended(_) => {
                self.pending_ticks += 1;
                if self.pending_ticks < PENDING_TICKS_BEFORE_GIVING_UP {
                    return None;
                }
                if live == MatchOutcome::Unknown {
                    self.clear();
                    return None;
                }
                self.finish(None, live, db, now_ms)
            }
        }
    }

    fn finish(
        &mut self,
        eog: Option<&EogStats>,
        live: MatchOutcome,
        db: Option<&PatchDatabase>,
        now_ms: i64,
    ) -> Option<MatchRecord> {
        let mut draft = self.draft.take()?;
        self.pending_ticks = 0;
        let duration_sec = eog.map_or(draft.last_sec, |e| e.duration_sec);
        if duration_sec < MIN_RECORDED_DURATION_SEC {
            return None;
        }
        let champion_id = db
            .and_then(|db| db.champion_by_name(&draft.champion))
            .map(|c| c.id)
            .or_else(|| eog.map(|e| e.champion_id))
            .unwrap_or(0);
        let outcome = eog
            .map(|e| e.outcome)
            .filter(|o| *o != MatchOutcome::Unknown)
            .unwrap_or(live);
        let (kills, deaths, assists) = eog.map_or(draft.kda, |e| (e.kills, e.deaths, e.assists));
        let mut timeline = draft.timeline();
        timeline.scoreboard = eog.map_or_default(|e| draft.scoreboard(e, db));
        Some(MatchRecord {
            id: 0,
            game_id: eog.map(|e| e.game_id),
            ended_at_ms: now_ms,
            mode: draft.mode,
            champion_id,
            champion: draft.champion,
            role: draft.role,
            opponent: draft.opponent,
            outcome,
            duration_sec,
            kills,
            deaths,
            assists,
            creep_score: eog.map_or(draft.creep_score, |e| e.creep_score),
            page: draft.page,
            augments: draft.augments,
            timeline,
            lesson: None,
        })
    }
}

fn advice_ids(decision: &MatchDecision) -> BTreeSet<u32> {
    let mut ids = BTreeSet::new();
    ids.extend(decision.target_item_id);
    let advice = &decision.itemization;
    ids.extend(advice.recommended_items.iter().map(|i| i.item_id));
    ids.extend(advice.boots_recommendation.iter().map(|i| i.item_id));
    ids.extend(advice.boots_candidates.iter().map(|i| i.item_id));
    ids.extend(advice.sitting_components.iter().map(|c| c.item_id));
    if let Some(plan) = &decision.component_order {
        collect_steps(&plan.steps, &mut ids);
    }
    if let Some(basket) = &decision.back_basket {
        ids.extend(basket.items.iter().map(|i| i.item_id));
    }
    if let Some(page) = active_page(decision) {
        ids.extend(page.starter_items.iter().map(|starter| starter.id));
        for slot in page.boots.iter().chain(&page.items) {
            let _ = ids.insert(slot.item.id);
            ids.extend(slot.alternatives.iter().map(|alt| alt.item.id));
        }
    }
    ids
}

fn active_page(decision: &MatchDecision) -> Option<&BuildPage> {
    let id = decision.active_page_id.as_ref()?;
    decision.build_pages.iter().find(|page| &page.id == id)
}

fn collect_steps(steps: &[ComponentPriorityStep], ids: &mut BTreeSet<u32>) {
    for step in steps {
        let _ = ids.insert(step.item_id);
        collect_steps(&step.sub_components, ids);
    }
}

#[cfg(test)]
mod tests {
    use super::{MatchRecorder, active_page};
    use crate::config::EloBracket;
    use crate::data::builtin::builtin_fallback_db;
    use crate::engine::gold::{LaneGoldDiff, TeamGoldSummary};
    use crate::engine::items::{
        ItemizationAdvice, SittingComponentKind, SittingComponentRecommendation,
    };
    use crate::engine::{
        BuildSelection, MatchDecision, evaluate_match_for_target, meta_query_for_match,
    };
    use crate::error::CoreError;
    use crate::lcu::lobby::{Grouping, Lobby, LobbyPlayer, Party};
    use crate::lcu::profile::{Rank, Tier};
    use crate::memory::{EogStats, MatchOutcome, MatchRecord, PostGame, ScoreLine};
    use crate::meta::fallback::build_fallback_meta;
    use crate::meta::types::LaneRole;
    use crate::mock::MockEngine;
    use crate::state::{
        GameMode, InGameState, ItemSnapshot, MockScenarioId, PlayerSnapshot, TimelineEvent,
        TimelineEventKind,
    };

    const SHEEN: u32 = 3057;
    const TRIFORCE: u32 = 3078;
    const BOOTS: u32 = 3020;

    fn item(id: u32, total_gold: u32) -> ItemSnapshot {
        ItemSnapshot {
            id,
            name: format!("objet {id}"),
            total_gold,
        }
    }

    fn game(time: u32, gold: u32, diff: i32, items: &[(u32, u32)]) -> InGameState {
        InGameState {
            game_time_sec: time,
            active_champion: String::from("Ahri"),
            current_gold: gold,
            free_item_slots: 2,
            team_gold_diff: diff,
            players: vec![PlayerSnapshot {
                champion: String::from("Ahri"),
                team: String::from("ORDER"),
                role: String::from("MIDDLE"),
                level: 9,
                kills: 4,
                deaths: 1,
                assists: 2,
                creep_score: 88,
                summoners: [String::from("Saut éclair"), String::from("Embrasement")],
                items: items.iter().map(|&(id, g)| item(id, g)).collect(),
                is_local_player: true,
                ..PlayerSnapshot::default()
            }],
            timeline: vec![TimelineEvent {
                sec: time,
                kind: TimelineEventKind::Kill,
                label: String::from("Zed"),
                ally: true,
            }],
            ..InGameState::default()
        }
    }

    fn eog(champion_id: u32, duration_sec: u32, counts: bool) -> PostGame {
        PostGame::Ended(EogStats {
            game_id: 42,
            champion_id,
            duration_sec,
            outcome: MatchOutcome::Win,
            kills: 9,
            deaths: 3,
            assists: 6,
            creep_score: 200,
            counts,
            scoreboard: Vec::new(),
        })
    }

    fn finish(rec: &mut MatchRecorder) -> Result<MatchRecord, CoreError> {
        rec.settle(&eog(103, 1500, true), MatchOutcome::Unknown, None, 5)
            .ok_or(CoreError::OfflineCacheUnavailable)
    }

    fn sample_dec() -> MatchDecision {
        MatchDecision {
            gold: TeamGoldSummary {
                lane_diff: Some(LaneGoldDiff {
                    local_champion: String::from("Ahri"),
                    opponent_champion: String::from("Zed"),
                    role: String::from("MIDDLE"),
                    local_equipped_gold: 0,
                    opponent_equipped_gold: 0,
                    diff: 0,
                }),
                ..TeamGoldSummary::default()
            },
            itemization: ItemizationAdvice {
                sitting_components: vec![SittingComponentRecommendation {
                    kind: SittingComponentKind::AntiHeal,
                    item_id: 3165,
                    name: String::from("Anti-soin"),
                    remaining_cost: 800,
                    priority: 1.0,
                    short_reason: String::new(),
                    upgrades_into: None,
                }],
                ..ItemizationAdvice::default()
            },
            target_item_id: Some(TRIFORCE),
            ..MatchDecision::default()
        }
    }

    #[test]
    fn records_minute_gold_idle_span_and_real_purchases() -> Result<(), CoreError> {
        let mut rec = MatchRecorder::default();
        let mode = GameMode::RankedSolo;
        rec.observe(mode, &game(60, 1600, 100, &[]));
        rec.observe(mode, &game(65, 1700, 150, &[]));
        rec.observe(mode, &game(70, 300, 160, &[(SHEEN, 700)]));
        rec.observe(mode, &game(75, 300, 170, &[(TRIFORCE, 3333)]));
        rec.note_decision(&sample_dec());
        rec.observe(mode, &game(125, 900, 300, &[(TRIFORCE, 3333)]));
        rec.observe(
            mode,
            &game(130, 100, 320, &[(TRIFORCE, 3333), (BOOTS, 300)]),
        );
        rec.observe(
            mode,
            &game(
                135,
                0,
                330,
                &[(TRIFORCE, 3333), (BOOTS, 300), (TRIFORCE, 3333)],
            ),
        );
        let r = finish(&mut rec)?;
        let tl = &r.timeline;
        assert_eq!(
            tl.gold.iter().map(|p| p.sec).collect::<Vec<_>>(),
            [60, 125, 135]
        );
        assert_eq!(
            (
                tl.idle_gold.len(),
                tl.idle_gold[0].end_sec,
                tl.idle_gold[0].peak_gold
            ),
            (1, 65, 1700)
        );
        assert_eq!(
            tl.purchases
                .iter()
                .map(|p| (p.item_id, p.recommended))
                .collect::<Vec<_>>(),
            [(SHEEN, None), (BOOTS, Some(false)), (TRIFORCE, Some(true))]
        );
        assert_eq!(
            (
                r.opponent.as_deref(),
                tl.events.len(),
                tl.buffers.len(),
                tl.buffers[0].outstanding_sec,
                r.kills,
                r.creep_score
            ),
            (Some("Zed"), 1, 1, 15, 9, 200)
        );
        Ok(())
    }

    #[test]
    fn page_starters_count_as_recommended() -> Result<(), CoreError> {
        let db = builtin_fallback_db();
        let mode = GameMode::RankedSolo;
        let mut ig = MockEngine::default()
            .load_scenario(MockScenarioId::InGameRift)
            .in_game
            .ok_or(CoreError::OfflineCacheUnavailable)?;
        let q = meta_query_for_match(&ig, mode, db.patch.clone(), EloBracket::EmeraldPlus, &db);
        let d2 = evaluate_match_for_target(
            &ig,
            mode,
            &db,
            &build_fallback_meta(&q, Some(&db)),
            BuildSelection::default(),
        );
        let st = active_page(&d2)
            .and_then(|p| p.starter_items.iter().find(|s| s.total_gold >= 200))
            .ok_or(CoreError::OfflineCacheUnavailable)?
            .clone();
        let mut r2 = MatchRecorder::default();
        ig.current_gold = 500;
        r2.observe(mode, &ig);
        r2.note_decision(&d2);
        ig.current_gold = 50;
        for pl in ig.players.iter_mut().filter(|p| p.is_local_player) {
            pl.items.push(item(st.id, st.total_gold));
        }
        r2.observe(mode, &ig);
        assert_eq!(
            finish(&mut r2)?
                .timeline
                .purchases
                .iter()
                .map(|p| (p.item_id, p.recommended))
                .collect::<Vec<_>>(),
            [(st.id, Some(true))]
        );
        Ok(())
    }

    #[test]
    fn records_deaths_lane_cs_and_resets_on_rewind() -> Result<(), CoreError> {
        let mut rec = MatchRecorder::default();
        let tick = |t: u32, g: u32, dead: bool| {
            let mut s = game(t, g, 0, &[]);
            s.players[0].is_dead = dead;
            let mut rival = s.players[0].clone();
            rival.team = String::from("CHAOS");
            rival.is_local_player = false;
            rival.creep_score = 95;
            s.players.push(rival);
            s
        };
        for (t, g, d) in [
            (300, 1800, false),
            (305, 1800, true),
            (310, 1800, true),
            (605, 400, false),
            (610, 400, true),
        ] {
            rec.observe(GameMode::RankedSolo, &tick(t, g, d));
        }
        let tl = finish(&mut rec)?.timeline;
        assert_eq!(
            tl.deaths
                .iter()
                .map(|d| (d.sec, d.gold))
                .collect::<Vec<_>>(),
            [(305, 1800), (610, 400)]
        );
        assert_eq!(
            tl.lane_cs.map(|l| (l.sec, l.mine, l.theirs)),
            Some((605, 88, 95))
        );

        let mut r2 = MatchRecorder::default();
        r2.observe(GameMode::Aram, &game(900, 100, 0, &[]));
        r2.observe(GameMode::Aram, &game(10, 100, 0, &[]));
        assert_eq!(
            (
                finish(&mut r2)?.timeline.gold.first().map(|p| p.sec),
                r2.is_pending()
            ),
            (Some(10), false)
        );
        Ok(())
    }

    #[test]
    fn settle_handles_pending_timeouts_remakes_and_foreign_blocks() {
        let mut rec = MatchRecorder::default();
        rec.observe(GameMode::Aram, &game(900, 100, 0, &[]));
        assert!(
            rec.settle(&PostGame::Playing, MatchOutcome::Win, None, 1)
                .is_none()
        );
        assert!((0..59).all(|_| {
            rec.settle(&PostGame::Pending, MatchOutcome::Win, None, 1)
                .is_none()
        }));
        let done = rec.settle(&PostGame::Pending, MatchOutcome::Win, None, 7);
        assert_eq!(
            done.map(|r| (r.outcome, r.game_id, r.duration_sec, r.ended_at_ms)),
            Some((MatchOutcome::Win, None, 900, 7))
        );
        assert!(!rec.is_pending());

        rec.observe(GameMode::Aram, &game(900, 100, 0, &[]));
        assert!(
            (0..60).all(|_| rec
                .settle(&PostGame::Pending, MatchOutcome::Unknown, None, 1)
                .is_none())
                && !rec.is_pending()
        );

        for (dur, counts) in [(900, false), (200, true)] {
            let mut r = MatchRecorder::default();
            r.observe(GameMode::RankedSolo, &game(dur, 100, 0, &[]));
            assert!(
                r.settle(&eog(103, dur, counts), MatchOutcome::Win, None, 1)
                    .is_none()
                    && !r.is_pending()
            );
        }

        let db = builtin_fallback_db();
        let mut r = MatchRecorder::default();
        r.observe(GameMode::RankedSolo, &game(900, 100, 0, &[]));
        assert!(
            r.settle(&eog(238, 900, true), MatchOutcome::Win, Some(&db), 1)
                .is_none()
                && r.is_pending()
        );
        assert_eq!(
            r.settle(&eog(103, 900, true), MatchOutcome::Win, Some(&db), 1)
                .map(|m| (m.game_id, m.champion_id)),
            Some((Some(42), 103))
        );
        r.observe(GameMode::RankedSolo, &game(800, 100, 0, &[]));
        assert!(
            r.settle(&eog(103, 900, true), MatchOutcome::Win, Some(&db), 1)
                .is_none()
                && r.is_pending()
        );
    }

    fn lobby(complete: bool) -> Lobby {
        let seat = |champion_id: u32, rank: Option<Rank>, read: bool| LobbyPlayer {
            riot_id: format!("Joueur{champion_id}#EUW"),
            champion_id,
            rank,
            rank_read: read,
            party: read.then_some(Grouping::Party(Party { id: 1, size: 2 })),
            local: champion_id == 103,
        };
        let gold = Rank {
            tier: Tier::Gold,
            division: Some(2),
            lp: 40,
            wins: 10,
            losses: 8,
        };
        Lobby {
            game_id: 42,
            allies: vec![seat(103, None, true)],
            enemies: vec![seat(238, Some(gold), true), seat(64, None, false)],
            complete,
        }
    }

    #[test]
    fn scoreboard_keeps_role_rank_and_party_of_each_player() -> Result<(), CoreError> {
        let db = builtin_fallback_db();
        let mut rec = MatchRecorder::default();
        let mut state = game(900, 100, 0, &[]);
        let mut zed = state.players[0].clone();
        zed.champion = String::from("Zed");
        zed.team = String::from("CHAOS");
        zed.role = String::from("MIDDLE");
        zed.is_local_player = false;
        state.players.push(zed);
        rec.observe(GameMode::RankedSolo, &state);
        rec.note_lobby(lobby(true));
        rec.note_lobby(Lobby {
            enemies: Vec::new(),
            ..lobby(false)
        });
        let line = |champion_id: u32, ally: bool, role: Option<LaneRole>| ScoreLine {
            champion_id,
            ally,
            role,
            ..ScoreLine::default()
        };
        let PostGame::Ended(mut report) = eog(103, 1500, true) else {
            return Err(CoreError::OfflineCacheUnavailable);
        };
        report.scoreboard = vec![
            line(103, true, Some(LaneRole::Top)),
            line(238, false, None),
            line(64, false, None),
            line(238, true, None),
        ];
        let lines = rec
            .settle(&PostGame::Ended(report), MatchOutcome::Win, Some(&db), 5)
            .ok_or(CoreError::OfflineCacheUnavailable)?
            .timeline
            .scoreboard;
        let read: Vec<_> = lines
            .iter()
            .map(|l| {
                (
                    l.role,
                    l.rank.map(|rank| rank.tier),
                    l.rank_read,
                    l.party.is_some(),
                )
            })
            .collect();
        assert_eq!(
            read,
            [
                (Some(LaneRole::Top), None, true, true),
                (Some(LaneRole::Mid), Some(Tier::Gold), true, true),
                (None, None, false, false),
                (None, None, false, false),
            ]
        );
        Ok(())
    }

    #[test]
    fn a_lobby_from_another_game_or_without_me_never_reaches_the_scoreboard()
    -> Result<(), CoreError> {
        let db = builtin_fallback_db();
        let other_game = || Lobby {
            game_id: 41,
            ..lobby(true)
        };
        let without_me = || {
            let Lobby {
                allies, enemies, ..
            } = lobby(true);
            Lobby {
                allies: enemies,
                enemies: allies,
                ..lobby(true)
            }
        };
        for (reads, kept) in [
            (vec![other_game()], false),
            (vec![without_me()], false),
            (vec![other_game(), lobby(false)], true),
            (vec![lobby(false), without_me()], true),
        ] {
            let mut rec = MatchRecorder::default();
            rec.observe(GameMode::RankedSolo, &game(900, 100, 0, &[]));
            for read in reads {
                rec.note_lobby(read);
            }
            let PostGame::Ended(mut report) = eog(103, 1500, true) else {
                return Err(CoreError::OfflineCacheUnavailable);
            };
            report.scoreboard = vec![ScoreLine {
                champion_id: 103,
                ally: true,
                ..ScoreLine::default()
            }];
            let record = rec
                .settle(&PostGame::Ended(report), MatchOutcome::Win, Some(&db), 5)
                .ok_or(CoreError::OfflineCacheUnavailable)?;
            let me = &record.timeline.scoreboard[0];
            assert_eq!(
                (me.rank_read, me.riot_id.as_str()),
                (kept, if kept { "Joueur103#EUW" } else { "" })
            );
        }
        Ok(())
    }

    #[test]
    fn lobby_is_read_once_when_complete_and_retried_a_few_times_otherwise() {
        let mut rec = MatchRecorder::default();
        assert!(!rec.claim_lobby_read());
        let claims = |taker: &mut MatchRecorder, secs: std::ops::Range<u32>| {
            secs.filter(|&sec| {
                taker.observe(GameMode::Aram, &game(sec, 100, 0, &[]));
                taker.claim_lobby_read()
            })
            .collect::<Vec<_>>()
        };
        assert_eq!(claims(&mut rec, 10..400), [10, 70, 130]);

        let mut read = MatchRecorder::default();
        assert_eq!(claims(&mut read, 10..20), [10]);
        read.note_lobby(lobby(true));
        assert_eq!(claims(&mut read, 20..400), Vec::<u32>::new());
    }

    #[test]
    fn history_fallback_waits_for_the_end_screen_first() {
        let mut rec = MatchRecorder::default();
        rec.observe(GameMode::Aram, &game(900, 100, 0, &[]));
        let tries = |taker: &mut MatchRecorder| {
            (1..=30)
                .filter(|_| {
                    let _ = taker.settle(&PostGame::Pending, MatchOutcome::Win, None, 1);
                    taker.history_fallback() == Some(42)
                })
                .collect::<Vec<u32>>()
        };
        assert_eq!(tries(&mut rec), Vec::<u32>::new());
        rec.note_lobby(lobby(false));
        assert_eq!(tries(&mut rec), [5, 10, 15, 20, 25]);
    }
}
