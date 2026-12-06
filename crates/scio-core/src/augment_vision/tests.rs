use std::collections::BTreeMap;
use std::ops::Range;

use super::Frame;
use super::lexicon::{AugmentLexicon, parse_en_names};
use super::locator::{Band, CardSpan, band_region, hovered_card, locate_cards, reroll_available};
use super::title::{ocr_image, same_title, title_crop};
use super::watch::{AugmentWatch, Reading};
use crate::data::builtin::builtin_fallback_db;
use crate::data::types::AugmentPool;
use crate::state::OfferedCard;

const CLIENT: (u32, u32) = (1920, 1080);
const ROWS: usize = 17;

fn bgra_frame(w: usize, h: usize, level: u8) -> Vec<u8> {
    [level, level, level, 255].repeat(w * h)
}

fn paint(bgra: &mut [u8], w: usize, xs: Range<usize>, ys: Range<usize>, rgb: [u8; 3]) {
    for y in ys {
        for x in xs.clone() {
            let off = (y * w + x) * 4;
            bgra[off..off + 4].copy_from_slice(&[rgb[2], rgb[1], rgb[0], 255]);
        }
    }
}

fn band_with_cards(centers: &[usize]) -> (Vec<u8>, usize) {
    let w = band_region(Band::Locator, CLIENT.0, CLIENT.1).width as usize;
    let mut bgra = bgra_frame(w, ROWS, 40);
    for c in centers {
        paint(&mut bgra, w, c - 152..c - 130, 0..ROWS, [150; 3]);
        paint(&mut bgra, w, c - 130..c + 130, 0..ROWS, [10; 3]);
        paint(&mut bgra, w, c + 130..c + 152, 0..ROWS, [150; 3]);
    }
    (bgra, w)
}

fn centers_of(bgra: &[u8], width: usize) -> Option<[usize; 3]> {
    locate_cards(
        &Frame {
            width,
            height: ROWS,
            bgra,
        },
        CLIENT.1,
    )
    .map(|c| c.map(CardSpan::center))
}

#[test]
fn locator_hover_reroll_and_title_crops_match_geometry() {
    let (mut bgra, w) = band_with_cards(&[315, 670, 1025]);
    assert_eq!(centers_of(&bgra, w), Some([315, 670, 1025]));
    paint(&mut bgra, w, 700..712, 4..12, [230; 3]);
    assert!(centers_of(&bgra, w).is_some());
    let (two, tw) = band_with_cards(&[315, 670]);
    let (off, ow) = band_with_cards(&[200, 555, 910]);
    assert_eq!((centers_of(&two, tw), centers_of(&off, ow)), (None, None));

    let cards = [315, 670, 1025].map(|c| CardSpan {
        left: c - 130,
        right: c + 130,
    });
    assert_eq!(
        (
            hovered_card(&cards, (680, 500), CLIENT.1),
            hovered_card(&cards, (680, 760), CLIENT.1),
            hovered_card(&cards, (500, 500), CLIENT.1)
        ),
        (Some(1), None, None)
    );
    let mut rbgra = bgra_frame(1339, 10, 20);
    paint(&mut rbgra, 1339, 630..710, 0..10, [67, 49, 26]);
    let rframe = Frame {
        width: 1339,
        height: 10,
        bgra: &rbgra,
    };
    assert!(
        reroll_available(&rframe, cards[1], CLIENT.1)
            && !reroll_available(&rframe, cards[0], CLIENT.1)
    );
}

#[test]
fn title_crops_detect_text_changes_and_scale_for_ocr() {
    let span = CardSpan {
        left: 400,
        right: 660,
    };
    let mut tbgra = bgra_frame(1339, 54, 10);
    let empty = title_crop(
        &Frame {
            width: 1339,
            height: 54,
            bgra: &tbgra,
        },
        span,
        CLIENT.1,
    );
    paint(&mut tbgra, 1339, 480..580, 12..30, [235; 3]);
    let lit = title_crop(
        &Frame {
            width: 1339,
            height: 54,
            bgra: &tbgra,
        },
        span,
        CLIENT.1,
    );
    assert!(empty.is_some() && lit.is_some());
    if let Some((e, t)) = empty.zip(lit) {
        assert!(same_title(&e, &e) && !same_title(&e, &t));
        let img = ocr_image(&t, CLIENT.1);
        assert!(
            img.width == t.width * 3 + 24
                && img.pixels.first() == Some(&255)
                && img.pixels.iter().any(|&v| v < 40)
        );
    }
}

#[test]
fn lexicon_matches_noisy_names_in_both_languages_and_refuses_guesses() {
    let db = builtin_fallback_db();
    let en = BTreeMap::from([
        (1001, String::from("Tap Dancer")),
        (1002, String::from("Scoped Weapons")),
    ]);
    let lex = AugmentLexicon::new(&db, &en, AugmentPool::Mayhem);
    let arena = AugmentLexicon::new(&db, &en, AugmentPool::Arena);
    let id_of = |l: &AugmentLexicon, raw: &[&str]| {
        l.identify(&raw.iter().map(|s| String::from(*s)).collect::<Vec<_>>())
    };
    assert_eq!(id_of(&lex, &["Danseur de claquettes"]), Some(1001));
    assert_eq!(
        id_of(&lex, &["Danseur de c1aquettes", "Dégâts"]),
        Some(1001)
    );
    assert_eq!(
        (id_of(&lex, &["Tap Dancer"]), id_of(&arena, &["Tap Dancer"])),
        (Some(1001), None)
    );
    assert_eq!(
        (
            id_of(&lex, &["Armes à", "lunette"]),
            id_of(&lex, &["Scoped Weapon"])
        ),
        (Some(1002), Some(1002))
    );
    assert_eq!(
        (id_of(&lex, &["Gagnez 25 % de chances"]), id_of(&lex, &[])),
        (None, None)
    );
    assert_eq!(
        parse_en_names(r#"[{"id":7,"nameTRA":"Zap"},{"id":"x"}]"#),
        BTreeMap::new()
    );
    assert_eq!(
        parse_en_names(r#"[{"id":7,"nameTRA":"Zap"}]"#),
        BTreeMap::from([(7, String::from("Zap"))])
    );
}

fn see(watch: &mut AugmentWatch, ids: [Option<u32>; 3], hovered: Option<usize>) {
    let card = OfferedCard {
        center_permille: 500,
        width_permille: 167,
        reroll_available: true,
    };
    watch.observe(Some(Reading {
        ids,
        cards: [card; 3],
        hovered,
    }));
}

fn vanish(watch: &mut AugmentWatch) {
    for _ in 0..3 {
        assert!(watch.is_open());
        watch.observe(None);
    }
    assert!(!watch.is_open());
}

fn picked_ids(watch: &AugmentWatch) -> Vec<String> {
    watch
        .resolve(&builtin_fallback_db())
        .picked
        .into_iter()
        .map(|a| a.id)
        .collect()
}

#[test]
fn watch_tracks_rerolls_picks_by_hover_and_undoes_hidden_screens() {
    let db = builtin_fallback_db();
    let mut w = AugmentWatch::default();
    see(&mut w, [None; 3], None);
    assert!(!w.is_open());
    see(&mut w, [Some(1001), None, Some(1003)], None);
    let opened = w.resolve(&db);
    assert_eq!(
        (opened.offered.len(), opened.offered[1].name.as_str()),
        (3, "Lecture…")
    );
    see(&mut w, [Some(1001), None, Some(1003)], Some(0));
    assert_eq!(w.resolve(&db), opened);
    see(&mut w, [Some(1001), Some(1002), Some(1003)], Some(1));
    assert_eq!(w.resolve(&db).offered[1].id, "scoped_weapons");
    see(&mut w, [Some(1001), Some(1004), Some(1003)], None);
    assert_ne!(w.resolve(&db).offered[1].id, "scoped_weapons");
    w.observe(None);
    see(&mut w, [Some(1001), Some(1004), Some(1003)], Some(2));
    vanish(&mut w);
    assert_eq!(
        (w.resolve(&db).offered.len(), picked_ids(&w)),
        (0, vec![String::from("dual_wield")])
    );

    let mut w2 = AugmentWatch::default();
    let ids = [Some(1001), Some(1002), Some(1003)];
    see(&mut w2, ids, None);
    vanish(&mut w2);
    see(&mut w2, ids, None);
    assert_eq!(picked_ids(&w2).len(), 0);
    see(&mut w2, ids, Some(0));
    vanish(&mut w2);
    assert_eq!(picked_ids(&w2), ["tap_dancer"]);
    see(&mut w2, ids, None);
    assert_eq!(picked_ids(&w2).len(), 0);
    see(&mut w2, ids, Some(1));
    vanish(&mut w2);
    see(&mut w2, [Some(1004), Some(1005), None], None);
    assert_eq!(picked_ids(&w2), ["scoped_weapons"]);
}
