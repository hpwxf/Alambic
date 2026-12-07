//! `ACIDITY`'s filter envelope and its accent sweep (journal/D-051), apart
//! from the voice so that the applet can run the same one at its own rate
//! and draw what it puts out: one definition, whatever the rate. What they
//! depend on is a small part of the voice's [`Coefficients`](super::Coefficients),
//! [`EnvelopeCoefficients`], so that the applet keeps that part alone.

use super::{
    Acidity, ENV_ACCENT_MV, ENV_PEAK_MV, FILTER_ATTACK_S, FULL, LONGEST_DECAY_MS, Note,
    SHORTEST_DECAY_MS, SWEEP_S, approach, keep, millivolts_f32, seconds,
};
use crate::MilliVolts;
use crate::blep::{below, fraction, millivolts};

/// What the filter envelope and the accent sweep do at a rate, computed
/// once when the parameters change (journal/D-040).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EnvelopeCoefficients {
    /// What the envelope rises by per sample.
    attack: f32,
    /// What it keeps per sample as it falls, for a plain note.
    decay: f32,
    /// The same for an accented note: the shortest.
    accent_decay: f32,
    /// What a sample takes of the way left to the accented envelope.
    sweep: f32,
    /// What the envelope at its top puts out, in millivolts.
    peak: f32,
    /// What the accent sweep at its top adds, in millivolts.
    accent: f32,
}

impl EnvelopeCoefficients {
    /// Nothing played.
    pub const OFF: Self = Self {
        attack: 1.0,
        decay: 0.0,
        accent_decay: 0.0,
        sweep: 1.0,
        peak: 0.0,
        accent: 0.0,
    };

    /// What `params` decide at `rate_hz` (at least one): `DECAY`, the
    /// accent and the resonance, which slows the sweep.
    #[must_use]
    pub fn new(params: &Acidity, rate_hz: u32) -> Self {
        #[expect(clippy::cast_precision_loss, reason = "a rate in hertz, below `2^24`")]
        let rate = rate_hz.max(1) as f32;
        let amount = |value: u16| fraction(i64::from(value.min(FULL)), 0) / f32::from(FULL);
        let decay_s = seconds(params.decay_ms.clamp(SHORTEST_DECAY_MS, LONGEST_DECAY_MS));
        Self {
            attack: 1.0 / (FILTER_ATTACK_S * rate),
            // A tenth after the decay's time: `ln 10` time constants.
            decay: keep(decay_s / core::f32::consts::LN_10, rate),
            accent_decay: keep(seconds(SHORTEST_DECAY_MS) / core::f32::consts::LN_10, rate),
            sweep: approach(SWEEP_S.0 + SWEEP_S.1 * amount(params.resonance), rate),
            peak: millivolts_f32(ENV_PEAK_MV),
            accent: millivolts_f32(ENV_ACCENT_MV) * amount(params.accent),
        }
    }
}

/// The filter envelope and the accent sweep of one voice, advanced one
/// sample at a time at the rate its [`EnvelopeCoefficients`] were prepared
/// for.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FilterEnvelope {
    /// The envelope, zero to one.
    level: f32,
    /// Whether it is still rising.
    rising: bool,
    /// What it keeps per sample as it falls, for this note.
    decay: f32,
    /// The accent sweep: the accented envelope, smoothed.
    sweep: f32,
    /// The strike last started.
    strike: u8,
    /// Whether the note under way is accented.
    accented: bool,
}

impl FilterEnvelope {
    /// At rest, before any note.
    pub const NEW: Self = Self {
        level: 0.0,
        rising: false,
        decay: 0.0,
        sweep: 0.0,
        strike: 0,
        accented: false,
    };

    /// Takes `note` under `c`: a new strike starts the envelope again from
    /// where it is, and the note decides its fall (the shortest when
    /// accented). Returns whether the note is a new strike.
    pub fn apply(&mut self, c: &EnvelopeCoefficients, note: Note) -> bool {
        let struck = note.strike != self.strike;
        if struck {
            self.strike = note.strike;
            self.rising = true;
        }
        self.accented = note.accented;
        self.decay = if note.accented {
            c.accent_decay
        } else {
            c.decay
        };
        struck
    }

    /// Advances one sample under `c`, whatever the gate does, as the
    /// TB-303's; returns the envelope as the accent takes it: itself while
    /// the note is accented, zero otherwise.
    #[inline]
    pub fn next(&mut self, c: &EnvelopeCoefficients) -> f32 {
        if self.rising {
            self.level += c.attack;
            if !below(self.level, 1.0) {
                self.level = 1.0;
                self.rising = false;
            }
        } else {
            self.level *= self.decay;
        }
        let accented = if self.accented { self.level } else { 0.0 };
        self.sweep += (accented - self.sweep) * c.sweep;
        accented
    }

    /// The envelope now, zero to one.
    #[must_use]
    pub const fn level(&self) -> f32 {
        self.level
    }

    /// The accent sweep now, zero to one.
    #[must_use]
    pub const fn sweep(&self) -> f32 {
        self.sweep
    }

    /// What the envelope and the accent sweep put out now under `c`, in
    /// millivolts: up to [`ENV_PEAK_MV`], and [`ENV_ACCENT_MV`] more under
    /// a full accent; the voice's [`Frame::env`](super::Frame::env).
    #[must_use]
    pub fn output(&self, c: &EnvelopeCoefficients) -> MilliVolts {
        millivolts(c.peak * self.level + c.accent * self.sweep)
    }
}

impl Default for FilterEnvelope {
    fn default() -> Self {
        Self::NEW
    }
}
