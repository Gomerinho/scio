use crate::data::types::PatchDatabase;
use crate::state::{MayhemAugmentSnapshot, OfferedCard};

const VANISH_OBSERVATIONS: u8 = 3;

pub type Slots = [Option<u32>; 3];

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DetectedAugments {
    pub offered: Vec<MayhemAugmentSnapshot>,
    pub picked: Vec<MayhemAugmentSnapshot>,
    pub cards: Vec<OfferedCard>,
    pub note: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reading {
    pub ids: Slots,
    pub cards: [OfferedCard; 3],
    pub hovered: Option<usize>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Closed {
    ids: Slots,
    pick: Option<u32>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AugmentWatch {
    offer: Option<Reading>,
    missing: u8,
    picked: Vec<u32>,
    closed: Option<Closed>,
}

fn same_offer(closed: Slots, reopened: Slots) -> bool {
    reopened.iter().any(Option::is_some)
        && closed
            .iter()
            .zip(reopened)
            .all(|(old, new)| new.is_none() || *old == new)
}

fn snapshot(id: u32, db: &PatchDatabase) -> Option<MayhemAugmentSnapshot> {
    db.augments.get(&id).map(|aug| MayhemAugmentSnapshot {
        id: aug.api_name.clone(),
        name: aug.name.clone(),
        tier: String::from(aug.rarity.label()),
        summary: aug.description.clone(),
    })
}

fn reading_placeholder() -> MayhemAugmentSnapshot {
    MayhemAugmentSnapshot {
        id: String::new(),
        name: String::from("Lecture…"),
        tier: String::new(),
        summary: String::new(),
    }
}

impl AugmentWatch {
    #[must_use]
    pub const fn is_open(&self) -> bool {
        self.offer.is_some()
    }

    pub fn observe(&mut self, reading: Option<Reading>) {
        match reading {
            Some(reading) => self.on_visible(reading),
            None => self.on_missing(),
        }
    }

    fn on_visible(&mut self, reading: Reading) {
        if self.offer.is_none() {
            if reading.ids.iter().all(Option::is_none) {
                return;
            }
            self.reopen(reading.ids);
        }
        self.missing = 0;
        self.offer = Some(reading);
    }

    fn reopen(&mut self, ids: Slots) {
        let Some(closed) = self.closed.take() else {
            return;
        };
        if closed.pick.is_some() && same_offer(closed.ids, ids) {
            let _ = self.picked.pop();
        }
    }

    fn on_missing(&mut self) {
        let Some(offer) = self.offer else {
            return;
        };
        self.missing += 1;
        if self.missing < VANISH_OBSERVATIONS {
            return;
        }
        let pick = offer.hovered.and_then(|slot| offer.ids[slot]);
        self.picked.extend(pick);
        self.closed = Some(Closed {
            ids: offer.ids,
            pick,
        });
        self.offer = None;
        self.missing = 0;
    }

    #[must_use]
    pub fn resolve(&self, db: &PatchDatabase) -> DetectedAugments {
        DetectedAugments {
            offered: self.offer.map_or_else(Vec::new, |r| {
                r.ids
                    .map(|id| {
                        id.and_then(|id| snapshot(id, db))
                            .unwrap_or_else(reading_placeholder)
                    })
                    .to_vec()
            }),
            picked: self
                .picked
                .iter()
                .filter_map(|id| snapshot(*id, db))
                .collect(),
            cards: self.offer.map_or_else(Vec::new, |r| r.cards.to_vec()),
            note: None,
        }
    }
}
