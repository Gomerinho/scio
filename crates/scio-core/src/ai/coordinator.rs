use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use crate::ai::context::{augment_state_hash, fnv_str_hash, match_state_hash};
use crate::ai::local::LocalHeuristicAdvisor;
use crate::ai::types::{
    AdviceSource, AdvisorError, AiBudgetStatus, AugmentAdvice, AugmentAdviceEnvelope,
    AugmentDecisionContext, DecisionAdvisor, MatchAdvice, MatchAdviceEnvelope,
    MatchDecisionContext,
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
    failed_augment_hashes: BTreeSet<u64>,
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
            failed_augment_hashes: BTreeSet::new(),
        }
    }

    pub fn reset(&mut self) {
        self.session_champion.clear();
        self.last_game_time_sec = 0;
        self.match_calls_used = 0;
        self.augment_calls_used = 0;
        self.last_auto_call_game_time_sec = None;
        self.invalidate_cache();
    }

    pub fn invalidate_cache(&mut self) {
        self.cached_match = None;
        self.cached_augments.clear();
        self.failed_augment_hashes.clear();
    }

    pub async fn advise_match(
        &mut self,
        ctx: &MatchDecisionContext,
        config: &AiConfig,
        advisor: Option<&dyn DecisionAdvisor>,
        force_manual: bool,
    ) -> Result<MatchAdviceEnvelope, AdvisorError> {
        if ctx.candidate_items.is_empty() {
            return Err(AdvisorError::NoCandidates);
        }
        let active_source = advisor.map(DecisionAdvisor::source);
        self.sync_session(
            &ctx.player.champion,
            ctx.match_info.game_time_sec,
            config,
            active_source,
        );
        let hash = match_state_hash(ctx);
        if let Some((cached_hash, cached)) = &self.cached_match
            && *cached_hash == hash
        {
            return Ok(self.reused_match_envelope(cached, ctx, config, None));
        }

        let Some(remote) = advisor.filter(|_| config.provider != AiProvider::Off) else {
            let reason = (config.provider != AiProvider::Off)
                .then(|| String::from("Clé API non configurée — fallback local"));
            return self.local_match_envelope(ctx, config, false, reason);
        };

        if let Some(skip_reason) = self.match_gate_reason(ctx, config, force_manual) {
            if let Some((_, cached)) = &self.cached_match
                && ctx
                    .candidate_items
                    .iter()
                    .any(|item| item.item_id == cached.best_next_item_id)
            {
                return Ok(self.reused_match_envelope(cached, ctx, config, Some(skip_reason)));
            }
            return self.local_match_envelope(ctx, config, true, Some(skip_reason));
        }

        self.match_calls_used = self.match_calls_used.saturating_add(1);
        self.last_auto_call_game_time_sec = Some(ctx.match_info.game_time_sec);
        match tokio::time::timeout(self.timeout, remote.advise_match(ctx)).await {
            Ok(Ok(advice)) => {
                self.cached_match = Some((hash, advice.clone()));
                Ok(MatchAdviceEnvelope {
                    advice,
                    budget: self.budget_status(config, true, ctx.match_info.game_time_sec, None),
                })
            }
            Ok(Err(err)) => {
                self.local_match_envelope(ctx, config, true, Some(short_error_reason(&err)))
            }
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
        let active_source = advisor.map(DecisionAdvisor::source);
        self.sync_session(&ctx.champion, ctx.game_time_sec, config, active_source);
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

        if let Some(skip_reason) = self.augment_gate_reason(ctx, hash, force_manual) {
            return self.local_augment_envelope(ctx, config, true, Some(skip_reason));
        }

        self.augment_calls_used = self.augment_calls_used.saturating_add(1);
        match tokio::time::timeout(self.timeout, remote.advise_augments(ctx)).await {
            Ok(Ok(advice)) => {
                let _ = self.failed_augment_hashes.remove(&hash);
                let _ = self.cached_augments.insert(hash, advice.clone());
                Ok(AugmentAdviceEnvelope {
                    advice,
                    budget: self.budget_status(config, true, ctx.game_time_sec, None),
                })
            }
            Ok(Err(err)) => {
                let _ = self.failed_augment_hashes.insert(hash);
                self.local_augment_envelope(ctx, config, true, Some(short_error_reason(&err)))
            }
            Err(_) => {
                let _ = self.failed_augment_hashes.insert(hash);
                self.local_augment_envelope(
                    ctx,
                    config,
                    true,
                    Some(String::from("Timeout IA (1,5 s) — fallback local")),
                )
            }
        }
    }

    fn reused_match_envelope(
        &self,
        cached: &MatchAdvice,
        ctx: &MatchDecisionContext,
        config: &AiConfig,
        note: Option<String>,
    ) -> MatchAdviceEnvelope {
        let mut hit = cached.clone();
        hit.from_cache = true;
        hit.diverges_from_local = ctx
            .candidate_items
            .first()
            .is_some_and(|top| top.item_id != hit.best_next_item_id);
        MatchAdviceEnvelope {
            advice: hit,
            budget: self.budget_status(config, true, ctx.match_info.game_time_sec, note),
        }
    }

    fn sync_session(
        &mut self,
        champion: &str,
        game_time_sec: u32,
        config: &AiConfig,
        active_source: Option<AdviceSource>,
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

        let fp = config_fingerprint(config, active_source);
        if fp != self.config_fingerprint {
            self.config_fingerprint = fp;
            self.invalidate_cache();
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

    fn augment_gate_reason(
        &self,
        ctx: &AugmentDecisionContext,
        hash: u64,
        force_manual: bool,
    ) -> Option<String> {
        if self.augment_calls_used >= MAX_AUGMENT_CALLS_PER_GAME {
            return Some(String::from("Plafond d'appels augments atteint"));
        }
        if !force_manual && ctx.candidate_augments.len() < 3 {
            return Some(String::from("En attente des 3 augments"));
        }
        if !force_manual && self.failed_augment_hashes.contains(&hash) {
            return Some(String::from(
                "Fallback local — cliquer Avis IA pour réessayer",
            ));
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

fn short_error_reason(err: &AdvisorError) -> String {
    match err {
        AdvisorError::NotConfigured => String::from("Clé API non configurée — fallback local"),
        AdvisorError::Http(_) => String::from("API IA indisponible — fallback local"),
        AdvisorError::InvalidResponse(_) => String::from("Réponse IA invalide — fallback local"),
        AdvisorError::NoCandidates => String::from("Aucun candidat — fallback local"),
    }
}

fn config_fingerprint(config: &AiConfig, source: Option<AdviceSource>) -> u64 {
    let provider_tag = match config.provider {
        AiProvider::Off => "off",
        AiProvider::GeminiFlashLite => "gemini",
        AiProvider::OpenAiCompatible => "openai",
        AiProvider::Jev => "jev",
    };
    let source_tag = match source {
        None => "none",
        Some(AdviceSource::GeminiFlashLite) => "gemini",
        Some(AdviceSource::OpenAiCompatible) => "openai",
        Some(AdviceSource::Jev) => "jev",
        Some(AdviceSource::LocalHeuristic) => "local",
        Some(AdviceSource::Mock) => "mock",
    };
    fnv_str_hash(&[provider_tag, &config.model, &config.base_url, source_tag])
}
