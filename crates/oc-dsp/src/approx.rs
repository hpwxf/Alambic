//! The functions a block needs once a sample that `core` lacks without
//! `std` (journal/D-051): `exp2` for a pitch or a cutoff in octaves, `tan`
//! for the prewarping of a filter's cutoff, `tanh` for a saturation, `sine`
//! of a phase for `ENTROPIC`'s modulations (journal/D-061). Each is
//! an approximation in `f32` checked against `std` on the host, accurate far
//! beyond what an output in millivolts can show.
//!
//! Comparisons are left to `max` and `min`, which the Cortex-M7 does in one
//! instruction each without moving the FPU's flags (journal/D-039).

/// The polynomial of degree 5 through the Chebyshev nodes of `2^f` on
/// `[0, 1)`: within `1.1e-7` of it relatively, about `2e-4` cent.
const EXP2: [f32; 6] = [
    0.999_999_9,
    0.693_154_5,
    0.240_141_82,
    0.055_860_337,
    0.008_949_59,
    0.001_893_754,
];

/// `2^x`, `x` held within `-126` and `127`: a normal `f32`. The fraction
/// is taken from the floor of `x`, not from `x` moved up to a positive
/// value, so that a small `x` (a coefficient a hair below one) keeps its
/// precision.
#[inline]
#[must_use]
pub fn exp2(x: f32) -> f32 {
    #[expect(
        clippy::manual_clamp,
        reason = "`max` then `min`, not `clamp`: two instructions on the core, and a NaN comes out held at the bottom rather than propagated"
    )]
    let x = x.max(-126.0).min(127.0);
    #[expect(clippy::cast_possible_truncation, reason = "within -126 and 127")]
    let truncated = x as i32;
    #[expect(clippy::cast_precision_loss, reason = "small integers: exact")]
    let whole = if truncated as f32 > x {
        truncated - 1
    } else {
        truncated
    };
    #[expect(clippy::cast_precision_loss, reason = "a small integer: exact")]
    let fraction = x - whole as f32;
    let [c0, c1, c2, c3, c4, c5] = EXP2;
    let mantissa =
        c0 + fraction * (c1 + fraction * (c2 + fraction * (c3 + fraction * (c4 + fraction * c5))));
    #[expect(
        clippy::cast_sign_loss,
        reason = "from 1 to 254: the exponent field of `2^whole`, with its bias"
    )]
    let field = (whole + 127) as u32;
    f32::from_bits(field << 23) * mantissa
}

/// `log2(x)`, `x` a positive normal `f32` (zero or less gives `-127`): the
/// exponent from the bits, and the mantissa, brought within a half octave
/// of one, through the series of `2 atanh(t) / ln 2`, `t = (m - 1) / (m +
/// 1)`, to its fifth term: within `1e-8` octave. Once per change, where a
/// pitch is prepared, not per sample.
#[must_use]
pub fn log2(x: f32) -> f32 {
    if x <= 0.0 || x.is_nan() {
        return -127.0;
    }
    let bits = x.to_bits();
    #[expect(clippy::cast_possible_wrap, reason = "eight bits")]
    let mut exponent = ((bits >> 23) & 0xFF) as i32 - 127;
    let mut mantissa = f32::from_bits((bits & 0x007F_FFFF) | 0x3F80_0000);
    if mantissa > core::f32::consts::SQRT_2 {
        mantissa *= 0.5;
        exponent += 1;
    }
    let t = (mantissa - 1.0) / (mantissa + 1.0);
    let square = t * t;
    let series =
        t * (1.0 + square * (1.0 / 3.0 + square * (0.2 + square * (1.0 / 7.0 + square / 9.0))));
    #[expect(clippy::cast_precision_loss, reason = "within a few hundred")]
    let exponent = exponent as f32;
    exponent + 2.0 * core::f32::consts::LOG2_E * series
}

/// The highest cutoff a filter prewarped by [`tan`] may take, as a fraction
/// of the rate: below where the approximation grows apart from `tan`, above
/// anything audible at 47.6 kHz.
pub const MAX_CUTOFF_RATIO: f32 = 0.42;

/// `tan(x)`, `x` from 0 to about 1.32 (a cutoff of [`MAX_CUTOFF_RATIO`]
/// times the rate): Padé's `[5/4]`, within `8e-6` of it relatively there.
/// `const`, so that a fixed bank of filters is a table of the image.
#[inline]
#[must_use]
pub const fn tan(x: f32) -> f32 {
    let square = x * x;
    x * (945.0 - 105.0 * square + square * square)
        / (945.0 - 420.0 * square + 15.0 * square * square)
}

/// A soft saturation close to `tanh(x)` (within 0.024): `x (27 + x^2) /
/// (27 + 9 x^2)`, which reaches one with a flat slope at 3, held at one
/// beyond. Odd, smooth (its slope continuous) and bounded: what a
/// saturation needs of it, more than the exact curve.
#[inline]
#[must_use]
pub fn tanh(x: f32) -> f32 {
    #[expect(
        clippy::manual_clamp,
        reason = "`max` then `min`, not `clamp`: two instructions on the core, and a NaN comes out held rather than propagated"
    )]
    let x = x.max(-3.0).min(3.0);
    let square = x * x;
    x * (27.0 + square) / (27.0 + 9.0 * square)
}

/// The terms of `sin(pi x / 2)` on `[-1, 1]`, its Taylor series to the
/// seventh power: within `1.6e-4` of it at the ends, closer inside.
const SINE: [f32; 4] = [
    core::f32::consts::FRAC_PI_2,
    -0.645_964_1,
    0.079_692_63,
    -0.004_681_754,
];

/// `sin(2 pi t)`, `t` the fraction of a turn `phase` stands for (a turn
/// being `2^32`), within `1.6e-4`. The phase is folded onto the quarter turn
/// either side of zero in integers, the polynomial does the rest: no
/// floating-point comparison (journal/D-039).
#[inline]
#[must_use]
pub fn sine(phase: u32) -> f32 {
    const QUARTER: i32 = 1 << 30;
    #[expect(
        clippy::cast_possible_wrap,
        reason = "read as a signed fraction of a turn: `-1/2` to `1/2`"
    )]
    let signed = phase as i32;
    // `sin(1/2 - t) = sin(t)`, and `sin(-1/2 - t)` too: past a quarter turn
    // either way, its mirror, which `i32::MIN - t` is once it wraps.
    let folded = if signed.unsigned_abs() > QUARTER.unsigned_abs() {
        i32::MIN.wrapping_sub(signed)
    } else {
        signed
    };
    #[expect(
        clippy::cast_precision_loss,
        reason = "a quarter turn is one: 24 bits of it are plenty"
    )]
    let x = folded as f32 / 1_073_741_824.0;
    let square = x * x;
    let [c1, c3, c5, c7] = SINE;
    x * (c1 + square * (c3 + square * (c5 + square * c7)))
}

#[cfg(test)]
#[expect(
    clippy::cast_possible_truncation,
    reason = "values in `f64`, tried in `f32`"
)]
mod tests {
    extern crate std;

    use super::{exp2, log2, sine, tan, tanh};

    #[test]
    fn sine_is_within_its_bound_round_the_turn() {
        for step in 0..=4_096u32 {
            let phase = step.wrapping_mul(1 << 20).wrapping_add(step * 977);
            let turns = f64::from(phase) / 4_294_967_296.0;
            let exact = (turns * core::f64::consts::TAU).sin();
            let error = (f64::from(sine(phase)) - exact).abs();
            assert!(error < 2e-4, "sin of {turns} turn: {}", sine(phase));
        }
        assert_eq!(sine(0), 0.0);
        assert!((sine(1 << 30) - 1.0).abs() < 2e-4);
        assert!((sine(3 << 30) + 1.0).abs() < 2e-4);
    }

    #[test]
    fn log2_is_within_its_bound_and_undone_by_exp2() {
        for step in 1..=10_000 {
            let x = f64::from(step) * 0.731;
            #[expect(
                clippy::cast_possible_truncation,
                reason = "a test input rounded to `f32` on purpose: the function under test takes `f32`"
            )]
            let single = x as f32;
            let error = (f64::from(log2(single)) - f64::from(single).log2()).abs();
            assert!(error < 2e-6, "log2 {x}");
            let back = f64::from(exp2(log2(single)));
            assert!((back / f64::from(single) - 1.0).abs() < 3e-6);
        }
        assert_eq!(log2(1.0), 0.0);
        assert_eq!(log2(0.25), -2.0);
        assert_eq!(log2(0.0), -127.0);
        assert_eq!(log2(-1.0), -127.0);
    }

    #[test]
    fn exp2_is_within_its_bound_over_the_pitches() {
        for step in -4_000..=4_000 {
            let x = f64::from(step) / 125.0;
            #[expect(
                clippy::cast_possible_truncation,
                reason = "a test input rounded to `f32` on purpose: the function under test takes `f32`"
            )]
            let approximation = f64::from(exp2(x as f32));
            let exact = 2f64.powf(f64::from(x as f32));
            let error = (approximation / exact - 1.0).abs();
            assert!(error < 4e-7, "2^{x}: {approximation} for {exact}");
        }
    }

    #[test]
    fn exp2_is_exact_enough_on_whole_octaves_and_holds_its_ends() {
        for octave in -20..=31 {
            let exact = 2f64.powi(octave);
            #[expect(
                clippy::cast_precision_loss,
                reason = "a small integer: exact in `f32`"
            )]
            let value = f64::from(exp2(octave as f32));
            assert!((value / exact - 1.0).abs() < 4e-7, "2^{octave}");
        }
        assert!(exp2(-1_000.0) > 0.0 && exp2(-1_000.0) < 1e-37);
        assert!(exp2(1_000.0).is_finite());
        assert!(exp2(f32::NAN).is_finite(), "held, not propagated");
    }

    #[test]
    fn tan_is_within_its_bound_up_to_the_highest_cutoff() {
        for step in 0..=1_320 {
            let x = f64::from(step) / 1_000.0;
            #[expect(
                clippy::cast_possible_truncation,
                reason = "a test input rounded to `f32` on purpose: the function under test takes `f32`"
            )]
            let approximation = f64::from(tan(x as f32));
            let exact = f64::from(x as f32).tan();
            if step > 0 {
                assert!((approximation / exact - 1.0).abs() < 1e-5, "tan {x}");
            }
        }
    }

    #[test]
    fn tanh_is_close_odd_bounded_and_flat_at_its_ends() {
        for step in -6_000..=6_000 {
            let x = f64::from(step) / 1_000.0;
            #[expect(
                clippy::cast_possible_truncation,
                reason = "a test input rounded to `f32` on purpose: the function under test takes `f32`"
            )]
            let value = tanh(x as f32);
            assert!((f64::from(value) - x.tanh()).abs() < 0.025, "tanh {x}");
            #[expect(
                clippy::cast_possible_truncation,
                reason = "a test input rounded to `f32` on purpose: the function under test takes `f32`"
            )]
            let opposite = tanh(-x as f32);
            assert_eq!(value, -opposite);
            assert!(value.abs() <= 1.0 + 1e-6, "bounded: {value}");
        }
        assert!(1.0 - tanh(2.99) < 1e-4, "it reaches one flat");
        assert_eq!(tanh(f32::INFINITY), 1.0);
    }
}
