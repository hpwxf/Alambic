//! `ENTROPIC`'s lanes as a generator (journal/D-044, D-061): what the applet
//! publishes, what the loop prepares from it, what the audio context runs.
//! Lane 0 carries the generator, lane 1 the grit, lane 2 the coloured
//! noise; lane 3 rests at 0 V.

use super::dsp::{Coefficients, Entropic, EntropicVoice};
use crate::audio::Generator;
use crate::platform::{CV_CHANNELS, MilliVolts};

/// The entropic generator: three noises, one a lane.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EntropicGenerator;

impl Generator for EntropicGenerator {
    type Params = Entropic;
    type Setup = Coefficients;
    type State = EntropicVoice;

    const REST: Entropic = Entropic::OFF;
    const REST_SETUP: Coefficients = Coefficients::OFF;

    fn setup(params: &Entropic, rate_hz: u32) -> Coefficients {
        Coefficients::new(params, rate_hz)
    }

    const START: EntropicVoice = EntropicVoice::new();

    fn apply(state: &mut EntropicVoice, setup: &Coefficients) {
        state.apply(setup);
    }

    #[inline]
    fn next(state: &mut EntropicVoice) -> [MilliVolts; CV_CHANNELS] {
        let [noise, grit, colour] = state.next_frame();
        [noise, grit, colour, 0]
    }
}
