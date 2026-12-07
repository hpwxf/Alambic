//! The diode ladder (journal/D-051): four stages that load one another,
//! unlike the transistor ladder's buffered ones, which gives the TB-303 its
//! thinner resonance and a peak that moves with it.
//!
//! The linear model is Zavalishin's (*The Art of VA Filter Design*, the
//! diode ladder), each stage pulled by both neighbours and the last at twice
//! the gain, `ωc` being one:
//!
//! ```text
//! y1' = x  - 2 y1 + y2
//! y2' = y1 - 2 y2 + y3
//! y3' = y2 - 2 y3 + y4
//! y4' = 2 (y3 - y4)
//! x   = input - k y4
//! ```
//!
//! Its unity gain at 0 Hz, a slope of 24 dB per octave far above, and with
//! the feedback `k` a peak at `√2 ωc` that sustains itself from `k = 17`.
//!
//! Each stage integrates by the trapezoidal rule (TPT): `y = s + g y'`, `s`
//! the stage's state, then `s = 2 y - s`, with `g` prewarped so that the
//! peak falls where it should. The four equations form a tridiagonal system
//! in `y`, solved by Thomas's algorithm for the states and for the input
//! apart: `y = p + q x`. The feedback then gives `x` by one division (no
//! delay in the loop: zero-delay feedback), and the saturation applies to
//! it once solved linearly, which keeps the loop bounded at any feedback
//! (Zavalishin's cheap nonlinear solution).

use crate::approx::tanh;

/// The four stages' states.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Ladder {
    states: [f32; 4],
}

impl Ladder {
    /// At rest.
    pub(crate) const NEW: Self = Self { states: [0.0; 4] };

    /// The last stage's output for `input`, the stages' gain `g` (the
    /// integrators' prewarped `ωc T / 2`) and the feedback `k`, then
    /// advances.
    #[inline]
    pub(crate) fn next(&mut self, input: f32, g: f32, k: f32) -> f32 {
        let [s1, s2, s3, s4] = self.states;
        let diagonal = 1.0 + 2.0 * g;
        // Forward elimination: the sub-diagonal is `-g, -g, -2g`, the
        // super-diagonal `-g` throughout; each `c` is the super-diagonal
        // over the pivot, each `i` one over the pivot.
        let i1 = 1.0 / diagonal;
        let c1 = -g * i1;
        let i2 = 1.0 / (diagonal + g * c1);
        let c2 = -g * i2;
        let i3 = 1.0 / (diagonal + g * c2);
        let c3 = -g * i3;
        let i4 = 1.0 / (diagonal + 2.0 * g * c3);
        // The states' part, and the input's, the input standing in `g`
        // on the first row.
        let p1 = s1 * i1;
        let p2 = (s2 + g * p1) * i2;
        let p3 = (s3 + g * p2) * i3;
        let p4 = (s4 + 2.0 * g * p3) * i4;
        let q1 = g * i1;
        let q2 = g * q1 * i2;
        let q3 = g * q2 * i3;
        let q4 = 2.0 * g * q3 * i4;
        // `y4 = p4 + q4 x` and `x = input - k y4`.
        let x = tanh((input - k * p4) / (1.0 + k * q4));
        // Back substitution.
        let y4 = p4 + q4 * x;
        let y3 = p3 + q3 * x - c3 * y4;
        let y2 = p2 + q2 * x - c2 * y3;
        let y1 = p1 + q1 * x - c1 * y2;
        self.states = [2.0 * y1 - s1, 2.0 * y2 - s2, 2.0 * y3 - s3, 2.0 * y4 - s4];
        y4
    }
}

#[cfg(test)]
mod tests {
    use super::Ladder;
    use crate::approx::tan;

    const RATE: f32 = 47_619.0;

    /// The stages' gain for a peak at `hertz`.
    fn gain(hertz: f32) -> f32 {
        tan(core::f32::consts::PI * hertz / RATE) * core::f32::consts::FRAC_1_SQRT_2
    }

    #[test]
    fn it_passes_a_small_level_at_unity_gain_without_feedback() {
        let mut ladder = Ladder::NEW;
        let mut last = 0.0;
        for _ in 0..20_000 {
            last = ladder.next(0.1, gain(1_000.0), 0.0);
        }
        // `tanh` takes a little off even at 0.1.
        assert!((last - 0.1).abs() < 0.001, "{last}");
    }

    #[test]
    fn the_feedback_takes_the_passband_down_by_one_plus_k() {
        let mut ladder = Ladder::NEW;
        let mut last = 0.0;
        for _ in 0..40_000 {
            last = ladder.next(0.05, gain(2_000.0), 8.0);
        }
        assert!((last - 0.05 / 9.0).abs() < 2e-4, "{last}");
    }

    /// Rising zero crossings of the ladder ringing alone at feedback `k`
    /// after a kick, over the second half of `samples`, and the peak there.
    fn ring(hertz: f32, k: f32, samples: usize) -> (usize, f32) {
        let mut ladder = Ladder::NEW;
        let g = gain(hertz);
        let mut crossings = 0;
        let mut peak = 0.0f32;
        let mut last = 0.0;
        for index in 0..samples {
            let input = if index < 4 { 1.0 } else { 0.0 };
            let value = ladder.next(input, g, k);
            if index > samples / 2 {
                if last < 0.0 && value >= 0.0 {
                    crossings += 1;
                }
                peak = peak.max(value.abs());
            }
            last = value;
        }
        (crossings, peak)
    }

    #[test]
    fn past_seventeen_it_sings_at_its_cutoff() {
        // Two seconds: the second second's crossings count the hertz.
        let (crossings, peak) = ring(1_000.0, 17.5, 2 * 47_619);
        assert!((960..=1_040).contains(&crossings), "{crossings} Hz");
        assert!(peak > 0.01 && peak < 0.2, "held by the saturation: {peak}");
    }

    #[test]
    fn below_seventeen_it_rings_down() {
        let (_, peak) = ring(1_000.0, 14.0, 2 * 47_619);
        assert!(peak < 1e-4, "{peak}");
    }

    #[test]
    fn it_stays_bounded_at_any_feedback_and_cutoff() {
        let mut ladder = Ladder::NEW;
        let mut phase = 0u32;
        for index in 0..200_000u32 {
            #[expect(clippy::cast_precision_loss, reason = "below 20 000: exact in `f32`")]
            let hertz = 20.0 + (index % 20_000) as f32;
            phase = phase.wrapping_add(10_000_000);
            let input = if phase < 1 << 31 { 1.0 } else { -1.0 };
            let value = ladder.next(input, gain(hertz.min(0.42 * RATE)), 30.0);
            assert!(value.is_finite() && value.abs() < 2.0, "{value} at {index}");
        }
    }
}
