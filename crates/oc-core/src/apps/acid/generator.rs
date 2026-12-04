//! `ACIDIY`'s voice as a generator (journal/D-044, D-051): what the applet
//! publishes, what the loop prepares from it, what the audio context runs.
//! Lane 0 carries the sound, lane 1 the filter envelope; the others rest at
//! 0 V.

use super::dsp::{Acid, AcidVoice, Coefficients};
use crate::audio::Generator;
use crate::platform::{CV_CHANNELS, MilliVolts};

/// The acid generator: one voice, its sound and its envelope on two lanes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AcidGenerator;

impl Generator for AcidGenerator {
    type Params = Acid;
    type Setup = Coefficients;
    type State = AcidVoice;

    const REST: Acid = Acid::OFF;
    const REST_SETUP: Coefficients = Coefficients::OFF;

    fn setup(params: &Acid, rate_hz: u32) -> Coefficients {
        Coefficients::new(params, rate_hz)
    }

    fn start() -> AcidVoice {
        AcidVoice::new()
    }

    fn apply(state: &mut AcidVoice, setup: &Coefficients) {
        state.apply(setup);
    }

    #[inline]
    fn next(state: &mut AcidVoice) -> [MilliVolts; CV_CHANNELS] {
        let frame = state.next_frame();
        [frame.out, frame.env, 0, 0]
    }
}
