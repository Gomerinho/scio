use serde::{Deserialize, Deserializer};
use serde_json::Value;

use crate::ai::types::{
    AI_CONFIDENCE_THRESHOLD, AdviceSource, AdvisorError, AugmentAdvice, AugmentDecisionChoice,
    AugmentDecisionContext, AugmentScoreAdvice, MatchAdvice, MatchDecisionContext,
    SittingComponentChoice, WinCondition,
};
use crate::memory::MatchDebrief;

#[derive(Debug, Deserialize)]
pub(crate) struct WireMatchResponse {
    #[serde(deserialize_with = "deserialize_u32_flexible")]
    pub(crate) best_next_item: u32,
    pub(crate) confidence: f32,
    #[serde(default)]
    pub(crate) micro_reason: String,
    #[serde(default)]
    pub(crate) sitting_component: String,
    #[serde(default, deserialize_with = "deserialize_opt_u32_flexible")]
    pub(crate) component_priority_override: Option<u32>,
    #[serde(default)]
    pub(crate) win_condition: String,
    #[serde(default)]
    pub(crate) focus_priority: Option<String>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct WireAugmentScore {
    pub(crate) augment_id: String,
    pub(crate) score: f32,
    #[serde(default)]
    pub(crate) micro_reason: String,
}

#[derive(Debug, Deserialize)]
pub(crate) struct WireAugmentResponse {
    pub(crate) augment_decision: String,
    #[serde(default = "default_confidence")]
    pub(crate) confidence: f32,
    #[serde(default)]
    pub(crate) micro_reason: String,
    #[serde(default)]
    pub(crate) augment_scores: Vec<WireAugmentScore>,
}

const fn default_confidence() -> f32 {
    0.75
}

fn deserialize_u32_flexible<'de, D: Deserializer<'de>>(deserializer: D) -> Result<u32, D::Error> {
    let value = Value::deserialize(deserializer)?;
    match value {
        Value::Number(num) => num
            .as_u64()
            .and_then(|v| u32::try_from(v).ok())
            .ok_or_else(|| serde::de::Error::custom("entier u32 attendu")),
        Value::String(text) => text
            .trim()
            .parse::<u32>()
            .map_err(|_| serde::de::Error::custom("identifiant numérique attendu")),
        _ => Err(serde::de::Error::custom("identifiant d'item invalide")),
    }
}

fn deserialize_opt_u32_flexible<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<u32>, D::Error> {
    let value = Option::<Value>::deserialize(deserializer)?;
    let Some(inner) = value else {
        return Ok(None);
    };
    match inner {
        Value::Number(num) => Ok(num.as_u64().and_then(|v| u32::try_from(v).ok())),
        Value::String(text) => {
            let trimmed = text.trim();
            if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("none") {
                Ok(None)
            } else {
                Ok(trimmed.parse::<u32>().ok())
            }
        }
        _ => Ok(None),
    }
}

pub(crate) fn extract_json_slice(raw: &str) -> &str {
    let trimmed = raw.trim();
    let stripped = trimmed
        .strip_prefix("```json")
        .or_else(|| trimmed.strip_prefix("```"))
        .map_or(trimmed, |rest| rest.trim().trim_end_matches("```").trim());
    if let (Some(start), Some(end)) = (stripped.find('{'), stripped.rfind('}'))
        && start < end
    {
        return &stripped[start..=end];
    }
    stripped
}

pub(crate) fn validate_wire_match(
    wire: &WireMatchResponse,
    ctx: &MatchDecisionContext,
    source: AdviceSource,
) -> Result<MatchAdvice, AdvisorError> {
    let chosen = ctx
        .candidate_items
        .iter()
        .find(|item| item.item_id == wire.best_next_item)
        .ok_or_else(|| {
            AdvisorError::InvalidResponse(format!(
                "item {} hors liste validée",
                wire.best_next_item
            ))
        })?;
    let confidence = normalize_confidence(wire.confidence)?;
    let sitting = parse_sitting_choice(&wire.sitting_component);
    let win_condition = parse_win_condition(&wire.win_condition);
    let comp_override = wire.component_priority_override.and_then(|id| {
        ctx.candidate_components
            .iter()
            .find(|c| c.item_id == id)
            .map(|c| (c.item_id, c.name.clone()))
    });
    let focus_priority = wire
        .focus_priority
        .as_deref()
        .and_then(|name| resolve_enemy_name(name, ctx));
    let local_top_id = ctx.candidate_items.first().map(|c| c.item_id);
    let micro_reason = sanitize_micro_reason(&wire.micro_reason, &chosen.name);

    Ok(MatchAdvice {
        source,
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
        diverges_from_local: local_top_id.is_some_and(|top| top != chosen.item_id),
        meets_confidence_threshold: confidence >= AI_CONFIDENCE_THRESHOLD,
        from_cache: false,
    })
}

pub(crate) fn validate_wire_augments(
    wire: &WireAugmentResponse,
    ctx: &AugmentDecisionContext,
    source: AdviceSource,
) -> Result<AugmentAdvice, AdvisorError> {
    if ctx.candidate_augments.is_empty() {
        return Err(AdvisorError::NoCandidates);
    }
    let confidence = normalize_confidence(wire.confidence)?;
    let scores = align_augment_scores(&wire.augment_scores, ctx)?;
    let parsed_decision =
        parse_augment_decision(&wire.augment_decision, ctx.candidate_augments.len())?;
    let decision = enforce_reroll_legality(parsed_decision, &scores, ctx.rerolls_remaining);
    let micro_reason = sanitize_micro_reason(
        &wire.micro_reason,
        if decision == AugmentDecisionChoice::Reroll {
            "Reroll conseillé"
        } else {
            "Meilleure synergie"
        },
    );

    Ok(AugmentAdvice {
        source,
        decision,
        recommended_index: decision.recommended_index(),
        confidence,
        micro_reason,
        scores,
        from_cache: false,
    })
}

fn align_augment_scores(
    wire_scores: &[WireAugmentScore],
    ctx: &AugmentDecisionContext,
) -> Result<Vec<AugmentScoreAdvice>, AdvisorError> {
    let mut matched_indices: Vec<Option<usize>> = vec![None; ctx.candidate_augments.len()];
    let mut used = vec![false; wire_scores.len()];
    let mut exact_matches = 0_usize;

    for (idx, cand) in ctx.candidate_augments.iter().enumerate() {
        let slot_key = format!("augment_{}", idx + 1);
        if let Some((w_idx, _)) = wire_scores.iter().enumerate().find(|(w_idx, entry)| {
            !used[*w_idx]
                && (entry.augment_id.eq_ignore_ascii_case(&cand.id)
                    || entry.augment_id.eq_ignore_ascii_case(&cand.name)
                    || entry.augment_id.eq_ignore_ascii_case(&slot_key))
        }) {
            used[w_idx] = true;
            matched_indices[idx] = Some(w_idx);
            exact_matches += 1;
        }
    }

    let allow_positional = exact_matches == 0 && wire_scores.len() == ctx.candidate_augments.len();
    let mut out = Vec::with_capacity(ctx.candidate_augments.len());
    for (idx, cand) in ctx.candidate_augments.iter().enumerate() {
        let w_idx = matched_indices[idx]
            .or_else(|| allow_positional.then_some(idx))
            .ok_or_else(|| {
                AdvisorError::InvalidResponse(format!("note manquante pour {}", cand.id))
            })?;
        let entry = &wire_scores[w_idx];
        if !entry.score.is_finite() {
            return Err(AdvisorError::InvalidResponse(String::from(
                "note d'augment non finie",
            )));
        }
        out.push(AugmentScoreAdvice {
            augment_id: cand.id.clone(),
            name: cand.name.clone(),
            score: entry.score.clamp(1.0, 10.0),
            micro_reason: sanitize_micro_reason(&entry.micro_reason, &cand.local_reason),
        });
    }
    Ok(out)
}

pub(crate) fn enforce_reroll_legality(
    decision: AugmentDecisionChoice,
    scores: &[AugmentScoreAdvice],
    rerolls_remaining: u8,
) -> AugmentDecisionChoice {
    if decision == AugmentDecisionChoice::Reroll && rerolls_remaining == 0 {
        let best_idx = scores
            .iter()
            .enumerate()
            .max_by(|(_, a), (_, b)| a.score.total_cmp(&b.score))
            .map_or(0, |(idx, _)| idx);
        return AugmentDecisionChoice::from_index(best_idx);
    }
    decision
}

pub(crate) fn normalize_confidence(raw: f32) -> Result<f32, AdvisorError> {
    if !raw.is_finite() || raw < 0.0 || raw > 100.0 {
        return Err(AdvisorError::InvalidResponse(String::from(
            "confiance IA hors bornes",
        )));
    }
    let normalized = if raw > 1.0 { raw / 100.0 } else { raw };
    Ok(normalized.clamp(0.0, 1.0))
}

pub(crate) fn parse_sitting_choice(raw: &str) -> SittingComponentChoice {
    match raw.trim().to_ascii_lowercase().as_str() {
        "anti_heal_800g" | "antiheal800g" | "anti_heal" => SittingComponentChoice::AntiHeal800g,
        "hexdrinker" => SittingComponentChoice::Hexdrinker,
        "seekers" | "seekers_armguard" => SittingComponentChoice::Seekers,
        "qss" | "quicksilver_sash" => SittingComponentChoice::Qss,
        _ => SittingComponentChoice::None,
    }
}

pub(crate) fn parse_win_condition(raw: &str) -> WinCondition {
    match raw.trim().to_ascii_lowercase().as_str() {
        "peel_carry" | "peelcarry" => WinCondition::PeelCarry,
        "pick_catch" | "pickcatch" => WinCondition::PickCatch,
        "splitpush" => WinCondition::Splitpush,
        "play_for_objectives" | "playforobjectives" => WinCondition::PlayForObjectives,
        "scale_safe" | "scalesafe" => WinCondition::ScaleSafe,
        _ => WinCondition::Teamfight5v5,
    }
}

pub(crate) fn parse_augment_decision(
    raw: &str,
    candidate_count: usize,
) -> Result<AugmentDecisionChoice, AdvisorError> {
    let choice = match raw.trim().to_ascii_lowercase().as_str() {
        "augment_1" | "augment1" => AugmentDecisionChoice::Augment1,
        "augment_2" | "augment2" if candidate_count >= 2 => AugmentDecisionChoice::Augment2,
        "augment_3" | "augment3" if candidate_count >= 3 => AugmentDecisionChoice::Augment3,
        "reroll" => AugmentDecisionChoice::Reroll,
        other => {
            return Err(AdvisorError::InvalidResponse(format!(
                "décision augment inconnue : {other}"
            )));
        }
    };
    Ok(choice)
}

pub(crate) fn resolve_enemy_name(raw: &str, ctx: &MatchDecisionContext) -> Option<String> {
    let needle = raw.trim();
    if needle.is_empty() {
        return None;
    }
    ctx.enemies
        .iter()
        .find(|e| e.champion.eq_ignore_ascii_case(needle))
        .map(|e| e.champion.clone())
}

pub(crate) fn sanitize_micro_reason(raw: &str, fallback: &str) -> String {
    let cleaned: Vec<&str> = raw
        .split_whitespace()
        .map(|word| word.trim_matches(|ch: char| ch.is_control()))
        .filter(|word| !word.is_empty())
        .take(5)
        .collect();
    let joined = cleaned.join(" ");
    let source = if joined.is_empty() { fallback } else { &joined };
    let mut out: String = source.chars().take(42).collect();
    if source.chars().count() > 42 {
        out.push('…');
    }
    out
}

pub(crate) fn validate_model_segment(model: &str) -> Result<&str, AdvisorError> {
    let trimmed = model.trim();
    let valid = !trimmed.is_empty()
        && trimmed.len() <= 96
        && trimmed
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b':' | b'/'));
    if !valid || trimmed.contains("..") {
        return Err(AdvisorError::InvalidResponse(String::from(
            "identifiant de modèle IA invalide",
        )));
    }
    Ok(trimmed)
}

pub(crate) fn validate_provider_base_url(
    raw: &str,
    default_url: &str,
) -> Result<String, AdvisorError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(String::from(default_url));
    }
    if trimmed.contains('\\') || trimmed.contains('?') || trimmed.contains('#') {
        return Err(AdvisorError::InvalidResponse(String::from(
            "URL API IA invalide",
        )));
    }
    crate::config::validate_ai_base_url(trimmed)
        .map_err(|err| AdvisorError::InvalidResponse(err.to_string()))?;
    Ok(trimmed.trim_end_matches('/').to_owned())
}

const LESSON_MAX_CHARS: usize = 240;

#[derive(Debug, Deserialize)]
struct WireLessonResponse {
    lesson: String,
}

pub(crate) fn parse_lesson(raw: &str) -> Result<String, AdvisorError> {
    let wire: WireLessonResponse = serde_json::from_str(extract_json_slice(raw))
        .map_err(|err| AdvisorError::InvalidResponse(err.to_string()))?;
    finalize_lesson(&wire.lesson)
}

pub(crate) fn finalize_lesson(text: &str) -> Result<String, AdvisorError> {
    let lesson: String = text.trim().chars().take(LESSON_MAX_CHARS).collect();
    if lesson.is_empty() {
        return Err(AdvisorError::InvalidResponse(String::from("leçon IA vide")));
    }
    Ok(lesson)
}

pub(crate) fn first_finding_lesson(debrief: &MatchDebrief) -> Result<String, AdvisorError> {
    let finding = debrief.findings.first().ok_or(AdvisorError::NoCandidates)?;
    finalize_lesson(&finding.advice)
}

pub(crate) struct RemoteClient {
    http: std::sync::Arc<dyn crate::http::JsonHttpClient>,
    pub(crate) api_key: String,
    pub(crate) model: String,
    pub(crate) base_url: String,
}

impl RemoteClient {
    pub(crate) fn new(
        http: std::sync::Arc<dyn crate::http::JsonHttpClient>,
        api_key: &str,
        model: &str,
        base_url: &str,
        defaults: (&str, &str),
    ) -> Result<Self, AdvisorError> {
        let key = api_key.trim();
        if key.is_empty() {
            return Err(AdvisorError::NotConfigured);
        }
        let resolved_model = if model.trim().is_empty() {
            defaults.0
        } else {
            validate_model_segment(model)?
        };
        let resolved_base = validate_provider_base_url(base_url, defaults.1)?;
        Ok(Self {
            http,
            api_key: key.to_owned(),
            model: resolved_model.to_owned(),
            base_url: resolved_base,
        })
    }

    pub(crate) fn debug_fmt(
        &self,
        name: &str,
        f: &mut std::fmt::Formatter<'_>,
    ) -> std::fmt::Result {
        f.debug_struct(name)
            .field("model", &self.model)
            .field("base_url", &self.base_url)
            .field("api_key", &"<redacted>")
            .finish_non_exhaustive()
    }

    pub(crate) async fn post(
        &self,
        url: &str,
        headers: &[(&str, &str)],
        body: &Value,
        provider: &str,
    ) -> Result<String, AdvisorError> {
        let serialized =
            serde_json::to_string(body).map_err(|err| AdvisorError::Http(err.to_string()))?;
        let resp = self
            .http
            .post_json(crate::http::JsonHttpRequest {
                url,
                headers,
                body: &serialized,
            })
            .await
            .map_err(|err| AdvisorError::Http(err.to_string()))?;
        if !(200..300).contains(&resp.status) {
            return Err(AdvisorError::Http(format!(
                "{provider} HTTP {}",
                resp.status
            )));
        }
        Ok(resp.body)
    }
}

pub(crate) fn parse_match_json(
    raw: &str,
    ctx: &MatchDecisionContext,
    source: AdviceSource,
) -> Result<MatchAdvice, AdvisorError> {
    let wire: WireMatchResponse = serde_json::from_str(extract_json_slice(raw))
        .map_err(|err| AdvisorError::InvalidResponse(err.to_string()))?;
    validate_wire_match(&wire, ctx, source)
}

pub(crate) fn parse_augment_json(
    raw: &str,
    ctx: &AugmentDecisionContext,
    source: AdviceSource,
) -> Result<AugmentAdvice, AdvisorError> {
    let wire: WireAugmentResponse = serde_json::from_str(extract_json_slice(raw))
        .map_err(|err| AdvisorError::InvalidResponse(err.to_string()))?;
    validate_wire_augments(&wire, ctx, source)
}
