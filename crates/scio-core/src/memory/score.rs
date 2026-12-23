use std::cmp::Ordering;

use crate::live_client::non_negative_f64_to_u32;
use crate::memory::{PlayerScore, ScoreLine, ScoreReason, ScoreReasonKind};
use crate::meta::types::LaneRole;
use crate::state::GameMode;

struct RoleProfile {
    amplitude: f64,
    weights: Weights,
    expected: Expected,
}

struct Weights {
    kills: f64,
    deaths: f64,
    combat: f64,
    gold: f64,
    objectives: f64,
    vision: f64,
}

struct Expected {
    kills: f64,
    damage: f64,
    protection: Option<f64>,
    gold: f64,
    objectives: f64,
    vision: f64,
}

const TOP: RoleProfile = RoleProfile {
    amplitude: 1.6,
    weights: Weights {
        kills: 20.0,
        deaths: 20.0,
        combat: 25.0,
        gold: 20.0,
        objectives: 10.0,
        vision: 5.0,
    },
    expected: Expected {
        kills: 0.36,
        damage: 0.25,
        protection: Some(0.35),
        gold: 0.204,
        objectives: 0.14,
        vision: 0.12,
    },
};
const JUNGLE: RoleProfile = RoleProfile {
    amplitude: 1.9,
    weights: Weights {
        kills: 25.0,
        deaths: 20.0,
        combat: 15.0,
        gold: 15.0,
        objectives: 20.0,
        vision: 5.0,
    },
    expected: Expected {
        kills: 0.49,
        damage: 0.21,
        protection: Some(0.33),
        gold: 0.207,
        objectives: 0.47,
        vision: 0.16,
    },
};
const MID: RoleProfile = RoleProfile {
    amplitude: 1.5,
    weights: Weights {
        kills: 20.0,
        deaths: 20.0,
        combat: 30.0,
        gold: 20.0,
        objectives: 5.0,
        vision: 5.0,
    },
    expected: Expected {
        kills: 0.44,
        damage: 0.22,
        protection: None,
        gold: 0.206,
        objectives: 0.11,
        vision: 0.13,
    },
};
const BOTTOM: RoleProfile = RoleProfile {
    amplitude: 1.4,
    weights: Weights {
        kills: 20.0,
        deaths: 20.0,
        combat: 30.0,
        gold: 20.0,
        objectives: 10.0,
        vision: 0.0,
    },
    expected: Expected {
        kills: 0.46,
        damage: 0.21,
        protection: None,
        gold: 0.215,
        objectives: 0.16,
        vision: 0.13,
    },
};
const SUPPORT: RoleProfile = RoleProfile {
    amplitude: 2.1,
    weights: Weights {
        kills: 25.0,
        deaths: 25.0,
        combat: 25.0,
        gold: 5.0,
        objectives: 0.0,
        vision: 20.0,
    },
    expected: Expected {
        kills: 0.52,
        damage: 0.18,
        protection: Some(0.26),
        gold: 0.152,
        objectives: 0.04,
        vision: 0.44,
    },
};

const KILLS_POWER: i32 = 3;
const DEATHS_POWER: i32 = 2;
const COMBAT_POWER: i32 = 3;
const GOLD_POWER: i32 = 7;
const OBJECTIVES_POWER: i32 = 2;
const VISION_POWER: i32 = 3;
const KILLS_CUSHION: f64 = 5.0;
const SHARE_CUSHION: f64 = 0.02;
const WIDE_SHARE_CUSHION: f64 = 0.04;
const TEAM_SIZE: usize = 5;
const SHOWN_REASONS: usize = 2;
const HEALER_SHARE: f64 = 0.1;

struct Criterion {
    kind: ScoreReasonKind,
    ratio: f64,
    value: f64,
    expected: f64,
}

struct Part {
    points: f64,
    reason: ScoreReason,
}

const fn profile(role: LaneRole) -> Option<&'static RoleProfile> {
    match role {
        LaneRole::Top => Some(&TOP),
        LaneRole::Jungle => Some(&JUNGLE),
        LaneRole::Mid => Some(&MID),
        LaneRole::Bottom => Some(&BOTTOM),
        LaneRole::Support => Some(&SUPPORT),
        LaneRole::Aram | LaneRole::AramMayhem => None,
    }
}

#[must_use]
pub fn scores(mode: GameMode, lines: &[ScoreLine]) -> Vec<Option<PlayerScore>> {
    let allies = lines.iter().filter(|line| line.ally).count();
    let full = allies == TEAM_SIZE && lines.len() == 2 * TEAM_SIZE;
    if !full || matches!(mode, GameMode::Aram | GameMode::AramMayhem) {
        return Vec::new();
    }
    let rated: Vec<Option<(f64, Vec<ScoreReason>)>> =
        lines.iter().map(|line| rate(line, lines)).collect();
    if rated.iter().all(Option::is_none) {
        return Vec::new();
    }
    let raws: Vec<f64> = rated.iter().flatten().map(|(raw, _)| *raw).collect();
    rated
        .into_iter()
        .map(|rated| {
            let (raw, reasons) = rated?;
            let ahead = raws.iter().filter(|other| **other > raw).count();
            Some(PlayerScore {
                value: rounded(raw.clamp(1.0, 100.0)).try_into().unwrap_or(u8::MAX),
                place: u8::try_from(ahead + 1).unwrap_or(u8::MAX),
                reasons,
            })
        })
        .collect()
}

fn rate(line: &ScoreLine, lines: &[ScoreLine]) -> Option<(f64, Vec<ScoreReason>)> {
    let profile = profile(line.role?)?;
    let weights = &profile.weights;
    let team: Vec<&ScoreLine> = lines
        .iter()
        .filter(|other| other.ally == line.ally)
        .collect();
    let present: Vec<(f64, i32, Criterion)> = [
        (weights.kills, KILLS_POWER, kills(line, &team, profile)),
        (weights.deaths, DEATHS_POWER, Some(deaths(line, lines))),
        (weights.combat, COMBAT_POWER, combat(line, &team, profile)),
        (weights.gold, GOLD_POWER, gold(line, lines, profile)),
        (
            weights.objectives,
            OBJECTIVES_POWER,
            objectives(line, &team, profile),
        ),
        (weights.vision, VISION_POWER, vision(line, lines, profile)),
    ]
    .into_iter()
    .filter(|(weight, _, _)| *weight > 0.0)
    .filter_map(|(weight, power, criterion)| Some((weight, power, criterion?)))
    .collect();
    let total: f64 = present.iter().map(|(weight, _, _)| weight).sum();
    let mut parts: Vec<Part> = present
        .into_iter()
        .map(|(weight, power, criterion)| {
            let strength = criterion.ratio.powi(power);
            let swing = 100.0f64.mul_add(strength / (1.0 + strength), -50.0);
            Part {
                points: profile.amplitude * weight / total * swing,
                reason: ScoreReason {
                    kind: criterion.kind,
                    good: criterion.ratio >= 1.0,
                    value: rounded(criterion.value),
                    expected: rounded(criterion.expected),
                },
            }
        })
        .collect();
    let raw = 50.0 + parts.iter().map(|part| part.points).sum::<f64>();
    parts.sort_by(|a, b| {
        b.points
            .abs()
            .partial_cmp(&a.points.abs())
            .unwrap_or(Ordering::Equal)
    });
    parts.truncate(SHOWN_REASONS);
    parts.sort_by_key(|part| part.reason.good != (raw >= 50.0));
    Some((raw, parts.into_iter().map(|part| part.reason).collect()))
}

fn kills(line: &ScoreLine, team: &[&ScoreLine], profile: &RoleProfile) -> Option<Criterion> {
    let expected = profile.expected.kills;
    let team_kills: f64 = team.iter().map(|other| f64::from(other.kills)).sum();
    let mine = f64::from(line.kills) + f64::from(line.assists);
    (team_kills > 0.0).then(|| Criterion {
        kind: ScoreReasonKind::Kills,
        ratio: KILLS_CUSHION.mul_add(expected, mine) / (team_kills + KILLS_CUSHION) / expected,
        value: percent(mine / team_kills),
        expected: percent(expected),
    })
}

fn deaths(line: &ScoreLine, lines: &[ScoreLine]) -> Criterion {
    let average = lines
        .iter()
        .map(|other| f64::from(other.deaths))
        .sum::<f64>()
        / f64::from(u32::try_from(lines.len()).unwrap_or(1).max(1));
    Criterion {
        kind: ScoreReasonKind::Deaths,
        ratio: (average + 1.0) / (f64::from(line.deaths) + 1.0),
        value: f64::from(line.deaths),
        expected: average,
    }
}

fn combat(line: &ScoreLine, team: &[&ScoreLine], profile: &RoleProfile) -> Option<Criterion> {
    let healing_missing = team.iter().any(|other| other.ally_healing.is_none());
    if line.role == Some(LaneRole::Support) && healing_missing {
        return None;
    }
    let dealt = |other: &ScoreLine| f64::from(other.damage_to_champions);
    let healed = |other: &ScoreLine| f64::from(other.ally_healing.unwrap_or_default());
    let with_healing = healed(line) > HEALER_SHARE * dealt(line);
    let shown = team_share(line, team, |other| Some(dealt(other))).unwrap_or_default();
    let damage =
        team_share(line, team, |other| Some(dealt(other) + healed(other))).map(|share| Criterion {
            kind: if with_healing {
                ScoreReasonKind::DamageAndHealing
            } else {
                ScoreReasonKind::Damage
            },
            ratio: share_ratio(share, profile.expected.damage, SHARE_CUSHION),
            value: percent(if with_healing { share } else { shown }),
            expected: percent(profile.expected.damage),
        });
    let protection = profile.expected.protection.and_then(|expected| {
        let share = team_share(line, team, |other| other.damage_mitigated.map(f64::from))?;
        Some(Criterion {
            kind: ScoreReasonKind::Protection,
            ratio: share_ratio(share, expected, WIDE_SHARE_CUSHION),
            value: percent(share),
            expected: percent(expected),
        })
    });
    match (damage, protection) {
        (Some(damage), Some(protection)) if protection.ratio > damage.ratio => Some(protection),
        (damage, protection) => damage.or(protection),
    }
}

fn objectives(line: &ScoreLine, team: &[&ScoreLine], profile: &RoleProfile) -> Option<Criterion> {
    let expected = profile.expected.objectives;
    let share = team_share(line, team, |other| {
        other.damage_to_objectives.map(f64::from)
    })?;
    Some(Criterion {
        kind: ScoreReasonKind::Objectives,
        ratio: share_ratio(share, expected, WIDE_SHARE_CUSHION),
        value: percent(share),
        expected: percent(expected),
    })
}

fn gold(line: &ScoreLine, lines: &[ScoreLine], profile: &RoleProfile) -> Option<Criterion> {
    game_share(line, lines, profile.expected.gold, |other| {
        f64::from(other.gold)
    })
    .map(|(ratio, expected)| Criterion {
        kind: ScoreReasonKind::Gold,
        ratio,
        value: f64::from(line.gold),
        expected,
    })
}

fn vision(line: &ScoreLine, lines: &[ScoreLine], profile: &RoleProfile) -> Option<Criterion> {
    game_share(line, lines, profile.expected.vision, |other| {
        f64::from(other.vision_score)
    })
    .map(|(ratio, expected)| Criterion {
        kind: ScoreReasonKind::Vision,
        ratio,
        value: f64::from(line.vision_score),
        expected,
    })
}

fn team_share(
    line: &ScoreLine,
    team: &[&ScoreLine],
    pick: impl Fn(&ScoreLine) -> Option<f64>,
) -> Option<f64> {
    let total = team.iter().map(|other| pick(other)).sum::<Option<f64>>()?;
    (total > 0.0).then_some(pick(line)? / total)
}

fn game_share(
    line: &ScoreLine,
    lines: &[ScoreLine],
    expected: f64,
    pick: impl Fn(&ScoreLine) -> f64,
) -> Option<(f64, f64)> {
    let per_team = lines.iter().map(&pick).sum::<f64>() / 2.0;
    (per_team > 0.0).then(|| {
        (
            share_ratio(pick(line) / per_team, expected, SHARE_CUSHION),
            expected * per_team,
        )
    })
}

fn share_ratio(share: f64, expected: f64, cushion: f64) -> f64 {
    (share + cushion) / (expected + cushion)
}

fn percent(share: f64) -> f64 {
    share * 100.0
}

fn rounded(value: f64) -> u32 {
    non_negative_f64_to_u32(value.round())
}

#[cfg(test)]
mod tests {
    use super::scores;
    use crate::memory::{PlayerScore, ScoreLine, ScoreReasonKind};
    use crate::meta::types::LaneRole::{self, Bottom, Jungle, Mid, Support, Top};
    use crate::state::GameMode;

    type Row = (LaneRole, [u16; 3], [u32; 4], u32, u16);

    const LOSERS: [Row; 5] = [
        (Top, [0, 5, 7], [8132, 0, 51_888, 3510], 9360, 18),
        (Jungle, [11, 9, 2], [19_266, 0, 15_450, 10_883], 13_540, 37),
        (Mid, [2, 9, 11], [28_401, 1849, 22_702, 2251], 11_247, 20),
        (Bottom, [9, 9, 9], [35_524, 0, 13_095, 13_093], 15_940, 18),
        (Support, [6, 14, 9], [19_634, 0, 30_809, 3380], 9411, 100),
    ];
    const WINNERS: [Row; 5] = [
        (Top, [10, 4, 12], [30_140, 0, 31_908, 20_720], 14_997, 24),
        (Jungle, [6, 7, 20], [26_530, 0, 23_951, 34_128], 14_580, 19),
        (Mid, [6, 4, 10], [19_434, 0, 28_600, 12_321], 13_876, 18),
        (
            Bottom,
            [10, 7, 16],
            [23_510, 4813, 9446, 11_852],
            14_372,
            22,
        ),
        (Support, [14, 6, 7], [18_235, 0, 12_239, 3457], 13_859, 69),
    ];

    fn line(ally: bool, row: Row) -> ScoreLine {
        let (
            role,
            [kills, deaths, assists],
            [damage, healing, mitigated, objectives],
            gold,
            vision,
        ) = row;
        ScoreLine {
            ally,
            kills,
            deaths,
            assists,
            damage_to_champions: damage,
            gold,
            vision_score: vision,
            role: Some(role),
            damage_mitigated: Some(mitigated),
            ally_healing: Some(healing),
            damage_to_objectives: Some(objectives),
            ..ScoreLine::default()
        }
    }

    fn game() -> Vec<ScoreLine> {
        LOSERS
            .iter()
            .map(|row| line(true, *row))
            .chain(WINNERS.iter().map(|row| line(false, *row)))
            .collect()
    }

    fn rift(lines: &[ScoreLine]) -> Vec<Option<PlayerScore>> {
        scores(GameMode::RankedSolo, lines)
    }

    fn values(lines: &[ScoreLine]) -> Vec<Option<(u8, u8)>> {
        rift(lines)
            .into_iter()
            .map(|score| score.map(|score| (score.value, score.place)))
            .collect()
    }

    #[test]
    fn a_loser_can_finish_first_and_reasons_follow_the_grade() {
        let notes: Vec<u8> = rift(&game())
            .into_iter()
            .flatten()
            .map(|score| score.value)
            .collect();
        assert_eq!(notes, [36, 37, 45, 74, 43, 73, 55, 44, 58, 45]);
        let places: Vec<u8> = rift(&game())
            .into_iter()
            .flatten()
            .map(|score| score.place)
            .collect();
        assert_eq!(places, [10, 9, 5, 1, 8, 2, 4, 7, 3, 6]);

        let reasons = |at: usize| -> Vec<(ScoreReasonKind, bool, u32, u32)> {
            rift(&game())
                .into_iter()
                .nth(at)
                .flatten()
                .map_or_default(|score| score.reasons)
                .into_iter()
                .map(|r| (r.kind, r.good, r.value, r.expected))
                .collect()
        };
        assert_eq!(
            reasons(3),
            [
                (ScoreReasonKind::Damage, true, 32, 21),
                (ScoreReasonKind::Kills, true, 64, 46)
            ]
        );
        assert_eq!(
            reasons(4),
            [
                (ScoreReasonKind::Deaths, false, 14, 7),
                (ScoreReasonKind::Vision, true, 100, 76)
            ]
        );
    }

    #[test]
    fn healing_counts_with_damage_and_is_named_when_it_matters() {
        let mut lines = game();
        lines[4].damage_to_champions = 9000;
        lines[4].ally_healing = Some(27_000);
        let healer = rift(&lines).into_iter().nth(4).flatten();
        assert!(healer.is_some_and(|score| {
            score
                .reasons
                .iter()
                .any(|r| r.kind == ScoreReasonKind::DamageAndHealing && r.good && r.value == 28)
        }));
    }

    #[test]
    fn notes_stay_between_1_and_100() {
        let mut lines = game();
        lines[4] = line(true, (Support, [0, 60, 0], [1, 0, 1, 0], 1, 0));
        lines[9] = line(
            false,
            (Support, [60, 0, 60], [900_000, 0, 900_000, 0], 90_000, 900),
        );
        let values = values(&lines);
        assert_eq!((values[4], values[9]), (Some((1, 10)), Some((100, 1))));
    }

    #[test]
    fn a_very_short_game_stays_moderate() {
        let lines: Vec<ScoreLine> = game()
            .into_iter()
            .enumerate()
            .map(|(at, line)| ScoreLine {
                kills: u16::from(at == 7),
                deaths: u16::from(at == 2),
                assists: 0,
                damage_to_champions: 900,
                damage_mitigated: Some(1500),
                ally_healing: Some(0),
                damage_to_objectives: Some(0),
                gold: 1400,
                vision_score: 3,
                ..line
            })
            .collect();
        assert!(
            rift(&lines)
                .iter()
                .flatten()
                .all(|score| (20..=80).contains(&score.value))
        );
        assert_eq!(rift(&lines).iter().flatten().count(), 10);
    }

    #[test]
    fn missing_data_drops_the_criterion_instead_of_counting_as_zero() {
        let mut lines = game();
        for line in &mut lines {
            line.ally_healing = None;
            line.damage_mitigated = None;
            line.damage_to_objectives = None;
        }
        let kinds: Vec<ScoreReasonKind> = rift(&lines)
            .into_iter()
            .flatten()
            .flat_map(|score| score.reasons)
            .map(|reason| reason.kind)
            .collect();
        assert_eq!(kinds.len(), 20);
        assert!(!kinds.contains(&ScoreReasonKind::Objectives));
        assert!(!kinds.contains(&ScoreReasonKind::Protection));
        let support = rift(&lines).into_iter().nth(4).flatten();
        assert!(support.is_some_and(|score| {
            score
                .reasons
                .iter()
                .all(|r| r.kind != ScoreReasonKind::Damage)
        }));
    }

    #[test]
    fn exact_ties_share_a_place_and_the_next_one_is_skipped() {
        let twins: Vec<ScoreLine> = [true, false]
            .into_iter()
            .flat_map(|ally| WINNERS.iter().map(move |row| line(ally, *row)))
            .collect();
        let values = values(&twins);
        assert_eq!(values[..5], values[5..]);
        let mut places: Vec<u8> = values.iter().flatten().map(|(_, place)| *place).collect();
        places.sort_unstable();
        assert_eq!(places, [1, 1, 3, 3, 5, 5, 7, 7, 9, 9]);
    }

    #[test]
    fn a_player_without_a_role_gets_no_note_and_the_others_keep_theirs() {
        let mut lines = game();
        lines[3].role = None;
        let values = values(&lines);
        assert_eq!((values[3], values[5]), (None, Some((73, 1))));
        assert_eq!(values.iter().flatten().count(), 9);
    }

    #[test]
    fn aram_old_games_and_incomplete_teams_have_no_note() {
        assert_eq!(scores(GameMode::Aram, &game()), []);
        assert_eq!(scores(GameMode::AramMayhem, &game()), []);
        let old: Vec<ScoreLine> = game()
            .into_iter()
            .map(|line| ScoreLine { role: None, ..line })
            .collect();
        assert_eq!(rift(&old), []);
        assert_eq!(rift(&game()[1..]), []);
        assert_eq!(rift(&[]), []);
    }
}
