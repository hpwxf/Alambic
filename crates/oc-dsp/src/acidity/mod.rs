//! `ACIDITY`'s DSP (journal/D-051): one voice in the manner of the TB-303, a
//! band-limited sawtooth blended into a pulse, a resonant diode ladder, an
//! envelope on its cutoff, a VCA, an accent and a slide, rendered by an
//! [`AcidityVoice`] from the [`Coefficients`] its parameters decide.
//!
//! The parameters are integers, published once a tick; a note reaches the
//! voice as a [`Note`], whose `strike` counter moves at every note struck:
//! the voice compares it with its own when it takes new coefficients, and
//! starts its envelopes again when they differ. A front thus travels through
//! parameters published once a tick, without a queue of events, and two
//! notes struck on successive ticks with the same settings still differ.
//!
//! Everything a division or a logarithm decides is computed when the
//! parameters change, by [`Coefficients::new`], which a backend may run
//! outside its audio context (journal/D-040). Per sample, the voice follows
//! its pitch while it slides, its envelopes, and its filter, whose cutoff
//! moves with the envelope: an `exp2`, a `tan` and five divisions
//! (`oc_dsp::approx`, the ladder's solution).
//!
//! The voice is `ACIDITY`'s (journal/D-044): the applet re-exports it
//! (`oc_core::apps::acidity::dsp`) and reaches the outputs through its
//! generator. It lives here to be compiled for speed (journal/D-038).

mod envelope;
mod ladder;
mod voice;

pub use self::envelope::FilterEnvelope;
pub use self::voice::AcidityVoice;

use crate::approx::{exp2, log2, tanh};
use crate::blep::{Step, fraction, pulse_lead, turns};
use crate::{MilliHertz, MilliVolts, phase_step};

/// The whole course of an amount: [`Acidity::shape`], [`Acidity::cutoff`],
/// [`Acidity::resonance`], [`Acidity::env_mod`], [`Acidity::accent`],
/// [`Acidity::drive`].
pub const FULL: u16 = 1_000;

/// The bounds of [`Acidity::width`], the supersaw's.
pub use crate::{NARROWEST_WIDTH, SQUARE_WIDTH};

/// The cutoff at the bottom of [`Acidity::cutoff`]'s course, the frequency of
/// the resonant peak, in hertz.
pub const LOWEST_CUTOFF_HZ: u16 = 50;

/// The cutoff at its top, in hertz.
pub const HIGHEST_CUTOFF_HZ: u16 = 10_000;

/// The shortest [`Acidity::decay_ms`], which an accented note always takes,
/// as on the TB-303.
pub const SHORTEST_DECAY_MS: u16 = 200;

/// The longest [`Acidity::decay_ms`].
pub const LONGEST_DECAY_MS: u16 = 2_000;

/// The shortest [`Acidity::vca_decay_ms`].
pub const SHORTEST_VCA_DECAY_MS: u16 = 100;

/// The longest [`Acidity::vca_decay_ms`] that falls: the TB-303's, fixed
/// there at about three seconds.
pub const LONGEST_VCA_DECAY_MS: u16 = 3_000;

/// [`Acidity::vca_decay_ms`] past the longest: the VCA holds while the gate
/// is high, as the Devil Fish's infinite sustain.
pub const VCA_HOLD_MS: u16 = 3_100;

/// The shortest [`Acidity::slide_ms`].
pub const SHORTEST_SLIDE_MS: u16 = 10;

/// The longest [`Acidity::slide_ms`].
pub const LONGEST_SLIDE_MS: u16 = 200;

/// The highest peak of [`Frame::env`], in millivolts: the filter envelope at
/// its top, before the accent.
pub const ENV_PEAK_MV: MilliVolts = 4_000;

/// What a full accent adds to [`Frame::env`] at the top of its sweep.
pub const ENV_ACCENT_MV: MilliVolts = 1_000;

/// Octaves the envelope lifts the cutoff by at a full [`Acidity::env_mod`].
const ENV_OCTAVES: f32 = 5.0;

/// Octaves a full accent lifts the cutoff by at the top of its sweep.
const ACCENT_OCTAVES: f32 = 3.0;

/// The ladder's feedback at a full [`Acidity::resonance`]: just past 17, where
/// the diode ladder starts to oscillate by itself (journal/D-051).
const MAX_FEEDBACK: f32 = 17.5;

/// What the resonance takes from the passband (`1 / (1 + k)` at the lowest
/// frequencies) is given back by `1 + k` times this: half of it, so that
/// the bass still thins as the resonance rises, as on the TB-303.
const COMPENSATION: f32 = 0.5;

/// The filter envelope's attack, in seconds.
const FILTER_ATTACK_S: f32 = 0.003;

/// The VCA's attack.
const AMP_ATTACK_S: f32 = 0.001;

/// The time constant of the VCA's fall once the gate drops: about 8 ms to
/// silence.
const AMP_RELEASE_S: f32 = 0.002;

/// The accent sweep's time constant at no resonance, and what a full
/// resonance adds to it: on the TB-303 the resonance knob also slows the
/// circuit that smooths the accents, so that close accents climb.
const SWEEP_S: (f32, f32) = (0.005, 0.095);

/// The drive's gain into the saturation at a full [`Acidity::drive`], from one
/// at its lowest.
const MAX_DRIVE: f32 = 8.0;

/// The DC blocker's corner, in hertz: what a pulse narrower than a square
/// carries at 0 Hz does not reach the filter, and no note thumps.
const DC_HZ: f32 = 20.0;

/// The highest cutoff as a fraction of the rate: below where `tan` grows
/// out of its approximation, above anything audible at 47.6 kHz.
pub(crate) const MAX_RATIO: f32 = 0.42;

/// What starts and shapes a note, as the applet decides it once a tick.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Note {
    /// Moves (wrapping) at every note struck: a rising gate. The voice
    /// starts its envelopes again when it differs from its own.
    pub strike: u8,
    /// Whether the gate is high: low, the VCA falls silent.
    pub gate: bool,
    /// Whether the pitch slides to a new one rather than jumping to it.
    pub glide: bool,
    /// Whether the note last struck is accented.
    pub accented: bool,
}

/// What `ACIDITY` plays, as the applet publishes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Acidity {
    /// The pitch, or the one it slides to.
    pub frequency: MilliHertz,
    /// The waveform, in thousandths: a sawtooth at 0, a pulse of
    /// [`Self::width`] at [`FULL`], their blend between, as the supersaw's.
    pub shape: u16,
    /// The pulse's width, in thousandths of the period, from
    /// [`NARROWEST_WIDTH`] to [`SQUARE_WIDTH`].
    pub width: u16,
    /// Where the cutoff sits on its course from [`LOWEST_CUTOFF_HZ`] to
    /// [`HIGHEST_CUTOFF_HZ`], in thousandths, evenly in octaves.
    pub cutoff: u16,
    /// The resonance, in thousandths: it oscillates by itself near the top.
    pub resonance: u16,
    /// How far the filter envelope lifts the cutoff, in thousandths of
    /// five octaves.
    pub env_mod: u16,
    /// The time the filter envelope takes to fall to a tenth, in
    /// milliseconds, from [`SHORTEST_DECAY_MS`] to [`LONGEST_DECAY_MS`].
    pub decay_ms: u16,
    /// The time the VCA takes to fall to a tenth while the gate is held, in
    /// milliseconds, from [`SHORTEST_VCA_DECAY_MS`] to
    /// [`LONGEST_VCA_DECAY_MS`]; from [`VCA_HOLD_MS`] on, it does not fall.
    pub vca_decay_ms: u16,
    /// How much an accented note adds, in thousandths: to the cutoff
    /// through the sweep, to the level, to [`Frame::env`].
    pub accent: u16,
    /// The time a slide takes to come within about 5 % of its note, in
    /// milliseconds.
    pub slide_ms: u16,
    /// The saturation of the output, in thousandths: none at 0.
    pub drive: u16,
    /// The peak level of the sawtooth into the filter, in millivolts.
    pub amplitude: MilliVolts,
    /// The note under way.
    pub note: Note,
}

impl Acidity {
    /// Nothing played.
    pub const OFF: Self = Self {
        frequency: 0,
        shape: 0,
        width: SQUARE_WIDTH,
        cutoff: 0,
        resonance: 0,
        env_mod: 0,
        decay_ms: SHORTEST_DECAY_MS,
        vca_decay_ms: LONGEST_VCA_DECAY_MS,
        accent: 0,
        slide_ms: SHORTEST_SLIDE_MS,
        drive: 0,
        amplitude: 0,
        note: Note {
            strike: 0,
            gate: false,
            glide: false,
            accented: false,
        },
    };
}

/// One sample of each of the voice's outputs, in millivolts.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Frame {
    /// The sound.
    pub out: MilliVolts,
    /// The filter envelope, accent included: up to [`ENV_PEAK_MV`], and
    /// [`ENV_ACCENT_MV`] more under a full accent.
    pub env: MilliVolts,
}

/// Everything [`Acidity`] decides at a rate, computed once when it changes
/// (journal/D-040): built by [`Coefficients::new`], outside the audio
/// context; [`AcidityVoice::apply`] only copies it, and compares the strike.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Coefficients {
    /// The pitch to play, as the octaves of the phase step's fraction of a
    /// turn.
    pub(crate) target: f32,
    /// Its prepared phase step, exactly, which the voice takes once it gets
    /// there.
    pub(crate) target_step: Step,
    /// What a sample keeps of the way left to the pitch: zero when it
    /// jumps.
    pub(crate) glide: f32,
    /// The waveform, zero to one.
    pub(crate) shape: f32,
    /// The pulse's second sawtooth's lead, a turn being `2^32`.
    pub(crate) lead: u32,
    /// The cutoff before any envelope, as the octaves of its fraction of the
    /// rate.
    pub(crate) cutoff: f32,
    /// Octaves the envelope at its top lifts the cutoff by.
    pub(crate) env_octaves: f32,
    /// Octaves the accent sweep at its top lifts it by.
    pub(crate) accent_octaves: f32,
    /// The ladder's feedback.
    pub(crate) feedback: f32,
    /// The gain that gives back part of the passband.
    pub(crate) compensation: f32,
    /// What the filter envelope rises by per sample.
    pub(crate) filter_attack: f32,
    /// What it keeps per sample as it falls, for a plain note.
    pub(crate) decay: f32,
    /// The same for an accented note: the shortest.
    pub(crate) accent_decay: f32,
    /// What the VCA rises by per sample.
    pub(crate) amp_attack: f32,
    /// What it keeps per sample while the gate is held.
    pub(crate) amp_hold: f32,
    /// What it keeps per sample once the gate dropped.
    pub(crate) release: f32,
    /// What a sample takes of the way left to the accented envelope.
    pub(crate) sweep: f32,
    /// What a full accented envelope adds to the level, as a factor less one.
    pub(crate) accent_gain: f32,
    /// What the accent sweep adds to [`Frame::env`] at its top, in
    /// millivolts.
    pub(crate) env_accent: f32,
    /// The gain into the saturation; zero for none.
    pub(crate) drive: f32,
    /// One over the saturation of a full signal, so that its peak stays.
    pub(crate) drive_norm: f32,
    /// The DC blocker's coefficient.
    pub(crate) dc: f32,
    /// The peak level, in millivolts.
    pub(crate) amplitude: f32,
    /// [`ENV_PEAK_MV`].
    pub(crate) env_peak: f32,
    /// The note under way.
    pub(crate) note: Note,
}

impl Coefficients {
    /// Nothing played: what a new voice holds.
    pub const OFF: Self = Self {
        target: REST_PITCH,
        target_step: Step::ZERO,
        glide: 0.0,
        shape: 0.0,
        lead: 1 << 31,
        cutoff: -10.0,
        env_octaves: 0.0,
        accent_octaves: 0.0,
        feedback: 0.0,
        compensation: 1.0,
        filter_attack: 1.0,
        decay: 0.0,
        accent_decay: 0.0,
        amp_attack: 1.0,
        amp_hold: 0.0,
        release: 0.0,
        sweep: 1.0,
        accent_gain: 0.0,
        env_accent: 0.0,
        drive: 0.0,
        drive_norm: 1.0,
        dc: 1.0,
        amplitude: 0.0,
        env_peak: 0.0,
        note: Note {
            strike: 0,
            gate: false,
            glide: false,
            accented: false,
        },
    };

    /// What `params` decide at `rate_hz` (at least one).
    #[must_use]
    pub fn new(params: &Acidity, rate_hz: u32) -> Self {
        #[allow(clippy::cast_precision_loss)]
        // A rate in hertz, below `2^24`.
        let rate = rate_hz.max(1) as f32;
        let target_step = phase_step(params.frequency, rate_hz);
        let target = if target_step == 0 {
            REST_PITCH
        } else {
            log2(turns(target_step))
        };
        let target_step = Step::new(target_step);
        let amount = |value: u16| fraction(i64::from(value.min(FULL)), 0) / f32::from(FULL);
        // As `SUPERSAW`'s: the narrow part of the pulse stands up.
        let lead = pulse_lead(params.width);
        let course = log2(f32::from(HIGHEST_CUTOFF_HZ) / f32::from(LOWEST_CUTOFF_HZ));
        let lowest = log2(f32::from(LOWEST_CUTOFF_HZ)) - log2(rate);
        let resonance = amount(params.resonance);
        let feedback = MAX_FEEDBACK * resonance;
        let decay_s = seconds(params.decay_ms.clamp(SHORTEST_DECAY_MS, LONGEST_DECAY_MS));
        let slide_s = seconds(params.slide_ms.clamp(SHORTEST_SLIDE_MS, LONGEST_SLIDE_MS));
        let accent = amount(params.accent);
        let drive = amount(params.drive);
        let drive_gain = 1.0 + (MAX_DRIVE - 1.0) * drive;
        Self {
            target,
            target_step,
            glide: if params.note.glide {
                // About 5 % of the way left after the slide's time: three
                // time constants.
                keep(slide_s / 3.0, rate)
            } else {
                0.0
            },
            shape: amount(params.shape),
            lead,
            cutoff: lowest + course * amount(params.cutoff),
            env_octaves: ENV_OCTAVES * amount(params.env_mod),
            accent_octaves: ACCENT_OCTAVES * accent,
            feedback,
            compensation: 1.0 + COMPENSATION * feedback,
            filter_attack: 1.0 / (FILTER_ATTACK_S * rate),
            // A tenth after the decay's time: `ln 10` time constants.
            decay: keep(decay_s / core::f32::consts::LN_10, rate),
            accent_decay: keep(seconds(SHORTEST_DECAY_MS) / core::f32::consts::LN_10, rate),
            amp_attack: 1.0 / (AMP_ATTACK_S * rate),
            amp_hold: if params.vca_decay_ms >= VCA_HOLD_MS {
                1.0
            } else {
                let vca_decay_s = seconds(
                    params
                        .vca_decay_ms
                        .clamp(SHORTEST_VCA_DECAY_MS, LONGEST_VCA_DECAY_MS),
                );
                // A tenth after the decay's time, as the filter's.
                keep(vca_decay_s / core::f32::consts::LN_10, rate)
            },
            release: keep(AMP_RELEASE_S, rate),
            sweep: approach(SWEEP_S.0 + SWEEP_S.1 * resonance, rate),
            accent_gain: accent,
            env_accent: millivolts_f32(ENV_ACCENT_MV) * accent,
            drive: if params.drive == 0 { 0.0 } else { drive_gain },
            drive_norm: 1.0 / tanh(drive_gain),
            dc: 1.0 / (1.0 + core::f32::consts::TAU * DC_HZ / rate),
            amplitude: millivolts_f32(params.amplitude),
            env_peak: millivolts_f32(ENV_PEAK_MV),
            note: params.note,
        }
    }
}

/// The pitch of a voice at rest: far below any step, which comes out as 0.
const REST_PITCH: f32 = -64.0;

/// What a sample keeps of a fall of time constant `tau` seconds at `rate`:
/// `exp(-1 / (tau rate))`.
fn keep(tau: f32, rate: f32) -> f32 {
    exp2(-core::f32::consts::LOG2_E / (tau * rate))
}

/// What a sample takes of the way left to a target it approaches with time
/// constant `tau` seconds at `rate`.
fn approach(tau: f32, rate: f32) -> f32 {
    1.0 - keep(tau, rate)
}

/// `level` in `f32`.
pub(crate) fn millivolts_f32(level: MilliVolts) -> f32 {
    fraction(i64::from(level), 0)
}

/// `millis` in seconds.
fn seconds(millis: u16) -> f32 {
    f32::from(millis) / 1_000.0
}

#[cfg(test)]
mod tests;
