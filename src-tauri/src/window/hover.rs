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
    use scio_core::config::OverlayWidget;

    use super::{HitRegion, HoverTracker, MouseState};

    const REGIONS: [HitRegion; 2] = [
        HitRegion {
            widget: OverlayWidget::GoldDiff,
            x: 0.1,
            y: 0.1,
            width: 0.2,
            height: 0.2,
        },
        HitRegion {
            widget: OverlayWidget::Summoners,
            x: 0.2,
            y: 0.1,
            width: 0.2,
            height: 0.2,
        },
    ];
    const ON_GOLD: Option<(f64, f64)> = Some((0.15, 0.2));
    const ON_SUMMONERS: Option<(f64, f64)> = Some((0.35, 0.2));
    const ON_BOTH: Option<(f64, f64)> = Some((0.25, 0.2));
    const OUTSIDE: Option<(f64, f64)> = Some((0.8, 0.8));
    const IDLE: MouseState = MouseState {
        left_pressed: false,
        any_down: false,
    };
    const LEFT_HELD: MouseState = MouseState {
        left_pressed: true,
        any_down: true,
    };
    const LEFT_TAP: MouseState = MouseState {
        left_pressed: true,
        any_down: false,
    };

    fn settle(start: HoverTracker, cursor: Option<(f64, f64)>) -> HoverTracker {
        (0..5).fold(start, |tracker, _| tracker.step(&REGIONS, cursor, IDLE))
    }

    #[test]
    fn hovers_only_after_dwell_and_leaves_at_once() {
        let brief = HoverTracker::default().step(&REGIONS, ON_SUMMONERS, IDLE);
        assert_eq!(brief.hovered(), None);
        let settled = settle(HoverTracker::default(), ON_SUMMONERS);
        assert_eq!(settled.hovered(), Some(OverlayWidget::Summoners));
        assert_eq!(settled.step(&REGIONS, OUTSIDE, IDLE).hovered(), None);
        assert_eq!(settled.step(&REGIONS, None, IDLE).hovered(), None);
    }

    #[test]
    fn freezes_while_a_mouse_button_is_held() {
        let dragging = (0..5).fold(HoverTracker::default(), |tracker, _| {
            tracker.step(&REGIONS, ON_SUMMONERS, LEFT_HELD)
        });
        assert_eq!(dragging.hovered(), None);
        let held = settle(HoverTracker::default(), ON_SUMMONERS).step(&REGIONS, OUTSIDE, LEFT_HELD);
        assert_eq!(held.hovered(), Some(OverlayWidget::Summoners));
    }

    #[test]
    fn overlap_hovers_topmost_widget_unless_already_hovering_one() {
        let fresh = settle(HoverTracker::default(), ON_BOTH);
        assert_eq!(fresh.hovered(), Some(OverlayWidget::Summoners));
        let from_gold = settle(settle(HoverTracker::default(), ON_GOLD), ON_BOTH);
        assert_eq!(from_gold.hovered(), Some(OverlayWidget::GoldDiff));
    }

    #[test]
    fn press_fires_once_per_click_on_the_hovered_widget_only() {
        let hovered = settle(HoverTracker::default(), ON_SUMMONERS);
        assert_eq!(
            hovered.press(&REGIONS, ON_SUMMONERS, LEFT_TAP),
            ON_SUMMONERS
        );
        assert_eq!(hovered.press(&REGIONS, ON_SUMMONERS, IDLE), None);
        assert_eq!(hovered.press(&REGIONS, ON_GOLD, LEFT_TAP), None);

        let pressed = hovered.step(&REGIONS, ON_SUMMONERS, LEFT_HELD);
        assert_eq!(pressed.press(&REGIONS, ON_SUMMONERS, LEFT_HELD), None);
        let released = pressed.step(&REGIONS, ON_SUMMONERS, IDLE);
        assert_eq!(
            released.press(&REGIONS, ON_SUMMONERS, LEFT_TAP),
            ON_SUMMONERS
        );
    }

    #[test]
    fn press_ignores_buttons_held_before_entering_and_clicks_without_dwell() {
        let entering = (0..5).fold(HoverTracker::default(), |tracker, _| {
            tracker.step(&REGIONS, ON_SUMMONERS, LEFT_HELD)
        });
        assert_eq!(entering.press(&REGIONS, ON_SUMMONERS, LEFT_HELD), None);
        let released = entering.step(&REGIONS, ON_SUMMONERS, IDLE);
        assert_eq!(released.press(&REGIONS, ON_SUMMONERS, LEFT_TAP), None);

        let brief = HoverTracker::default().step(&REGIONS, ON_SUMMONERS, IDLE);
        assert_eq!(brief.press(&REGIONS, ON_SUMMONERS, LEFT_TAP), None);
    }
}
