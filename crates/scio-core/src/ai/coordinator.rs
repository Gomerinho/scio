use std::collections::BTreeMap;
use std::time::Duration;

use crate::ai::context::{augment_state_hash, fnv_str_hash, match_state_hash};
use crate::ai::local::LocalHeuristicAdvisor;
use crate::ai::types::{
    AdvisorError, AiBudgetStatus, AugmentAdvice, AugmentAdviceEnvelope, AugmentDecisionContext,
    DecisionAdvisor, MatchAdvice, MatchAdviceEnvelope, MatchDecisionContext,
};
use crate::config::{AiConfig, AiProvider};
use crate::meta::types::ItemSlot;

pub const DEFAULT_AI_TIMEOUT: Duration = Duration::from_millis(1_500);
pub const DEFAULT_AUTO_COOLDOWN_SEC: u32 = 150;
pub const MIN_AUTO_BUY_GOLD: u32 = 800;
pub const MAX_AUGMENT_CALLS_PER_GAME: u8 = 8;

#[derive(Debug)]
pub struct AiCoordinator {
    timeout: Duration,
    auto_cooldown_sec: u32,
    session_champion: String,
    last_game_time_sec: u32,
    config_fingerprint: u64,
    match_calls_used: u8,
    augment_calls_used: u8,
    last_auto_call_game_time_sec: Option<u32>,
    cached_match: Option<(u64, MatchAdvice)>,
    cached_augments: BTreeMap<u64, AugmentAdvice>,
}

impl Default for AiCoordinator {
    fn default() -> Self {
        Self::new(DEFAULT_AI_TIMEOUT, DEFAULT_AUTO_COOLDOWN_SEC)
    }
}

impl AiCoordinator {
    #[must_use]
    pub const fn new(timeout: Duration, auto_cooldown_sec: u32) -> Self {
        Self {
            timeout,
            auto_cooldown_sec,
            session_champion: String::new(),
            last_game_time_sec: 0,
            config_fingerprint: 0,
            match_calls_used: 0,
            augment_calls_used: 0,
            last_auto_call_game_time_sec: None,
            cached_match: None,
            cached_augments: BTreeMap::new(),
        }
    }

    pub fn reset(&mut self) {
        self.session_champion.clear();
        self.last_game_time_sec = 0;
        self.match_calls_used = 0;
        self.augment_calls_used = 0;
        self.last_auto_call_game_time_sec = None;
        self.cached_match = None;
        self.cached_augments.clear();
    }

    pub async fn advise_match(
        &mut self,
        ctx: &MatchDecisionContext,
        config: &AiConfig,
        advisor: Option<&dyn DecisionAdvisor>,
        force_manual: bool,
    ) -> Result<MatchAdviceEnvelope, AdvisorError> {
        self.sync_session(
            &ctx.player.champion,
            ctx.match_info.game_time_sec,
            config,
            advisor.is_some(),
        );
        let hash = match_state_hash(ctx);
        if let Some((cached_hash, cached)) = &self.cached_match
            && *cached_hash == hash
        {
            let mut hit = cached.clone();
            hit.from_cache = true;
            return Ok(MatchAdviceEnvelope {
                advice: hit,
                budget: self.budget_status(
                    config,
                    advisor.is_some(),
                    ctx.match_info.game_time_sec,
                    None,
                ),
            });
        }

        let Some(remote) = advisor.filter(|_| config.provider != AiProvider::Off) else {
            let reason = (config.provider != AiProvider::Off)
                .then(|| String::from("Clé API non configurée — fallback local"));
            return self.local_match_envelope(ctx, config, false, reason);
        };

        if let Some(skip_reason) = self.match_gate_reason(ctx, config, force_manual) {
            return self.local_match_envelope(ctx, config, true, Some(skip_reason));
        }

        self.match_calls_used = self.match_calls_used.saturating_add(1);
        match tokio::time::timeout(self.timeout, remote.advise_match(ctx)).await {
            Ok(Ok(advice)) => {
                self.last_auto_call_game_time_sec = Some(ctx.match_info.game_time_sec);
                self.cached_match = Some((hash, advice.clone()));
                Ok(MatchAdviceEnvelope {
                    advice,
                    budget: self.budget_status(config, true, ctx.match_info.game_time_sec, None),
                })
            }
            Ok(Err(err)) => self.local_match_envelope(
                ctx,
                config,
                true,
                Some(format!("Fallback local ({err})")),
            ),
            Err(_) => self.local_match_envelope(
                ctx,
                config,
                true,
                Some(String::from("Timeout IA (1,5 s) — fallback local")),
            ),
        }
    }

    pub async fn advise_augments(
        &mut self,
        ctx: &AugmentDecisionContext,
        config: &AiConfig,
        advisor: Option<&dyn DecisionAdvisor>,
        force_manual: bool,
    ) -> Result<AugmentAdviceEnvelope, AdvisorError> {
        self.sync_session(&ctx.champion, ctx.game_time_sec, config, advisor.is_some());
        let hash = augment_state_hash(ctx);
        if let Some(cached) = self.cached_augments.get(&hash) {
            let mut hit = cached.clone();
            hit.from_cache = true;
            return Ok(AugmentAdviceEnvelope {
                advice: hit,
                budget: self.budget_status(config, advisor.is_some(), ctx.game_time_sec, None),
            });
        }

        let Some(remote) = advisor.filter(|_| config.provider != AiProvider::Off) else {
            let reason = (config.provider != AiProvider::Off)
                .then(|| String::from("Clé API non configurée — fallback local"));
            return self.local_augment_envelope(ctx, config, false, reason);
        };

        if !force_manual && ctx.candidate_augments.len() < 3 {
            return self.local_augment_envelope(
                ctx,
                config,
                true,
                Some(String::from("En attente des 3 augments")),
            );
        }
        if self.augment_calls_used >= MAX_AUGMENT_CALLS_PER_GAME {
            return self.local_augment_envelope(
                ctx,
                config,
                true,
                Some(String::from("Plafond d'appels augments atteint")),
            );
        }

        self.augment_calls_used = self.augment_calls_used.saturating_add(1);
        match tokio::time::timeout(self.timeout, remote.advise_augments(ctx)).await {
            Ok(Ok(advice)) => {
                let _ = self.cached_augments.insert(hash, advice.clone());
                Ok(AugmentAdviceEnvelope {
                    advice,
                    budget: self.budget_status(config, true, ctx.game_time_sec, None),
                })
            }
            Ok(Err(err)) => self.local_augment_envelope(
                ctx,
                config,
                true,
                Some(format!("Fallback local ({err})")),
            ),
            Err(_) => self.local_augment_envelope(
                ctx,
                config,
                true,
                Some(String::from("Timeout IA (1,5 s) — fallback local")),
            ),
        }
    }

    fn sync_session(
        &mut self,
        champion: &str,
        game_time_sec: u32,
        config: &AiConfig,
        configured: bool,
    ) {
        let is_new_game = (!self.session_champion.is_empty()
            && !self.session_champion.eq_ignore_ascii_case(champion))
            || game_time_sec.saturating_add(30) < self.last_game_time_sec;
        if is_new_game {
            self.reset();
        }
        if self.session_champion.is_empty() {
            champion.clone_into(&mut self.session_champion);
        }
        self.last_game_time_sec = game_time_sec;

        let fp = config_fingerprint(config, configured);
        if fp != self.config_fingerprint {
            self.config_fingerprint = fp;
            self.cached_match = None;
            self.cached_augments.clear();
        }
    }

    fn match_gate_reason(
        &self,
        ctx: &MatchDecisionContext,
        config: &AiConfig,
        force_manual: bool,
    ) -> Option<String> {
        if self.match_calls_used >= config.max_calls_per_game {
            return Some(String::from("Budget IA atteint — fallback local"));
        }
        if force_manual {
            return None;
        }
        if ctx.player.target_slot == ItemSlot::Slot1 && !ctx.has_early_snowball_enemy {
            return Some(String::from("Early Slot 1 — Core local"));
        }
        if !(ctx.at_fountain || ctx.is_dead) || ctx.player.current_gold < MIN_AUTO_BUY_GOLD {
            return Some(String::from("Attente back/mort ≥ 800g"));
        }
        let remaining = self.cooldown_remaining(ctx.match_info.game_time_sec);
        if remaining > 0 {
            return Some(format!("Cooldown IA ({remaining}s)"));
        }
        None
    }

    fn cooldown_remaining(&self, game_time_sec: u32) -> u32 {
        self.last_auto_call_game_time_sec.map_or(0, |last| {
            let elapsed = game_time_sec.saturating_sub(last);
            self.auto_cooldown_sec.saturating_sub(elapsed)
        })
    }

    fn budget_status(
        &self,
        config: &AiConfig,
        configured: bool,
        game_time_sec: u32,
        fallback_reason: Option<String>,
    ) -> AiBudgetStatus {
        AiBudgetStatus {
            provider: config.provider,
            configured,
            calls_used: self.match_calls_used,
            max_calls: config.max_calls_per_game,
            augment_calls_used: self.augment_calls_used,
            cooldown_remaining_sec: self.cooldown_remaining(game_time_sec),
            fallback_reason,
        }
    }

    fn local_match_envelope(
        &self,
        ctx: &MatchDecisionContext,
        config: &AiConfig,
        configured: bool,
        reason: Option<String>,
    ) -> Result<MatchAdviceEnvelope, AdvisorError> {
        let advice = LocalHeuristicAdvisor::evaluate_match(ctx)?;
        Ok(MatchAdviceEnvelope {
            advice,
            budget: self.budget_status(config, configured, ctx.match_info.game_time_sec, reason),
        })
    }

    fn local_augment_envelope(
        &self,
        ctx: &AugmentDecisionContext,
        config: &AiConfig,
        configured: bool,
        reason: Option<String>,
    ) -> Result<AugmentAdviceEnvelope, AdvisorError> {
        let advice = LocalHeuristicAdvisor::evaluate_augments(ctx)?;
        Ok(AugmentAdviceEnvelope {
            advice,
            budget: self.budget_status(config, configured, ctx.game_time_sec, reason),
        })
    }
}

fn config_fingerprint(config: &AiConfig, configured: bool) -> u64 {
    let provider_tag = match config.provider {
        AiProvider::Off => "off",
        AiProvider::GeminiFlashLite => "gemini",
        AiProvider::OpenAiCompatible => "openai",
        AiProvider::Jev => "jev",
    };
    let flag = if configured { "1" } else { "0" };
    fnv_str_hash(&[provider_tag, &config.model, &config.base_url, flag])
}
