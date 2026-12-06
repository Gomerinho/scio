#![deny(unsafe_code)]

use scio_core::config::OverlayWidget;
use serde::Deserialize;

const DWELL_TICKS: u8 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct HitRegion {
    widget: OverlayWidget,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

impl HitRegion {
    fn contains(&self, (x, y): (f64, f64)) -> bool {
        (self.x..self.x + self.width).contains(&x) && (self.y..self.y + self.height).contains(&y)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MouseState {
    pub left_pressed: bool,
    pub any_down: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct HoverTracker {
    hovered: Option<OverlayWidget>,
    candidate: Option<OverlayWidget>,
    dwell: u8,
    left_pressed: bool,
}

impl HoverTracker {
    #[must_use]
    pub const fn hovered(self) -> Option<OverlayWidget> {
        self.hovered
    }

    #[must_use]
    pub fn press(
        self,
        regions: &[HitRegion],
        cursor: Option<(f64, f64)>,
        mouse: MouseState,
    ) -> Option<(f64, f64)> {
        let widget = self.hovered?;
        let point = cursor?;
        (mouse.left_pressed
            && !self.left_pressed
            && regions
                .iter()
                .any(|region| region.widget == widget && region.contains(point)))
        .then_some(point)
    }

    #[must_use]
    pub fn step(
        self,
        regions: &[HitRegion],
        cursor: Option<(f64, f64)>,
        mouse: MouseState,
    ) -> Self {
        Self {
            left_pressed: mouse.left_pressed,
            ..self.advance(regions, cursor, mouse.any_down)
        }
    }

    fn advance(self, regions: &[HitRegion], cursor: Option<(f64, f64)>, button_down: bool) -> Self {
        if button_down {
            return Self {
                hovered: self.hovered,
                ..Self::default()
            };
        }
        let mut under = cursor
            .into_iter()
            .flat_map(|point| {
                regions
                    .iter()
                    .rev()
                    .filter(move |region| region.contains(point))
            })
            .map(|region| region.widget);
        let first = under.next();
        if self.hovered.is_some()
            && (first == self.hovered || under.any(|w| Some(w) == self.hovered))
        {
            return Self {
                hovered: self.hovered,
                ..Self::default()
            };
        }
        let dwell = match first {
            None => 0,
            Some(_) if first == self.candidate => self.dwell.saturating_add(1),
            Some(_) => 1,
        };
        Self {
            hovered: first.filter(|_| dwell >= DWELL_TICKS),
            candidate: first,
            dwell,
            left_pressed: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use scio_core::config::OverlayWidget::{GoldDiff, Summoners};

    use super::{HitRegion, HoverTracker, MouseState};

    const fn rect(widget: scio_core::config::OverlayWidget, x: f64) -> HitRegion {
        HitRegion {
            widget,
            x,
            y: 0.1,
            width: 0.2,
            height: 0.2,
        }
    }
    const REGIONS: [HitRegion; 2] = [rect(GoldDiff, 0.1), rect(Summoners, 0.2)];
    const ON_GOLD: Option<(f64, f64)> = Some((0.15, 0.2));
    const ON_SUMM: Option<(f64, f64)> = Some((0.35, 0.2));
    const ON_BOTH: Option<(f64, f64)> = Some((0.25, 0.2));
    const IDLE: MouseState = MouseState {
        left_pressed: false,
        any_down: false,
    };
    const HELD: MouseState = MouseState {
        left_pressed: true,
        any_down: true,
    };
    const TAP: MouseState = MouseState {
        left_pressed: true,
        any_down: false,
    };

    fn run(start: HoverTracker, cursor: Option<(f64, f64)>, mouse: MouseState) -> HoverTracker {
        (0..5).fold(start, |tracker, _| tracker.step(&REGIONS, cursor, mouse))
    }

    #[test]
    fn dwell_freeze_overlap_and_press_semantics() {
        let brief = HoverTracker::default().step(&REGIONS, ON_SUMM, IDLE);
        assert_eq!(
            (brief.hovered(), brief.press(&REGIONS, ON_SUMM, TAP)),
            (None, None)
        );
        let settled = run(HoverTracker::default(), ON_SUMM, IDLE);
        assert_eq!(settled.hovered(), Some(Summoners));
        assert_eq!(
            settled.step(&REGIONS, Some((0.8, 0.8)), IDLE).hovered(),
            None
        );
        assert_eq!(settled.step(&REGIONS, None, IDLE).hovered(), None);

        let dragging = run(HoverTracker::default(), ON_SUMM, HELD);
        assert_eq!(
            (dragging.hovered(), dragging.press(&REGIONS, ON_SUMM, HELD)),
            (None, None)
        );
        assert_eq!(
            dragging
                .step(&REGIONS, ON_SUMM, IDLE)
                .press(&REGIONS, ON_SUMM, TAP),
            None
        );
        assert_eq!(
            settled.step(&REGIONS, Some((0.8, 0.8)), HELD).hovered(),
            Some(Summoners)
        );

        assert_eq!(
            run(HoverTracker::default(), ON_BOTH, IDLE).hovered(),
            Some(Summoners)
        );
        assert_eq!(
            run(run(HoverTracker::default(), ON_GOLD, IDLE), ON_BOTH, IDLE).hovered(),
            Some(GoldDiff)
        );

        assert_eq!(settled.press(&REGIONS, ON_SUMM, TAP), ON_SUMM);
        assert_eq!(settled.press(&REGIONS, ON_SUMM, IDLE), None);
        assert_eq!(settled.press(&REGIONS, ON_GOLD, TAP), None);
        let pressed = settled.step(&REGIONS, ON_SUMM, HELD);
        assert_eq!(pressed.press(&REGIONS, ON_SUMM, HELD), None);
        assert_eq!(
            pressed
                .step(&REGIONS, ON_SUMM, IDLE)
                .press(&REGIONS, ON_SUMM, TAP),
            ON_SUMM
        );
    }
}
