use std::cmp::Reverse;

use serde::{Deserialize, Serialize};

use crate::live_client::non_negative_f64_to_u32;
use crate::memory::{MatchRecord, ScoreLine};
use crate::state::GameMode;

const RANKS: [RankTier; 4] = [
    RankTier::Gold,
    RankTier::Platinum,
    RankTier::Emerald,
    RankTier::Diamond,
];
const REFERENCE_GAME_MIN: f64 = 30.0;
const LANE_MARGIN_CS: f64 = 8.0;
const FIGHT_SHARE_PCT: f64 = 50.0;
const DAMAGE_SHARE_PCT: f64 = 20.0;
const MIN_TEAM_KILLS: u16 = 5;
const MAX_TITLE_PARTS: usize = 2;
const JUNGLE: usize = 1;
const SUPPORT: usize = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RankTier {
    Gold,
    Platinum,
    Emerald,
    Diamond,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MeasureKind {
    Kda,
    Teamfight,
    Farm,
    Lane,
    Vision,
    Damage,
}

impl MeasureKind {
    const fn label(self) -> &'static str {
        match self {
            Self::Kda => "KDA",
            Self::Teamfight => "Combats",
            Self::Farm => "Farm",
            Self::Lane => "Lane",
            Self::Vision => "Vision",
            Self::Damage => "Dégâts",
        }
    }

    const fn subject(self) -> &'static str {
        match self {
            Self::Kda => "ton KDA",
            Self::Teamfight => "ta présence aux combats",
            Self::Farm => "ton farm",
            Self::Lane => "ta phase de lane",
            Self::Vision => "ta vision",
            Self::Damage => "tes dégâts",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Verdict {
    Below,
    Within,
    Above,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Scale {
    pub ticks: [String; 3],
    pub origin: u32,
    pub value: u32,
    pub low: u32,
    pub median: u32,
    pub high: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Measure {
    pub kind: MeasureKind,
    pub verdict: Verdict,
    pub label: String,
    pub value: String,
    pub reference: String,
    pub detail: String,
    pub advice: String,
    pub scale: Scale,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RankLevel {
    pub rank: RankTier,
    pub title: String,
    pub measures: Vec<Measure>,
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

struct Draft {
    kind: MeasureKind,
    value: String,
    reference: String,
    detail: String,
    advice: String,
    at: f64,
    median: f64,
    low: f64,
    high: f64,
    floor: f64,
    ceiling: f64,
    ticks: [String; 3],
}

impl Draft {
    fn measure(self) -> Measure {
        let place = |v: f64| {
            non_negative_f64_to_u32(
                ((v - self.floor) / (self.ceiling - self.floor) * 1000.0)
                    .round()
                    .min(1000.0),
            )
        };
        let verdict = if self.at <= self.low {
            Verdict::Below
        } else if self.at >= self.high {
            Verdict::Above
        } else {
            Verdict::Within
        };
        Measure {
            kind: self.kind,
            verdict,
            label: String::from(self.kind.label()),
            value: self.value,
            reference: self.reference,
            detail: self.detail,
            advice: if verdict == Verdict::Below {
                self.advice
            } else {
                String::new()
            },
            scale: Scale {
                ticks: self.ticks,
                origin: place(0.0),
                value: place(self.at),
                low: place(self.low),
                median: place(self.median),
                high: place(self.high),
            },
        }
    }
}

fn ceiling(highest: f64, steps: &[f64]) -> f64 {
    steps
        .iter()
        .copied()
        .find(|&step| highest <= step)
        .or_else(|| steps.last().copied())
        .unwrap_or(highest)
}

fn ticks(top: f64, unit: &str) -> [String; 3] {
    let decimals = usize::from(top % 2.0 > 0.0);
    [
        String::from("0"),
        fr(top / 2.0, decimals),
        format!("{}{unit}", fr(top, 0)),
    ]
}

fn minutes(record: &MatchRecord) -> f64 {
    f64::from(record.duration_sec.max(60)) / 60.0
}

fn farm(record: &MatchRecord, row: usize, col: usize) -> Draft {
    let at = f64::from(record.creep_score) / minutes(record);
    let median = CS_PER_MIN[row][col];
    let top = ceiling(at.max(median * 1.2), &[10.0, 12.0, 14.0]);
    Draft {
        kind: MeasureKind::Farm,
        value: format!("{} CS/min", fr(at, 1)),
        reference: format!("médiane {}", fr(median, 1)),
        detail: format!(
            "{} CS en {} min",
            record.creep_score,
            fr(minutes(record), 0)
        ),
        advice: String::from(
            "Vise 80 CS à 10 min : derniers coups sous la tour, et ne quitte ta vague que si elle est poussée.",
        ),
        at,
        median,
        low: median * 0.9,
        high: median * 1.1,
        floor: 0.0,
        ceiling: top,
        ticks: ticks(top, ""),
    }
}

fn kda(record: &MatchRecord, row: usize, col: usize) -> Draft {
    let at = f64::from(record.kills + record.assists) / f64::from(record.deaths.max(1));
    let median = KDA[row][col];
    let top = ceiling(at.max(median * 1.5), &[5.0, 10.0, 20.0]);
    Draft {
        kind: MeasureKind::Kda,
        value: fr(at, 1),
        reference: format!("médiane {}", fr(median, 1)),
        detail: format!("{}/{}/{}", record.kills, record.deaths, record.assists),
        advice: String::from(
            "Avant de pousser seul, compte les adversaires visibles sur la minimap : s'il en manque deux, recule.",
        ),
        at,
        median,
        low: median * 0.75,
        high: median * 1.3,
        floor: 0.0,
        ceiling: top,
        ticks: ticks(top, ""),
    }
}

fn vision(record: &MatchRecord, me: &ScoreLine, row: usize, col: usize) -> Draft {
    let at = f64::from(me.vision_score) * REFERENCE_GAME_MIN / minutes(record);
    let median = VISION_PER_GAME[row][col];
    let top = ceiling(
        at.max(median * 1.3),
        &[40.0, 60.0, 80.0, 120.0, 160.0, 200.0],
    );
    Draft {
        kind: MeasureKind::Vision,
        value: format!("{} par 30 min", fr(at, 0)),
        reference: format!("médiane {}", fr(median, 0)),
        detail: format!(
            "Score de vision de {} en {} min",
            me.vision_score,
            fr(minutes(record), 0)
        ),
        advice: String::from(
            "Achète une balise de contrôle à chaque retour et pose-la sur le chemin du jungler adverse.",
        ),
        at,
        median,
        low: median * 0.8,
        high: median * 1.2,
        floor: 0.0,
        ceiling: top,
        ticks: ticks(top, ""),
    }
}

fn lane(record: &MatchRecord) -> Option<Draft> {
    let cs = record.timeline.lane_cs?;
    let opponent = record.opponent.as_deref()?;
    let at = f64::from(cs.mine) - f64::from(cs.theirs);
    let sign = if at > 0.0 {
        "+"
    } else if at < 0.0 {
        "−"
    } else {
        ""
    };
    let top = ceiling(at.abs(), &[20.0, 40.0, 80.0]);
    Some(Draft {
        kind: MeasureKind::Lane,
        value: format!("{sign}{} CS", fr(at.abs(), 0)),
        reference: format!("contre {opponent}"),
        detail: format!(
            "{} CS contre {} pour {opponent} à {} min",
            cs.mine,
            cs.theirs,
            cs.sec / 60
        ),
        advice: format!(
            "Contre {opponent}, prends tes derniers coups d'abord et n'échange que quand il vient de rater un sort."
        ),
        at,
        median: 0.0,
        low: -LANE_MARGIN_CS,
        high: LANE_MARGIN_CS,
        floor: -top,
        ceiling: top,
        ticks: [
            format!("−{}", fr(top, 0)),
            String::from("0"),
            format!("+{}", fr(top, 0)),
        ],
    })
}

fn teamfight(me: &ScoreLine, allies: &[&ScoreLine]) -> Option<Draft> {
    let team_kills: u16 = allies.iter().map(|p| p.kills).sum();
    if team_kills < MIN_TEAM_KILLS {
        return None;
    }
    let share = f64::from(me.kills + me.assists) / f64::from(team_kills) * 100.0;
    Some(Draft {
        kind: MeasureKind::Teamfight,
        value: format!("{} % des kills", fr(share, 0)),
        reference: format!("repère {} %", fr(FIGHT_SHARE_PCT, 0)),
        detail: format!(
            "Impliqué dans {} des {team_kills} kills de ton équipe",
            me.kills + me.assists
        ),
        advice: String::from(
            "Après ta vague, regarde la minimap : rejoins le combat quand ton jungler est déjà sur place.",
        ),
        at: share,
        median: FIGHT_SHARE_PCT,
        low: FIGHT_SHARE_PCT * 0.8,
        high: FIGHT_SHARE_PCT * 1.3,
        floor: 0.0,
        ceiling: 100.0,
        ticks: ticks(100.0, " %"),
    })
}

fn damage(me: &ScoreLine, allies: &[&ScoreLine]) -> Option<Draft> {
    let total: u32 = allies.iter().map(|p| p.damage_to_champions).sum();
    if total == 0 {
        return None;
    }
    let share = f64::from(me.damage_to_champions) / f64::from(total) * 100.0;
    let place = 1 + allies
        .iter()
        .filter(|p| p.damage_to_champions > me.damage_to_champions)
        .count();
    let top = ceiling(share, &[40.0, 60.0, 80.0, 100.0]);
    Some(Draft {
        kind: MeasureKind::Damage,
        value: format!("{} % de l'équipe", fr(share, 0)),
        reference: format!("repère {} %", fr(DAMAGE_SHARE_PCT, 0)),
        detail: if place == 1 {
            String::from("Plus gros total de ton équipe contre les champions")
        } else {
            format!("{place}e total de ton équipe contre les champions")
        },
        advice: String::from(
            "Place-toi pour toucher la ligne de front adverse sans t'exposer : tes sorts doivent partir à chaque combat.",
        ),
        at: share,
        median: DAMAGE_SHARE_PCT,
        low: DAMAGE_SHARE_PCT * 0.75,
        high: DAMAGE_SHARE_PCT * 1.3,
        floor: 0.0,
        ceiling: top,
        ticks: ticks(top, " %"),
    })
}

fn measures(record: &MatchRecord, row: usize) -> Vec<Measure> {
    let board = &record.timeline.scoreboard;
    let me = board.iter().find(|p| p.local);
    let allies: Vec<&ScoreLine> = board.iter().filter(|p| p.ally).collect();
    let rift = !matches!(record.mode, GameMode::Aram | GameMode::AramMayhem);
    let col = role_column(&record.role).filter(|_| rift);
    let mut drafts: Vec<Draft> = Vec::new();
    drafts.extend(col.map(|col| kda(record, row, col)));
    drafts.extend(me.and_then(|me| teamfight(me, &allies)));
    if let Some(col) = col.filter(|&col| col != SUPPORT) {
        drafts.push(farm(record, row, col));
        if col != JUNGLE {
            drafts.extend(lane(record));
        }
    }
    drafts.extend(me.zip(col).map(|(me, col)| vision(record, me, row, col)));
    if col != Some(SUPPORT) {
        drafts.extend(me.and_then(|me| damage(me, &allies)));
    }
    let mut found: Vec<Measure> = drafts.into_iter().map(Draft::measure).collect();
    found.sort_by_key(|m| Reverse((m.verdict == Verdict::Below, shortfall(&m.scale))));
    found
}

fn shortfall(scale: &Scale) -> u32 {
    let margin = scale.median.saturating_sub(scale.low).max(1);
    if scale.value > scale.low {
        return 0;
    }
    (scale.median - scale.value) * 100 / margin
}

fn clause(measures: &[Measure], verdict: Verdict, adjective: &str) -> Option<String> {
    let subjects: Vec<MeasureKind> = measures
        .iter()
        .filter(|m| m.verdict == verdict)
        .map(|m| m.kind)
        .take(MAX_TITLE_PARTS)
        .collect();
    let names: Vec<&str> = subjects.iter().map(|kind| kind.subject()).collect();
    let (verb, plural) = match subjects.as_slice() {
        [] => return None,
        [one] if *one != MeasureKind::Damage => ("est", ""),
        _ => ("sont", "s"),
    };
    let ending = if verdict == Verdict::Above {
        plural
    } else {
        ""
    };
    Some(format!("{} {verb} {adjective}{ending}", names.join(" et ")))
}

fn title(measures: &[Measure]) -> String {
    let parts: Vec<String> = [(Verdict::Above, "solide"), (Verdict::Below, "en retard")]
        .into_iter()
        .filter_map(|(verdict, adjective)| clause(measures, verdict, adjective))
        .collect();
    if parts.is_empty() {
        return String::from("Rien ne dépasse et rien ne décroche, tout est dans la moyenne");
    }
    let text = parts.join(", ");
    let mut letters = text.chars();
    letters
        .next()
        .map_or_default(|first| first.to_uppercase().chain(letters).collect())
}

#[must_use]
pub fn levels(record: &MatchRecord) -> Vec<RankLevel> {
    RANKS
        .iter()
        .enumerate()
        .map(|(row, &rank)| {
            let measures = measures(record, row);
            RankLevel {
                rank,
                title: title(&measures),
                measures,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{MeasureKind, RankLevel, Verdict, levels};
    use crate::memory::{LaneCs, MatchOutcome, MatchRecord, MatchTimeline, ScoreLine};
    use crate::state::GameMode;

    fn line(ally: bool, local: bool, ka: (u16, u16), dmg: u32, vis: u16) -> ScoreLine {
        ScoreLine {
            ally,
            local,
            kills: ka.0,
            assists: ka.1,
            damage_to_champions: dmg,
            vision_score: vis,
            ..ScoreLine::default()
        }
    }

    fn rec(mode: GameMode, cs: u16, scoreboard: Vec<ScoreLine>) -> MatchRecord {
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
            creep_score: cs,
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

    fn emerald(record: &MatchRecord) -> Option<RankLevel> {
        levels(record).into_iter().nth(2)
    }

    #[test]
    fn rift_measures_compare_to_rank_medians_worst_first() {
        use MeasureKind as M;
        use Verdict as V;
        let game = rec(
            GameMode::RankedSolo,
            210,
            vec![
                line(true, true, (8, 10), 30_000, 12),
                line(true, false, (4, 6), 15_000, 20),
                line(true, false, (3, 5), 12_000, 25),
                line(false, false, (5, 3), 20_000, 30),
            ],
        );
        let level = emerald(&game);
        let seen: Vec<(M, V)> = level
            .iter()
            .flat_map(|l| l.measures.iter().map(|m| (m.kind, m.verdict)))
            .collect();
        assert_eq!(
            seen,
            [
                (M::Vision, V::Below),
                (M::Lane, V::Below),
                (M::Kda, V::Above),
                (M::Teamfight, V::Above),
                (M::Farm, V::Within),
                (M::Damage, V::Above),
            ]
        );
        assert_eq!(
            level.as_ref().map(|l| l.title.as_str()),
            Some(
                "Ton KDA et ta présence aux combats sont solides, ta vision et ta phase de lane sont en retard"
            )
        );
        let lane = level.iter().flat_map(|l| &l.measures).nth(1);
        assert_eq!(
            lane.map(|m| (m.value.as_str(), m.scale.origin, m.scale.value, m.scale.low)),
            Some(("−12 CS", 500, 200, 300))
        );
    }

    #[test]
    fn aram_keeps_only_game_relative_measures() {
        let aram = rec(
            GameMode::Aram,
            60,
            vec![
                line(true, true, (1, 2), 5_000, 0),
                line(true, false, (10, 10), 40_000, 0),
            ],
        );
        let level = emerald(&aram);
        assert_eq!(
            level.as_ref().map(|l| l.title.as_str()),
            Some("Ta présence aux combats et tes dégâts sont en retard")
        );
        assert_eq!(level.map(|l| l.measures.len()), Some(2));
    }
}
