use super::Frame;

const HALF_WIDTH_PERMILLE: u32 = 620;
const LOCATOR_ROWS: (u32, u32) = (362, 378);
const TITLE_ROWS: (u32, u32) = (378, 428);
const REROLL_ROWS: (u32, u32) = (695, 705);
const DARK_AND_BORDER_LEVELS: [(u8, u8); 4] = [(90, 105), (75, 88), (60, 70), (120, 140)];
const RUN_WIDTH_PERMILLE: (usize, usize) = (200, 330);
const SPACING_PERMILLE: (usize, usize) = (280, 450);
const BRIDGE_PERMILLE: usize = 15;
const BORDER_SEARCH_PERMILLE: usize = 70;
const BORDER_PERMILLE: usize = 28;
const CENTER_TOLERANCE_PERMILLE: usize = 30;
const MAX_RUNS: usize = 10;
const HOVER_ROWS_PERMILLE: (usize, usize) = (150, 650);
const REROLL_X_OFFSET_PERMILLE: usize = 4;
const REROLL_HALF_WIDTH_PERMILLE: usize = 20;
const REROLL_MIN_WARMTH: i32 = 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Band {
    Locator,
    Title,
    Reroll,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Region {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CardSpan {
    pub left: usize,
    pub right: usize,
}

impl CardSpan {
    #[must_use]
    pub const fn center(self) -> usize {
        usize::midpoint(self.left, self.right)
    }

    #[must_use]
    pub const fn width(self) -> usize {
        self.right - self.left
    }
}

#[must_use]
pub fn band_region(band: Band, client_width: u32, client_height: u32) -> Region {
    let (top, bottom) = match band {
        Band::Locator => LOCATOR_ROWS,
        Band::Title => TITLE_ROWS,
        Band::Reroll => REROLL_ROWS,
    };
    let center = client_width / 2;
    let half = client_height * HALF_WIDTH_PERMILLE / 1000;
    let x = center.saturating_sub(half);
    let y = client_height * top / 1000;
    Region {
        x,
        y,
        width: (center + half).min(client_width) - x,
        height: (client_height * bottom / 1000).saturating_sub(y).max(1),
    }
}

struct Columns {
    dark: Vec<bool>,
    border: Vec<bool>,
}

fn classify_columns(frame: &Frame<'_>, (dark_level, border_level): (u8, u8)) -> Columns {
    let mut dark = vec![0_usize; frame.width];
    let mut border = vec![0_usize; frame.width];
    for row in frame.bgra.chunks_exact(frame.width * 4) {
        for (x, px) in row.as_chunks::<4>().0.iter().enumerate() {
            let level = Frame::pixel_luma(*px);
            dark[x] += usize::from(level < dark_level);
            border[x] += usize::from(level >= border_level);
        }
    }
    let majority = |counts: Vec<usize>| counts.into_iter().map(|n| n * 2 > frame.height).collect();
    Columns {
        dark: majority(dark),
        border: majority(border),
    }
}

fn dark_runs(dark: &[bool], height: usize) -> Vec<(usize, usize)> {
    let bridge = height * BRIDGE_PERMILLE / 1000;
    let mut runs: Vec<(usize, usize)> = Vec::new();
    for x in (0..dark.len()).filter(|x| dark[*x]) {
        match runs.last_mut() {
            Some(last) if x - last.1 <= bridge + 1 => last.1 = x,
            _ => runs.push((x, x)),
        }
    }
    runs
}

fn expand_to_border(border: &[bool], seed: (usize, usize), reach: usize) -> Option<(usize, usize)> {
    let is_border = |x: usize| border.get(x).copied().unwrap_or(false);
    let mut left = seed.0;
    while left > 0 && seed.0 - left < reach && !is_border(left - 1) {
        left -= 1;
    }
    let mut right = seed.1;
    while right - seed.1 < reach && !is_border(right + 1) && right + 1 < border.len() {
        right += 1;
    }
    (left > 0 && is_border(left - 1) && is_border(right + 1)).then_some((left, right))
}

fn card_runs(columns: &Columns, height: usize) -> Vec<CardSpan> {
    let reach = height * BORDER_SEARCH_PERMILLE / 1000;
    let widths = (
        height * RUN_WIDTH_PERMILLE.0 / 1000,
        height * RUN_WIDTH_PERMILLE.1 / 1000,
    );
    dark_runs(&columns.dark, height)
        .into_iter()
        .filter_map(|seed| expand_to_border(&columns.border, seed, reach))
        .filter(|(start, end)| (widths.0..=widths.1).contains(&(end + 1 - start)))
        .map(|(start, end)| CardSpan {
            left: start,
            right: end + 1,
        })
        .take(MAX_RUNS)
        .collect()
}

fn is_card_triple(cards: [CardSpan; 3], center: usize, height: usize) -> bool {
    let widths = cards.map(CardSpan::width);
    let (min_w, max_w) = (widths.into_iter().min(), widths.into_iter().max());
    let [first, second, third] = cards.map(CardSpan::center);
    let (gap_a, gap_b) = (second - first, third - second);
    let spacing_ok = [gap_a, gap_b].iter().all(|gap| {
        (height * SPACING_PERMILLE.0 / 1000..=height * SPACING_PERMILLE.1 / 1000).contains(gap)
    });
    max_w
        .zip(min_w)
        .is_some_and(|(max, min)| (max - min) * 10 <= max)
        && spacing_ok
        && gap_a.abs_diff(gap_b) * 20 <= gap_a.max(gap_b)
        && second.abs_diff(center) * 1000 <= height * CENTER_TOLERANCE_PERMILLE
}

#[must_use]
pub fn locate_cards(frame: &Frame<'_>, client_height: u32) -> Option<[CardSpan; 3]> {
    if !frame.is_complete() {
        return None;
    }
    let height = usize::try_from(client_height).ok()?;
    DARK_AND_BORDER_LEVELS
        .into_iter()
        .find_map(|levels| find_triple(&classify_columns(frame, levels), frame.width / 2, height))
}

fn find_triple(columns: &Columns, center: usize, height: usize) -> Option<[CardSpan; 3]> {
    let runs = card_runs(columns, height);
    for (i, first) in runs.iter().enumerate() {
        for (j, second) in runs.iter().enumerate().skip(i + 1) {
            for third in runs.iter().skip(j + 1) {
                let cards = [*first, *second, *third];
                if is_card_triple(cards, center, height) {
                    return Some(cards);
                }
            }
        }
    }
    None
}

#[must_use]
pub fn card_permille(span: CardSpan, origin_x: u32, client: (u32, u32)) -> (u16, u16) {
    let (width, height) = (
        usize::try_from(client.0).unwrap_or(1).max(1),
        usize::try_from(client.1).unwrap_or(0),
    );
    let center = usize::try_from(origin_x).unwrap_or(0) + span.center();
    let outer = span.width() + 2 * (height * BORDER_PERMILLE / 1000);
    let permille = |value: usize| u16::try_from(value * 1000 / width).unwrap_or(u16::MAX);
    (permille(center), permille(outer))
}

#[must_use]
pub fn hovered_card(
    cards: &[CardSpan; 3],
    cursor: (i64, i64),
    client_height: u32,
) -> Option<usize> {
    let height = i64::from(client_height);
    let margin = height * i64::try_from(BORDER_PERMILLE).unwrap_or(0) / 1000;
    let rows = (
        height * i64::try_from(HOVER_ROWS_PERMILLE.0).unwrap_or(0) / 1000,
        height * i64::try_from(HOVER_ROWS_PERMILLE.1).unwrap_or(0) / 1000,
    );
    if !(rows.0..=rows.1).contains(&cursor.1) {
        return None;
    }
    cards.iter().position(|card| {
        let left = i64::try_from(card.left).unwrap_or(0) - margin;
        let right = i64::try_from(card.right).unwrap_or(0) + margin;
        (left..right).contains(&cursor.0)
    })
}

#[must_use]
pub fn reroll_available(strip: &Frame<'_>, card: CardSpan, client_height: u32) -> bool {
    let height = usize::try_from(client_height).unwrap_or(0);
    let center = card.center() + height * REROLL_X_OFFSET_PERMILLE / 1000;
    let half = height * REROLL_HALF_WIDTH_PERMILLE / 1000;
    let xs = center.saturating_sub(half)..(center + half).min(strip.width);
    if !strip.is_complete() || xs.is_empty() {
        return false;
    }
    let (mut red, mut blue, mut count) = (0_i64, 0_i64, 0_i64);
    for y in 0..strip.height {
        for x in xs.clone() {
            let offset = (y * strip.width + x) * 4;
            if let Some(px) = strip.bgra.get(offset..offset + 3) {
                blue += i64::from(px[0]);
                red += i64::from(px[2]);
                count += 1;
            }
        }
    }
    count > 0 && (red - blue) >= i64::from(REROLL_MIN_WARMTH) * count
}
