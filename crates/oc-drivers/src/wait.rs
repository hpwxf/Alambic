//! A busy wait for a counter that an interrupt advances, bounded by a
//! clock that runs on its own (the firmware's real-time path, journal/D-033:
//! the loop waits for the audio interrupt's periods, timed on the core's
//! cycle counter).
//!
//! Waiting on the counter alone hangs the waiter for good the day the
//! interrupt stops (a DMA error leaves it silent, and the module boots all
//! the same): the loop, USB included, would never come back. The clock
//! bounds it. Both are read wrapping, as the hardware's counters wrap.

/// How a [`Wait`] ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// The counter advanced by the count asked for.
    Counted,
    /// The budget ran out first: whatever the counter stands for did not
    /// happen, or not all of it.
    TimedOut,
}

/// A wait for a counter to advance by [`Self::count`], given up once a
/// clock has run [`Self::budget`] ticks: both measured from the readings it
/// was started with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Wait {
    /// The counter when the wait started.
    counter_start: u32,
    /// The clock when the wait started.
    clock_start: u32,
    /// How far the counter must advance.
    count: u32,
    /// How many clock ticks the wait may last.
    budget: u32,
}

impl Wait {
    /// A wait from the readings `counter` and `clock`, for `count` more on
    /// the counter within `budget` ticks of the clock.
    #[must_use]
    pub const fn new(counter: u32, clock: u32, count: u32, budget: u32) -> Self {
        Self {
            counter_start: counter,
            clock_start: clock,
            count,
            budget,
        }
    }

    /// Where the wait stands at the readings `counter` and `clock`; `None`
    /// while it goes on. The counter is judged first: a count reached as
    /// the budget runs out is counted.
    #[must_use]
    pub const fn check(&self, counter: u32, clock: u32) -> Option<Outcome> {
        if counter.wrapping_sub(self.counter_start) >= self.count {
            return Some(Outcome::Counted);
        }
        if clock.wrapping_sub(self.clock_start) >= self.budget {
            return Some(Outcome::TimedOut);
        }
        None
    }

    /// Spins until [`Self::check`] decides, reading the counter and the
    /// clock, in that order, through `read`.
    pub fn run(&self, mut read: impl FnMut() -> (u32, u32)) -> Outcome {
        loop {
            let (counter, clock) = read();
            if let Some(outcome) = self.check(counter, clock) {
                return outcome;
            }
            core::hint::spin_loop();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Outcome, Wait};

    #[test]
    fn a_counter_that_advances_ends_the_wait_counted() {
        let wait = Wait::new(10, 0, 5, 1_000);
        assert_eq!(wait.check(14, 100), None);
        assert_eq!(wait.check(15, 100), Some(Outcome::Counted));
    }

    #[test]
    fn a_stuck_counter_times_out() {
        let wait = Wait::new(10, 0, 5, 1_000);
        assert_eq!(wait.check(10, 999), None);
        assert_eq!(wait.check(10, 1_000), Some(Outcome::TimedOut));
    }

    #[test]
    fn a_count_reached_as_the_budget_ends_is_counted() {
        let wait = Wait::new(0, 0, 5, 1_000);
        assert_eq!(wait.check(5, 5_000), Some(Outcome::Counted));
    }

    #[test]
    fn both_readings_wrap() {
        let wait = Wait::new(u32::MAX - 1, u32::MAX - 10, 5, 1_000);
        assert_eq!(wait.check(2, 500), None);
        assert_eq!(wait.check(3, 500), Some(Outcome::Counted));
        assert_eq!(wait.check(u32::MAX, 988), None);
        assert_eq!(wait.check(u32::MAX, 989), Some(Outcome::TimedOut));
    }

    #[test]
    fn run_returns_when_the_interrupt_stops() {
        // The counter moves twice, then never again; the clock goes on.
        let mut clock = 0;
        let outcome = Wait::new(0, 0, 5, 1_000).run(|| {
            clock += 100;
            assert!(clock < 100_000, "the wait outlived its budget");
            (clock.min(200) / 100, clock)
        });
        assert_eq!(outcome, Outcome::TimedOut);
        assert_eq!(clock, 1_000);
    }
}
