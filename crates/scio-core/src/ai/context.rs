use serde_json::{Value, json};

use crate::ai::types::{
    AugmentDecisionContext, CandidateComponentPrompt, CandidateItemPrompt, CompactAugmentPrompt,
    CompactEnemyInfo, CompactMatchInfo, CompactMayhemEnemy, CompactPlayerInfo,
    MatchDecisionContext, SittingComponentChoice,
};
use crate::data::types::{NormalizedStats, PatchDatabase, normalize_lookup};
use crate::engine::MatchDecision;
use crate::engine::gold::resolve_ally_team;
use crate::engine::items::SittingComponentKind;
use crate::engine::threat::EnemyThreatProfile;
use crate::memory::MatchDebrief;
use crate::meta::mayhem::MayhemPickAdvice;
use crate::state::{GameMode, InGameState, MayhemAugmentSnapshot, PlayerSnapshot};

pub const LESSON_SYSTEM_PROMPT: &str = concat!(
    "Tu es un coach LoL FR concis. À partir du bilan JSON d'une partie, réponds uniquement ",
    "en JSON strict {\"lesson\": \"...\"} avec une seule phrase actionnable en français ",
    "de 160 caractères maximum pour la prochaine partie."
);

const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

#[must_use]
pub fn build_match_context(
    in_game: &InGameState,
    mode: GameMode,
    decision: &MatchDecision,
    db: &PatchDatabase,
) -> MatchDecisionContext {
    let local = in_game.players.iter().find(|p| p.is_local_player);
    let ally_team = resolve_ally_team(&in_game.players);
    let mode_label = match mode {
        GameMode::Aram => "ARAM",
        GameMode::AramMayhem => "MAYHEM",
        GameMode::RankedSolo | GameMode::RankedFlex | GameMode::NormalDraft => "CLASSIC",
    };
    let next_objective = in_game
        .objectives
        .iter()
        .min_by_key(|obj| obj.seconds_until_spawn)
        .map(|obj| format!("{} ({}s)", obj.name, obj.seconds_until_spawn));

    let enemies = build_compact_enemies(in_game, decision, ally_team);
    let has_early_snowball_enemy = enemies.iter().any(|e| e.kills >= 3);
    let candidate_items = build_candidate_items(decision, db);
    let candidate_components = build_candidate_components(decision);
    let local_sitting_suggestion = map_local_sitting(decision);
    let picked_augments = in_game
        .mayhem
        .as_ref()
        .map_or_default(|m| m.picked_augments.iter().map(|a| a.name.clone()).collect());

    MatchDecisionContext {
        match_info: CompactMatchInfo {
            mode: String::from(mode_label),
            game_time_sec: in_game.game_time_sec,
            team_gold_diff: decision.gold.team_gold_diff,
            ally_dragons: in_game.events_summary.ally_dragons,
            enemy_dragons: in_game.events_summary.enemy_dragons,
            next_objective,
        },
        player: build_compact_player(in_game, local, decision, picked_augments),
        enemies,
        candidate_items,
        candidate_components,
        local_sitting_suggestion,
        local_primary_threat: decision
            .threat
            .primary_threat
            .as_ref()
            .map(|t| t.champion.clone()),
        at_fountain: in_game.at_fountain,
        is_dead: in_game.is_dead,
        has_early_snowball_enemy,
    }
}

fn build_compact_player(
    in_game: &InGameState,
    local: Option<&PlayerSnapshot>,
    decision: &MatchDecision,
    picked_augments: Vec<String>,
) -> CompactPlayerInfo {
    let mut item_ids: Vec<u32> = local.map_or_default(|p| p.items.iter().map(|it| it.id).collect());
    item_ids.sort_unstable();
    let items: Vec<String> =
        local.map_or_default(|p| p.items.iter().map(|it| it.name.clone()).collect());
    CompactPlayerInfo {
        champion: in_game.active_champion.clone(),
        role: local.map_or_else(String::new, |p| p.role.clone()),
        level: local.map_or(1, |p| p.level),
        item_ids,
        items,
        current_gold: in_game.current_gold,
        free_slots: in_game.free_item_slots,
        target_slot: decision.itemization.target_slot,
        picked_augments,
    }
}

fn build_compact_enemies(
    in_game: &InGameState,
    decision: &MatchDecision,
    ally_team: &str,
) -> Vec<CompactEnemyInfo> {
    decision
        .threat
        .enemies
        .iter()
        .take(5)
        .map(|summary| {
            let items = in_game
                .players
                .iter()
                .find(|p| {
                    !p.team.eq_ignore_ascii_case(ally_team)
                        && p.champion.eq_ignore_ascii_case(&summary.champion)
                })
                .map_or_default(|p| {
                    p.items
                        .iter()
                        .take(5)
                        .map(|it| it.name.clone())
                        .collect::<Vec<_>>()
                });
            CompactEnemyInfo {
                champion: summary.champion.clone(),
                level: summary.level,
                kills: summary.kills,
                deaths: summary.deaths,
                assists: summary.assists,
                equipped_gold: summary.equipped_gold,
                threat_score: summary.threat_score,
                items,
                tags: summary.tags.clone(),
            }
        })
        .collect()
}

fn build_candidate_items(decision: &MatchDecision, db: &PatchDatabase) -> Vec<CandidateItemPrompt> {
    decision
        .itemization
        .recommended_items
        .iter()
        .take(5)
        .map(|rec| {
            let entry = db.item(rec.item_id);
            let stats = entry.map_or_else(String::new, |e| compact_stats(&e.stats));
            let passive = entry.map_or_else(String::new, |e| trim_chars(&e.passive_summary, 72));
            CandidateItemPrompt {
                item_id: rec.item_id,
                name: rec.name.clone(),
                remaining_cost: rec.remaining_cost,
                slot_wr: rec.slot_win_rate,
                stats,
                passive,
                local_score: rec.score,
            }
        })
        .collect()
}

fn build_candidate_components(decision: &MatchDecision) -> Vec<CandidateComponentPrompt> {
    decision.component_order.as_ref().map_or_default(|plan| {
        plan.steps
            .iter()
            .take(4)
            .map(|step| CandidateComponentPrompt {
                item_id: step.item_id,
                name: step.name.clone(),
                remaining_cost: step.remaining_cost,
                local_score: step.score,
            })
            .collect()
    })
}

fn map_local_sitting(decision: &MatchDecision) -> SittingComponentChoice {
    let Some(top) = decision
        .itemization
        .sitting_components
        .first()
        .filter(|s| s.priority >= 0.65)
    else {
        return SittingComponentChoice::None;
    };
    match top.kind {
        SittingComponentKind::AntiHeal => SittingComponentChoice::AntiHeal800g,
        SittingComponentKind::Hexdrinker => SittingComponentChoice::Hexdrinker,
        SittingComponentKind::SeekersArmguard => SittingComponentChoice::Seekers,
        SittingComponentKind::QuicksilverSash => SittingComponentChoice::Qss,
        SittingComponentKind::EarlyMana => SittingComponentChoice::None,
    }
}

#[must_use]
pub fn build_augment_context(
    in_game: Option<&InGameState>,
    offered: &[MayhemAugmentSnapshot],
    picked: &[MayhemAugmentSnapshot],
    rerolls_remaining: u8,
    extras: (
        &MayhemPickAdvice,
        Option<&EnemyThreatProfile>,
        &PatchDatabase,
    ),
) -> AugmentDecisionContext {
    let (local_advice, threat, db) = extras;
    let local = in_game.and_then(|ig| ig.players.iter().find(|p| p.is_local_player));
    let champion = in_game.map_or_else(|| String::from("Jinx"), |ig| ig.active_champion.clone());
    let items = local.map_or_default(|p| p.items.iter().map(|it| it.name.clone()).collect());
    let enemies = threat.map_or_default(|th| {
        th.enemies
            .iter()
            .take(5)
            .map(|e| CompactMayhemEnemy {
                champion: e.champion.clone(),
                tags: e.tags.clone(),
            })
            .collect()
    });
    let picked_prompts = picked
        .iter()
        .map(|aug| resolve_augment_prompt(aug, db, 0.0, ""))
        .collect();
    let candidate_augments = offered
        .iter()
        .enumerate()
        .map(|(idx, aug)| {
            let eval = local_advice.evaluations.get(idx);
            let score = eval.map_or(5.0, |e| e.score);
            let reason = eval.map_or("", |e| e.reason.as_str());
            resolve_augment_prompt(aug, db, score, reason)
        })
        .collect();

    AugmentDecisionContext {
        champion,
        level: local.map_or(1, |p| p.level),
        game_time_sec: in_game.map_or(0, |ig| ig.game_time_sec),
        items,
        picked_augments: picked_prompts,
        enemies,
        candidate_augments,
        rerolls_remaining,
        local_should_reroll: local_advice.should_reroll,
        local_best_index: local_advice.best_index,
    }
}

fn resolve_augment_prompt(
    aug: &MayhemAugmentSnapshot,
    db: &PatchDatabase,
    local_score: f32,
    local_reason: &str,
) -> CompactAugmentPrompt {
    let id_norm = normalize_lookup(&aug.id);
    let name_norm = normalize_lookup(&aug.name);
    let db_desc = db
        .augments
        .values()
        .find(|entry| {
            normalize_lookup(&entry.api_name) == id_norm
                || normalize_lookup(&entry.name) == name_norm
        })
        .map(|entry| entry.description.as_str())
        .filter(|desc| !desc.trim().is_empty());
    let desc = db_desc.unwrap_or(aug.summary.as_str());
    CompactAugmentPrompt {
        id: aug.id.clone(),
        name: aug.name.clone(),
        rarity: aug.tier.clone(),
        description: trim_chars(desc, 96),
        local_score,
        local_reason: String::from(local_reason),
    }
}

#[must_use]
pub fn compact_match_payload(ctx: &MatchDecisionContext) -> Value {
    let enemies: Vec<Value> = ctx
        .enemies
        .iter()
        .map(|e| {
            json!({
                "ch": e.champion,
                "lv": e.level,
                "kda": format!("{}/{}/{}", e.kills, e.deaths, e.assists),
                "g": e.equipped_gold,
                "th": round2(e.threat_score),
                "it": e.items,
                "tg": e.tags,
            })
        })
        .collect();
    let candidates: Vec<Value> = ctx
        .candidate_items
        .iter()
        .map(|c| {
            json!({
                "id": c.item_id,
                "n": c.name,
                "rem": c.remaining_cost,
                "wr": c.slot_wr.map(round3),
                "st": c.stats,
                "ps": c.passive,
            })
        })
        .collect();
    let comps: Vec<Value> = ctx
        .candidate_components
        .iter()
        .map(|c| json!({ "id": c.item_id, "n": c.name, "rem": c.remaining_cost }))
        .collect();
    json!({
        "m": {
            "mode": ctx.match_info.mode,
            "t": ctx.match_info.game_time_sec,
            "gd": ctx.match_info.team_gold_diff,
            "dr": [ctx.match_info.ally_dragons, ctx.match_info.enemy_dragons],
            "obj": ctx.match_info.next_objective,
        },
        "p": {
            "ch": ctx.player.champion,
            "r": ctx.player.role,
            "lv": ctx.player.level,
            "it": ctx.player.items,
            "g": ctx.player.current_gold,
            "sl": ctx.player.free_slots,
            "ts": ctx.player.target_slot,
            "au": ctx.player.picked_augments,
        },
        "e": enemies,
        "c": candidates,
        "cmp": comps,
    })
}

#[must_use]
pub fn compact_augment_payload(ctx: &AugmentDecisionContext) -> Value {
    let picked: Vec<Value> = ctx
        .picked_augments
        .iter()
        .map(|a| json!({ "n": a.name, "d": a.description }))
        .collect();
    let offered: Vec<Value> = ctx
        .candidate_augments
        .iter()
        .enumerate()
        .map(|(idx, a)| {
            json!({
                "k": format!("augment_{}", idx + 1),
                "id": a.id,
                "n": a.name,
                "r": a.rarity,
                "d": a.description,
            })
        })
        .collect();
    let enemies: Vec<Value> = ctx
        .enemies
        .iter()
        .map(|e| json!({ "ch": e.champion, "tg": e.tags }))
        .collect();
    json!({
        "ch": ctx.champion,
        "lv": ctx.level,
        "t": ctx.game_time_sec,
        "it": ctx.items,
        "pk": picked,
        "e": enemies,
        "rr": ctx.rerolls_remaining,
        "augs": offered,
    })
}

#[must_use]
pub fn match_state_hash(ctx: &MatchDecisionContext) -> u64 {
    let mut h = FNV_OFFSET;
    hash_str(&mut h, &ctx.match_info.mode);
    hash_str(&mut h, &ctx.player.champion);
    hash_u64(&mut h, u64::from(ctx.player.current_gold / 200));
    hash_u64(&mut h, u64::from(ctx.player.free_slots));
    hash_str(&mut h, &format!("{:?}", ctx.player.target_slot));
    hash_str(&mut h, ctx.local_sitting_suggestion.wire_key());
    for &id in &ctx.player.item_ids {
        hash_u64(&mut h, u64::from(id));
    }
    for cand in &ctx.candidate_items {
        hash_u64(&mut h, u64::from(cand.item_id));
    }
    for enemy in &ctx.enemies {
        hash_str(&mut h, &enemy.champion);
        hash_u64(&mut h, u64::from(enemy.kills));
        hash_u64(&mut h, u64::from(enemy.deaths));
        hash_u64(&mut h, u64::from(enemy.equipped_gold / 500));
    }
    h
}

#[must_use]
pub fn augment_state_hash(ctx: &AugmentDecisionContext) -> u64 {
    let mut h = FNV_OFFSET;
    hash_str(&mut h, &ctx.champion);
    hash_u64(&mut h, u64::from(ctx.rerolls_remaining));
    for aug in &ctx.picked_augments {
        hash_str(&mut h, &aug.id);
    }
    for aug in &ctx.candidate_augments {
        hash_str(&mut h, &aug.id);
    }
    for item in &ctx.items {
        hash_str(&mut h, item);
    }
    h
}

pub(crate) fn fnv_str_hash(parts: &[&str]) -> u64 {
    let mut h = FNV_OFFSET;
    for part in parts {
        hash_str(&mut h, part);
    }
    h
}

fn hash_u64(state: &mut u64, value: u64) {
    for byte in value.to_le_bytes() {
        *state ^= u64::from(byte);
        *state = state.wrapping_mul(FNV_PRIME);
    }
}

fn hash_str(state: &mut u64, text: &str) {
    for byte in text.as_bytes() {
        *state ^= u64::from(*byte);
        *state = state.wrapping_mul(FNV_PRIME);
    }
    *state ^= 0xff;
    *state = state.wrapping_mul(FNV_PRIME);
}

fn compact_stats(s: &NormalizedStats) -> String {
    let mut parts = Vec::new();
    let flat_fields: [(f32, &str); 10] = [
        (s.ad, "AD"),
        (s.ap, "AP"),
        (s.hp, "HP"),
        (s.armor, "AR"),
        (s.mr, "MR"),
        (s.ability_haste, "AH"),
        (s.lethality, "LET"),
        (s.magic_pen_flat, "MPEN"),
        (s.mana, "MN"),
        (s.move_speed_flat, "MS"),
    ];
    for (val, tag) in flat_fields {
        if val >= 1.0 {
            parts.push(format!("{val:.0}{tag}"));
        }
    }
    let pct_fields: [(f32, &str); 4] = [
        (s.attack_speed, "AS"),
        (s.crit_chance, "CRIT"),
        (s.armor_pen_pct, "APEN"),
        (s.magic_pen_pct, "MPEN"),
    ];
    for (val, tag) in pct_fields {
        if val >= 0.01 {
            let pct = val * 100.0;
            parts.push(format!("{pct:.0}%{tag}"));
        }
    }
    parts.join(" ")
}

fn trim_chars(text: &str, max_chars: usize) -> String {
    let compact: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut out: String = compact.chars().take(max_chars).collect();
    if compact.chars().count() > max_chars {
        out.push('…');
    }
    out
}

fn round2(val: f32) -> f32 {
    (val * 100.0).round() / 100.0
}

fn round3(val: f32) -> f32 {
    (val * 1000.0).round() / 1000.0
}

#[must_use]
pub fn debrief_payload(debrief: &MatchDebrief) -> Value {
    let record = &debrief.record;
    json!({
        "champion": record.champion,
        "opponent": record.opponent,
        "role": record.role,
        "outcome": serde_json::to_value(record.outcome).unwrap_or(Value::Null),
        "durationSec": record.duration_sec,
        "kda": [record.kills, record.deaths, record.assists],
        "cs": record.creep_score,
        "findings": debrief.findings.iter().map(|f| f.text.as_str()).collect::<Vec<_>>(),
        "marks": debrief.marks.iter().map(|m| json!({
            "sec": m.sec,
            "label": m.label,
            "ally": m.ally,
        })).collect::<Vec<_>>(),
        "goldDiffs": record.timeline.gold.iter().map(|g| json!([g.sec, g.diff])).collect::<Vec<_>>(),
    })
}
