//! The multimode filter behind each lane (journal/D-061): a state-variable
//! filter integrated by trapezoids (Simper's "TPT" form), stable at every
//! cutoff and resonance.
//!
//! The prewarped gain `tan(pi fc / fs)` and the three products of its
//! solution are computed when the parameters change; per sample, it costs
//! nine multiplications and no division. The three responses it computes
//! together are mixed by three weights, which pick the mode without a
//! branch: low-pass, band-pass (its peak at unit gain), high-pass, or the
//! input alone.

use super::{Mode, cutoff_ratio, damping};
use crate::approx::{exp2_outlined, log2, tan};

/// What a lane's filter decides at a rate.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SvfCoefficients {
    /// `1 / (1 + g (g + k))`, then `g` and `g^2` times it.
    a: [f32; 3],
    /// The weights of the input, the band and the low outputs.
    mix: [f32; 3],
}

impl SvfCoefficients {
    /// The input passed as it is.
    pub const THROUGH: Self = Self {
        a: [1.0, 0.0, 0.0],
        mix: [1.0, 0.0, 0.0],
    };

    /// A filter of `mode`, its cutoff `cutoff` hundredths of an octave
    /// above [`super::LOWEST_CUTOFF_HZ`], its resonance `resonance`
    /// thousandths, at `rate_hz`.
    #[must_use]
    pub fn new(mode: Mode, cutoff: u16, resonance: u16, rate_hz: u32) -> Self {
        let g = tan(core::f32::consts::PI * cutoff_ratio(cutoff, rate_hz));
        let k = damping(resonance);
        let a1 = 1.0 / (1.0 + g * (g + k));
        // White noise through a resonant low- or high-pass grows by the
        // square root of Q, while a tone below the cutoff keeps its level:
        // brought back halfway, in decibels, so that neither the noise
        // swells nor the tone fades much as the resonance rises.
        let compensation = exp2_outlined(0.25 * log2(k / core::f32::consts::SQRT_2));
        let mix = match mode {
            Mode::LowPass => [0.0, 0.0, compensation],
            // The band's peak is `1 / k`.
            Mode::BandPass => [0.0, k, 0.0],
            // `x - k v1 - v2`.
            Mode::HighPass => [compensation, -k * compensation, -compensation],
            Mode::Off => [1.0, 0.0, 0.0],
        };
        Self {
            a: [a1, g * a1, g * g * a1],
            mix,
        }
    }

    /// The gain of this filter, set at `rate_hz`, for a sine of `hertz`:
    /// the ratio of the root mean squares out and in once settled. What the
    /// tests check its response by.
    #[cfg(test)]
    pub(crate) fn gain_at(&self, hertz: f32, rate_hz: u32) -> f32 {
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a test frequency, positive and a few kilohertz at most, in millihertz"
        )]
        let step = crate::phase_step((hertz * 1_000.0) as u32, rate_hz);
        let (mut state, mut phase) = (FilterState::NEW, 0u32);
        let (mut power_in, mut power_out) = (0.0f32, 0.0f32);
        let samples = 2 * rate_hz;
        for index in 0..samples {
            let input = crate::approx::sine(phase);
            let output = state.next(self, input);
            phase = phase.wrapping_add(step);
            if index > samples / 2 {
                power_in += input * input;
                power_out += output * output;
            }
        }
        crate::approx::exp2(0.5 * crate::approx::log2(power_out / power_in))
    }
}

/// The filter's two integrators.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FilterState {
    ic: [f32; 2],
}

impl FilterState {
    /// At rest.
    pub const NEW: Self = Self { ic: [0.0; 2] };

    /// Filters one sample.
    #[inline]
    pub fn next(&mut self, coefficients: &SvfCoefficients, input: f32) -> f32 {
        let [a1, a2, a3] = coefficients.a;
        let [ic1, ic2] = self.ic;
        let v3 = input - ic2;
        let band = a1 * ic1 + a2 * v3;
        let low = ic2 + a2 * ic1 + a3 * v3;
        self.ic = [2.0 * band - ic1, 2.0 * low - ic2];
        let [m0, m1, m2] = coefficients.mix;
        m0 * input + m1 * band + m2 * low
    }
}
