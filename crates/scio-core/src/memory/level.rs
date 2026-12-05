use serde::{Deserialize, Serialize};

use crate::memory::{MatchRecord, ScoreLine};
use crate::state::GameMode;

const LADDER: [RankTier; 7] = [
    RankTier::Iron,
    RankTier::Bronze,
    RankTier::Silver,
    RankTier::Gold,
    RankTier::Platinum,
    RankTier::Emerald,
    RankTier::Diamond,
];
const RANKS: [RankTier; 4] = [
    RankTier::Gold,
    RankTier::Platinum,
    RankTier::Emerald,
    RankTier::Diamond,
];
const REFERENCE_GAME_SEC: f64 = 1800.0;
const LANE_SWING_CS: i32 = 8;
const MIN_TEAM_KILLS: u16 = 5;
const JUNGLE: usize = 1;
const SUPPORT: usize = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RankTier {
    Iron,
    Bronze,
    Silver,
    Gold,
    Platinum,
    Emerald,
    Diamond,
}

impl RankTier {
    const fn label(self) -> &'static str {
        match self {
            Self::Iron => "Fer",
            Self::Bronze => "Bronze",
            Self::Silver => "Argent",
            Self::Gold => "Or",
            Self::Platinum => "Platine",
            Self::Emerald => "Émeraude",
            Self::Diamond => "Diamant",
        }
    }

    fn step(self) -> usize {
        LADDER.iter().position(|&r| r == self).unwrap_or(0)
    }

    fn row(self) -> usize {
        self.step().saturating_sub(3)
    }

    fn up(self, steps: usize) -> Self {
        LADDER[(self.step() + steps).min(LADDER.len() - 1)]
    }

    fn down(self, steps: usize) -> Self {
        LADDER[self.step().saturating_sub(steps)]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum BadgeKind {
    Farm,
    Kda,
    Vision,
    Lane,
    Teamfight,
    Damage,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Badge {
    pub kind: BadgeKind,
    pub good: bool,
    pub label: String,
    pub value: String,
    pub title: String,
    pub detail: String,
    pub advice: String,
    pub ratio_pct: u16,
    pub reached: RankTier,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RankBadges {
    pub rank: RankTier,
    pub badges: Vec<Badge>,
}

const CS_PER_MIN: [[f64; 5]; 4] = [
    [6.2, 6.3, 6.1, 6.3, 1.4],
    [6.5, 6.3, 6.2, 6.7, 1.3],
    [6.8, 6.6, 6.8, 7.1, 1.3],
    [6.9, 6.7, 6.7, 7.2, 1.2],
];
const KDA: [[f64; 5]; 4] = [
    [1.67, 2.47, 2.12, 2.14, 2.50],
    [1.70, 2.50, 2.00, 2.11, 2.60],
    [1.71, 2.57, 2.20, 2.33, 2.86],
    [2.00, 2.71, 2.11, 2.29, 2.71],
];
const VISION_PER_GAME: [[f64; 5]; 4] = [
    [25.0, 28.0, 26.0, 23.0, 74.0],
    [25.0, 29.0, 23.0, 23.0, 77.0],
    [26.0, 28.0, 23.0, 22.0, 78.0],
    [26.0, 28.0, 23.0, 20.0, 81.0],
];

fn role_column(role: &str) -> Option<usize> {
    match role.to_ascii_uppercase().as_str() {
        "TOP" => Some(0),
        "JUNGLE" => Some(JUNGLE),
        "MIDDLE" | "MID" => Some(2),
        "BOTTOM" | "ADC" => Some(3),
        "UTILITY" | "SUPPORT" => Some(SUPPORT),
        _ => None,
    }
}

fn fr(value: f64, decimals: usize) -> String {
    format!("{value:.decimals$}").replace('.', ",")
}

fn ratio_pct(ratio: f64) -> u16 {
    let clamped = (ratio * 100.0).round().clamp(0.0, 300.0);
    format!("{clamped:.0}").parse().unwrap_or(100)
}

struct Draft {
    kind: BadgeKind,
    label: &'static str,
    value: String,
    good_title: &'static str,
    bad_title: &'static str,
    detail: String,
    advice: String,
}

impl Draft {
    fn judge(
        self,
        ratio: f64,
        (good_at, bad_at): (f64, f64),
        (reached, rank): (RankTier, RankTier),
    ) -> Option<(f64, Badge)> {
        let good = ratio >= good_at;
        if !good && ratio > bad_at {
            return None;
        }
        let reached = if good {
            reached.max(rank)
        } else {
            reached.min(rank.down(1))
        };
        let strength = if good {
            ratio / good_at
        } else {
            bad_at / ratio.max(0.01)
        };
        Some((
            strength,
            Badge {
                kind: self.kind,
                good,
                label: String::from(self.label),
                value: self.value,
                title: String::from(if good {
                    self.good_title
                } else {
                    self.bad_title
                }),
                detail: self.detail,
                advice: if good { String::new() } else { self.advice },
                ratio_pct: ratio_pct(ratio),
                reached,
            },
        ))
    }
}

fn climb(value: f64, table: &[[f64; 5]; 4], col: usize) -> RankTier {
    if let Some(highest) = table.iter().rposition(|row| value >= row[col]) {
        return RANKS[highest];
    }
    let ratio = value / table[0][col];
    if ratio >= 0.85 {
        RankTier::Silver
    } else if ratio >= 0.7 {
        RankTier::Bronze
    } else {
        RankTier::Iron
    }
}

fn relative(rank: RankTier, ratio: f64, (good_at, bad_at): (f64, f64)) -> RankTier {
    if ratio >= good_at {
        rank.up(if ratio >= good_at * 1.3 { 2 } else { 1 })
    } else if ratio <= bad_at * 0.55 {
        rank.down(3)
    } else if ratio <= bad_at * 0.75 {
        rank.down(2)
    } else {
        rank.down(1)
    }
}

impl Draft {
    fn judge_relative(
        self,
        ratio: f64,
        bounds: (f64, f64),
        rank: RankTier,
    ) -> Option<(f64, Badge)> {
        self.judge(ratio, bounds, (relative(rank, ratio, bounds), rank))
    }
}

fn minutes(record: &MatchRecord) -> f64 {
    f64::from(record.duration_sec.max(60)) / 60.0
}

fn farm(record: &MatchRecord, rank: RankTier, col: usize) -> Option<(f64, Badge)> {
    if col == SUPPORT {
        return None;
    }
    let value = f64::from(record.creep_score) / minutes(record);
    let median = CS_PER_MIN[rank.row()][col];
    Draft {
        kind: BadgeKind::Farm,
        label: "Farm",
        value: format!("{}/min", fr(value, 1)),
        good_title: "Farm solide",
        bad_title: "Farm en retard",
        detail: format!("{} CS/min · médiane {} {}", fr(value, 1), rank.label(), fr(median, 1)),
        advice: String::from(
            "Vise 80 CS à 10 min : derniers coups sous la tour, et ne quitte ta vague que si elle est poussée.",
        ),
    }
    .judge(value / median, (1.1, 0.9), (climb(value, &CS_PER_MIN, col), rank))
}

fn kda(record: &MatchRecord, rank: RankTier, col: usize) -> Option<(f64, Badge)> {
    let value = f64::from(record.kills + record.assists) / f64::from(record.deaths.max(1));
    let median = KDA[rank.row()][col];
    Draft {
        kind: BadgeKind::Kda,
        label: "KDA",
        value: fr(value, 1),
        good_title: "KDA solide",
        bad_title: "Trop de morts",
        detail: format!(
            "{}/{}/{} · KDA {} · médiane {} {}",
            record.kills,
            record.deaths,
            record.assists,
            fr(value, 1),
            rank.label(),
            fr(median, 1)
        ),
        advice: String::from(
            "Avant de pousser seul, compte les adversaires visibles sur la minimap : s'il en manque deux, recule.",
        ),
    }
    .judge(value / median, (1.3, 0.75), (climb(value, &KDA, col), rank))
}

fn vision(
    record: &MatchRecord,
    me: &ScoreLine,
    rank: RankTier,
    col: usize,
) -> Option<(f64, Badge)> {
    let median = VISION_PER_GAME[rank.row()][col];
    let scaled =
        f64::from(me.vision_score) * REFERENCE_GAME_SEC / f64::from(record.duration_sec.max(60));
    Draft {
        kind: BadgeKind::Vision,
        label: "Vision",
        value: me.vision_score.to_string(),
        good_title: "Bonne vision",
        bad_title: "Vision faible",
        detail: format!(
            "Score {} en {:.0} min · médiane {} {} sur une partie",
            me.vision_score,
            minutes(record),
            rank.label(),
            fr(median, 0)
        ),
        advice: String::from(
            "Achète une balise de contrôle à chaque retour et pose-la sur le chemin du jungler adverse.",
        ),
    }
    .judge(scaled / median, (1.2, 0.8), (climb(scaled, &VISION_PER_GAME, col), rank))
}

fn lane(record: &MatchRecord, rank: RankTier) -> Option<(f64, Badge)> {
    let cs = record.timeline.lane_cs?;
    let opponent = record.opponent.as_deref()?;
    let diff = i32::from(cs.mine) - i32::from(cs.theirs);
    let sign = match diff.signum() {
        1 => "+",
        -1 => "−",
        _ => "",
    };
    Draft {
        kind: BadgeKind::Lane,
        label: "Lane",
        value: format!("{sign}{} CS", diff.unsigned_abs()),
        good_title: "Lane gagnée",
        bad_title: "Lane perdue",
        detail: format!(
            "{} CS contre {} pour {opponent} à {} min",
            cs.mine,
            cs.theirs,
            cs.sec / 60
        ),
        advice: format!(
            "Contre {opponent}, prends tes derniers coups d'abord et n'échange que quand il vient de rater un sort."
        ),
    }
    .judge_relative(
        1.0 + f64::from(diff) / f64::from(LANE_SWING_CS * 4),
        (1.25, 0.75),
        rank,
    )
}

fn teamfight(me: &ScoreLine, allies: &[&ScoreLine], rank: RankTier) -> Option<(f64, Badge)> {
    let team_kills: u16 = allies.iter().map(|p| p.kills).sum();
    if team_kills < MIN_TEAM_KILLS {
        return None;
    }
    let share = f64::from(me.kills + me.assists) / f64::from(team_kills);
    Draft {
        kind: BadgeKind::Teamfight,
        label: "Combats",
        value: format!("{} %", fr(share * 100.0, 0)),
        good_title: "Présent aux combats",
        bad_title: "Absent des combats",
        detail: format!(
            "Impliqué dans {} des {team_kills} kills de ton équipe",
            me.kills + me.assists
        ),
        advice: String::from(
            "Après ta vague, regarde la minimap : rejoins le combat quand ton jungler est déjà sur place.",
        ),
    }
    .judge_relative(share / 0.5, (1.3, 0.8), rank)
}

fn damage(
    me: &ScoreLine,
    allies: &[&ScoreLine],
    col: Option<usize>,
    rank: RankTier,
) -> Option<(f64, Badge)> {
    if col == Some(SUPPORT) {
        return None;
    }
    let total: u32 = allies.iter().map(|p| p.damage_to_champions).sum();
    if total == 0 {
        return None;
    }
    let share = f64::from(me.damage_to_champions) / f64::from(total);
    let place = 1 + allies
        .iter()
        .filter(|p| p.damage_to_champions > me.damage_to_champions)
        .count();
    Draft {
        kind: BadgeKind::Damage,
        label: "Dégâts",
        value: format!("{} %", fr(share * 100.0, 0)),
        good_title: "Gros dégâts",
        bad_title: "Peu de dégâts",
        detail: format!("{} % des dégâts de ton équipe aux champions · {place}e de l'équipe", fr(share * 100.0, 0)),
        advice: String::from(
            "Place-toi pour toucher la ligne de front adverse sans t'exposer : tes sorts doivent partir à chaque combat.",
        ),
    }
    .judge_relative(share / 0.2, (1.3, 0.75), rank)
}

fn rank_badges(record: &MatchRecord, rank: RankTier) -> Vec<Badge> {
    let board = &record.timeline.scoreboard;
    let me = board.iter().find(|p| p.local);
    let allies: Vec<&ScoreLine> = board.iter().filter(|p| p.ally).collect();
    let rift = !matches!(record.mode, GameMode::Aram | GameMode::AramMayhem);
    let col = role_column(&record.role).filter(|_| rift);
    let mut found: Vec<(f64, Badge)> = Vec::new();
    if let Some(col) = col {
        found.extend(farm(record, rank, col));
        found.extend(kda(record, rank, col));
        if let Some(me) = me {
            found.extend(vision(record, me, rank, col));
        }
        if col != JUNGLE && col != SUPPORT {
            found.extend(lane(record, rank));
        }
    }
    if let Some(me) = me {
        found.extend(teamfight(me, &allies, rank));
        found.extend(damage(me, &allies, col, rank));
    }
    found.sort_by(|a, b| b.1.good.cmp(&a.1.good).then(b.0.total_cmp(&a.0)));
    found.into_iter().map(|(_, badge)| badge).collect()
}

#[must_use]
pub fn levels(record: &MatchRecord) -> Vec<RankBadges> {
    RANKS
        .iter()
        .map(|&rank| RankBadges {
            rank,
            badges: rank_badges(record, rank),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{BadgeKind, RankTier, VISION_PER_GAME, climb, levels};
    use crate::memory::{LaneCs, MatchOutcome, MatchRecord, MatchTimeline, ScoreLine};
    use crate::state::GameMode;

    #[test]
    fn climb_takes_the_highest_median_beaten_even_when_medians_dip() {
        assert_eq!(climb(24.0, &VISION_PER_GAME, 2), RankTier::Diamond);
        assert_eq!(climb(22.5, &VISION_PER_GAME, 2), RankTier::Silver);
    }

    fn line(
        ally: bool,
        local: bool,
        (kills, assists): (u16, u16),
        damage: u32,
        vision: u16,
    ) -> ScoreLine {
        ScoreLine {
            ally,
            local,
            kills,
            assists,
            damage_to_champions: damage,
            vision_score: vision,
            ..ScoreLine::default()
        }
    }

    fn record(mode: GameMode, creep_score: u16, scoreboard: Vec<ScoreLine>) -> MatchRecord {
        MatchRecord {
            id: 1,
            game_id: Some(1),
            ended_at_ms: 0,
            mode,
            champion_id: 103,
            champion: String::from("Ahri"),
            role: String::from("MIDDLE"),
            opponent: Some(String::from("Zed")),
            outcome: MatchOutcome::Win,
            duration_sec: 1800,
            kills: 8,
            deaths: 2,
            assists: 10,
            creep_score,
            page: None,
            augments: Vec::new(),
            timeline: MatchTimeline {
                lane_cs: Some(LaneCs {
                    sec: 600,
                    mine: 70,
                    theirs: 82,
                }),
                scoreboard,
                ..MatchTimeline::default()
            },
            lesson: None,
        }
    }

    fn kinds(record: &MatchRecord, rank: RankTier, good: bool) -> Vec<BadgeKind> {
        levels(record)
            .into_iter()
            .find(|level| level.rank == rank)
            .map_or_default(|level| {
                level
                    .badges
                    .into_iter()
                    .filter(|b| b.good == good)
                    .map(|b| b.kind)
                    .collect()
            })
    }

    #[test]
    fn rift_badges_compare_to_rank_medians_and_the_game() {
        let board = vec![
            line(true, true, (8, 10), 30_000, 12),
            line(true, false, (4, 6), 15_000, 20),
            line(true, false, (3, 5), 12_000, 25),
            line(false, false, (5, 3), 20_000, 30),
        ];
        let game = record(GameMode::RankedSolo, 210, board);
        let good = kinds(&game, RankTier::Emerald, true);
        let bad = kinds(&game, RankTier::Emerald, false);
        assert!(good.contains(&BadgeKind::Kda));
        assert!(good.contains(&BadgeKind::Teamfight));
        assert!(good.contains(&BadgeKind::Damage));
        assert!(bad.contains(&BadgeKind::Lane));
        assert!(bad.contains(&BadgeKind::Vision));
        assert!(!good.contains(&BadgeKind::Farm) && !bad.contains(&BadgeKind::Farm));
        assert!(kinds(&game, RankTier::Gold, true).contains(&BadgeKind::Farm));
    }

    #[test]
    fn badges_carry_the_rank_their_stat_reaches() {
        let board = vec![
            line(true, true, (8, 10), 30_000, 12),
            line(true, false, (4, 6), 15_000, 20),
        ];
        let game = record(GameMode::RankedSolo, 210, board);
        let emerald = levels(&game)
            .into_iter()
            .find(|level| level.rank == RankTier::Emerald)
            .map_or_default(|level| level.badges);
        let reached = |kind: BadgeKind| emerald.iter().find(|b| b.kind == kind).map(|b| b.reached);
        assert_eq!(reached(BadgeKind::Kda), Some(RankTier::Diamond));
        assert_eq!(reached(BadgeKind::Vision), Some(RankTier::Iron));
        assert_eq!(reached(BadgeKind::Lane), Some(RankTier::Platinum));
    }

    #[test]
    fn aram_keeps_only_game_relative_badges() {
        let board = vec![
            line(true, true, (1, 2), 5_000, 0),
            line(true, false, (10, 10), 40_000, 0),
        ];
        let game = record(GameMode::Aram, 60, board);
        let all: Vec<BadgeKind> = levels(&game)
            .into_iter()
            .flat_map(|level| level.badges.into_iter().map(|b| b.kind))
            .collect();
        assert!(
            all.iter()
                .all(|k| matches!(k, BadgeKind::Teamfight | BadgeKind::Damage))
        );
        assert_ne!(all.len(), 0);
    }
}
