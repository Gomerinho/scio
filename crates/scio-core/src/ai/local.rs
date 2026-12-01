use std::time::Duration;

use crate::ai::parse::first_finding_lesson;
use crate::ai::types::{
    AI_CONFIDENCE_THRESHOLD, AdviceSource, AdvisorError, AugmentAdvice, AugmentDecisionChoice,
    AugmentDecisionContext, AugmentScoreAdvice, DecisionAdvisor, MatchAdvice, MatchDecisionContext,
    SittingComponentChoice, WinCondition,
};
use crate::http::BoxFuture;
use crate::memory::MatchDebrief;

#[derive(Debug, Default, Clone, Copy)]
pub struct LocalHeuristicAdvisor;

impl LocalHeuristicAdvisor {
    pub fn evaluate_match(ctx: &MatchDecisionContext) -> Result<MatchAdvice, AdvisorError> {
        let best = ctx
            .candidate_items
            .first()
            .ok_or(AdvisorError::NoCandidates)?;
        let margin = ctx.candidate_items.get(1).map_or(0.25, |second| {
            (best.local_score - second.local_score).max(0.0)
        });
        let confidence = margin.mul_add(1.4, 0.58).clamp(0.55, 0.92);
        let win_condition = infer_win_condition(ctx);
        let micro_reason = ctx.local_primary_threat.as_ref().map_or_else(
            || String::from("Priorité moteur local"),
            |threat| format!("Local • focus {threat}"),
        );

        Ok(MatchAdvice {
            source: AdviceSource::LocalHeuristic,
            best_next_item_id: best.item_id,
            best_next_item_name: best.name.clone(),
            confidence,
            micro_reason,
            sitting_component: ctx.local_sitting_suggestion,
            component_priority_override: None,
            component_priority_name: None,
            win_condition,
            win_condition_label: String::from(win_condition.label_fr()),
            focus_priority: ctx.local_primary_threat.clone(),
            diverges_from_local: false,
            meets_confidence_threshold: confidence >= AI_CONFIDENCE_THRESHOLD,
            from_cache: false,
        })
    }

    pub fn evaluate_augments(ctx: &AugmentDecisionContext) -> Result<AugmentAdvice, AdvisorError> {
        if ctx.candidate_augments.is_empty() {
            return Err(AdvisorError::NoCandidates);
        }
        let decision = if ctx.local_should_reroll && ctx.rerolls_remaining > 0 {
            AugmentDecisionChoice::Reroll
        } else {
            AugmentDecisionChoice::from_index(ctx.local_best_index.unwrap_or(0))
        };
        let scores: Vec<AugmentScoreAdvice> = ctx
            .candidate_augments
            .iter()
            .map(|aug| AugmentScoreAdvice {
                augment_id: aug.id.clone(),
                name: aug.name.clone(),
                score: aug.local_score.clamp(1.0, 10.0),
                micro_reason: aug.local_reason.clone(),
            })
            .collect();
        let top_score = scores.iter().map(|s| s.score).fold(0.0_f32, f32::max);
        let confidence = if decision == AugmentDecisionChoice::Reroll {
            0.70
        } else {
            (top_score / 10.0).clamp(0.55, 0.92)
        };
        let micro_reason = if decision == AugmentDecisionChoice::Reroll {
            String::from("Tirage faible — Reroll local")
        } else {
            decision
                .recommended_index()
                .and_then(|idx| scores.get(idx))
                .map_or_else(
                    || String::from("Choix moteur local"),
                    |best| format!("Synergie {} ({:.1}/10)", best.name, best.score),
                )
        };

        Ok(AugmentAdvice {
            source: AdviceSource::LocalHeuristic,
            decision,
            recommended_index: decision.recommended_index(),
            confidence,
            micro_reason,
            scores,
            from_cache: false,
        })
    }
}

impl DecisionAdvisor for LocalHeuristicAdvisor {
    fn source(&self) -> AdviceSource {
        AdviceSource::LocalHeuristic
    }

    fn advise_match<'a>(
        &'a self,
        ctx: &'a MatchDecisionContext,
    ) -> BoxFuture<'a, Result<MatchAdvice, AdvisorError>> {
        let res = Self::evaluate_match(ctx);
        Box::pin(async move { res })
    }

    fn advise_augments<'a>(
        &'a self,
        ctx: &'a AugmentDecisionContext,
    ) -> BoxFuture<'a, Result<AugmentAdvice, AdvisorError>> {
        let res = Self::evaluate_augments(ctx);
        Box::pin(async move { res })
    }

    fn summarize_debrief<'a>(
        &'a self,
        debrief: &'a MatchDebrief,
    ) -> BoxFuture<'a, Result<String, AdvisorError>> {
        let res = first_finding_lesson(debrief);
        Box::pin(async move { res })
    }
}

#[derive(Debug, Clone)]
pub struct MockAdvisor {
    delay: Duration,
    fail_message: Option<String>,
    prefer_alternative: bool,
}

impl Default for MockAdvisor {
    fn default() -> Self {
        Self {
            delay: Duration::ZERO,
            fail_message: None,
            prefer_alternative: true,
        }
    }
}

impl MockAdvisor {
    #[must_use]
    pub const fn with_delay(mut self, delay: Duration) -> Self {
        self.delay = delay;
        self
    }

    #[must_use]
    pub fn failing(message: &str) -> Self {
        Self {
            delay: Duration::ZERO,
            fail_message: Some(String::from(message)),
            prefer_alternative: false,
        }
    }

    fn build_mock_match(&self, ctx: &MatchDecisionContext) -> Result<MatchAdvice, AdvisorError> {
        let local_top = ctx
            .candidate_items
            .first()
            .ok_or(AdvisorError::NoCandidates)?;
        let picked = if self.prefer_alternative
            && ctx.candidate_items.len() >= 2
            && ctx.match_info.team_gold_diff < -500
        {
            &ctx.candidate_items[1]
        } else {
            local_top
        };
        let diverges = picked.item_id != local_top.item_id;
        let confidence = if diverges { 0.74 } else { 0.81 };
        let win_condition = infer_win_condition(ctx);
        let focus = ctx.local_primary_threat.clone();
        let micro_reason = focus.as_ref().map_or_else(
            || String::from("Tempo teamfight"),
            |champ| {
                let secondary = ctx.enemies.get(1).map(|e| e.champion.as_str());
                secondary.map_or_else(
                    || format!("Contre {champ}"),
                    |sec| format!("{champ} + {sec}"),
                )
            },
        );
        let comp_override = ctx.candidate_components.first();

        Ok(MatchAdvice {
            source: AdviceSource::Mock,
            best_next_item_id: picked.item_id,
            best_next_item_name: picked.name.clone(),
            confidence,
            micro_reason,
            sitting_component: ctx.local_sitting_suggestion,
            component_priority_override: comp_override.map(|c| c.item_id),
            component_priority_name: comp_override.map(|c| c.name.clone()),
            win_condition,
            win_condition_label: String::from(win_condition.label_fr()),
            focus_priority: focus,
            diverges_from_local: diverges,
            meets_confidence_threshold: confidence >= AI_CONFIDENCE_THRESHOLD,
            from_cache: false,
        })
    }

    fn build_mock_augments(ctx: &AugmentDecisionContext) -> Result<AugmentAdvice, AdvisorError> {
        let mut advice = LocalHeuristicAdvisor::evaluate_augments(ctx)?;
        advice.source = AdviceSource::Mock;
        advice.confidence = if advice.decision == AugmentDecisionChoice::Reroll {
            0.76
        } else {
            0.84
        };
        if advice.decision == AugmentDecisionChoice::Reroll {
            advice.micro_reason = String::from("Synergie faible • Reroll");
        } else if let Some(idx) = advice.recommended_index
            && let Some(best) = advice.scores.get(idx)
        {
            advice.micro_reason = format!("Pic {} • {}", ctx.champion, best.name);
        }
        Ok(advice)
    }
}

impl DecisionAdvisor for MockAdvisor {
    fn source(&self) -> AdviceSource {
        AdviceSource::Mock
    }

    fn advise_match<'a>(
        &'a self,
        ctx: &'a MatchDecisionContext,
    ) -> BoxFuture<'a, Result<MatchAdvice, AdvisorError>> {
        let delay = self.delay;
        let fail = self.fail_message.clone();
        Box::pin(async move {
            if !delay.is_zero() {
                tokio::time::sleep(delay).await;
            }
            if let Some(msg) = fail {
                return Err(AdvisorError::Http(msg));
            }
            self.build_mock_match(ctx)
        })
    }

    fn advise_augments<'a>(
        &'a self,
        ctx: &'a AugmentDecisionContext,
    ) -> BoxFuture<'a, Result<AugmentAdvice, AdvisorError>> {
        let delay = self.delay;
        let fail = self.fail_message.clone();
        Box::pin(async move {
            if !delay.is_zero() {
                tokio::time::sleep(delay).await;
            }
            if let Some(msg) = fail {
                return Err(AdvisorError::Http(msg));
            }
            Self::build_mock_augments(ctx)
        })
    }

    fn summarize_debrief<'a>(
        &'a self,
        debrief: &'a MatchDebrief,
    ) -> BoxFuture<'a, Result<String, AdvisorError>> {
        let res = first_finding_lesson(debrief);
        Box::pin(async move { res })
    }
}

fn infer_win_condition(ctx: &MatchDecisionContext) -> WinCondition {
    if ctx.match_info.mode == "CLASSIC"
        && let Some(obj) = &ctx.match_info.next_objective
        && (obj.contains("Dragon") || obj.contains("Baron"))
    {
        return WinCondition::PlayForObjectives;
    }
    if ctx.match_info.team_gold_diff <= -2000 {
        return WinCondition::ScaleSafe;
    }
    let has_burst_dive = ctx.enemies.iter().any(|e| {
        e.tags
            .iter()
            .any(|t| t.contains("Burst") || t.contains("Suppression"))
    });
    if has_burst_dive {
        return WinCondition::PeelCarry;
    }
    if ctx.local_sitting_suggestion != SittingComponentChoice::None {
        return WinCondition::PickCatch;
    }
    WinCondition::Teamfight5v5
}
