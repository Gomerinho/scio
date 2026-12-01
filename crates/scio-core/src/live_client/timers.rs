use std::collections::BTreeMap;

use crate::data::types::GameMap;
use crate::live_client::non_negative_f64_to_u32;
use crate::live_client::types::{LiveEvent, LivePlayer};
use crate::memory::MatchOutcome;
use crate::state::{
    ActiveTimerKind, ActiveTimerSnapshot, MatchEventsSummary, ObjectiveTimerSnapshot,
    TimelineEvent, TimelineEventKind,
};

const DRAGON_INITIAL_SPAWN_SEC: u32 = 300;
const DRAGON_RESPAWN_SEC: u32 = 300;
const ELDER_RESPAWN_SEC: u32 = 360;
const VOIDGRUBS_INITIAL_SPAWN_SEC: u32 = 480;
const VOIDGRUBS_DESPAWN_SEC: u32 = 885;
const VOIDGRUBS_CAMP_SIZE: u8 = 3;
const HERALD_INITIAL_SPAWN_SEC: u32 = 900;
const HERALD_DESPAWN_SEC: u32 = 1185;
const BARON_INITIAL_SPAWN_SEC: u32 = 1200;
const BARON_RESPAWN_SEC: u32 = 360;
const REMINDER_WINDOW_SEC: u32 = 60;
const INHIBITOR_RESPAWN_SEC: u32 = 300;
const BARON_BUFF_SEC: u32 = 180;
const ELDER_BUFF_SEC: u32 = 150;

#[derive(Debug, Clone, Copy)]
pub struct EventParseContext<'a> {
    pub players: &'a [LivePlayer],
    pub ally_team: &'a str,
    pub game_time_sec: u32,
    pub map: GameMap,
    pub map_terrain: &'a str,
}

#[derive(Debug, Default)]
pub struct ParsedMatchEvents {
    pub objectives: Vec<ObjectiveTimerSnapshot>,
    pub summary: MatchEventsSummary,
    pub game_ended: bool,
    pub active_timers: Vec<ActiveTimerSnapshot>,
    pub outcome: MatchOutcome,
    pub timeline: Vec<TimelineEvent>,
}

#[derive(Debug, Clone, Copy)]
struct KillRecord {
    at_sec: u32,
    favors_ally: bool,
}

#[derive(Debug, Default)]
struct ObjectiveAccumulator {
    inhibitors: BTreeMap<String, KillRecord>,
    baron_buff: Option<KillRecord>,
    elder_buff: Option<KillRecord>,
    summary: MatchEventsSummary,
    timeline: Vec<TimelineEvent>,
    outcome: MatchOutcome,
    last_dragon_kill_sec: Option<u32>,
    last_dragon_is_elder: bool,
    last_baron_kill_sec: Option<u32>,
    game_ended: bool,
}

#[must_use]
pub fn parse_events_and_timers(
    events: &[LiveEvent],
    ctx: &EventParseContext<'_>,
) -> ParsedMatchEvents {
    let mut acc = ObjectiveAccumulator::default();
    for event in events {
        apply_event(&mut acc, event, ctx);
    }
    let objectives = if ctx.map == GameMap::SummonersRift {
        build_rift_timers(&acc, ctx.game_time_sec, ctx.map_terrain)
    } else {
        Vec::new()
    };
    let active_timers = build_active_timers(&acc, ctx);
    ParsedMatchEvents {
        objectives,
        summary: acc.summary,
        game_ended: acc.game_ended,
        active_timers,
        outcome: acc.outcome,
        timeline: acc.timeline,
    }
}

fn apply_event(acc: &mut ObjectiveAccumulator, event: &LiveEvent, ctx: &EventParseContext<'_>) {
    let event_sec = non_negative_f64_to_u32(event.event_time);
    match event.event_name.as_str() {
        "DragonKill" => handle_dragon_kill(acc, event, event_sec, ctx),
        "HordeKill" => {
            push_objective(acc, event, event_sec, ctx, "Larve du Néant");
            acc.summary.voidgrubs_killed = acc.summary.voidgrubs_killed.saturating_add(1);
            acc.summary.last_event = Some(format!(
                "Larve du Néant éliminée ({}/{})",
                acc.summary.voidgrubs_killed.min(VOIDGRUBS_CAMP_SIZE),
                VOIDGRUBS_CAMP_SIZE
            ));
        }
        "HeraldKill" => {
            push_objective(acc, event, event_sec, ctx, "Héraut de la Faille");
            acc.summary.herald_killed = true;
            acc.summary.last_event = Some(String::from("Héraut de la Faille éliminé"));
        }
        "BaronKill" => {
            push_objective(acc, event, event_sec, ctx, "Baron Nashor");
            acc.summary.barons_killed = acc.summary.barons_killed.saturating_add(1);
            acc.last_baron_kill_sec = Some(event_sec);
            acc.baron_buff = kill_record(event_sec, &event.killer_name, ctx);
            acc.summary.last_event = Some(format_objective_kill("Baron Nashor", &event.stolen));
        }
        "ChampionKill" => handle_champion_kill(acc, event, event_sec, ctx),
        "TurretKilled" => handle_turret_killed(acc, event, ctx.players, ctx.ally_team),
        "InhibKilled" => handle_inhib_killed(acc, event, event_sec, ctx),
        "InhibRespawned" => {
            let _ = acc.inhibitors.remove(&event.inhib_respawned);
        }
        "GameEnd" => {
            acc.game_ended = true;
            acc.outcome = match event.result.as_str() {
                "Win" => MatchOutcome::Win,
                "Lose" => MatchOutcome::Loss,
                _ => MatchOutcome::Unknown,
            };
            acc.summary.last_event = Some(String::from("Partie terminée"));
        }
        _ => {}
    }
}

fn handle_dragon_kill(
    acc: &mut ObjectiveAccumulator,
    event: &LiveEvent,
    event_sec: u32,
    ctx: &EventParseContext<'_>,
) {
    let is_elder = event.dragon_type.eq_ignore_ascii_case("Elder");
    acc.last_dragon_kill_sec = Some(event_sec);
    acc.last_dragon_is_elder = is_elder;
    if is_elder {
        acc.elder_buff = kill_record(event_sec, &event.killer_name, ctx);
    }

    if !is_elder && let Some(killer_team) = resolve_player_team(&event.killer_name, ctx.players) {
        if killer_team.eq_ignore_ascii_case(ctx.ally_team) {
            acc.summary.ally_dragons = acc.summary.ally_dragons.saturating_add(1);
        } else {
            acc.summary.enemy_dragons = acc.summary.enemy_dragons.saturating_add(1);
        }
    }

    let soul_claimed = acc.summary.ally_dragons >= 4 || acc.summary.enemy_dragons >= 4;
    if soul_claimed && acc.summary.dragon_soul.is_none() {
        acc.summary.dragon_soul = Some(dragon_label(&event.dragon_type, ctx.map_terrain));
    }

    let label = if is_elder {
        String::from("Dragon ancestral")
    } else {
        dragon_label(&event.dragon_type, ctx.map_terrain)
    };
    acc.summary.last_event = Some(format_objective_kill(&label, &event.stolen));
    push_objective(acc, event, event_sec, ctx, &label);
}

fn push_objective(
    acc: &mut ObjectiveAccumulator,
    event: &LiveEvent,
    event_sec: u32,
    ctx: &EventParseContext<'_>,
    label: &str,
) {
    if let Some(team) = resolve_player_team(&event.killer_name, ctx.players) {
        acc.timeline.push(TimelineEvent {
            sec: event_sec,
            kind: TimelineEventKind::Objective,
            label: String::from(label),
            ally: team.eq_ignore_ascii_case(ctx.ally_team),
        });
    }
}

fn kill_record(at_sec: u32, killer_name: &str, ctx: &EventParseContext<'_>) -> Option<KillRecord> {
    resolve_player_team(killer_name, ctx.players).map(|team| KillRecord {
        at_sec,
        favors_ally: team.eq_ignore_ascii_case(ctx.ally_team),
    })
}

fn handle_inhib_killed(
    acc: &mut ObjectiveAccumulator,
    event: &LiveEvent,
    event_sec: u32,
    ctx: &EventParseContext<'_>,
) {
    acc.summary.last_event = Some(String::from("Inhibiteur détruit"));
    let record = structure_owner_team(&event.inhib_killed)
        .map(|owner| KillRecord {
            at_sec: event_sec,
            favors_ally: !owner.eq_ignore_ascii_case(ctx.ally_team),
        })
        .or_else(|| kill_record(event_sec, &event.killer_name, ctx));
    if let Some(record) = record {
        let _ = acc.inhibitors.insert(event.inhib_killed.clone(), record);
    }
}

fn build_active_timers(
    acc: &ObjectiveAccumulator,
    ctx: &EventParseContext<'_>,
) -> Vec<ActiveTimerSnapshot> {
    let rift = ctx.map == GameMap::SummonersRift;
    let inhibitors = acc.inhibitors.iter().map(|(name, record)| {
        (
            ActiveTimerKind::Inhibitor,
            inhibitor_label(name, rift),
            *record,
            INHIBITOR_RESPAWN_SEC,
        )
    });
    let buffs = [
        (
            ActiveTimerKind::Baron,
            "Baron",
            acc.baron_buff,
            BARON_BUFF_SEC,
        ),
        (
            ActiveTimerKind::Elder,
            "Dragon ancestral",
            acc.elder_buff,
            ELDER_BUFF_SEC,
        ),
    ]
    .into_iter()
    .filter(|_| rift)
    .filter_map(|(kind, label, record, duration)| {
        record.map(|record| (kind, String::from(label), record, duration))
    });
    let mut timers: Vec<ActiveTimerSnapshot> = inhibitors
        .chain(buffs)
        .filter_map(|(kind, label, record, duration)| {
            let seconds_remaining = record
                .at_sec
                .saturating_add(duration)
                .saturating_sub(ctx.game_time_sec);
            (seconds_remaining > 0).then_some(ActiveTimerSnapshot {
                kind,
                label,
                favors_ally: record.favors_ally,
                seconds_remaining,
            })
        })
        .collect();
    timers.sort_by_key(|timer| timer.seconds_remaining);
    timers
}

fn inhibitor_label(name: &str, rift: bool) -> String {
    let lane = name
        .rsplit('_')
        .next()
        .and_then(|suffix| suffix.chars().next());
    match (rift, lane) {
        (true, Some('L')) => String::from("Inhib top"),
        (true, Some('C')) => String::from("Inhib mid"),
        (true, Some('R')) => String::from("Inhib bot"),
        _ => String::from("Inhibiteur"),
    }
}

fn handle_champion_kill(
    acc: &mut ObjectiveAccumulator,
    event: &LiveEvent,
    event_sec: u32,
    ctx: &EventParseContext<'_>,
) {
    let (players, ally_team) = (ctx.players, ctx.ally_team);
    let killer_is_ally = resolve_player_team(&event.killer_name, players)
        .map(|team| team.eq_ignore_ascii_case(ally_team))
        .or_else(|| {
            resolve_player_team(&event.victim_name, players)
                .map(|victim_team| !victim_team.eq_ignore_ascii_case(ally_team))
        });
    if let Some(is_ally) = killer_is_ally {
        let victim = find_player_index_by_name(&event.victim_name, players)
            .and_then(|idx| players.get(idx))
            .map_or_default(|p| p.champion_name.clone());
        acc.timeline.push(TimelineEvent {
            sec: event_sec,
            kind: TimelineEventKind::Kill,
            label: victim,
            ally: is_ally,
        });
        if is_ally {
            acc.summary.ally_kills = acc.summary.ally_kills.saturating_add(1);
        } else {
            acc.summary.enemy_kills = acc.summary.enemy_kills.saturating_add(1);
        }
    }
}

fn handle_turret_killed(
    acc: &mut ObjectiveAccumulator,
    event: &LiveEvent,
    players: &[LivePlayer],
    ally_team: &str,
) {
    let destroyed_by_ally = structure_owner_team(&event.turret_killed)
        .map(|owner| !owner.eq_ignore_ascii_case(ally_team))
        .or_else(|| {
            resolve_player_team(&event.killer_name, players)
                .map(|killer_team| killer_team.eq_ignore_ascii_case(ally_team))
        });

    if let Some(by_ally) = destroyed_by_ally {
        if by_ally {
            acc.summary.ally_turrets_destroyed =
                acc.summary.ally_turrets_destroyed.saturating_add(1);
        } else {
            acc.summary.enemy_turrets_destroyed =
                acc.summary.enemy_turrets_destroyed.saturating_add(1);
        }
    }
    acc.summary.last_event = Some(String::from("Tourelle détruite"));
}

fn build_rift_timers(
    acc: &ObjectiveAccumulator,
    game_time_sec: u32,
    map_terrain: &str,
) -> Vec<ObjectiveTimerSnapshot> {
    let mut timers = Vec::with_capacity(5);
    timers.push(build_dragon_timer(acc, game_time_sec, map_terrain));

    if acc.summary.voidgrubs_killed < VOIDGRUBS_CAMP_SIZE && game_time_sec < VOIDGRUBS_DESPAWN_SEC {
        let remaining = VOIDGRUBS_INITIAL_SPAWN_SEC.saturating_sub(game_time_sec);
        let status = if remaining == 0 && acc.summary.voidgrubs_killed > 0 {
            format!(
                "{}/{} restantes",
                VOIDGRUBS_CAMP_SIZE.saturating_sub(acc.summary.voidgrubs_killed),
                VOIDGRUBS_CAMP_SIZE
            )
        } else {
            timer_status(remaining, false)
        };
        timers.push(ObjectiveTimerSnapshot {
            name: String::from("Larves du Néant"),
            seconds_until_spawn: remaining,
            status,
        });
    }

    if !acc.summary.herald_killed
        && acc.summary.barons_killed == 0
        && game_time_sec < HERALD_DESPAWN_SEC
    {
        let remaining = HERALD_INITIAL_SPAWN_SEC.saturating_sub(game_time_sec);
        timers.push(ObjectiveTimerSnapshot {
            name: String::from("Héraut de la Faille"),
            seconds_until_spawn: remaining,
            status: timer_status(remaining, false),
        });
    }

    let baron_spawn = acc
        .last_baron_kill_sec
        .map_or(BARON_INITIAL_SPAWN_SEC, |t| {
            t.saturating_add(BARON_RESPAWN_SEC)
        });
    let baron_remaining = baron_spawn.saturating_sub(game_time_sec);
    let baron_status = if acc.last_baron_kill_sec.is_none() && baron_remaining > 300 {
        String::from("Verrouillé")
    } else {
        timer_status(baron_remaining, acc.last_baron_kill_sec.is_some())
    };
    timers.push(ObjectiveTimerSnapshot {
        name: String::from("Baron Nashor"),
        seconds_until_spawn: baron_remaining,
        status: baron_status,
    });

    timers
}

fn build_dragon_timer(
    acc: &ObjectiveAccumulator,
    game_time_sec: u32,
    map_terrain: &str,
) -> ObjectiveTimerSnapshot {
    let elder_phase = acc.summary.dragon_soul.is_some() || acc.last_dragon_is_elder;
    let spawn_at = match acc.last_dragon_kill_sec {
        Some(last_kill) if elder_phase => last_kill.saturating_add(ELDER_RESPAWN_SEC),
        Some(last_kill) => last_kill.saturating_add(DRAGON_RESPAWN_SEC),
        None => DRAGON_INITIAL_SPAWN_SEC,
    };
    let remaining = spawn_at.saturating_sub(game_time_sec);
    let name = if elder_phase {
        String::from("Dragon ancestral")
    } else {
        let base = dragon_label("", map_terrain);
        if acc.summary.ally_dragons > 0 || acc.summary.enemy_dragons > 0 {
            format!(
                "{base} ({}-{})",
                acc.summary.ally_dragons, acc.summary.enemy_dragons
            )
        } else {
            base
        }
    };
    let status = if elder_phase && remaining > REMINDER_WINDOW_SEC && !acc.last_dragon_is_elder {
        String::from("Âme obtenue")
    } else {
        timer_status(remaining, acc.last_dragon_kill_sec.is_some())
    };
    ObjectiveTimerSnapshot {
        name,
        seconds_until_spawn: remaining,
        status,
    }
}

fn timer_status(remaining: u32, is_respawn: bool) -> String {
    if remaining == 0 {
        String::from("Disponible")
    } else if remaining <= REMINDER_WINDOW_SEC {
        String::from("Rappel imminent")
    } else if is_respawn {
        String::from("Respawn")
    } else {
        String::from("À venir")
    }
}

fn format_objective_kill(label: &str, stolen: &str) -> String {
    if stolen.eq_ignore_ascii_case("true") {
        format!("{label} volé")
    } else {
        format!("{label} éliminé")
    }
}

fn dragon_label(dragon_type: &str, map_terrain: &str) -> String {
    let source = if dragon_type.trim().is_empty() {
        map_terrain.trim()
    } else {
        dragon_type.trim()
    };
    match source.to_ascii_lowercase().as_str() {
        "fire" | "infernal" => String::from("Dragon infernal"),
        "earth" | "mountain" => String::from("Dragon des montagnes"),
        "water" | "ocean" => String::from("Dragon des océans"),
        "air" | "cloud" => String::from("Dragon des nuages"),
        "hextech" => String::from("Dragon Hextech"),
        "chemtech" => String::from("Dragon techno-chimique"),
        "elder" => String::from("Dragon ancestral"),
        _ => String::from("Dragon"),
    }
}

fn structure_owner_team(structure_name: &str) -> Option<&'static str> {
    if structure_name.contains("_T1_") {
        Some("ORDER")
    } else if structure_name.contains("_T2_") {
        Some("CHAOS")
    } else {
        None
    }
}

fn resolve_player_team<'a>(raw_name: &str, players: &'a [LivePlayer]) -> Option<&'a str> {
    find_player_index_by_name(raw_name, players)
        .and_then(|idx| players.get(idx))
        .map(|p| p.team.as_str())
}

pub(crate) fn find_player_index_by_name(raw_name: &str, players: &[LivePlayer]) -> Option<usize> {
    let needle = raw_name.trim();
    if needle.is_empty() {
        return None;
    }
    if let Some(idx) = players.iter().position(|p| {
        (!p.riot_id.is_empty() && p.riot_id.eq_ignore_ascii_case(needle))
            || (!p.summoner_name.is_empty() && p.summoner_name.eq_ignore_ascii_case(needle))
    }) {
        return Some(idx);
    }
    if needle.contains('#') {
        return None;
    }
    players.iter().position(|p| {
        let prefix = p.riot_id.split('#').next().unwrap_or("");
        (!p.riot_id_game_name.is_empty() && p.riot_id_game_name.eq_ignore_ascii_case(needle))
            || (!prefix.is_empty() && prefix.eq_ignore_ascii_case(needle))
    })
}
