use crate::memory::{
    CurveMark, Finding, FindingKind, GoldPoint, IdleGoldSpan, MatchDebrief, MatchRecord,
};
use crate::state::{TimelineEvent, TimelineEventKind};

const VOIDGRUB_LABEL: &str = "Larve du Néant";
const VOIDGRUB_GROUP_LABEL: &str = "Larves du Néant";
const VOIDGRUB_GROUP_SIZE: usize = 3;
const VOIDGRUB_GROUP_WINDOW_SEC: u32 = 60;
const TEAMFIGHT_GAP_SEC: u32 = 12;
const TEAMFIGHT_MIN_KILLS: usize = 3;
const IDLE_WINDOW_SEC: u32 = 120;
const IDLE_MIN_BEFORE_OBJECTIVE_SEC: u32 = 30;
const IDLE_MIN_WITHOUT_OBJECTIVE_SEC: u32 = 180;
const LATE_BUFFER_MIN_SEC: u32 = 240;
const PLAN_MIN_PURCHASES: usize = 4;
const PLAN_MIN_FOLLOWED_PERCENT: usize = 60;
const SWING_WINDOW_SEC: u32 = 180;
const SWING_MIN_GOLD: i32 = 1500;
const MAX_FINDINGS: usize = 3;

#[must_use]
pub fn debrief(record: MatchRecord) -> MatchDebrief {
    let objectives = objective_marks(&record.timeline.events);
    let mut marks = objectives.clone();
    marks.extend(teamfight_marks(&record.timeline.events));
    marks.sort_by_key(|mark| mark.sec);
    let mut findings = Vec::new();
    findings.extend(idle_gold_finding(&record, &objectives));
    findings.extend(late_buffer_finding(&record));
    let plan = plan_finding(&record);
    let off_plan = plan.as_ref().is_some_and(|(followed, _)| !followed);
    let plan = plan.map(|(_, finding)| finding);
    if off_plan {
        findings.extend(plan.clone());
    }
    findings.extend(gold_swing_finding(&record.timeline.gold));
    findings.extend(peak_lead_finding(&record.timeline.gold));
    if !off_plan {
        findings.extend(plan);
    }
    findings.truncate(MAX_FINDINGS);
    let levels = super::level::levels(&record);
    MatchDebrief {
        record,
        marks,
        findings,
        levels,
    }
}

fn objective_marks(events: &[TimelineEvent]) -> Vec<CurveMark> {
    let objectives = || {
        events
            .iter()
            .filter(|event| event.kind == TimelineEventKind::Objective)
    };
    let mut marks: Vec<CurveMark> = objectives()
        .filter(|event| event.label != VOIDGRUB_LABEL)
        .map(|event| CurveMark {
            sec: event.sec,
            label: event.label.clone(),
            ally: event.ally,
        })
        .collect();
    let grubs: Vec<&TimelineEvent> = objectives()
        .filter(|event| event.label == VOIDGRUB_LABEL)
        .collect();
    let mut index = 0;
    while let Some(first) = grubs.get(index) {
        let grouped = grubs
            .get(index + VOIDGRUB_GROUP_SIZE - 1)
            .is_some_and(|last| last.sec.saturating_sub(first.sec) <= VOIDGRUB_GROUP_WINDOW_SEC);
        let (label, step) = if grouped {
            (VOIDGRUB_GROUP_LABEL, VOIDGRUB_GROUP_SIZE)
        } else {
            (VOIDGRUB_LABEL, 1)
        };
        marks.push(CurveMark {
            sec: first.sec,
            label: String::from(label),
            ally: first.ally,
        });
        index += step;
    }
    marks
}

fn teamfight_marks(events: &[TimelineEvent]) -> Vec<CurveMark> {
    let mut kills: Vec<&TimelineEvent> = events
        .iter()
        .filter(|event| event.kind == TimelineEventKind::Kill)
        .collect();
    kills.sort_by_key(|event| event.sec);
    let mut clusters: Vec<Vec<&TimelineEvent>> = Vec::new();
    for kill in kills {
        match clusters.last_mut() {
            Some(cluster)
                if cluster
                    .last()
                    .is_some_and(|last| kill.sec.saturating_sub(last.sec) <= TEAMFIGHT_GAP_SEC) =>
            {
                cluster.push(kill);
            }
            _ => clusters.push(vec![kill]),
        }
    }
    clusters
        .into_iter()
        .filter(|cluster| cluster.len() >= TEAMFIGHT_MIN_KILLS)
        .filter_map(|cluster| {
            let allies = cluster.iter().filter(|kill| kill.ally).count();
            let enemies = cluster.len() - allies;
            Some(CurveMark {
                sec: cluster.last()?.sec,
                label: format!("Teamfight {allies}-{enemies}"),
                ally: allies >= enemies,
            })
        })
        .collect()
}

fn clock(sec: u32) -> String {
    format!("{}:{:02}", sec / 60, sec % 60)
}

fn grouped(value: i32) -> String {
    let magnitude = value.unsigned_abs();
    let sign = if value < 0 { "−" } else { "" };
    if magnitude >= 1000 {
        format!("{sign}{} {:03}", magnitude / 1000, magnitude % 1000)
    } else {
        format!("{sign}{magnitude}")
    }
}

fn duration_label(sec: u32) -> String {
    if sec >= 60 {
        format!("{} min {:02} s", sec / 60, sec % 60)
    } else {
        format!("{sec} s")
    }
}

fn idle_overlap(spans: &[IdleGoldSpan], from: u32, to: u32) -> u32 {
    spans
        .iter()
        .map(|span| {
            span.end_sec
                .min(to)
                .saturating_sub(span.start_sec.max(from))
        })
        .sum()
}

fn idle_gold_finding(record: &MatchRecord, objectives: &[CurveMark]) -> Option<Finding> {
    let spans = &record.timeline.idle_gold;
    let advice = "Retourne à la base dès que tu dépasses 1 500 g : un objet fini pèse plus que de l'or en poche au moment de l'objectif.";
    let worst = objectives
        .iter()
        .map(|mark| {
            (
                idle_overlap(spans, mark.sec.saturating_sub(IDLE_WINDOW_SEC), mark.sec),
                mark,
            )
        })
        .max_by_key(|(idle, _)| *idle);
    let text = match worst {
        Some((idle, mark)) if idle >= IDLE_MIN_BEFORE_OBJECTIVE_SEC => format!(
            "{} avec plus de 1 500 g non dépensés avant {} ({})",
            duration_label(idle),
            mark.label,
            clock(mark.sec)
        ),
        None => {
            let total = idle_overlap(spans, 0, u32::MAX);
            if total < IDLE_MIN_WITHOUT_OBJECTIVE_SEC {
                return None;
            }
            format!(
                "{} avec plus de 1 500 g non dépensés pendant la partie",
                duration_label(total)
            )
        }
        Some(_) => return None,
    };
    Some(Finding {
        kind: FindingKind::IdleGold,
        text,
        advice: String::from(advice),
    })
}

fn late_buffer_finding(record: &MatchRecord) -> Option<Finding> {
    let worst = record
        .timeline
        .buffers
        .iter()
        .filter(|buffer| buffer.outstanding_sec >= LATE_BUFFER_MIN_SEC)
        .max_by_key(|buffer| buffer.outstanding_sec)?;
    Some(Finding {
        kind: FindingKind::LateBuffer,
        text: format!(
            "{} conseillé pendant {} sans être acheté",
            worst.name,
            duration_label(worst.outstanding_sec)
        ),
        advice: format!(
            "Achète {} dès ta prochaine base quand l'équipe adverse le justifie.",
            worst.name
        ),
    })
}

#[must_use]
pub(crate) fn plan_adherence(
    flags: impl IntoIterator<Item = Option<bool>>,
) -> Option<(usize, usize, bool)> {
    let mut judged = 0_usize;
    let mut followed = 0_usize;
    for yes in flags.into_iter().flatten() {
        judged += 1;
        followed += usize::from(yes);
    }
    if judged < PLAN_MIN_PURCHASES {
        return None;
    }
    let on_plan = followed * 100 >= PLAN_MIN_FOLLOWED_PERCENT * judged;
    Some((followed, judged, on_plan))
}

fn plan_finding(record: &MatchRecord) -> Option<(bool, Finding)> {
    let (followed, judged, on_plan) =
        plan_adherence(record.timeline.purchases.iter().map(|p| p.recommended))?;
    let advice = if on_plan {
        "Plan suivi : travaille plutôt le moment de tes retours en base."
    } else {
        "Garde l'objet conseillé en tête à chaque retour en base et ne le remplace que si la partie a clairement changé."
    };
    let finding = Finding {
        kind: FindingKind::Purchases,
        text: format!("{followed} achats sur {judged} suivaient le plan Scio"),
        advice: String::from(advice),
    };
    Some((on_plan, finding))
}

fn gold_swing_finding(gold: &[GoldPoint]) -> Option<Finding> {
    let (drop, from, to) = gold
        .iter()
        .enumerate()
        .flat_map(|(index, start)| {
            gold.iter()
                .skip(index + 1)
                .take_while(|end| end.sec.saturating_sub(start.sec) <= SWING_WINDOW_SEC)
                .map(move |end| (start.diff - end.diff, start.sec, end.sec))
        })
        .max_by_key(|(drop, _, _)| *drop)?;
    (drop >= SWING_MIN_GOLD).then(|| Finding {
        kind: FindingKind::GoldSwing,
        text: format!(
            "L'écart d'or a chuté de {} g entre {} et {}",
            grouped(drop),
            clock(from),
            clock(to)
        ),
        advice: String::from(
            "Évite les combats sans vision et regroupe-toi avant l'objectif suivant.",
        ),
    })
}

fn peak_lead_finding(gold: &[GoldPoint]) -> Option<Finding> {
    let peak = gold.iter().max_by_key(|point| point.diff)?;
    let (text, advice) = if peak.diff > 0 {
        (
            format!(
                "Pic d'avance de {} g à {}",
                grouped(peak.diff),
                clock(peak.sec)
            ),
            "Convertis ton avance en objectif (dragon, tour) avant qu'elle ne retombe.",
        )
    } else {
        (
            format!(
                "Aucune avance en or, meilleur écart {} g à {}",
                grouped(peak.diff),
                clock(peak.sec)
            ),
            "Joue le farm et la sécurité jusqu'à ton prochain objet pour revenir dans la partie.",
        )
    };
    Some(Finding {
        kind: FindingKind::PeakLead,
        text,
        advice: String::from(advice),
    })
}

#[cfg(test)]
mod tests {
    use super::debrief;
    use crate::memory::{
        BufferDelay, FindingKind, GoldPoint, IdleGoldSpan, MatchOutcome, MatchRecord,
        MatchTimeline, Purchase,
    };
    use crate::state::{GameMode, TimelineEvent, TimelineEventKind};

    fn record(timeline: MatchTimeline) -> MatchRecord {
        MatchRecord {
            id: 1,
            game_id: Some(10),
            ended_at_ms: 1_700_000_000_000,
            mode: GameMode::RankedSolo,
            champion_id: 103,
            champion: String::from("Ahri"),
            role: String::from("MIDDLE"),
            opponent: Some(String::from("Zed")),
            outcome: MatchOutcome::Loss,
            duration_sec: 1800,
            kills: 3,
            deaths: 5,
            assists: 7,
            creep_score: 190,
            page: None,
            augments: Vec::new(),
            timeline,
            lesson: None,
        }
    }

    fn event(sec: u32, kind: TimelineEventKind, label: &str, ally: bool) -> TimelineEvent {
        TimelineEvent {
            sec,
            kind,
            label: String::from(label),
            ally,
        }
    }

    #[test]
    fn marks_collapse_grubs_and_cluster_teamfights() {
        let mut events: Vec<TimelineEvent> = [500, 520, 540]
            .into_iter()
            .map(|sec| event(sec, TimelineEventKind::Objective, "Larve du Néant", true))
            .collect();
        events.push(event(
            1100,
            TimelineEventKind::Objective,
            "Dragon infernal",
            false,
        ));
        for (sec, ally) in [(900, true), (905, false), (910, false), (990, true)] {
            events.push(event(sec, TimelineEventKind::Kill, "Zed", ally));
        }
        let result = debrief(record(MatchTimeline {
            events,
            ..MatchTimeline::default()
        }));
        let labels: Vec<(u32, &str, bool)> = result
            .marks
            .iter()
            .map(|m| (m.sec, m.label.as_str(), m.ally))
            .collect();
        assert_eq!(
            labels,
            vec![
                (500, "Larves du Néant", true),
                (910, "Teamfight 1-2", false),
                (1100, "Dragon infernal", false),
            ]
        );
    }

    #[test]
    fn findings_follow_priority_and_cap_at_three() {
        let result = debrief(record(MatchTimeline {
            gold: vec![
                GoldPoint {
                    sec: 600,
                    diff: 2000,
                },
                GoldPoint {
                    sec: 720,
                    diff: -200,
                },
            ],
            purchases: (0..8)
                .map(|i| Purchase {
                    sec: 100 + i,
                    item_id: 3000 + i,
                    name: String::from("Objet"),
                    recommended: Some(i < 3),
                })
                .collect(),
            idle_gold: vec![IdleGoldSpan {
                start_sec: 1000,
                end_sec: 1100,
                peak_gold: 2300,
            }],
            buffers: vec![BufferDelay {
                item_id: 3156,
                name: String::from("Sabre"),
                outstanding_sec: 300,
            }],
            events: vec![event(
                1120,
                TimelineEventKind::Objective,
                "Dragon infernal",
                false,
            )],
            ..MatchTimeline::default()
        }));
        let kinds: Vec<FindingKind> = result.findings.iter().map(|f| f.kind).collect();
        assert_eq!(
            kinds,
            vec![
                FindingKind::IdleGold,
                FindingKind::LateBuffer,
                FindingKind::Purchases
            ]
        );
        assert_eq!(
            result.findings[0].text,
            "1 min 40 s avec plus de 1 500 g non dépensés avant Dragon infernal (18:40)"
        );
        assert_eq!(
            result.findings[2].text,
            "3 achats sur 8 suivaient le plan Scio"
        );
    }

    #[test]
    fn swing_and_peak_fill_in_when_nothing_else_applies() {
        let result = debrief(record(MatchTimeline {
            gold: vec![
                GoldPoint {
                    sec: 600,
                    diff: 2000,
                },
                GoldPoint {
                    sec: 720,
                    diff: -200,
                },
                GoldPoint {
                    sec: 1500,
                    diff: 100,
                },
            ],
            ..MatchTimeline::default()
        }));
        let kinds: Vec<FindingKind> = result.findings.iter().map(|f| f.kind).collect();
        assert_eq!(kinds, vec![FindingKind::GoldSwing, FindingKind::PeakLead]);
        assert!(result.findings[0].text.contains("2 200 g"));
    }
}
