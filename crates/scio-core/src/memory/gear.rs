use serde::{Deserialize, Serialize};

use crate::memory::{CurveMark, Finding, FindingKind, GoldPoint};

pub const EVEN_GOLD: f64 = 3000.0;
const MIN_SIDE_SEC: u32 = 300;
const CAUSE_BEFORE_SEC: u32 = 120;
const CAUSE_AFTER_SEC: u32 = 30;
const BARON_LABEL: &str = "Baron Nashor";
const TEAMFIGHT_PREFIX: &str = "Teamfight ";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GearStory {
    pub title: String,
    pub detail: String,
    pub conclusive: bool,
    pub ahead: bool,
    pub split_sec: Option<u32>,
    pub cause: Option<CurveMark>,
}

#[derive(Debug, Clone, Copy)]
struct Span {
    start: u32,
    length: f64,
    diff: f64,
}

struct Split {
    sec: u32,
    before: f64,
    after: f64,
}

fn mean(spans: &[Span]) -> f64 {
    let length: f64 = spans.iter().map(|s| s.length).sum();
    let area: f64 = spans.iter().map(|s| s.length * s.diff).sum();
    if length > 0.0 { area / length } else { 0.0 }
}

fn spans(points: &[GoldPoint], end: u32) -> Vec<Span> {
    let ends = points
        .iter()
        .skip(1)
        .map(|p| p.sec)
        .chain(std::iter::once(end));
    points
        .iter()
        .zip(ends)
        .map(|(point, next)| Span {
            start: point.sec,
            length: f64::from(next.saturating_sub(point.sec)),
            diff: f64::from(point.diff),
        })
        .collect()
}

fn best_split(spans: &[Span], end: u32) -> Option<Split> {
    let first = spans.first()?.start;
    (1..spans.len())
        .filter_map(|index| {
            let sec = spans[index].start;
            if sec.saturating_sub(first) < MIN_SIDE_SEC || end.saturating_sub(sec) < MIN_SIDE_SEC {
                return None;
            }
            let (left, right) = spans.split_at(index);
            let split = Split {
                sec,
                before: mean(left),
                after: mean(right),
            };
            let weight = f64::from(sec - first) * f64::from(end - sec);
            Some((weight * (split.after - split.before).powi(2), split))
        })
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, split)| split)
}

fn clock(sec: u32) -> String {
    format!("{}:{:02}", sec / 60, sec % 60)
}

fn signed(gold: f64) -> String {
    let hundreds: i32 = format!("{:.0}", gold / 100.0).parse().unwrap_or(0);
    let amount = hundreds.unsigned_abs() * 100;
    let sign = match hundreds.signum() {
        1 => "+",
        -1 => "−",
        _ => "",
    };
    if amount >= 1000 {
        format!("{sign}{} {:03}", amount / 1000, amount % 1000)
    } else {
        format!("{sign}{amount}")
    }
}

const fn ordinal(rank: usize) -> &'static str {
    match rank {
        2 => "deuxième ",
        3 => "troisième ",
        4 => "quatrième ",
        _ => "",
    }
}

fn cause_text(cause: &CurveMark, marks: &[CurveMark]) -> String {
    if let Some(tally) = cause.label.strip_prefix(TEAMFIGHT_PREFIX) {
        let won = if cause.ally { "gagné" } else { "perdu" };
        return format!("un combat {won} {}", tally.replace('-', " à "));
    }
    if cause.label.starts_with("Larves") {
        return format!(
            "{} {}",
            if cause.ally { "vos" } else { "leurs" },
            cause.label
        );
    }
    let owner = if cause.ally { "votre" } else { "leur" };
    if cause.label != BARON_LABEL {
        return format!("{owner} {}", cause.label);
    }
    let rank = marks
        .iter()
        .filter(|m| m.label == BARON_LABEL && m.ally == cause.ally && m.sec <= cause.sec)
        .count();
    format!("{owner} {}Baron", ordinal(rank))
}

fn find_cause(marks: &[CurveMark], split: u32, ally: bool) -> Option<&CurveMark> {
    marks
        .iter()
        .filter(|m| {
            m.ally == ally && m.sec + CAUSE_BEFORE_SEC >= split && m.sec <= split + CAUSE_AFTER_SEC
        })
        .max_by_key(|m| {
            let fight = m.label.starts_with(TEAMFIGHT_PREFIX);
            (!fight, m.label == BARON_LABEL, m.sec)
        })
}

fn turning_title(split: &Split, cause: Option<&CurveMark>, marks: &[CurveMark]) -> String {
    let sec = cause.map_or(split.sec, |m| m.sec);
    let when = cause.map_or_else(
        || format!("à {}", clock(sec)),
        |m| format!("après {}", cause_text(m, marks)),
    );
    let gains = split.after > split.before;
    if split.before.abs() < EVEN_GOLD {
        let minutes = sec / 60;
        return if gains {
            format!("À égalité pendant {minutes} minutes, vous prenez l'avantage {when}")
        } else {
            format!("À égalité pendant {minutes} minutes, la partie bascule {when}")
        };
    }
    match (split.before > 0.0, gains) {
        (true, true) => format!("Déjà devant, vous creusez l'écart {when}"),
        (true, false) => format!("Vous meniez jusqu'à {}, l'avance fond {when}", clock(sec)),
        (false, true) => format!("En retard jusqu'à {}, vous revenez {when}", clock(sec)),
        (false, false) => format!("Déjà derrière, l'écart se creuse {when}"),
    }
}

#[must_use]
pub fn story(points: &[GoldPoint], end: u32, marks: &[CurveMark]) -> Option<GearStory> {
    let spans = spans(points, end);
    if end.saturating_sub(spans.first()?.start) < 2 * MIN_SIDE_SEC {
        return None;
    }
    let turn = best_split(&spans, end).filter(|s| (s.after - s.before).abs() >= EVEN_GOLD);
    if let Some(split) = turn {
        let ahead = split.after > split.before;
        let cause = find_cause(marks, split.sec, ahead);
        return Some(GearStory {
            title: turning_title(&split, cause, marks),
            detail: format!(
                "En moyenne {} or avant {}, {} ensuite.",
                signed(split.before),
                clock(split.sec),
                signed(split.after)
            ),
            conclusive: true,
            ahead,
            split_sec: Some(split.sec),
            cause: cause.map(|mark| CurveMark {
                sec: mark.sec,
                label: cause_text(mark, marks),
                ally: mark.ally,
            }),
        });
    }
    let average = mean(&spans);
    let conclusive = average.abs() >= EVEN_GOLD;
    let title = match (conclusive, average > 0.0) {
        (true, true) => "Votre équipe est mieux équipée toute la partie",
        (true, false) => "L'équipe adverse est mieux équipée toute la partie",
        (false, _) => "Les deux équipes sont restées à égalité d'équipement",
    };
    Some(GearStory {
        title: String::from(title),
        detail: format!("Écart moyen de {} or sur la partie.", signed(average)),
        conclusive,
        ahead: average > 0.0,
        split_sec: None,
        cause: None,
    })
}

#[must_use]
pub fn finding(story: &GearStory) -> Option<Finding> {
    let (kind, advice) = if story.ahead {
        (
            FindingKind::GearWon,
            "Convertis ton avance en objectif (dragon, tour) avant qu'elle ne retombe.",
        )
    } else {
        (
            FindingKind::GearLost,
            "Évite les combats sans vision et regroupe-toi avant l'objectif suivant.",
        )
    };
    story.conclusive.then(|| Finding {
        kind,
        text: story.title.clone(),
        advice: String::from(advice),
    })
}

#[cfg(test)]
mod tests {
    use super::{finding, story};
    use crate::memory::{CurveMark, FindingKind, GoldPoint};

    const END: u32 = 2557;

    fn points(diff_at: impl Fn(u32) -> i32) -> Vec<GoldPoint> {
        (0..=42)
            .map(|minute| GoldPoint {
                sec: minute * 60,
                diff: diff_at(minute),
            })
            .collect()
    }

    fn mark(sec: u32, label: &str, ally: bool) -> CurveMark {
        CurveMark {
            sec,
            label: String::from(label),
            ally,
        }
    }

    fn title(diff_at: impl Fn(u32) -> i32, marks: &[CurveMark]) -> Option<String> {
        story(&points(diff_at), END, marks).map(|s| s.title)
    }

    #[test]
    fn names_the_turn_and_its_cause() {
        let marks = [
            mark(1647, "Baron Nashor", false),
            mark(1990, "Teamfight 1-4", false),
            mark(2022, "Baron Nashor", false),
            mark(2030, "Dragon infernal", true),
        ];
        let noisy = |m: u32| {
            if m >= 34 {
                -3200
            } else {
                [600, -400, 900][m as usize % 3]
            }
        };
        let told = story(&points(noisy), END, &marks);
        assert_eq!(
            told.as_ref().map(|s| (s.title.as_str(), s.detail.as_str())),
            Some((
                "À égalité pendant 33 minutes, la partie bascule après leur deuxième Baron",
                "En moyenne +400 or avant 34:00, −3 200 ensuite."
            ))
        );
        assert_eq!(
            told.as_ref().and_then(finding).map(|f| f.kind),
            Some(FindingKind::GearLost)
        );
        assert_eq!(
            told.and_then(|s| s.cause),
            Some(mark(2022, "leur deuxième Baron", false))
        );
        let lead = |m: u32| if m >= 20 { 500 } else { 5000 };
        assert_eq!(
            title(lead, &marks[1..2]).as_deref(),
            Some("Vous meniez jusqu'à 20:00, l'avance fond à 20:00")
        );
        let comeback = |m: u32| if m >= 20 { 4000 } else { -4000 };
        assert_eq!(
            title(comeback, &[mark(1190, "Teamfight 4-1", true)]).as_deref(),
            Some("En retard jusqu'à 19:50, vous revenez après un combat gagné 4 à 1")
        );
    }

    #[test]
    fn stays_quiet_without_a_clear_gap() {
        let even = story(&points(|m| if m % 2 == 0 { 2500 } else { -2000 }), END, &[]);
        assert_eq!(even.as_ref().map(|s| s.conclusive), Some(false));
        assert!(even.as_ref().and_then(finding).is_none());
        assert_eq!(
            title(|_| 5000, &[]).as_deref(),
            Some("Votre équipe est mieux équipée toute la partie")
        );
        assert!(story(&points(|_| 0)[..5], 280, &[]).is_none());
        assert!(story(&[], END, &[]).is_none());
    }
}
