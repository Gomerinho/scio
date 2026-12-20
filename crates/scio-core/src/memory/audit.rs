use crate::memory::{
    CurveMark, Finding, FindingKind, GoldPoint, IdleGoldSpan, MatchDebrief, MatchRecord, Moment,
};
use crate::state::{GameMode, TimelineEvent, TimelineEventKind};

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
    if !matches!(record.mode, GameMode::Aram | GameMode::AramMayhem) {
        findings.extend(idle_gold_finding(&record, &objectives));
    }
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
    let (text, moment) = match worst {
        Some((idle, mark)) if idle >= IDLE_MIN_BEFORE_OBJECTIVE_SEC => (
            format!(
                "{} avec plus de 1 500 g non dépensés avant {} ({})",
                duration_label(idle),
                mark.label,
                clock(mark.sec)
            ),
            Moment {
                from_sec: mark.sec.saturating_sub(IDLE_WINDOW_SEC),
                to_sec: mark.sec,
            },
        ),
        None => {
            let total = idle_overlap(spans, 0, u32::MAX);
            if total < IDLE_MIN_WITHOUT_OBJECTIVE_SEC {
                return None;
            }
            let longest = spans
                .iter()
                .max_by_key(|span| span.end_sec.saturating_sub(span.start_sec))?;
            (
                format!(
                    "{} avec plus de 1 500 g non dépensés pendant la partie",
                    duration_label(total)
                ),
                Moment {
                    from_sec: longest.start_sec,
                    to_sec: longest.end_sec,
                },
            )
        }
        Some(_) => return None,
    };
    Some(Finding {
        kind: FindingKind::IdleGold,
        text,
        advice: String::from(advice),
        moment: Some(moment),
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
            "Achète {} à ton prochain passage en boutique si l'équipe adverse le justifie.",
            worst.name
        ),
        moment: None,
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
        "Plan suivi : travaille plutôt le moment de tes achats."
    } else {
        "Garde l'objet conseillé en tête à chaque passage en boutique et ne le remplace que si la partie a clairement changé."
    };
    let finding = Finding {
        kind: FindingKind::Purchases,
        text: format!("{followed} achats sur {judged} suivaient le plan Scio"),
        advice: String::from(advice),
        moment: None,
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
        moment: Some(Moment {
            from_sec: from,
            to_sec: to,
        }),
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
        moment: Some(Moment {
            from_sec: peak.sec,
            to_sec: peak.sec,
        }),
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

    fn rec(timeline: MatchTimeline) -> MatchRecord {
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

    fn ev(sec: u32, kind: TimelineEventKind, label: &str, ally: bool) -> TimelineEvent {
        TimelineEvent {
            sec,
            kind,
            label: String::from(label),
            ally,
        }
    }

    #[test]
    fn marks_collapse_grubs_and_cluster_teamfights() {
        let mut events: Vec<_> = [500, 520, 540]
            .into_iter()
            .map(|s| ev(s, TimelineEventKind::Objective, "Larve du Néant", true))
            .collect();
        events.push(ev(
            1100,
            TimelineEventKind::Objective,
            "Dragon infernal",
            false,
        ));
        events.extend(
            [(900, true), (905, false), (910, false), (990, true)]
                .into_iter()
                .map(|(s, a)| ev(s, TimelineEventKind::Kill, "Zed", a)),
        );
        let m = debrief(rec(MatchTimeline {
            events,
            ..MatchTimeline::default()
        }));
        let marks: Vec<_> = m
            .marks
            .iter()
            .map(|x| (x.sec, x.label.as_str(), x.ally))
            .collect();
        assert_eq!(
            marks,
            [
                (500, "Larves du Néant", true),
                (910, "Teamfight 1-2", false),
                (1100, "Dragon infernal", false)
            ]
        );
    }

    #[test]
    fn findings_prioritize_cap_and_fall_back_to_swing_and_peak() {
        let gp = |sec, diff| GoldPoint { sec, diff };
        let capped = debrief(rec(MatchTimeline {
            gold: vec![gp(600, 2000), gp(720, -200)],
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
            events: vec![ev(
                1120,
                TimelineEventKind::Objective,
                "Dragon infernal",
                false,
            )],
            ..MatchTimeline::default()
        }));
        assert_eq!(
            capped.findings.iter().map(|f| f.kind).collect::<Vec<_>>(),
            [
                FindingKind::IdleGold,
                FindingKind::LateBuffer,
                FindingKind::Purchases
            ]
        );
        assert_eq!(
            capped.findings[0].text,
            "1 min 40 s avec plus de 1 500 g non dépensés avant Dragon infernal (18:40)"
        );
        assert_eq!(
            capped.findings[2].text,
            "3 achats sur 8 suivaient le plan Scio"
        );

        let sw = debrief(rec(MatchTimeline {
            gold: vec![gp(600, 2000), gp(720, -200), gp(1500, 100)],
            ..MatchTimeline::default()
        }));
        assert_eq!(
            sw.findings.iter().map(|f| f.kind).collect::<Vec<_>>(),
            [FindingKind::GoldSwing, FindingKind::PeakLead]
        );
        assert!(sw.findings[0].text.contains("2 200 g"));
        assert_eq!(
            sw.findings[0].moment.map(|m| (m.from_sec, m.to_sec)),
            Some((600, 720))
        );
    }

    #[test]
    fn aram_skips_idle_gold() {
        let mut record = rec(MatchTimeline {
            idle_gold: vec![IdleGoldSpan {
                start_sec: 100,
                end_sec: 700,
                peak_gold: 4000,
            }],
            ..MatchTimeline::default()
        });
        let rift = debrief(record.clone());
        assert_eq!(rift.findings.len(), 1);
        record.mode = GameMode::AramMayhem;
        let aram = debrief(record);
        assert_eq!(aram.findings.len(), 0);
    }
}
