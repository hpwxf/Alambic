//! The integer arithmetic the scene is drawn with: angles in turns, a sine
//! by polynomial, a vector brought back to unit length, and the hash that
//! stands for the prototype's random draws.
//!
//! Nothing here is stored between frames, and nothing is a table in memory:
//! every constant of the scene is drawn again from its seed when it is
//! needed (journal/D-new-screensaver).

/// One in Q14, the scale of a sine and of a unit vector.
pub(super) const ONE: i32 = 1 << 14;

/// One pixel in Q8, the scale of a position.
pub(super) const PX: i32 = 1 << 8;

/// Frames in one loop of the animation: 24 seconds at 20 frames a second.
/// Every frequency of the scene is a whole number of turns over it, so the
/// last frame leads back into the first.
pub(super) const LOOP_FRAMES: u32 = 480;

/// An angle, a whole turn being `2^16`: it wraps for free.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Angle(pub(super) u16);

impl Angle {
    /// The angle of `units` 2^-16 turns, its whole turns dropped.
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "an angle wraps: the bits above the turn are whole turns"
    )]
    pub(super) const fn wrapping(units: i64) -> Self {
        Self(units as u16)
    }

    /// `amount × rate >> shift` 2^-16 turns, the rate scaled by `2^shift`:
    /// a rate in radians written in units of the turn.
    pub(super) const fn scaled(amount: i64, rate: i64, shift: u32) -> Self {
        Self::wrapping((amount * rate) >> shift)
    }

    /// `milliradians` as an angle, rounded down.
    pub(super) const fn radians_milli(milliradians: i32) -> Self {
        // 2^16 / (2π × 1000), in 2^-16: one milliradian is 10.43 units.
        Self::scaled(milliradians as i64, 683_565, 16)
    }

    /// `turns` whole turns over the animation's loop, at `frame`: the
    /// prototype's `turns × 2π / 24 s × t`.
    pub(super) const fn cycle(turns: u32, frame: u32) -> Self {
        // In 32 bits: a 64-bit division is a call on the module.
        let step = (turns * frame) % LOOP_FRAMES;
        Self::wrapping((step * 65_536 / LOOP_FRAMES) as i64)
    }

    /// The angle `turns` turns ahead, a turn being `2^16`.
    pub(super) const fn plus(self, other: Self) -> Self {
        Self(self.0.wrapping_add(other.0))
    }

    /// The opposite angle.
    pub(super) const fn neg(self) -> Self {
        Self(self.0.wrapping_neg())
    }

    /// `self` scaled by `factor`, an integer.
    pub(super) const fn times(self, factor: u32) -> Self {
        Self::wrapping(self.0 as i64 * factor as i64)
    }

    /// Its sine, in Q14.
    ///
    /// A fifth-order odd polynomial over the quarter turn, its coefficients
    /// those of the Taylor series but for the last, set so that the peak is
    /// exactly one: within 7.10⁻⁴ of the sine, far below a pixel on the
    /// swings of a few pixels it draws.
    pub(super) const fn sin(self) -> i32 {
        let quadrant = self.0 >> 14;
        let mut x = (self.0 & 0x3FFF) as i32;
        if quadrant & 1 == 1 {
            x = ONE - x;
        }
        let x2 = (x * x) >> 14;
        // π/2, (π/2)³/6 and 1 - π/2 + (π/2)³/6, in Q14.
        let inner = 10_583 - ((x2 * 1_232) >> 14);
        let value = (x * (25_735 - ((x2 * inner) >> 14))) >> 14;
        if quadrant >= 2 { -value } else { value }
    }
}

/// The sine of every 256th of a turn, built once and kept in the cache of
/// the screen in front: the liquid reads two per pixel, a polynomial each
/// would cost more than the rest of the frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct SineTable([i16; 256]);

impl SineTable {
    /// Every entry computed.
    pub(super) fn new() -> Self {
        let mut table = [0; 256];
        for (index, entry) in (0_u16..).zip(table.iter_mut()) {
            // A sine in Q14 is within ±2^14.
            *entry = i16::try_from(Angle(index << 8).sin()).unwrap_or(0);
        }
        Self(table)
    }

    /// The sine of `angle`, in Q14, to a 256th of a turn.
    pub(super) fn sin(&self, angle: Angle) -> i32 {
        i32::from(self.0[usize::from(angle.0 >> 8)])
    }
}

/// `(x, y)`, a vector of length between 0.6 and 1.4 or so in Q14, brought
/// back to unit length.
///
/// Two steps of Newton's method for the inverse square root, from one:
/// within 3 % of a unit vector over that range, and the path that uses it
/// normalises again at every step, so the error never accumulates. A
/// shorter vector, which the path meets only when a flame on the wrong
/// side of the glass is turned back, goes through the exact root.
pub(super) fn unit(x: i32, y: i32) -> (i32, i32) {
    let norm2 = (x * x + y * y) >> 14;
    if norm2 < ONE / 3 {
        let root = i32::try_from((x * x + y * y).unsigned_abs().isqrt()).unwrap_or(ONE);
        return if root == 0 {
            (0, -ONE)
        } else {
            (x * ONE / root, y * ONE / root)
        };
    }
    let first = (3 * ONE - norm2) / 2;
    let squared = (((norm2 * first) >> 14) * first) >> 14;
    let inverse = (first * ((3 * ONE - squared) / 2)) >> 14;
    ((x * inverse) >> 14, (y * inverse) >> 14)
}

/// A seed's bits well mixed (`lowbias32`), for the scene's draws.
pub(super) const fn mix(seed: u32) -> u32 {
    let mut x = seed;
    x ^= x >> 16;
    x = x.wrapping_mul(0x7FEB_352D);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846C_A68B);
    x ^= x >> 16;
    x
}

/// A draw in `[low, high)` from `seed`, uniform.
pub(super) fn between(seed: u32, low: i32, high: i32) -> i32 {
    // A fraction of 2^16 times the span: its top half is within the span.
    let part = (i64::from(high - low) * i64::from(fraction(seed))) >> 16;
    low + i32::try_from(part).unwrap_or(0)
}

/// A fraction of `2^16` from `seed`, uniform in `[0, 1)`.
pub(super) const fn fraction(seed: u32) -> u32 {
    mix(seed) >> 16
}

#[cfg(test)]
mod tests {
    use super::{Angle, ONE, SineTable, unit};

    #[test]
    fn the_sine_follows_the_circle() {
        for step in 0..1_024_u32 {
            let angle = Angle::wrapping(i64::from(step * 64));
            let exact = (f64::from(step) / 1_024.0 * core::f64::consts::TAU).sin();
            let ours = f64::from(angle.sin()) / f64::from(ONE);
            assert!(
                (exact - ours).abs() < 7e-4,
                "step {step}: {ours} for {exact}"
            );
        }
        assert_eq!(Angle(0x4000).sin(), ONE, "the peak is one");
    }

    #[test]
    fn the_table_reads_the_polynomial() {
        let table = SineTable::new();
        assert_eq!(table.sin(Angle(0x4000)), ONE);
        assert_eq!(table.sin(Angle(0x40FF)), ONE, "to a 256th of a turn");
    }

    #[test]
    fn a_cycle_comes_back_after_the_loop() {
        assert_eq!(Angle::cycle(3, 0), Angle::cycle(3, super::LOOP_FRAMES));
        assert_eq!(Angle::cycle(1, 120), Angle(0x4000), "a quarter of the loop");
    }

    #[test]
    fn radians_turn_into_angles() {
        let quarter = Angle::radians_milli(1_571);
        assert!(quarter.0.abs_diff(0x4000) < 8, "{:#x}", quarter.0);
    }

    #[test]
    fn unit_vectors_come_out_near_one() {
        for (x, y) in [
            (0, -ONE * 7 / 10),
            (ONE, ONE / 3),
            (-ONE / 5, ONE / 10),
            (9_000, -9_000),
        ] {
            let (ux, uy) = unit(x, y);
            let length = f64::from(ux).hypot(f64::from(uy)) / f64::from(ONE);
            assert!((length - 1.0).abs() < 0.03, "({x}, {y}): {length}");
        }
    }
}
