//! `ENTROPIC`'s lane at the audio rate (journal/D-061): its source and its
//! filter, from the [`Coefficients`] the voice copies.

use super::filter::FilterState;
use super::source::Source;
use super::{Coefficients, LaneCoefficients};
use crate::MilliVolts;
use crate::blep::millivolts;

/// The seed of the lane's random state.
const SEED: u32 = 0x1234_5678;

/// One lane: its source and its filter's state.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LaneVoice {
    source: Source,
    filter: FilterState,
}

impl LaneVoice {
    /// A lane at rest, its random state started from `seed`.
    #[must_use]
    pub const fn new(seed: u32) -> Self {
        Self {
            source: Source::new(seed),
            filter: FilterState::NEW,
        }
    }

    /// Takes new coefficients, keeping its phases, its random state and its
    /// filter: a moving control never clicks.
    pub fn apply(&mut self, coefficients: &LaneCoefficients) {
        self.source.apply(coefficients);
    }

    /// One sample, filtered, in about `-1..=1` (a resonant peak may pass).
    #[inline]
    pub fn next(&mut self, coefficients: &LaneCoefficients) -> f32 {
        let raw = self.source.next(coefficients);
        self.filter.next(&coefficients.filter, raw)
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
}

impl EntropicVoice {
    /// A silent lane.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            coefficients: Coefficients::OFF,
            lane: LaneVoice::new(SEED),
        }
    }

    /// Plays what `setup` prepared from the next sample on: copies, and
    /// keeps the lane's state.
    pub fn apply(&mut self, setup: &Coefficients) {
        self.coefficients = *setup;
        if let Some(coefficients) = &setup.lane {
            self.lane.apply(coefficients);
        }
    }

    /// One sample, in millivolts; 0 V for a lane routed nowhere.
    #[inline]
    pub fn next_sample(&mut self) -> MilliVolts {
        match &self.coefficients.lane {
            Some(coefficients) => {
                millivolts(self.lane.next(coefficients) * self.coefficients.amplitude)
            }
            None => 0,
        }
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
