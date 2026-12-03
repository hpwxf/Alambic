//! The supersaw's oscillator (journal/D-037): its seven voices, the
//! high-pass and the parts, rendered in `f32` (journal/D-039), adopted over
//! the integer bank they were first written in, cheaper on the module and
//! as precise.
//!
//! The phases run as integers, a turn being `2^32`, and wrap for
//! free: in `f32` a phase near the end of its turn keeps 24 bits, and its
//! sum drifts off pitch at low notes (journal/D-039, F2). Each sample
//! reads it as a fraction of a turn; the `PolyBLEP` correction multiplies
//! by each voice's `1 / dt`, computed when the parameters change, so there
//! is still no division per sample. What the
//! preparation computes as a table or a root (the detune curve, the mix
//! laws, the normalisers, in integers in the parent module) is converted: `core` has no
//! `sqrt` without `std`, and Szabo's polynomial loses all its precision in
//! `f32`. Only the samples leave as millivolts, rounded and held within the
//! outputs.

use super::{CENTRE, Frame, LEFT, RIGHT, VOICES};
use crate::MilliVolts;
use crate::blep::{Saw, fraction, inverse, millivolts, turns};

/// A one-pole high-pass, `y = a (y + x - x_prev)`.
#[derive(Debug, Clone, Copy)]
struct HighPass {
    previous: f32,
    state: f32,
}

impl HighPass {
    /// At rest.
    const NEW: Self = Self {
        previous: 0.0,
        state: 0.0,
    };

    fn next(&mut self, input: f32, coefficient: f32) -> f32 {
        self.state = coefficient * (self.state + input - self.previous);
        self.previous = input;
        self.state
    }
}

/// Everything a supersaw's parameters decide, computed once when they
/// change (journal/D-040): built by [`Coefficients::new`], outside the audio
/// context; [`Oscillator::apply`] only copies it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Coefficients {
    steps: [u32; VOICES],
    inverses: [f32; VOICES],
    sub_step: u32,
    sub_inverse: f32,
    gains: [f32; VOICES],
    normalisers: (f32, f32),
    coefficient: f32,
    shape: f32,
    lead: u32,
    amplitude: f32,
}

impl Coefficients {
    /// Nothing played: what a new oscillator holds.
    pub const OFF: Self = Self {
        steps: [0; VOICES],
        inverses: [0.0; VOICES],
        sub_step: 0,
        sub_inverse: 0.0,
        gains: [0.0; VOICES],
        normalisers: (0.0, 0.0),
        coefficient: 0.0,
        shape: 0.0,
        lead: 1 << 31,
        amplitude: 0.0,
    };

    /// From the preparation in integers: the voices' steps, their gains
    /// in 1.15, the normalisers `2^32 / root` of gains in 1.15, and the
    /// blend: the shape in 1.15 and the lead a turn being `2^32`.
    pub(super) fn from_prepared(
        steps: &[u32; VOICES],
        gains: &[i64; VOICES],
        normalisers: (i64, i64),
        (shape, lead): (i64, u32),
        amplitude: MilliVolts,
    ) -> Self {
        let base = steps[CENTRE];
        Self {
            steps: *steps,
            inverses: steps.map(inverse),
            sub_step: base / 2,
            sub_inverse: inverse(base / 2),
            gains: gains.map(|gain| fraction(gain, 15)),
            // `2^32 / (root 2^15)`: one over the root is it over `2^17`.
            normalisers: (fraction(normalisers.0, 17), fraction(normalisers.1, 17)),
            // `1 / (1 + 2 pi f / fs)`.
            coefficient: 1.0 / (1.0 + core::f32::consts::TAU * turns(base)),
            shape: fraction(shape, 15),
            lead,
            amplitude: fraction(i64::from(amplitude), 0),
        }
    }
}

/// The running state of a supersaw: the voices' phases and the filters,
/// and the coefficients copied from the last [`Coefficients`].
#[derive(Debug, Clone)]
pub struct Oscillator {
    saws: [Saw; VOICES],
    sub: Saw,
    /// Each voice's gain.
    gains: [f32; VOICES],
    /// One over the root of the summed squared gains, for all seven voices
    /// and for one side.
    normalisers: (f32, f32),
    /// High-pass coefficient.
    coefficient: f32,
    /// The voices' waveform: 0 a sawtooth, one a pulse.
    shape: f32,
    /// The second sawtooth's lead, a turn being `2^32`.
    lead: u32,
    /// Peak level of one sawtooth, in millivolts.
    amplitude: f32,
    /// High-passes of the mono, left and right parts.
    filters: [HighPass; 3],
}

impl Oscillator {
    /// A silent oscillator starting at `phases`, a turn being `2^32`.
    pub(super) const fn starting_at(phases: &[u32; VOICES]) -> Self {
        let mut saws = [Saw::at(0); VOICES];
        let mut index = 0;
        while index < VOICES {
            saws[index] = Saw::at(phases[index]);
            index += 1;
        }
        Self {
            saws,
            sub: Saw::at(0),
            gains: [0.0; VOICES],
            normalisers: (0.0, 0.0),
            coefficient: 0.0,
            shape: 0.0,
            lead: 1 << 31,
            amplitude: 0.0,
            filters: [HighPass::NEW; 3],
        }
    }

    /// Each voice's phase step, a turn being `2^32`: what an analysis needs
    /// to tell a voice's harmonics from what folds back.
    #[must_use]
    pub fn steps(&self) -> [u32; VOICES] {
        self.saws.map(|saw| saw.step)
    }

    /// Each voice's phase now, a turn being `2^32`: with [`Self::steps`],
    /// what a reference rendering needs to start where the oscillator does.
    #[must_use]
    pub fn phases(&self) -> [u32; VOICES] {
        self.saws.map(|saw| saw.phase)
    }

    /// Plays what `setup` prepared from the next sample on, keeping the
    /// phases and the filters' state: copies only, no division.
    pub fn apply(&mut self, setup: &Coefficients) {
        for ((saw, &step), &inverse) in self.saws.iter_mut().zip(&setup.steps).zip(&setup.inverses)
        {
            saw.step = step;
            saw.inverse = inverse;
        }
        self.sub.step = setup.sub_step;
        self.sub.inverse = setup.sub_inverse;
        self.gains = setup.gains;
        self.normalisers = setup.normalisers;
        self.coefficient = setup.coefficient;
        self.shape = setup.shape;
        self.lead = setup.lead;
        self.amplitude = setup.amplitude;
    }

    /// One sample of every part, then advances.
    #[inline]
    pub fn next_frame(&mut self) -> Frame {
        // Each voice weighed by its gain.
        let mut values = [0.0f32; VOICES];
        for ((value, saw), gain) in values.iter_mut().zip(&mut self.saws).zip(self.gains) {
            *value = saw.next(self.shape, self.lead) * gain;
        }
        let centre = values[CENTRE];
        let left = LEFT.iter().map(|&index| values[index]).sum::<f32>();
        let right = RIGHT.iter().map(|&index| values[index]).sum::<f32>();
        let (all, one_side) = self.normalisers;
        let sums = [
            (centre + left + right) * all,
            (centre + left) * one_side,
            (centre + right) * one_side,
        ];
        let mut parts = [0; 3];
        for ((part, filter), sum) in parts.iter_mut().zip(&mut self.filters).zip(sums) {
            // Falling sawtooths (journal/D-037, revision of 2026-11-18).
            *part = millivolts(-filter.next(sum, self.coefficient) * self.amplitude);
        }
        // A sawtooth whatever the shape.
        let sub = millivolts(-self.sub.next(0.0, 0) * self.amplitude);
        Frame {
            mono: parts[0],
            left: parts[1],
            right: parts[2],
            sub,
        }
    }
}
