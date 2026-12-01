use std::collections::BTreeMap;
use std::fmt;
use std::sync::Arc;

use serde::Deserialize;
use serde_json::{Map, Value, json};

use crate::ai::context::{compact_augment_payload, compact_match_payload, debrief_payload};
use crate::ai::parse::{
    enforce_reroll_legality, finalize_lesson, normalize_confidence, parse_augment_decision,
    parse_sitting_choice, parse_win_condition, resolve_enemy_name, validate_model_segment,
    validate_provider_base_url,
};
use crate::ai::types::{
    AI_CONFIDENCE_THRESHOLD, AdviceSource, AdvisorError, AugmentAdvice, AugmentDecisionChoice,
    AugmentDecisionContext, AugmentScoreAdvice, DecisionAdvisor, MatchAdvice, MatchDecisionContext,
    SittingComponentChoice, WinCondition,
};
use crate::http::{BoxFuture, JsonHttpClient, JsonHttpRequest};
use crate::memory::MatchDebrief;

pub const DEFAULT_JEV_BASE_URL: &str = "https://api.typesafe.ai/v1/systemone";
pub const DEFAULT_JEV_MODEL: &str = "jev-1";

pub struct JevAdvisor {
    http: Arc<dyn JsonHttpClient>,
    api_key: String,
    model: String,
    endpoint: String,
}

impl fmt::Debug for JevAdvisor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("JevAdvisor")
            .field("model", &self.model)
            .field("endpoint", &self.endpoint)
            .field("api_key", &"<redacted>")
            .finish_non_exhaustive()
    }
}

impl JevAdvisor {
    pub fn new(
        http: Arc<dyn JsonHttpClient>,
        api_key: &str,
        model: &str,
        base_url: &str,
    ) -> Result<Self, AdvisorError> {
        let key = api_key.trim();
        if key.is_empty() {
            return Err(AdvisorError::NotConfigured);
        }
        let resolved_model = if model.trim().is_empty() {
            DEFAULT_JEV_MODEL
        } else {
            validate_model_segment(model)?
        };
        let endpoint = validate_provider_base_url(base_url, DEFAULT_JEV_BASE_URL)?;
        Ok(Self {
            http,
            api_key: key.to_owned(),
            model: resolved_model.to_owned(),
            endpoint,
        })
    }

    async fn evaluate(
        &self,
        state: Value,
        questions: Map<String, Value>,
    ) -> Result<BTreeMap<String, JevAnswer>, AdvisorError> {
        let body = json!({
            "model": self.model,
            "state": state,
            "questions": questions,
        });
        let serialized =
            serde_json::to_string(&body).map_err(|err| AdvisorError::Http(err.to_string()))?;
        let auth = format!("Bearer {}", self.api_key);
        let headers = [("Authorization", auth.as_str())];
        let resp = self
            .http
            .post_json(JsonHttpRequest {
                url: &self.endpoint,
                headers: &headers,
                body: &serialized,
            })
            .await
            .map_err(|err| AdvisorError::Http(err.to_string()))?;
        if !(200..300).contains(&resp.status) {
            return Err(AdvisorError::Http(format!("Jev HTTP {}", resp.status)));
        }
        parse_jev_answers(&resp.body)
    }
}

impl DecisionAdvisor for JevAdvisor {
    fn source(&self) -> AdviceSource {
        AdviceSource::Jev
    }

    fn advise_match<'a>(
        &'a self,
        ctx: &'a MatchDecisionContext,
    ) -> BoxFuture<'a, Result<MatchAdvice, AdvisorError>> {
        Box::pin(async move {
            if ctx.candidate_items.is_empty() {
                return Err(AdvisorError::NoCandidates);
            }
            let answers = self
                .evaluate(compact_match_payload(ctx), build_match_questions(ctx))
                .await?;
            interpret_jev_match(&answers, ctx)
        })
    }

    fn advise_augments<'a>(
        &'a self,
        ctx: &'a AugmentDecisionContext,
    ) -> BoxFuture<'a, Result<AugmentAdvice, AdvisorError>> {
        Box::pin(async move {
            if ctx.candidate_augments.is_empty() {
                return Err(AdvisorError::NoCandidates);
            }
            let answers = self
                .evaluate(compact_augment_payload(ctx), build_augment_questions(ctx))
                .await?;
            interpret_jev_augments(&answers, ctx)
        })
    }

    fn summarize_debrief<'a>(
        &'a self,
        debrief: &'a MatchDebrief,
    ) -> BoxFuture<'a, Result<String, AdvisorError>> {
        Box::pin(async move {
            if debrief.findings.is_empty() {
                return Err(AdvisorError::NoCandidates);
            }
            let answers = self
                .evaluate(debrief_payload(debrief), build_lesson_questions(debrief))
                .await?;
            interpret_jev_lesson(&answers, debrief)
        })
    }
}

fn build_lesson_questions(debrief: &MatchDebrief) -> Map<String, Value> {
    let criteria: Map<String, Value> = debrief
        .findings
        .iter()
        .enumerate()
        .map(|(idx, finding)| (idx.to_string(), Value::String(finding.text.clone())))
        .collect();
    let mut questions = Map::new();
    let _ = questions.insert(
        String::from("lesson"),
        json!({
            "type": "choice",
            "instructions": "Finding the player should work on first in the next game",
            "criteria": criteria,
        }),
    );
    questions
}

fn interpret_jev_lesson(
    answers: &BTreeMap<String, JevAnswer>,
    debrief: &MatchDebrief,
) -> Result<String, AdvisorError> {
    let key = answers
        .get("lesson")
        .and_then(|answer| answer.choice.as_deref())
        .ok_or_else(|| AdvisorError::InvalidResponse(String::from("choix Jev absent")))?;
    let finding = key
        .trim()
        .parse::<usize>()
        .ok()
        .and_then(|idx| debrief.findings.get(idx))
        .ok_or_else(|| AdvisorError::InvalidResponse(format!("constat Jev invalide : {key}")))?;
    finalize_lesson(&finding.advice)
}

#[derive(Debug, Deserialize)]
struct JevAnswer {
    #[serde(default)]
    choice: Option<String>,
    #[serde(default)]
    score: Option<f32>,
    #[serde(default)]
    confidence: Option<f32>,
    #[serde(default)]
    probabilities: BTreeMap<String, f32>,
}

#[derive(Deserialize)]
struct JevEnvelope {
    results: Option<BTreeMap<String, JevAnswer>>,
    answers: Option<BTreeMap<String, JevAnswer>>,
}

fn parse_jev_answers(raw: &str) -> Result<BTreeMap<String, JevAnswer>, AdvisorError> {
    if let Ok(env) = serde_json::from_str::<JevEnvelope>(raw) {
        if let Some(results) = env.results {
            return Ok(results);
        }
        if let Some(answers) = env.answers {
            return Ok(answers);
        }
    }
    serde_json::from_str::<BTreeMap<String, JevAnswer>>(raw)
        .map_err(|err| AdvisorError::InvalidResponse(err.to_string()))
}

fn build_match_questions(ctx: &MatchDecisionContext) -> Map<String, Value> {
    let mut item_criteria = Map::new();
    for item in &ctx.candidate_items {
        let _ = item_criteria.insert(
            item.item_id.to_string(),
            Value::String(format!(
                "{} ({}g) {}",
                item.name, item.remaining_cost, item.passive
            )),
        );
    }
    let mut questions = Map::new();
    let _ = questions.insert(
        String::from("best_next_item"),
        json!({
            "type": "choice",
            "instructions": "Best next legendary item for this match state",
            "criteria": item_criteria,
        }),
    );
    let _ = questions.insert(
        String::from("sitting_component"),
        json!({
            "type": "choice",
            "instructions": "Urgent defensive or anti-heal sitting component needed now",
            "criteria": {
                "none": "Continue core build directly",
                "anti_heal_800g": "800g Grievous Wounds against heavy healing",
                "hexdrinker": "Hexdrinker against fed AP burst",
                "seekers": "Seeker's Armguard stasis against AD assassin",
                "qss": "Quicksilver Sash against suppression or lethal point-click CC"
            }
        }),
    );
    let _ = questions.insert(
        String::from("win_condition"),
        json!({
            "type": "choice",
            "instructions": "Primary macro win condition",
            "criteria": {
                "teamfight_5v5": "Group for 5v5 teamfights",
                "peel_carry": "Protect backline carries from dive",
                "pick_catch": "Look for picks and skirmishes",
                "splitpush": "Apply side-lane pressure",
                "play_for_objectives": "Set up Dragon/Baron objectives",
                "scale_safe": "Avoid risky fights and scale"
            }
        }),
    );
    insert_optional_match_questions(&mut questions, ctx);
    questions
}

fn insert_optional_match_questions(questions: &mut Map<String, Value>, ctx: &MatchDecisionContext) {
    if ctx.candidate_components.len() >= 2 {
        let mut comp_criteria = Map::new();
        for comp in &ctx.candidate_components {
            let _ = comp_criteria.insert(
                comp.item_id.to_string(),
                Value::String(format!("{} ({}g)", comp.name, comp.remaining_cost)),
            );
        }
        let _ = questions.insert(
            String::from("component_priority_override"),
            json!({
                "type": "choice",
                "instructions": "Highest priority epic component to buy first",
                "criteria": comp_criteria,
            }),
        );
    }
    if !ctx.enemies.is_empty() {
        let mut enemy_criteria = Map::new();
        for enemy in &ctx.enemies {
            let _ = enemy_criteria.insert(
                enemy.champion.clone(),
                Value::String(format!(
                    "{}/{}/{} {}g",
                    enemy.kills, enemy.deaths, enemy.assists, enemy.equipped_gold
                )),
            );
        }
        let _ = questions.insert(
            String::from("focus_priority"),
            json!({
                "type": "choice",
                "instructions": "Enemy champion to prioritize shutting down",
                "criteria": enemy_criteria,
            }),
        );
    }
}

fn build_augment_questions(ctx: &AugmentDecisionContext) -> Map<String, Value> {
    let mut decision_criteria = Map::new();
    let mut questions = Map::new();
    for (idx, aug) in ctx.candidate_augments.iter().enumerate() {
        let key = format!("augment_{}", idx + 1);
        let _ = decision_criteria.insert(
            key,
            Value::String(format!(
                "{} ({}) — {}",
                aug.name, aug.rarity, aug.description
            )),
        );
        let _ = questions.insert(
            format!("score_{}", idx + 1),
            json!({
                "type": "score",
                "instructions": format!("Synergy score of {} for {}", aug.name, ctx.champion),
                "criteria": ["weak", "average", "good", "strong", "broken"],
            }),
        );
    }
    if ctx.rerolls_remaining > 0 {
        let _ = decision_criteria.insert(
            String::from("reroll"),
            Value::String(format!(
                "Reroll weak choices ({} left)",
                ctx.rerolls_remaining
            )),
        );
    }
    let _ = questions.insert(
        String::from("augment_decision"),
        json!({
            "type": "choice",
            "instructions": "Best augment choice or reroll in ARAM Mayhem",
            "criteria": decision_criteria,
        }),
    );
    questions
}

fn extract_jev_best_item<'a>(
    answers: &BTreeMap<String, JevAnswer>,
    ctx: &'a MatchDecisionContext,
) -> Result<(&'a crate::ai::types::CandidateItemPrompt, f32), AdvisorError> {
    let best_ans = answers.get("best_next_item").ok_or_else(|| {
        AdvisorError::InvalidResponse(String::from("question best_next_item absente"))
    })?;
    let chosen_key = best_ans
        .choice
        .as_deref()
        .ok_or_else(|| AdvisorError::InvalidResponse(String::from("choix item Jev absent")))?;
    let chosen_id: u32 = chosen_key.trim().parse().map_err(|_| {
        AdvisorError::InvalidResponse(format!("ID item Jev invalide : {chosen_key}"))
    })?;
    let chosen = ctx
        .candidate_items
        .iter()
        .find(|item| item.item_id == chosen_id)
        .ok_or_else(|| AdvisorError::InvalidResponse(format!("item Jev {chosen_id} hors liste")))?;
    let raw_conf = best_ans
        .probabilities
        .get(chosen_key)
        .copied()
        .or(best_ans.confidence)
        .unwrap_or(0.65);
    Ok((chosen, normalize_confidence(raw_conf)?))
}

fn interpret_jev_match(
    answers: &BTreeMap<String, JevAnswer>,
    ctx: &MatchDecisionContext,
) -> Result<MatchAdvice, AdvisorError> {
    let (chosen, confidence) = extract_jev_best_item(answers, ctx)?;
    let sitting = answers
        .get("sitting_component")
        .and_then(|a| a.choice.as_deref())
        .map_or(SittingComponentChoice::None, parse_sitting_choice);
    let win_condition = answers
        .get("win_condition")
        .and_then(|a| a.choice.as_deref())
        .map_or(WinCondition::Teamfight5v5, parse_win_condition);
    let comp_override = answers
        .get("component_priority_override")
        .and_then(|a| a.choice.as_deref())
        .and_then(|key| key.trim().parse::<u32>().ok())
        .and_then(|id| {
            ctx.candidate_components
                .iter()
                .find(|c| c.item_id == id)
                .map(|c| (c.item_id, c.name.clone()))
        });
    let focus_priority = answers
        .get("focus_priority")
        .and_then(|a| a.choice.as_deref())
        .and_then(|name| resolve_enemy_name(name, ctx));
    let local_top = ctx.candidate_items.first().map(|c| c.item_id);
    let micro_reason = focus_priority.as_ref().map_or_else(
        || String::from(win_condition.label_fr()),
        |target| format!("Focus {target}"),
    );

    Ok(MatchAdvice {
        source: AdviceSource::Jev,
        best_next_item_id: chosen.item_id,
        best_next_item_name: chosen.name.clone(),
        confidence,
        micro_reason,
        sitting_component: sitting,
        component_priority_override: comp_override.as_ref().map(|(id, _)| *id),
        component_priority_name: comp_override.map(|(_, name)| name),
        win_condition,
        win_condition_label: String::from(win_condition.label_fr()),
        focus_priority,
        diverges_from_local: local_top.is_some_and(|top| top != chosen.item_id),
        meets_confidence_threshold: confidence >= AI_CONFIDENCE_THRESHOLD,
        from_cache: false,
    })
}

fn interpret_jev_augments(
    answers: &BTreeMap<String, JevAnswer>,
    ctx: &AugmentDecisionContext,
) -> Result<AugmentAdvice, AdvisorError> {
    let dec_ans = answers.get("augment_decision").ok_or_else(|| {
        AdvisorError::InvalidResponse(String::from("question augment_decision absente"))
    })?;
    let dec_key = dec_ans
        .choice
        .as_deref()
        .ok_or_else(|| AdvisorError::InvalidResponse(String::from("choix augment Jev absent")))?;
    let parsed_decision = parse_augment_decision(dec_key, ctx.candidate_augments.len())?;
    let raw_conf = dec_ans
        .probabilities
        .get(dec_key)
        .copied()
        .or(dec_ans.confidence)
        .unwrap_or(0.68);
    let confidence = normalize_confidence(raw_conf)?;

    let mut scores = Vec::with_capacity(ctx.candidate_augments.len());
    for (idx, aug) in ctx.candidate_augments.iter().enumerate() {
        let score_ans = answers.get(&format!("score_{}", idx + 1));
        let score = score_ans
            .and_then(|a| a.score)
            .map_or(aug.local_score, normalize_jev_rubric_score);
        scores.push(AugmentScoreAdvice {
            augment_id: aug.id.clone(),
            name: aug.name.clone(),
            score: score.clamp(1.0, 10.0),
            micro_reason: aug.local_reason.clone(),
        });
    }
    let decision = enforce_reroll_legality(parsed_decision, &scores, ctx.rerolls_remaining);
    let micro_reason = if decision == AugmentDecisionChoice::Reroll {
        String::from("Probabilité Reroll Jev")
    } else {
        decision
            .recommended_index()
            .and_then(|idx| scores.get(idx))
            .map_or_else(
                || String::from("Probabilité Jev"),
                |top| format!("Jev • {}", top.name),
            )
    };

    Ok(AugmentAdvice {
        source: AdviceSource::Jev,
        decision,
        recommended_index: decision.recommended_index(),
        confidence,
        micro_reason,
        scores,
        from_cache: false,
    })
}

fn normalize_jev_rubric_score(raw: f32) -> f32 {
    if !raw.is_finite() {
        return 5.0;
    }
    if raw <= 1.0 {
        raw.clamp(0.0, 1.0).mul_add(9.0, 1.0)
    } else if raw <= 4.0 {
        (raw / 4.0).clamp(0.0, 1.0).mul_add(9.0, 1.0)
    } else {
        raw.clamp(1.0, 10.0)
    }
}
