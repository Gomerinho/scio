use std::collections::VecDeque;

const WINDOW_SEC: u32 = 3;
const STICKY_SEC: u32 = 4;
const DROP_RATIO: f32 = 0.2;

#[derive(Debug, Default)]
pub struct HealthTracker {
    samples: VecDeque<(u32, f32)>,
    last_time_sec: Option<u32>,
    combat_until_sec: Option<u32>,
}

impl HealthTracker {
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    pub fn update(&mut self, game_time_sec: u32, current: f32, max: f32, is_dead: bool) -> bool {
        if self.last_time_sec.is_some_and(|prev| game_time_sec < prev) || is_dead || max <= 0.0 {
            self.reset();
        }
        if is_dead || max <= 0.0 {
            return false;
        }
        self.last_time_sec = Some(game_time_sec);
        self.samples.push_back((game_time_sec, current));
        self.samples
            .retain(|(time, _)| time.saturating_add(WINDOW_SEC) >= game_time_sec);
        let peak = self
            .samples
            .iter()
            .map(|(_, health)| *health)
            .fold(current, f32::max);
        if peak - current >= max * DROP_RATIO {
            self.combat_until_sec = Some(game_time_sec.saturating_add(STICKY_SEC));
        }
        self.combat_until_sec
            .is_some_and(|until| game_time_sec <= until)
    }
}

#[cfg(test)]
mod tests {
    use super::HealthTracker;

    #[test]
    fn flags_burst_and_stays_sticky() {
        let mut tracker = HealthTracker::default();
        assert!(!tracker.update(100, 1000.0, 1000.0, false));
        assert!(tracker.update(101, 700.0, 1000.0, false));
        assert!(tracker.update(104, 700.0, 1000.0, false));
        assert!(!tracker.update(106, 700.0, 1000.0, false));
    }

    #[test]
    fn ignores_slow_poke() {
        let mut tracker = HealthTracker::default();
        for (step, health) in [1000.0, 950.0, 900.0, 850.0, 800.0, 750.0]
            .into_iter()
            .enumerate()
        {
            let time = 100 + u32::try_from(step).unwrap_or(0);
            assert!(!tracker.update(time, health, 1000.0, false));
        }
    }

    #[test]
    fn death_and_clock_rewind_reset() {
        let mut tracker = HealthTracker::default();
        assert!(!tracker.update(100, 1000.0, 1000.0, false));
        assert!(tracker.update(101, 600.0, 1000.0, false));
        assert!(!tracker.update(102, 0.0, 1000.0, true));
        assert!(!tracker.update(120, 1000.0, 1000.0, false));
        assert!(tracker.update(121, 500.0, 1000.0, false));
        assert!(!tracker.update(5, 900.0, 1000.0, false));
        assert!(!tracker.update(6, 900.0, 0.0, false));
    }
}
