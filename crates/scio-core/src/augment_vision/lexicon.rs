use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::data::types::{AugmentPool, PatchDatabase, normalize_lookup};
use crate::error::CoreError;
use crate::http::HttpClient;
use crate::write_atomic;

const EN_NAMES_URL: &str = "https://raw.communitydragon.org/latest/plugins/rcp-be-lol-game-data/global/default/v1/cherry-augments.json";
const EN_NAMES_CACHE: &str = "augment_names_en.json";

const MIN_SIMILARITY: f64 = 0.72;
const MIN_MARGIN: f64 = 0.06;
const MAX_LENGTH_GAP_PERCENT: usize = 28;
const SHORT_NAME_LEN: usize = 4;
const SHORT_NAME_MIN_SIMILARITY: f64 = 0.99;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AugmentLexicon {
    names: Vec<(u32, Vec<char>)>,
}

#[derive(Deserialize)]
struct RawEnglishName {
    id: i64,
    #[serde(default, rename = "nameTRA")]
    name_tra: String,
}

#[derive(Serialize, Deserialize)]
struct EnglishNamesCache {
    patch: String,
    names: BTreeMap<u32, String>,
}

pub async fn load_en_names(
    cache_dir: &Path,
    patch: &str,
    http: &impl HttpClient,
) -> Result<BTreeMap<u32, String>, CoreError> {
    let cache_path = cache_dir.join(EN_NAMES_CACHE);
    if let Some(cached) = fs::read_to_string(&cache_path)
        .ok()
        .and_then(|raw| serde_json::from_str::<EnglishNamesCache>(&raw).ok())
        .filter(|cached| cached.patch == patch && !cached.names.is_empty())
    {
        return Ok(cached.names);
    }
    let names = parse_en_names(&http.get_text(EN_NAMES_URL).await?);
    if names.is_empty() {
        return Err(CoreError::InvalidPayload {
            source_name: "augment-names-en",
            reason: String::from("aucun nom d'augment anglais exploitable"),
        });
    }
    let cache = EnglishNamesCache {
        patch: String::from(patch),
        names,
    };
    write_atomic(&cache_path, &serde_json::to_string(&cache)?)?;
    Ok(cache.names)
}

#[must_use]
pub fn parse_en_names(raw: &str) -> BTreeMap<u32, String> {
    serde_json::from_str::<Vec<RawEnglishName>>(raw)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|aug| Some((u32::try_from(aug.id).ok()?, aug.name_tra)))
        .collect()
}

fn normalize(text: &str) -> Vec<char> {
    normalize_lookup(&text.replace('œ', "oe")).chars().collect()
}

fn levenshtein(a: &[char], b: &[char]) -> usize {
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.iter().enumerate() {
        let mut diagonal = row[0];
        row[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let above = row[j + 1];
            row[j + 1] = (above + 1)
                .min(row[j] + 1)
                .min(diagonal + usize::from(ca != cb));
            diagonal = above;
        }
    }
    row[b.len()]
}

fn similarity(a: &[char], b: &[char]) -> f64 {
    let longest = a.len().max(b.len());
    if a.len().abs_diff(b.len()) * 100 > longest * MAX_LENGTH_GAP_PERCENT {
        return 0.0;
    }
    let distance = u32::try_from(levenshtein(a, b)).unwrap_or(u32::MAX);
    1.0 - f64::from(distance) / f64::from(u32::try_from(longest).unwrap_or(u32::MAX))
}

impl AugmentLexicon {
    #[must_use]
    pub fn new(db: &PatchDatabase, en_names: &BTreeMap<u32, String>, pool: AugmentPool) -> Self {
        let names = db
            .augments
            .values()
            .filter(|aug| aug.in_pool(pool))
            .flat_map(|aug| {
                [
                    Some(aug.name.as_str()),
                    en_names.get(&aug.id).map(String::as_str),
                ]
                .into_iter()
                .flatten()
                .map(|name| (aug.id, normalize(name)))
            })
            .filter(|(_, name)| !name.is_empty())
            .collect();
        Self { names }
    }

    #[must_use]
    pub fn identify(&self, lines: &[String]) -> Option<u32> {
        let joined = lines.windows(2).map(|pair| pair.join(" "));
        let candidates: Vec<Vec<char>> = lines
            .iter()
            .cloned()
            .chain(joined)
            .map(|text| normalize(&text))
            .filter(|text| !text.is_empty())
            .collect();
        let mut scores: BTreeMap<u32, f64> = BTreeMap::new();
        for (id, name) in &self.names {
            let best = candidates
                .iter()
                .map(|candidate| similarity(candidate, name))
                .filter(|score| *score >= MIN_SIMILARITY)
                .filter(|score| name.len() > SHORT_NAME_LEN || *score >= SHORT_NAME_MIN_SIMILARITY)
                .fold(0.0, f64::max);
            let entry = scores.entry(*id).or_default();
            *entry = entry.max(best);
        }
        let mut ranked: Vec<(u32, f64)> = scores.into_iter().filter(|(_, s)| *s > 0.0).collect();
        ranked.sort_by(|a, b| b.1.total_cmp(&a.1));
        let (id, best) = *ranked.first()?;
        let runner_up = ranked.get(1).map_or(0.0, |(_, score)| *score);
        (best >= 1.0 || runner_up <= best - MIN_MARGIN).then_some(id)
    }
}
