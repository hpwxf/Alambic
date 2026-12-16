//! `MORTAR`'s voice as a generator (journal/D-044, D-new-mortar-applet):
//! what the applet publishes, what the loop prepares from it, what the
//! audio context runs. Lane 0 carries the hit; the others rest at 0 V.

use super::dsp::{Coefficients, Mortar, MortarVoice};
use crate::audio::Generator;
use crate::platform::{CV_CHANNELS, MilliVolts};

/// The mortar generator: one percussion voice on the first lane.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MortarGenerator;

impl Generator for MortarGenerator {
    type Params = Mortar;
    type Setup = Coefficients;
    type State = MortarVoice;

    const REST: Mortar = Mortar::OFF;
    const REST_SETUP: Coefficients = Coefficients::OFF;

    fn setup(params: &Mortar, rate_hz: u32) -> Coefficients {
        Coefficients::new(params, rate_hz)
    }

    const START: MortarVoice = MortarVoice::new();

    fn apply(state: &mut MortarVoice, setup: &Coefficients) {
        state.apply(setup);
    }

    #[inline]
    fn next(state: &mut MortarVoice) -> [MilliVolts; CV_CHANNELS] {
        [state.next_sample(), 0, 0, 0]
    }
}
