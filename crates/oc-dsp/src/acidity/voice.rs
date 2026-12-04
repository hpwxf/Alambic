//! `ACIDITY`'s voice at the audio rate (journal/D-051): the pitch and its
//! slide, the oscillator, the envelopes, the accent sweep, the ladder and
//! the drive, from the [`Coefficients`] it copies.

use super::ladder::Ladder;
use super::{Coefficients, Frame, MAX_RATIO};
use crate::approx::{exp2, tan, tanh};
use crate::blep::{Saw, Step, below, millivolts};

/// How close a slide must come to its pitch, in octaves, before it takes
/// it exactly: about a tenth of a cent.
const SNAP_OCTAVES: f32 = 1e-4;

/// One voice: its phase and pitch, its envelopes, its filters, and the
/// coefficients copied from the last [`Coefficients`].
#[derive(Debug, Clone)]
pub struct AcidityVoice {
    coefficients: Coefficients,
    saw: Saw,
    /// The pitch it plays or slides to, as the octaves of the phase step's
    /// fraction of a turn.
    target: f32,
    /// How far the pitch is from the target, in octaves: what a slide
    /// shrinks. Kept apart from the target, a small offset keeps its
    /// precision where the pitch itself, some octaves from zero, would stop
    /// moving once the steps fall below its last place.
    offset: f32,
    /// Whether the pitch is still on its way to the target.
    sliding: bool,
    /// The DC blocker's last input and output.
    dc: (f32, f32),
    ladder: Ladder,
    /// The filter envelope, zero to one.
    filter: f32,
    /// Whether it is still rising.
    filter_rising: bool,
    /// What the filter envelope keeps per sample as it falls, for this note.
    decay: f32,
    /// The VCA, zero to one.
    amp: f32,
    /// Whether it is still rising.
    amp_rising: bool,
    /// The accent sweep: the accented envelope, smoothed.
    sweep: f32,
    /// The strike last started.
    strike: u8,
}

impl AcidityVoice {
    /// A silent voice.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            coefficients: Coefficients::OFF,
            saw: Saw::at(0),
            target: Coefficients::OFF.target,
            offset: 0.0,
            sliding: false,
            dc: (0.0, 0.0),
            ladder: Ladder::NEW,
            filter: 0.0,
            filter_rising: false,
            decay: 0.0,
            amp: 0.0,
            amp_rising: false,
            sweep: 0.0,
            strike: 0,
        }
    }

    /// Plays what `setup` prepared from the next sample on, keeping the
    /// phase, the filters and the envelopes: copies, and a new strike starts
    /// the envelopes again from where they are. A pitch that does not slide
    /// is taken at once.
    pub fn apply(&mut self, setup: &Coefficients) {
        self.coefficients = *setup;
        let note = setup.note;
        if note.strike != self.strike {
            self.strike = note.strike;
            self.filter_rising = true;
            self.amp_rising = true;
        }
        self.decay = if note.accented {
            setup.accent_decay
        } else {
            setup.decay
        };
        // From rest, a note has nowhere to slide from.
        if note.glide && !self.saw.step().is_zero() {
            // Where the pitch was, against the new target.
            self.offset += self.target - setup.target;
            self.target = setup.target;
            self.sliding = self.offset.to_bits() != 0;
        } else {
            self.take_target();
        }
    }

    /// The pitch now, as the octaves of the phase step's fraction of a turn:
    /// what a test follows a slide by.
    #[must_use]
    pub fn pitch(&self) -> f32 {
        self.target + self.offset
    }

    /// The filter envelope now, zero to one.
    #[must_use]
    pub const fn filter_envelope(&self) -> f32 {
        self.filter
    }

    /// The VCA now, zero to one.
    #[must_use]
    pub const fn amp_envelope(&self) -> f32 {
        self.amp
    }

    /// The target pitch at once, and its exact step.
    fn take_target(&mut self) {
        self.target = self.coefficients.target;
        self.offset = 0.0;
        self.sliding = false;
        self.saw.set_step(self.coefficients.target_step);
    }

    /// One sample of every output, then advances.
    #[inline]
    pub fn next_frame(&mut self) -> Frame {
        if self.sliding {
            self.offset *= self.coefficients.glide;
            if self.offset.abs() < SNAP_OCTAVES {
                self.take_target();
            } else {
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                // Below half a turn, and saturating.
                let step = exp2(self.target + self.offset + 32.0) as u32;
                self.saw.set_step(Step::new(step));
            }
        }
        // Borrowed field by field beside the state, not copied whole.
        let c = &self.coefficients;
        // The oscillator, its DC blocked: `y = a (y + x - x_prev)`.
        let raw = self.saw.next(c.shape, c.lead);
        let (previous, blocked) = self.dc;
        let input = c.dc * (blocked + raw - previous);
        self.dc = (raw, input);

        // The filter envelope runs on whatever the gate does, as the
        // TB-303's.
        if self.filter_rising {
            self.filter += c.filter_attack;
            if !below(self.filter, 1.0) {
                self.filter = 1.0;
                self.filter_rising = false;
            }
        } else {
            self.filter *= self.decay;
        }
        let accented = if c.note.accented { self.filter } else { 0.0 };
        self.sweep += (accented - self.sweep) * c.sweep;
        if !c.note.gate {
            self.amp *= c.release;
        } else if self.amp_rising {
            self.amp += c.amp_attack;
            if !below(self.amp, 1.0) {
                self.amp = 1.0;
                self.amp_rising = false;
            }
        } else {
            self.amp *= c.amp_hold;
        }

        // The cutoff, in octaves of the rate, then the stages' gain for a
        // peak there: `tan(pi f / fs) / sqrt 2` (the peak sits at `√2 ωc`).
        let octaves = c.cutoff + c.env_octaves * self.filter + c.accent_octaves * self.sweep;
        let ratio = exp2(octaves).min(MAX_RATIO);
        let g = tan(core::f32::consts::PI * ratio) * core::f32::consts::FRAC_1_SQRT_2;
        let filtered = self.ladder.next(input, g, c.feedback);

        let mut level = filtered * c.compensation * self.amp * (1.0 + c.accent_gain * accented);
        if below(0.0, c.drive) {
            level = tanh(level * c.drive) * c.drive_norm;
        }
        Frame {
            out: millivolts(level * c.amplitude),
            env: millivolts(c.env_peak * self.filter + c.env_accent * self.sweep),
        }
    }
}

impl Default for AcidityVoice {
    fn default() -> Self {
        Self::new()
    }
}
