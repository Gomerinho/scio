use std::collections::BTreeMap;
use std::fs;
use std::io::Cursor;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::data::types::{AugmentEntry, AugmentRarity, PatchDatabase};
use crate::error::CoreError;
use crate::http::ReqwestHttpClient;
use crate::meta::mayhem::SHARED_ICON_SEPARATOR;
use crate::state::MayhemAugmentSnapshot;
use crate::write_atomic;

pub const GRID: usize = 12;
pub const CELLS: usize = GRID * GRID;
const MIN_COVERAGE: f64 = 0.1;
const DUPLICATE_TOLERANCE: f64 = 4.0;
const MAX_MISSING_ICONS: usize = 2;
const CACHE_FILE: &str = "augment_icons_v2.json";
const CDRAGON_ASSET_BASE: &str =
    "https://raw.communitydragon.org/latest/plugins/rcp-be-lol-game-data/global/default/";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IconTemplate {
    pub augment_ids: Vec<u32>,
    pub(crate) color: Vec<[f64; 3]>,
    pub(crate) uncovered: Vec<f64>,
    pub(crate) color_sq: f64,
    pub(crate) uncovered_sq: f64,
    pub(crate) uncovered_color: [f64; 3],
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct AugmentTemplates {
    pub patch: String,
    pub icons: Vec<IconTemplate>,
}

pub(crate) fn count_f64(count: usize) -> f64 {
    f64::from(u32::try_from(count).unwrap_or(u32::MAX))
}

fn premultiplied_cell(
    width: usize,
    rgba: &[u8],
    xs: (usize, usize),
    ys: (usize, usize),
) -> Option<([f64; 3], f64)> {
    let mut color = [0_u64; 3];
    let mut alpha = 0_u64;
    let mut count = 0_u32;
    for y in ys.0..ys.1 {
        for x in xs.0..xs.1 {
            let offset = (y * width + x) * 4;
            let [r, g, b, a] = <[u8; 4]>::try_from(rgba.get(offset..offset + 4)?).ok()?;
            let weight = u64::from(a);
            alpha += weight;
            for (sum, value) in color.iter_mut().zip([r, g, b]) {
                *sum += weight * u64::from(value);
            }
            count += 1;
        }
    }
    let scale = f64::from(count) * 255.0;
    let to_f64 = |value: u64| f64::from(u32::try_from(value).unwrap_or(u32::MAX));
    Some((
        color.map(|sum| to_f64(sum) / scale),
        1.0 - to_f64(alpha) / scale,
    ))
}

impl IconTemplate {
    #[must_use]
    pub fn from_rgba(
        width: usize,
        height: usize,
        rgba: &[u8],
        augment_ids: Vec<u32>,
    ) -> Option<Self> {
        if width < GRID || height < GRID || rgba.len() < width * height * 4 {
            return None;
        }
        let mut color = Vec::with_capacity(CELLS);
        let mut uncovered = Vec::with_capacity(CELLS);
        for idx in 0..CELLS {
            let (gy, gx) = (idx / GRID, idx % GRID);
            let xs = (gx * width / GRID, (gx + 1) * width / GRID);
            let ys = (gy * height / GRID, (gy + 1) * height / GRID);
            let (cell_color, cell_uncovered) = premultiplied_cell(width, rgba, xs, ys)?;
            color.push(cell_color);
            uncovered.push(cell_uncovered);
        }
        let coverage = uncovered.iter().map(|u| 1.0 - u).sum::<f64>() / count_f64(CELLS);
        let mut uncovered_color = [0.0; 3];
        for (cell, u) in color.iter().zip(&uncovered) {
            for (acc, value) in uncovered_color.iter_mut().zip(cell) {
                *acc = u.mul_add(*value, *acc);
            }
        }
        (coverage >= MIN_COVERAGE).then(|| Self {
            augment_ids,
            color_sq: color.as_flattened().iter().map(|v| v * v).sum(),
            uncovered_sq: uncovered.iter().map(|u| u * u).sum(),
            uncovered_color,
            color,
            uncovered,
        })
    }
}

fn same_icon(a: &IconTemplate, b: &IconTemplate) -> bool {
    let colors_match = a
        .color
        .as_flattened()
        .iter()
        .zip(b.color.as_flattened())
        .all(|(x, y)| (x - y).abs() <= DUPLICATE_TOLERANCE);
    colors_match
        && a.uncovered
            .iter()
            .zip(&b.uncovered)
            .all(|(x, y)| (x - y).abs() * 255.0 <= DUPLICATE_TOLERANCE)
}

fn merge_duplicates(icons: Vec<IconTemplate>) -> Vec<IconTemplate> {
    let mut unique: Vec<IconTemplate> = Vec::with_capacity(icons.len());
    for icon in icons {
        match unique.iter_mut().find(|kept| same_icon(kept, &icon)) {
            Some(kept) => kept.augment_ids.extend(icon.augment_ids),
            None => unique.push(icon),
        }
    }
    unique
}

fn decode_png_rgba(bytes: &[u8]) -> Option<(usize, usize, Vec<u8>)> {
    let mut decoder = png::Decoder::new(Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().ok()?;
    let mut buf = vec![0; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut buf).ok()?;
    let raw = buf.get(..info.buffer_size())?;
    let rgba: Vec<u8> = match info.color_type {
        png::ColorType::Rgba => raw.to_vec(),
        png::ColorType::Rgb => raw
            .as_chunks::<3>()
            .0
            .iter()
            .flat_map(|&[r, g, b]| [r, g, b, 255])
            .collect(),
        png::ColorType::GrayscaleAlpha => raw
            .as_chunks::<2>()
            .0
            .iter()
            .flat_map(|&[g, a]| [g, g, g, a])
            .collect(),
        png::ColorType::Grayscale => raw.iter().flat_map(|g| [*g, *g, *g, 255]).collect(),
        png::ColorType::Indexed => return None,
    };
    Some((
        usize::try_from(info.width).ok()?,
        usize::try_from(info.height).ok()?,
        rgba,
    ))
}

fn large_icon_path(entry: &AugmentEntry) -> Option<String> {
    if !entry.is_aram_mayhem {
        return None;
    }
    if !entry.icon_large.is_empty() {
        return Some(entry.icon_large.clone());
    }
    (!entry.icon.is_empty()).then(|| entry.icon.replace("_small.png", "_large.png"))
}

fn icon_groups(db: &PatchDatabase) -> BTreeMap<String, Vec<u32>> {
    let mut groups: BTreeMap<String, Vec<u32>> = BTreeMap::new();
    for entry in db.augments.values() {
        if let Some(path) = large_icon_path(entry) {
            groups.entry(path).or_default().push(entry.id);
        }
    }
    groups
}

const fn rarity_label(rarity: AugmentRarity) -> &'static str {
    match rarity {
        AugmentRarity::Prismatic => "Prismatique",
        AugmentRarity::Gold => "Or",
        AugmentRarity::Silver => "Argent",
    }
}

impl AugmentTemplates {
    pub async fn load_or_build(
        cache_dir: &Path,
        db: &PatchDatabase,
        http: &ReqwestHttpClient,
    ) -> Result<Self, CoreError> {
        let cache_path = cache_dir.join(CACHE_FILE);
        if let Some(cached) = fs::read_to_string(&cache_path)
            .ok()
            .and_then(|raw| serde_json::from_str::<Self>(&raw).ok())
            .filter(|cached| cached.patch == db.patch && !cached.icons.is_empty())
        {
            return Ok(cached);
        }
        let mut downloads = Vec::new();
        for (path, augment_ids) in icon_groups(db) {
            let url = format!("{CDRAGON_ASSET_BASE}{path}");
            downloads.push((augment_ids, http.get_bytes(&url).await.ok()));
        }
        let (built, complete) = Self::assemble(db.patch.clone(), downloads)?;
        if complete {
            write_atomic(&cache_path, &serde_json::to_string(&built)?)?;
        }
        Ok(built)
    }

    fn assemble(
        patch: String,
        downloads: Vec<(Vec<u32>, Option<Vec<u8>>)>,
    ) -> Result<(Self, bool), CoreError> {
        let missing = downloads
            .iter()
            .filter(|(_, bytes)| bytes.is_none())
            .count();
        let icons: Vec<IconTemplate> = downloads
            .into_iter()
            .filter_map(|(augment_ids, bytes)| {
                let (width, height, rgba) = decode_png_rgba(&bytes?)?;
                IconTemplate::from_rgba(width, height, &rgba, augment_ids)
            })
            .collect();
        if icons.is_empty() {
            return Err(CoreError::InvalidPayload {
                source_name: "augment-icons",
                reason: String::from("aucune icône d'augment exploitable"),
            });
        }
        let built = Self {
            patch,
            icons: merge_duplicates(icons),
        };
        Ok((built, missing <= MAX_MISSING_ICONS))
    }

    #[must_use]
    pub fn augment(&self, icon: usize, db: &PatchDatabase) -> Option<MayhemAugmentSnapshot> {
        let entries: Vec<&AugmentEntry> = self
            .icons
            .get(icon)?
            .augment_ids
            .iter()
            .filter_map(|id| db.augments.get(id))
            .collect();
        let (first, others) = entries.split_first()?;
        let summary = if others.is_empty() {
            first.description.clone()
        } else {
            String::from("Icône partagée par plusieurs augments : corrige en mode interactif")
        };
        Some(MayhemAugmentSnapshot {
            id: first.api_name.clone(),
            name: entries
                .iter()
                .map(|entry| entry.name.as_str())
                .collect::<Vec<_>>()
                .join(SHARED_ICON_SEPARATOR),
            tier: String::from(rarity_label(first.rarity)),
            summary,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::AugmentTemplates;

    fn png(seed: u8) -> Vec<u8> {
        let mut rgba = Vec::with_capacity(32 * 32 * 4);
        for y in 0..32_u8 {
            for x in 0..32_u8 {
                rgba.extend([seed.wrapping_mul(x), seed.wrapping_add(y), x ^ y, 255]);
            }
        }
        let mut bytes = Vec::new();
        let mut encoder = png::Encoder::new(&mut bytes, 32, 32);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let written = encoder
            .write_header()
            .and_then(|mut writer| writer.write_image_data(&rgba));
        assert!(written.is_ok());
        bytes
    }

    #[test]
    fn assemble_merges_identical_icons_and_refuses_cache_when_downloads_fail() {
        let downloads = vec![
            (vec![1], Some(png(3))),
            (vec![2], Some(png(3))),
            (vec![3], Some(png(7))),
            (vec![4], None),
        ];
        let merged = AugmentTemplates::assemble(String::from("16.23.1"), downloads)
            .ok()
            .map(|(built, complete)| {
                let ids: Vec<Vec<u32>> = built
                    .icons
                    .into_iter()
                    .map(|icon| icon.augment_ids)
                    .collect();
                (complete, ids)
            });
        assert_eq!(merged, Some((true, vec![vec![1, 2], vec![3]])));

        let flaky = (0..4)
            .map(|id| (vec![id], None))
            .chain([(vec![9], Some(png(5)))])
            .collect();
        let cached = AugmentTemplates::assemble(String::from("16.23.1"), flaky)
            .ok()
            .map(|(_, complete)| complete);
        assert_eq!(cached, Some(false));
    }
}
