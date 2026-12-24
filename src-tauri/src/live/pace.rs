//! When to ask GitHub again.

use std::time::{Duration, Instant};

use crate::github::ask::Trouble;

/// How often everything is looked at again without a reason.
pub const EVERY: Duration = Duration::from_secs(2 * 60);

/// After something happened, such as an agent that finished.
const SOON: Duration = Duration::from_secs(20);

/// For a branch that was never asked about.
const NOW: Duration = Duration::from_secs(2);

const SLOWEST: Duration = Duration::from_secs(32 * 60);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Hurry {
    #[default]
    None,
    Soon,
    Now,
}

#[derive(Debug, Default)]
pub struct Pace {
    asked: Option<Instant>,
    failures: u32,
    is_limited: bool,
    hurry: Hurry,
}

impl Pace {
    pub fn hurry(&mut self, hurry: Hurry) {
        self.hurry = self.hurry.max(hurry);
    }

    /// How long to wait before asking. Zero when it is time.
    pub fn wait(&self, now: Instant) -> Duration {
        let Some(asked) = self.asked else {
            return Duration::ZERO;
        };
        let slower = EVERY
            .saturating_mul(2_u32.saturating_pow(self.failures))
            .min(SLOWEST);
        let gap = match self.hurry {
            // Asking more often would only make the limit last longer.
            _ if self.is_limited => slower,
            Hurry::None => slower,
            Hurry::Now if self.failures == 0 => NOW,
            Hurry::Now | Hurry::Soon => SOON,
        };
        (asked + gap).saturating_duration_since(now)
    }

    pub fn asked(&mut self, now: Instant, trouble: Option<&Trouble>) {
        self.asked = Some(now);
        self.hurry = Hurry::None;
        self.is_limited = trouble == Some(&Trouble::Limited);
        self.failures = trouble.map_or(0, |_| self.failures.saturating_add(1));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MINUTE: u64 = 60;

    fn waits(pace: &Pace, start: Instant) -> u64 {
        pace.wait(start).as_secs()
    }

    #[test]
    fn it_asks_at_once_then_every_two_minutes_and_sooner_with_a_reason() {
        let start = Instant::now();
        let mut pace = Pace::default();
        assert_eq!(waits(&pace, start), 0);
        pace.asked(start, None);
        assert_eq!(waits(&pace, start), 2 * MINUTE);
        assert_eq!(waits(&pace, start + EVERY), 0);
        pace.hurry(Hurry::Now);
        pace.hurry(Hurry::Soon);
        assert_eq!(waits(&pace, start), 2, "the greater hurry counts");
        pace.asked(start, None);
        pace.hurry(Hurry::Soon);
        assert_eq!(waits(&pace, start), 20);
        pace.asked(start, None);
        assert_eq!(waits(&pace, start), 2 * MINUTE, "the hurry is over");
    }

    #[test]
    fn it_slows_down_while_github_does_not_answer() {
        let start = Instant::now();
        let mut pace = Pace::default();
        let mut gaps = Vec::new();
        for _ in 0..6 {
            pace.asked(start, Some(&Trouble::Offline));
            gaps.push(waits(&pace, start) / MINUTE);
        }
        assert_eq!(gaps, [4, 8, 16, 32, 32, 32]);
        pace.hurry(Hurry::Now);
        assert_eq!(waits(&pace, start), 20);
        pace.asked(start, None);
        assert_eq!(waits(&pace, start), 2 * MINUTE);
    }

    #[test]
    fn nothing_makes_it_ask_sooner_at_the_limit() {
        let start = Instant::now();
        let mut pace = Pace::default();
        pace.asked(start, Some(&Trouble::Limited));
        pace.hurry(Hurry::Now);
        assert_eq!(waits(&pace, start), 4 * MINUTE);
    }
}
