//! Encoder acceleration: larger steps when an encoder turns fast
//! (journal/D-059).
//!
//! The engine keeps a [`Pace`] per encoder, which turns the interval between
//! detents into a [`Gain`]; an applet receives it with the detents in a
//! [`Turn`] and applies it through [`Turn::over`], which caps it by how many
//! values the setting has. A setting with few values, or a list of names,
//! therefore always moves one value per detent, and any slow detent brings
//! every setting back to one step per detent at once.

/// The strongest acceleration [`crate::settings::Settings`] may ask for; `0`
/// turns it off.
pub const MAX_ACCELERATION: u8 = 4;

/// Values a setting moves through one per detent whatever the pace: the gain
/// is capped at the number of values divided by this, so a setting needs at
/// least twice as many before a detent may move it by more than one.
pub const FINE_VALUES: u32 = 16;

/// Detents further apart than this are fine steps, in microseconds: below
/// 20 detents a second the encoder is being set, not spun.
const SLOW_MICROS: u32 = 50_000;

/// The largest gain, whatever the pace: a bound on what a burst of detents
/// read too close together can do.
const MAX_GAIN: u16 = 64;

/// How many values one detent moves at the current pace: at least one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Gain {
    factor: u16,
}

impl Gain {
    /// One value per detent: a slow encoder, or acceleration off.
    pub const ONE: Self = Self { factor: 1 };

    /// A gain of `factor`, at least one and at most the largest.
    #[must_use]
    pub const fn new(factor: u16) -> Self {
        let factor = if factor == 0 {
            1
        } else if factor > MAX_GAIN {
            MAX_GAIN
        } else {
            factor
        };
        Self { factor }
    }

    /// Values per detent.
    #[must_use]
    pub const fn factor(self) -> u16 {
        self.factor
    }
}

impl Default for Gain {
    fn default() -> Self {
        Self::ONE
    }
}

/// The detents an encoder travelled during one tick, with the pace they
/// were turned at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Turn {
    detents: i32,
    gain: Gain,
}

impl Turn {
    /// `detents` turned at `gain`.
    #[must_use]
    pub const fn new(detents: i32, gain: Gain) -> Self {
        Self { detents, gain }
    }

    /// `detents` turned slowly: one value each, whatever the setting.
    #[must_use]
    pub const fn fine(detents: i32) -> Self {
        Self::new(detents, Gain::ONE)
    }

    /// The detents themselves, one value each: for a choice of a few names
    /// or a line to pick.
    #[must_use]
    pub const fn detents(self) -> i32 {
        self.detents
    }

    /// Whether the encoder did not move.
    #[must_use]
    pub const fn is_still(self) -> bool {
        self.detents == 0
    }

    /// The values to move a setting that has `values` of them by: the
    /// detents times the gain, capped at `values / FINE_VALUES` so that a
    /// short range keeps one value per detent.
    #[must_use]
    pub fn over(self, values: u32) -> i32 {
        let cap = u16::try_from(values / FINE_VALUES)
            .unwrap_or(u16::MAX)
            .max(1);
        let gain = i32::from(self.gain.factor.min(cap));
        self.detents.saturating_mul(gain)
    }
}

/// The pace of one encoder: how far apart its recent detents were.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pace {
    /// Microseconds since the last detent, up to [`SLOW_MICROS`].
    since_micros: u32,
    /// The interval between recent detents, smoothed over two; at
    /// [`SLOW_MICROS`] after a slow detent or a change of direction.
    interval_micros: u32,
    /// The direction of the last detent: `1`, `-1`, or `0` before any.
    direction: i8,
}

impl Pace {
    /// An encoder that has not moved.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            since_micros: SLOW_MICROS,
            interval_micros: SLOW_MICROS,
            direction: 0,
        }
    }

    /// Records one tick: `detents` travelled during `elapsed_micros`; the
    /// gain they come with at acceleration `strength` (`0` off, up to
    /// [`MAX_ACCELERATION`]).
    ///
    /// `gain = 1 + strength × (SLOW − t) / t`, `t` the smoothed interval:
    /// one at [`SLOW_MICROS`] and above, growing as the detents close up.
    /// A detent slower than that, or turning the other way, starts again
    /// from one, so that a fine adjustment after a fast spin is fine at
    /// once.
    pub fn update(&mut self, detents: i8, elapsed_micros: u32, strength: u8) -> Gain {
        let since = self
            .since_micros
            .saturating_add(elapsed_micros)
            .min(SLOW_MICROS);
        if detents == 0 {
            self.since_micros = since;
            return Gain::ONE;
        }
        self.since_micros = 0;
        let direction = detents.signum();
        let interval = since / u32::from(detents.unsigned_abs());
        // From rest, even several detents in one tick are a start, not a
        // spin: a backend that batches detents must not jump at once.
        if direction != self.direction || since >= SLOW_MICROS || interval >= SLOW_MICROS {
            self.direction = direction;
            self.interval_micros = SLOW_MICROS;
            return Gain::ONE;
        }
        self.interval_micros = self.interval_micros.midpoint(interval);
        let strength = u32::from(strength.min(MAX_ACCELERATION));
        let interval = self.interval_micros.max(1);
        let extra = strength * (SLOW_MICROS - interval.min(SLOW_MICROS)) / interval;
        Gain::new(u16::try_from(1 + extra).unwrap_or(MAX_GAIN))
    }
}

impl Default for Pace {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::{Gain, MAX_GAIN, Pace, SLOW_MICROS, Turn};

    /// The gains of `N` detents one each `interval` microseconds.
    fn spin<const N: usize>(pace: &mut Pace, interval: u32, strength: u8) -> [u16; N] {
        core::array::from_fn(|_| pace.update(1, interval, strength).factor())
    }

    #[test]
    fn slow_detents_move_one_value_each() {
        let mut pace = Pace::new();
        assert!(
            spin::<10>(&mut pace, SLOW_MICROS, 4)
                .iter()
                .all(|&g| g == 1)
        );
        assert!(spin::<10>(&mut pace, 200_000, 4).iter().all(|&g| g == 1));
    }

    #[test]
    fn fast_detents_grow_the_gain_to_the_pace() {
        let mut pace = Pace::new();
        // 60 detents a second at strength 2: 1 + 2 × (50 − 16.7) / 16.7 = 5 at
        // most, nearer 4 as the smoothed interval closes in.
        let gains = spin::<8>(&mut pace, 16_667, 2);
        assert_eq!(gains[0], 1, "the first detent of a spin is a fine step");
        assert!(gains.windows(2).all(|pair| pair[0] <= pair[1]));
        assert_eq!(
            *gains.last().unwrap(),
            4,
            "the smoothed interval nears 16.7 ms"
        );
    }

    #[test]
    fn a_stronger_setting_accelerates_more() {
        let gain = |strength| {
            *spin::<8>(&mut Pace::new(), 20_000, strength)
                .last()
                .unwrap()
        };
        assert!(gain(1) < gain(2) && gain(2) < gain(4));
        assert_eq!(gain(0), 1, "off");
    }

    #[test]
    fn one_slow_detent_after_a_spin_is_fine_again() {
        let mut pace = Pace::new();
        spin::<8>(&mut pace, 10_000, 4);
        assert_eq!(pace.update(0, 30_000, 4), Gain::ONE);
        assert_eq!(pace.update(1, 30_000, 4), Gain::ONE);
    }

    #[test]
    fn turning_back_starts_from_one() {
        let mut pace = Pace::new();
        assert!(*spin::<8>(&mut pace, 10_000, 4).last().unwrap() > 1);
        assert_eq!(pace.update(-1, 10_000, 4), Gain::ONE);
    }

    #[test]
    fn several_detents_in_one_tick_count_as_close_together() {
        let mut pace = Pace::new();
        pace.update(1, 10_000, 2);
        assert!(pace.update(3, 15_000, 2).factor() > 1);
    }

    #[test]
    fn many_detents_from_rest_are_a_fine_start() {
        let mut pace = Pace::new();
        pace.update(1, 1_000, 4);
        assert_eq!(pace.update(1, 200_000, 4), Gain::ONE);
        assert_eq!(pace.update(20, 200_000, 4), Gain::ONE);
    }

    #[test]
    fn the_gain_is_bounded() {
        let mut pace = Pace::new();
        assert!(spin::<20>(&mut pace, 0, 4).iter().all(|&g| g <= MAX_GAIN));
        assert_eq!(Gain::new(0), Gain::ONE);
    }

    #[test]
    fn a_turn_keeps_short_ranges_fine() {
        let fast = Turn::new(2, Gain::new(10));
        assert_eq!(fast.over(5), 2, "a list of names");
        assert_eq!(fast.over(31), 2, "under twice the fine values");
        assert_eq!(fast.over(32), 4, "capped at 2");
        assert_eq!(fast.over(301), 20, "the gain itself");
        assert_eq!(Turn::fine(-3).over(1_000), -3);
        assert_eq!(fast.detents(), 2);
    }
}
