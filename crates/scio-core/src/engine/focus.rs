use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::config::OverlayWidget;
use crate::engine::MatchDecision;
use crate::engine::components::PurchaseKind;
use crate::engine::items::SittingComponentKind;
use crate::meta::types::SkillKey;
use crate::state::{ActiveTimerKind, EnemySpike, InGameState};

pub const FOCUS_HOLD_SEC: u32 = 5;
const OBJECTIVE_WINDOW_MAX_SEC: u32 = 60;
const COMBAT_THREAT_MIN_SCORE: f32 = 0.65;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FocusPriority {
    Other = 1,
    ItemThreat = 2,
    SpikeOrBack = 3,
    ObjectiveWindow = 4,
    ImmediateDanger = 5,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FocusCue {
    pub widget: OverlayWidget,
    pub priority: FocusPriority,
    pub text_key: String,
    pub args: BTreeMap<String, String>,
    pub expires_at_sec: u32,
}

#[must_use]
pub fn pick_focus(decision: &MatchDecision, in_game: &InGameState) -> Option<FocusCue> {
    pick_immediate_danger(decision, in_game)
        .or_else(|| pick_objective_window(decision, in_game))
        .or_else(|| pick_spike_or_back(decision, in_game))
        .or_else(|| pick_item_threat(decision, in_game))
        .or_else(|| pick_other(decision, in_game))
}

#[must_use]
pub fn stabilize_focus(
    previous: Option<&FocusCue>,
    candidate: Option<FocusCue>,
    now_sec: u32,
) -> Option<FocusCue> {
    let Some(prev) = previous else {
        return candidate;
    };
    let clock_rewound = now_sec.saturating_add(FOCUS_HOLD_SEC) < prev.expires_at_sec;
    if clock_rewound || now_sec >= prev.expires_at_sec {
        return candidate;
    }
    match candidate {
        Some(next) if next.priority > prev.priority => Some(next),
        Some(next) if next.widget == prev.widget && next.text_key == prev.text_key => {
            Some(FocusCue {
                expires_at_sec: prev.expires_at_sec,
                ..next
            })
        }
        Some(_) | None => Some(prev.clone()),
    }
}

fn build_cue(
    widget: OverlayWidget,
    priority: FocusPriority,
    text_key: &str,
    pairs: &[(&str, String)],
    game_time_sec: u32,
) -> FocusCue {
    let args = pairs
        .iter()
        .map(|(k, v)| ((*k).to_owned(), v.clone()))
        .collect();
    FocusCue {
        widget,
        priority,
        text_key: text_key.to_owned(),
        args,
        expires_at_sec: game_time_sec.saturating_add(FOCUS_HOLD_SEC),
    }
}

fn pick_immediate_danger(decision: &MatchDecision, in_game: &InGameState) -> Option<FocusCue> {
    if let Some(alert) = in_game
        .spike_alerts
        .iter()
        .find(|alert| alert.expires_at_sec > in_game.game_time_sec)
    {
        return Some(match &alert.spike {
            EnemySpike::Level { level } => build_cue(
                OverlayWidget::GoldDiff,
                FocusPriority::ImmediateDanger,
                "focus.enemyLevelSpike",
                &[
                    ("champion", alert.champion.clone()),
                    ("level", level.to_string()),
                ],
                in_game.game_time_sec,
            ),
            EnemySpike::Item { name, .. } => build_cue(
                OverlayWidget::GoldDiff,
                FocusPriority::ImmediateDanger,
                "focus.enemyItemSpike",
                &[("champion", alert.champion.clone()), ("item", name.clone())],
                in_game.game_time_sec,
            ),
        });
    }

    if let Some(buff) = active_epic_buff(in_game, false) {
        return Some(build_cue(
            OverlayWidget::Objectives,
            FocusPriority::ImmediateDanger,
            "focus.enemyBuff",
            &[
                ("label", buff.label.clone()),
                ("seconds", buff.seconds_remaining.to_string()),
            ],
            in_game.game_time_sec,
        ));
    }

    if in_game.in_combat
        && !in_game.is_dead
        && let Some(primary) = decision.threat.primary_threat.as_ref()
        && primary.threat_score >= COMBAT_THREAT_MIN_SCORE
    {
        return Some(build_cue(
            OverlayWidget::GoldDiff,
            FocusPriority::ImmediateDanger,
            "focus.combatThreat",
            &[("champion", primary.champion.clone())],
            in_game.game_time_sec,
        ));
    }

    None
}

fn pick_objective_window(decision: &MatchDecision, in_game: &InGameState) -> Option<FocusCue> {
    if let Some(window) = decision.back_window.as_ref()
        && window.seconds < OBJECTIVE_WINDOW_MAX_SEC
    {
        return Some(build_cue(
            OverlayWidget::Items,
            FocusPriority::ObjectiveWindow,
            "focus.backObjective",
            &[
                ("gold", in_game.current_gold.to_string()),
                ("objective", short_objective(&window.objective)),
                ("seconds", window.seconds.to_string()),
            ],
            in_game.game_time_sec,
        ));
    }

    let next = in_game
        .objectives
        .iter()
        .filter(|obj| {
            obj.seconds_until_spawn > 0 && obj.seconds_until_spawn < OBJECTIVE_WINDOW_MAX_SEC
        })
        .min_by_key(|obj| obj.seconds_until_spawn)?;

    Some(build_cue(
        OverlayWidget::Objectives,
        FocusPriority::ObjectiveWindow,
        "focus.objectiveSoon",
        &[
            ("objective", short_objective(&next.name)),
            ("seconds", next.seconds_until_spawn.to_string()),
        ],
        in_game.game_time_sec,
    ))
}

fn pick_spike_or_back(decision: &MatchDecision, in_game: &InGameState) -> Option<FocusCue> {
    if let Some(window) = decision.back_window.as_ref() {
        return Some(build_cue(
            OverlayWidget::Items,
            FocusPriority::SpikeOrBack,
            "focus.backObjective",
            &[
                ("gold", in_game.current_gold.to_string()),
                ("objective", short_objective(&window.objective)),
                ("seconds", window.seconds.to_string()),
            ],
            in_game.game_time_sec,
        ));
    }

    if !decision.spike_ready || in_game.is_dead {
        return None;
    }

    let basket = decision.back_basket.as_ref()?;
    let item_name = basket
        .items
        .iter()
        .find(|item| item.kind == PurchaseKind::ItemCompletion)
        .or_else(|| basket.items.first())
        .map_or_else(|| basket.target_name.clone(), |item| item.name.clone());
    let key = if in_game.at_fountain {
        "focus.buySpike"
    } else {
        "focus.backSpike"
    };

    Some(build_cue(
        OverlayWidget::Items,
        FocusPriority::SpikeOrBack,
        key,
        &[
            ("item", item_name),
            ("gold", in_game.current_gold.to_string()),
        ],
        in_game.game_time_sec,
    ))
}

fn pick_item_threat(decision: &MatchDecision, in_game: &InGameState) -> Option<FocusCue> {
    for sitting in &decision.itemization.sitting_components {
        let key = match sitting.kind {
            SittingComponentKind::AntiHeal => Some("focus.antiHeal"),
            SittingComponentKind::QuicksilverSash => Some("focus.qssNow"),
            SittingComponentKind::Hexdrinker => Some("focus.hexdrinkerNow"),
            SittingComponentKind::SeekersArmguard => Some("focus.seekersNow"),
            SittingComponentKind::EarlyMana => None,
        };
        if let Some(text_key) = key {
            return Some(build_cue(
                OverlayWidget::Items,
                FocusPriority::ItemThreat,
                text_key,
                &[],
                in_game.game_time_sec,
            ));
        }
    }

    if decision.threat.healing >= 0.50 {
        return Some(build_cue(
            OverlayWidget::Items,
            FocusPriority::ItemThreat,
            "focus.antiHeal",
            &[],
            in_game.game_time_sec,
        ));
    }
    if decision.threat.suppression >= 0.70 {
        return Some(build_cue(
            OverlayWidget::Items,
            FocusPriority::ItemThreat,
            "focus.qssNow",
            &[],
            in_game.game_time_sec,
        ));
    }

    decision.threat.alerts.first().map(|alert| {
        build_cue(
            OverlayWidget::GoldDiff,
            FocusPriority::ItemThreat,
            "focus.threatAlert",
            &[("alert", alert.clone())],
            in_game.game_time_sec,
        )
    })
}

fn pick_other(decision: &MatchDecision, in_game: &InGameState) -> Option<FocusCue> {
    if in_game
        .mayhem
        .as_ref()
        .is_some_and(|m| !m.offered_augments.is_empty())
        && let Some(advice) = decision.mayhem_advice.as_ref()
    {
        if advice.should_reroll {
            return Some(build_cue(
                OverlayWidget::Mayhem,
                FocusPriority::Other,
                "focus.mayhemReroll",
                &[],
                in_game.game_time_sec,
            ));
        }
        if let Some(best) = advice
            .best_index
            .and_then(|idx| advice.evaluations.get(idx))
        {
            return Some(build_cue(
                OverlayWidget::Mayhem,
                FocusPriority::Other,
                "focus.mayhemPick",
                &[("name", best.name.clone())],
                in_game.game_time_sec,
            ));
        }
    }

    if let Some(skill) = decision.skill_up {
        return Some(build_cue(
            OverlayWidget::Items,
            FocusPriority::Other,
            "focus.skillUp",
            &[("skill", skill_label(skill).to_owned())],
            in_game.game_time_sec,
        ));
    }

    active_epic_buff(in_game, true).map(|buff| {
        build_cue(
            OverlayWidget::Objectives,
            FocusPriority::Other,
            "focus.allyBuff",
            &[
                ("label", buff.label.clone()),
                ("seconds", buff.seconds_remaining.to_string()),
            ],
            in_game.game_time_sec,
        )
    })
}

fn active_epic_buff(
    in_game: &InGameState,
    favors_ally: bool,
) -> Option<&crate::state::ActiveTimerSnapshot> {
    in_game
        .active_timers
        .iter()
        .filter(|timer| {
            timer.favors_ally == favors_ally
                && timer.seconds_remaining > 0
                && matches!(timer.kind, ActiveTimerKind::Elder | ActiveTimerKind::Baron)
        })
        .min_by_key(|timer| match timer.kind {
            ActiveTimerKind::Elder => 0_u8,
            ActiveTimerKind::Baron => 1_u8,
            ActiveTimerKind::Inhibitor => 2_u8,
        })
}

fn short_objective(raw: &str) -> String {
    let base = raw.split(" (").next().unwrap_or(raw);
    match base {
        "Baron Nashor" => String::from("Baron"),
        "Héraut de la Faille" => String::from("Héraut"),
        "Larves du Néant" => String::from("Larves"),
        other => other.to_owned(),
    }
}

const fn skill_label(skill: SkillKey) -> &'static str {
    match skill {
        SkillKey::Q => "Q",
        SkillKey::W => "W",
        SkillKey::E => "E",
        SkillKey::R => "R",
    }
}
