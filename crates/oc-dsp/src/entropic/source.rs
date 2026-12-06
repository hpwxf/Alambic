//! What each program plays before its filter (journal/D-061), one sample
//! at a time, in `-1..=1`.
//!
//! The pink noise is Voss-McCartney's: random rows, each renewed half as
//! often as the one before, summed with a white sample, which gives three
//! decibels less per octave over as many octaves as rows; brown integrates
//! white with a leak (six less per octave); blue and violet are the
//! differences of pink and of white (three and six more per octave). Their
//! slopes hold whatever the rate, relative to it. All five are computed
//! from the same draws every sample, and the colour's slope mixes the two
//! named ones it lies between: an approximate slope between them, enough
//! for a noise, and no click as the slope moves.

use super::{FORMULAS, HALF_TURN, LaneCoefficients, OSCILLATORS, Program};
use crate::approx::sine;

/// Rows of the pink noise: its slope holds over as many octaves below the
/// rate, down to about 12 Hz at 48 kHz.
const PINK_ROWS: usize = 12;

/// What the pink rows' sum, plus a white sample, is multiplied by to stay
/// mostly within full scale: their standard deviation is about `sqrt(13 /
/// 3)` of a full-scale row, a third of it after this, and a row is
/// `2^15` at full scale.
const PINK_SCALE: f32 = 1.0 / (6.0 * 32_768.0);

/// A sixth: the six oscillators of `CLUSTER` and `SAWS` alike.
const SIXTH: f32 = 1.0 / 6.0;

/// One over `2^31`: a word read as a signed fraction of full scale.
const WORD: f32 = 1.0 / 2_147_483_648.0;

/// One lane's running state: its phases, its random state and what its
/// program holds from one sample to the next.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Source {
    random: u32,
    phases: [u32; OSCILLATORS],
    /// The level held or ringing (`S&H`, `DUST`), the brown noise's.
    level: f32,
    /// The level a smoothed sample and hold heads to; the colour held.
    target: f32,
    /// How far a walk has wandered from its frequency, as a ratio.
    walk: f32,
    register: u16,
    /// Counts the samples; its trailing zeros pick the pink row to renew.
    counter: u16,
    /// The pink noise's rows and their running sum.
    rows: [i16; PINK_ROWS],
    row_sum: i32,
    /// The samples the blue and the violet noises differentiate against:
    /// the last pink, the last white.
    previous: [f32; 2],
    /// `METAL`'s resonators, each its two integrators.
    bank: [[f32; 2]; OSCILLATORS],
    /// Samples left before `VELVET`'s next impulse, none when zero.
    countdown: u32,
    /// `BYTE`'s counter.
    t: u32,
}

impl Source {
    /// A lane at rest, its random state started from `seed` (zero is taken
    /// as one: xorshift never leaves zero).
    #[must_use]
    pub const fn new(seed: u32) -> Self {
        Self {
            random: if seed == 0 { 1 } else { seed },
            phases: [0; OSCILLATORS],
            level: 0.0,
            target: 0.0,
            walk: 0.0,
            register: 1,
            rows: [0; PINK_ROWS],
            row_sum: 0,
            counter: 0,
            previous: [0.0; 2],
            bank: [[0.0; 2]; OSCILLATORS],
            countdown: 0,
            t: 0,
        }
    }

    /// Takes new coefficients, keeping the phases, the random state and what
    /// the program holds: only a shift register longer than its new length
    /// is cut to it.
    pub fn apply(&mut self, coefficients: &LaneCoefficients) {
        if coefficients.program == Program::Lfsr {
            self.register &= coefficients.mask;
            if self.register == 0 {
                self.register = 1;
            }
        }
    }

    /// The phase of the first oscillator: what a test checks a change of
    /// coefficients keeps.
    #[must_use]
    pub const fn phase(&self) -> u32 {
        self.phases[0]
    }

    /// One sample of the program, in `-1..=1`.
    #[inline]
    pub fn next(&mut self, c: &LaneCoefficients) -> f32 {
        match c.program {
            Program::Cluster
            | Program::Saws
            | Program::Primes
            | Program::Ring
            | Program::CrossMod
            | Program::Fm => self.oscillators(c),
            Program::SampleHold | Program::Walk | Program::Lfsr | Program::Dust | Program::Grit => {
                self.chance(c)
            }
            Program::Color => self.colour(c),
            Program::Band | Program::Metal | Program::Chaos | Program::Velvet | Program::Byte => {
                self.textures(c)
            }
        }
    }

    /// One sample of a program of oscillators: `CLUSTER`, `SAWS`,
    /// `PRIMES`, `RING`, `XMOD`, `FM`.
    #[inline]
    fn oscillators(&mut self, c: &LaneCoefficients) -> f32 {
        match c.program {
            Program::Saws => {
                let phases = self.advance_all(c);
                let mut sum = 0.0;
                for phase in phases {
                    sum += saw(phase);
                }
                sum * SIXTH
            }
            Program::Ring => {
                let phases = self.advance_all(c);
                square(phases[0] ^ phases[1])
            }
            Program::CrossMod => {
                let [first, second] = [self.phases[0], self.phases[1]];
                // Each pushed by the other's half of the turn.
                self.phases[0] = first.wrapping_add(c.steps[half(second)]);
                self.phases[1] = second.wrapping_add(c.steps[2 + half(first)]);
                square(!(first ^ second))
            }
            Program::Fm => {
                let phases = self.advance_all(c);
                // The offset in turns, through `2^30` so that nearly two
                // turns either way fit an `i32`; a phase wraps by design.
                #[allow(clippy::cast_possible_truncation)]
                let offset = (c.amount * sine(phases[1]) * 1_073_741_824.0) as i32;
                #[allow(clippy::cast_sign_loss)]
                let offset = (offset as u32) << 2;
                sine(phases[0].wrapping_add(offset))
            }
            Program::Primes => {
                let phases = self.advance_all(c);
                // The first at full weight, each next faded in by its share
                // of the shape: `min(max(6 shape - i, 0), 1)`.
                let mut sum = square(phases[0]);
                let mut rank = 0.0;
                for &phase in &phases[1..] {
                    rank += 1.0;
                    #[allow(clippy::manual_clamp)]
                    // Two instructions, no flags moved (journal/D-039).
                    let weight = (c.amount - rank).max(0.0).min(1.0);
                    sum += square(phase) * weight;
                }
                sum * c.gain
            }
            // `CLUSTER`: six squares alike.
            _ => {
                let phases = self.advance_all(c);
                let mut sum = 0.0;
                for phase in phases {
                    sum += square(phase);
                }
                sum * SIXTH
            }
        }
    }

    /// One sample of a program that draws at random or counts: `S&H`,
    /// `WALK`, `LFSR`, `DUST`, `GRIT`.
    #[inline]
    fn chance(&mut self, c: &LaneCoefficients) -> f32 {
        match c.program {
            Program::SampleHold => {
                if self.advance_first(c.steps[0]) {
                    self.target = self.white();
                }
                self.level += (self.target - self.level) * c.amount;
                self.level
            }
            Program::Walk => {
                #[allow(clippy::cast_precision_loss)]
                // A step needs 24 bits, not 32.
                let step = c.steps[0] as f32 * (1.0 + self.walk);
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                // At least a quarter of the step, below a turn, saturating.
                let step = step as u32;
                let before = self.phases[0];
                if self.advance_first(step.min(HALF_TURN - 1)) {
                    // A quarter of the spread at most each period.
                    let stride = self.white() * c.amount * 0.5;
                    #[allow(clippy::manual_clamp)]
                    // Two instructions, no flags moved (journal/D-039).
                    let walk = (self.walk + stride).max(-c.amount).min(c.amount);
                    self.walk = walk;
                }
                square(before)
            }
            Program::Lfsr => {
                if self.advance_first(c.steps[0]) {
                    let out = self.register & 1;
                    self.register >>= 1;
                    self.register ^= c.taps & out.wrapping_neg();
                }
                bit_level(u32::from(self.register & 1))
            }
            Program::Dust => {
                if self.next_random() < c.steps[0] {
                    self.level = self.white();
                } else {
                    self.level *= c.amount;
                }
                self.level
            }
            // `GRIT`.
            _ => {
                if self.next_random() < c.steps[0] {
                    self.shaped(c)
                } else {
                    0.0
                }
            }
        }
    }

    /// One sample of the coloured noise: the five named colours from the
    /// same draws, the two the slope lies between mixed, held at the
    /// clock's ticks if it is held.
    #[inline]
    fn colour(&mut self, c: &LaneCoefficients) -> f32 {
        let white = self.shaped(c);
        let pink = self.pink();
        // Held at full scale, as the pink.
        #[allow(clippy::manual_clamp)]
        let brown = (self.level * c.amount + white * c.gain).max(-1.0).min(1.0);
        self.level = brown;
        let [last_pink, last_white] = self.previous;
        #[allow(clippy::manual_clamp)]
        // As the pink.
        let blue = ((pink - last_pink) * 2.0).max(-1.0).min(1.0);
        let violet = (white - last_white) * 0.5;
        self.previous = [pink, white];
        let colours = [brown, pink, white, blue, violet];
        let pair = usize::from(c.pair);
        let darker = colours.get(pair).copied().unwrap_or(white);
        let brighter = colours.get(pair + 1).copied().unwrap_or(white);
        let mixed = darker + (brighter - darker) * c.fade;
        if !c.held {
            return mixed;
        }
        if self.advance_first(c.steps[0]) {
            self.target = mixed;
        }
        self.target
    }

    /// One sample of `BAND`, `METAL`, `CHAOS`, `VELVET` or `BYTE`.
    #[inline]
    fn textures(&mut self, c: &LaneCoefficients) -> f32 {
        match c.program {
            Program::Band => {
                let white = self.white();
                self.level += (white - self.level) * c.amount;
                let carrier = sine(self.phases[0]);
                self.phases[0] = self.phases[0].wrapping_add(c.steps[0]);
                #[allow(clippy::manual_clamp)]
                // Two instructions, no flags moved (journal/D-039).
                let band = (self.level * carrier * c.gain).max(-1.0).min(1.0);
                band
            }
            Program::Metal => {
                let white = self.white();
                let mut sum = 0.0;
                for (state, &[g, a1]) in self.bank.iter_mut().zip(&c.bank) {
                    let [ic1, ic2] = *state;
                    let a2 = g * a1;
                    let v3 = white - ic2;
                    let band = a1 * ic1 + a2 * v3;
                    let low = ic2 + a2 * ic1 + g * a2 * v3;
                    *state = [2.0 * band - ic1, 2.0 * low - ic2];
                    sum += band;
                }
                // The bands at unit peak (`k v1`), brought to full scale.
                #[allow(clippy::manual_clamp)]
                let metal = (sum * c.amount * c.gain).max(-1.0).min(1.0);
                metal
            }
            Program::Chaos => {
                if self.advance_first(c.steps[0]) {
                    let x = self.target;
                    let next = c.amount * x * (1.0 - x);
                    // Out of the open interval, the map dies at zero or
                    // escapes: started again near the middle. Once a step.
                    self.target = if next > 0.0 && next < 1.0 {
                        next
                    } else {
                        0.5 + 0.25 * self.white()
                    };
                }
                self.target * 2.0 - 1.0
            }
            Program::Velvet => {
                if self.advance_first(c.steps[0]) {
                    // Somewhere in the period to come.
                    self.countdown = self.next_random() % c.steps[1].max(1) + 1;
                }
                if self.countdown == 0 {
                    return 0.0;
                }
                self.countdown -= 1;
                if self.countdown == 0 {
                    square(self.next_random())
                } else {
                    0.0
                }
            }
            // `BYTE`.
            _ => {
                if self.advance_first(c.steps[0]) {
                    self.t = self.t.wrapping_add(1);
                    let byte = bytebeat(c.pair, self.t) & 0xFF;
                    #[allow(clippy::cast_precision_loss)]
                    // A byte.
                    let level = byte as f32 / 127.5 - 1.0;
                    self.level = level;
                }
                self.level
            }
        }
    }

    /// A white draw shaped by the distribution: a uniform level, a
    /// Gaussian one (four uniforms summed, near one at three deviations) or
    /// a binary one (its sign), mixed as `c.dist` weighs them.
    #[inline]
    fn shaped(&mut self, c: &LaneCoefficients) -> f32 {
        let [uniform, gaussian, binary] = c.dist;
        let level = self.white();
        let mut shaped = uniform * level;
        if gaussian.to_bits() != 0 {
            let sum = level + self.white() + self.white() + self.white();
            #[allow(clippy::manual_clamp)]
            // Two instructions, no flags moved.
            let normal = (sum * 0.5).max(-1.0).min(1.0);
            shaped += gaussian * normal;
        }
        if binary.to_bits() != 0 {
            shaped += binary * f32::from_bits(1.0f32.to_bits() | (level.to_bits() & HALF_TURN));
        }
        shaped
    }

    /// The next pink sample: one row renewed, the rows summed with a white
    /// sample.
    fn pink(&mut self) -> f32 {
        self.counter = self.counter.wrapping_add(1);
        let row = self.counter.trailing_zeros() as usize;
        let fresh = self.white_row();
        if let Some(slot) = self.rows.get_mut(row) {
            self.row_sum += i32::from(fresh) - i32::from(*slot);
            *slot = fresh;
        }
        let white = self.white_row();
        #[allow(clippy::cast_precision_loss)]
        // Thirteen rows of sixteen bits: within 2^20.
        let sum = (self.row_sum + i32::from(white)) as f32;
        // `max` then `min`: two instructions, no flags moved
        // (journal/D-039); rare peaks only.
        #[allow(clippy::manual_clamp)]
        let pink = (sum * PINK_SCALE).max(-1.0).min(1.0);
        pink
    }

    /// The phases before advancing them all by their steps.
    #[inline]
    fn advance_all(&mut self, c: &LaneCoefficients) -> [u32; OSCILLATORS] {
        let phases = self.phases;
        for (phase, step) in self.phases.iter_mut().zip(c.steps) {
            *phase = phase.wrapping_add(step);
        }
        phases
    }

    /// Advances the first phase by `step`; whether it completed a period.
    #[inline]
    fn advance_first(&mut self, step: u32) -> bool {
        let (phase, wrapped) = self.phases[0].overflowing_add(step);
        self.phases[0] = phase;
        wrapped
    }

    /// The next random word: xorshift32, never zero.
    #[inline]
    fn next_random(&mut self) -> u32 {
        let mut x = self.random;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.random = x;
        x
    }

    /// A random level in `-1..1`.
    #[inline]
    fn white(&mut self) -> f32 {
        #[allow(clippy::cast_possible_wrap, clippy::cast_precision_loss)]
        // Read as a signed fraction of full scale.
        let level = self.next_random() as i32 as f32;
        level * WORD
    }

    /// A random level in `-2^15..2^15`, for the pink rows.
    #[inline]
    fn white_row(&mut self) -> i16 {
        #[allow(clippy::cast_possible_truncation)]
        // Its top sixteen bits, read as a signed level.
        let level = (self.next_random() >> 16) as u16;
        level.cast_signed()
    }
}

/// A square, up for the first half of the turn: the sign bit of one is the
/// phase's top bit, set by integers alone.
#[inline]
fn square(phase: u32) -> f32 {
    f32::from_bits(1.0f32.to_bits() | (phase & HALF_TURN))
}

/// A sawtooth from 0 rising to full scale at half a turn, jumping to
/// minus full scale, rising again to 0.
#[inline]
fn saw(phase: u32) -> f32 {
    #[allow(clippy::cast_possible_wrap, clippy::cast_precision_loss)]
    // Read as a signed fraction of the turn.
    let level = phase as i32 as f32;
    level * WORD
}

/// The half of the turn `phase` is in: 0 for the first, where a square is
/// high, 1 for the second.
#[inline]
fn half(phase: u32) -> usize {
    (phase >> 31) as usize
}

/// `BYTE`'s formula `formula` of the counter `t`: classics of the bytebeat,
/// whose low byte is the level.
fn bytebeat(formula: u8, t: u32) -> u32 {
    match formula % FORMULAS {
        0 => t.wrapping_mul((t >> 5) | (t >> 8)),
        1 => t.wrapping_mul((t >> 11) & (t >> 8) & 0x7B & (t >> 3)),
        2 => (t.wrapping_mul(5) & (t >> 7)) | (t.wrapping_mul(3) & (t >> 10)),
        3 => t.wrapping_mul(((t >> 12) | (t >> 8)) & 63 & (t >> 4)),
        4 => (t ^ (t >> 4)).wrapping_mul((t >> 8) & 0x15),
        5 => t.wrapping_mul(((t >> 9) | (t >> 13)) & 0x19 & (t >> 6)),
        6 => ((t >> 6) | t | (t >> ((t >> 16) % 32))).wrapping_mul(10) + ((t >> 11) & 7),
        _ => (t.wrapping_mul(t >> 10 & 7)) | (t >> 4),
    }
}

/// Full scale for a set bit, minus full scale for a clear one.
#[inline]
fn bit_level(bit: u32) -> f32 {
    square((bit ^ 1) << 31)
}
