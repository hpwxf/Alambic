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

/// The counter and the clock read together, each wrapping.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reading {
    /// What the interrupt counts (its runs).
    pub counter: u32,
    /// The clock that bounds the wait (the core's cycles).
    pub clock: u32,
}

/// How far the counter must advance: runs of whatever it counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Runs(pub u32);

/// How long the wait may last: ticks of the clock.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ticks(pub u32);

/// A wait for a counter to advance by a number of [`Runs`], given up once a
/// clock has run a number of [`Ticks`]: both measured from the reading it
/// was started with.
///
/// The count, then the budget:
///
/// ```
/// use oc_drivers::wait::{Reading, Runs, Ticks, Wait};
///
/// let start = Reading { counter: 0, clock: 0 };
/// let _ = Wait::new(start, Runs(5), Ticks(1_000));
/// ```
///
/// and they cannot be swapped, the one difference from the example above
/// (stable rustdoc does not check the error code; this one is a type
/// mismatch):
///
/// ```compile_fail,E0308
/// use oc_drivers::wait::{Reading, Runs, Ticks, Wait};
///
/// let start = Reading { counter: 0, clock: 0 };
/// // A budget of 5 for 1 000 runs: the mistake must not compile.
/// let _ = Wait::new(start, Ticks(1_000), Runs(5));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Wait {
    /// The reading when the wait started.
    start: Reading,
    /// How far the counter must advance.
    count: Runs,
    /// How many clock ticks the wait may last.
    budget: Ticks,
}

impl Wait {
    /// A wait from the reading `start`, for `count` more on the counter
    /// within `budget` of the clock.
    #[must_use]
    pub const fn new(start: Reading, count: Runs, budget: Ticks) -> Self {
        Self {
            start,
            count,
            budget,
        }
    }

    /// Where the wait stands at the reading `now`; `None` while it goes on.
    /// The counter is judged first: a count reached as the budget runs out
    /// is counted.
    #[must_use]
    pub const fn check(&self, now: Reading) -> Option<Outcome> {
        if now.counter.wrapping_sub(self.start.counter) >= self.count.0 {
            return Some(Outcome::Counted);
        }
        if now.clock.wrapping_sub(self.start.clock) >= self.budget.0 {
            return Some(Outcome::TimedOut);
        }
        None
    }

    /// Spins until [`Self::check`] decides, reading the counter and the
    /// clock through `read`.
    pub fn run(&self, mut read: impl FnMut() -> Reading) -> Outcome {
        loop {
            if let Some(outcome) = self.check(read()) {
                return outcome;
            }
            core::hint::spin_loop();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Outcome, Reading, Runs, Ticks, Wait};

    /// A reading of `counter` and `clock`.
    const fn at(counter: u32, clock: u32) -> Reading {
        Reading { counter, clock }
    }

    #[test]
    fn a_counter_that_advances_ends_the_wait_counted() {
        let wait = Wait::new(at(10, 0), Runs(5), Ticks(1_000));
        assert_eq!(wait.check(at(14, 100)), None);
        assert_eq!(wait.check(at(15, 100)), Some(Outcome::Counted));
    }

    #[test]
    fn a_stuck_counter_times_out() {
        let wait = Wait::new(at(10, 0), Runs(5), Ticks(1_000));
        assert_eq!(wait.check(at(10, 999)), None);
        assert_eq!(wait.check(at(10, 1_000)), Some(Outcome::TimedOut));
    }

    #[test]
    fn a_count_reached_as_the_budget_ends_is_counted() {
        let wait = Wait::new(at(0, 0), Runs(5), Ticks(1_000));
        assert_eq!(wait.check(at(5, 5_000)), Some(Outcome::Counted));
    }

    #[test]
    fn both_readings_wrap() {
        let wait = Wait::new(at(u32::MAX - 1, u32::MAX - 10), Runs(5), Ticks(1_000));
        assert_eq!(wait.check(at(2, 500)), None);
        assert_eq!(wait.check(at(3, 500)), Some(Outcome::Counted));
        assert_eq!(wait.check(at(u32::MAX, 988)), None);
        assert_eq!(wait.check(at(u32::MAX, 989)), Some(Outcome::TimedOut));
    }

    #[test]
    fn run_returns_when_the_interrupt_stops() {
        // The counter moves twice, then never again; the clock goes on.
        let mut clock = 0;
        let outcome = Wait::new(at(0, 0), Runs(5), Ticks(1_000)).run(|| {
            clock += 100;
            assert!(clock < 100_000, "the wait outlived its budget");
            at(clock.min(200) / 100, clock)
        });
        assert_eq!(outcome, Outcome::TimedOut);
        assert_eq!(clock, 1_000);
    }
}
