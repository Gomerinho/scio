use super::{Frame, GrayImage};
use crate::augment_vision::locator::CardSpan;

const INSET_PERMILLE: usize = 12;
const REFERENCE_SCALE_HEIGHT: usize = 3240;
const MAX_SCALE: usize = 4;
const MARGIN_PX: usize = 12;
const CHANGED_PIXEL_DELTA: u8 = 64;
const CHANGED_PIXEL_PERCENT: usize = 1;

#[must_use]
pub fn title_crop(strip: &Frame<'_>, card: CardSpan, client_height: u32) -> Option<GrayImage> {
    let inset = usize::try_from(client_height).ok()? * INSET_PERMILLE / 1000;
    let (left, right) = (card.left + inset, card.right.checked_sub(inset)?);
    if !strip.is_complete() || left >= right || right > strip.width {
        return None;
    }
    let pixels = (0..strip.height)
        .flat_map(|y| (left..right).map(move |x| (x, y)))
        .map(|(x, y)| strip.luma(x, y))
        .collect();
    Some(GrayImage {
        width: right - left,
        height: strip.height,
        pixels,
    })
}

#[must_use]
pub fn same_title(a: &GrayImage, b: &GrayImage) -> bool {
    let changed = a
        .pixels
        .iter()
        .zip(&b.pixels)
        .filter(|(x, y)| x.abs_diff(**y) > CHANGED_PIXEL_DELTA)
        .count();
    (a.width, a.height) == (b.width, b.height)
        && changed * 100 < a.pixels.len() * CHANGED_PIXEL_PERCENT
}

fn interpolate(src: &GrayImage, scale: usize, x: usize, y: usize) -> u8 {
    let position = |out: usize, len: usize| {
        ((2 * out + 1) * 128 / scale)
            .saturating_sub(128)
            .min((len - 1) * 256)
    };
    let (fx, fy) = (position(x, src.width), position(y, src.height));
    let (x0, y0, wx, wy) = (fx >> 8, fy >> 8, fx & 255, fy & 255);
    let at = |dx: usize, dy: usize| {
        let (px, py) = ((x0 + dx).min(src.width - 1), (y0 + dy).min(src.height - 1));
        src.pixels
            .get(py * src.width + px)
            .copied()
            .map_or(0, usize::from)
    };
    let top = at(0, 0) * (256 - wx) + at(1, 0) * wx;
    let bottom = at(0, 1) * (256 - wx) + at(1, 1) * wx;
    u8::try_from((top * (256 - wy) + bottom * wy) >> 16).unwrap_or(u8::MAX)
}

#[must_use]
pub fn ocr_image(crop: &GrayImage, client_height: u32) -> GrayImage {
    let height = usize::try_from(client_height).unwrap_or(1).max(1);
    let scale = ((REFERENCE_SCALE_HEIGHT + height / 2) / height).clamp(1, MAX_SCALE);
    let inverted = GrayImage {
        width: crop.width,
        height: crop.height,
        pixels: crop.pixels.iter().map(|level| u8::MAX - level).collect(),
    };
    let (width, rows) = (
        inverted.width * scale + 2 * MARGIN_PX,
        inverted.height * scale + 2 * MARGIN_PX,
    );
    let mut pixels = vec![u8::MAX; width * rows];
    let complete = inverted.width > 0 && inverted.pixels.len() >= inverted.width * inverted.height;
    if complete && inverted.height > 0 {
        for y in 0..inverted.height * scale {
            for x in 0..inverted.width * scale {
                pixels[(y + MARGIN_PX) * width + x + MARGIN_PX] =
                    interpolate(&inverted, scale, x, y);
            }
        }
    }
    GrayImage {
        width,
        height: rows,
        pixels,
    }
}
