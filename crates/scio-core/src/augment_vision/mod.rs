pub mod lexicon;
pub mod locator;
pub mod title;
pub mod watch;

#[cfg(test)]
mod tests;

#[derive(Debug, Clone, Copy)]
pub struct Frame<'a> {
    pub width: usize,
    pub height: usize,
    pub bgra: &'a [u8],
}

impl Frame<'_> {
    pub(crate) fn luma(&self, x: usize, y: usize) -> u8 {
        let offset = (y * self.width + x) * 4;
        self.bgra
            .get(offset..offset + 3)
            .map_or(0, |px| bgr_luma(px[0], px[1], px[2]))
    }

    pub(crate) fn pixel_luma(px: [u8; 4]) -> u8 {
        bgr_luma(px[0], px[1], px[2])
    }

    #[must_use]
    pub const fn is_complete(&self) -> bool {
        self.width > 0 && self.bgra.len() >= self.width * self.height * 4
    }
}

fn bgr_luma(b: u8, g: u8, r: u8) -> u8 {
    let weighted = 77 * u32::from(r) + 150 * u32::from(g) + 29 * u32::from(b);
    u8::try_from(weighted >> 8).unwrap_or(u8::MAX)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GrayImage {
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<u8>,
}
