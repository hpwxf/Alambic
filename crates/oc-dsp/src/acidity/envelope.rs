//! `ACIDITY`'s filter envelope and its accent sweep (journal/D-051), apart
//! from the voice so that the applet can run the same one at its own rate
//! and draw what it puts out: one definition, whatever the rate.

use super::Coefficients;
use crate::MilliVolts;
use crate::blep::{below, millivolts};

/// The filter envelope and the accent sweep of one voice, advanced one
/// sample at a time at the rate its [`Coefficients`] were prepared for.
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
}

impl FilterEnvelope {
    /// At rest, before any note.
    pub const NEW: Self = Self {
        level: 0.0,
        rising: false,
        decay: 0.0,
        sweep: 0.0,
        strike: 0,
    };

    /// Takes the note of `setup`: a new strike starts the envelope again
    /// from where it is, and the note decides its fall (the shortest when
    /// accented). Returns whether the note is a new strike.
    pub fn apply(&mut self, setup: &Coefficients) -> bool {
        let note = setup.note;
        let struck = note.strike != self.strike;
        if struck {
            self.strike = note.strike;
            self.rising = true;
        }
        self.decay = if note.accented {
            setup.accent_decay
        } else {
            setup.decay
        };
        struck
    }

    /// Advances one sample under `c`, whatever the gate does, as the
    /// TB-303's; returns the envelope as the accent takes it: itself while
    /// the note is accented, zero otherwise.
    #[inline]
    pub fn next(&mut self, c: &Coefficients) -> f32 {
        if self.rising {
            self.level += c.filter_attack;
            if !below(self.level, 1.0) {
                self.level = 1.0;
                self.rising = false;
            }
        } else {
            self.level *= self.decay;
        }
        let accented = if c.note.accented { self.level } else { 0.0 };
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
    ///
    /// [`ENV_PEAK_MV`]: super::ENV_PEAK_MV
    /// [`ENV_ACCENT_MV`]: super::ENV_ACCENT_MV
    #[must_use]
    pub fn output(&self, c: &Coefficients) -> MilliVolts {
        millivolts(c.env_peak * self.level + c.env_accent * self.sweep)
    }
}

impl Default for FilterEnvelope {
    fn default() -> Self {
        Self::NEW
    }
}
