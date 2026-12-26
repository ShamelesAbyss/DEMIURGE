//! Bounded fixed-step scheduling. The simulation consumes only whole ticks;
//! host monotonic timestamps decide when to request them, not their outcomes.

/// A 1× simulation advances five ticks per second.
pub const BASE_TICK_NS: u64 = 200_000_000;
/// Limit work per host pump even after a long stall.
pub const MAX_STEPS_PER_PUMP: u8 = 8;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum SimRate {
    #[default]
    Paused,
    X1,
    X2,
    X5,
    Fast,
}

impl SimRate {
    pub const fn multiplier(self) -> u8 {
        match self {
            Self::Paused => 0,
            Self::X1 => 1,
            Self::X2 => 2,
            Self::X5 => 5,
            Self::Fast => 10,
        }
    }
}

/// Caller supplies timestamps from one monotonic clock, in nanoseconds.
/// Use `reset_elapsed()` when suspended, resuming, or switching worlds.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct SimClock {
    rate: SimRate,
    last_ns: Option<u64>,
    carry_ns: u64,
}

impl SimClock {
    pub const fn rate(&self) -> SimRate {
        self.rate
    }

    /// Drop unprocessed time (including any fractional tick) when changing rate.
    /// Selecting an already-active rate does not disturb pacing.
    pub fn set_rate(&mut self, rate: SimRate, now_ns: u64) {
        if rate != self.rate {
            self.rate = rate;
            self.last_ns = Some(now_ns.max(self.last_ns.unwrap_or(0)));
            self.carry_ns = 0;
        }
    }

    /// Discard elapsed time without altering the user-selected rate. The next
    /// sample establishes a new baseline and yields no steps.
    pub fn reset_elapsed(&mut self) {
        self.last_ns = None;
        self.carry_ns = 0;
    }

    /// Return the number of whole ticks due now. Excess whole ticks are
    /// discarded, not carried into future frames; keep only the fraction.
    /// Out-of-order timestamps are ignored and cannot move the anchor back.
    #[must_use]
    pub fn advance(&mut self, now_ns: u64) -> u8 {
        let Some(last) = self.last_ns else {
            self.last_ns = Some(now_ns);
            return 0;
        };
        let Some(delta_ns) = now_ns.checked_sub(last) else {
            return 0;
        };
        self.last_ns = Some(now_ns);
        let rate = self.rate.multiplier();
        if rate == 0 {
            return 0;
        }
        let scaled = u128::from(delta_ns) * u128::from(rate) + u128::from(self.carry_ns);
        let period = u128::from(BASE_TICK_NS);
        self.carry_ns = (scaled % period) as u64;
        (scaled / period).min(u128::from(MAX_STEPS_PER_PUMP)) as u8
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_is_paused_and_each_rate_gets_exact_step_period() {
        let mut clock = SimClock::default();
        assert_eq!(clock.rate(), SimRate::Paused);
        assert_eq!(clock.advance(0), 0);
        assert_eq!(clock.advance(BASE_TICK_NS), 0);
        for (rate, scale) in [
            (SimRate::X1, 1),
            (SimRate::X2, 2),
            (SimRate::X5, 5),
            (SimRate::Fast, 10),
        ] {
            let mut clock = SimClock::default();
            clock.set_rate(rate, 31);
            let period = BASE_TICK_NS / scale;
            assert_eq!(clock.advance(31 + period - 1), 0);
            assert_eq!(clock.advance(31 + period), 1);
            assert_eq!(clock.advance(31 + 3 * period), 2);
        }
    }

    #[test]
    fn normal_step_count_is_independent_of_pump_cadence() {
        let mut regular = SimClock::default();
        regular.set_rate(SimRate::X2, 0);
        let mut irregular = regular.clone();
        let regular_steps: u16 = (1..=60)
            .map(|i| u16::from(regular.advance(i * 10_000_000)))
            .sum();
        let irregular_steps: u16 = [37, 158, 219, 473, 599, 600]
            .iter()
            .map(|i| u16::from(irregular.advance(i * 1_000_000)))
            .sum();
        assert_eq!(regular_steps, 6);
        assert_eq!(regular_steps, irregular_steps);
        assert_eq!(regular, irregular);
    }

    #[test]
    fn rate_change_discards_debt_while_repeat_selection_preserves_phase() {
        let mut clock = SimClock::default();
        clock.set_rate(SimRate::X1, 0);
        let half = BASE_TICK_NS / 2;
        assert_eq!(clock.advance(half), 0);
        clock.set_rate(SimRate::X1, half + 1);
        assert_eq!(clock.advance(BASE_TICK_NS), 1);
        assert_eq!(clock.advance(3 * half), 0);
        clock.set_rate(SimRate::Paused, 3 * half);
        assert_eq!(clock.advance(10 * BASE_TICK_NS), 0);
        clock.set_rate(SimRate::X1, 10 * BASE_TICK_NS);
        assert_eq!(clock.advance(11 * BASE_TICK_NS - 1), 0);
        assert_eq!(clock.advance(11 * BASE_TICK_NS), 1);
    }

    #[test]
    fn lifecycle_reset_discards_wall_gap_and_fraction() {
        let mut clock = SimClock::default();
        clock.set_rate(SimRate::X1, 0);
        assert_eq!(clock.advance(BASE_TICK_NS - 1), 0);
        clock.reset_elapsed();
        let later = 10_000 * BASE_TICK_NS;
        assert_eq!(clock.advance(later), 0);
        assert_eq!(clock.advance(later + 1), 0);
        assert_eq!(clock.advance(later + BASE_TICK_NS), 1);
    }

    #[test]
    fn catch_up_capped_and_stale_samples_cannot_replay_time() {
        let mut clock = SimClock::default();
        clock.set_rate(SimRate::Fast, 0);
        assert_eq!(clock.advance(u64::MAX), MAX_STEPS_PER_PUMP);
        assert_eq!(clock.advance(u64::MAX - BASE_TICK_NS), 0);
        assert_eq!(clock.advance(u64::MAX), 0);
    }
}
