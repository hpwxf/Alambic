//! `ACIDITY`'s voice as a generator (journal/D-044, D-051): what the applet
//! publishes, what the loop prepares from it, what the audio context runs.
//! Lane 0 carries the sound, lane 1 the filter envelope; the others rest at
//! 0 V.

use super::dsp::{Acidity, AcidityVoice, Coefficients};
use crate::audio::Generator;
use crate::platform::{CV_CHANNELS, MilliVolts};

/// The acidity generator: one voice, its sound and its envelope on two lanes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AcidityGenerator;

impl Generator for AcidityGenerator {
    type Params = Acidity;
    type Setup = Coefficients;
    type State = AcidityVoice;

    const REST: Acidity = Acidity::OFF;
    const REST_SETUP: Coefficients = Coefficients::OFF;

    fn setup(params: &Acidity, rate_hz: u32) -> Coefficients {
        Coefficients::new(params, rate_hz)
    }

    fn start() -> AcidityVoice {
        AcidityVoice::new()
    }

    fn apply(state: &mut AcidityVoice, setup: &Coefficients) {
        state.apply(setup);
    }

    #[inline]
    fn next(state: &mut AcidityVoice) -> [MilliVolts; CV_CHANNELS] {
        let frame = state.next_frame();
        [frame.out, frame.env, 0, 0]
    }
}
