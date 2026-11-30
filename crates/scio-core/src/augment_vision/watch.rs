use std::time::Duration;

use crate::augment_vision::templates::AugmentTemplates;
use crate::data::types::PatchDatabase;
use crate::state::MayhemAugmentSnapshot;

pub type DetectedAugments = (Vec<MayhemAugmentSnapshot>, Vec<MayhemAugmentSnapshot>);

const CHOICE_LEVELS: [u8; 3] = [7, 11, 15];
const ACTIVE_WINDOW_SEC: u32 = 120;
const VANISH_FRAMES: u8 = 2;
const OFFER_VISIBLE_INTERVAL: Duration = Duration::from_millis(250);
const CHOICE_EXPECTED_INTERVAL: Duration = Duration::from_secs(1);
const LATE_CHOICE_INTERVAL: Duration = Duration::from_secs(5);

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AugmentWatch {
    offer: Option<[usize; 3]>,
    pick_candidate: Option<usize>,
    missing_frames: u8,
    picked: Vec<usize>,
    resolved_choices: u8,
    expected_choices: u8,
    offer_vanished: bool,
    window_start_sec: u32,
}

impl AugmentWatch {
    pub fn capture_interval(&mut self, level: u8, game_time_sec: u32) -> Option<Duration> {
        let reached = CHOICE_LEVELS
            .iter()
            .filter(|threshold| level >= **threshold)
            .count();
        let expected = 1 + u8::try_from(reached).unwrap_or(0);
        if expected != self.expected_choices {
            self.expected_choices = expected;
            self.window_start_sec = game_time_sec;
            self.offer_vanished = false;
        }
        if self.offer.is_some() {
            self.window_start_sec = game_time_sec;
            return Some(OFFER_VISIBLE_INTERVAL);
        }
        if self.resolved_choices >= expected {
            return None;
        }
        let recent = game_time_sec.saturating_sub(self.window_start_sec) <= ACTIVE_WINDOW_SEC;
        match (recent, self.offer_vanished) {
            (true, _) => Some(CHOICE_EXPECTED_INTERVAL),
            (false, true) => None,
            (false, false) => Some(LATE_CHOICE_INTERVAL),
        }
    }

    pub fn observe(&mut self, slots: [Option<usize>; 3]) -> bool {
        let before = (self.offer, self.picked.len());
        match slots {
            [Some(a), Some(b), Some(c)] => {
                self.offer = Some([a, b, c]);
                self.pick_candidate = None;
                self.missing_frames = 0;
            }
            [None, None, None] => self.on_empty_frame(),
            _ => self.on_partial_frame(slots),
        }
        before != (self.offer, self.picked.len())
    }

    fn on_partial_frame(&mut self, slots: [Option<usize>; 3]) {
        self.missing_frames = 0;
        let Some(offer) = self.offer else {
            return;
        };
        let kept: Vec<usize> = offer
            .iter()
            .zip(slots)
            .filter(|(offered, seen)| *seen == Some(**offered))
            .map(|(offered, _)| *offered)
            .collect();
        if slots.iter().flatten().count() > 1 {
            self.offer = Some([0, 1, 2].map(|i| slots[i].unwrap_or(offer[i])));
            self.pick_candidate = None;
        } else if let [single] = kept.as_slice() {
            self.pick_candidate = Some(*single);
        }
    }

    fn on_empty_frame(&mut self) {
        if self.offer.is_none() {
            return;
        }
        self.missing_frames += 1;
        if self.missing_frames < VANISH_FRAMES {
            return;
        }
        if let Some(picked) = self.pick_candidate.take() {
            self.picked.push(picked);
            self.resolved_choices = self.resolved_choices.saturating_add(1);
        }
        self.offer = None;
        self.missing_frames = 0;
        self.offer_vanished = true;
    }

    #[must_use]
    pub fn resolve(&self, templates: &AugmentTemplates, db: &PatchDatabase) -> DetectedAugments {
        let offered = self
            .offer
            .and_then(|offer| {
                offer
                    .iter()
                    .map(|icon| templates.augment(*icon, db))
                    .collect::<Option<Vec<_>>>()
            })
            .unwrap_or_default();
        let picked = self
            .picked
            .iter()
            .filter_map(|icon| templates.augment(*icon, db))
            .collect();
        (offered, picked)
    }
}
