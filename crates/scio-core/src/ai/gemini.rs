use std::fmt;
use std::sync::Arc;

use serde::Deserialize;
use serde_json::{Value, json};

use crate::ai::context::{
    LESSON_SYSTEM_PROMPT, compact_augment_payload, compact_match_payload, debrief_payload,
};
use crate::ai::parse::{
    WireAugmentResponse, WireMatchResponse, extract_json_slice, parse_lesson,
    validate_model_segment, validate_provider_base_url, validate_wire_augments,
    validate_wire_match,
};
use crate::ai::types::{
    AdviceSource, AdvisorError, AugmentAdvice, AugmentDecisionContext, DecisionAdvisor,
    MatchAdvice, MatchDecisionContext,
};
use crate::http::{BoxFuture, JsonHttpClient, JsonHttpRequest};
use crate::memory::MatchDebrief;

pub const DEFAULT_GEMINI_BASE_URL: &str = "https://generativelanguage.googleapis.com/v1beta";
pub const DEFAULT_GEMINI_MODEL: &str = "gemini-2.5-flash-lite";

pub struct GeminiFlashLiteAdvisor {
    http: Arc<dyn JsonHttpClient>,
    api_key: String,
    model: String,
    base_url: String,
}

impl fmt::Debug for GeminiFlashLiteAdvisor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("GeminiFlashLiteAdvisor")
            .field("model", &self.model)
            .field("base_url", &self.base_url)
            .field("api_key", &"<redacted>")
            .finish_non_exhaustive()
    }
}

impl GeminiFlashLiteAdvisor {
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
            DEFAULT_GEMINI_MODEL
        } else {
            validate_model_segment(model)?
        };
        if resolved_model.contains('/') {
            return Err(AdvisorError::InvalidResponse(String::from(
                "modèle Gemini invalide",
            )));
        }
        let resolved_base = validate_provider_base_url(base_url, DEFAULT_GEMINI_BASE_URL)?;
        Ok(Self {
            http,
            api_key: key.to_owned(),
            model: resolved_model.to_owned(),
            base_url: resolved_base,
        })
    }

    fn endpoint(&self) -> String {
        format!("{}/models/{}:generateContent", self.base_url, self.model)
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
        let serialized =
            serde_json::to_string(&body).map_err(|err| AdvisorError::Http(err.to_string()))?;
        let url = self.endpoint();
        let headers = [("x-goog-api-key", self.api_key.as_str())];
        let resp = self
            .http
            .post_json(JsonHttpRequest {
                url: &url,
                headers: &headers,
                body: &serialized,
            })
            .await
            .map_err(|err| AdvisorError::Http(err.to_string()))?;
        if !(200..300).contains(&resp.status) {
            return Err(AdvisorError::Http(format!("Gemini HTTP {}", resp.status)));
        }
        parse_gemini_text(&resp.body)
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
            let payload = compact_match_payload(ctx);
            let prompt = format!(
                "Coach LoL FR concis. Choisis uniquement parmi c[].id. Raison <= 5 mots FR.\n{payload}"
            );
            let raw = self
                .call_structured(prompt, match_response_schema())
                .await?;
            let wire: WireMatchResponse = serde_json::from_str(extract_json_slice(&raw))
                .map_err(|err| AdvisorError::InvalidResponse(err.to_string()))?;
            validate_wire_match(&wire, ctx, AdviceSource::GeminiFlashLite)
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
            let payload = compact_augment_payload(ctx);
            let prompt = format!(
                "Coach ARAM Mayhem FR. Note chaque augment 1-10 et choisis augment_1..3 ou reroll si rr>0. Raison <= 5 mots FR.\n{payload}"
            );
            let raw = self
                .call_structured(prompt, augment_response_schema(ctx.rerolls_remaining))
                .await?;
            let wire: WireAugmentResponse = serde_json::from_str(extract_json_slice(&raw))
                .map_err(|err| AdvisorError::InvalidResponse(err.to_string()))?;
            validate_wire_augments(&wire, ctx, AdviceSource::GeminiFlashLite)
        })
    }

    fn summarize_debrief<'a>(
        &'a self,
        debrief: &'a MatchDebrief,
    ) -> BoxFuture<'a, Result<String, AdvisorError>> {
        Box::pin(async move {
            let prompt = format!("{LESSON_SYSTEM_PROMPT}\n{}", debrief_payload(debrief));
            let raw = self
                .call_structured(prompt, lesson_response_schema())
                .await?;
            parse_lesson(&raw)
        })
    }
}

#[derive(Deserialize)]
struct GeminiResponse {
    #[serde(default)]
    candidates: Vec<GeminiCandidate>,
}

#[derive(Deserialize)]
struct GeminiCandidate {
    content: Option<GeminiContent>,
}

#[derive(Deserialize)]
struct GeminiContent {
    #[serde(default)]
    parts: Vec<GeminiPart>,
}

#[derive(Deserialize)]
struct GeminiPart {
    text: Option<String>,
}

fn parse_gemini_text(raw: &str) -> Result<String, AdvisorError> {
    let parsed: GeminiResponse =
        serde_json::from_str(raw).map_err(|err| AdvisorError::InvalidResponse(err.to_string()))?;
    parsed
        .candidates
        .into_iter()
        .find_map(|c| {
            c.content?
                .parts
                .into_iter()
                .find_map(|p| p.text.filter(|t| !t.trim().is_empty()))
        })
        .ok_or_else(|| AdvisorError::InvalidResponse(String::from("réponse Gemini vide")))
}

fn lesson_response_schema() -> Value {
    json!({
        "type": "OBJECT",
        "properties": { "lesson": { "type": "STRING" } },
        "required": ["lesson"]
    })
}

fn match_response_schema() -> Value {
    json!({
        "type": "OBJECT",
        "properties": {
            "best_next_item": { "type": "INTEGER" },
            "confidence": { "type": "NUMBER" },
            "micro_reason": { "type": "STRING" },
            "sitting_component": {
                "type": "STRING",
                "enum": ["none", "anti_heal_800g", "hexdrinker", "seekers", "qss"]
            },
            "component_priority_override": { "type": "INTEGER", "nullable": true },
            "win_condition": {
                "type": "STRING",
                "enum": [
                    "teamfight_5v5",
                    "peel_carry",
                    "pick_catch",
                    "splitpush",
                    "play_for_objectives",
                    "scale_safe"
                ]
            },
            "focus_priority": { "type": "STRING", "nullable": true }
        },
        "required": [
            "best_next_item",
            "confidence",
            "micro_reason",
            "sitting_component",
            "win_condition"
        ]
    })
}

fn augment_response_schema(rerolls_remaining: u8) -> Value {
    let decisions: Vec<&str> = if rerolls_remaining > 0 {
        vec!["augment_1", "augment_2", "augment_3", "reroll"]
    } else {
        vec!["augment_1", "augment_2", "augment_3"]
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
