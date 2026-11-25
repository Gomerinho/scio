use std::collections::BTreeMap;
use std::sync::Arc;

use serde_json::Value;

use crate::data::types::normalize_lookup;
use crate::error::CoreError;
use crate::http::{BoxFuture, HttpClient};
use crate::meta::MetaProvider;
use crate::meta::types::{
    DEFAULT_BAYESIAN_PRIOR_WEIGHT, ItemSlot, MetaBuildData, MetaQuery, MetaSource, SlotItemStat,
    bayesian_smooth_win_rate, elo_tier_slug,
};

const QWIK_START: &str = r#"<script type="qwik/json">"#;
const QWIK_END: &str = "</script>";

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
        let slug = normalize_lookup(&query.champion_key);
        if query.role.is_aram_like() {
            return format!("https://lolalytics.com/lol/{slug}/aram/build/");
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
        let core_items = infer_core_from_slots(&slot_priors);
        Ok(MetaBuildData {
            source: MetaSource::Lolalytics,
            patch: query.patch.clone(),
            champion_id: query.champion_id,
            role: query.role,
            elo: query.elo,
            opponent_id: query.opponent_id,
            baseline_win_rate: baseline_wr,
            starter_items: Vec::new(),
            core_items,
            slot_priors,
            rune_page: None,
            skill_priority: Vec::new(),
            skill_order: Vec::new(),
            summoner_spells: None,
            counters: Vec::new(),
            augment_synergies: Vec::new(),
        })
    }
}

fn extract_build_slots(
    build_obj: &serde_json::Map<String, Value>,
    objs: &[Value],
) -> Result<(f32, BTreeMap<ItemSlot, Vec<SlotItemStat>>), CoreError> {
    let baseline_wr = build_obj
        .get("avgWr")
        .and_then(|v| resolve_qwik_value(v, objs, 0))
        .and_then(value_to_f32)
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
            let stats = parse_slot_entries(raw_slot, objs, baseline_wr);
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
    fn name(&self) -> &'static str {
        "lolalytics"
    }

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

fn resolve_qwik_value<'a>(value: &'a Value, objs: &'a [Value], depth: u8) -> Option<&'a Value> {
    if depth >= 6 {
        return Some(value);
    }
    if let Some(code) = value.as_str()
        && let Some(idx) = parse_base36_ref(code)
        && let Some(target) = objs.get(idx)
    {
        return resolve_qwik_value(target, objs, depth + 1);
    }
    Some(value)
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
    let Some(resolved) = resolve_qwik_value(raw, objs, 0) else {
        return Vec::new();
    };
    let Some(rows) = resolved.as_array() else {
        return Vec::new();
    };

    let mut out = Vec::new();
    for row_ref in rows {
        let Some(row) = resolve_qwik_value(row_ref, objs, 0).and_then(Value::as_array) else {
            continue;
        };
        if let Some(stat) = parse_single_row(row, objs, baseline_wr) {
            out.push(stat);
        }
    }
    out.sort_by(|a, b| b.smoothed_win_rate.total_cmp(&a.smoothed_win_rate));
    out
}

fn parse_single_row(row: &[Value], objs: &[Value], baseline_wr: f32) -> Option<SlotItemStat> {
    if row.len() < 4 {
        return None;
    }
    let item_id = resolve_qwik_value(&row[0], objs, 0).and_then(value_to_u32)?;
    let raw_wr_pct = resolve_qwik_value(&row[1], objs, 0).and_then(value_to_f32)?;
    let pick_rate_pct = resolve_qwik_value(&row[2], objs, 0).and_then(value_to_f32)?;
    let games = resolve_qwik_value(&row[3], objs, 0).and_then(value_to_u32)?;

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

    Some(SlotItemStat {
        item_id,
        raw_win_rate,
        smoothed_win_rate,
        pick_rate,
        games,
    })
}

fn infer_core_from_slots(priors: &BTreeMap<ItemSlot, Vec<SlotItemStat>>) -> Vec<u32> {
    let mut core = Vec::new();
    for slot in [ItemSlot::Slot1, ItemSlot::Slot2] {
        if let Some(items) = priors.get(&slot)
            && let Some(best) = items
                .iter()
                .max_by(|a, b| a.pick_rate.total_cmp(&b.pick_rate))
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
    val.as_f64()
        .and_then(|n| format!("{n:.4}").parse::<f32>().ok())
        .or_else(|| val.as_str().and_then(|s| s.parse::<f32>().ok()))
}
