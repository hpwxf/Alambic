//! `MORTAR`'s DSP (journal/D-072): one percussion voice, a
//! kick in nine models, rendered by a [`MortarVoice`] from the
//! [`Coefficients`] its parameters decide.
//!
//! The parameters are integers, published once a tick; a hit reaches the
//! voice as a [`Hit`], whose `strike` counter moves at every trigger, as
//! `ACIDITY`'s note does (journal/D-051): the voice compares it with its own
//! when it takes new coefficients, and starts again when they differ.
//!
//! Every model starts on a zero crossing, its pitch falling from `SWEEP`
//! semitones above the note back to it, its level falling by 60 dB over
//! `DECAY`; the models differ by what they ring (a sine, its partials, a
//! resonator) and what `TONE` and `CLICK` do to it ([`Model`]). Everything a division or a logarithm decides is computed by
//! [`Coefficients::new`], which a backend runs outside its audio context
//! (journal/D-040). Per sample, at most: an `exp2` for the sweep and two
//! more for `SIMMONS`'s cutoff, three sines (`ACOUSTIC`), two `tanh` (a
//! division each: `909`, `HARD`, `RESONANT`), multiplications.
//!
//! The voice is `MORTAR`'s (journal/D-044): the applet re-exports it
//! (`oc_core::apps::mortar::dsp`) and reaches the outputs through its
//! generator. It lives here to be compiled for speed (journal/D-038).

mod voice;

pub use self::voice::MortarVoice;

use crate::approx::{exp2_outlined, log2, tanh};
use crate::{MilliHertz, MilliVolts};

/// The whole course of an amount: [`Mortar::tone`], [`Mortar::click`],
/// [`Mortar::drive`], [`Mortar::accent`].
pub const FULL: u16 = 1_000;

/// The shortest [`Mortar::decay_ms`].
pub const SHORTEST_DECAY_MS: u16 = 20;

/// The longest [`Mortar::decay_ms`]: an 808's longest boom.
pub const LONGEST_DECAY_MS: u16 = 4_000;

/// The most [`Mortar::sweep`], in semitones: four octaves.
pub const MOST_SWEEP: u8 = 48;

/// The shortest [`Mortar::bend_ms`].
pub const SHORTEST_BEND_MS: u16 = 1;

/// The longest [`Mortar::bend_ms`].
pub const LONGEST_BEND_MS: u16 = 200;

/// `TONE`'s low-pass under [`Model::Sine`], at the bottom of its course and
/// at its top, in hertz: from the body alone to the whole click.
const TONE_CUTOFF_HZ: (f32, f32) = (200.0, 10_000.0);

/// The saturation's gain into the sine under [`Model::Shaped`] at a full
/// `TONE`, one at none: from a sine to nearly a square.
const MOST_SHAPE: f32 = 6.0;

/// The modulation index under [`Model::Fm`] at a full `TONE`, in radians.
const MOST_INDEX: f32 = 3.0;

/// The modulator's pitch under [`Model::Fm`], as a ratio to the carrier's:
/// harmonic, so that the sound repeats at the note's period.
const FM_RATIO: f32 = 2.0;

/// The part of the index left once the sweep has fallen: the attack is
/// brighter than the tail.
const INDEX_FLOOR: f32 = 0.25;

/// The time constant of the click's pulse under [`Model::Sine`], in
/// seconds: the trigger's edge leaking through the tone filter.
const PULSE_S: f32 = 0.000_1;

/// The time constant of the noise burst under the other models.
const BURST_S: f32 = 0.002;

/// The time constant over which the output held at a strike fades out
/// beside the new hit: about a millisecond to −20 dB, with no step.
const TAIL_S: f32 = 0.000_5;

/// The time constant over which the hit's level follows a change of its
/// gain under way (an accent read a tick late, `LEVEL` under a CV).
const GAIN_S: f32 = 0.000_3;

/// `BASS`'s gain into its saturation at a full `TONE`: gentler than
/// `909`'s, a bass's warmth rather than a square.
const MOST_WARMTH: f32 = 4.0;

/// `ACOUSTIC`'s upper modes: a circular membrane's second and third, as
/// ratios to the first, the part of `DECAY` they ring for, and their weight
/// at a full `TONE`.
const MEMBRANE: [(f32, f32, f32); 2] = [(1.59, 0.5, 1.0), (2.14, 0.3, 0.8)];

/// `ACOUSTIC`'s low-pass, in hertz: the beater's noise softened to a thud.
const BEATER_CUTOFF_HZ: f32 = 4_000.0;

/// `HARD`'s fold at a full `TONE`, in quarter turns per unit of level: a
/// sine folded back twice either way.
const MOST_FOLD: f32 = 5.0;

/// `HARD`'s saturation after the fold: its gain, and how far off centre it
/// is (an even harmonic).
pub(crate) const LEAN_GAIN: f32 = 2.0;
pub(crate) const LEAN_BIAS: f32 = 0.15;

/// The time constant of `HARD`'s click: a pulse with noise, longer than
/// `808`'s.
const HARD_CLICK_S: f32 = 0.000_5;

/// `LAYER`'s punch: its weight against the sub, how long it rings (60 dB,
/// in seconds, never longer than `DECAY`), and its pitch above the sub, in
/// octaves, at the bottom of `TONE`'s course and at its top.
const PUNCH_WEIGHT: f32 = 0.8;
const PUNCH_DECAY_S: f32 = 0.12;
const PUNCH_OCTAVES: (f32, f32) = (1.0, 4.0);

/// `SIMMONS`'s low-pass once the sweep has fallen, as a ratio to the note:
/// two octaves above, the body whole and the noise dulled; and how many
/// octaves above it a full `TONE` opens it at the strike.
const FILTER_FLOOR: f32 = 4.0;
const MOST_FILTER_OCTAVES: f32 = 7.0;

/// The part of `SIMMONS`'s body that is noise at a full `CLICK`.
const MOST_NOISE: f32 = 0.7;

/// `RESONANT`'s pulse, in seconds: its time constant at the bottom of
/// `TONE`'s course and at its top, from a soft push to a sharp tap.
const BRIDGED_PULSE_S: (f32, f32) = (0.000_5, 0.000_05);

/// The level above which a body that may pass one is rounded rather than
/// clipped: `RESONANT` struck over its ringing, `ACOUSTIC`'s and `LAYER`'s
/// partials adding up at the attack. Below it, linear: the tail rings at
/// the full level.
pub(crate) const KNEE: f32 = 0.7;

/// What is left above [`KNEE`], and its inverse: the excess is rounded by
/// `tanh` within it.
pub(crate) const KNEE_ROOM: f32 = 1.0 - KNEE;
pub(crate) const KNEE_SCALE: f32 = 1.0 / KNEE_ROOM;

/// The level under which a hit no longer counts as sounding: `BASS` struck
/// over it starts on its own note.
pub(crate) const GLIDE_FLOOR: f32 = 0.01;

/// The drive's gain into the saturation at a full [`Mortar::drive`], and
/// its least: `tanh(g x) / tanh(g)` tends to `x` as `g` tends to zero, so
/// that the level leaves the dry one without a step (as `ACIDITY`'s).
const DRIVE_GAIN: (f32, f32) = (0.05, 8.0);

/// The highest phase step, a fraction of a turn: under half a turn, so that
/// a pitch swept past the rate's half does not alias to a low one. The
/// modulator's is held there too, on its own.
const TOP_STEP: f32 = 0.45 * TURN;

/// A turn of phase: `2^32`.
const TURN: f32 = 4_294_967_296.0;

/// How a kick is made: what `TONE` and `CLICK` do to the sine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Model {
    /// `808`: the sine, `TONE` a low-pass over the whole output, `CLICK`
    /// the trigger's pulse through it.
    #[default]
    Sine,
    /// `909`: the sine saturated by `TONE`, `CLICK` a burst of noise.
    Shaped,
    /// `FM`: the sine's phase modulated by another at twice its pitch, the
    /// index set by `TONE` and falling with the sweep, `CLICK` a burst of
    /// noise.
    Fm,
    /// `ACOUSTIC`: a membrane's first three modes, the upper two
    /// inharmonic and falling first, `TONE` their weight, `CLICK` the
    /// beater's noise, softened.
    Membrane,
    /// `HARD`: the sine folded, `TONE` the folds, then saturated off its
    /// centre; `CLICK` a pulse with noise.
    Folded,
    /// `BASS`: as `909`'s saturation, gentler, the pitch gliding from the
    /// one still sounding when struck; `CLICK` a burst of noise.
    Glide,
    /// `LAYER`: a short punch above a long sub, `TONE` the punch's pitch,
    /// one to four octaves above; `CLICK` a burst of noise.
    Layered,
    /// `SIMMONS`: the sine and noise through a low-pass that falls with the
    /// sweep, `TONE` its depth, `CLICK` the noise's part.
    Filtered,
    /// `RESONANT`: a resonator struck by a pulse, as an `808`'s bridged T;
    /// a strike adds to what still rings. `TONE` narrows the pulse, `CLICK`
    /// the pulse leaking through.
    Bridged,
}

impl Model {
    /// Every model, in the order the applet lists them.
    pub const ALL: [Self; 9] = [
        Self::Sine,
        Self::Shaped,
        Self::Fm,
        Self::Membrane,
        Self::Folded,
        Self::Glide,
        Self::Layered,
        Self::Filtered,
        Self::Bridged,
    ];
}

/// What starts a hit, as the applet decides it once a tick.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Hit {
    /// Moves (wrapping) at every trigger: the voice starts again when it
    /// differs from its own.
    pub strike: u8,
    /// Whether the hit last struck is accented.
    pub accented: bool,
}

/// What `MORTAR`'s voice plays, as the applet decides it once a tick:
/// integers, so that a change is seen by comparison and the parameters hash.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Mortar {
    /// The model.
    pub model: Model,
    /// The pitch the hit settles on.
    pub frequency: MilliHertz,
    /// How long the level takes to fall by 60 dB, in milliseconds.
    pub decay_ms: u16,
    /// How far above [`Self::frequency`] the hit starts, in semitones.
    pub sweep: u8,
    /// The time constant of the pitch's fall, in milliseconds.
    pub bend_ms: u16,
    /// The model's colour, in thousandths of [`FULL`].
    pub tone: u16,
    /// The transient's level, in thousandths.
    pub click: u16,
    /// The output's saturation, in thousandths.
    pub drive: u16,
    /// How much an unaccented hit is lowered, and an accented one's click
    /// raised, in thousandths.
    pub accent: u16,
    /// The peak level, in millivolts.
    pub amplitude: MilliVolts,
    /// The hit under way.
    pub hit: Hit,
}

impl Mortar {
    /// Nothing played: no level, no hit.
    pub const OFF: Self = Self {
        model: Model::Sine,
        frequency: 49_000,
        decay_ms: 500,
        sweep: 0,
        bend_ms: 20,
        tone: 0,
        click: 0,
        drive: 0,
        accent: 0,
        amplitude: 0,
        hit: Hit {
            strike: 0,
            accented: false,
        },
    };
}

/// One partial above the body's fundamental: its pitch, its weight, how
/// much of its level it keeps each sample.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Partial {
    /// Its pitch, as a ratio to the fundamental's.
    pub(crate) ratio: f32,
    /// Its weight against the fundamental's one.
    pub(crate) weight: f32,
    /// What its level keeps of itself each sample.
    pub(crate) fall: f32,
}

impl Partial {
    /// No partial: no weight.
    const NONE: Self = Self {
        ratio: 1.0,
        weight: 0.0,
        fall: 0.0,
    };
}

/// What the voice needs, prepared from a [`Mortar`] once per change.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Coefficients {
    /// The model.
    pub(crate) model: Model,
    /// The note's phase step, in turns of `2^32`, as a float to be swept.
    pub(crate) step: f32,
    /// The sweep, in octaves.
    pub(crate) sweep_octaves: f32,
    /// The note, in octaves: `log2` of [`Self::step`], where a
    /// [`Model::Glide`] struck next glides from.
    pub(crate) octave: f32,
    /// What the sweep keeps of itself each sample.
    pub(crate) bend_fall: f32,
    /// What the level keeps of itself each sample.
    pub(crate) level_fall: f32,
    /// What the click keeps of itself each sample.
    pub(crate) click_fall: f32,
    /// What the old output keeps of itself each sample, after a strike.
    pub(crate) tail_fall: f32,
    /// [`Model::Sine`]'s low-pass: the part of the way to its input it goes
    /// each sample.
    pub(crate) lowpass: f32,
    /// [`Model::Shaped`]'s gain into the saturation.
    pub(crate) shape_gain: f32,
    /// The inverse of the saturation at one, so that the peak stays one.
    pub(crate) shape_norm: f32,
    /// [`Model::Fm`]'s index, in turns of `2^32` per unit of modulator.
    pub(crate) index: f32,
    /// The upper partials of [`Model::Membrane`] (two) and
    /// [`Model::Layered`] (one, its punch); none elsewhere.
    pub(crate) partials: [Partial; 2],
    /// `tanh` of [`Model::Folded`]'s lean at zero: taken away, so that
    /// silence stays at zero.
    pub(crate) lean_offset: f32,
    /// [`Model::Filtered`]'s cutoff: `-2π log2(e)` times its floor, in
    /// hertz, over the rate, and how many octaves above it the sweep opens
    /// it.
    pub(crate) filter_floor: f32,
    pub(crate) filter_octaves: f32,
    /// The part of [`Model::Filtered`]'s body that is noise.
    pub(crate) noise: f32,
    /// What [`Model::Bridged`]'s pulse puts into the resonator each sample,
    /// so that a hit on the note rings at one.
    pub(crate) excite: f32,
    /// The click's level for the hit under way, accent included.
    pub(crate) click: f32,
    /// The drive's gain into its saturation.
    pub(crate) drive_gain: f32,
    /// The inverse of the drive's saturation at one, so that a full wave's
    /// peak stays one.
    pub(crate) drive_norm: f32,
    /// The hit's level, accent included, as a fraction of the peak.
    pub(crate) gain: f32,
    /// The part of the way to [`Self::gain`] the voice's level goes each
    /// sample.
    pub(crate) gain_glide: f32,
    /// The peak, in millivolts.
    pub(crate) amplitude: f32,
    /// The hit under way.
    pub(crate) hit: Hit,
}

impl Coefficients {
    /// Nothing played: what a new voice holds.
    pub const OFF: Self = Self {
        model: Model::Sine,
        step: 0.0,
        sweep_octaves: 0.0,
        octave: 0.0,
        bend_fall: 0.0,
        level_fall: 0.0,
        click_fall: 0.0,
        tail_fall: 0.0,
        lowpass: 1.0,
        shape_gain: 1.0,
        shape_norm: 1.0,
        index: 0.0,
        partials: [Partial::NONE; 2],
        lean_offset: 0.0,
        filter_floor: 0.0,
        filter_octaves: 0.0,
        noise: 0.0,
        excite: 0.0,
        click: 0.0,
        drive_gain: 1.0,
        drive_norm: 1.0,
        gain: 0.0,
        gain_glide: 1.0,
        amplitude: 0.0,
        hit: Hit {
            strike: 0,
            accented: false,
        },
    };

    /// Prepares `params` for a voice running at `rate_hz`.
    #[must_use]
    pub fn new(params: &Mortar, rate_hz: u32) -> Self {
        #[expect(clippy::cast_precision_loss, reason = "a rate in hertz, below `2^24`")]
        let rate = rate_hz.max(1) as f32;
        #[expect(
            clippy::cast_precision_loss,
            reason = "a pitch in millihertz: 24 bits of it are plenty"
        )]
        let hertz = params.frequency as f32 / 1_000.0;
        let amount = |value: u16| f32::from(value.min(FULL)) / f32::from(FULL);
        let seconds = |millis: u16, least: u16| f32::from(millis.max(least)) / 1_000.0;
        let fall = |tau: f32| fall(tau, rate);
        let (tone, click, drive, accent) = (
            amount(params.tone),
            amount(params.click),
            amount(params.drive),
            amount(params.accent),
        );
        let decay = seconds(params.decay_ms, SHORTEST_DECAY_MS);
        let (low, high) = TONE_CUTOFF_HZ;
        let (shape_gain, shape_norm) = shaping(params.model, tone);
        let partials = partials(params.model, tone, decay, rate);
        let (bridged_pulse, excite) = pulse(tone, hertz, rate);
        let (least, most) = DRIVE_GAIN;
        let drive_gain = least + (most - least) * drive;
        let accented = params.hit.accented;
        Self {
            model: params.model,
            step: hertz / rate * TURN,
            octave: log2((hertz / rate * TURN).max(1.0)),
            sweep_octaves: f32::from(params.sweep.min(MOST_SWEEP)) / 12.0,
            bend_fall: fall(seconds(params.bend_ms, SHORTEST_BEND_MS)),
            level_fall: ring(decay, rate),
            click_fall: fall(match params.model {
                Model::Sine => PULSE_S,
                Model::Folded => HARD_CLICK_S,
                Model::Bridged => bridged_pulse,
                _ => BURST_S,
            }),
            tail_fall: fall(TAIL_S),
            lowpass: match params.model {
                Model::Sine => lowpass(low * exp2_outlined(tone * log2(high / low)), rate),
                Model::Membrane => lowpass(BEATER_CUTOFF_HZ, rate),
                _ => 1.0,
            },
            shape_gain,
            shape_norm,
            index: MOST_INDEX * tone * TURN / core::f32::consts::TAU,
            partials,
            lean_offset: tanh(LEAN_GAIN * LEAN_BIAS),
            filter_floor: -core::f32::consts::TAU
                * core::f32::consts::LOG2_E
                * FILTER_FLOOR
                * hertz
                / rate,
            filter_octaves: MOST_FILTER_OCTAVES * tone,
            noise: MOST_NOISE * click,
            excite,
            // `SIMMONS`'s click is in its body.
            click: match (params.model, accented) {
                (Model::Filtered, _) => 0.0,
                (_, true) => click * (1.0 + accent),
                (_, false) => click,
            },
            drive_gain,
            drive_norm: 1.0 / tanh(drive_gain),
            gain: if accented { 1.0 } else { 1.0 - 0.5 * accent },
            gain_glide: 1.0 - fall(GAIN_S),
            #[expect(clippy::cast_precision_loss, reason = "a few volts in millivolts")]
            amplitude: params.amplitude as f32,
            hit: params.hit,
        }
    }
}

/// What a level keeps of itself each sample to fall as `exp(-t / tau)`,
/// through `exp2_outlined`.
fn fall(tau: f32, rate: f32) -> f32 {
    exp2_outlined(-core::f32::consts::LOG2_E / (tau * rate))
}

/// What a level keeps of itself each sample to fall by 60 dB, `log2(1000)`
/// octaves, over `seconds`.
fn ring(seconds: f32, rate: f32) -> f32 {
    exp2_outlined(-log2(1_000.0) / (seconds * rate))
}

/// A one-pole low-pass at `cutoff` hertz: the part of the way to its input
/// it goes each sample.
fn lowpass(cutoff: f32, rate: f32) -> f32 {
    1.0 - exp2_outlined(-core::f32::consts::TAU * core::f32::consts::LOG2_E * cutoff / rate)
}

/// The shaping's gain and what normalises it, for `model` at `tone`.
fn shaping(model: Model, tone: f32) -> (f32, f32) {
    match model {
        Model::Glide => {
            let gain = 1.0 + (MOST_WARMTH - 1.0) * tone;
            (gain, 1.0 / tanh(gain))
        }
        Model::Folded => {
            // The lean's farthest either way, at a full fold's ±1.
            let offset = tanh(LEAN_GAIN * LEAN_BIAS);
            let up = tanh(LEAN_GAIN * (1.0 + LEAN_BIAS)) - offset;
            let down = tanh(LEAN_GAIN * (1.0 - LEAN_BIAS)) + offset;
            (1.0 + (MOST_FOLD - 1.0) * tone, 1.0 / up.max(down))
        }
        _ => {
            let gain = 1.0 + (MOST_SHAPE - 1.0) * tone;
            (gain, 1.0 / tanh(gain))
        }
    }
}

/// The upper partials of `model` at `tone`, under a `decay` in seconds.
fn partials(model: Model, tone: f32, decay: f32, rate: f32) -> [Partial; 2] {
    match model {
        Model::Membrane => MEMBRANE.map(|(ratio, part, weight)| Partial {
            ratio,
            weight: weight * tone,
            fall: ring(decay * part, rate),
        }),
        Model::Layered => {
            let (low, high) = PUNCH_OCTAVES;
            [
                Partial {
                    ratio: exp2_outlined(low + (high - low) * tone),
                    weight: PUNCH_WEIGHT,
                    fall: ring(decay.min(PUNCH_DECAY_S), rate),
                },
                Partial::NONE,
            ]
        }
        _ => [Partial::NONE; 2],
    }
}

/// [`Model::Bridged`]'s pulse at `tone`: its time constant, and what it
/// pushes into the resonator each sample. The pulse's sum is one; on a
/// note of `hertz`, a pulse of time constant `tau` is lowered by
/// `1 / sqrt(1 + (ω tau)²)`, given back here.
fn pulse(tone: f32, hertz: f32, rate: f32) -> (f32, f32) {
    let (soft, sharp) = BRIDGED_PULSE_S;
    let tau = soft + (sharp - soft) * tone;
    let omega_tau = core::f32::consts::TAU * hertz.min(0.45 * rate) * tau;
    (
        tau,
        (1.0 - fall(tau, rate)) * exp2_outlined(0.5 * log2(1.0 + omega_tau * omega_tau)),
    )
}

#[cfg(test)]
mod tests;
