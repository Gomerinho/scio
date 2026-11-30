use super::matcher::{Frame, detect_offer};
use super::templates::{AugmentTemplates, IconTemplate};
use super::watch::AugmentWatch;
use crate::data::builtin::builtin_fallback_db;

const ICON_PX: usize = 64;
const FRAME_W: usize = 1920;
const FRAME_H: usize = 1080;

struct Lcg(u32);

impl Lcg {
    fn next_u8(&mut self) -> u8 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        self.0.to_be_bytes()[0]
    }
}

fn synthetic_icon(seed: u32) -> Vec<u8> {
    let mut rng = Lcg(seed);
    let palette: Vec<[u8; 3]> = (0..16)
        .map(|_| [rng.next_u8(), rng.next_u8(), rng.next_u8()])
        .collect();
    let mut rgba = vec![0_u8; ICON_PX * ICON_PX * 4];
    let half = ICON_PX / 2;
    for y in 0..ICON_PX {
        for x in 0..ICON_PX {
            let (dx, dy) = (x.abs_diff(half), y.abs_diff(half));
            if dx * dx + dy * dy > (half - 4) * (half - 4) {
                continue;
            }
            let color = palette[(y / 16) * 4 + x / 16];
            rgba[(y * ICON_PX + x) * 4..(y * ICON_PX + x) * 4 + 4]
                .copy_from_slice(&[color[0], color[1], color[2], 255]);
        }
    }
    rgba
}

fn background() -> Vec<u8> {
    let mut rng = Lcg(7);
    let mut bgra = vec![0_u8; FRAME_W * FRAME_H * 4];
    for px in bgra.as_chunks_mut::<4>().0 {
        let noise = rng.next_u8() / 8;
        *px = [40 + noise, 30 + noise, 25 + noise, 255];
    }
    bgra
}

fn paint_icon(bgra: &mut [u8], icon: &[u8], center: (usize, usize), size: usize) {
    for y in 0..size {
        for x in 0..size {
            let src = ((y * ICON_PX / size) * ICON_PX + x * ICON_PX / size) * 4;
            if icon[src + 3] == 0 {
                continue;
            }
            let dst = ((center.1 - size / 2 + y) * FRAME_W + center.0 - size / 2 + x) * 4;
            bgra[dst..dst + 4].copy_from_slice(&[icon[src + 2], icon[src + 1], icon[src], 255]);
        }
    }
}

fn templates(ids: impl Iterator<Item = u32>) -> (Vec<Vec<u8>>, Vec<IconTemplate>) {
    let ids: Vec<u32> = ids.collect();
    let icons: Vec<Vec<u8>> = ids.iter().map(|id| synthetic_icon(id * 97 + 3)).collect();
    let templates = icons
        .iter()
        .zip(&ids)
        .filter_map(|(rgba, id)| IconTemplate::from_rgba(ICON_PX, ICON_PX, rgba, vec![*id]))
        .collect();
    (icons, templates)
}

#[test]
fn detects_three_cards_then_tracks_them_without_full_search() {
    let (icons, templates) = templates(0..40);
    assert_eq!(templates.len(), 40);
    let mut bgra = background();
    for (slot, icon) in [5_usize, 17, 31].into_iter().enumerate() {
        paint_icon(&mut bgra, &icons[icon], (630 + slot * 330, 420), 118);
    }
    let frame = Frame {
        width: FRAME_W,
        height: FRAME_H,
        bgra: &bgra,
    };

    let found = detect_offer(&frame, &templates, None, true);
    assert_eq!(found.slots, [Some(5), Some(17), Some(31)]);
    assert!(found.layout.is_some());

    let tracked = detect_offer(&frame, &templates, found.layout, false);
    assert_eq!(tracked.slots, found.slots);

    let empty = background();
    let cleared = Frame {
        width: FRAME_W,
        height: FRAME_H,
        bgra: &empty,
    };
    assert_eq!(
        detect_offer(&cleared, &templates, found.layout, true).slots,
        [None; 3]
    );
}

fn walk_two_choices(watch: &mut AugmentWatch) {
    assert!(watch.capture_interval(3, 5).is_some());
    assert!(watch.observe([Some(1), Some(2), Some(3)]));
    assert!(!watch.observe([Some(1), Some(2), Some(3)]));
    assert!(!watch.observe([None, Some(2), None]));
    assert!(!watch.observe([None; 3]));
    assert!(watch.observe([None; 3]));

    assert_eq!(watch.capture_interval(6, 200), None);
    assert!(watch.capture_interval(7, 400).is_some());

    assert!(watch.observe([Some(4), Some(5), Some(6)]));
    assert!(watch.observe([Some(4), Some(9), Some(6)]));
    assert!(watch.capture_interval(7, 560).is_some());
    let _ = watch.observe([None; 3]);
    assert!(watch.observe([None; 3]));
    assert!(watch.capture_interval(7, 600).is_some());
    assert_eq!(watch.capture_interval(7, 800), None);
}

#[test]
fn rerolled_card_updates_offer_even_when_another_card_is_unreadable() {
    let mut watch = AugmentWatch::default();
    assert!(watch.observe([Some(1), Some(2), Some(3)]));
    assert!(!watch.observe([Some(1), None, Some(3)]));
    assert!(watch.observe([Some(1), Some(9), None]));
    assert!(!watch.observe([Some(1), Some(9), Some(3)]));
    assert!(watch.observe([Some(7), Some(9), Some(3)]));
}

#[test]
fn watch_records_lone_remaining_card_as_pick_and_waits_for_next_level() {
    let db = builtin_fallback_db();
    let templates = AugmentTemplates {
        patch: db.patch.clone(),
        icons: templates(db.augments.keys().copied()).1,
    };
    let mut first_offer = AugmentWatch::default();
    assert!(first_offer.observe([Some(1), Some(2), Some(3)]));
    assert_eq!(first_offer.resolve(&templates, &db).0.len(), 3);

    let mut watch = AugmentWatch::default();
    walk_two_choices(&mut watch);
    let (offered, picked) = watch.resolve(&templates, &db);
    assert_eq!(offered.len(), 0);
    let picked: Vec<_> = picked.into_iter().map(|aug| aug.name).collect();
    let expected: Vec<_> = templates
        .augment(2, &db)
        .map(|aug| aug.name)
        .into_iter()
        .collect();
    assert_eq!(picked, expected);
}
