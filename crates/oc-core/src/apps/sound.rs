//! What this image's applets can sound like (journal/D-044): the
//! generators it composes, the one [`Sound`] the voice runs, and the
//! [`Params`] an applet publishes. What a backend plays them with is
//! [`crate::playback`].
//!
//! The list sits beside [`AppHost`](super::AppHost), where the image picks its
//! applets: `audio` holds the mechanism and names none of them. Each kind of
//! sound is one variant; the voice dispatches on it once a sample, statically,
//! and a [`Setup`](crate::playback::Setup) stays a value of fixed size the audio interrupt copies
//! (journal/D-040): the largest of the generators' setups, not their sum.
//!
//! Written by hand while the list is five long; a macro would write the
//! same three enums once it grows further.

use crate::apps::acidity::dsp::{Acidity, AcidityVoice, Coefficients as AciditySetup};
use crate::apps::acidity::generator::AcidityGenerator;
use crate::apps::entropic::dsp::{Coefficients as EntropicSetup, Entropic, EntropicVoice};
use crate::apps::entropic::generator::EntropicGenerator;
use crate::apps::mortar::dsp::{Coefficients as MortarSetup, Mortar, MortarVoice};
use crate::apps::mortar::generator::MortarGenerator;
use crate::apps::supersaw::generator::{
    SupersawGenerator, SupersawParams, SupersawSetup, SupersawState,
};
use crate::audio::basic::{Basic, BasicParams, BasicSetup, BasicState, Channel};
use crate::audio::{self, Generator, Route};
use crate::platform::{CV_CHANNELS, MilliVolts};

/// What the outputs carry, as the running applet publishes it.
pub type Params = audio::Params<Sound>;

/// Every kind of sound this image's applets make.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sound;

/// The parameters of one kind of sound.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SoundParams {
    /// Levels and tones, output by output: the CV applets, `TONE`.
    Basic(BasicParams),
    /// `SUPERSAW`'s bank.
    Supersaw(SupersawParams),
    /// `ACIDITY`'s voice.
    Acidity(Acidity),
    /// `ENTROPIC`'s noises.
    Entropic(Entropic),
    /// `MORTAR`'s voice.
    Mortar(Mortar),
}

/// The setup of one kind of sound.
// No heap to box the bank into, and the size of the largest kind is the
// point (journal/D-044): what the interrupt copies, or keeps, is the
// largest one, where the voice of D-033 held them all.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SoundSetup {
    /// See [`SoundParams::Basic`].
    Basic(BasicSetup),
    /// See [`SoundParams::Supersaw`].
    Supersaw(SupersawSetup),
    /// See [`SoundParams::Acidity`].
    Acidity(AciditySetup),
    /// See [`SoundParams::Entropic`].
    Entropic(EntropicSetup),
    /// See [`SoundParams::Mortar`].
    Mortar(MortarSetup),
}

/// The running state of one kind of sound.
// No heap to box the bank into, and the size of the largest kind is the
// point (journal/D-044): what the interrupt copies, or keeps, is the
// largest one, where the voice of D-033 held them all.
#[derive(Debug, Clone)]
pub enum SoundState {
    /// See [`SoundParams::Basic`].
    Basic(BasicState),
    /// See [`SoundParams::Supersaw`].
    Supersaw(SupersawState),
    /// See [`SoundParams::Acidity`].
    Acidity(AcidityVoice),
    /// See [`SoundParams::Entropic`].
    Entropic(EntropicVoice),
    /// See [`SoundParams::Mortar`].
    Mortar(MortarVoice),
}

impl Generator for Sound {
    type Params = SoundParams;
    type Setup = SoundSetup;
    type State = SoundState;

    const REST: SoundParams = SoundParams::Basic(Basic::REST);
    const REST_SETUP: SoundSetup = SoundSetup::Basic(Basic::REST_SETUP);

    fn setup(params: &SoundParams, rate_hz: u32) -> SoundSetup {
        match params {
            SoundParams::Basic(params) => SoundSetup::Basic(Basic::setup(params, rate_hz)),
            SoundParams::Supersaw(params) => {
                SoundSetup::Supersaw(SupersawGenerator::setup(params, rate_hz))
            }
            SoundParams::Acidity(params) => {
                SoundSetup::Acidity(AcidityGenerator::setup(params, rate_hz))
            }
            SoundParams::Entropic(params) => {
                SoundSetup::Entropic(EntropicGenerator::setup(params, rate_hz))
            }
            SoundParams::Mortar(params) => {
                SoundSetup::Mortar(MortarGenerator::setup(params, rate_hz))
            }
        }
    }

    const START: SoundState = SoundState::Basic(Basic::START);

    /// Applies `setup`; a setup of another kind than the state starts that
    /// kind afresh (a tone after the supersaw does not resume the bank).
    ///
    /// The fresh state is a constant stored straight into `state`, then
    /// set up through a re-borrow: a `fresh` local per arm would put one
    /// temporary of every kind on the audio interrupt's stack, side by side
    /// (issue #38). The constant is the whole `SoundState`, tag included:
    /// `SoundState::Kind(const { .. })` is assembled on the stack first
    /// (constant, then tag, then a copy with the padding between them), a
    /// whole-enum constant is copied straight from `.rodata`. `if let`
    /// rather than a panic for the arm that cannot miss: no panic path in
    /// the interrupt.
    fn apply(state: &mut SoundState, setup: &SoundSetup) {
        match (&mut *state, setup) {
            (SoundState::Basic(state), SoundSetup::Basic(setup)) => Basic::apply(state, setup),
            (SoundState::Supersaw(state), SoundSetup::Supersaw(setup)) => {
                SupersawGenerator::apply(state, setup);
            }
            (SoundState::Acidity(state), SoundSetup::Acidity(setup)) => {
                AcidityGenerator::apply(state, setup);
            }
            (SoundState::Entropic(state), SoundSetup::Entropic(setup)) => {
                EntropicGenerator::apply(state, setup);
            }
            (SoundState::Mortar(state), SoundSetup::Mortar(setup)) => {
                MortarGenerator::apply(state, setup);
            }
            (_, SoundSetup::Basic(setup)) => {
                *state = const { SoundState::Basic(Basic::START) };
                if let SoundState::Basic(fresh) = state {
                    Basic::apply(fresh, setup);
                }
            }
            (_, SoundSetup::Supersaw(setup)) => {
                *state = const { SoundState::Supersaw(SupersawGenerator::START) };
                if let SoundState::Supersaw(fresh) = state {
                    SupersawGenerator::apply(fresh, setup);
                }
            }
            (_, SoundSetup::Acidity(setup)) => {
                *state = const { SoundState::Acidity(AcidityGenerator::START) };
                if let SoundState::Acidity(fresh) = state {
                    AcidityGenerator::apply(fresh, setup);
                }
            }
            (_, SoundSetup::Entropic(setup)) => {
                *state = const { SoundState::Entropic(EntropicGenerator::START) };
                if let SoundState::Entropic(fresh) = state {
                    EntropicGenerator::apply(fresh, setup);
                }
            }
            (_, SoundSetup::Mortar(setup)) => {
                *state = const { SoundState::Mortar(MortarGenerator::START) };
                if let SoundState::Mortar(fresh) = state {
                    MortarGenerator::apply(fresh, setup);
                }
            }
        }
    }

    #[inline]
    fn next(state: &mut SoundState) -> [MilliVolts; CV_CHANNELS] {
        match state {
            SoundState::Basic(state) => Basic::next(state),
            SoundState::Supersaw(state) => SupersawGenerator::next(state),
            SoundState::Acidity(state) => AcidityGenerator::next(state),
            SoundState::Entropic(state) => EntropicGenerator::next(state),
            SoundState::Mortar(state) => MortarGenerator::next(state),
        }
    }
}

impl Params {
    /// Each output held at its level, through the levels-and-tones
    /// generator: what a CV applet publishes.
    #[must_use]
    pub const fn levels(levels: [MilliVolts; CV_CHANNELS]) -> Self {
        Self::new(SoundParams::Basic(BasicParams::levels(levels)))
    }

    /// The levels and tones `sound` sets.
    #[must_use]
    pub const fn basic(sound: BasicParams) -> Self {
        Self::new(SoundParams::Basic(sound))
    }

    /// `SUPERSAW`'s bank, as `sound` sets it.
    #[must_use]
    pub const fn supersaw(sound: SupersawParams) -> Self {
        Self::new(SoundParams::Supersaw(sound))
    }

    /// `ACIDITY`'s voice, as `sound` sets it.
    #[must_use]
    pub const fn acidity(sound: Acidity) -> Self {
        Self::new(SoundParams::Acidity(sound))
    }

    /// `ENTROPIC`'s noises, as `sound` sets them.
    #[must_use]
    pub const fn entropic(sound: Entropic) -> Self {
        Self::new(SoundParams::Entropic(sound))
    }

    /// `MORTAR`'s voice, as `sound` sets it.
    #[must_use]
    pub const fn mortar(sound: Mortar) -> Self {
        Self::new(SoundParams::Mortar(sound))
    }

    /// The level `lane` holds through the tick, for a port that carries a
    /// level another instance may read (journal/D-048): a basic lane's
    /// level, `ENTROPIC`'s `RAND`; `None` for a lane rendered at the
    /// audio rate, whose level, if it is one, the applet gives
    /// ([`App::level`](super::App::level)).
    #[must_use]
    pub const fn held_level(&self, lane: usize) -> Option<MilliVolts> {
        match &self.sound {
            SoundParams::Basic(sound) if lane < CV_CHANNELS => match sound.channels[lane] {
                Channel::Level(level) => Some(level),
                Channel::Tone(_) => None,
            },
            SoundParams::Entropic(sound) if lane == 1 => Some(sound.random),
            _ => None,
        }
    }

    /// The same along `route`, where a level whose lane reaches no jack is
    /// 0 V: nobody hears it, and a change of it must not prepare the sound
    /// again (journal/D-040). A lane that sounds is left as it is: its phase
    /// goes on.
    #[must_use]
    pub fn heard_along(mut self, route: &Route) -> Self {
        match &mut self.sound {
            SoundParams::Basic(sound) => {
                for (lane, channel) in sound.channels.iter_mut().enumerate() {
                    if matches!(channel, Channel::Level(_)) && route.output(lane).is_none() {
                        *channel = Channel::Level(0);
                    }
                }
            }
            SoundParams::Entropic(sound) if route.output(1).is_none() => sound.random = 0,
            SoundParams::Supersaw(_)
            | SoundParams::Acidity(_)
            | SoundParams::Entropic(_)
            | SoundParams::Mortar(_) => {}
        }
        self
    }

    /// The levels and tones it plays, if that is its kind.
    #[must_use]
    pub const fn as_basic(&self) -> Option<&BasicParams> {
        match &self.sound {
            SoundParams::Basic(sound) => Some(sound),
            SoundParams::Supersaw(_)
            | SoundParams::Acidity(_)
            | SoundParams::Entropic(_)
            | SoundParams::Mortar(_) => None,
        }
    }

    /// The supersaw it plays, if that is its kind.
    #[must_use]
    pub const fn as_supersaw(&self) -> Option<&SupersawParams> {
        match &self.sound {
            SoundParams::Supersaw(sound) => Some(sound),
            SoundParams::Basic(_)
            | SoundParams::Acidity(_)
            | SoundParams::Entropic(_)
            | SoundParams::Mortar(_) => None,
        }
    }

    /// `ACIDITY`'s voice it plays, if that is its kind.
    #[must_use]
    pub const fn as_acidity(&self) -> Option<&Acidity> {
        match &self.sound {
            SoundParams::Acidity(sound) => Some(sound),
            SoundParams::Basic(_)
            | SoundParams::Supersaw(_)
            | SoundParams::Entropic(_)
            | SoundParams::Mortar(_) => None,
        }
    }

    /// `MORTAR`'s voice it plays, if that is its kind.
    #[must_use]
    pub const fn as_mortar(&self) -> Option<&Mortar> {
        match &self.sound {
            SoundParams::Mortar(sound) => Some(sound),
            SoundParams::Basic(_)
            | SoundParams::Supersaw(_)
            | SoundParams::Acidity(_)
            | SoundParams::Entropic(_) => None,
        }
    }

    /// `ENTROPIC`'s noises it plays, if that is its kind.
    #[must_use]
    pub const fn as_entropic(&self) -> Option<&Entropic> {
        match &self.sound {
            SoundParams::Entropic(sound) => Some(sound),
            SoundParams::Basic(_)
            | SoundParams::Supersaw(_)
            | SoundParams::Acidity(_)
            | SoundParams::Mortar(_) => None,
        }
    }
}

impl From<[MilliVolts; CV_CHANNELS]> for Params {
    fn from(levels: [MilliVolts; CV_CHANNELS]) -> Self {
        Self::levels(levels)
    }
}

impl SoundState {
    /// The supersaw it runs, if that is its kind: what an analysis
    /// needs of its steps and phases.
    #[must_use]
    pub const fn supersaw(&self) -> Option<&SupersawState> {
        match self {
            SoundState::Supersaw(state) => Some(state),
            SoundState::Basic(_)
            | SoundState::Acidity(_)
            | SoundState::Entropic(_)
            | SoundState::Mortar(_) => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Channel, Params};
    use crate::apps::supersaw::dsp::Part;
    use crate::apps::supersaw::generator::SupersawParams;
    use crate::audio::Route;
    use crate::audio::basic::{BasicParams, Tone};
    use crate::audio::wave::Waveform;
    use crate::platform::CvChannel;
    use crate::playback::Voice;

    #[test]
    fn a_tone_no_jack_gets_is_kept_and_a_level_is_not() {
        let tone = Channel::Tone(Tone {
            wave: Waveform::Sine,
            frequency: 440_000,
            amplitude: 5_000,
        });
        let params = Params::basic(BasicParams {
            channels: [tone, Channel::Level(1_000), tone, Channel::Level(2_000)],
        });
        let mut route = Route::OFF;
        route.set(2, Some(CvChannel::One));
        route.set(3, Some(CvChannel::Two));
        let heard = params.heard_along(&route);
        assert_eq!(
            heard.as_basic().map(|basic| basic.channels),
            Some([tone, Channel::Level(0), tone, Channel::Level(2_000)]),
            "a tone's phase goes on while no jack gets it"
        );
    }

    #[test]
    fn a_change_of_kind_starts_the_new_kind_afresh() {
        let mut sound = SupersawParams::OFF;
        sound.saw.amplitude = 1_000;
        sound.saw.frequency = 110_000;
        sound.parts[0] = Some(Part::Mono);
        let mut voice = Voice::new(47_619);
        voice.set_params(&Params::supersaw(sound));
        let first: [_; 64] = core::array::from_fn(|_| voice.next_sample());
        voice.set_params(&Params::levels([5; 4]));
        assert_eq!(voice.next_sample(), [5; 4]);
        voice.set_params(&Params::supersaw(sound));
        let again: [_; 64] = core::array::from_fn(|_| voice.next_sample());
        assert_eq!(first, again, "the bank starts again from its first phases");
    }

    #[test]
    fn acidity_plays_its_sound_and_envelope_on_the_first_two_lanes() {
        use crate::apps::acidity::dsp::{Acidity, Note};
        let mut sound = Acidity::OFF;
        sound.frequency = 110_000;
        sound.cutoff = 800;
        sound.amplitude = 1_000;
        sound.note = Note {
            strike: 1,
            gate: true,
            glide: false,
            accented: false,
        };
        let mut voice = Voice::new(47_619);
        voice.set_params(&Params::acidity(sound));
        let samples: [_; 480] = core::array::from_fn(|_| voice.next_sample());
        assert!(samples.iter().any(|lanes| lanes[0] != 0), "a sound");
        assert!(samples.iter().any(|lanes| lanes[1] > 3_000), "an envelope");
        assert!(samples.iter().all(|lanes| lanes[2] == 0 && lanes[3] == 0));
        assert!(Params::acidity(sound).as_acidity().is_some());
        assert!(Params::acidity(sound).as_supersaw().is_none());
    }

    #[test]
    fn entropic_plays_its_noise_then_its_random_level() {
        use crate::apps::entropic::dsp::{COURSE, Entropic, Lane, Mode, Program};
        let lane = Lane {
            program: Program::Color,
            // Not held, white.
            frequency: COURSE,
            shape: 500,
            extra: 0,
            mode: Mode::Off,
            cutoff: COURSE,
            resonance: 0,
            crush: 0,
            looping: 0,
        };
        let sound = Entropic {
            lane: Some(lane),
            amplitude: 1_000,
            random: 2_345,
            ..Entropic::OFF
        };
        let mut voice = Voice::new(47_619);
        voice.set_params(&Params::entropic(sound));
        let samples: [_; 256] = core::array::from_fn(|_| voice.next_sample());
        assert!(samples.iter().any(|lanes| lanes[0] != 0));
        assert!(samples.iter().all(|lanes| lanes[1..] == [2_345, 0, 0]));
        assert_eq!(Params::entropic(sound).held_level(1), Some(2_345));
        assert_eq!(Params::entropic(sound).held_level(0), None, "audio");
        assert!(Params::entropic(sound).as_entropic().is_some());
        assert!(Params::entropic(sound).as_acidity().is_none());
    }

    #[test]
    fn levels_are_the_basic_kind() {
        let params = Params::from([1, 2, 3, 4]);
        assert_eq!(
            params.as_basic().map(|basic| basic.channels[3]),
            Some(Channel::Level(4))
        );
        assert_eq!(params, Params::basic(BasicParams::levels([1, 2, 3, 4])));
        assert!(params.as_supersaw().is_none());
    }

    #[test]
    fn mortar_plays_its_hit() {
        use crate::apps::mortar::dsp::{Hit, Mortar};
        let mut sound = Mortar {
            amplitude: 2_000,
            ..Mortar::OFF
        };
        let mut voice = Voice::new(47_619);
        voice.set_params(&Params::mortar(sound));
        assert!(
            (0..256).all(|_| voice.next_sample() == [0; 4]),
            "no hit yet"
        );
        sound.hit = Hit {
            strike: 1,
            accented: true,
        };
        voice.set_params(&Params::mortar(sound));
        let samples: [_; 512] = core::array::from_fn(|_| voice.next_sample());
        assert!(
            samples.iter().any(|lanes| lanes[0] > 1_000),
            "a hit on lane 0"
        );
        assert!(
            samples.iter().all(|lanes| lanes[1..] == [0; 3]),
            "the others rest"
        );
        assert!(Params::mortar(sound).as_mortar().is_some());
        assert_eq!(Params::mortar(sound).held_level(0), None, "audio");
    }
}
