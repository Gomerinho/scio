use serde::{Deserialize, Serialize};

use crate::data::types::{GameMap, PatchDatabase};
use crate::engine::components::{BackBasket, BasketItem, PurchaseKind};
use crate::state::InGameState;

const MIN_RECALL_WINDOW_SEC: u32 = 30;
const MAX_RECALL_WINDOW_SEC: u32 = 70;
const MIN_COMPONENT_SPIKE: f32 = 0.80;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackWindow {
    pub item_id: u32,
    pub item_name: String,
    pub objective: String,
    pub seconds: u32,
}

#[must_use]
pub fn compute_back_window(
    in_game: &InGameState,
    map: GameMap,
    basket: Option<&BackBasket>,
    db: &PatchDatabase,
) -> Option<BackWindow> {
    if map != GameMap::SummonersRift || in_game.at_fountain || in_game.is_dead {
        return None;
    }
    let next = in_game
        .objectives
        .iter()
        .filter(|objective| objective.seconds_until_spawn > 0)
        .min_by_key(|objective| objective.seconds_until_spawn)?;
    if !(MIN_RECALL_WINDOW_SEC..MAX_RECALL_WINDOW_SEC).contains(&next.seconds_until_spawn) {
        return None;
    }
    let item = back_target(basket?, db)?;
    Some(BackWindow {
        item_id: item.item_id,
        item_name: item.name.clone(),
        objective: next
            .name
            .split(" (")
            .next()
            .unwrap_or(&next.name)
            .to_owned(),
        seconds: next.seconds_until_spawn,
    })
}

#[must_use]
pub fn has_spike_ready(basket: Option<&BackBasket>, db: &PatchDatabase) -> bool {
    basket.is_some_and(|basket| back_target(basket, db).is_some())
}

fn back_target<'a>(basket: &'a BackBasket, db: &PatchDatabase) -> Option<&'a BasketItem> {
    let spike = |item: &BasketItem| {
        db.item(item.item_id)
            .map_or(0.0, |e| e.component_spike_score)
    };
    basket
        .items
        .iter()
        .find(|item| item.kind == PurchaseKind::ItemCompletion)
        .or_else(|| {
            basket
                .items
                .iter()
                .filter(|item| {
                    matches!(
                        item.kind,
                        PurchaseKind::EpicComponent
                            | PurchaseKind::BasicComponent
                            | PurchaseKind::SittingComponent
                    ) && spike(item) >= MIN_COMPONENT_SPIKE
                })
                .max_by(|a, b| spike(a).total_cmp(&spike(b)))
        })
}
