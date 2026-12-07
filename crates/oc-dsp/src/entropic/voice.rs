//! `ENTROPIC`'s lane at the audio rate (journal/D-061): its source and its
//! filter, from the [`Coefficients`] the voice copies.

use super::filter::FilterState;
use super::source::Source;
use super::{Coefficients, LaneCoefficients};
use crate::MilliVolts;
use crate::blep::millivolts;

/// The seed of the lane's random state.
const SEED: u32 = 0x1234_5678;

/// One lane: its source and its filter's state, and the loop that starts
/// its source again.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LaneVoice {
    source: Source,
    filter: FilterState,
    seed: u32,
    loop_phase: u32,
}

impl LaneVoice {
    /// A lane at rest, its random state started from `seed`.
    #[must_use]
    pub const fn new(seed: u32) -> Self {
        Self {
            source: Source::new(seed),
            filter: FilterState::NEW,
            seed,
            loop_phase: 0,
        }
    }

    /// Takes new coefficients, keeping its phases, its random state and its
    /// filter: a moving control never clicks.
    pub fn apply(&mut self, coefficients: &LaneCoefficients) {
        self.source.apply(coefficients);
    }

    /// One sample, filtered and crushed, in about `-1..=1` (a resonant
    /// peak may pass). At each turn of the loop, the source starts again
    /// from its seed, phases and draws alike: the same stretch of noise
    /// again, a pitch at the loop's rate; an oscillator is synced.
    #[inline]
    pub fn next(&mut self, coefficients: &LaneCoefficients) -> f32 {
        if coefficients.loop_step != 0 {
            let (phase, wrapped) = self.loop_phase.overflowing_add(coefficients.loop_step);
            self.loop_phase = phase;
            if wrapped {
                self.source.restart(self.seed, coefficients);
            }
        }
        let raw = self.source.next(coefficients);
        let filtered = self.filter.next(&coefficients.filter, raw);
        let [scale, inverse] = coefficients.crush;
        if scale.to_bits() == 0 {
            return filtered;
        }
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_precision_loss,
            reason = "truncated toward zero, saturating: `scale` levels either way"
        )]
        let crushed = (filtered * scale) as i32 as f32;
        crushed * inverse
    }

    /// Its source: what a test checks a change of coefficients keeps.
    #[must_use]
    pub const fn source(&self) -> &Source {
        &self.source
    }
}

/// The lane, and the coefficients copied from the last [`Coefficients`].
#[derive(Debug, Clone)]
pub struct EntropicVoice {
    coefficients: Coefficients,
    lane: LaneVoice,
    /// The envelope `TRIG` starts, zero to one, and the trigger count it
    /// last started at.
    envelope: f32,
    strike: u8,
}

impl EntropicVoice {
    /// A silent lane.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            coefficients: Coefficients::OFF,
            lane: LaneVoice::new(SEED),
            envelope: 1.0,
            strike: 0,
        }
    }

    /// Plays what `setup` prepared from the next sample on: copies, and
    /// keeps the lane's state.
    pub fn apply(&mut self, setup: &Coefficients) {
        self.coefficients = *setup;
        // No envelope (a release of one) is the full level, not the level
        // the last decay fell to: a decay turned back to `OFF` with no
        // trigger since would otherwise hold the lane silent.
        if setup.strike != self.strike || setup.release >= 1.0 {
            self.strike = setup.strike;
            self.envelope = 1.0;
        }
        if let Some(coefficients) = &setup.lane {
            self.lane.apply(coefficients);
        }
    }

    /// One sample, in millivolts; 0 V for a lane routed nowhere.
    #[inline]
    pub fn next_sample(&mut self) -> MilliVolts {
        match &self.coefficients.lane {
            Some(coefficients) => {
                let level = self.lane.next(coefficients) * self.envelope;
                self.envelope *= self.coefficients.release;
                millivolts(level * self.coefficients.amplitude)
            }
            None => 0,
        }
    }

    /// The level `RANDOM` holds: the generator's second lane.
    #[must_use]
    pub const fn random(&self) -> MilliVolts {
        self.coefficients.random
    }

    /// The lane: what a test follows.
    #[must_use]
    pub const fn lane(&self) -> &LaneVoice {
        &self.lane
    }
}

impl Default for EntropicVoice {
    fn default() -> Self {
        Self::new()
    }
}
