//! `ENTROPIC`'s lanes at the audio rate (journal/D-061): each its source and
//! its filter, from the [`Coefficients`] the voice copies.

use super::filter::FilterState;
use super::source::Source;
use super::{Coefficients, LANES, LaneCoefficients};
use crate::MilliVolts;
use crate::blep::millivolts;

/// The seed of each lane's random state: apart, so that the lanes never
/// play the same noise.
const SEEDS: [u32; LANES] = [0x1234_5678, 0x9E37_79B9, 0x2545_F491, 0x6A09_E667];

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

/// Every lane, and the coefficients copied from the last [`Coefficients`].
#[derive(Debug, Clone)]
pub struct EntropicVoice {
    coefficients: Coefficients,
    lanes: [LaneVoice; LANES],
}

impl EntropicVoice {
    /// Silent lanes.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            coefficients: Coefficients::OFF,
            lanes: [
                LaneVoice::new(SEEDS[0]),
                LaneVoice::new(SEEDS[1]),
                LaneVoice::new(SEEDS[2]),
                LaneVoice::new(SEEDS[3]),
            ],
        }
    }

    /// Plays what `setup` prepared from the next sample on: copies, and
    /// keeps every lane's state.
    pub fn apply(&mut self, setup: &Coefficients) {
        self.coefficients = *setup;
        for (lane, coefficients) in self.lanes.iter_mut().zip(&setup.lanes) {
            if let Some(coefficients) = coefficients {
                lane.apply(coefficients);
            }
        }
    }

    /// One sample of every lane, in millivolts, 0 V for a lane routed
    /// nowhere.
    #[inline]
    pub fn next_frame(&mut self) -> [MilliVolts; LANES] {
        let amplitude = self.coefficients.amplitude;
        let mut frame = [0; LANES];
        for ((out, lane), coefficients) in frame
            .iter_mut()
            .zip(&mut self.lanes)
            .zip(&self.coefficients.lanes)
        {
            if let Some(coefficients) = coefficients {
                *out = millivolts(lane.next(coefficients) * amplitude);
            }
        }
        frame
    }

    /// Lane `index`: what a test follows.
    #[must_use]
    pub fn lane(&self, index: usize) -> Option<&LaneVoice> {
        self.lanes.get(index)
    }
}

impl Default for EntropicVoice {
    fn default() -> Self {
        Self::new()
    }
}
