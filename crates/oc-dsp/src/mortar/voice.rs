//! `MORTAR`'s voice: the state that runs from one sample to the next.

use super::{
    Coefficients, FM_RATIO, GLIDE_FLOOR, INDEX_FLOOR, KNEE, KNEE_ROOM, KNEE_SCALE, Model, TOP_STEP,
};
use crate::MilliVolts;
use crate::approx::{exp2, hold, sine, tanh};
use crate::blep::millivolts;

/// A sixteenth of a turn, `2^28`, as a float: a level scaled into a
/// phase a quarter of its size, within an `i32` for the few quarter turns
/// of a fold, then shifted to a whole phase (no 64-bit conversion, a
/// library call, per sample).
const SIXTEENTH: f32 = 268_435_456.0;

/// The noise's seed: any non-zero word, the same at every start so that a
/// hit sounds the same on every backend.
const SEED: u32 = 0x2545_F491;

/// One percussion voice: the coefficients in force, the hit's phases and
/// envelopes, and what the output held when it was struck.
#[derive(Debug, Clone)]
pub struct MortarVoice {
    coefficients: Coefficients,
    /// The strike last started.
    strike: u8,
    /// The sine's phase, and the modulator's under [`Model::Fm`].
    phase: u32,
    modulator: u32,
    /// The upper partials' phases and levels ([`Coefficients`]' `partials`).
    partial_phases: [u32; 2],
    partial_levels: [f32; 2],
    /// The sweep left, from one at the strike down to zero.
    bend: f32,
    /// How far above the note the hit under way started, in octaves: the
    /// sweep, and under [`Model::Glide`] the way from the pitch sounding.
    offset: f32,
    /// The note last struck, in octaves (`log2` of its step): where a
    /// [`Model::Glide`] struck over it starts.
    note: f32,
    /// [`Model::Filtered`]'s two poles.
    poles: [f32; 2],
    /// [`Model::Bridged`]'s resonator, a turning vector: what rings.
    ring: [f32; 2],
    /// The level, from one at the strike.
    level: f32,
    /// The click left, from one at the strike.
    click: f32,
    /// [`Model::Sine`]'s low-pass.
    lowpass: f32,
    /// The hit's level, gliding to the coefficients' within a
    /// millisecond: an accent read a tick after its strike raises the hit
    /// without a step.
    gain: f32,
    /// The output held at the last strike, fading out.
    tail: f32,
    /// The last output, as a fraction of the peak.
    last: f32,
    /// The peak level in millivolts, gliding to `LEVEL` under way.
    amplitude: f32,
    /// The burst's xorshift32.
    noise: u32,
}

impl MortarVoice {
    /// A silent voice, struck by nothing yet.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            coefficients: Coefficients::OFF,
            strike: 0,
            phase: 0,
            modulator: 0,
            partial_phases: [0; 2],
            partial_levels: [0.0; 2],
            bend: 0.0,
            offset: 0.0,
            note: 0.0,
            poles: [0.0; 2],
            ring: [0.0; 2],
            level: 0.0,
            click: 0.0,
            lowpass: 0.0,
            gain: 0.0,
            tail: 0.0,
            last: 0.0,
            amplitude: 0.0,
            noise: SEED,
        }
    }

    /// Takes `coefficients`: copies them, and a new strike starts the hit
    /// again. A strike of zero is no hit, the count of a fresh applet (a
    /// patch loaded over a voice that has played): the count follows it,
    /// and what sounds goes on.
    pub fn apply(&mut self, coefficients: &Coefficients) {
        let was = self.coefficients.model;
        self.coefficients = *coefficients;
        if coefficients.hit.strike == 0 {
            self.strike = 0;
        } else if coefficients.hit.strike != self.strike {
            self.strike = coefficients.hit.strike;
            self.start(was);
        }
    }

    /// Starts a hit: the phases at zero, the envelopes at their top, the
    /// last output left to fade out beside it; under [`Model::Bridged`]
    /// struck over itself (`was` the model before these coefficients), the
    /// pulse alone, the resonator ringing on and its gain gliding.
    fn start(&mut self, was: Model) {
        let c = &self.coefficients;
        let sounding = self.level > GLIDE_FLOOR;
        if !sounding {
            // Nothing to glide from: the hit starts at its level.
            self.amplitude = c.amplitude;
        }
        self.offset = match c.model {
            // From the note last struck while it still sounds, the sweep
            // above it: a roll does not climb on a sweep under way.
            Model::Glide if sounding => c.sweep_octaves + self.note - c.octave,
            _ => c.sweep_octaves,
        };
        self.note = c.octave;
        self.bend = 1.0;
        self.click = 1.0;
        if c.model == Model::Bridged && was == Model::Bridged {
            // What rings goes on, the new pulse added to it; a tail still
            // fading fades on, and the gain glides, the ringing under it.
            self.level = 1.0;
            return;
        }
        self.gain = c.gain;
        self.tail = self.last;
        // The filters' states are in the last output, fading as the tail.
        self.lowpass = 0.0;
        self.poles = [0.0; 2];
        self.ring = [0.0; 2];
        self.phase = 0;
        self.modulator = 0;
        self.partial_phases = [0; 2];
        self.partial_levels = [1.0; 2];
        self.level = 1.0;
    }

    /// The next sample, in millivolts.
    #[inline]
    pub fn next_sample(&mut self) -> MilliVolts {
        let level = self.next_level();
        // `LEVEL` under a CV, read once a tick, glides as the accent does.
        let c = &self.coefficients;
        self.amplitude += c.gain_glide * (c.amplitude - self.amplitude);
        millivolts(level * self.amplitude)
    }

    /// The next sample as a fraction of the peak, within one either way.
    #[inline]
    pub fn next_level(&mut self) -> f32 {
        let c = &self.coefficients;
        let swept = c.step * exp2(self.offset * self.bend);
        let held = hold(swept, -0.0, TOP_STEP);
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "held within zero and under half a turn"
        )]
        let step = held as u32;
        let phase = self.phase;
        self.phase = self.phase.wrapping_add(step);
        let noise = draw(&mut self.noise);
        let level = self.level;
        let body = match c.model {
            Model::Sine => sine(phase) * level,
            Model::Shaped | Model::Glide => tanh(c.shape_gain * sine(phase)) * c.shape_norm * level,
            Model::Fm => {
                let index = c.index * (INDEX_FLOOR + (1.0 - INDEX_FLOOR) * self.bend);
                #[expect(
                    clippy::cast_possible_truncation,
                    reason = "within half a turn either way: the index's top"
                )]
                let offset = (index * sine(self.modulator)) as i32;
                // Held under half a turn on its own: past a quarter of the
                // rate, the carrier's double would alias.
                #[expect(
                    clippy::cast_possible_truncation,
                    clippy::cast_sign_loss,
                    reason = "held within zero and under half a turn"
                )]
                let modulator_step = hold(FM_RATIO * swept, -0.0, TOP_STEP) as u32;
                self.modulator = self.modulator.wrapping_add(modulator_step);
                sine(phase.wrapping_add_signed(offset)) * level
            }
            Model::Membrane | Model::Layered => self.partials(phase, level, held),
            Model::Folded => {
                // A sine of the level: folded back past each quarter turn.
                #[expect(
                    clippy::cast_possible_truncation,
                    reason = "five sixteenths of a turn at most, within an `i32`"
                )]
                let quarters = (c.shape_gain * sine(phase) * level * SIXTEENTH) as i32;
                #[expect(clippy::cast_sign_loss, reason = "a phase wraps")]
                let folded = sine((quarters as u32).wrapping_shl(2));
                (tanh(super::LEAN_GAIN * (folded + super::LEAN_BIAS)) - c.lean_offset)
                    * c.shape_norm
            }
            Model::Filtered => {
                let source = (sine(phase) * (1.0 - c.noise) + noise * c.noise) * level;
                let cutoff = 1.0 - exp2(c.filter_floor * exp2(c.filter_octaves * self.bend));
                let [first, second] = &mut self.poles;
                *first += cutoff * (source - *first);
                *second += cutoff * (*first - *second);
                *second
            }
            Model::Bridged => self.resonate(step),
        };
        let c = &self.coefficients;
        let click = match c.model {
            Model::Sine | Model::Bridged => self.click,
            Model::Folded => self.click * (0.6 + 0.4 * noise),
            _ => self.click * noise,
        };
        let dry = body + c.click * click;
        self.lowpass += c.lowpass * (dry - self.lowpass);
        let driven = tanh(c.drive_gain * self.lowpass) * c.drive_norm;
        self.gain += c.gain_glide * (c.gain - self.gain);
        let out = hold(driven * self.gain + self.tail, -1.0, 1.0);
        self.bend *= c.bend_fall;
        self.level *= c.level_fall;
        self.click *= c.click_fall;
        self.tail *= c.tail_fall;
        self.last = out;
        out
    }

    /// The sine at `phase` and its partials above it, under the levels of
    /// [`Model::Membrane`] and [`Model::Layered`]; the partials move on by
    /// `held`, the fundamental's step.
    #[inline]
    fn partials(&mut self, phase: u32, level: f32, held: f32) -> f32 {
        let c = &self.coefficients;
        let mut sum = sine(phase) * level;
        for ((partial, phase), part_level) in c
            .partials
            .iter()
            .zip(&mut self.partial_phases)
            .zip(&mut self.partial_levels)
        {
            sum += partial.weight * sine(*phase) * *part_level;
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "held within zero and under half a turn"
            )]
            let partial_step = hold(partial.ratio * held, -0.0, TOP_STEP) as u32;
            *phase = phase.wrapping_add(partial_step);
            *part_level *= partial.fall;
        }
        knee(sum)
    }

    /// [`Model::Bridged`]'s resonator turned by `step` and shrunk by the
    /// fall, the pulse pushed into it, through its knee.
    #[inline]
    fn resonate(&mut self, step: u32) -> f32 {
        let c = &self.coefficients;
        // The magic circle: area kept exactly, whatever the sine's error,
        // so that only the fall shrinks it; `2 sin(θ/2)` turns it by `θ`.
        let turn = 2.0 * sine(step / 2);
        // What rang before this sample is played: a hit starts at zero.
        let [x, y] = self.ring;
        let fall = c.level_fall;
        let next = fall * (x + c.excite * self.click - turn * y);
        self.ring = [next, fall * (y + turn * next)];
        knee(y)
    }

    /// The lowest and the highest of the next `samples` levels, zero
    /// included: what a column of `MORTAR`'s picture shows. Here rather
    /// than in the applet, and not inlined, so that the loop runs at this
    /// crate's speed (journal/D-038) while the applet, which draws a few
    /// hundred samples a tick, compiles for size.
    #[inline(never)]
    pub fn extremes(&mut self, samples: u32) -> (f32, f32) {
        let (mut low, mut high) = (0.0_f32, 0.0_f32);
        for _ in 0..samples {
            let level = self.next_level();
            low = low.min(level);
            high = high.max(level);
        }
        (low, high)
    }
}

/// The burst's next draw from `state`, a xorshift32, from −1 to 1.
#[inline]
fn draw(state: &mut u32) -> f32 {
    let mut x = *state;
    x ^= x << 13;
    x ^= x >> 17;
    x ^= x << 5;
    *state = x;
    #[expect(
        clippy::cast_possible_wrap,
        clippy::cast_precision_loss,
        reason = "a word read as a signed fraction: 24 bits of it are plenty"
    )]
    let signed = x as i32 as f32;
    signed / 2_147_483_648.0
}

impl Default for MortarVoice {
    fn default() -> Self {
        Self::new()
    }
}

/// `level` linear to [`KNEE`], rounded above it within one either way.
#[inline]
fn knee(level: f32) -> f32 {
    let linear = hold(level, -KNEE, KNEE);
    linear + KNEE_ROOM * tanh((level - linear) * KNEE_SCALE)
}
