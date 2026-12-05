use std::collections::{BTreeMap, BTreeSet};

use crate::data::types::PatchDatabase;
use crate::engine::components::ComponentPriorityStep;
use crate::engine::{BuildPage, MatchDecision};
use crate::memory::{
    BufferDelay, DeathMark, GoldPoint, IdleGoldSpan, LaneCs, MatchOutcome, MatchRecord,
    MatchTimeline, PostGame, Purchase, ScoreLine,
};
use crate::state::{GameMode, InGameState, PlayerSnapshot};

const NEW_GAME_REWIND_SEC: u32 = 30;
const IDLE_GOLD_THRESHOLD: u32 = 1500;
const MIN_PURCHASE_GOLD: u32 = 200;
const MAX_TICK_SEC: u32 = 5;
const PENDING_TICKS_BEFORE_GIVING_UP: u32 = 60;
const MIN_RECORDED_DURATION_SEC: u32 = 300;
const EOG_DURATION_SLACK_SEC: u32 = 60;
const LANE_CHECK_SEC: u32 = 600;
const LANE_CHECK_WINDOW_SEC: u32 = 90;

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
        }
    }

    fn track_gold(&mut self, game: &InGameState) {
        let sec = game.game_time_sec;
        let minute = sec / 60;
        if self.gold.last().is_none_or(|p| p.sec / 60 != minute) {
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
        eog: Option<&crate::memory::EogStats>,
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
        timeline.scoreboard = eog.map_or_default(|e| scoreboard(e, db));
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

fn scoreboard(eog: &crate::memory::EogStats, db: Option<&PatchDatabase>) -> Vec<ScoreLine> {
    eog.scoreboard
        .iter()
        .map(|line| {
            let mut line = line.clone();
            if let Some(champion) = db.and_then(|db| db.champion_by_id(line.champion_id)) {
                line.champion.clone_from(&champion.name);
            }
            line
        })
        .collect()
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
    use crate::data::types::{
        AramBalanceModifiers, ChampionArchetype, ChampionBaseStats, ChampionProfile, DamageProfile,
        PatchDatabase, ScalingCurve,
    };
    use crate::engine::gold::{LaneGoldDiff, TeamGoldSummary};
    use crate::engine::items::{
        ItemizationAdvice, SittingComponentKind, SittingComponentRecommendation,
    };
    use crate::engine::threat::EnemyThreatProfile;
    use crate::engine::{
        BuildSelection, MatchDecision, evaluate_match_for_target, meta_query_for_match,
    };
    use crate::error::CoreError;
    use crate::memory::{EogStats, MatchOutcome, MatchRecord, PostGame};
    use crate::meta::fallback::{NoopLcuRuneProvider, build_fallback_meta};
    use crate::meta::types::ItemSlot;
    use crate::mock::MockEngine;
    use crate::state::{
        GameMode, InGameState, ItemSnapshot, MatchEventsSummary, MockScenarioId, PlayerSnapshot,
        TimelineEvent, TimelineEventKind,
    };

    const SHEEN: u32 = 3057;
    const TRIFORCE: u32 = 3078;
    const BOOTS: u32 = 3020;
    const ANTI_HEAL: u32 = 3165;

    fn item(id: u32, total_gold: u32) -> ItemSnapshot {
        ItemSnapshot {
            id,
            name: format!("objet {id}"),
            total_gold,
        }
    }

    fn game(time: u32, gold: u32, diff: i32, items: Vec<ItemSnapshot>) -> InGameState {
        InGameState {
            rune_perk_ids: Vec::new(),
            game_time_sec: time,
            active_champion: String::from("Ahri"),
            current_gold: gold,
            free_item_slots: 2,
            at_fountain: false,
            in_combat: false,
            is_dead: false,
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
                items,
                equipped_gold: 0,
                is_local_player: true,
                keystone_rune: None,
                secondary_rune_tree: None,
                is_dead: false,
                respawn_timer_sec: 0,
            }],
            objectives: Vec::new(),
            events_summary: MatchEventsSummary::default(),
            aram_modifiers: None,
            mayhem: None,
            champion_stats: None,
            skill_ranks: None,
            active_timers: Vec::new(),
            spike_alerts: Vec::new(),
            timeline: vec![TimelineEvent {
                sec: time,
                kind: TimelineEventKind::Kill,
                label: String::from("Zed"),
                ally: true,
            }],
        }
    }

    fn decision() -> MatchDecision {
        MatchDecision {
            gold: TeamGoldSummary {
                allies_equipped_gold: 0,
                enemies_equipped_gold: 0,
                team_gold_diff: 0,
                lane_diff: Some(LaneGoldDiff {
                    local_champion: String::from("Ahri"),
                    opponent_champion: String::from("Zed"),
                    role: String::from("MIDDLE"),
                    local_equipped_gold: 0,
                    opponent_equipped_gold: 0,
                    diff: 0,
                }),
                players: Vec::new(),
            },
            threat: EnemyThreatProfile::default(),
            itemization: ItemizationAdvice {
                enemy_counters: Vec::new(),
                target_slot: ItemSlot::Slot1,
                planned_item: None,
                recommended_items: Vec::new(),
                boots_recommendation: None,
                boots_candidates: Vec::new(),
                boots_due: false,
                sitting_components: vec![SittingComponentRecommendation {
                    kind: SittingComponentKind::AntiHeal,
                    item_id: ANTI_HEAL,
                    name: String::from("Anti-soin"),
                    remaining_cost: 800,
                    priority: 1.0,
                    short_reason: String::new(),
                    upgrades_into: None,
                }],
                sell_advice: None,
                combat_summary: None,
            },
            component_order: None,
            back_basket: None,
            enemy_summoners: Vec::new(),
            skill_priority: Vec::new(),
            skill_order: Vec::new(),
            mayhem_advice: None,
            build_pages: Vec::new(),
            active_page_id: None,
            target_item_id: Some(TRIFORCE),
            back_window: None,
            spike_ready: false,
            skill_up: None,
            upcoming_skills: Vec::new(),
            lane_win_rate: None,
            focus: None,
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

    fn ahri_db() -> PatchDatabase {
        let mut db = builtin_fallback_db();
        let _ = db.champions.insert(
            103,
            ChampionProfile {
                id: 103,
                key: String::from("Ahri"),
                name: String::from("Ahri"),
                archetypes: vec![ChampionArchetype::Mage],
                primary_role: None,
                damage_profile: DamageProfile::default(),
                scaling: ScalingCurve::default(),
                aram_modifiers: AramBalanceModifiers::default(),
                base_stats: ChampionBaseStats::default(),
            },
        );
        db
    }

    fn finish(recorder: &mut MatchRecorder) -> Result<MatchRecord, CoreError> {
        recorder
            .settle(&eog(103, 1500, true), MatchOutcome::Unknown, None, 5)
            .ok_or_else(|| CoreError::LcuUnavailable {
                reason: String::from("aucune partie enregistrée"),
            })
    }

    #[test]
    fn records_minute_gold_idle_span_and_real_purchases() -> Result<(), CoreError> {
        let mut recorder = MatchRecorder::default();
        let mode = GameMode::RankedSolo;
        recorder.observe(mode, &game(60, 1600, 100, vec![]));
        recorder.observe(mode, &game(65, 1700, 150, vec![]));
        recorder.observe(mode, &game(70, 300, 160, vec![item(SHEEN, 700)]));
        recorder.observe(mode, &game(75, 300, 170, vec![item(TRIFORCE, 3333)]));
        recorder.note_decision(&decision());
        recorder.observe(mode, &game(125, 900, 300, vec![item(TRIFORCE, 3333)]));
        recorder.observe(
            mode,
            &game(130, 100, 320, vec![item(TRIFORCE, 3333), item(BOOTS, 300)]),
        );
        recorder.observe(
            mode,
            &game(
                135,
                0,
                330,
                vec![item(TRIFORCE, 3333), item(BOOTS, 300), item(TRIFORCE, 3333)],
            ),
        );
        let record = finish(&mut recorder)?;
        let timeline = record.timeline;
        let gold_secs: Vec<u32> = timeline.gold.iter().map(|p| p.sec).collect();
        assert_eq!(gold_secs, vec![60, 125, 135]);
        assert_eq!(timeline.idle_gold.len(), 1);
        assert_eq!(timeline.idle_gold[0].end_sec, 65);
        assert_eq!(timeline.idle_gold[0].peak_gold, 1700);
        let bought: Vec<(u32, Option<bool>)> = timeline
            .purchases
            .iter()
            .map(|p| (p.item_id, p.recommended))
            .collect();
        assert_eq!(
            bought,
            vec![(SHEEN, None), (BOOTS, Some(false)), (TRIFORCE, Some(true))]
        );
        assert_eq!(record.opponent.as_deref(), Some("Zed"));
        assert_eq!(timeline.events.len(), 1);
        assert_eq!(timeline.buffers.len(), 1);
        assert_eq!(timeline.buffers[0].outstanding_sec, 15);
        assert_eq!((record.kills, record.creep_score), (9, 200));
        Ok(())
    }

    #[test]
    fn page_starters_count_as_recommended() -> Result<(), CoreError> {
        let db = builtin_fallback_db();
        let mut engine = MockEngine::default();
        let mut in_game = engine
            .load_scenario(MockScenarioId::InGameRift)
            .in_game
            .ok_or(CoreError::OfflineCacheUnavailable)?;
        let mode = GameMode::RankedSolo;
        let query = meta_query_for_match(
            &in_game,
            mode,
            db.patch.clone(),
            EloBracket::EmeraldPlus,
            &db,
        );
        let meta = build_fallback_meta(&query, Some(&db), &NoopLcuRuneProvider);
        let decision =
            evaluate_match_for_target(&in_game, mode, &db, &meta, BuildSelection::default());
        let starter = active_page(&decision)
            .and_then(|page| page.starter_items.iter().find(|s| s.total_gold >= 200))
            .ok_or(CoreError::OfflineCacheUnavailable)?
            .clone();

        let mut recorder = MatchRecorder::default();
        in_game.current_gold = 500;
        recorder.observe(mode, &in_game);
        recorder.note_decision(&decision);
        in_game.current_gold = 50;
        for player in in_game.players.iter_mut().filter(|p| p.is_local_player) {
            player.items.push(item(starter.id, starter.total_gold));
        }
        recorder.observe(mode, &in_game);
        let bought = finish(&mut recorder)?.timeline.purchases;
        assert_eq!(
            bought
                .iter()
                .map(|p| (p.item_id, p.recommended))
                .collect::<Vec<_>>(),
            vec![(starter.id, Some(true))]
        );
        Ok(())
    }

    #[test]
    fn records_deaths_with_gold_on_hand_and_lane_cs_at_ten() -> Result<(), CoreError> {
        let mut recorder = MatchRecorder::default();
        let mode = GameMode::RankedSolo;
        let tick = |time: u32, gold: u32, dead: bool| {
            let mut state = game(time, gold, 0, vec![]);
            state.players[0].is_dead = dead;
            let mut rival = state.players[0].clone();
            rival.team = String::from("CHAOS");
            rival.is_local_player = false;
            rival.creep_score = 95;
            state.players.push(rival);
            state
        };
        recorder.observe(mode, &tick(300, 1800, false));
        recorder.observe(mode, &tick(305, 1800, true));
        recorder.observe(mode, &tick(310, 1800, true));
        recorder.observe(mode, &tick(605, 400, false));
        recorder.observe(mode, &tick(610, 400, true));
        let timeline = finish(&mut recorder)?.timeline;
        let deaths: Vec<(u32, u32)> = timeline.deaths.iter().map(|d| (d.sec, d.gold)).collect();
        assert_eq!(deaths, vec![(305, 1800), (610, 400)]);
        let lane = timeline.lane_cs.map(|l| (l.sec, l.mine, l.theirs));
        assert_eq!(lane, Some((605, 88, 95)));
        Ok(())
    }

    #[test]
    fn rewinding_game_time_starts_a_fresh_draft() -> Result<(), CoreError> {
        let mut recorder = MatchRecorder::default();
        recorder.observe(GameMode::Aram, &game(900, 100, 0, vec![]));
        recorder.observe(GameMode::Aram, &game(10, 100, 0, vec![]));
        let record = finish(&mut recorder)?;
        assert_eq!(record.timeline.gold.first().map(|p| p.sec), Some(10));
        assert!(!recorder.is_pending());
        Ok(())
    }

    #[test]
    fn pending_settles_after_sixty_ticks_with_live_outcome() {
        let mut recorder = MatchRecorder::default();
        recorder.observe(GameMode::Aram, &game(900, 100, 0, vec![]));
        assert!(
            recorder
                .settle(&PostGame::Playing, MatchOutcome::Win, None, 1)
                .is_none()
        );
        for _ in 0..59 {
            assert!(
                recorder
                    .settle(&PostGame::Pending, MatchOutcome::Win, None, 1)
                    .is_none()
            );
        }
        let record = recorder.settle(&PostGame::Pending, MatchOutcome::Win, None, 7);
        assert_eq!(record.as_ref().map(|r| r.outcome), Some(MatchOutcome::Win));
        assert_eq!(record.as_ref().map(|r| r.game_id), Some(None));
        assert_eq!(
            record.map(|r| (r.duration_sec, r.ended_at_ms)),
            Some((900, 7))
        );
        assert!(!recorder.is_pending());

        recorder.observe(GameMode::Aram, &game(900, 100, 0, vec![]));
        for _ in 0..60 {
            let abandoned = recorder.settle(&PostGame::Pending, MatchOutcome::Unknown, None, 1);
            assert!(abandoned.is_none());
        }
        assert!(!recorder.is_pending());
    }

    #[test]
    fn uncounted_and_remade_games_are_dropped() {
        for (duration, counts) in [(900, false), (200, true)] {
            let mut recorder = MatchRecorder::default();
            recorder.observe(GameMode::RankedSolo, &game(duration, 100, 0, vec![]));
            let dropped = recorder.settle(&eog(103, duration, counts), MatchOutcome::Win, None, 1);
            assert!(dropped.is_none() && !recorder.is_pending());
        }
    }

    #[test]
    fn end_block_of_another_game_is_ignored() {
        let db = ahri_db();
        let mut recorder = MatchRecorder::default();
        recorder.observe(GameMode::RankedSolo, &game(900, 100, 0, vec![]));
        let other = recorder.settle(&eog(238, 900, true), MatchOutcome::Win, Some(&db), 1);
        assert!(other.is_none() && recorder.is_pending());
        let mine = recorder.settle(&eog(103, 900, true), MatchOutcome::Win, Some(&db), 1);
        assert_eq!(
            mine.map(|r| (r.game_id, r.champion_id)),
            Some((Some(42), 103))
        );

        recorder.observe(GameMode::RankedSolo, &game(800, 100, 0, vec![]));
        let stale = recorder.settle(&eog(103, 900, true), MatchOutcome::Win, Some(&db), 1);
        assert!(stale.is_none() && recorder.is_pending());
    }
}
