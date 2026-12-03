pub mod health;
pub mod spikes;
pub mod timers;
pub mod types;

#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::data::types::{
    GameMap, PatchDatabase, canonical_champion_alias, normalize_lookup, normalized_champion_lookup,
};
use crate::engine::gold::normalize_role;
use crate::http::{HttpMethod, LocalApiClient, LocalRequest, validate_loopback_url};
use crate::live_client::health::HealthTracker;
use crate::live_client::spikes::SpikeTracker;
use crate::live_client::timers::{
    EventParseContext, find_player_index_by_name, parse_events_and_timers,
};
use crate::live_client::types::{
    LiveAbilities, LiveAbility, LiveActivePlayer, LiveAllGameData, LiveChampionStats, LiveItem,
    LivePlayer,
};
use crate::memory::MatchOutcome;
use crate::state::{
    AramModifiersSnapshot, ChampionStatsSnapshot, GameMode, InGameState, ItemSnapshot,
    MayhemStateSnapshot, PlayerSnapshot, SkillRanks,
};

pub const DEFAULT_LIVE_CLIENT_BASE_URL: &str = "https://127.0.0.1:2999";
const LIVE_ALL_GAME_DATA_PATH: &str = "/liveclientdata/allgamedata";
const TRINKET_IDS: [u32; 4] = [2052, 3340, 3363, 3364];
const INVENTORY_SLOT_COUNT: u8 = 6;

#[derive(Debug, Clone, PartialEq)]
pub enum LivePollResult {
    Inactive,
    GameEnded {
        outcome: MatchOutcome,
    },
    Active {
        game_mode: GameMode,
        state: Box<InGameState>,
    },
}

#[derive(Debug)]
struct FountainSample {
    game_time_sec: u32,
    map: GameMap,
    is_dead: bool,
    current_hp: f64,
    max_hp: f64,
    current_gold: u32,
    item_ids: Vec<u32>,
}

#[derive(Debug, Default)]
struct FountainTracker {
    prev_game_time_sec: Option<u32>,
    prev_hp: f64,
    prev_gold: u32,
    prev_items: Vec<u32>,
    prev_is_dead: bool,
    sticky_until_sec: u32,
}

impl FountainTracker {
    fn reset(&mut self) {
        *self = Self::default();
    }

    fn update(&mut self, sample: FountainSample) -> bool {
        if self
            .prev_game_time_sec
            .is_some_and(|prev| sample.game_time_sec < prev)
        {
            self.reset();
        }
        let at_fountain = self.evaluate_fountain(&sample);
        self.prev_game_time_sec = Some(sample.game_time_sec);
        self.prev_hp = sample.current_hp;
        self.prev_gold = sample.current_gold;
        self.prev_items = sample.item_ids;
        self.prev_is_dead = sample.is_dead;
        at_fountain
    }

    fn evaluate_fountain(&mut self, sample: &FountainSample) -> bool {
        if sample.is_dead || sample.game_time_sec < 30 {
            return true;
        }
        if sample.map == GameMap::HowlingAbyss {
            return false;
        }
        let bought_item = self.prev_game_time_sec.is_some()
            && sample.current_gold < self.prev_gold
            && sample.item_ids != self.prev_items;
        let sold_item = self.prev_game_time_sec.is_some()
            && sample.current_gold >= self.prev_gold.saturating_add(20)
            && sample.item_ids.len() < self.prev_items.len();
        if self.prev_is_dead || bought_item || sold_item {
            self.sticky_until_sec = sample.game_time_sec.saturating_add(5);
            return true;
        }
        if let Some(prev_time) = self.prev_game_time_sec {
            let dt = sample.game_time_sec.saturating_sub(prev_time);
            let hp_delta = sample.current_hp - self.prev_hp;
            if hp_delta < -1.0 {
                self.sticky_until_sec = 0;
                return false;
            }
            if (1..=3).contains(&dt)
                && sample.max_hp > 1.0
                && hp_delta / (sample.max_hp * f64::from(dt)) >= 0.16
            {
                self.sticky_until_sec = sample.game_time_sec.saturating_add(4);
                return true;
            }
        }
        sample.game_time_sec <= self.sticky_until_sec
    }
}

#[derive(Debug, Clone)]
struct LockedChampion {
    name: String,
    from_db: bool,
}

#[derive(Debug, Default)]
struct ChampionSessionLock {
    prev_game_time_sec: Option<u32>,
    champ_select_local: Option<String>,
    locked_players: BTreeMap<String, LockedChampion>,
}

impl ChampionSessionLock {
    fn reset(&mut self) {
        *self = Self::default();
    }

    fn set_champ_select_local(&mut self, champion: Option<String>) {
        self.champ_select_local = champion
            .map(|name| name.trim().to_owned())
            .filter(|name| !name.is_empty());
    }

    fn begin_tick(&mut self, game_time_sec: u32) {
        if self
            .prev_game_time_sec
            .is_some_and(|prev| game_time_sec < prev)
        {
            self.locked_players.clear();
        }
        self.prev_game_time_sec = Some(game_time_sec);
    }

    fn resolve_player(
        &mut self,
        all_players: &[LivePlayer],
        idx: usize,
        is_local_player: bool,
        db: Option<&PatchDatabase>,
    ) -> String {
        let Some(raw) = all_players.get(idx) else {
            return String::new();
        };
        let key = player_session_key(raw, idx);
        if let Some(locked) = self.locked_players.get_mut(&key) {
            if !locked.from_db
                && let Some(profile) =
                    db.and_then(|database| database.champion_by_name(&locked.name))
            {
                locked.name.clone_from(&profile.name);
                locked.from_db = true;
            }
            return locked.name.clone();
        }

        let resolved = resolve_live_champion(raw, db);
        if is_local_player && let Some(cs_champ) = self.champ_select_local.clone() {
            let cs_profile = db.and_then(|database| database.champion_by_name(&cs_champ));
            let cs_canonical = cs_profile.map_or(cs_champ, |profile| profile.name.clone());
            if should_prefer_champ_select_hint(&cs_canonical, &resolved, all_players, idx, db) {
                let _ = self.locked_players.insert(
                    key,
                    LockedChampion {
                        name: cs_canonical.clone(),
                        from_db: cs_profile.is_some(),
                    },
                );
                self.champ_select_local = None;
                return cs_canonical;
            }
        }

        let should_lock = resolved.known_in_db
            || resolved.from_alias
            || (!resolved.name.is_empty() && db.is_none_or(|database| !database.complete));
        if should_lock {
            let _ = self.locked_players.insert(
                key,
                LockedChampion {
                    name: resolved.name.clone(),
                    from_db: resolved.known_in_db,
                },
            );
            if is_local_player {
                self.champ_select_local = None;
            }
        }
        resolved.name
    }
}

#[derive(Debug)]
pub struct LiveClientConnector {
    http: Arc<dyn LocalApiClient>,
    endpoint_url: String,
    fountain: FountainTracker,
    health: HealthTracker,
    spikes: SpikeTracker,
    champions: ChampionSessionLock,
}

impl LiveClientConnector {
    #[must_use]
    pub fn new(http: Arc<dyn LocalApiClient>, base_url_override: Option<String>) -> Self {
        let base = base_url_override
            .filter(|raw| !raw.trim().is_empty())
            .filter(|raw| validate_loopback_url(raw.trim()).is_ok())
            .unwrap_or_else(|| String::from(DEFAULT_LIVE_CLIENT_BASE_URL));
        let endpoint_url = format!("{}{LIVE_ALL_GAME_DATA_PATH}", base.trim_end_matches('/'));
        Self {
            http,
            endpoint_url,
            fountain: FountainTracker::default(),
            health: HealthTracker::default(),
            spikes: SpikeTracker::default(),
            champions: ChampionSessionLock::default(),
        }
    }

    pub fn reset_session(&mut self) {
        self.fountain.reset();
        self.health.reset();
        self.spikes.reset();
        self.champions.reset();
    }

    pub fn set_champ_select_champion(&mut self, champion: Option<String>) {
        self.champions.set_champ_select_local(champion);
    }

    pub async fn poll(
        &mut self,
        lcu_mode_hint: Option<GameMode>,
        db: Option<&PatchDatabase>,
    ) -> LivePollResult {
        let response = self
            .http
            .send(LocalRequest {
                method: HttpMethod::Get,
                url: &self.endpoint_url,
                basic_auth: None,
                json_body: None,
            })
            .await;

        let Ok(resp) = response else {
            return LivePollResult::Inactive;
        };
        if !(200..300).contains(&resp.status) {
            return LivePollResult::Inactive;
        }
        let Ok(raw) = serde_json::from_str::<LiveAllGameData>(&resp.body) else {
            return LivePollResult::Inactive;
        };
        self.normalize(&raw, lcu_mode_hint, db)
    }

    pub fn normalize(
        &mut self,
        raw: &LiveAllGameData,
        lcu_mode_hint: Option<GameMode>,
        db: Option<&PatchDatabase>,
    ) -> LivePollResult {
        if raw.all_players.is_empty() || is_loading_screen(raw) {
            return LivePollResult::Inactive;
        }
        let game_mode = resolve_live_game_mode(&raw.game_data, lcu_mode_hint);
        let map = GameMap::from_game_mode(game_mode);
        let game_time_sec = non_negative_f64_to_u32(raw.game_data.game_time);
        let local_idx = find_local_player_index(&raw.active_player, &raw.all_players);
        let ally_team = local_idx
            .and_then(|idx| raw.all_players.get(idx))
            .map_or("ORDER", |p| p.team.as_str());

        let parsed_events = parse_events_and_timers(
            &raw.events.events,
            &EventParseContext {
                players: &raw.all_players,
                ally_team,
                game_time_sec,
                map,
                map_terrain: &raw.game_data.map_terrain,
            },
        );
        if parsed_events.game_ended {
            self.reset_session();
            return LivePollResult::GameEnded {
                outcome: parsed_events.outcome,
            };
        }

        let state = self.build_in_game_state(
            raw,
            BuildStateMeta {
                game_mode,
                map,
                game_time_sec,
                local_idx,
                ally_team,
            },
            parsed_events,
            db,
        );
        LivePollResult::Active {
            game_mode,
            state: Box::new(state),
        }
    }

    fn normalize_players(
        &mut self,
        raw: &LiveAllGameData,
        meta: BuildStateMeta<'_>,
        db: Option<&PatchDatabase>,
    ) -> Vec<PlayerSnapshot> {
        let ctx = PlayerNormalizeCtx {
            active: &raw.active_player,
            mode: meta.game_mode,
            db,
        };
        raw.all_players
            .iter()
            .enumerate()
            .map(|(idx, player)| {
                let is_local = meta.local_idx == Some(idx);
                let champion = self
                    .champions
                    .resolve_player(&raw.all_players, idx, is_local, db);
                normalize_player(player, champion, is_local, &ctx)
            })
            .collect()
    }

    fn build_in_game_state(
        &mut self,
        raw: &LiveAllGameData,
        meta: BuildStateMeta<'_>,
        parsed_events: timers::ParsedMatchEvents,
        db: Option<&PatchDatabase>,
    ) -> InGameState {
        self.champions.begin_tick(meta.game_time_sec);
        let players = self.normalize_players(raw, meta, db);
        let local_snap = meta.local_idx.and_then(|idx| players.get(idx));
        let active_champion = local_snap.map_or_else(String::new, |p| p.champion.clone());
        let is_dead = local_snap.is_some_and(|p| p.is_dead);
        let stats = &raw.active_player.champion_stats;
        let current_gold = non_negative_f64_to_u32(raw.active_player.current_gold);
        let at_fountain = self.fountain.update(FountainSample {
            game_time_sec: meta.game_time_sec,
            map: meta.map,
            is_dead,
            current_hp: f64::from(raw.active_player.champion_stats.current_health),
            max_hp: f64::from(raw.active_player.champion_stats.max_health),
            current_gold,
            item_ids: local_snap.map_or_default(|p| p.items.iter().map(|it| it.id).collect()),
        });

        InGameState {
            spike_alerts: self
                .spikes
                .update(meta.game_time_sec, &players, meta.ally_team, db),
            game_time_sec: meta.game_time_sec,
            active_champion: active_champion.clone(),
            current_gold,
            free_item_slots: meta
                .local_idx
                .and_then(|idx| raw.all_players.get(idx))
                .map_or(INVENTORY_SLOT_COUNT, compute_free_item_slots),
            at_fountain,
            in_combat: self.health.update(
                meta.game_time_sec,
                stats.current_health,
                stats.max_health,
                is_dead,
            ),
            is_dead,
            team_gold_diff: compute_equipped_gold_diff(&players, meta.ally_team),
            players,
            objectives: parsed_events.objectives,
            events_summary: parsed_events.summary,
            timeline: parsed_events.timeline,
            aram_modifiers: resolve_aram_modifiers(meta.game_mode, &active_champion, db),
            mayhem: meta
                .game_mode
                .augment_pool()
                .map(|_| MayhemStateSnapshot::default()),
            skill_ranks: raw.active_player.abilities.as_ref().and_then(skill_ranks),
            rune_perk_ids: raw
                .active_player
                .full_runes
                .as_ref()
                .map_or_default(|runes| runes.general_runes.iter().map(|rune| rune.id).collect()),
            active_timers: parsed_events.active_timers,
            champion_stats: champion_stats_snapshot(stats),
        }
    }
}

#[derive(Clone, Copy)]
struct BuildStateMeta<'a> {
    game_mode: GameMode,
    map: GameMap,
    game_time_sec: u32,
    local_idx: Option<usize>,
    ally_team: &'a str,
}

fn skill_ranks(abilities: &LiveAbilities) -> Option<SkillRanks> {
    let rank = |ability: &Option<LiveAbility>| ability.as_ref().map(|a| a.ability_level);
    Some(SkillRanks {
        q: rank(&abilities.q)?,
        w: rank(&abilities.w)?,
        e: rank(&abilities.e)?,
        r: rank(&abilities.r)?,
    })
}

fn is_loading_screen(raw: &LiveAllGameData) -> bool {
    let started = raw
        .events
        .events
        .iter()
        .any(|event| event.event_name.eq_ignore_ascii_case("GameStart"));
    !started && (!raw.game_data.game_time.is_finite() || raw.game_data.game_time <= 0.0)
}

#[must_use]
pub(crate) fn non_negative_f64_to_u32(value: f64) -> u32 {
    if !value.is_finite() || value <= 0.0 {
        return 0;
    }
    let clamped = value.floor().min(f64::from(u32::MAX));
    format!("{clamped:.0}").parse::<u32>().unwrap_or(u32::MAX)
}

const fn non_negative(value: f32) -> f32 {
    if value.is_finite() {
        value.max(0.0)
    } else {
        0.0
    }
}

fn champion_stats_snapshot(raw: &LiveChampionStats) -> Option<ChampionStatsSnapshot> {
    let max_health = non_negative(raw.max_health);
    let attack_damage = non_negative(raw.attack_damage);
    if max_health <= 0.0 || attack_damage <= 0.0 {
        return None;
    }
    let crit_damage = non_negative(raw.crit_damage) / 100.0;
    let penetration = |percent: f32, bonus: f32| {
        non_negative(percent)
            .mul_add(-non_negative(bonus), 1.0)
            .clamp(0.0, 1.0)
    };
    Some(ChampionStatsSnapshot {
        attack_damage,
        ability_power: non_negative(raw.ability_power),
        attack_speed: non_negative(raw.attack_speed),
        crit_chance: non_negative(raw.crit_chance).min(1.0),
        crit_damage: if crit_damage < 1.0 { 1.75 } else { crit_damage },
        ability_haste: non_negative(raw.ability_haste),
        max_health,
        armor: non_negative(raw.armor),
        magic_resist: non_negative(raw.magic_resist),
        lethality: non_negative(raw.physical_lethality),
        armor_pen_pct: penetration(
            raw.armor_penetration_percent,
            raw.bonus_armor_penetration_percent,
        ),
        magic_pen_flat: non_negative(raw.magic_penetration_flat),
        magic_pen_pct: penetration(
            raw.magic_penetration_percent,
            raw.bonus_magic_penetration_percent,
        ),
    })
}

fn resolve_live_game_mode(game_data: &types::LiveGameData, lcu_hint: Option<GameMode>) -> GameMode {
    let upper = game_data.game_mode.trim().to_ascii_uppercase();
    if upper == "KIWI" || upper.contains("MAYHEM") {
        return GameMode::AramMayhem;
    }
    if upper == "ARAM" || game_data.map_number == 12 {
        return if lcu_hint == Some(GameMode::AramMayhem) {
            GameMode::AramMayhem
        } else {
            GameMode::Aram
        };
    }
    match lcu_hint {
        Some(mode @ (GameMode::RankedSolo | GameMode::RankedFlex | GameMode::NormalDraft)) => mode,
        _ => GameMode::NormalDraft,
    }
}

fn find_local_player_index(active: &LiveActivePlayer, players: &[LivePlayer]) -> Option<usize> {
    for needle in [
        active.riot_id.as_str(),
        active.summoner_name.as_str(),
        active.riot_id_game_name.as_str(),
    ] {
        if let Some(idx) = find_player_index_by_name(needle, players) {
            return Some(idx);
        }
    }
    players.first().map(|_| 0)
}

#[derive(Clone, Copy)]
struct PlayerNormalizeCtx<'a> {
    active: &'a LiveActivePlayer,
    mode: GameMode,
    db: Option<&'a PatchDatabase>,
}

struct ResolvedChampion {
    name: String,
    known_in_db: bool,
    from_alias: bool,
}

fn normalize_player(
    raw: &LivePlayer,
    champion: String,
    is_local_player: bool,
    ctx: &PlayerNormalizeCtx<'_>,
) -> PlayerSnapshot {
    let role = normalize_live_role(&raw.position, ctx.mode);
    let mut items = Vec::with_capacity(raw.items.len());
    for item in raw.items.iter().filter(|it| is_inventory_item(it)) {
        let snap = normalize_item(item, ctx.db);
        let copies = usize::try_from(item.count.clamp(1, 5)).unwrap_or(1);
        for _ in 0..copies {
            items.push(snap.clone());
        }
    }
    let equipped_gold = items
        .iter()
        .map(|it| it.total_gold)
        .fold(0_u32, u32::saturating_add);
    let summoners = extract_summoners(raw);
    let (keystone_rune, secondary_rune_tree) = extract_runes(raw, is_local_player, ctx.active);
    let respawn_timer_sec =
        u16::try_from(non_negative_f64_to_u32(raw.respawn_timer.ceil())).unwrap_or(u16::MAX);
    let is_dead = raw.is_dead || respawn_timer_sec > 0;
    let level = if is_local_player && ctx.active.level > raw.level {
        ctx.active.level
    } else {
        raw.level
    };

    PlayerSnapshot {
        champion,
        team: raw.team.clone(),
        role,
        level,
        kills: raw.scores.kills,
        deaths: raw.scores.deaths,
        assists: raw.scores.assists,
        creep_score: raw.scores.creep_score,
        summoners,
        items,
        equipped_gold,
        is_local_player,
        keystone_rune,
        secondary_rune_tree,
        is_dead,
        respawn_timer_sec,
    }
}

fn player_session_key(player: &LivePlayer, idx: usize) -> String {
    let identity = [
        player.riot_id.as_str(),
        player.summoner_name.as_str(),
        player.riot_id_game_name.as_str(),
    ]
    .into_iter()
    .map(str::trim)
    .find(|value| !value.is_empty());
    let team = player.team.trim().to_ascii_uppercase();
    identity.map_or_else(
        || format!("{team}:#{idx}"),
        |name| format!("{team}:{}", name.to_ascii_lowercase()),
    )
}

fn should_prefer_champ_select_hint(
    cs_canonical: &str,
    resolved: &ResolvedChampion,
    all_players: &[LivePlayer],
    local_idx: usize,
    db: Option<&PatchDatabase>,
) -> bool {
    let cs_norm = normalize_lookup(cs_canonical);
    if cs_norm.is_empty() {
        return false;
    }
    if resolved.name.is_empty() || cs_norm == normalize_lookup(&resolved.name) {
        return true;
    }
    let local_team = all_players.get(local_idx).map_or("", |p| p.team.as_str());
    let ally_took_hint = all_players.iter().enumerate().any(|(idx, p)| {
        idx != local_idx
            && p.team.eq_ignore_ascii_case(local_team)
            && normalize_lookup(&resolve_live_champion(p, db).name) == cs_norm
    });
    if ally_took_hint {
        return false;
    }
    let unrecognized_in_complete_db =
        !resolved.known_in_db && !resolved.from_alias && db.is_some_and(|d| d.complete);
    unrecognized_in_complete_db || matches!(cs_norm.as_str(), "viego" | "neeko" | "sylas")
}

fn resolve_live_champion(raw: &LivePlayer, db: Option<&PatchDatabase>) -> ResolvedChampion {
    if let Some(database) = db
        && let Some(profile) = database
            .champion_by_name(&raw.champion_name)
            .or_else(|| database.champion_by_name(&raw.raw_champion_name))
    {
        return ResolvedChampion {
            name: profile.name.clone(),
            known_in_db: true,
            from_alias: false,
        };
    }
    if let Some(alias) =
        canonical_champion_alias(&normalized_champion_lookup(&raw.raw_champion_name))
            .or_else(|| canonical_champion_alias(&normalized_champion_lookup(&raw.champion_name)))
    {
        return ResolvedChampion {
            name: String::from(alias),
            known_in_db: false,
            from_alias: true,
        };
    }
    let fallback = raw.champion_name.trim();
    let name = if fallback.is_empty() {
        let raw_trimmed = raw.raw_champion_name.trim();
        raw_trimmed
            .strip_prefix("game_character_displayname_")
            .unwrap_or(raw_trimmed)
            .to_owned()
    } else {
        fallback.to_owned()
    };
    ResolvedChampion {
        name,
        known_in_db: false,
        from_alias: false,
    }
}

fn normalize_live_role(position: &str, mode: GameMode) -> String {
    match mode {
        GameMode::Aram => String::from("ARAM"),
        GameMode::AramMayhem => String::from("MAYHEM"),
        GameMode::RankedSolo | GameMode::RankedFlex | GameMode::NormalDraft => {
            let norm = normalize_role(position);
            if norm.is_empty() {
                String::from("FLEX")
            } else {
                String::from(norm)
            }
        }
    }
}

fn is_inventory_item(item: &LiveItem) -> bool {
    item.item_id > 0 && item.slot < INVENTORY_SLOT_COUNT && !TRINKET_IDS.contains(&item.item_id)
}

fn compute_free_item_slots(player: &LivePlayer) -> u8 {
    let mut slot_mask = 0_u8;
    for item in player.items.iter().filter(|it| is_inventory_item(it)) {
        slot_mask |= 1_u8 << item.slot;
    }
    let occupied = u8::try_from(slot_mask.count_ones()).unwrap_or(INVENTORY_SLOT_COUNT);
    INVENTORY_SLOT_COUNT.saturating_sub(occupied)
}

fn normalize_item(item: &LiveItem, db: Option<&PatchDatabase>) -> ItemSnapshot {
    let (name, unit_gold) = db
        .and_then(|database| database.item(item.item_id))
        .map_or_else(
            || (item.display_name.clone(), item.price),
            |entry| (entry.name.clone(), entry.gold.total),
        );
    ItemSnapshot {
        id: item.item_id,
        name,
        total_gold: unit_gold,
    }
}

fn extract_summoners(raw: &LivePlayer) -> [String; 2] {
    let first = raw
        .summoner_spells
        .as_ref()
        .and_then(|s| s.summoner_spell_one.as_ref())
        .map(|s| s.display_name.trim())
        .filter(|s| !s.is_empty())
        .unwrap_or("Sort 1");
    let second = raw
        .summoner_spells
        .as_ref()
        .and_then(|s| s.summoner_spell_two.as_ref())
        .map(|s| s.display_name.trim())
        .filter(|s| !s.is_empty())
        .unwrap_or("Sort 2");
    [String::from(first), String::from(second)]
}

fn extract_runes(
    raw: &LivePlayer,
    is_local: bool,
    active: &LiveActivePlayer,
) -> (Option<String>, Option<String>) {
    let from_player = raw.runes.as_ref().map(|r| {
        (
            r.keystone
                .as_ref()
                .map(|k| k.display_name.trim().to_owned())
                .filter(|s| !s.is_empty()),
            r.secondary_rune_tree
                .as_ref()
                .map(|t| t.display_name.trim().to_owned())
                .filter(|s| !s.is_empty()),
        )
    });
    if let Some((Some(k), sec)) = from_player {
        return (Some(k), sec);
    }
    if is_local && let Some(full) = &active.full_runes {
        let keystone = full
            .keystone
            .as_ref()
            .map(|k| k.display_name.trim().to_owned())
            .filter(|s| !s.is_empty());
        let secondary = full
            .secondary_rune_tree
            .as_ref()
            .map(|t| t.display_name.trim().to_owned())
            .filter(|s| !s.is_empty());
        return (keystone, secondary);
    }
    from_player.unwrap_or((None, None))
}

fn compute_equipped_gold_diff(players: &[PlayerSnapshot], ally_team: &str) -> i32 {
    let allies: i64 = players
        .iter()
        .filter(|p| p.team.eq_ignore_ascii_case(ally_team))
        .map(|p| i64::from(p.equipped_gold))
        .sum();
    let enemies: i64 = players
        .iter()
        .filter(|p| !p.team.eq_ignore_ascii_case(ally_team))
        .map(|p| i64::from(p.equipped_gold))
        .sum();
    i32::try_from(allies - enemies).unwrap_or(0)
}

fn resolve_aram_modifiers(
    mode: GameMode,
    champion_name: &str,
    db: Option<&PatchDatabase>,
) -> Option<AramModifiersSnapshot> {
    if !matches!(mode, GameMode::Aram | GameMode::AramMayhem) {
        return None;
    }
    let balance = db
        .and_then(|database| database.champion_by_name(champion_name))
        .map_or_default(|profile| profile.aram_modifiers);
    Some(AramModifiersSnapshot {
        dmg_dealt: balance.dmg_dealt,
        dmg_taken: balance.dmg_taken,
        healing: balance.healing,
        shielding: balance.shielding,
        ability_haste: balance.ability_haste,
        summoner_haste: balance.summoner_haste,
    })
}
