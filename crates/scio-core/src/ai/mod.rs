pub mod context;
pub mod coordinator;
pub mod gemini;
pub mod jev;
pub mod local;
pub mod openai;
pub mod parse;
pub mod types;

#[cfg(test)]
mod tests;

use std::sync::Arc;

use crate::ai::gemini::GeminiFlashLiteAdvisor;
use crate::ai::jev::JevAdvisor;
use crate::ai::local::MockAdvisor;
use crate::ai::openai::OpenAiCompatibleAdvisor;
use crate::ai::types::{AdvisorError, DecisionAdvisor};
use crate::config::{AiConfig, AiProvider};
use crate::http::JsonHttpClient;

pub fn build_advisor(
    config: &AiConfig,
    api_key: Option<&str>,
    http: Arc<dyn JsonHttpClient>,
    use_mock_when_unconfigured: bool,
) -> Result<Option<Box<dyn DecisionAdvisor>>, AdvisorError> {
    if config.provider == AiProvider::Off {
        return Ok(None);
    }
    let key = api_key.map(str::trim).filter(|k| !k.is_empty());
    let Some(secret) = key else {
        if use_mock_when_unconfigured {
            return Ok(Some(Box::new(MockAdvisor::default())));
        }
        return Ok(None);
    };
    let advisor: Box<dyn DecisionAdvisor> = match config.provider {
        AiProvider::Off => return Ok(None),
        AiProvider::GeminiFlashLite => Box::new(GeminiFlashLiteAdvisor::new(
            http,
            secret,
            &config.model,
            &config.base_url,
        )?),
        AiProvider::OpenAiCompatible => Box::new(OpenAiCompatibleAdvisor::new(
            http,
            secret,
            &config.model,
            &config.base_url,
        )?),
        AiProvider::Jev => Box::new(JevAdvisor::new(
            http,
            secret,
            &config.model,
            &config.base_url,
        )?),
    };
    Ok(Some(advisor))
}
