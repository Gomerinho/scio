use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::ai::context::{
    build_augment_context, build_match_context, compact_augment_payload, compact_match_payload,
};
use crate::ai::coordinator::AiCoordinator;
use crate::ai::gemini::GeminiFlashLiteAdvisor;
use crate::ai::jev::JevAdvisor;
use crate::ai::local::MockAdvisor;
use crate::ai::openai::OpenAiCompatibleAdvisor;
use crate::ai::types::{
    AdviceSource, AdvisorError, AugmentDecisionChoice, DecisionAdvisor, MatchDecisionContext,
    SittingComponentChoice, WinCondition,
};
use crate::config::{AiConfig, AiProvider, EloBracket};
use crate::data::builtin::builtin_fallback_db;
use crate::data::types::GameMap;
use crate::engine::threat::compute_enemy_threat;
use crate::engine::{evaluate_match, meta_query_for_match};
use crate::error::CoreError;
use crate::http::{BoxFuture, JsonHttpClient, JsonHttpRequest, LocalResponse};
use crate::meta::fallback::{NoopLcuRuneProvider, build_fallback_meta};
use crate::meta::mayhem::evaluate_offered_augments;
use crate::meta::types::ItemSlot;
use crate::mock::MockEngine;
use crate::state::{GameMode, MayhemAugmentSnapshot, MockScenarioId};

#[derive(Debug)]
struct RecordedCall {
    url: String,
    headers: Vec<(String, String)>,
    body: String,
}

#[derive(Debug)]
struct StubJsonHttp {
    status: u16,
    response_body: String,
    calls: Mutex<Vec<RecordedCall>>,
}

impl StubJsonHttp {
    fn ok(body: &str) -> Self {
        Self {
            status: 200,
            response_body: String::from(body),
            calls: Mutex::new(Vec::new()),
        }
    }

    fn last_call(&self) -> Result<RecordedCall, AdvisorError> {
        let guard = self
            .calls
            .lock()
            .map_err(|_| AdvisorError::Http(String::from("lock")))?;
        guard
            .last()
            .map(|c| RecordedCall {
                url: c.url.clone(),
                headers: c.headers.clone(),
                body: c.body.clone(),
            })
            .ok_or_else(|| AdvisorError::Http(String::from("aucun appel enregistré")))
    }
}

impl JsonHttpClient for StubJsonHttp {
    fn post_json<'a>(
        &'a self,
        req: JsonHttpRequest<'a>,
    ) -> BoxFuture<'a, Result<LocalResponse, CoreError>> {
        let recorded = RecordedCall {
            url: req.url.to_owned(),
            headers: req
                .headers
                .iter()
                .map(|&(k, v)| (k.to_owned(), v.to_owned()))
                .collect(),
            body: req.body.to_owned(),
        };
        if let Ok(mut guard) = self.calls.lock() {
            guard.push(recorded);
        }
        let status = self.status;
        let body = self.response_body.clone();
        Box::pin(async move { Ok(LocalResponse { status, body }) })
    }
}

#[derive(Debug)]
struct CountingAdvisor {
    inner: MockAdvisor,
    calls: AtomicUsize,
}

impl CountingAdvisor {
    fn new(inner: MockAdvisor) -> Self {
        Self {
            inner,
            calls: AtomicUsize::new(0),
        }
    }

    fn count(&self) -> usize {
        self.calls.load(Ordering::Relaxed)
    }
}

impl DecisionAdvisor for CountingAdvisor {
    fn source(&self) -> AdviceSource {
        self.inner.source()
    }

    fn advise_match<'a>(
        &'a self,
        ctx: &'a MatchDecisionContext,
    ) -> BoxFuture<'a, Result<crate::ai::types::MatchAdvice, AdvisorError>> {
        let _ = self.calls.fetch_add(1, Ordering::Relaxed);
        self.inner.advise_match(ctx)
    }

    fn advise_augments<'a>(
        &'a self,
        ctx: &'a crate::ai::types::AugmentDecisionContext,
    ) -> BoxFuture<'a, Result<crate::ai::types::AugmentAdvice, AdvisorError>> {
        let _ = self.calls.fetch_add(1, Ordering::Relaxed);
        self.inner.advise_augments(ctx)
    }
}

fn sample_rift_context() -> Result<MatchDecisionContext, AdvisorError> {
    let mut mock = MockEngine::default();
    let _ = mock.load_scenario(MockScenarioId::InGameRift);
    let snap = mock.simulate_back(1450);
    let in_game = snap.in_game.as_ref().ok_or(AdvisorError::NoCandidates)?;
    let db = builtin_fallback_db();
    let mode = snap.game_mode.unwrap_or(GameMode::RankedSolo);
    let query = meta_query_for_match(
        in_game,
        mode,
        db.patch.clone(),
        EloBracket::EmeraldPlus,
        &db,
    );
    let meta = build_fallback_meta(&query, Some(&db), &NoopLcuRuneProvider);
    let decision = evaluate_match(in_game, mode, &db, &meta);
    Ok(build_match_context(in_game, mode, &decision, &db))
}

#[test]
fn shared_icon_prompt_keeps_ambiguity_notice_over_first_description() -> Result<(), AdvisorError> {
    let db = builtin_fallback_db();
    let entry = db
        .augments
        .values()
        .next()
        .ok_or(AdvisorError::NoCandidates)?;
    let offered = [MayhemAugmentSnapshot {
        id: entry.api_name.clone(),
        name: format!("{} / Autre", entry.name),
        tier: String::from("Or"),
        summary: String::from("Icône partagée"),
    }];
    let local = evaluate_offered_augments("Jinx", &offered, &[], 0, (None, Some(&db), &[]));
    let ctx = build_augment_context(None, &offered, &[], 0, (&local, None, &db));
    assert_eq!(ctx.candidate_augments[0].description, "Icône partagée");
    Ok(())
}

fn sample_mayhem_context() -> Result<crate::ai::types::AugmentDecisionContext, AdvisorError> {
    let mut mock = MockEngine::default();
    let snap = mock.load_scenario(MockScenarioId::InGameMayhem);
    let in_game = snap.in_game.as_ref().ok_or(AdvisorError::NoCandidates)?;
    let mayhem = in_game.mayhem.as_ref().ok_or(AdvisorError::NoCandidates)?;
    let db = builtin_fallback_db();
    let threat = compute_enemy_threat(in_game, &db, GameMap::HowlingAbyss);
    let local = evaluate_offered_augments(
        &in_game.active_champion,
        &mayhem.offered_augments,
        &mayhem.picked_augments,
        mayhem.rerolls_remaining,
        (Some(&threat), Some(&db), &[]),
    );
    Ok(build_augment_context(
        Some(in_game),
        &mayhem.offered_augments,
        &mayhem.picked_augments,
        mayhem.rerolls_remaining,
        (&local, Some(&threat), &db),
    ))
}

#[test]
fn compact_payloads_stay_within_token_budget_and_ground_candidates() -> Result<(), AdvisorError> {
    let match_ctx = sample_rift_context()?;
    assert!((1..=5).contains(&match_ctx.candidate_items.len()));
    let match_json = compact_match_payload(&match_ctx).to_string();
    assert!(match_json.len() < 3_000);
    assert!(match_json.contains("Syndra"));

    let aug_ctx = sample_mayhem_context()?;
    assert_eq!(aug_ctx.candidate_augments.len(), 3);
    let aug_json = compact_augment_payload(&aug_ctx).to_string();
    assert!(aug_json.len() < 2_200);
    assert!(aug_json.contains("augment_1"));
    Ok(())
}

#[tokio::test]
async fn coordinator_keeps_budget_when_build_has_no_candidate_left() -> Result<(), AdvisorError> {
    let cfg = AiConfig {
        provider: AiProvider::GeminiFlashLite,
        ..AiConfig::default()
    };
    let advisor = CountingAdvisor::new(MockAdvisor::default());
    let mut coord = AiCoordinator::default();
    let mut complete = sample_rift_context()?;
    complete.candidate_items.clear();
    let refused = coord
        .advise_match(&complete, &cfg, Some(&advisor), true)
        .await;
    assert!(matches!(refused, Err(AdvisorError::NoCandidates)));
    assert_eq!(advisor.count(), 0);

    let next = coord
        .advise_match(&sample_rift_context()?, &cfg, Some(&advisor), true)
        .await?;
    assert_eq!(next.budget.calls_used, 1);
    Ok(())
}

#[tokio::test]
async fn coordinator_enforces_gates_dedup_cooldown_and_budget() -> Result<(), AdvisorError> {
    let mut ctx = sample_rift_context()?;
    let cfg = AiConfig {
        provider: AiProvider::GeminiFlashLite,
        max_calls_per_game: 2,
        ..AiConfig::default()
    };
    let advisor = CountingAdvisor::new(MockAdvisor::default());
    let mut coord = AiCoordinator::default();

    ctx.at_fountain = false;
    ctx.is_dead = false;
    let skipped = coord
        .advise_match(&ctx, &cfg, Some(&advisor), false)
        .await?;
    assert_eq!(skipped.advice.source, AdviceSource::LocalHeuristic);
    assert_eq!(advisor.count(), 0);

    ctx.at_fountain = true;
    ctx.player.target_slot = ItemSlot::Slot1;
    ctx.has_early_snowball_enemy = false;
    let early = coord
        .advise_match(&ctx, &cfg, Some(&advisor), false)
        .await?;
    assert_eq!(early.advice.source, AdviceSource::LocalHeuristic);
    assert_eq!(advisor.count(), 0);

    ctx.player.target_slot = ItemSlot::Slot2;
    let first = coord
        .advise_match(&ctx, &cfg, Some(&advisor), false)
        .await?;
    assert_eq!(first.advice.source, AdviceSource::Mock);
    assert_eq!(first.budget.calls_used, 1);
    assert_eq!(advisor.count(), 1);

    let dedup = coord
        .advise_match(&ctx, &cfg, Some(&advisor), false)
        .await?;
    assert!(dedup.advice.from_cache);
    assert_eq!(advisor.count(), 1);

    ctx.player.current_gold = 2200;
    ctx.match_info.game_time_sec += 60;
    let cooling = coord
        .advise_match(&ctx, &cfg, Some(&advisor), false)
        .await?;
    assert_eq!(cooling.advice.source, AdviceSource::Mock);
    assert!(cooling.advice.from_cache);
    assert!(cooling.budget.cooldown_remaining_sec > 0);
    assert_eq!(advisor.count(), 1);

    ctx.match_info.game_time_sec += 120;
    let second = coord
        .advise_match(&ctx, &cfg, Some(&advisor), false)
        .await?;
    assert_eq!(second.advice.source, AdviceSource::Mock);
    assert_eq!(second.budget.calls_used, 2);

    ctx.player.current_gold = 3000;
    let capped = coord.advise_match(&ctx, &cfg, Some(&advisor), true).await?;
    assert_eq!(capped.advice.source, AdviceSource::Mock);
    assert!(capped.advice.from_cache);
    assert_eq!(advisor.count(), 2);

    ctx.match_info.game_time_sec = 60;
    let new_game = coord.advise_match(&ctx, &cfg, Some(&advisor), true).await?;
    assert_eq!(new_game.advice.source, AdviceSource::Mock);
    assert_eq!(new_game.budget.calls_used, 1);
    Ok(())
}

#[tokio::test]
async fn coordinator_prevents_failure_retry_storm_and_busts_cache_on_source_change()
-> Result<(), AdvisorError> {
    let mut ctx = sample_rift_context()?;
    let cfg = AiConfig {
        provider: AiProvider::GeminiFlashLite,
        max_calls_per_game: 6,
        ..AiConfig::default()
    };
    let broken = CountingAdvisor::new(MockAdvisor::failing("503"));
    let mut coord = AiCoordinator::default();

    let first_err = coord.advise_match(&ctx, &cfg, Some(&broken), false).await?;
    assert_eq!(first_err.advice.source, AdviceSource::LocalHeuristic);
    assert_eq!(broken.count(), 1);
    assert_eq!(
        first_err.budget.fallback_reason.as_deref(),
        Some("API IA indisponible — fallback local")
    );

    ctx.player.current_gold += 400;
    ctx.match_info.game_time_sec += 10;
    let blocked = coord.advise_match(&ctx, &cfg, Some(&broken), false).await?;
    assert_eq!(blocked.advice.source, AdviceSource::LocalHeuristic);
    assert_eq!(broken.count(), 1);

    let mock_ok = MockAdvisor::default();
    let cached_mock = coord.advise_match(&ctx, &cfg, Some(&mock_ok), true).await?;
    assert_eq!(cached_mock.advice.source, AdviceSource::Mock);

    let target = ctx.candidate_items[0].item_id;
    let gemini_json = serde_json::json!({
        "candidates": [{ "content": { "parts": [{ "text": format!(
            r#"{{"best_next_item":"{target}","confidence":0.82,"micro_reason":"Syndra burst","sitting_component":"none","component_priority_override":"none","win_condition":"peel_carry"}}"#
        ) }] } }]
    })
    .to_string();
    let gemini =
        GeminiFlashLiteAdvisor::new(Arc::new(StubJsonHttp::ok(&gemini_json)), "AIzaKey", "", "")?;
    let switched = coord.advise_match(&ctx, &cfg, Some(&gemini), true).await?;
    assert_eq!(switched.advice.source, AdviceSource::GeminiFlashLite);
    assert!(!switched.advice.from_cache);
    Ok(())
}

#[tokio::test]
async fn coordinator_gates_dedups_and_blocks_augment_retry_storm() -> Result<(), AdvisorError> {
    let mut aug_ctx = sample_mayhem_context()?;
    let cfg = AiConfig {
        provider: AiProvider::OpenAiCompatible,
        max_calls_per_game: 6,
        ..AiConfig::default()
    };
    let advisor = CountingAdvisor::new(MockAdvisor::default());
    let mut coord = AiCoordinator::default();

    let mut partial = aug_ctx.clone();
    partial.candidate_augments.truncate(2);
    let skipped = coord
        .advise_augments(&partial, &cfg, Some(&advisor), false)
        .await?;
    assert_eq!(skipped.advice.source, AdviceSource::LocalHeuristic);
    assert_eq!(advisor.count(), 0);

    let first = coord
        .advise_augments(&aug_ctx, &cfg, Some(&advisor), false)
        .await?;
    assert_eq!(first.advice.source, AdviceSource::Mock);
    assert_eq!(first.budget.augment_calls_used, 1);

    let cached = coord
        .advise_augments(&aug_ctx, &cfg, Some(&advisor), false)
        .await?;
    assert!(cached.advice.from_cache);
    assert_eq!(advisor.count(), 1);

    let failing = CountingAdvisor::new(MockAdvisor::failing("timeout"));
    aug_ctx.rerolls_remaining = 1;
    let err_once = coord
        .advise_augments(&aug_ctx, &cfg, Some(&failing), false)
        .await?;
    assert_eq!(err_once.advice.source, AdviceSource::LocalHeuristic);
    assert_eq!(failing.count(), 1);
    let err_blocked = coord
        .advise_augments(&aug_ctx, &cfg, Some(&failing), false)
        .await?;
    assert_eq!(err_blocked.advice.source, AdviceSource::LocalHeuristic);
    assert_eq!(failing.count(), 1);
    Ok(())
}

#[tokio::test]
async fn providers_reject_swapped_augment_scores_and_unsafe_base_urls() -> Result<(), AdvisorError>
{
    let aug_ctx = sample_mayhem_context()?;
    let swapped_body = serde_json::json!({
        "choices": [{ "message": { "content": format!(
            r#"{{"augment_decision":"augment_1","confidence":0.8,"micro_reason":"Test","augment_scores":[{{"augment_id":"{}","score":9.0,"micro_reason":"A"}},{{"augment_id":"{}","score":3.0,"micro_reason":"B"}}]}}"#,
            aug_ctx.candidate_augments[2].id, aug_ctx.candidate_augments[0].id
        ) } }]
    })
    .to_string();
    let bad_openai =
        OpenAiCompatibleAdvisor::new(Arc::new(StubJsonHttp::ok(&swapped_body)), "gsk_key", "", "")?;
    assert!(matches!(
        bad_openai.advise_augments(&aug_ctx).await,
        Err(AdvisorError::InvalidResponse(_))
    ));

    assert!(
        OpenAiCompatibleAdvisor::new(
            Arc::new(StubJsonHttp::ok("{}")),
            "gsk_key",
            "",
            "http://api.groq.com/openai/v1",
        )
        .is_err()
    );
    assert!(
        GeminiFlashLiteAdvisor::new(
            Arc::new(StubJsonHttp::ok("{}")),
            "AIzaKey",
            "",
            "https://evil.example/v1?leak=1",
        )
        .is_err()
    );
    Ok(())
}

#[tokio::test]
async fn coordinator_falls_back_instantly_on_timeout_and_provider_error() -> Result<(), AdvisorError>
{
    let ctx = sample_rift_context()?;
    let cfg = AiConfig {
        provider: AiProvider::OpenAiCompatible,
        max_calls_per_game: 6,
        ..AiConfig::default()
    };

    let slow = MockAdvisor::default().with_delay(Duration::from_millis(80));
    let mut fast_timeout = AiCoordinator::new(Duration::from_millis(15), 150);
    let timed_out = fast_timeout
        .advise_match(&ctx, &cfg, Some(&slow), true)
        .await?;
    assert_eq!(timed_out.advice.source, AdviceSource::LocalHeuristic);
    assert!(
        timed_out
            .budget
            .fallback_reason
            .as_deref()
            .is_some_and(|r| r.contains("Timeout"))
    );

    let broken = MockAdvisor::failing("503 unavailable");
    let mut coord = AiCoordinator::default();
    let failed = coord.advise_match(&ctx, &cfg, Some(&broken), true).await?;
    assert_eq!(failed.advice.source, AdviceSource::LocalHeuristic);
    assert_eq!(failed.budget.calls_used, 1);
    Ok(())
}

#[tokio::test]
async fn gemini_adapter_uses_thinking_zero_header_key_and_rejects_hallucinations()
-> Result<(), AdvisorError> {
    let ctx = sample_rift_context()?;
    let target = ctx.candidate_items[1].item_id;
    let raw_json = format!(
        r#"{{"best_next_item":{target},"confidence":0.78,"micro_reason":"Syndra + Vi burst AP","sitting_component":"hexdrinker","component_priority_override":null,"win_condition":"peel_carry","focus_priority":"Syndra"}}"#
    );
    let envelope = serde_json::json!({
        "candidates": [{ "content": { "parts": [{ "text": raw_json }] } }]
    })
    .to_string();
    let stub = Arc::new(StubJsonHttp::ok(&envelope));
    let http: Arc<dyn JsonHttpClient> = Arc::<StubJsonHttp>::clone(&stub);
    let advisor = GeminiFlashLiteAdvisor::new(http, "AIzaSecretKey", "gemini-2.5-flash-lite", "")?;

    let advice = advisor.advise_match(&ctx).await?;
    assert_eq!(advice.source, AdviceSource::GeminiFlashLite);
    assert_eq!(advice.best_next_item_id, target);
    assert!(advice.diverges_from_local);
    assert_eq!(advice.win_condition, WinCondition::PeelCarry);
    assert_eq!(advice.sitting_component, SittingComponentChoice::Hexdrinker);
    assert_eq!(advice.focus_priority.as_deref(), Some("Syndra"));

    let call = stub.last_call()?;
    assert!(!call.url.contains("AIzaSecretKey"));
    assert!(
        call.headers
            .iter()
            .any(|(k, v)| k == "x-goog-api-key" && v == "AIzaSecretKey")
    );
    assert!(call.body.contains(r#""thinkingBudget":0"#));
    assert!(call.body.contains("responseSchema"));

    let hallucinated = serde_json::json!({
        "candidates": [{ "content": { "parts": [{ "text": r#"{"best_next_item":999999,"confidence":0.9,"micro_reason":"Fake","sitting_component":"none","win_condition":"teamfight_5v5"}"# }] } }]
    })
    .to_string();
    let bad_advisor = GeminiFlashLiteAdvisor::new(
        Arc::new(StubJsonHttp::ok(&hallucinated)),
        "AIzaSecretKey",
        "",
        "",
    )?;
    assert!(matches!(
        bad_advisor.advise_match(&ctx).await,
        Err(AdvisorError::InvalidResponse(_))
    ));
    Ok(())
}

#[tokio::test]
async fn openai_adapter_parses_strict_json_and_mayhem_reroll() -> Result<(), AdvisorError> {
    let ctx = sample_mayhem_context()?;
    let payload = format!(
        r#"```json
{{"augment_decision":"reroll","confidence":0.72,"micro_reason":"Tirage moyen carry","augment_scores":[{{"augment_id":"{}","score":6.2,"micro_reason":"Portée correcte"}},{{"augment_id":"{}","score":6.8,"micro_reason":"Synergie AS"}},{{"augment_id":"{}","score":4.1,"micro_reason":"Malus dégâts"}}]}}
```"#,
        ctx.candidate_augments[0].id, ctx.candidate_augments[1].id, ctx.candidate_augments[2].id,
    );
    let body = serde_json::json!({
        "choices": [{ "message": { "content": payload } }]
    })
    .to_string();
    let stub = Arc::new(StubJsonHttp::ok(&body));
    let http: Arc<dyn JsonHttpClient> = Arc::<StubJsonHttp>::clone(&stub);
    let advisor = OpenAiCompatibleAdvisor::new(
        http,
        "gsk_test",
        "llama-3.3-70b-versatile",
        "https://api.groq.com/openai/v1",
    )?;

    let advice = advisor.advise_augments(&ctx).await?;
    assert_eq!(advice.source, AdviceSource::OpenAiCompatible);
    assert_eq!(advice.decision, AugmentDecisionChoice::Reroll);
    assert_eq!(advice.recommended_index, None);
    assert_eq!(advice.scores.len(), 3);

    let call = stub.last_call()?;
    assert_eq!(call.url, "https://api.groq.com/openai/v1/chat/completions");
    assert!(
        call.headers
            .iter()
            .any(|(k, v)| k == "Authorization" && v == "Bearer gsk_test")
    );

    let mut no_reroll = ctx;
    no_reroll.rerolls_remaining = 0;
    let clamped = advisor.advise_augments(&no_reroll).await?;
    assert_eq!(clamped.decision, AugmentDecisionChoice::Augment2);
    assert_eq!(clamped.recommended_index, Some(1));
    Ok(())
}

#[tokio::test]
async fn jev_adapter_evaluates_parallel_choice_and_score_questions() -> Result<(), AdvisorError> {
    let match_ctx = sample_rift_context()?;
    let top_id = match_ctx.candidate_items[0].item_id;
    let match_resp = serde_json::json!({
        "results": {
            "best_next_item": {
                "choice": top_id.to_string(),
                "confidence": 0.81,
                "probabilities": { top_id.to_string(): 0.84 }
            },
            "sitting_component": { "choice": "anti_heal_800g", "confidence": 0.72 },
            "win_condition": { "choice": "play_for_objectives", "confidence": 0.79 },
            "focus_priority": { "choice": "Syndra", "confidence": 0.88 }
        }
    })
    .to_string();
    let match_stub = Arc::new(StubJsonHttp::ok(&match_resp));
    let match_http: Arc<dyn JsonHttpClient> = Arc::<StubJsonHttp>::clone(&match_stub);
    let jev = JevAdvisor::new(match_http, "jv_live_test", "jev-1", "")?;

    let match_advice = jev.advise_match(&match_ctx).await?;
    assert_eq!(match_advice.source, AdviceSource::Jev);
    assert_eq!(match_advice.best_next_item_id, top_id);
    assert!((match_advice.confidence - 0.84).abs() < 0.01);
    assert_eq!(match_advice.win_condition, WinCondition::PlayForObjectives);
    assert_eq!(
        match_advice.sitting_component,
        SittingComponentChoice::AntiHeal800g
    );
    let match_call = match_stub.last_call()?;
    assert!(match_call.body.contains(r#""type":"choice""#));

    let aug_ctx = sample_mayhem_context()?;
    let aug_resp = serde_json::json!({
        "results": {
            "augment_decision": { "choice": "augment_2", "probabilities": { "augment_2": 0.77 } },
            "score_1": { "score": 0.75 },
            "score_2": { "score": 0.92 },
            "score_3": { "score": 0.30 }
        }
    })
    .to_string();
    let aug_stub = Arc::new(StubJsonHttp::ok(&aug_resp));
    let aug_http: Arc<dyn JsonHttpClient> = Arc::<StubJsonHttp>::clone(&aug_stub);
    let jev_aug = JevAdvisor::new(
        aug_http,
        "jv_live_test",
        "",
        "https://jevtypesafeai.com/api/v1/decide",
    )?;
    let aug_advice = jev_aug.advise_augments(&aug_ctx).await?;
    assert_eq!(aug_advice.decision, AugmentDecisionChoice::Augment2);
    assert_eq!(aug_advice.recommended_index, Some(1));
    assert!(aug_advice.scores[1].score > aug_advice.scores[2].score);
    assert!(aug_stub.last_call()?.body.contains(r#""type":"score""#));
    Ok(())
}
