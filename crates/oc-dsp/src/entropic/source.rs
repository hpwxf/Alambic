//! What each program plays before its filter (journal/D-061), one sample
//! at a time, in `-1..=1`.
//!
//! A lane's running state is a variant per family of programs, as its
//! coefficients are ([`super::kind`]): the room of the largest, not of all
//! of them together. A change of family starts its state afresh; a change
//! of program within a family, or of parameters, keeps it, so a moving
//! control never clicks. What a program inherits is brought within its own
//! bounds as its coefficients are applied: a `WALK` takes the level a
//! `BYTE` left as how far it has wandered, held to its spread, never as a
//! pitch it cannot leave.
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

use super::kind::{Colour, Dist, Kind};
use super::{FORMULAS, HALF_TURN, LaneCoefficients, OSCILLATORS};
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

/// Where the sum of four uniform quarter-words (each `-2^29..2^29`, the
/// sum `-2^31..2^31`) reaches full scale: ten thirds of `2^29`, rounded to
/// a value `f32` holds exactly. A Gaussian of 0.35 of full scale, about
/// 4.4 dB under a uniform draw, full scale at 2.9 deviations: about one
/// draw in a thousand (`2 (1/3)^4 / 24`) is held there. Twice as wide, as
/// loud as a uniform, a twelfth would be: two spikes on the histogram.
/// Twice as narrow, never held, but 6 dB quieter: this lies between, the
/// user's choice.
const GAUSS_LIMIT: i32 = 1_789_569_664;

/// What brings the four quarter-words' sum to full scale at
/// [`GAUSS_LIMIT`]: three tenths of a uniform word's `2^29`.
const GAUSS_SCALE: f32 = 0.3 / 536_870_912.0;

#[expect(
    clippy::cast_precision_loss,
    reason = "exact: a multiple of 128 below 2^31"
)]
const _: () = assert!(GAUSS_LIMIT as f32 * GAUSS_SCALE <= 1.0, "within full scale");

/// Steps of `CHAOS` between two nudges of its last bits: far shorter than
/// the cycles `f32` falls into, a power of two so that the count is masked.
const CHAOS_NUDGE: u32 = 256;

/// The `r` where the logistic map's period doubling ends and chaos begins
/// (Feigenbaum's point): below it, its cycles are its own, never nudged.
const CHAOS_ONSET: f32 = 3.569_946;

/// The random state: a 32-bit xorshift, never zero.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Random(u32);

impl Random {
    /// The next word.
    #[inline]
    fn word(&mut self) -> u32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        x
    }

    /// A level in `-1..1`.
    #[inline]
    fn white(&mut self) -> f32 {
        #[expect(
            clippy::cast_possible_wrap,
            clippy::cast_precision_loss,
            reason = "read as a signed fraction of full scale"
        )]
        let level = self.word() as i32 as f32;
        level * WORD
    }

    /// A level in `-2^15..2^15`, for the pink rows.
    #[inline]
    fn row(&mut self) -> i16 {
        // Its top sixteen bits, read as a signed level.
        let level = (self.word() >> 16) as u16;
        level.cast_signed()
    }

    /// A draw shaped by the distribution: a uniform level, a Gaussian one
    /// or a binary one (its sign), mixed as `dist` weighs them.
    ///
    /// The Gaussian is four uniforms summed, in integers, held at
    /// [`GAUSS_LIMIT`] and brought to full scale there: see that constant
    /// for its spread and how rarely it is held.
    #[inline]
    fn shaped(&mut self, dist: Dist) -> f32 {
        let [uniform, gaussian, binary] = dist.0;
        let word = self.word();
        #[expect(
            clippy::cast_possible_wrap,
            clippy::cast_precision_loss,
            reason = "read as a signed fraction of full scale"
        )]
        let level = word as i32 as f32 * WORD;
        let mut shaped = uniform * level;
        if gaussian.to_bits() != 0 {
            // A quarter of each word, so that four sum within an `i32`.
            let quarter = |word: u32| word.cast_signed() >> 2;
            let sum =
                quarter(word) + quarter(self.word()) + quarter(self.word()) + quarter(self.word());
            // Held in integers: no floating-point comparison (journal/D-061).
            #[expect(clippy::cast_precision_loss, reason = "a level: 24 bits are plenty")]
            let normal = sum.clamp(-GAUSS_LIMIT, GAUSS_LIMIT) as f32 * GAUSS_SCALE;
            shaped += gaussian * normal;
        }
        if binary.to_bits() != 0 {
            shaped += binary * f32::from_bits(1.0f32.to_bits() | (level.to_bits() & HALF_TURN));
        }
        shaped
    }
}

/// The colour's running state: its five noises' memories and its hold.
#[derive(Debug, Clone, Copy, PartialEq)]
struct ColourState {
    /// The sample and hold's phase, and the level held.
    phase: u32,
    held: f32,
    /// The pink noise's rows, their running sum, and the count of samples
    /// whose trailing zeros pick the row to renew.
    rows: [i16; PINK_ROWS],
    row_sum: i32,
    counter: u16,
    /// The brown noise's integrator.
    brown: f32,
    /// The last pink and the last white, which the blue and the violet
    /// differentiate against.
    previous: [f32; 2],
}

impl ColourState {
    /// At rest.
    const NEW: Self = Self {
        phase: 0,
        held: 0.0,
        rows: [0; PINK_ROWS],
        row_sum: 0,
        counter: 0,
        brown: 0.0,
        previous: [0.0; 2],
    };

    /// One sample: the five named colours from the same draws, the two the
    /// slope lies between mixed, held at the clock's ticks if it is held.
    #[inline]
    fn next(&mut self, random: &mut Random, c: &Colour) -> f32 {
        let white = random.shaped(c.dist);
        let pink = self.pink(random);
        #[expect(
            clippy::manual_clamp,
            reason = "held at full scale by `max` then `min`: two instructions, no flags moved (journal/D-039)"
        )]
        let brown = (self.brown * c.leak + white * c.gain).max(-1.0).min(1.0);
        self.brown = brown;
        let [last_pink, last_white] = self.previous;
        #[expect(
            clippy::manual_clamp,
            reason = "held at full scale by `max` then `min`: two instructions, no flags moved (journal/D-039)"
        )]
        let blue = ((pink - last_pink) * 2.0).max(-1.0).min(1.0);
        let violet = (white - last_white) * 0.5;
        self.previous = [pink, white];
        let colours = [brown, pink, white, blue, violet];
        let pair = usize::from(c.pair);
        let darker = colours.get(pair).copied().unwrap_or(white);
        let brighter = colours.get(pair + 1).copied().unwrap_or(white);
        let mixed = darker + (brighter - darker) * c.fade;
        let Some(step) = c.held else {
            return mixed;
        };
        if advance(&mut self.phase, step) {
            self.held = mixed;
        }
        self.held
    }

    /// The next pink sample: one row renewed, the rows summed with a white
    /// sample.
    fn pink(&mut self, random: &mut Random) -> f32 {
        self.counter = self.counter.wrapping_add(1);
        let row = self.counter.trailing_zeros() as usize;
        let fresh = random.row();
        if let Some(slot) = self.rows.get_mut(row) {
            self.row_sum += i32::from(fresh) - i32::from(*slot);
            *slot = fresh;
        }
        let white = random.row();
        #[expect(
            clippy::cast_precision_loss,
            reason = "thirteen rows of sixteen bits: within 2^20"
        )]
        let sum = (self.row_sum + i32::from(white)) as f32;
        #[expect(
            clippy::manual_clamp,
            reason = "`max` then `min`: two instructions, no flags moved (journal/D-039); rare peaks only"
        )]
        let pink = (sum * PINK_SCALE).max(-1.0).min(1.0);
        pink
    }
}

/// A clocked program's running state: its clock's phase, a level, where it
/// heads, and a count. `S&H` uses the level and where it heads, `DUST` the
/// level, `CHAOS` the map's `x` where it heads and its steps as the count,
/// `WALK` the level as how far it has wandered, `BYTE` the level and its
/// counter, `VELVET` the count of samples before its impulse, `LFSR` its
/// register as the count. The programs share it: `Source::apply` brings
/// what one left within the next one's bounds.
#[derive(Debug, Clone, Copy, PartialEq)]
struct ClockState {
    phase: u32,
    level: f32,
    target: f32,
    count: u32,
}

impl ClockState {
    /// At rest, its count `count`.
    const fn new(count: u32) -> Self {
        Self {
            phase: 0,
            level: 0.0,
            target: 0.0,
            count,
        }
    }

    /// One sample of the clocked program `kind`.
    #[inline]
    fn next(&mut self, random: &mut Random, kind: &Kind) -> f32 {
        match kind {
            Kind::SampleHold(clock) => {
                if advance(&mut self.phase, clock.step) {
                    self.target = random.white();
                }
                self.level += (self.target - self.level) * clock.amount;
                self.level
            }
            Kind::Walk(clock) => {
                // Within the spread: `Source::apply` holds it there.
                #[expect(clippy::cast_precision_loss, reason = "a step needs 24 bits, not 32")]
                let step = clock.step as f32 * (1.0 + self.level);
                #[expect(
                    clippy::cast_possible_truncation,
                    clippy::cast_sign_loss,
                    reason = "at least a quarter of the step, below a turn, saturating"
                )]
                let step = step as u32;
                let before = self.phase;
                if advance(&mut self.phase, step.min(HALF_TURN - 1)) {
                    // A quarter of the spread at most each period.
                    let stride = random.white() * clock.amount * 0.5;
                    // Two instructions, no flags moved (journal/D-039).
                    let walk = (self.level + stride).max(-clock.amount).min(clock.amount);
                    self.level = walk;
                }
                square(before)
            }
            Kind::Lfsr(register) => {
                if advance(&mut self.phase, register.step) {
                    let out = self.count & 1;
                    self.count >>= 1;
                    self.count ^= u32::from(register.taps) & out.wrapping_neg();
                }
                bit_level(self.count & 1)
            }
            Kind::Dust(clock) => {
                if random.word() < clock.step {
                    self.level = random.white();
                } else {
                    self.level *= clock.amount;
                }
                self.level
            }
            Kind::Chaos(clock) => {
                if advance(&mut self.phase, clock.step) {
                    let x = self.target;
                    let next = clock.amount * x * (1.0 - x);
                    // Out of the open interval, the map dies at zero or
                    // escapes: started again near the middle. Once a step.
                    let mut next = if next > 0.0 && next < 1.0 {
                        next
                    } else {
                        0.5 + 0.25 * random.white()
                    };
                    // In `f32` the chaotic map falls into cycles of a few
                    // thousand steps, heard as a pattern repeating several
                    // times a second: its last bits drawn again every
                    // `CHAOS_NUDGE` steps, a millionth at most, keep it off
                    // them. Below `CHAOS_ONSET` the cycles are the map's
                    // own, left alone; `r` is positive, so its bits
                    // compare as it does, with no floating-point flags.
                    // The exponent is kept: still within `0..1`.
                    self.count = self.count.wrapping_add(1);
                    if self.count.is_multiple_of(CHAOS_NUDGE)
                        && clock.amount.to_bits() > CHAOS_ONSET.to_bits()
                    {
                        next = f32::from_bits(next.to_bits() ^ (random.word() >> 28 | 1));
                    }
                    self.target = next;
                }
                self.target * 2.0 - 1.0
            }
            Kind::Velvet(velvet) => {
                if advance(&mut self.phase, velvet.step) {
                    // Somewhere in the period to come.
                    self.count = random.word() % velvet.period.max(1) + 1;
                }
                if self.count == 0 {
                    return 0.0;
                }
                self.count -= 1;
                if self.count == 0 {
                    square(random.word())
                } else {
                    0.0
                }
            }
            Kind::Byte(byte) => {
                if advance(&mut self.phase, byte.step) {
                    self.count = self.count.wrapping_add(1);
                    let value = bytebeat(byte.formula, self.count) & 0xFF;
                    #[expect(clippy::cast_precision_loss, reason = "a byte")]
                    let value = value as f32 / 127.5 - 1.0;
                    self.level = value;
                }
                self.level
            }
            _ => 0.0,
        }
    }
}

/// A lane's running state, a variant per family of programs.
#[derive(Debug, Clone, Copy, PartialEq)]
enum State {
    /// The phases of `CLUSTER`, `SAWS`, `PRIMES`, `RING`, `XMOD`, `FM`.
    Oscillators([u32; OSCILLATORS]),
    /// `S&H`, `WALK`, `LFSR`, `DUST`, `CHAOS`, `VELVET`, `BYTE`.
    Clocked(ClockState),
    /// `GRIT`: nothing kept.
    Grit,
    /// `COLOR`.
    Colour(ColourState),
    /// `BAND`: its carrier's phase and its low-pass.
    Band { phase: u32, level: f32 },
    /// `METAL`: each resonator's two integrators.
    Metal([[f32; 2]; OSCILLATORS]),
}

impl State {
    /// A fresh state for the program `kind` is.
    const fn of(kind: &Kind) -> Self {
        match kind {
            Kind::Cluster(_)
            | Kind::Saws(_)
            | Kind::Primes(_)
            | Kind::Ring(_)
            | Kind::CrossMod(_)
            | Kind::Fm(_) => Self::Oscillators([0; OSCILLATORS]),
            // A shift register is never all zeros.
            Kind::Lfsr(_) => Self::Clocked(ClockState::new(1)),
            Kind::SampleHold(_)
            | Kind::Walk(_)
            | Kind::Dust(_)
            | Kind::Chaos(_)
            | Kind::Velvet(_)
            | Kind::Byte(_) => Self::Clocked(ClockState::new(0)),
            Kind::Grit(_) => Self::Grit,
            Kind::Color(_) => Self::Colour(ColourState::NEW),
            Kind::Band(_) => Self::Band {
                phase: 0,
                level: 0.0,
            },
            Kind::Metal(_) => Self::Metal([[0.0; 2]; OSCILLATORS]),
        }
    }

    /// Whether it is the state of `kind`'s family.
    const fn fits(&self, kind: &Kind) -> bool {
        matches!(
            (self, kind),
            (
                Self::Oscillators(_),
                Kind::Cluster(_)
                    | Kind::Saws(_)
                    | Kind::Primes(_)
                    | Kind::Ring(_)
                    | Kind::CrossMod(_)
                    | Kind::Fm(_)
            ) | (
                Self::Clocked(_),
                Kind::SampleHold(_)
                    | Kind::Walk(_)
                    | Kind::Lfsr(_)
                    | Kind::Dust(_)
                    | Kind::Chaos(_)
                    | Kind::Velvet(_)
                    | Kind::Byte(_)
            ) | (Self::Grit, Kind::Grit(_))
                | (Self::Colour(_), Kind::Color(_))
                | (Self::Band { .. }, Kind::Band(_))
                | (Self::Metal(_), Kind::Metal(_))
        )
    }
}

/// One lane's running state: its random state and its program's.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Source {
    random: Random,
    state: State,
}

impl Source {
    /// A lane at rest, its random state started from `seed` (zero is taken
    /// as one: xorshift never leaves zero).
    #[must_use]
    pub const fn new(seed: u32) -> Self {
        Self {
            random: Random(if seed == 0 { 1 } else { seed }),
            state: State::Grit,
        }
    }

    /// Starts again from `seed`, the state of `coefficients`' program
    /// fresh: what a loop does at each turn.
    pub fn restart(&mut self, seed: u32, coefficients: &LaneCoefficients) {
        *self = Self::new(seed);
        self.state = State::of(&coefficients.kind);
    }

    /// Takes new coefficients: the same family keeps its state, phases,
    /// draws and memories, each brought within the new program's bounds
    /// here rather than per sample: a shift register longer than its new
    /// length is cut to it, and a `WALK`'s level held to its spread
    /// (`BYTE`'s minus full scale would stop its clock, a level beyond a
    /// narrower spread stretch its period); another family starts afresh.
    pub fn apply(&mut self, coefficients: &LaneCoefficients) {
        if !self.state.fits(&coefficients.kind) {
            self.state = State::of(&coefficients.kind);
        }
        let State::Clocked(state) = &mut self.state else {
            return;
        };
        match &coefficients.kind {
            Kind::Lfsr(register) => {
                state.count &= u32::from(register.mask);
                if state.count == 0 {
                    state.count = 1;
                }
            }
            Kind::Walk(clock) => state.level = state.level.clamp(-clock.amount, clock.amount),
            _ => {}
        }
    }

    /// The phase of the first oscillator or of the clock: what a test
    /// checks a change of coefficients keeps.
    #[must_use]
    pub const fn phase(&self) -> u32 {
        match &self.state {
            State::Oscillators(phases) => phases[0],
            State::Clocked(clock) => clock.phase,
            State::Band { phase, .. } => *phase,
            State::Colour(colour) => colour.phase,
            State::Grit | State::Metal(_) => 0,
        }
    }

    /// One sample of the program, in `-1..=1`. A state that does not fit
    /// the program (coefficients never applied) is started afresh, this
    /// sample silent.
    #[inline]
    pub fn next(&mut self, c: &LaneCoefficients) -> f32 {
        let random = &mut self.random;
        match (&mut self.state, &c.kind) {
            (State::Oscillators(phases), kind) => oscillators(phases, kind),
            (State::Clocked(clock), kind) => clock.next(random, kind),
            (State::Grit, Kind::Grit(grit)) => {
                if random.word() < grit.chance {
                    random.shaped(grit.dist)
                } else {
                    0.0
                }
            }
            (State::Colour(colour), Kind::Color(c)) => colour.next(random, c),
            (State::Band { phase, level }, Kind::Band(band)) => {
                *level += (random.white() - *level) * band.coefficient;
                let carrier = sine(*phase);
                *phase = phase.wrapping_add(band.step);
                #[expect(
                    clippy::manual_clamp,
                    reason = "two instructions, no flags moved (journal/D-039)"
                )]
                let band = (*level * carrier * band.gain).max(-1.0).min(1.0);
                band
            }
            (State::Metal(states), Kind::Metal(metal)) => {
                let white = random.white();
                let mut sum = 0.0;
                for (state, &[g, a1]) in states.iter_mut().zip(&metal.bank) {
                    let [ic1, ic2] = *state;
                    let a2 = g * a1;
                    let v3 = white - ic2;
                    let band = a1 * ic1 + a2 * v3;
                    let low = ic2 + a2 * ic1 + g * a2 * v3;
                    *state = [2.0 * band - ic1, 2.0 * low - ic2];
                    sum += band;
                }
                #[expect(
                    clippy::manual_clamp,
                    reason = "the bands at unit peak (`k v1`), brought to full scale"
                )]
                let metal = (sum * metal.damping * metal.gain).max(-1.0).min(1.0);
                metal
            }
            (state, kind) => {
                *state = State::of(kind);
                0.0
            }
        }
    }
}

/// One sample of a program of oscillators: `CLUSTER`, `SAWS`, `PRIMES`,
/// `RING`, `XMOD`, `FM`.
#[inline]
fn oscillators(phases: &mut [u32; OSCILLATORS], kind: &Kind) -> f32 {
    match kind {
        Kind::Cluster(steps) => {
            let mut sum = 0.0;
            for phase in advance_all(phases, steps) {
                sum += square(phase);
            }
            sum * SIXTH
        }
        Kind::Saws(steps) => {
            let mut sum = 0.0;
            for phase in advance_all(phases, steps) {
                sum += saw(phase);
            }
            sum * SIXTH
        }
        Kind::Primes(primes) => {
            let before = advance_all(phases, &primes.steps);
            // The first at full weight, each next faded in by its share of
            // the shape: `min(max(6 shape - i, 0), 1)`.
            let mut sum = square(before[0]);
            let mut rank = 0.0;
            for &phase in &before[1..] {
                rank += 1.0;
                #[expect(
                    clippy::manual_clamp,
                    reason = "two instructions, no flags moved (journal/D-039)"
                )]
                let weight = (primes.six_shape - rank).max(0.0).min(1.0);
                sum += square(phase) * weight;
            }
            sum * primes.gain
        }
        Kind::Ring([first, second]) => {
            let before = [phases[0], phases[1]];
            phases[0] = before[0].wrapping_add(*first);
            phases[1] = before[1].wrapping_add(*second);
            square(before[0] ^ before[1])
        }
        Kind::CrossMod([first, second]) => {
            let [a, b] = [phases[0], phases[1]];
            // Each pushed by the other's half of the turn.
            phases[0] = a.wrapping_add(first[half(b)]);
            phases[1] = b.wrapping_add(second[half(a)]);
            square(!(a ^ b))
        }
        Kind::Fm(fm) => {
            let [carrier, modulator] = [phases[0], phases[1]];
            phases[0] = carrier.wrapping_add(fm.carrier);
            phases[1] = modulator.wrapping_add(fm.modulator);
            #[expect(
                clippy::cast_possible_truncation,
                reason = "the offset in turns, through `2^30` so that nearly two turns either way fit an `i32`; a phase wraps by design"
            )]
            let offset = (fm.index * sine(modulator) * 1_073_741_824.0) as i32;
            #[expect(
                clippy::cast_sign_loss,
                reason = "the offset's bits, used as a phase: it wraps by design"
            )]
            let offset = (offset as u32) << 2;
            sine(carrier.wrapping_add(offset))
        }
        _ => 0.0,
    }
}

/// The phases before advancing them all by their steps.
#[inline]
fn advance_all(phases: &mut [u32; OSCILLATORS], steps: &[u32; OSCILLATORS]) -> [u32; OSCILLATORS] {
    let before = *phases;
    for (phase, step) in phases.iter_mut().zip(steps) {
        *phase = phase.wrapping_add(*step);
    }
    before
}

/// Advances `phase` by `step`; whether it completed a period.
#[inline]
fn advance(phase: &mut u32, step: u32) -> bool {
    let (next, wrapped) = phase.overflowing_add(step);
    *phase = next;
    wrapped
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
        _ => (t.wrapping_mul((t >> 10) & 7)) | (t >> 4),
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
    #[expect(
        clippy::cast_possible_wrap,
        clippy::cast_precision_loss,
        reason = "read as a signed fraction of the turn"
    )]
    let level = phase as i32 as f32;
    level * WORD
}

/// The half of the turn `phase` is in: 0 for the first, where a square is
/// high, 1 for the second.
#[inline]
fn half(phase: u32) -> usize {
    (phase >> 31) as usize
}

/// Full scale for a set bit, minus full scale for a clear one.
#[inline]
fn bit_level(bit: u32) -> f32 {
    square((bit ^ 1) << 31)
}
