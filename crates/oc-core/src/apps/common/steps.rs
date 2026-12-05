//! What the step sequencers `NOTES` and `RHYTHM` share (journal/D-058): a
//! choice walked round by the encoder, the playhead over a column of steps,
//! a pulse on a port, signed values as the screen writes them.

use core::fmt::Write as _;

use crate::fmt::TextBuf;
use crate::framebuffer::FrameBuffer;
use crate::gfx::{self, Ink};
use crate::platform::MilliVolts;

/// A trigger's or a gate's level on a port: 5 V, as `RATCHET` and `MELODY`
/// write theirs.
pub const HIGH_MV: MilliVolts = 5_000;

/// The playhead's height: a triangle of three rows, its tip down.
const PLAYHEAD_ROWS: i32 = 3;

/// `index` moved by `turns` among `len`, wrapping round.
#[must_use]
pub fn wrapped(index: usize, len: usize, turns: i32) -> usize {
    let len = i32::try_from(len).unwrap_or(1).max(1);
    let moved = i32::try_from(index).unwrap_or(0) + turns;
    usize::try_from(moved.rem_euclid(len)).unwrap_or(0)
}

/// The playhead over the column from `x`, `width` wide, its top at `top`: a
/// triangle, its tip down, in inverse video, so it shows over a mark that
/// reaches the top as over nothing; cut to the column, so its neighbours
/// keep their marks.
pub fn playhead(frame: &mut FrameBuffer, top: i32, x: i32, width: i32) {
    let centre = x + (width - 1) / 2;
    let right = x + width - 1;
    for row in 0..PLAYHEAD_ROWS {
        // Rows narrow towards the tip.
        let half = PLAYHEAD_ROWS - 1 - row;
        let from = (centre - half).max(x);
        let to = (centre + half).min(right);
        gfx::hline(frame, from, top + row, to - from + 1, Ink::Invert);
    }
}

/// `value` in percent with its sign, `0%` without.
///
/// # Errors
///
/// When `out` has no room left.
pub fn write_percent(out: &mut TextBuf<16>, value: i32) -> core::fmt::Result {
    if value > 0 {
        write!(out, "+{value}%")
    } else {
        write!(out, "{value}%")
    }
}

/// `value` with its sign, `0` without.
///
/// # Errors
///
/// When `out` has no room left.
pub fn write_signed(out: &mut TextBuf<16>, value: i32) -> core::fmt::Result {
    if value > 0 {
        write!(out, "+{value}")
    } else {
        write!(out, "{value}")
    }
}

/// A pulse on a port: high from the tick it fires for [`Pulse::MICROS`],
/// and at least that tick, so that an input reading it internally sees it
/// high on one tick and low on a later one (journal/D-058).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pulse {
    /// Time left high.
    micros: u32,
}

impl Pulse {
    /// How long a pulse lasts: 1 ms, a tick of the module's loop.
    pub const MICROS: u32 = 1_000;

    /// Low.
    pub const LOW: Self = Self { micros: 0 };

    /// Counts `elapsed` microseconds off, first thing in a tick.
    pub const fn advance(&mut self, elapsed: u32) {
        self.micros = self.micros.saturating_sub(elapsed);
    }

    /// Fires it: high from this tick on.
    pub const fn fire(&mut self) {
        self.micros = Self::MICROS;
    }

    /// Whether it is high.
    #[must_use]
    pub const fn high(self) -> bool {
        self.micros > 0
    }

    /// Its level on a port.
    #[must_use]
    pub const fn level(self) -> MilliVolts {
        if self.high() { HIGH_MV } else { 0 }
    }
}

#[cfg(test)]
mod tests {
    use super::{Pulse, wrapped};

    #[test]
    fn a_pulse_is_high_on_its_tick_and_low_a_millisecond_on() {
        let mut pulse = Pulse::LOW;
        pulse.advance(1_000);
        pulse.fire();
        assert!(pulse.high());
        pulse.advance(500);
        assert!(pulse.high(), "two ticks of half a millisecond");
        pulse.advance(500);
        assert!(!pulse.high());
    }

    #[test]
    fn a_choice_wraps_round() {
        assert_eq!(wrapped(0, 4, -1), 3);
        assert_eq!(wrapped(3, 4, 2), 1);
    }
}
