use serde::Serialize;

use crate::config::EloBracket;
use crate::data::types::PatchDatabase;
use crate::engine::{
    BuildSelection, MatchDecision, evaluate_match_for_target, meta_query_for_match,
};
use crate::meta::fallback::{NoopLcuRuneProvider, build_fallback_meta};
use crate::meta::mayhem::synergies_for;
use crate::state::{GameMode, InGameState};

use super::scenarios;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OverlayPreview {
    pub state: InGameState,
    pub decision: MatchDecision,
}

#[must_use]
pub fn overlay_preview(aram: bool, db: &PatchDatabase, elo: EloBracket) -> Option<OverlayPreview> {
    let snapshot = if aram {
        scenarios::build_in_game_aram()
    } else {
        scenarios::build_in_game_rift()
    };
    let mode = snapshot.game_mode.unwrap_or(GameMode::RankedSolo);
    let state = snapshot.in_game?;
    let query = meta_query_for_match(&state, mode, db.patch.clone(), elo, db);
    let mut meta = build_fallback_meta(&query, Some(db), &NoopLcuRuneProvider);
    if query.role.is_aram_like() {
        meta.augment_synergies = synergies_for(&query.champion_key, Some(db));
    }
    let decision = evaluate_match_for_target(&state, mode, db, &meta, BuildSelection::default());
    Some(OverlayPreview { state, decision })
}

#[cfg(test)]
mod tests {
    use super::overlay_preview;
    use crate::config::EloBracket;
    use crate::data::builtin::builtin_fallback_db;

    #[test]
    fn preview_matches_requested_mode() {
        let db = builtin_fallback_db();
        let rift = overlay_preview(false, &db, EloBracket::EmeraldPlus);
        let aram = overlay_preview(true, &db, EloBracket::EmeraldPlus);
        assert!(rift.is_some_and(|p| p.state.aram_modifiers.is_none()));
        assert!(aram.is_some_and(|p| p.state.aram_modifiers.is_some()));
    }
}
