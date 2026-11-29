use crate::augment_vision::templates::{CELLS, GRID, IconTemplate, count_f64};

type Signature = [[f64; 3]; CELLS];

const WORK_HEIGHT: usize = 540;
const MIN_ICON: usize = 24;
const SEED_COUNT: usize = 5;
const REFINE_SHIFT: usize = 3;
const REFINE_PASSES: usize = 3;
const TRACK_SHIFT: usize = 6;
const SPACING_STEP: usize = 4;
// shortcut: seuils validés sur rendus synthétiques des vraies icônes, les ajuster avec des captures réelles de l'écran de choix Mayhem
const MIN_SCORE: f64 = 0.85;
const MIN_RESIDUAL_RATIO: f64 = 1.5;
const MIN_GAIN: f64 = 0.5;
const MAX_GAIN: f64 = 2.0;

#[derive(Debug, Clone, Copy)]
pub struct Frame<'a> {
    pub width: usize,
    pub height: usize,
    pub bgra: &'a [u8],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CardLayout {
    frame: (usize, usize),
    cx: usize,
    cy: usize,
    size: usize,
    spacing: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Detection {
    pub layout: Option<CardLayout>,
    pub slots: [Option<usize>; 3],
}

#[derive(Debug, Clone, Copy)]
struct Hit {
    icon: usize,
    score: f64,
    runner_up: f64,
}

impl Hit {
    fn accepted(self) -> bool {
        self.score >= MIN_SCORE && 1.0 - self.runner_up >= MIN_RESIDUAL_RATIO * (1.0 - self.score)
    }
}

#[derive(Debug, Clone, Copy)]
struct Probe {
    cx: usize,
    cy: usize,
    size: usize,
    hit: Hit,
}

struct Integral {
    width: usize,
    height: usize,
    sums: Vec<[u32; 3]>,
}

fn downsampled_rgb(frame: &Frame<'_>, factor: usize, x: usize, y: usize) -> [u32; 3] {
    let mut acc = [0_u32; 3];
    for sy in y * factor..(y + 1) * factor {
        for sx in x * factor..(x + 1) * factor {
            let offset = (sy * frame.width + sx) * 4;
            if let Some([b, g, r]) = frame
                .bgra
                .get(offset..offset + 3)
                .and_then(|px| <[u8; 3]>::try_from(px).ok())
            {
                acc[0] += u32::from(r);
                acc[1] += u32::from(g);
                acc[2] += u32::from(b);
            }
        }
    }
    let area = u32::try_from(factor * factor).unwrap_or(1);
    acc.map(|sum| sum / area)
}

impl Integral {
    fn from_frame(frame: &Frame<'_>) -> Option<Self> {
        let factor = (frame.height / WORK_HEIGHT).max(1);
        let width = frame.width / factor;
        let height = frame.height / factor;
        if width < MIN_ICON
            || height < MIN_ICON
            || frame.bgra.len() < frame.width * frame.height * 4
        {
            return None;
        }
        let stride = width + 1;
        let mut sums = vec![[0_u32; 3]; stride * (height + 1)];
        for y in 0..height {
            let mut row = [0_u32; 3];
            for x in 0..width {
                let px = downsampled_rgb(frame, factor, x, y);
                let above = sums[y * stride + x + 1];
                for c in 0..3 {
                    row[c] += px[c];
                    sums[(y + 1) * stride + x + 1][c] = above[c] + row[c];
                }
            }
        }
        Some(Self {
            width,
            height,
            sums,
        })
    }

    fn mean(&self, xs: (usize, usize), ys: (usize, usize)) -> [f64; 3] {
        let stride = self.width + 1;
        let at = |x: usize, y: usize| self.sums[y * stride + x];
        let (a, b, c, d) = (
            at(xs.0, ys.0),
            at(xs.1, ys.0),
            at(xs.0, ys.1),
            at(xs.1, ys.1),
        );
        let area = f64::from(u32::try_from((xs.1 - xs.0) * (ys.1 - ys.0)).unwrap_or(u32::MAX));
        [0, 1, 2].map(|k| f64::from(d[k] + a[k] - b[k] - c[k]) / area)
    }

    fn signature(&self, cx: usize, cy: usize, size: usize) -> Option<Signature> {
        let x0 = cx.checked_sub(size / 2)?;
        let y0 = cy.checked_sub(size / 2)?;
        if size < MIN_ICON || x0 + size > self.width || y0 + size > self.height {
            return None;
        }
        let mut sig = [[0.0; 3]; CELLS];
        for (idx, cell) in sig.iter_mut().enumerate() {
            let (gy, gx) = (idx / GRID, idx % GRID);
            let xs = (x0 + gx * size / GRID, x0 + (gx + 1) * size / GRID);
            let ys = (y0 + gy * size / GRID, y0 + (gy + 1) * size / GRID);
            *cell = self.mean(xs, ys);
        }
        Some(sig)
    }
}

struct Observed {
    cells: Signature,
    sum: [f64; 3],
    sum_sq: f64,
}

impl Observed {
    fn new(cells: &Signature) -> Self {
        let mut sum = [0.0; 3];
        let mut sum_sq = 0.0;
        for cell in cells {
            for (acc, value) in sum.iter_mut().zip(cell) {
                *acc += value;
                sum_sq = value.mul_add(*value, sum_sq);
            }
        }
        Self {
            cells: *cells,
            sum,
            sum_sq,
        }
    }
}

fn dot3(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0].mul_add(b[0], a[1].mul_add(b[1], a[2] * b[2]))
}

fn score(obs: &Observed, icon: &IconTemplate) -> f64 {
    let mut cross = 0.0;
    let mut uncovered_obs = [0.0; 3];
    for ((cell, expected), u) in obs.cells.iter().zip(&icon.color).zip(&icon.uncovered) {
        cross += dot3(*cell, *expected);
        for (acc, value) in uncovered_obs.iter_mut().zip(cell) {
            *acc = u.mul_add(*value, *acc);
        }
    }
    let uu = icon.uncovered_sq.max(f64::EPSILON);
    let um = icon.uncovered_color;
    let explained = icon.color_sq - dot3(um, um) / uu;
    if explained <= f64::EPSILON {
        return 0.0;
    }
    let gain = (cross - dot3(uncovered_obs, um) / uu) / explained;
    if !(MIN_GAIN..=MAX_GAIN).contains(&gain) {
        return 0.0;
    }
    let background = [0, 1, 2].map(|c| gain.mul_add(-um[c], uncovered_obs[c]) / uu);
    let fitted = gain.mul_add(cross, dot3(background, uncovered_obs));
    let total = obs.sum_sq - dot3(obs.sum, obs.sum) / count_f64(CELLS);
    if total <= f64::EPSILON {
        0.0
    } else {
        1.0 - (obs.sum_sq - fitted) / total
    }
}

fn rank(sig: &Observed, icons: &[IconTemplate]) -> Option<Hit> {
    let mut best: Option<(usize, f64)> = None;
    let mut second = -1.0_f64;
    for (idx, icon) in icons.iter().enumerate() {
        let value = score(sig, icon);
        match best {
            Some((_, top)) if value <= top => second = second.max(value),
            _ => {
                second = second.max(best.map_or(-1.0, |(_, top)| top));
                best = Some((idx, value));
            }
        }
    }
    best.map(|(icon, value)| Hit {
        icon,
        score: value,
        runner_up: second,
    })
}

fn probe(
    img: &Integral,
    icons: &[IconTemplate],
    pos: (usize, usize),
    size: usize,
) -> Option<Probe> {
    let hit = rank(&Observed::new(&img.signature(pos.0, pos.1, size)?), icons)?;
    Some(Probe {
        cx: pos.0,
        cy: pos.1,
        size,
        hit,
    })
}

fn coarse_seeds(img: &Integral, icons: &[IconTemplate]) -> Vec<Probe> {
    let cx = img.width / 2;
    let mut probes = Vec::new();
    let mut size = MIN_ICON;
    while size <= img.height * 3 / 10 {
        for cy in (img.height / 10..=img.height * 3 / 4).step_by((size / 6).max(2)) {
            probes.extend(probe(img, icons, (cx, cy), size));
        }
        size += (size / 8).max(2);
    }
    probes.sort_by(|a, b| b.hit.score.total_cmp(&a.hit.score));
    let mut seeds: Vec<Probe> = Vec::new();
    for candidate in probes {
        if seeds.len() == SEED_COUNT {
            break;
        }
        if seeds
            .iter()
            .all(|seed| seed.cy.abs_diff(candidate.cy) > seed.size / 2)
        {
            seeds.push(candidate);
        }
    }
    seeds
}

fn around(center: usize, shift: usize, step: usize) -> impl Iterator<Item = usize> {
    (center.saturating_sub(shift)..=center + shift).step_by(step)
}

fn refine_once(img: &Integral, icons: &[IconTemplate], seed: Probe) -> Option<Probe> {
    let template = icons.get(seed.hit.icon)?;
    let slack = (seed.size / 8).max(2);
    let mut best = (f64::MIN, seed.cx, seed.cy, seed.size);
    for size in around(seed.size, slack, 1) {
        for cy in around(seed.cy, REFINE_SHIFT, 1) {
            for cx in around(seed.cx, REFINE_SHIFT, 1) {
                let value = img
                    .signature(cx, cy, size)
                    .map_or(f64::MIN, |sig| score(&Observed::new(&sig), template));
                if value > best.0 {
                    best = (value, cx, cy, size);
                }
            }
        }
    }
    probe(img, icons, (best.1, best.2), best.3)
}

fn refine(img: &Integral, icons: &[IconTemplate], seed: Probe) -> Option<Probe> {
    let mut current = seed;
    for _ in 0..REFINE_PASSES {
        let next = refine_once(img, icons, current)?;
        if (next.cx, next.cy, next.size) == (current.cx, current.cy, current.size) {
            return Some(next);
        }
        current = next;
    }
    Some(current)
}

fn side_fit(
    img: &Integral,
    icons: &[IconTemplate],
    center: Probe,
    spacing: usize,
) -> Option<(f64, Hit, Hit)> {
    let left = probe(
        img,
        icons,
        (center.cx.checked_sub(spacing)?, center.cy),
        center.size,
    )?;
    let right = probe(img, icons, (center.cx + spacing, center.cy), center.size)?;
    Some((left.hit.score.min(right.hit.score), left.hit, right.hit))
}

fn best_spacing(
    img: &Integral,
    icons: &[IconTemplate],
    center: Probe,
    spacings: impl Iterator<Item = usize>,
) -> Option<(usize, (f64, Hit, Hit))> {
    spacings
        .filter_map(|spacing| side_fit(img, icons, center, spacing).map(|fit| (spacing, fit)))
        .max_by(|a, b| a.1.0.total_cmp(&b.1.0))
}

fn find_spacing(
    img: &Integral,
    icons: &[IconTemplate],
    center: Probe,
) -> Option<(usize, [Hit; 3])> {
    let min_spacing = center.size + center.size / 10;
    let max_spacing = center.cx.min(img.width - center.cx);
    let coarse = (min_spacing..=max_spacing).step_by(SPACING_STEP);
    let (rough, _) = best_spacing(img, icons, center, coarse)?;
    let fine = around(rough, SPACING_STEP - 1, 1).filter(|spacing| *spacing >= min_spacing);
    let (spacing, (_, left, right)) = best_spacing(img, icons, center, fine)?;
    let hits = [left, center.hit, right];
    hits.iter()
        .all(|hit| hit.accepted())
        .then_some((spacing, hits))
}

fn calibrate(img: &Integral, icons: &[IconTemplate], frame: (usize, usize)) -> Option<Detection> {
    coarse_seeds(img, icons).into_iter().find_map(|seed| {
        let center = refine(img, icons, seed).filter(|probe| probe.hit.accepted())?;
        let (spacing, hits) = find_spacing(img, icons, center)?;
        Some(Detection {
            layout: Some(CardLayout {
                frame,
                cx: center.cx,
                cy: center.cy,
                size: center.size,
                spacing,
            }),
            slots: hits.map(|hit| Some(hit.icon)),
        })
    })
}

fn track_slot(
    img: &Integral,
    icons: &[IconTemplate],
    layout: CardLayout,
    cx: usize,
) -> Option<usize> {
    let scale = (layout.size / 16).max(1);
    let mut best: Option<Hit> = None;
    for size in [layout.size - scale, layout.size, layout.size + scale] {
        for cy in around(layout.cy, TRACK_SHIFT, 2) {
            if let Some(found) = probe(img, icons, (cx, cy), size)
                && best.is_none_or(|top| found.hit.score > top.score)
            {
                best = Some(found.hit);
            }
        }
    }
    best.filter(|hit| hit.accepted()).map(|hit| hit.icon)
}

fn track(img: &Integral, icons: &[IconTemplate], layout: CardLayout) -> [Option<usize>; 3] {
    [
        layout.cx.checked_sub(layout.spacing),
        Some(layout.cx),
        Some(layout.cx + layout.spacing),
    ]
    .map(|cx| cx.and_then(|x| track_slot(img, icons, layout, x)))
}

#[must_use]
pub fn detect_offer(
    frame: &Frame<'_>,
    icons: &[IconTemplate],
    layout: Option<CardLayout>,
    allow_search: bool,
) -> Detection {
    let dims = (frame.width, frame.height);
    let layout = layout.filter(|known| known.frame == dims);
    let none = Detection {
        layout,
        slots: [None; 3],
    };
    let Some(img) = Integral::from_frame(frame) else {
        return none;
    };
    let tracked = layout.map_or(none, |known| Detection {
        layout,
        slots: track(&img, icons, known),
    });
    if tracked.slots.iter().all(Option::is_some) || !allow_search {
        return tracked;
    }
    calibrate(&img, icons, dims).unwrap_or(tracked)
}
