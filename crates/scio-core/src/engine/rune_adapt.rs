use serde::{Deserialize, Serialize};

use crate::engine::draft::DraftThreats;
use crate::meta::types::RunePageRecommendation;

const TENACITY_SHARD: u32 = 5013;
const CUT_DOWN: u32 = 8017;
const SECOND_WIND: u32 = 8444;
const HARD_CC_FOR_TENACITY: usize = 3;
const TANKS_FOR_CUT_DOWN: usize = 2;
const POKERS_FOR_SECOND_WIND: usize = 2;
const SHARD_COUNT: usize = 3;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AdaptedRunePage {
    pub page: RunePageRecommendation,
    pub adaptations: Vec<String>,
}

#[must_use]
pub fn adapt_rune_page(page: &RunePageRecommendation, threats: &DraftThreats) -> AdaptedRunePage {
    let mut adapted = page.clone();
    let mut adaptations = Vec::new();

    if threats.hard_cc >= HARD_CC_FOR_TENACITY
        && adapted.stat_shard_ids.len() == SHARD_COUNT
        && !adapted.stat_shard_ids.contains(&TENACITY_SHARD)
    {
        adapted.stat_shard_ids[SHARD_COUNT - 1] = TENACITY_SHARD;
        adaptations.push(format!(
            "Éclat Ténacité : {} CC durs adverses",
            threats.hard_cc
        ));
    }
    if threats.tanks >= TANKS_FOR_CUT_DOWN
        && swap_perk(&mut adapted.selected_perk_ids, &[8014, 8299], CUT_DOWN)
    {
        adaptations.push(format!("Abattage : {} tanks adverses", threats.tanks));
    }
    if (threats.opponent_poke || threats.pokers >= POKERS_FOR_SECOND_WIND)
        && swap_perk(&mut adapted.selected_perk_ids, &[8429, 8473], SECOND_WIND)
    {
        adaptations.push(String::from("Second souffle : poke adverse"));
    }
    AdaptedRunePage {
        page: adapted,
        adaptations,
    }
}

fn swap_perk(perks: &mut [u32], sources: &[u32], target: u32) -> bool {
    if perks.contains(&target) {
        return false;
    }
    perks
        .iter_mut()
        .find(|perk| sources.contains(perk))
        .map(|perk| *perk = target)
        .is_some()
}

#[cfg(test)]
mod tests {
    use super::adapt_rune_page;
    use crate::engine::draft::DraftThreats;
    use crate::lcu::collect_valid_perks;
    use crate::meta::types::RunePageRecommendation;

    fn page(perks: [u32; 6], shards: [u32; 3]) -> RunePageRecommendation {
        RunePageRecommendation {
            name: String::from("Page"),
            primary_style_id: 8000,
            sub_style_id: 8400,
            selected_perk_ids: perks.to_vec(),
            stat_shard_ids: shards.to_vec(),
            win_rate: 0.5,
            pick_rate: 0.5,
            games: 100,
            score: 0.5,
            matchup_specific: false,
        }
    }

    fn threats() -> DraftThreats {
        DraftThreats {
            known: 5,
            tanks: 2,
            hard_cc: 3,
            opponent_poke: true,
            ..DraftThreats::default()
        }
    }

    #[test]
    fn swaps_stay_inside_their_row_and_keep_the_page_valid() {
        let base = page([8010, 9111, 9104, 8299, 8473, 8451], [5005, 5008, 5001]);
        let adapted = adapt_rune_page(&base, &threats());
        assert_eq!(adapted.page.stat_shard_ids, [5005, 5008, 5013]);
        assert_eq!(
            adapted.page.selected_perk_ids,
            [8010, 9111, 9104, 8017, 8444, 8451]
        );
        assert_eq!(adapted.adaptations.len(), 3);
        assert_eq!(adapted.page.name, base.name);
        assert!(collect_valid_perks(&adapted.page).is_ok());
    }

    #[test]
    fn is_a_no_op_when_the_target_is_already_present() {
        let base = page([8010, 9111, 9104, 8017, 8444, 8451], [5005, 5008, 5013]);
        let adapted = adapt_rune_page(&base, &threats());
        assert_eq!(adapted.page, base);
        assert_eq!(adapted.adaptations.len(), 0);
    }
}
