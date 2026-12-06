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
    AdviceSource, AdvisorError, AugmentAdvice, AugmentDecisionChoice, AugmentDecisionContext,
    DecisionAdvisor, MatchAdvice, MatchDecisionContext, SittingComponentChoice, WinCondition,
};
use crate::config::{AiConfig, AiProvider, EloBracket};
use crate::data::builtin::builtin_fallback_db;
use crate::data::types::GameMap;
use crate::engine::threat::compute_enemy_threat;
use crate::engine::{evaluate_match, meta_query_for_match};
use crate::error::CoreError;
use crate::http::{BoxFuture, JsonHttpClient, JsonHttpRequest, LocalResponse};
use crate::meta::fallback::build_fallback_meta;
use crate::meta::mayhem::evaluate_offered_augments;
use crate::meta::types::ItemSlot;
use crate::mock::MockEngine;
use crate::state::{GameMode, MockScenarioId};

#[derive(Debug, Clone)]
struct RecordedCall {
    url: String,
    headers: Vec<(String, String)>,
    body: String,
}

#[derive(Debug)]
struct StubJsonHttp {
    response_body: String,
    calls: Mutex<Vec<RecordedCall>>,
}

impl StubJsonHttp {
    fn ok(body: &str) -> Arc<Self> {
        Arc::new(Self {
            response_body: String::from(body),
            calls: Mutex::new(Vec::new()),
        })
    }

    fn last_call(&self) -> Result<RecordedCall, AdvisorError> {
        let g = self
            .calls
            .lock()
            .map_err(|_| AdvisorError::Http(String::from("lock")))?;
        g.last()
            .cloned()
            .ok_or_else(|| AdvisorError::Http(String::from("no call")))
    }
}

impl JsonHttpClient for StubJsonHttp {
    fn post_json<'a>(
        &'a self,
        req: JsonHttpRequest<'a>,
    ) -> BoxFuture<'a, Result<LocalResponse, CoreError>> {
        let rec = RecordedCall {
            url: req.url.to_owned(),
            headers: req
                .headers
                .iter()
                .map(|&(k, v)| (k.to_owned(), v.to_owned()))
                .collect(),
            body: req.body.to_owned(),
        };
        if let Ok(mut g) = self.calls.lock() {
            g.push(rec);
        }
        let body = self.response_body.clone();
        Box::pin(async move { Ok(LocalResponse { status: 200, body }) })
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
    ) -> BoxFuture<'a, Result<MatchAdvice, AdvisorError>> {
        let _ = self.calls.fetch_add(1, Ordering::Relaxed);
        self.inner.advise_match(ctx)
    }
    fn advise_augments<'a>(
        &'a self,
        ctx: &'a AugmentDecisionContext,
    ) -> BoxFuture<'a, Result<AugmentAdvice, AdvisorError>> {
        let _ = self.calls.fetch_add(1, Ordering::Relaxed);
        self.inner.advise_augments(ctx)
    }
    fn summarize_debrief<'a>(
        &'a self,
        debrief: &'a crate::memory::MatchDebrief,
    ) -> BoxFuture<'a, Result<String, AdvisorError>> {
        let res = crate::ai::parse::first_finding_lesson(debrief);
        Box::pin(async move { res })
    }
}

fn cfg(provider: AiProvider, max_calls_per_game: u8) -> AiConfig {
    AiConfig {
        provider,
        max_calls_per_game,
        ..AiConfig::default()
    }
}

fn gemini_env(text: &str) -> String {
    serde_json::json!({ "candidates": [{ "content": { "parts": [{ "text": text }] } }] })
        .to_string()
}

fn openai_env(text: &str) -> String {
    serde_json::json!({ "choices": [{ "message": { "content": text } }] }).to_string()
}

fn sample_rift_context() -> Result<MatchDecisionContext, AdvisorError> {
    let mut mock = MockEngine::default();
    let _ = mock.load_scenario(MockScenarioId::InGameRift);
    let snap = mock.simulate_back(1450);
    let ig = snap.in_game.as_ref().ok_or(AdvisorError::NoCandidates)?;
    let db = builtin_fallback_db();
    let mode = snap.game_mode.unwrap_or(GameMode::RankedSolo);
    let q = meta_query_for_match(ig, mode, db.patch.clone(), EloBracket::EmeraldPlus, &db);
    let dec = evaluate_match(ig, mode, &db, &build_fallback_meta(&q, Some(&db)));
    Ok(build_match_context(ig, mode, &dec, &db))
}

fn sample_mayhem_context() -> Result<AugmentDecisionContext, AdvisorError> {
    let mut mock = MockEngine::default();
    let snap = mock.load_scenario(MockScenarioId::InGameMayhem);
    let ig = snap.in_game.as_ref().ok_or(AdvisorError::NoCandidates)?;
    let may = ig.mayhem.as_ref().ok_or(AdvisorError::NoCandidates)?;
    let db = builtin_fallback_db();
    let threat = compute_enemy_threat(ig, &db, GameMap::HowlingAbyss);
    let local = evaluate_offered_augments(
        &ig.active_champion,
        &may.offered_augments,
        &may.picked_augments,
        (may.rerolls_remaining, &[]),
        (Some(&threat), Some(&db), &[]),
    );
    Ok(build_augment_context(
        Some(ig),
        &may.offered_augments,
        &may.picked_augments,
        may.rerolls_remaining,
        (&local, Some(&threat), &db),
    ))
}

#[test]
fn compact_payloads_stay_within_token_budget_and_ground_candidates() -> Result<(), AdvisorError> {
    let mctx = sample_rift_context()?;
    assert!((1..=5).contains(&mctx.candidate_items.len()));
    let mjson = compact_match_payload(&mctx).to_string();
    assert!(mjson.len() < 3_000 && mjson.contains("Syndra"));

    let actx = sample_mayhem_context()?;
    assert_eq!(actx.candidate_augments.len(), 3);
    let ajson = compact_augment_payload(&actx).to_string();
    assert!(ajson.len() < 2_200 && ajson.contains("augment_1"));
    Ok(())
}

#[tokio::test]
async fn coordinator_enforces_candidates_and_local_gates() -> Result<(), AdvisorError> {
    let mut ctx = sample_rift_context()?;
    let c = cfg(AiProvider::GeminiFlashLite, 2);
    let adv = CountingAdvisor::new(MockAdvisor::default());
    let mut coord = AiCoordinator::default();
    let mut empty = ctx.clone();
    empty.candidate_items.clear();
    assert!(matches!(
        coord.advise_match(&empty, &c, Some(&adv), true).await,
        Err(AdvisorError::NoCandidates)
    ));
    ctx.at_fountain = false;
    ctx.is_dead = false;
    let r1 = coord.advise_match(&ctx, &c, Some(&adv), false).await?;
    ctx.at_fountain = true;
    ctx.player.target_slot = ItemSlot::Slot1;
    ctx.has_early_snowball_enemy = false;
    let r2 = coord.advise_match(&ctx, &c, Some(&adv), false).await?;
    assert_eq!(
        (r1.advice.source, r2.advice.source, adv.count()),
        (
            AdviceSource::LocalHeuristic,
            AdviceSource::LocalHeuristic,
            0
        )
    );
    Ok(())
}

#[tokio::test]
async fn coordinator_enforces_dedup_cooldown_budget_and_reset() -> Result<(), AdvisorError> {
    let mut ctx = sample_rift_context()?;
    let c = cfg(AiProvider::GeminiFlashLite, 2);
    let adv = CountingAdvisor::new(MockAdvisor::default());
    let mut coord = AiCoordinator::default();
    let first = coord.advise_match(&ctx, &c, Some(&adv), false).await?;
    assert_eq!(
        (first.advice.source, first.budget.calls_used, adv.count()),
        (AdviceSource::Mock, 1, 1)
    );
    assert!(
        coord
            .advise_match(&ctx, &c, Some(&adv), false)
            .await?
            .advice
            .from_cache
            && adv.count() == 1
    );
    ctx.player.current_gold = 2200;
    ctx.match_info.game_time_sec += 60;
    let cool = coord.advise_match(&ctx, &c, Some(&adv), false).await?;
    assert!(cool.advice.from_cache && cool.budget.cooldown_remaining_sec > 0 && adv.count() == 1);
    ctx.match_info.game_time_sec += 120;
    assert_eq!(
        coord
            .advise_match(&ctx, &c, Some(&adv), false)
            .await?
            .budget
            .calls_used,
        2
    );
    ctx.player.current_gold = 3000;
    assert!(
        coord
            .advise_match(&ctx, &c, Some(&adv), true)
            .await?
            .advice
            .from_cache
            && adv.count() == 2
    );
    ctx.match_info.game_time_sec = 60;
    assert_eq!(
        coord
            .advise_match(&ctx, &c, Some(&adv), true)
            .await?
            .budget
            .calls_used,
        1
    );
    Ok(())
}

#[tokio::test]
async fn coordinator_prevents_retry_storm_and_switches_provider() -> Result<(), AdvisorError> {
    let mut ctx = sample_rift_context()?;
    let c = cfg(AiProvider::GeminiFlashLite, 6);
    let broken = CountingAdvisor::new(MockAdvisor::failing("503"));
    let mut coord = AiCoordinator::default();
    let e1 = coord.advise_match(&ctx, &c, Some(&broken), false).await?;
    assert_eq!(
        (e1.advice.source, broken.count()),
        (AdviceSource::LocalHeuristic, 1)
    );
    assert_eq!(
        e1.budget.fallback_reason.as_deref(),
        Some("API IA indisponible — fallback local")
    );
    ctx.player.current_gold += 400;
    ctx.match_info.game_time_sec += 10;
    let e2 = coord.advise_match(&ctx, &c, Some(&broken), false).await?;
    assert_eq!(
        (e2.advice.source, broken.count()),
        (AdviceSource::LocalHeuristic, 1)
    );
    let m = coord
        .advise_match(&ctx, &c, Some(&MockAdvisor::default()), true)
        .await?;
    assert_eq!(m.advice.source, AdviceSource::Mock);
    let tgt = ctx.candidate_items[0].item_id;
    let txt = format!(
        r#"{{"best_next_item":"{tgt}","confidence":0.82,"micro_reason":"Syndra burst","sitting_component":"none","component_priority_override":"none","win_condition":"peel_carry"}}"#
    );
    let gem = GeminiFlashLiteAdvisor::new(StubJsonHttp::ok(&gemini_env(&txt)), "AIzaKey", "", "")?;
    let sw = coord.advise_match(&ctx, &c, Some(&gem), true).await?;
    assert_eq!(
        (sw.advice.source, sw.advice.from_cache),
        (AdviceSource::GeminiFlashLite, false)
    );
    Ok(())
}

#[tokio::test]
async fn coordinator_handles_timeout_and_forced_failure() -> Result<(), AdvisorError> {
    let ctx = sample_rift_context()?;
    let c = cfg(AiProvider::GeminiFlashLite, 6);
    let slow = MockAdvisor::default().with_delay(Duration::from_millis(80));
    let mut fast = AiCoordinator::new(Duration::from_millis(15), 150);
    let to = fast.advise_match(&ctx, &c, Some(&slow), true).await?;
    assert_eq!(to.advice.source, AdviceSource::LocalHeuristic);
    assert!(
        to.budget
            .fallback_reason
            .as_deref()
            .is_some_and(|r| r.contains("Timeout"))
    );
    let mut fresh = AiCoordinator::default();
    let fl = fresh
        .advise_match(&ctx, &c, Some(&MockAdvisor::failing("503")), true)
        .await?;
    assert_eq!(
        (fl.advice.source, fl.budget.calls_used),
        (AdviceSource::LocalHeuristic, 1)
    );
    Ok(())
}

#[tokio::test]
async fn coordinator_gates_augments_and_blocks_retry_storm() -> Result<(), AdvisorError> {
    let mut actx = sample_mayhem_context()?;
    let c = cfg(AiProvider::OpenAiCompatible, 6);
    let adv = CountingAdvisor::new(MockAdvisor::default());
    let mut coord = AiCoordinator::default();
    let mut partial = actx.clone();
    partial.candidate_augments.truncate(2);
    let p = coord
        .advise_augments(&partial, &c, Some(&adv), false)
        .await?;
    assert_eq!(
        (p.advice.source, adv.count()),
        (AdviceSource::LocalHeuristic, 0)
    );
    let first = coord.advise_augments(&actx, &c, Some(&adv), false).await?;
    assert_eq!(
        (first.advice.source, first.budget.augment_calls_used),
        (AdviceSource::Mock, 1)
    );
    assert!(
        coord
            .advise_augments(&actx, &c, Some(&adv), false)
            .await?
            .advice
            .from_cache
            && adv.count() == 1
    );
    let fail = CountingAdvisor::new(MockAdvisor::failing("timeout"));
    actx.rerolls_remaining = 1;
    let f1 = coord.advise_augments(&actx, &c, Some(&fail), false).await?;
    let f2 = coord.advise_augments(&actx, &c, Some(&fail), false).await?;
    assert_eq!(
        (f1.advice.source, f2.advice.source, fail.count()),
        (
            AdviceSource::LocalHeuristic,
            AdviceSource::LocalHeuristic,
            1
        )
    );
    Ok(())
}

#[tokio::test]
async fn providers_reject_invalid_urls_and_inconsistent_augments() -> Result<(), AdvisorError> {
    let actx = sample_mayhem_context()?;
    let swapped = openai_env(&format!(
        r#"{{"augment_decision":"augment_1","confidence":0.8,"micro_reason":"T","augment_scores":[{{"augment_id":"{}","score":9.0,"micro_reason":"A"}},{{"augment_id":"{}","score":3.0,"micro_reason":"B"}}]}}"#,
        actx.candidate_augments[2].id, actx.candidate_augments[0].id
    ));
    let bad = OpenAiCompatibleAdvisor::new(StubJsonHttp::ok(&swapped), "gsk_key", "", "")?;
    assert!(matches!(
        bad.advise_augments(&actx).await,
        Err(AdvisorError::InvalidResponse(_))
    ));
    assert!(
        OpenAiCompatibleAdvisor::new(
            StubJsonHttp::ok("{}"),
            "gsk_key",
            "",
            "http://api.groq.com/openai/v1"
        )
        .is_err()
    );
    assert!(
        GeminiFlashLiteAdvisor::new(
            StubJsonHttp::ok("{}"),
            "AIzaKey",
            "",
            "https://evil.example/v1?leak=1"
        )
        .is_err()
    );
    Ok(())
}

#[tokio::test]
async fn gemini_adapter_parses_and_validates_strict_match_responses() -> Result<(), AdvisorError> {
    let ctx = sample_rift_context()?;
    let tgt = ctx.candidate_items[1].item_id;
    let raw = format!(
        r#"{{"best_next_item":{tgt},"confidence":0.78,"micro_reason":"Syndra + Vi burst AP","sitting_component":"hexdrinker","component_priority_override":null,"win_condition":"peel_carry","focus_priority":"Syndra"}}"#
    );
    let stub = StubJsonHttp::ok(&gemini_env(&raw));
    let gem = GeminiFlashLiteAdvisor::new(
        Arc::<StubJsonHttp>::clone(&stub),
        "AIzaSecretKey",
        "gemini-2.5-flash-lite",
        "",
    )?;
    let ga = gem.advise_match(&ctx).await?;
    assert_eq!(
        (ga.source, ga.best_next_item_id, ga.diverges_from_local),
        (AdviceSource::GeminiFlashLite, tgt, true)
    );
    assert_eq!(
        (
            ga.win_condition,
            ga.sitting_component,
            ga.focus_priority.as_deref()
        ),
        (
            WinCondition::PeelCarry,
            SittingComponentChoice::Hexdrinker,
            Some("Syndra")
        )
    );
    let gc = stub.last_call()?;
    assert!(
        !gc.url.contains("AIzaSecretKey")
            && gc
                .headers
                .iter()
                .any(|(k, v)| k == "x-goog-api-key" && v == "AIzaSecretKey")
    );
    assert!(gc.body.contains(r#""thinkingBudget":0"#) && gc.body.contains("responseSchema"));
    let fake = gemini_env(
        r#"{"best_next_item":999999,"confidence":0.9,"micro_reason":"Fake","sitting_component":"none","win_condition":"teamfight_5v5"}"#,
    );
    let bad = GeminiFlashLiteAdvisor::new(StubJsonHttp::ok(&fake), "AIzaSecretKey", "", "")?;
    assert!(matches!(
        bad.advise_match(&ctx).await,
        Err(AdvisorError::InvalidResponse(_))
    ));
    Ok(())
}

#[tokio::test]
async fn openai_adapter_parses_fenced_json_and_clamps_reroll() -> Result<(), AdvisorError> {
    let mut actx = sample_mayhem_context()?;
    let md = format!(
        "```json\n{{\"augment_decision\":\"reroll\",\"confidence\":0.72,\"micro_reason\":\"Tirage\",\"augment_scores\":[{{\"augment_id\":\"{}\",\"score\":6.2,\"micro_reason\":\"A\"}},{{\"augment_id\":\"{}\",\"score\":6.8,\"micro_reason\":\"B\"}},{{\"augment_id\":\"{}\",\"score\":4.1,\"micro_reason\":\"C\"}}]}}\n```",
        actx.candidate_augments[0].id, actx.candidate_augments[1].id, actx.candidate_augments[2].id
    );
    let ostub = StubJsonHttp::ok(&openai_env(&md));
    let oai = OpenAiCompatibleAdvisor::new(
        Arc::<StubJsonHttp>::clone(&ostub),
        "gsk_test",
        "llama-3.3-70b-versatile",
        "https://api.groq.com/openai/v1",
    )?;
    let oa = oai.advise_augments(&actx).await?;
    assert_eq!(
        (
            oa.source,
            oa.decision,
            oa.recommended_index,
            oa.scores.len()
        ),
        (
            AdviceSource::OpenAiCompatible,
            AugmentDecisionChoice::Reroll,
            None,
            3
        )
    );
    let oc = ostub.last_call()?;
    assert!(
        oc.url == "https://api.groq.com/openai/v1/chat/completions"
            && oc
                .headers
                .iter()
                .any(|(k, v)| k == "Authorization" && v == "Bearer gsk_test")
    );
    actx.rerolls_remaining = 0;
    let cl = oai.advise_augments(&actx).await?;
    assert_eq!(
        (cl.decision, cl.recommended_index),
        (AugmentDecisionChoice::Augment2, Some(1))
    );
    Ok(())
}

#[tokio::test]
async fn jev_adapter_evaluates_parallel_choice_and_score_questions() -> Result<(), AdvisorError> {
    let mctx = sample_rift_context()?;
    let top = mctx.candidate_items[0].item_id;
    let mresp = serde_json::json!({
        "results": {
            "best_next_item": { "choice": top.to_string(), "confidence": 0.81, "probabilities": { top.to_string(): 0.84 } },
            "sitting_component": { "choice": "anti_heal_800g", "confidence": 0.72 },
            "win_condition": { "choice": "play_for_objectives", "confidence": 0.79 },
            "focus_priority": { "choice": "Syndra", "confidence": 0.88 }
        }
    }).to_string();
    let mstub = StubJsonHttp::ok(&mresp);
    let jev = JevAdvisor::new(
        Arc::<StubJsonHttp>::clone(&mstub),
        "jv_live_test",
        "jev-1",
        "",
    )?;
    let ma = jev.advise_match(&mctx).await?;
    assert_eq!(
        (
            ma.source,
            ma.best_next_item_id,
            ma.win_condition,
            ma.sitting_component
        ),
        (
            AdviceSource::Jev,
            top,
            WinCondition::PlayForObjectives,
            SittingComponentChoice::AntiHeal800g
        )
    );
    assert!(
        (ma.confidence - 0.84).abs() < 0.01
            && mstub.last_call()?.body.contains(r#""type":"choice""#)
    );

    let actx = sample_mayhem_context()?;
    let aresp = serde_json::json!({ "results": { "augment_decision": { "choice": "augment_2", "probabilities": { "augment_2": 0.77 } }, "score_1": { "score": 0.75 }, "score_2": { "score": 0.92 }, "score_3": { "score": 0.30 } } }).to_string();
    let astub = StubJsonHttp::ok(&aresp);
    let jeva = JevAdvisor::new(
        Arc::<StubJsonHttp>::clone(&astub),
        "jv_live_test",
        "",
        "https://jevtypesafeai.com/api/v1/decide",
    )?;
    let aa = jeva.advise_augments(&actx).await?;
    assert_eq!(
        (aa.decision, aa.recommended_index),
        (AugmentDecisionChoice::Augment2, Some(1))
    );
    assert!(
        aa.scores[1].score > aa.scores[2].score
            && astub.last_call()?.body.contains(r#""type":"score""#)
    );
    Ok(())
}
