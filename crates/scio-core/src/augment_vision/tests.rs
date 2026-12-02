use std::collections::BTreeMap;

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

fn bgra_frame(width: usize, height: usize, level: u8) -> Vec<u8> {
    [level, level, level, 255].repeat(width * height)
}

fn paint(
    bgra: &mut [u8],
    width: usize,
    xs: std::ops::Range<usize>,
    rows: std::ops::Range<usize>,
    rgb: [u8; 3],
) {
    for y in rows {
        for x in xs.clone() {
            let offset = (y * width + x) * 4;
            bgra[offset..offset + 4].copy_from_slice(&[rgb[2], rgb[1], rgb[0], 255]);
        }
    }
}

fn band_with_cards(centers: &[usize]) -> (Vec<u8>, usize) {
    let width = band_region(Band::Locator, CLIENT.0, CLIENT.1).width as usize;
    let mut bgra = bgra_frame(width, ROWS, 40);
    for center in centers {
        paint(
            &mut bgra,
            width,
            center - 152..center - 130,
            0..ROWS,
            [150; 3],
        );
        paint(
            &mut bgra,
            width,
            center - 130..center + 130,
            0..ROWS,
            [10; 3],
        );
        paint(
            &mut bgra,
            width,
            center + 130..center + 152,
            0..ROWS,
            [150; 3],
        );
    }
    (bgra, width)
}

fn located_centers(bgra: &[u8], width: usize) -> Option<[usize; 3]> {
    let frame = Frame {
        width,
        height: ROWS,
        bgra,
    };
    locate_cards(&frame, CLIENT.1).map(|cards| cards.map(CardSpan::center))
}

#[test]
fn locator_finds_three_equal_cards_around_the_center_even_with_a_cursor() {
    let (mut bgra, width) = band_with_cards(&[315, 670, 1025]);
    assert_eq!(located_centers(&bgra, width), Some([315, 670, 1025]));

    paint(&mut bgra, width, 700..712, 4..12, [230; 3]);
    assert!(located_centers(&bgra, width).is_some());

    let (two, two_width) = band_with_cards(&[315, 670]);
    assert_eq!(located_centers(&two, two_width), None);
    let (off_center, off_width) = band_with_cards(&[200, 555, 910]);
    assert_eq!(located_centers(&off_center, off_width), None);
}

#[test]
fn hover_and_reroll_state_come_from_card_geometry_and_button_color() {
    let cards = [315, 670, 1025].map(|c| CardSpan {
        left: c - 130,
        right: c + 130,
    });
    assert_eq!(hovered_card(&cards, (680, 500), CLIENT.1), Some(1));
    assert_eq!(hovered_card(&cards, (680, 760), CLIENT.1), None);
    assert_eq!(hovered_card(&cards, (500, 500), CLIENT.1), None);

    let mut bgra = bgra_frame(1339, 10, 20);
    paint(&mut bgra, 1339, 630..710, 0..10, [67, 49, 26]);
    let frame = Frame {
        width: 1339,
        height: 10,
        bgra: &bgra,
    };
    assert!(reroll_available(&frame, cards[1], CLIENT.1));
    assert!(!reroll_available(&frame, cards[0], CLIENT.1));
}

#[test]
fn title_crops_detect_text_changes_and_scale_for_ocr() {
    let span = CardSpan {
        left: 400,
        right: 660,
    };
    let mut bgra = bgra_frame(1339, 54, 10);
    let blank = Frame {
        width: 1339,
        height: 54,
        bgra: &bgra,
    };
    let blank_crop = title_crop(&blank, span, CLIENT.1);
    paint(&mut bgra, 1339, 480..580, 12..30, [235; 3]);
    let lit = Frame {
        width: 1339,
        height: 54,
        bgra: &bgra,
    };
    let lit_crop = title_crop(&lit, span, CLIENT.1);
    let crops = blank_crop.zip(lit_crop);
    assert!(crops.is_some());
    let Some((empty, titled)) = crops else {
        return;
    };
    assert!(same_title(&empty, &empty));
    assert!(!same_title(&empty, &titled));

    let image = ocr_image(&titled, CLIENT.1);
    assert_eq!(image.width, titled.width * 3 + 24);
    assert_eq!(image.pixels.first(), Some(&255));
    assert!(image.pixels.iter().any(|level| *level < 40));
}

fn lexicon() -> (AugmentLexicon, BTreeMap<u32, String>) {
    let db = builtin_fallback_db();
    let en = BTreeMap::from([
        (1001, String::from("Tap Dancer")),
        (1002, String::from("Scoped Weapons")),
    ]);
    (AugmentLexicon::new(&db, &en, AugmentPool::Mayhem), en)
}

fn lines(raw: &[&str]) -> Vec<String> {
    raw.iter().map(|line| String::from(*line)).collect()
}

#[test]
fn lexicon_matches_noisy_names_in_both_languages_and_refuses_guesses() {
    let (lexicon, _) = lexicon();
    assert_eq!(
        lexicon.identify(&lines(&["Danseur de claquettes"])),
        Some(1001)
    );
    assert_eq!(
        lexicon.identify(&lines(&["Danseur de c1aquettes", "Dégâts"])),
        Some(1001)
    );
    assert_eq!(lexicon.identify(&lines(&["Tap Dancer"])), Some(1001));
    let en = BTreeMap::from([(1001, String::from("Tap Dancer"))]);
    let arena = AugmentLexicon::new(&builtin_fallback_db(), &en, AugmentPool::Arena);
    assert_eq!(arena.identify(&lines(&["Tap Dancer"])), None);
    assert_eq!(
        lexicon.identify(&lines(&["Armes à", "lunette"])),
        Some(1002)
    );
    assert_eq!(lexicon.identify(&lines(&["Scoped Weapon"])), Some(1002));
    assert_eq!(lexicon.identify(&lines(&["Gagnez 25 % de chances"])), None);
    assert_eq!(lexicon.identify(&[]), None);
    assert_eq!(
        parse_en_names(r#"[{"id":7,"nameTRA":"Zap"},{"id":"x"}]"#),
        BTreeMap::new()
    );
    assert_eq!(
        parse_en_names(r#"[{"id":7,"nameTRA":"Zap"}]"#),
        BTreeMap::from([(7, String::from("Zap"))])
    );
}

fn reading(ids: [Option<u32>; 3], hovered: Option<usize>) -> Reading {
    let card = OfferedCard {
        center_permille: 500,
        width_permille: 167,
        reroll_available: true,
    };
    Reading {
        ids,
        cards: [card; 3],
        hovered,
    }
}

fn see(watch: &mut AugmentWatch, args: ([Option<u32>; 3], Option<usize>)) {
    watch.observe(Some(reading(args.0, args.1)));
}

fn vanish(watch: &mut AugmentWatch) {
    for _ in 0..3 {
        assert!(watch.is_open());
        watch.observe(None);
    }
    assert!(!watch.is_open());
}

fn picked_ids(watch: &AugmentWatch) -> Vec<String> {
    let db = builtin_fallback_db();
    watch
        .resolve(&db)
        .picked
        .into_iter()
        .map(|aug| aug.id)
        .collect()
}

#[test]
fn watch_tracks_rerolls_picks_by_hover_and_undoes_hidden_screens() {
    let db = builtin_fallback_db();
    let mut watch = AugmentWatch::default();
    see(&mut watch, ([None; 3], None));
    assert!(!watch.is_open());
    see(&mut watch, ([Some(1001), None, Some(1003)], None));
    let opened = watch.resolve(&db);
    assert_eq!(opened.offered.len(), 3);
    assert_eq!(opened.offered[1].name, "Lecture…");
    see(&mut watch, ([Some(1001), None, Some(1003)], Some(0)));
    assert_eq!(watch.resolve(&db), opened);
    see(&mut watch, ([Some(1001), Some(1002), Some(1003)], Some(1)));
    assert_eq!(watch.resolve(&db).offered[1].id, "scoped_weapons");
    see(&mut watch, ([Some(1001), Some(1004), Some(1003)], None));
    assert_ne!(watch.resolve(&db).offered[1].id, "scoped_weapons");

    watch.observe(None);
    see(&mut watch, ([Some(1001), Some(1004), Some(1003)], Some(2)));
    vanish(&mut watch);
    assert_eq!(watch.resolve(&db).offered.len(), 0);
    assert_eq!(picked_ids(&watch), vec![String::from("dual_wield")]);
}

#[test]
fn watch_keeps_picks_clean_when_the_screen_is_hidden_and_shown_again() {
    let mut watch = AugmentWatch::default();
    let ids = [Some(1001), Some(1002), Some(1003)];
    see(&mut watch, (ids, None));
    vanish(&mut watch);
    see(&mut watch, (ids, None));
    assert_eq!(picked_ids(&watch), Vec::<String>::new());

    see(&mut watch, (ids, Some(0)));
    vanish(&mut watch);
    assert_eq!(picked_ids(&watch), vec![String::from("tap_dancer")]);
    see(&mut watch, (ids, None));
    assert_eq!(picked_ids(&watch), Vec::<String>::new());

    see(&mut watch, (ids, Some(1)));
    vanish(&mut watch);
    see(&mut watch, ([Some(1004), Some(1005), None], None));
    assert_eq!(picked_ids(&watch), vec![String::from("scoped_weapons")]);
}
