use std::fmt;
use std::sync::Arc;

use serde::Deserialize;
use serde_json::json;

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

pub struct OpenAiCompatibleAdvisor {
    http: Arc<dyn JsonHttpClient>,
    api_key: String,
    model: String,
    base_url: String,
}

impl fmt::Debug for OpenAiCompatibleAdvisor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OpenAiCompatibleAdvisor")
            .field("model", &self.model)
            .field("base_url", &self.base_url)
            .field("api_key", &"<redacted>")
            .finish_non_exhaustive()
    }
}

impl OpenAiCompatibleAdvisor {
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
            DEFAULT_OPENAI_MODEL
        } else {
            validate_model_segment(model)?
        };
        let resolved_base = validate_provider_base_url(base_url, DEFAULT_OPENAI_BASE_URL)?;
        Ok(Self {
            http,
            api_key: key.to_owned(),
            model: resolved_model.to_owned(),
            base_url: resolved_base,
        })
    }

    fn endpoint(&self) -> String {
        if self.base_url.ends_with("/chat/completions") {
            self.base_url.clone()
        } else {
            format!("{}/chat/completions", self.base_url)
        }
    }

    async fn call_json(
        &self,
        system_prompt: &str,
        user_json: String,
    ) -> Result<String, AdvisorError> {
        let body = json!({
            "model": self.model,
            "temperature": 0.1,
            "max_tokens": 220,
            "response_format": { "type": "json_object" },
            "messages": [
                { "role": "system", "content": system_prompt },
                { "role": "user", "content": user_json }
            ]
        });
        let serialized =
            serde_json::to_string(&body).map_err(|err| AdvisorError::Http(err.to_string()))?;
        let url = self.endpoint();
        let auth = format!("Bearer {}", self.api_key);
        let headers = [("Authorization", auth.as_str())];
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
            return Err(AdvisorError::Http(format!("OpenAI HTTP {}", resp.status)));
        }
        parse_openai_content(&resp.body)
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
            let user_json = compact_match_payload(ctx).to_string();
            let raw = self.call_json(MATCH_SYSTEM_PROMPT, user_json).await?;
            let wire: WireMatchResponse = serde_json::from_str(extract_json_slice(&raw))
                .map_err(|err| AdvisorError::InvalidResponse(err.to_string()))?;
            validate_wire_match(&wire, ctx, AdviceSource::OpenAiCompatible)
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
            let user_json = compact_augment_payload(ctx).to_string();
            let raw = self.call_json(AUGMENT_SYSTEM_PROMPT, user_json).await?;
            let wire: WireAugmentResponse = serde_json::from_str(extract_json_slice(&raw))
                .map_err(|err| AdvisorError::InvalidResponse(err.to_string()))?;
            validate_wire_augments(&wire, ctx, AdviceSource::OpenAiCompatible)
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

#[derive(Deserialize)]
struct OpenAiResponse {
    #[serde(default)]
    choices: Vec<OpenAiChoice>,
}

#[derive(Deserialize)]
struct OpenAiChoice {
    message: Option<OpenAiMessage>,
}

#[derive(Deserialize)]
struct OpenAiMessage {
    content: Option<String>,
}

fn parse_openai_content(raw: &str) -> Result<String, AdvisorError> {
    let parsed: OpenAiResponse =
        serde_json::from_str(raw).map_err(|err| AdvisorError::InvalidResponse(err.to_string()))?;
    parsed
        .choices
        .into_iter()
        .find_map(|choice| {
            choice
                .message?
                .content
                .filter(|text| !text.trim().is_empty())
        })
        .ok_or_else(|| AdvisorError::InvalidResponse(String::from("réponse OpenAI vide")))
}
