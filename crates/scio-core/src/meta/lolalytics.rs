use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use serde_json::Value;

use crate::data::types::normalize_lookup;
use crate::error::CoreError;
use crate::http::{BoxFuture, HttpClient};
use crate::meta::MetaProvider;
use crate::meta::types::{
    BuildVariant, DEFAULT_BAYESIAN_PRIOR_WEIGHT, ItemSlot, META_CACHE_SCHEMA_VERSION,
    MetaBuildData, MetaQuery, MetaSource, RunePageRecommendation, SlotItemStat,
    bayesian_smooth_win_rate, dedup_ranked_rune_pages, elo_tier_slug, is_valid_rune_setup,
    pick_rate_from_percent, weighted_meta_score,
};

const QWIK_START: &str = r#"<script type="qwik/json">"#;
const QWIK_END: &str = "</script>";
const PLACEHOLDER_BOOTS: [u32; 2] = [1001, 9999];
const MAX_VARIANTS: usize = 3;

#[derive(Debug, Clone)]
pub struct LolalyticsProvider {
    http: Arc<dyn HttpClient>,
}

impl LolalyticsProvider {
    #[must_use]
    pub const fn new(http: Arc<dyn HttpClient>) -> Self {
        Self { http }
    }

    #[must_use]
    pub fn build_url(query: &MetaQuery) -> String {
        let normalized = normalize_lookup(&query.champion_key);
        let slug = match normalized.as_str() {
            "monkeyking" => "wukong",
            other => other,
        };
        if query.role.is_aram_like() {
            return format!("https://lolalytics.com/lol/{slug}/aram/build/?tier=all&patch=30");
        }
        let lane = query.role.lolalytics_lane();
        let tier = elo_tier_slug(query.elo);
        format!("https://lolalytics.com/lol/{slug}/build/?lane={lane}&tier={tier}")
    }

    pub fn parse_html(html: &str, query: &MetaQuery) -> Result<MetaBuildData, CoreError> {
        let json_slice = extract_qwik_script(html).ok_or_else(|| CoreError::InvalidPayload {
            source_name: "Lolalytics",
            reason: String::from("bloc qwik/json introuvable"),
        })?;
        let root: Value = serde_json::from_str(json_slice)?;
        let objs = root.get("objs").and_then(Value::as_array).ok_or_else(|| {
            CoreError::InvalidPayload {
                source_name: "Lolalytics",
                reason: String::from("tableau objs absent"),
            }
        })?;

        let build_obj = objs
            .iter()
            .filter_map(Value::as_object)
            .find(|map| map.contains_key("boots") && map.contains_key("item1"))
            .ok_or_else(|| CoreError::InvalidPayload {
                source_name: "Lolalytics",
                reason: String::from("noeud items introuvable dans qwik/json"),
            })?;

        let (baseline_wr, slot_priors) = extract_build_slots(build_obj, objs)?;
        let build_variants = synthesize_build_variants(&slot_priors, baseline_wr);
        let core_items = build_variants.first().map_or_else(
            || infer_core_from_slots(&slot_priors),
            |v| v.core_items.clone(),
        );
        let rune_pages = extract_rune_pages(build_obj, objs, query, baseline_wr);
        let rune_page = rune_pages.first().cloned();
        Ok(MetaBuildData {
            schema_version: META_CACHE_SCHEMA_VERSION,
            source: MetaSource::Lolalytics,
            patch: query.patch.clone(),
            champion_id: query.champion_id,
            role: query.role,
            elo: query.elo,
            opponent_id: query.opponent_id,
            baseline_win_rate: baseline_wr,
            starter_items: Vec::new(),
            starter_options: Vec::new(),
            core_items,
            slot_priors,
            rune_page,
            rune_pages,
            build_variants,
            core_paths: Vec::new(),
            skill_priority: Vec::new(),
            skill_order: Vec::new(),
            summoner_spells: None,
            counters: Vec::new(),
            augment_synergies: Vec::new(),
            ranking: None,
        })
    }
}

fn extract_build_slots(
    build_obj: &serde_json::Map<String, Value>,
    objs: &[Value],
) -> Result<(f32, BTreeMap<ItemSlot, Vec<SlotItemStat>>), CoreError> {
    let baseline_wr = build_obj
        .get("avgWr")
        .and_then(|v| value_to_f32(resolve_qwik_value(v, objs, 0)))
        .map_or(0.5, |pct| {
            if pct > 1.0 { pct / 100.0 } else { pct }.clamp(0.3, 0.7)
        });

    let slot_keys = [
        ("boots", ItemSlot::Boots),
        ("item1", ItemSlot::Slot1),
        ("item2", ItemSlot::Slot2),
        ("item3", ItemSlot::Slot3),
        ("item4", ItemSlot::Slot4),
        ("item5", ItemSlot::Slot5),
    ];

    let mut slot_priors = BTreeMap::new();
    for (field, slot) in slot_keys {
        if let Some(raw_slot) = build_obj.get(field) {
            let mut stats = parse_slot_entries(raw_slot, objs, baseline_wr);
            stats.retain(|stat| !PLACEHOLDER_BOOTS.contains(&stat.item_id));
            if !stats.is_empty() {
                let _ = slot_priors.insert(slot, stats);
            }
        }
    }

    if slot_priors.is_empty() {
        return Err(CoreError::InvalidPayload {
            source_name: "Lolalytics",
            reason: String::from("aucune statistique de slot extraite"),
        });
    }
    Ok((baseline_wr, slot_priors))
}

impl MetaProvider for LolalyticsProvider {
    fn fetch_meta<'a>(
        &'a self,
        query: &'a MetaQuery,
    ) -> BoxFuture<'a, Result<MetaBuildData, CoreError>> {
        Box::pin(async move {
            let url = Self::build_url(query);
            let html = self.http.get_text(&url).await?;
            Self::parse_html(&html, query)
        })
    }
}

fn extract_qwik_script(html: &str) -> Option<&str> {
    let start = html.find(QWIK_START)?;
    let tail = &html[start + QWIK_START.len()..];
    let end = tail.find(QWIK_END)?;
    Some(tail[..end].trim())
}

fn resolve_qwik_value<'a>(value: &'a Value, objs: &'a [Value], depth: u8) -> &'a Value {
    if depth >= 6 {
        return value;
    }
    if let Some(code) = value.as_str()
        && let Some(idx) = parse_base36_ref(code)
        && let Some(target) = objs.get(idx)
    {
        return resolve_qwik_value(target, objs, depth + 1);
    }
    value
}

fn parse_base36_ref(code: &str) -> Option<usize> {
    if code.is_empty()
        || code.len() > 5
        || !code
            .bytes()
            .all(|b| b.is_ascii_digit() || b.is_ascii_lowercase())
    {
        return None;
    }
    usize::from_str_radix(code, 36).ok()
}

fn parse_slot_entries(raw: &Value, objs: &[Value], baseline_wr: f32) -> Vec<SlotItemStat> {
    let Some(rows) = resolve_qwik_value(raw, objs, 0).as_array() else {
        return Vec::new();
    };

    let mut out = Vec::new();
    for row_ref in rows {
        let Some(row) = resolve_qwik_value(row_ref, objs, 0).as_array() else {
            continue;
        };
        if let Some(stat) = parse_single_row(row, objs, baseline_wr) {
            out.push(stat);
        }
    }
    out.sort_by(|a, b| {
        b.score
            .total_cmp(&a.score)
            .then_with(|| b.games.cmp(&a.games))
    });
    out
}

fn parse_single_row(row: &[Value], objs: &[Value], baseline_wr: f32) -> Option<SlotItemStat> {
    if row.len() < 4 {
        return None;
    }
    let item_id = value_to_u32(resolve_qwik_value(&row[0], objs, 0))?;
    let raw_wr_pct = value_to_f32(resolve_qwik_value(&row[1], objs, 0))?;
    let pick_rate_pct = value_to_f32(resolve_qwik_value(&row[2], objs, 0))?;
    let games = value_to_u32(resolve_qwik_value(&row[3], objs, 0))?;

    if item_id == 0 || games == 0 {
        return None;
    }

    let raw_win_rate = (raw_wr_pct / 100.0).clamp(0.0, 1.0);
    let pick_rate = (pick_rate_pct / 100.0).clamp(0.0, 1.0);
    let smoothed_win_rate = bayesian_smooth_win_rate(
        raw_win_rate,
        games,
        baseline_wr,
        DEFAULT_BAYESIAN_PRIOR_WEIGHT,
    );
    let score = weighted_meta_score(raw_win_rate, pick_rate, games, baseline_wr);

    Some(SlotItemStat {
        item_id,
        raw_win_rate,
        smoothed_win_rate,
        pick_rate,
        games,
        score,
    })
}

fn synthesize_build_variants(
    priors: &BTreeMap<ItemSlot, Vec<SlotItemStat>>,
    baseline_wr: f32,
) -> Vec<BuildVariant> {
    let Some(slot1) = priors.get(&ItemSlot::Slot1) else {
        return Vec::new();
    };
    let slot2 = priors.get(&ItemSlot::Slot2).map_or(&[][..], Vec::as_slice);
    let slot3 = priors.get(&ItemSlot::Slot3).map_or(&[][..], Vec::as_slice);
    let boots: Vec<u32> = priors
        .get(&ItemSlot::Boots)
        .map_or_default(|list| list.iter().take(2).map(|st| st.item_id).collect());

    let mut seen = BTreeSet::new();
    let mut variants = Vec::new();
    for first in slot1.iter().take(MAX_VARIANTS) {
        let mut core = vec![first.item_id];
        if let Some(second) = slot2.iter().find(|st| !core.contains(&st.item_id)) {
            core.push(second.item_id);
        }
        if let Some(third) = slot3.iter().find(|st| !core.contains(&st.item_id)) {
            core.push(third.item_id);
        }
        if !seen.insert(core.clone()) {
            continue;
        }
        let idx = variants.len();
        let score = weighted_meta_score(
            first.raw_win_rate,
            first.pick_rate,
            first.games,
            baseline_wr,
        );
        variants.push(BuildVariant {
            label: if idx == 0 {
                String::from("Recommandé")
            } else {
                format!("Alternative #{}", idx + 1)
            },
            starter_items: Vec::new(),
            boots_items: boots.clone(),
            core_items: core,
            summoner_spells: None,
            win_rate: first.raw_win_rate,
            pick_rate: first.pick_rate,
            games: first.games,
            score,
        });
    }
    variants
}

fn extract_rune_pages(
    build_obj: &serde_json::Map<String, Value>,
    objs: &[Value],
    query: &MetaQuery,
    baseline_wr: f32,
) -> Vec<RunePageRecommendation> {
    let Some(raw) = build_obj
        .get("runePages")
        .or_else(|| build_obj.get("runes"))
    else {
        return Vec::new();
    };
    let Some(entries) = resolve_qwik_value(raw, objs, 0).as_array() else {
        return Vec::new();
    };
    let base_name = format!(
        "Lolalytics {} ({})",
        query.champion_key,
        query.role.cache_slug()
    );
    let pages: Vec<RunePageRecommendation> = entries
        .iter()
        .filter_map(|entry| parse_rune_entry(entry, objs, &base_name, query, baseline_wr))
        .collect();
    dedup_ranked_rune_pages(pages, &base_name, MAX_VARIANTS)
}

fn parse_rune_entry(
    raw_entry: &Value,
    objs: &[Value],
    base_name: &str,
    query: &MetaQuery,
    baseline_wr: f32,
) -> Option<RunePageRecommendation> {
    let resolved = resolve_qwik_value(raw_entry, objs, 0);
    let arr = resolved.as_array()?;
    if arr.len() < 7 {
        return None;
    }
    let primary_style_id = value_to_u32(resolve_qwik_value(&arr[0], objs, 0))?;
    let sub_style_id = value_to_u32(resolve_qwik_value(&arr[1], objs, 0))?;
    let selected_perk_ids = resolve_u32_vec(&arr[2], objs);
    let stat_shard_ids = resolve_u32_vec(&arr[3], objs);
    let raw_wr = value_to_f32(resolve_qwik_value(&arr[4], objs, 0))?;
    let raw_pick = value_to_f32(resolve_qwik_value(&arr[5], objs, 0))?;
    let games = value_to_u32(resolve_qwik_value(&arr[6], objs, 0))?;
    if games == 0
        || !is_valid_rune_setup(
            primary_style_id,
            sub_style_id,
            &selected_perk_ids,
            &stat_shard_ids,
        )
    {
        return None;
    }
    let win_rate = if raw_wr > 1.0 { raw_wr / 100.0 } else { raw_wr }.clamp(0.0, 1.0);
    let pick_rate = pick_rate_from_percent(raw_pick);
    let score = weighted_meta_score(win_rate, pick_rate, games, baseline_wr);
    Some(RunePageRecommendation {
        name: base_name.to_owned(),
        primary_style_id,
        sub_style_id,
        selected_perk_ids,
        stat_shard_ids,
        win_rate,
        pick_rate,
        games,
        score,
        matchup_specific: query.opponent_id.is_some(),
    })
}

fn resolve_u32_vec(raw: &Value, objs: &[Value]) -> Vec<u32> {
    resolve_qwik_value(raw, objs, 0)
        .as_array()
        .map_or_default(|items| {
            items
                .iter()
                .filter_map(|v| value_to_u32(resolve_qwik_value(v, objs, 0)))
                .collect()
        })
}

fn infer_core_from_slots(priors: &BTreeMap<ItemSlot, Vec<SlotItemStat>>) -> Vec<u32> {
    let mut core = Vec::new();
    for slot in [ItemSlot::Slot1, ItemSlot::Slot2] {
        if let Some(items) = priors.get(&slot)
            && let Some(best) = items.first()
        {
            core.push(best.item_id);
        }
    }
    core
}

fn value_to_u32(val: &Value) -> Option<u32> {
    val.as_u64()
        .and_then(|n| u32::try_from(n).ok())
        .or_else(|| val.as_str().and_then(|s| s.parse::<u32>().ok()))
}

fn value_to_f32(val: &Value) -> Option<f32> {
    serde_json::from_value::<f32>(val.clone())
        .ok()
        .or_else(|| val.as_str().and_then(|s| s.parse::<f32>().ok()))
        .filter(|v| v.is_finite())
}
