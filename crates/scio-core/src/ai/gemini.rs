use std::fmt;
use std::sync::Arc;

use serde_json::{Value, json};

use crate::ai::context::{
    LESSON_SYSTEM_PROMPT, compact_augment_payload, compact_match_payload, debrief_payload,
};
use crate::ai::parse::{RemoteClient, parse_augment_json, parse_lesson, parse_match_json};
use crate::ai::types::{
    AdviceSource, AdvisorError, AugmentAdvice, AugmentDecisionContext, DecisionAdvisor,
    MatchAdvice, MatchDecisionContext,
};
use crate::http::{BoxFuture, JsonHttpClient};
use crate::memory::MatchDebrief;

pub const DEFAULT_GEMINI_BASE_URL: &str = "https://generativelanguage.googleapis.com/v1beta";
pub const DEFAULT_GEMINI_MODEL: &str = "gemini-2.5-flash-lite";

pub struct GeminiFlashLiteAdvisor(RemoteClient);

impl fmt::Debug for GeminiFlashLiteAdvisor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.debug_fmt("GeminiFlashLiteAdvisor", f)
    }
}

impl GeminiFlashLiteAdvisor {
    pub fn new(
        http: Arc<dyn JsonHttpClient>,
        api_key: &str,
        model: &str,
        base_url: &str,
    ) -> Result<Self, AdvisorError> {
        let client = RemoteClient::new(
            http,
            api_key,
            model,
            base_url,
            (DEFAULT_GEMINI_MODEL, DEFAULT_GEMINI_BASE_URL),
        )?;
        if client.model.contains('/') {
            return Err(AdvisorError::InvalidResponse(String::from(
                "modèle Gemini invalide",
            )));
        }
        Ok(Self(client))
    }

    async fn call_structured(&self, prompt: String, schema: Value) -> Result<String, AdvisorError> {
        let body = json!({
            "contents": [{ "role": "user", "parts": [{ "text": prompt }] }],
            "generationConfig": {
                "temperature": 0.1,
                "maxOutputTokens": 220,
                "responseMimeType": "application/json",
                "responseSchema": schema,
                "thinkingConfig": { "thinkingBudget": 0 },
            }
        });
        let url = format!(
            "{}/models/{}:generateContent",
            self.0.base_url, self.0.model
        );
        let raw = self
            .0
            .post(
                &url,
                &[("x-goog-api-key", self.0.api_key.as_str())],
                &body,
                "Gemini",
            )
            .await?;
        let parsed: Value = serde_json::from_str(&raw)
            .map_err(|err| AdvisorError::InvalidResponse(err.to_string()))?;
        parsed
            .get("candidates")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|c| c.get("content")?.get("parts")?.as_array())
            .flatten()
            .filter_map(|p| p.get("text")?.as_str())
            .find(|t| !t.trim().is_empty())
            .map(str::to_owned)
            .ok_or_else(|| AdvisorError::InvalidResponse(String::from("réponse Gemini vide")))
    }
}

impl DecisionAdvisor for GeminiFlashLiteAdvisor {
    fn source(&self) -> AdviceSource {
        AdviceSource::GeminiFlashLite
    }

    fn advise_match<'a>(
        &'a self,
        ctx: &'a MatchDecisionContext,
    ) -> BoxFuture<'a, Result<MatchAdvice, AdvisorError>> {
        Box::pin(async move {
            if ctx.candidate_items.is_empty() {
                return Err(AdvisorError::NoCandidates);
            }
            let prompt = format!(
                "Coach LoL FR concis. Choisis uniquement parmi c[].id. Raison <= 5 mots FR.\n{}",
                compact_match_payload(ctx)
            );
            let raw = self
                .call_structured(prompt, match_response_schema())
                .await?;
            parse_match_json(&raw, ctx, AdviceSource::GeminiFlashLite)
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
            let prompt = format!(
                "Coach ARAM Mayhem FR. Note chaque augment 1-10 et choisis augment_1..3 ou reroll si rr>0. Raison <= 5 mots FR.\n{}",
                compact_augment_payload(ctx)
            );
            let raw = self
                .call_structured(prompt, augment_response_schema(ctx.rerolls_remaining))
                .await?;
            parse_augment_json(&raw, ctx, AdviceSource::GeminiFlashLite)
        })
    }

    fn summarize_debrief<'a>(
        &'a self,
        debrief: &'a MatchDebrief,
    ) -> BoxFuture<'a, Result<String, AdvisorError>> {
        Box::pin(async move {
            let prompt = format!("{LESSON_SYSTEM_PROMPT}\n{}", debrief_payload(debrief));
            let schema = json!({
                "type": "OBJECT",
                "properties": { "lesson": { "type": "STRING" } },
                "required": ["lesson"]
            });
            parse_lesson(&self.call_structured(prompt, schema).await?)
        })
    }
}

fn match_response_schema() -> Value {
    json!({
        "type": "OBJECT",
        "properties": {
            "best_next_item": { "type": "INTEGER" },
            "confidence": { "type": "NUMBER" },
            "micro_reason": { "type": "STRING" },
            "sitting_component": { "type": "STRING", "enum": ["none", "anti_heal_800g", "hexdrinker", "seekers", "qss"] },
            "component_priority_override": { "type": "INTEGER", "nullable": true },
            "win_condition": {
                "type": "STRING",
                "enum": ["teamfight_5v5", "peel_carry", "pick_catch", "splitpush", "play_for_objectives", "scale_safe"]
            },
            "focus_priority": { "type": "STRING", "nullable": true }
        },
        "required": ["best_next_item", "confidence", "micro_reason", "sitting_component", "win_condition"]
    })
}

fn augment_response_schema(rerolls_remaining: u8) -> Value {
    let decisions: &[&str] = if rerolls_remaining > 0 {
        &["augment_1", "augment_2", "augment_3", "reroll"]
    } else {
        &["augment_1", "augment_2", "augment_3"]
    };
    json!({
        "type": "OBJECT",
        "properties": {
            "augment_decision": { "type": "STRING", "enum": decisions },
            "confidence": { "type": "NUMBER" },
            "micro_reason": { "type": "STRING" },
            "augment_scores": {
                "type": "ARRAY",
                "items": {
                    "type": "OBJECT",
                    "properties": {
                        "augment_id": { "type": "STRING" },
                        "score": { "type": "NUMBER" },
                        "micro_reason": { "type": "STRING" }
                    },
                    "required": ["augment_id", "score", "micro_reason"]
                }
            }
        },
        "required": ["augment_decision", "confidence", "micro_reason", "augment_scores"]
    })
}
