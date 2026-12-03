//! The band-limited sawtooth the oscillators share (journal/D-037, D-051):
//! an integer phase, a turn being `2^32`, read as a fraction of a turn, its
//! jump smoothed by a two-sample polynomial (`PolyBLEP`), and the small
//! helpers every block rendering in `f32` needs at its edges (journal/D-039).
//!
//! The phases run as integers and wrap for free: in `f32` a phase near the
//! end of its turn keeps 24 bits, and its sum drifts off pitch at low notes
//! (journal/D-039, F2). The correction multiplies by `1 / dt`, which a
//! block computes when the step changes, not per sample.

use crate::{MilliVolts, OUT_MAX_MV, OUT_MIN_MV};

/// One free-running sawtooth with what its correction needs.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Saw {
    /// Where it is in its turn, a turn being `2^32`.
    pub(crate) phase: u32,
    /// The phase advanced per sample, below half a turn.
    pub(crate) step: u32,
    /// One over the step as a fraction of a turn, zero at rest.
    pub(crate) inverse: f32,
}

impl Saw {
    /// At rest, at `phase`.
    pub(crate) const fn at(phase: u32) -> Self {
        Self {
            phase,
            step: 0,
            inverse: 0.0,
        }
    }

    /// Runs at `step` a sample from the next one on, keeping its phase.
    pub(crate) fn set_step(&mut self, step: u32) {
        self.step = step;
        self.inverse = inverse(step);
    }

    /// The band-limited value at the current phase, then advances: a
    /// sawtooth less `shape` (zero to one) of the same `lead` on (a turn
    /// being `2^32`), which blends it into a pulse of that width, a square
    /// at half a turn.
    #[inline]
    pub(crate) fn next(&mut self, shape: f32, lead: u32) -> f32 {
        let mut value = polyblep_saw(self.phase, self.step, self.inverse);
        if below(0.0, shape) {
            let ahead = self.phase.wrapping_add(lead);
            value -= shape * polyblep_saw(ahead, self.step, self.inverse);
        }
        self.phase = self.phase.wrapping_add(self.step);
        value
    }
}

/// A sawtooth at `phase` (a turn being `2^32`), rising from -1 to 1 over the
/// turn, with its jump at the wrap smoothed over the samples on either
/// side, its unit being one. Where it is against the jump is decided in
/// integers, and the distance to it is taken there too, exactly, before it
/// becomes a fraction.
#[inline]
pub(crate) fn polyblep_saw(phase: u32, step: u32, inverse: f32) -> f32 {
    let naive = 2.0 * turns(phase) - 1.0;
    let residual = if phase < step {
        let rest = 1.0 - turns(phase) * inverse;
        -rest * rest
    } else if phase > u32::MAX - step {
        let rest = 1.0 - turns(phase.wrapping_neg()) * inverse;
        rest * rest
    } else {
        0.0
    };
    naive - residual
}

/// Whether `low < high`, both at least zero: the order of their bits is
/// theirs, so an integer comparison gives it. A floating-point one costs
/// the core a transfer of the FPU's flags and a stall before the branch,
/// once per voice and per sample here (journal/D-039).
#[inline]
pub(crate) fn below(low: f32, high: f32) -> bool {
    low.to_bits() < high.to_bits()
}

/// One over a step (a turn being `2^32`) as a fraction of a turn, zero at
/// rest.
pub(crate) fn inverse(step: u32) -> f32 {
    if step == 0 { 0.0 } else { 1.0 / turns(step) }
}

/// A phase or a step, a turn being `2^32`, as a fraction of a turn.
#[inline]
pub(crate) const fn turns(phase: u32) -> f32 {
    #[allow(clippy::cast_precision_loss)]
    // A fraction of a turn needs 24 bits, not 32.
    let phase = phase as f32;
    phase / 4_294_967_296.0
}

/// `value` with `bits` fractional bits.
pub(crate) fn fraction(value: i64, bits: u32) -> f32 {
    #[allow(clippy::cast_precision_loss)]
    // Gains, normalisers and levels, all far below `2^24` in their unit.
    let value = value as f32;
    #[allow(clippy::cast_precision_loss)]
    // A power of two, exact in `f32`.
    let unit = (1u64 << bits) as f32;
    value / unit
}

/// `level` rounded to the millivolt and held within what the outputs can
/// produce: rounded half away from zero by adding a signed half, converted
/// (the conversion saturates), then held in integers, so that no
/// floating-point comparison is left (journal/D-039).
#[inline]
pub(crate) fn millivolts(level: f32) -> MilliVolts {
    #[allow(clippy::cast_possible_truncation)]
    // Saturates at the `i32` range, far beyond the outputs'.
    let rounded = (level + 0.5f32.copysign(level)) as MilliVolts;
    rounded.clamp(OUT_MIN_MV, OUT_MAX_MV)
}

#[cfg(test)]
mod tests {
    use super::{Saw, below, millivolts, polyblep_saw};

    #[test]
    fn below_orders_non_negative_values_as_the_comparison_does() {
        let values = [
            0.0,
            f32::from_bits(1),
            f32::MIN_POSITIVE,
            1e-7,
            0.25,
            0.5 - f32::EPSILON,
            0.5,
            1.0 - f32::EPSILON / 2.0,
            1.0,
            1.0 + f32::EPSILON,
            2.0,
        ];
        for low in values {
            for high in values {
                assert_eq!(below(low, high), low < high, "{low} < {high}");
            }
        }
    }

    /// `1 / step` of a step of `2^24`, a 256th of a turn.
    const INVERSE: f32 = 256.0;

    #[test]
    fn the_saw_is_naive_away_from_its_jump() {
        assert!(polyblep_saw(1 << 31, 1 << 24, INVERSE).abs() < 1e-6);
        assert!((polyblep_saw(3 << 30, 1 << 24, INVERSE) - 0.5).abs() < 1e-6);
    }

    #[test]
    fn the_saw_is_continuous_across_its_jump() {
        assert!(polyblep_saw(0, 1 << 24, INVERSE).abs() < 1e-6);
        assert!(polyblep_saw(u32::MAX, 1 << 24, INVERSE).abs() < 1e-3);
    }

    #[test]
    fn a_new_step_keeps_the_phase() {
        let mut saw = Saw::at(1 << 30);
        saw.set_step(1 << 24);
        assert!((saw.inverse - INVERSE).abs() < 1e-3);
        saw.next(0.0, 0);
        assert_eq!(saw.phase, (1 << 30) + (1 << 24));
        saw.set_step(0);
        assert_eq!(saw.inverse, 0.0, "at rest");
    }

    #[test]
    fn levels_are_rounded_and_held() {
        assert_eq!(millivolts(1.4), 1);
        assert_eq!(millivolts(-1.6), -2);
        assert_eq!(millivolts(1e9), crate::OUT_MAX_MV);
        assert_eq!(millivolts(-1e9), crate::OUT_MIN_MV);
        assert_eq!(millivolts(-0.0), 0);
        assert_eq!(millivolts(f32::NAN), 0);
        assert_eq!(millivolts(2.5), 3);
        assert_eq!(millivolts(-2.5), -3);
    }
}
