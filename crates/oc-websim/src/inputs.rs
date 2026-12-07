//! What drives the inputs when no hand does: a low-frequency oscillator per
//! CV input, a clock per trigger input (journal/D-064).
//!
//! The generators are evaluated once a tick, the rate the engine reads its
//! inputs at, and their levels reach the module as simulator events: a
//! recording replays them, and the module cannot tell them from a hand. They
//! belong to the page, not to the module, which is why they live here rather
//! than in `oc-core`.

use oc_core::engine::TICK_RATE_HZ;
use oc_core::platform::MilliVolts;

/// The fastest generator, in millihertz: half the tick rate, above which a
/// cycle would fall between two ticks.
pub const MAX_MILLIHERTZ: u32 = TICK_RATE_HZ * 1_000 / 2;

/// A low-frequency oscillator's waveform.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    /// A sine.
    Sine,
    /// A triangle, from its lowest point.
    Triangle,
    /// A rising sawtooth.
    Saw,
    /// A square, high for the first half of the cycle.
    Square,
    /// A random level, held for a cycle (sample and hold).
    Random,
}

impl Shape {
    /// Every shape, in the order of [`Self::from_index`].
    pub const ALL: [Self; 5] = [
        Self::Sine,
        Self::Triangle,
        Self::Saw,
        Self::Square,
        Self::Random,
    ];

    /// The shape at `index` in [`Self::ALL`], the page's numbering.
    #[must_use]
    pub fn from_index(index: u32) -> Option<Self> {
        Self::ALL.get(usize::try_from(index).ok()?).copied()
    }
}

/// A low-frequency oscillator's settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Lfo {
    /// The waveform.
    pub shape: Shape,
    /// The rate, in millihertz, up to [`MAX_MILLIHERTZ`].
    pub millihertz: u32,
    /// Half the swing, from the offset to a peak.
    pub amplitude: MilliVolts,
    /// The level at the middle of the swing.
    pub offset: MilliVolts,
}

/// A clock's settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Clock {
    /// The tempo, in tenths of a beat per minute: one pulse a beat.
    pub decibpm: u32,
    /// How much of the period the pulse stays high, in percent; at least
    /// one tick whatever the value, so no pulse falls between two ticks.
    pub width_percent: u32,
}

/// What drives a CV input.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CvSource {
    /// A level set by hand: the page's slider.
    Hand(MilliVolts),
    /// A low-frequency oscillator.
    Lfo(Lfo),
}

/// What drives a trigger input.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TriggerSource {
    /// The page's buttons, through the simulator's pulses and gates.
    Hand,
    /// A clock.
    Clock(Clock),
}

/// A position in a cycle, a full turn over the range of a `u32`, so that it
/// wraps by itself.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Phase(u32);

impl Phase {
    /// Moves on by `increment`, saying whether a cycle ended.
    const fn advance(&mut self, increment: u32) -> bool {
        let (next, wrapped) = self.0.overflowing_add(increment);
        self.0 = next;
        wrapped
    }

    /// The position as a fraction of the cycle, in `[0, 1)`.
    #[expect(
        clippy::cast_precision_loss,
        reason = "a waveform's position needs no more than f32's 24 bits"
    )]
    fn fraction(self) -> f32 {
        self.0 as f32 / 4_294_967_296.0
    }
}

/// The phase increment a tick for a rate in millihertz.
fn increment(millihertz: u32) -> u32 {
    let millihertz = u64::from(millihertz.min(MAX_MILLIHERTZ));
    let ticks = u64::from(TICK_RATE_HZ) * 1_000;
    // Rounded, so that a period of a whole number of ticks wraps on its
    // tick rather than one late.
    let per_tick = ((millihertz << 32) + ticks / 2) / ticks;
    // At most half a turn, by the clamp above.
    u32::try_from(per_tick).unwrap_or(u32::MAX)
}

/// A small, fixed sequence of random numbers (xorshift): the same run
/// replays the same levels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Noise(u32);

impl Noise {
    /// The next number, as a fraction in `[-1, 1]`.
    #[expect(
        clippy::cast_precision_loss,
        reason = "a random level needs no more than f32's 24 bits"
    )]
    fn next_unit(&mut self) -> f32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        (x as f32 / 2_147_483_648.0) - 1.0
    }
}

/// One CV input's generator and its state.
#[derive(Debug, Clone, Copy, PartialEq)]
struct CvInput {
    source: CvSource,
    phase: Phase,
    noise: Noise,
    /// The random shape's level, held for a cycle.
    held: f32,
}

impl CvInput {
    const fn new(seed: u32) -> Self {
        Self {
            source: CvSource::Hand(0),
            phase: Phase(0),
            noise: Noise(seed),
            held: 0.0,
        }
    }

    /// The level for this tick, the generator moved on.
    fn level(&mut self) -> MilliVolts {
        let lfo = match self.source {
            CvSource::Hand(level) => return level,
            CvSource::Lfo(lfo) => lfo,
        };
        let at = self.phase.fraction();
        let unit = match lfo.shape {
            Shape::Sine => (at * core::f32::consts::TAU).sin(),
            Shape::Triangle => 1.0 - 4.0 * (at - 0.5).abs(),
            Shape::Saw => 2.0 * at - 1.0,
            Shape::Square => {
                if at < 0.5 {
                    1.0
                } else {
                    -1.0
                }
            }
            Shape::Random => self.held,
        };
        if self.phase.advance(increment(lfo.millihertz)) {
            self.held = self.noise.next_unit();
        }
        #[expect(
            clippy::cast_precision_loss,
            clippy::cast_possible_truncation,
            reason = "an amplitude of a few volts, in millivolts, is exact in f32 \
                      and the product stays within it"
        )]
        let swing = (unit * lfo.amplitude as f32).round() as MilliVolts;
        lfo.offset.saturating_add(swing)
    }
}

/// One trigger input's generator and its state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct TriggerInput {
    source: TriggerSource,
    phase: Phase,
}

impl TriggerInput {
    /// The level for this tick, `None` when the hand drives the input; the
    /// generator moved on.
    fn level(&mut self) -> Option<bool> {
        let TriggerSource::Clock(clock) = self.source else {
            return None;
        };
        // A beat a minute is 1/60 Hz: 1000/60 mHz a beat, 100/60 a tenth.
        let millihertz = u32::try_from(u64::from(clock.decibpm) * 100 / 60).unwrap_or(u32::MAX);
        let step = increment(millihertz);
        let width = u64::from(clock.width_percent.min(100)) * (1 << 32) / 100;
        // At least one tick high: right after the wrap, the phase is below
        // the increment.
        let high = u64::from(self.phase.0) < width.max(u64::from(step));
        self.phase.advance(step);
        Some(high)
    }
}

/// The generators of the four CV and four trigger inputs.
#[derive(Debug, Clone, PartialEq)]
pub struct Inputs {
    cv: [CvInput; 4],
    triggers: [TriggerInput; 4],
}

impl Inputs {
    /// Every input in the hand's, the CV inputs at 0 V.
    #[must_use]
    pub const fn new() -> Self {
        let trigger = TriggerInput {
            source: TriggerSource::Hand,
            phase: Phase(0),
        };
        Self {
            cv: [
                CvInput::new(0x9E37_79B9),
                CvInput::new(0x85EB_CA6B),
                CvInput::new(0xC2B2_AE35),
                CvInput::new(0x27D4_EB2F),
            ],
            triggers: [trigger; 4],
        }
    }

    /// Sets what drives CV input `channel`. A generator keeps its phase, so
    /// a change of rate or depth does not jump. An index outside `0..4` is
    /// ignored.
    pub fn set_cv(&mut self, channel: usize, source: CvSource) {
        if let Some(input) = self.cv.get_mut(channel) {
            input.source = source;
        }
    }

    /// Sets what drives trigger input `channel`; a new clock starts on a
    /// beat. An index outside `0..4` is ignored.
    pub fn set_trigger(&mut self, channel: usize, source: TriggerSource) {
        if let Some(input) = self.triggers.get_mut(channel) {
            if input.source == TriggerSource::Hand && source != TriggerSource::Hand {
                input.phase = Phase(0);
            }
            input.source = source;
        }
    }

    /// What drives trigger input `channel`.
    #[must_use]
    pub fn trigger_source(&self, channel: usize) -> Option<TriggerSource> {
        self.triggers.get(channel).map(|input| input.source)
    }

    /// Every input's level for this tick, the generators moved on: the CV
    /// levels, and the trigger levels the generators set (`None` for those
    /// the hand drives).
    pub fn tick(&mut self) -> ([MilliVolts; 4], [Option<bool>; 4]) {
        (
            self.cv.each_mut().map(CvInput::level),
            self.triggers.each_mut().map(TriggerInput::level),
        )
    }
}

impl Default for Inputs {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::{Clock, CvSource, Inputs, Lfo, Shape, TriggerSource};

    fn run_cv(inputs: &mut Inputs, ticks: usize) -> Vec<i32> {
        (0..ticks).map(|_| inputs.tick().0[0]).collect()
    }

    #[test]
    fn a_hand_level_is_held() {
        let mut inputs = Inputs::new();
        inputs.set_cv(0, CvSource::Hand(-1_234));
        assert!(run_cv(&mut inputs, 10).iter().all(|&level| level == -1_234));
    }

    #[test]
    fn a_sine_at_one_hertz_swings_around_its_offset_once_a_second() {
        let mut inputs = Inputs::new();
        inputs.set_cv(
            0,
            CvSource::Lfo(Lfo {
                shape: Shape::Sine,
                millihertz: 1_000,
                amplitude: 2_000,
                offset: 500,
            }),
        );
        let levels = run_cv(&mut inputs, 2_000);
        assert_eq!(levels[0], 500);
        assert_eq!(levels[250], 2_500);
        assert_eq!(levels[750], -1_500);
        assert_eq!(levels[1_000], 500);
        assert_eq!(levels[1_250], 2_500);
        assert_eq!(*levels.iter().max().unwrap(), 2_500);
        assert_eq!(*levels.iter().min().unwrap(), -1_500);
    }

    #[test]
    fn the_shapes_reach_their_extremes() {
        for shape in Shape::ALL {
            let mut inputs = Inputs::new();
            inputs.set_cv(
                0,
                CvSource::Lfo(Lfo {
                    shape,
                    millihertz: 10_000,
                    amplitude: 1_000,
                    offset: 0,
                }),
            );
            let levels = run_cv(&mut inputs, 1_000);
            let (low, high) = (*levels.iter().min().unwrap(), *levels.iter().max().unwrap());
            assert!(low >= -1_000 && high <= 1_000, "{shape:?}: {low}..{high}");
            if shape == Shape::Random {
                assert!(high - low > 500, "the random levels must move");
            } else {
                assert!(low <= -950 && high >= 950, "{shape:?}: {low}..{high}");
            }
        }
    }

    #[test]
    fn a_clock_at_120_bpm_pulses_every_half_second_for_its_width() {
        let mut inputs = Inputs::new();
        inputs.set_trigger(
            1,
            TriggerSource::Clock(Clock {
                decibpm: 1_200,
                width_percent: 10,
            }),
        );
        let levels: Vec<bool> = (0..2_000)
            .map(|_| inputs.tick().1[1].expect("a clock drives it"))
            .collect();
        let rises: Vec<usize> = (1..levels.len())
            .filter(|&tick| levels[tick] && !levels[tick - 1])
            .collect();
        assert!(levels[0], "a new clock starts on a beat");
        assert_eq!(rises, [500, 1_000, 1_500]);
        assert_eq!(levels.iter().filter(|&&high| high).count(), 4 * 50);
    }

    #[test]
    fn a_narrow_pulse_still_lasts_a_tick() {
        let mut inputs = Inputs::new();
        inputs.set_trigger(
            0,
            TriggerSource::Clock(Clock {
                decibpm: 6_000,
                width_percent: 0,
            }),
        );
        let highs = (0..1_000)
            .filter(|_| inputs.tick().1[0] == Some(true))
            .count();
        assert_eq!(highs, 10);
    }

    #[test]
    fn the_hand_drives_a_trigger_by_default() {
        let mut inputs = Inputs::new();
        assert_eq!(inputs.tick().1, [None; 4]);
        assert_eq!(inputs.trigger_source(3), Some(TriggerSource::Hand));
    }
}
