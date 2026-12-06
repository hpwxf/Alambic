//! `ENTROPIC`'s DSP (journal/D-061): a noise generator in the manner of a
//! noise plethora through a multimode filter, rendered by an
//! [`EntropicVoice`] from the [`Coefficients`] its parameters decide.
//!
//! One lane, which plays one of twelve programs ([`Program::ALL`]): ten
//! made of oscillators, shift registers and random draws
//! ([`Program::BANK`]), a gritty noise ([`Program::Grit`]) and a coloured
//! noise ([`Program::Color`]). A program of the bank takes a frequency (a
//! pitch, a clock rate or a density) and a shape, its second dimension; the
//! grit a density alone; the colour a slope (in the shape, from brown to
//! violet) and a sample-and-hold rate (in the frequency, above the
//! cutoff's lowest; off at the top). The lane goes through a state-variable
//! filter, low-, band- or high-pass, or none ([`Mode::Off`], which leaves a
//! colour its own spectrum).
//!
//! Phases, shift registers, counters and the random state stay integers
//! (journal/D-039): a phase is a `u32`, a turn being `2^32`; the random
//! state is a 32-bit xorshift from a fixed seed, so what a lane plays
//! depends on its parameters only. Levels, the filters and the mixing are
//! `f32`. Everything a division, a logarithm or a tangent decides is
//! computed when the parameters change, by [`Coefficients::new`], which a
//! backend runs outside its audio context (journal/D-040); per sample, a
//! lane advances its phases, draws its random words, and runs its filter:
//! multiplications and additions, no division.
//!
//! [`Analysis`] measures what a lane plays, its spectrum and the
//! distribution of its levels, for `ENTROPIC`'s screen: the applet runs a
//! lane of its own at [`analysis::PREVIEW_RATE_HZ`] and draws what this
//! finds.
//!
//! No code of Befaco's is taken (GPL-3, this repository being `MIT OR
//! Apache-2.0`, journal/D-022): the organisation is inspired, the algorithms
//! are written here.

pub mod analysis;
mod filter;
mod source;
mod voice;

#[cfg(test)]
mod tests;

pub use self::analysis::Analysis;
pub use self::filter::{FilterState, SvfCoefficients};
pub use self::source::Source;
pub use self::voice::{EntropicVoice, LaneVoice};

use crate::approx::{MAX_CUTOFF_RATIO, exp2, log2};
use crate::{MilliVolts, phase_step};

/// The whole course of [`Lane::shape`] and [`Lane::resonance`].
pub const FULL: u16 = 1_000;

/// The whole course of [`Lane::frequency`] and [`Lane::cutoff`]: ten
/// octaves, in hundredths.
pub const COURSE: u16 = 1_000;

/// [`Lane::frequency`] and [`Lane::cutoff`] per octave: what an input at one
/// volt per octave adds per volt.
pub const UNITS_PER_OCTAVE: u16 = 100;

/// The frequency at the bottom of [`Lane::frequency`]'s course, in hertz.
pub const LOWEST_FREQUENCY_HZ: u16 = 10;

/// The cutoff at the bottom of [`Lane::cutoff`]'s course, in hertz.
pub const LOWEST_CUTOFF_HZ: u16 = 20;

/// Oscillators a program can stack.
pub(crate) const OSCILLATORS: usize = 6;

/// Half a turn: no step reaches it, beyond it a pitch aliases.
pub(crate) const HALF_TURN: u32 = 1 << 31;

/// How far each oscillator of `CLUSTER` and `SAWS` strays from the first at
/// a full shape: irregular, either way, so that the beating never lines up.
const DETUNE: [f32; OSCILLATORS] = [0.0, -0.071_2, 0.193_1, -0.245_7, 0.529_3, -0.414_9];

/// The ratios of `PRIMES`, half of the first six primes.
const PRIMES: [f32; OSCILLATORS] = [1.0, 1.5, 2.5, 3.5, 5.5, 6.5];

/// The ratio of `FM`'s modulator to its carrier, `sqrt 2`: never a
/// harmonic.
const FM_RATIO: f32 = core::f32::consts::SQRT_2;

/// The index of `FM` at a full shape, in turns of the carrier's phase.
const FM_INDEX: f32 = 1.9;

/// The ratio of `XMOD`'s second oscillator to the first, the inverse of the
/// golden ratio: never a simple interval.
const XMOD_RATIO: f32 = 0.618_034;

/// How far each `XMOD` oscillator pushes the other's frequency, either
/// way, at a full shape.
const XMOD_DEPTH: f32 = 0.9;

/// How far a `WALK` wanders from its frequency at a full shape.
const WALK_SPREAD: f32 = 0.75;

/// Octaves the smoothing of `S&H` spans: from steps at no shape to a glide
/// of about a thousand samples at a full shape.
const SMOOTHING_OCTAVES: f32 = 10.0;

/// The ring of a `DUST` impulse, its time constant at no shape, in seconds,
/// and the octaves a full shape lengthens it by: 20 µs to 41 ms.
const DUST_RING: (f32, f32) = (20e-6, 11.0);

/// Feedback masks of maximal-length Galois shift registers, 3 to 15 bits:
/// each sequence runs `2^n - 1` steps before it repeats.
pub(crate) const LFSR_TAPS: [u16; 13] = [
    0x6, 0xC, 0x14, 0x30, 0x60, 0xB8, 0x110, 0x240, 0x500, 0x829, 0x100D, 0x2015, 0x6000,
];

/// The shortest shift register, in bits.
pub(crate) const LFSR_MIN_BITS: u32 = 3;

/// The corner of the brown noise, in hertz: white below it, six decibels
/// less per octave above.
const BROWN_CORNER_HZ: f32 = 20.0;

/// The root mean square the brown noise is brought to, against a full
/// scale of one: about a white noise's.
const BROWN_RMS: f32 = 0.4;

/// The damping of the filters at no resonance, `sqrt 2`: a Butterworth
/// response.
const DAMPING_MAX: f32 = core::f32::consts::SQRT_2;

/// The damping at a full resonance, a Q of 25: a whistle, not an
/// oscillation.
const DAMPING_MIN: f32 = 0.04;

/// What a generator plays.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Program {
    /// Six squares, the shape detuning them from unison.
    Cluster,
    /// Six sawtooths, the shape detuning them from unison.
    Saws,
    /// Squares at half the first six primes, the shape adding them one by
    /// one.
    Primes,
    /// Two squares in a ring (exclusive or), the shape setting the second's
    /// ratio, half to four times the first.
    Ring,
    /// Two squares modulating each other's frequency, the shape the depth.
    CrossMod,
    /// A sine modulated in phase by another, `sqrt 2` above it, the shape
    /// the index (up to nearly two turns).
    Fm,
    /// Random levels, a new one each period, the shape smoothing the steps.
    SampleHold,
    /// A square whose pitch wanders at random each period, the shape how
    /// far (up to three quarters of the frequency).
    Walk,
    /// A shift register clocked at the frequency, the shape its length,
    /// 3 to 15 bits: tones when short, noise when long.
    Lfsr,
    /// Random impulses at the frequency on average, the shape how long
    /// each one rings down.
    Dust,
    /// Single-sample impulses of random sign and level at the frequency on
    /// average: `ENTROPIC`'s gritty noise; the shape does nothing.
    Grit,
    /// A coloured noise, its slope in the shape, from brown (six decibels
    /// less per octave) at 0 through pink, white and blue to violet (six
    /// more) at [`FULL`], each named slope a quarter of the course from the
    /// next; held between the ticks of a clock at the frequency, above
    /// [`LOWEST_CUTOFF_HZ`], unless it is at the top of its course.
    Color,
}

impl Program {
    /// Every program, in the panel's order: the bank, the grit, the
    /// colour.
    pub const ALL: [Self; 12] = [
        Self::Cluster,
        Self::Saws,
        Self::Primes,
        Self::Ring,
        Self::CrossMod,
        Self::Fm,
        Self::SampleHold,
        Self::Walk,
        Self::Lfsr,
        Self::Dust,
        Self::Grit,
        Self::Color,
    ];

    /// The programs made of oscillators, registers and draws, which take a
    /// frequency and a shape.
    pub const BANK: [Self; 10] = [
        Self::Cluster,
        Self::Saws,
        Self::Primes,
        Self::Ring,
        Self::CrossMod,
        Self::Fm,
        Self::SampleHold,
        Self::Walk,
        Self::Lfsr,
        Self::Dust,
    ];

    /// The name shown on screen.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Cluster => "CLUSTER",
            Self::Saws => "SAWS",
            Self::Primes => "PRIMES",
            Self::Ring => "RING",
            Self::CrossMod => "XMOD",
            Self::Fm => "FM",
            Self::SampleHold => "S&H",
            Self::Walk => "WALK",
            Self::Lfsr => "LFSR",
            Self::Dust => "DUST",
            Self::Grit => "GRIT",
            Self::Color => "COLOR",
        }
    }
}

/// The response of a lane's filter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Mode {
    /// Passes what lies below the cutoff.
    LowPass,
    /// Passes a band around the cutoff, its peak at unit gain.
    BandPass,
    /// Passes what lies above the cutoff.
    HighPass,
    /// Passes everything as it is: what leaves a colour its spectrum.
    Off,
}

impl Mode {
    /// Every mode, in the panel's order: none first, the default.
    pub const ALL: [Self; 4] = [Self::Off, Self::LowPass, Self::BandPass, Self::HighPass];

    /// The name shown on screen.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::LowPass => "LP",
            Self::BandPass => "BP",
            Self::HighPass => "HP",
            Self::Off => "OFF",
        }
    }
}

/// What one lane plays, as the applet publishes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Lane {
    /// What plays.
    pub program: Program,
    /// Its pitch, clock rate or density, in hundredths of an octave above
    /// [`LOWEST_FREQUENCY_HZ`], up to [`COURSE`]; held below half the rate.
    pub frequency: u16,
    /// Its second dimension, in thousandths, up to [`FULL`].
    pub shape: u16,
    /// Its filter's response.
    pub mode: Mode,
    /// Its filter's cutoff, in hundredths of an octave above
    /// [`LOWEST_CUTOFF_HZ`], up to [`COURSE`]; held below
    /// [`MAX_CUTOFF_RATIO`] of the rate.
    pub cutoff: u16,
    /// Its filter's resonance, in thousandths, up to [`FULL`].
    pub resonance: u16,
}

impl Lane {
    /// What `rate_hz` makes of this lane: its steps, its program's own
    /// coefficients and its filter's.
    #[must_use]
    pub fn coefficients(&self, rate_hz: u32) -> LaneCoefficients {
        let rate = rate_of(rate_hz);
        let base = step_of(LOWEST_FREQUENCY_HZ, self.frequency, rate_hz);
        let shape = amount(self.shape);
        let mut lane = LaneCoefficients {
            program: self.program,
            steps: [0; OSCILLATORS],
            amount: 0.0,
            gain: 0.0,
            taps: LFSR_TAPS[0],
            mask: (1 << LFSR_MIN_BITS) - 1,
            pair: 0,
            fade: 0.0,
            held: false,
            filter: SvfCoefficients::new(self.mode, self.cutoff, self.resonance, rate_hz),
        };
        match self.program {
            Program::Cluster | Program::Saws => {
                for (index, detune) in DETUNE.into_iter().enumerate() {
                    lane.steps[index] = scaled(base, 1.0 + detune * shape);
                }
            }
            Program::Primes => {
                // The first always plays; each next fades in over a sixth
                // of the shape: the voice weighs them by `amount`, then
                // brings the sum back to full scale by `gain`.
                for (index, ratio) in PRIMES.into_iter().enumerate() {
                    lane.steps[index] = scaled(base, ratio);
                }
                lane.amount = shape * 6.0;
                let mut total = 1.0;
                for index in 1..OSCILLATORS {
                    #[allow(clippy::cast_precision_loss)]
                    // Below six.
                    let fade = (lane.amount - index as f32).clamp(0.0, 1.0);
                    total += fade;
                }
                lane.gain = 1.0 / total;
            }
            Program::Ring => {
                lane.steps[0] = base;
                lane.steps[1] = scaled(base, 0.5 + 3.5 * shape);
            }
            Program::CrossMod => {
                let second = scaled(base, XMOD_RATIO);
                let depth = XMOD_DEPTH * shape;
                // Each pushed up while the other is high (its phase in the
                // first half of the turn), down while it is low: the first's
                // two steps, then the second's.
                lane.steps[..4].copy_from_slice(&[
                    scaled(base, 1.0 + depth),
                    scaled(base, 1.0 - depth),
                    scaled(second, 1.0 + depth),
                    scaled(second, 1.0 - depth),
                ]);
            }
            Program::Fm => {
                lane.steps[0] = base;
                lane.steps[1] = scaled(base, FM_RATIO);
                lane.amount = FM_INDEX * shape;
            }
            Program::SampleHold => {
                lane.steps[0] = base;
                lane.amount = exp2(-SMOOTHING_OCTAVES * shape);
            }
            Program::Walk => {
                lane.steps[0] = base;
                lane.amount = WALK_SPREAD * shape;
            }
            Program::Lfsr => {
                lane.steps[0] = base;
                let extra =
                    usize::from(self.shape.min(FULL)) * (LFSR_TAPS.len() - 1) / usize::from(FULL);
                lane.taps = LFSR_TAPS[extra];
                lane.mask = (1 << (LFSR_MIN_BITS as usize + extra)) - 1;
            }
            Program::Dust | Program::Grit => {
                // The step is also the chance of an impulse per sample, as
                // a fraction of `2^32`: the frequency on average.
                lane.steps[0] = base;
                let (shortest, octaves) = DUST_RING;
                let ring = shortest * exp2(octaves * shape) * rate;
                lane.amount = exp2(-core::f32::consts::LOG2_E / ring);
            }
            Program::Color => {
                // A leaky integrator for the brown noise: `y = leak y + gain
                // x`, its corner at `BROWN_CORNER_HZ`, brought to
                // `BROWN_RMS` from a white noise of mean square a third.
                let leak = exp2(
                    -core::f32::consts::TAU * BROWN_CORNER_HZ / rate * core::f32::consts::LOG2_E,
                );
                lane.amount = leak;
                lane.gain = BROWN_RMS * square_root(3.0 * (1.0 - leak * leak));
                // The two named colours the slope lies between, and how far.
                let quarters = shape * 4.0;
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                // From zero to four; the last quarter ends at violet.
                let pair = (quarters as u8).min(3);
                lane.pair = pair;
                lane.fade = quarters - f32::from(pair);
                // Held at the frequency, above the cutoff's lowest, unless at
                // the top of its course.
                lane.held = self.frequency < COURSE;
                lane.steps[0] = step_of(LOWEST_CUTOFF_HZ, self.frequency, rate_hz);
            }
        }
        lane
    }
}

/// What `ENTROPIC` plays, as the applet publishes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Entropic {
    /// The lane, `None` when it is routed nowhere: neither prepared nor
    /// rendered, it rests at 0 V.
    pub lane: Option<Lane>,
    /// Its peak level, in millivolts: a full-scale lane swings from minus
    /// this to plus this.
    pub amplitude: MilliVolts,
}

impl Entropic {
    /// Nothing played.
    pub const OFF: Self = Self {
        lane: None,
        amplitude: 0,
    };
}

/// What one lane's parameters decide at a rate. Each program reads its own
/// fields, the others idle: kept small, since the real-time path holds a
/// voice, and its copy of these, a slot (journal/D-061).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LaneCoefficients {
    pub(crate) program: Program,
    /// The shift register's feedback and length (`LFSR`).
    pub(crate) taps: u16,
    pub(crate) mask: u16,
    /// The phase step of each oscillator; for `XMOD`, the first's while the
    /// second is high, then low, then the second's.
    pub(crate) steps: [u32; OSCILLATORS],
    /// The program's own amount: the index of `FM` in turns, the smoothing
    /// of `S&H` per sample, the spread of `WALK`, what a `DUST` impulse
    /// keeps of itself per sample, the leak of the colour's brown noise,
    /// six times the shape of `PRIMES`.
    pub(crate) amount: f32,
    /// What brings `PRIMES` back to full scale; the brown noise's input.
    pub(crate) gain: f32,
    /// The colour's two named slopes, from the darkest (`0`, brown, to
    /// `3`, blue and violet), and how far from the first to the second.
    pub(crate) pair: u8,
    pub(crate) fade: f32,
    /// Whether the colour is held at the frequency's clock.
    pub(crate) held: bool,
    pub(crate) filter: SvfCoefficients,
}

impl LaneCoefficients {
    /// Silence: a grit that never fires, unfiltered. What a lane holds
    /// before its first coefficients.
    pub const SILENT: Self = Self {
        program: Program::Grit,
        steps: [0; OSCILLATORS],
        amount: 0.0,
        gain: 0.0,
        taps: LFSR_TAPS[0],
        mask: (1 << LFSR_MIN_BITS) - 1,
        pair: 0,
        fade: 0.0,
        held: false,
        filter: SvfCoefficients::THROUGH,
    };

    /// The program it plays.
    #[must_use]
    pub const fn program(&self) -> Program {
        self.program
    }
}

/// What [`Entropic`] decides at a rate: the lane's coefficients, and the
/// level it is rendered at.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Coefficients {
    pub(crate) lane: Option<LaneCoefficients>,
    pub(crate) amplitude: f32,
}

impl Coefficients {
    /// Nothing played.
    pub const OFF: Self = Self {
        lane: None,
        amplitude: 0.0,
    };

    /// What `sound` decides at `rate_hz`: run in the loop when it changes,
    /// never per sample (journal/D-040).
    #[must_use]
    pub fn new(sound: &Entropic, rate_hz: u32) -> Self {
        #[allow(clippy::cast_precision_loss)]
        // Millivolts, a few thousand.
        let amplitude = sound.amplitude as f32;
        Self {
            lane: sound.lane.map(|lane| lane.coefficients(rate_hz)),
            amplitude,
        }
    }
}

/// `amount`, in thousandths, from zero to one.
fn amount(amount: u16) -> f32 {
    f32::from(amount.min(FULL)) / f32::from(FULL)
}

/// `rate_hz` in `f32`, at least one.
fn rate_of(rate_hz: u32) -> f32 {
    #[allow(clippy::cast_precision_loss)]
    // Some tens of thousands: exact.
    let rate = rate_hz.max(1) as f32;
    rate
}

/// The frequency `position` hundredths of an octave above `lowest_hz`, in
/// hertz.
pub(crate) fn hertz(lowest_hz: u16, position: u16) -> f32 {
    f32::from(lowest_hz) * exp2(f32::from(position.min(COURSE)) / f32::from(UNITS_PER_OCTAVE))
}

/// The phase step of the frequency `position` hundredths of an octave above
/// `lowest_hz`, held below half a turn.
fn step_of(lowest_hz: u16, position: u16, rate_hz: u32) -> u32 {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    // At most 20.48 kHz: some twenty million millihertz, saturating anyway.
    let millihertz = (hertz(lowest_hz, position) * 1_000.0) as u32;
    phase_step(millihertz, rate_hz)
}

/// `step` times `ratio`, held below half a turn.
fn scaled(step: u32, ratio: f32) -> u32 {
    #[allow(clippy::cast_precision_loss)]
    // A step needs 24 bits, not 32.
    let step = step as f32 * ratio.max(0.0);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    // At least zero, and saturating.
    let step = step as u32;
    step.min(HALF_TURN - 1)
}

/// `sqrt(x)`, `x` positive: through the logarithm, once per change.
fn square_root(x: f32) -> f32 {
    exp2(0.5 * log2(x))
}

/// The cutoff of `position` hundredths of an octave above
/// [`LOWEST_CUTOFF_HZ`], as a fraction of `rate_hz`, held below
/// [`MAX_CUTOFF_RATIO`].
pub(crate) fn cutoff_ratio(position: u16, rate_hz: u32) -> f32 {
    (hertz(LOWEST_CUTOFF_HZ, position) / rate_of(rate_hz)).min(MAX_CUTOFF_RATIO)
}

/// The damping of a filter at `resonance` thousandths: from
/// [`DAMPING_MAX`] down to [`DAMPING_MIN`], evenly in octaves, so that each
/// step of the resonance sharpens the peak by as much.
pub(crate) fn damping(resonance: u16) -> f32 {
    DAMPING_MAX * exp2(amount(resonance) * log2(DAMPING_MIN / DAMPING_MAX))
}
