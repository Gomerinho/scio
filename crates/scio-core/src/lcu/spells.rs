use crate::config::FlashKey;
use crate::error::CoreError;
use crate::lcu::types::{LcuChampSelectSession, LcuTimer};

const FLASH: u32 = 4;
const IMMINENT_LAUNCH_MS: f64 = 10_000.0;

#[must_use]
pub fn arrange_spells(spells: [u32; 2], flash_key: FlashKey) -> [u32; 2] {
    if !spells.contains(&FLASH) {
        return spells;
    }
    let other = if spells[0] == FLASH {
        spells[1]
    } else {
        spells[0]
    };
    match flash_key {
        FlashKey::D => [FLASH, other],
        FlashKey::F => [other, FLASH],
    }
}

pub(crate) fn validate_spells(spells: [u32; 2]) -> Result<(), CoreError> {
    if spells.contains(&0) || spells[0] == spells[1] {
        return Err(CoreError::InvalidSummonerSpells {
            reason: String::from("deux sorts d'invocateur distincts sont requis"),
        });
    }
    Ok(())
}

pub(crate) fn local_spells(session: &LcuChampSelectSession) -> [u32; 2] {
    session
        .my_team
        .iter()
        .find(|member| member.cell_id == session.local_player_cell_id)
        .map_or([0, 0], |member| {
            [
                u32::try_from(member.spell1_id).unwrap_or(0),
                u32::try_from(member.spell2_id).unwrap_or(0),
            ]
        })
}

pub(crate) fn launch_imminent(timer: Option<&LcuTimer>, now_ms: u64) -> bool {
    let Some(timer) = timer else {
        return false;
    };
    if !timer.phase.eq_ignore_ascii_case("FINALIZATION") {
        return false;
    }
    let elapsed = if timer.internal_now_in_epoch_ms > 0.0 {
        (epoch_ms_to_f64(now_ms) - timer.internal_now_in_epoch_ms).max(0.0)
    } else {
        0.0
    };
    timer.adjusted_time_left_in_phase - elapsed <= IMMINENT_LAUNCH_MS
}

fn epoch_ms_to_f64(ms: u64) -> f64 {
    let high = u32::try_from(ms >> 32).unwrap_or(u32::MAX);
    let low = u32::try_from(ms & u64::from(u32::MAX)).unwrap_or(0);
    f64::from(high).mul_add(4_294_967_296.0, f64::from(low))
}

#[cfg(test)]
mod tests {
    use super::arrange_spells;
    use crate::config::FlashKey;
    use crate::error::CoreError;
    use crate::lcu::normalize_champ_select;
    use crate::lcu::types::LcuChampSelectSession;
    use crate::state::GameMode;

    const SESSION: &str = r#"{"localPlayerCellId":1,
        "myTeam":[{"cellId":1,"championId":103,"spell1Id":4,"spell2Id":14}],
        "theirTeam":[{"cellId":6,"championId":134,"spell1Id":18446744073709551615,"spell2Id":18446744073709551615}],
        "benchChampions":[{"championId":238},{"championId":0},{"championId":16}],
        "timer":{"phase":"FINALIZATION","adjustedTimeLeftInPhase":12000.0,"internalNowInEpochMs":1000000.0}}"#;

    #[test]
    fn session_parsing_reads_bench_spells_and_launch_timer() -> Result<(), CoreError> {
        let session: LcuChampSelectSession = serde_json::from_str(SESSION)?;
        let early = normalize_champ_select(&session, GameMode::Aram, None, 1_001_000);
        assert_eq!(early.bench, vec![238, 16]);
        assert_eq!(early.spells, [4, 14]);
        assert!(!early.launch_imminent);
        let late = normalize_champ_select(&session, GameMode::Aram, None, 1_003_000);
        assert!(late.launch_imminent);

        let mut enemy_view = session;
        enemy_view.local_player_cell_id = 6;
        std::mem::swap(&mut enemy_view.my_team, &mut enemy_view.their_team);
        let hidden = normalize_champ_select(&enemy_view, GameMode::Aram, None, 0);
        assert_eq!(hidden.spells, [0, 0]);
        Ok(())
    }

    #[test]
    fn arrange_spells_puts_flash_on_the_chosen_key_only() {
        assert_eq!(arrange_spells([14, 4], FlashKey::D), [4, 14]);
        assert_eq!(arrange_spells([4, 14], FlashKey::F), [14, 4]);
        assert_eq!(arrange_spells([14, 4], FlashKey::F), [14, 4]);
        assert_eq!(arrange_spells([6, 14], FlashKey::F), [6, 14]);
    }
}
