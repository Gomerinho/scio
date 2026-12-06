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

pub const DEFAULT_OPENAI_BASE_URL: &str = "https://api.groq.com/openai/v1";
pub const DEFAULT_OPENAI_MODEL: &str = "llama-3.3-70b-versatile";

const MATCH_SYSTEM_PROMPT: &str = concat!(
    "Tu es un coach LoL FR concis. Réponds uniquement en JSON strict avec les clés: ",
    "best_next_item (entier pris dans c[].id), confidence (0..1), micro_reason (<=5 mots FR), ",
    "sitting_component (none|anti_heal_800g|hexdrinker|seekers|qss), ",
    "component_priority_override (entier dans cmp[].id ou null), ",
    "win_condition (teamfight_5v5|peel_carry|pick_catch|splitpush|play_for_objectives|scale_safe), ",
    "focus_priority (nom champion dans e[].ch ou null)."
);

const AUGMENT_SYSTEM_PROMPT: &str = concat!(
    "Tu es un coach ARAM Mayhem FR concis. Réponds uniquement en JSON strict avec les clés: ",
    "augment_decision (augment_1|augment_2|augment_3|reroll si rr>0), confidence (0..1), ",
    "micro_reason (<=5 mots FR), augment_scores ([{augment_id,score (1..10),micro_reason}])."
);

pub struct OpenAiCompatibleAdvisor(RemoteClient);

impl fmt::Debug for OpenAiCompatibleAdvisor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.debug_fmt("OpenAiCompatibleAdvisor", f)
    }
}

impl OpenAiCompatibleAdvisor {
    pub fn new(
        http: Arc<dyn JsonHttpClient>,
        api_key: &str,
        model: &str,
        base_url: &str,
    ) -> Result<Self, AdvisorError> {
        Ok(Self(RemoteClient::new(
            http,
            api_key,
            model,
            base_url,
            (DEFAULT_OPENAI_MODEL, DEFAULT_OPENAI_BASE_URL),
        )?))
    }

    async fn call_json(
        &self,
        system_prompt: &str,
        user_json: String,
    ) -> Result<String, AdvisorError> {
        let body = json!({
            "model": self.0.model,
            "temperature": 0.1,
            "max_tokens": 220,
            "response_format": { "type": "json_object" },
            "messages": [
                { "role": "system", "content": system_prompt },
                { "role": "user", "content": user_json }
            ]
        });
        let url = if self.0.base_url.ends_with("/chat/completions") {
            self.0.base_url.clone()
        } else {
            format!("{}/chat/completions", self.0.base_url)
        };
        let auth = format!("Bearer {}", self.0.api_key);
        let raw = self
            .0
            .post(&url, &[("Authorization", auth.as_str())], &body, "OpenAI")
            .await?;
        let parsed: Value = serde_json::from_str(&raw)
            .map_err(|err| AdvisorError::InvalidResponse(err.to_string()))?;
        parsed
            .get("choices")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|c| c.get("message")?.get("content")?.as_str())
            .find(|t| !t.trim().is_empty())
            .map(str::to_owned)
            .ok_or_else(|| AdvisorError::InvalidResponse(String::from("réponse OpenAI vide")))
    }
}

impl DecisionAdvisor for OpenAiCompatibleAdvisor {
    fn source(&self) -> AdviceSource {
        AdviceSource::OpenAiCompatible
    }

    fn advise_match<'a>(
        &'a self,
        ctx: &'a MatchDecisionContext,
    ) -> BoxFuture<'a, Result<MatchAdvice, AdvisorError>> {
        Box::pin(async move {
            if ctx.candidate_items.is_empty() {
                return Err(AdvisorError::NoCandidates);
            }
            let raw = self
                .call_json(MATCH_SYSTEM_PROMPT, compact_match_payload(ctx).to_string())
                .await?;
            parse_match_json(&raw, ctx, AdviceSource::OpenAiCompatible)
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
            let raw = self
                .call_json(
                    AUGMENT_SYSTEM_PROMPT,
                    compact_augment_payload(ctx).to_string(),
                )
                .await?;
            parse_augment_json(&raw, ctx, AdviceSource::OpenAiCompatible)
        })
    }

    fn summarize_debrief<'a>(
        &'a self,
        debrief: &'a MatchDebrief,
    ) -> BoxFuture<'a, Result<String, AdvisorError>> {
        Box::pin(async move {
            let raw = self
                .call_json(LESSON_SYSTEM_PROMPT, debrief_payload(debrief).to_string())
                .await?;
            parse_lesson(&raw)
        })
    }
}
