//! The module's clock, `CLK` (journal/D-new-shared-sources): internal, or
//! following a trigger, it keeps one position every input that reads it
//! shares, whatever the ratio it reads it at.
//!
//! The position is an integer count of parts of a beat ([`BEAT`]), which an
//! elapsed time times a tempo adds up to exactly: the internal clock never
//! drifts, and two ratios stay in phase for good. An external clock sets it
//! right at each of its pulses, and holds it short of the next one until
//! that pulse comes.
//!
//! What an input reads is counted by the input itself ([`PulseReader`]): a
//! pulse of the source that comes early gives those still due, one every
//! other tick, rather than skipping them, so that a beat always holds the
//! pulses its ratio says and a sequencer never falls a step behind.

use core::fmt;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::apps::{InputSnapshot, InputSource};
use crate::patch::record::{self, Record};
use crate::patch::{Malformed, Overflow, Reader, Writer};
use crate::tempo::Tempo;

/// A beat, a quarter note, in parts of position: the microseconds of a
/// minute, so that a tick of `t` microseconds at `n` beats per minute moves
/// the position by exactly `t * n`. Every [`PulsesPerBeat`] divides it.
const BEAT: u64 = 60_000_000;

/// The slowest the internal clock goes, in beats per minute.
pub const MIN_BPM: u16 = 30;

/// The fastest the internal clock goes, in beats per minute.
pub const MAX_BPM: u16 = 300;

/// How long `RST` stays high, in microseconds: `CONTOUR`'s `EOC`, long
/// enough for any trigger input downstream.
const RESET_PULSE_MICROS: u32 = 5_000;

/// The longest between two pulses of an external clock still taken as its
/// period, in microseconds: `CONTOUR`'s slowest clock (journal/D-066).
const MAX_PERIOD_MICROS: u32 = 10_000_000;

/// How many times its period an external clock may stay silent before it is
/// taken as stopped, and its next pulse as a start rather than a period.
const SILENT_PERIODS: u32 = 4;

/// The most pulses a beat whose tempo is shown from [`Tempo`]'s mean of four
/// intervals, a beat of them. Past it, four intervals are too short to read a
/// steady tempo off whole ticks, and a whole beat is timed instead.
const MEAN_PULSES: u8 = 4;

/// How fast an input reads the clock: `x4` for four pulses a beat, `/4` for
/// one every four beats. Kept as the number itself, a division negative, so
/// that a ratio added later does not move those saved in a patch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ratio(i8);

impl Ratio {
    /// A pulse a beat.
    pub const ONE: Self = Self(1);

    /// Every ratio, slowest first, as the encoder turns them.
    pub const ALL: [Self; 17] = [
        Self(-64),
        Self(-32),
        Self(-16),
        Self(-8),
        Self(-6),
        Self(-4),
        Self(-3),
        Self(-2),
        Self(1),
        Self(2),
        Self(3),
        Self(4),
        Self(6),
        Self(8),
        Self(12),
        Self(16),
        Self(24),
    ];

    /// `pulses` a beat, `None` for a ratio the clock does not give.
    #[must_use]
    pub fn times(pulses: u8) -> Option<Self> {
        i8::try_from(pulses).ok().map(Self).filter(|r| r.is_known())
    }

    /// A pulse every `beats`, `None` for a ratio the clock does not give.
    #[must_use]
    pub fn every(beats: u8) -> Option<Self> {
        match beats {
            1 => Some(Self::ONE),
            _ => i8::try_from(beats)
                .ok()
                .map(|beats| Self(-beats))
                .filter(|r| r.is_known()),
        }
    }

    /// Whether the clock gives it: one read from a patch or a probe may be
    /// another firmware's.
    #[must_use]
    pub fn is_known(self) -> bool {
        Self::ALL.contains(&self)
    }

    /// The ratio `steps` faster, or slower for a negative number, stopping
    /// at the ends.
    #[must_use]
    pub fn stepped(self, steps: i32) -> Self {
        let last = Self::ALL.len() - 1;
        let at = Self::ALL
            .iter()
            .position(|&ratio| ratio == self)
            .and_then(|at| i32::try_from(at).ok())
            .unwrap_or(0);
        let to = usize::try_from(at.saturating_add(steps).max(0)).unwrap_or(0);
        Self::ALL[to.min(last)]
    }

    /// Pulses in how many beats.
    fn pulses_in_beats(self) -> (u64, u64) {
        let count = u64::from(self.0.unsigned_abs().max(1));
        if self.0 < 0 { (1, count) } else { (count, 1) }
    }
}

impl fmt::Display for Ratio {
    /// `x4`, `/4`, `x1`.
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        let sign = if self.0 < 0 { '/' } else { 'x' };
        write!(out, "{sign}{}", self.0.unsigned_abs())
    }
}

/// How many pulses of an external clock make a beat.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PulsesPerBeat(u8);

impl PulsesPerBeat {
    /// A pulse a beat.
    pub const ONE: Self = Self(1);

    /// Every one, as the encoder turns them: up to the 24 of a DIN sync.
    pub const ALL: [Self; 5] = [Self(1), Self(2), Self(4), Self(8), Self(24)];

    /// `pulses` a beat, `None` for a count the clock does not take.
    #[must_use]
    pub fn new(pulses: u8) -> Option<Self> {
        Some(Self(pulses)).filter(|ppb| Self::ALL.contains(ppb))
    }

    /// The count itself.
    #[must_use]
    pub const fn get(self) -> u8 {
        self.0
    }
}

/// The clock's settings. A patch and the protocol hold them in the order they
/// are declared ([`crate::patch::record`]): a new one goes last.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClockSettings {
    /// What it follows: any source of a trigger input, or itself for `Off`.
    pub source: InputSource,
    /// Its tempo when internal, in beats per minute; the tempo an external
    /// clock is taken to have until two of its pulses tell.
    pub bpm: u16,
    /// How many pulses of an external clock make a beat.
    pub ppb: PulsesPerBeat,
    /// Whether it runs.
    pub run: bool,
    /// What starts it again from its first beat, `Off` for nothing.
    pub reset: InputSource,
}

impl Record for ClockSettings {
    fn write_fields(&self, fields: &mut Writer<'_>) -> Result<(), Overflow> {
        fields.put(&self.source)?;
        fields.put(&self.bpm)?;
        fields.put(&self.ppb)?;
        fields.put(&self.run)?;
        fields.put(&self.reset)
    }

    fn read_fields(fields: &mut Reader<'_>) -> Result<Self, Malformed> {
        let default = Self::DEFAULT;
        Ok(Self {
            source: fields.take_or(default.source)?,
            bpm: fields.take_or(default.bpm)?,
            ppb: fields.take_or(default.ppb)?,
            run: fields.take_or(default.run)?,
            reset: fields.take_or(default.reset)?,
        })
    }
}

impl Serialize for ClockSettings {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        record::serialize(self, serializer)
    }
}

impl<'de> Deserialize<'de> for ClockSettings {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        record::deserialize(deserializer)
    }
}

impl ClockSettings {
    /// Internal, 120 beats per minute, running, never reset.
    pub const DEFAULT: Self = Self {
        source: InputSource::Off,
        bpm: 120,
        ppb: PulsesPerBeat::ONE,
        run: true,
        reset: InputSource::Off,
    };

    /// Whether the clock can take its numbers: a patch or a probe may hold
    /// another firmware's.
    #[must_use]
    pub fn in_range(&self) -> bool {
        (MIN_BPM..=MAX_BPM).contains(&self.bpm) && PulsesPerBeat::ALL.contains(&self.ppb)
    }

    /// Whether it follows a source rather than its own tempo.
    #[must_use]
    pub fn is_external(&self) -> bool {
        self.source != InputSource::Off
    }
}

impl Default for ClockSettings {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// The clock: its settings and where it is.
#[derive(Debug, Clone, Copy)]
pub struct SharedClock {
    settings: ClockSettings,
    /// How far it is past its first beat, in [`BEAT`]ths of a beat; `None`
    /// until that beat, which an external clock waits a pulse for.
    position: Option<u64>,
    /// Moves at each start from the first beat, for the readers to count
    /// from it again.
    starts: u8,
    /// The intervals between the pulses of an external source.
    tempo: Tempo,
    /// The last period measured, kept through a silence.
    period_micros: Option<u32>,
    /// Whether the last pulse came after a silence: the next one then tells
    /// the period, however long after.
    resumed: bool,
    beat: BeatTimer,
    source_high: bool,
    reset_high: bool,
    /// What is left of `RST`'s pulse, in microseconds.
    reset_micros: u32,
}

impl SharedClock {
    /// A clock with the default settings, before its first beat.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            settings: ClockSettings::DEFAULT,
            position: None,
            starts: 0,
            tempo: Tempo::with_max_period(MAX_PERIOD_MICROS),
            period_micros: None,
            resumed: false,
            beat: BeatTimer::NEW,
            source_high: false,
            reset_high: false,
            reset_micros: 0,
        }
    }

    /// Its settings.
    #[must_use]
    pub const fn settings(&self) -> &ClockSettings {
        &self.settings
    }

    /// Takes `settings`. A source picked while it runs takes over from where
    /// it is; `RUN` turned on starts it from its first beat.
    pub fn set(&mut self, settings: ClockSettings) {
        let before = core::mem::replace(&mut self.settings, settings);
        if settings.source != before.source {
            // Already high is not a pulse.
            self.source_high = true;
            self.tempo = Tempo::with_max_period(MAX_PERIOD_MICROS);
            self.period_micros = None;
            self.resumed = false;
        }
        if (settings.source, settings.ppb) != (before.source, before.ppb) {
            self.beat = BeatTimer::NEW;
        }
        if settings.reset != before.reset {
            self.reset_high = true;
        }
        if settings.run && !before.run {
            self.restart();
        }
    }

    /// Starts again from the first beat: at once when internal, on its next
    /// pulse when external, as `MELODY`'s `RESET` arms its first step.
    pub fn restart(&mut self) {
        self.position = None;
        self.starts = self.starts.wrapping_add(1);
        self.reset_micros = RESET_PULSE_MICROS;
    }

    /// Lets the tick `input` describes pass.
    pub(crate) fn advance(&mut self, input: &InputSnapshot) {
        let elapsed = input.elapsed_micros;
        let pulse = rising(&mut self.source_high, self.settings.source.high(input));
        let reset = rising(&mut self.reset_high, self.settings.reset.high(input));
        self.reset_micros = self.reset_micros.saturating_sub(elapsed);
        self.measure(elapsed, pulse);
        if !self.settings.run {
            return;
        }
        if reset {
            self.restart();
        }
        if self.settings.is_external() {
            self.follow(pulse);
        } else {
            let step = u64::from(elapsed) * u64::from(self.settings.bpm);
            self.position = Some(self.position.map_or(0, |position| position + step));
        }
    }

    /// Measures the source's period: a pulse after a silence starts a new
    /// measure rather than counting the silence as a period. The one after it
    /// ends that measure, even late again: it is a source that has slowed
    /// down, or is slower than `BPM` had it guessed, not a second silence.
    fn measure(&mut self, elapsed: u32, pulse: bool) {
        self.tempo.advance(elapsed);
        self.beat.advance(elapsed);
        if !pulse {
            return;
        }
        self.resumed = self.is_silent() && !self.resumed;
        if self.resumed {
            self.tempo = Tempo::with_max_period(MAX_PERIOD_MICROS);
            self.beat.restart();
        } else {
            self.beat.pulse(self.settings.ppb);
        }
        self.tempo.edge();
        self.period_micros = self.tempo.period_micros().or(self.period_micros);
    }

    /// Moves the position with the source: onto the next pulse's place when
    /// it comes, short of it until then.
    fn follow(&mut self, pulse: bool) {
        let part = BEAT / u64::from(self.settings.ppb.get().max(1));
        self.position = match self.position {
            None => pulse.then_some(0),
            Some(position) if pulse => Some((position / part + 1) * part),
            Some(position) => {
                let since = u64::from(self.tempo.since_micros().unwrap_or(u32::MAX));
                let within = (since * part / u64::from(self.period())).min(part - 1);
                Some(position.max(position / part * part + within))
            }
        };
    }

    /// The period of the source's pulses, in microseconds: measured, or as
    /// the tempo set has it until then.
    fn period(&self) -> u32 {
        let pulses = u32::from(self.settings.bpm) * u32::from(self.settings.ppb.get());
        self.period_micros
            .unwrap_or(60_000_000 / pulses.max(1))
            .max(1)
    }

    /// Whether the source has been silent too long to still be running.
    fn is_silent(&self) -> bool {
        self.tempo
            .since_micros()
            .is_none_or(|since| since > self.period().saturating_mul(SILENT_PERIODS))
    }

    /// Whether it moves: `RUN` on, and its source not silent.
    #[must_use]
    pub fn is_running(&self) -> bool {
        self.settings.run && !(self.settings.is_external() && self.is_silent())
    }

    /// Its tempo in beats per minute, rounded: the one set when internal,
    /// the one measured when external, `None` until two pulses.
    #[must_use]
    pub fn bpm(&self) -> Option<u32> {
        if !self.settings.is_external() {
            return Some(u32::from(self.settings.bpm));
        }
        let ppb = self.settings.ppb.get();
        let period = self.period_micros?;
        let timed = self.beat.micros.filter(|_| ppb > MEAN_PULSES);
        let beat = timed.unwrap_or(period * u32::from(ppb));
        (beat > 0).then(|| (60_000_000 + beat / 2) / beat)
    }

    /// Whether `RST` is high: just after a start from the first beat.
    #[must_use]
    pub const fn reset_is_high(&self) -> bool {
        self.reset_micros > 0
    }

    /// Whether it is in the first half of a beat, for a page to beat with.
    #[must_use]
    pub fn is_on_beat(&self) -> bool {
        self.is_running()
            && self
                .pulses(Ratio::ONE)
                .is_some_and(|pulses| !pulses.second_half)
    }

    /// How far it is between two pulses of `ratio`, the whole of a `u32` for
    /// one to the next, `None` before its first beat: what an LFO cycles by.
    #[must_use]
    pub fn phase(&self, ratio: Ratio) -> Option<u32> {
        let (pulses, beats) = ratio.pulses_in_beats();
        let part = BEAT * beats;
        let within = self.position? * pulses % part;
        // The longest part, 64 beats, is under 2^32: no overflow.
        u32::try_from((within << 32) / part).ok()
    }

    /// Where the clock is among the pulses of `ratio`, `None` before its
    /// first beat.
    fn pulses(&self, ratio: Ratio) -> Option<Pulses> {
        let (pulses, beats) = ratio.pulses_in_beats();
        let part = BEAT * beats;
        let position = self.position? * pulses;
        let within = position % part;
        let whole = count(position / part);
        Some(Pulses {
            a_beat: count(pulses),
            begun: whole.wrapping_add(1),
            past: whole.wrapping_add(u32::from(within > 0)),
            second_half: within * 2 >= part,
        })
    }
}

impl Default for SharedClock {
    fn default() -> Self {
        Self::new()
    }
}

/// Times whole beats of an external clock, for its tempo to be read off.
#[derive(Debug, Clone, Copy)]
struct BeatTimer {
    /// The pulses since the beat under way began, and how long ago that was.
    pulses: u8,
    since_micros: u32,
    /// How long the last one took.
    micros: Option<u32>,
}

impl BeatTimer {
    /// Before the first beat.
    const NEW: Self = Self {
        pulses: 0,
        since_micros: 0,
        micros: None,
    };

    const fn advance(&mut self, elapsed: u32) {
        self.since_micros = self.since_micros.saturating_add(elapsed);
    }

    /// A beat begins now, the one under way dropped.
    const fn restart(&mut self) {
        self.pulses = 0;
        self.since_micros = 0;
    }

    /// A pulse now, of `ppb` a beat.
    const fn pulse(&mut self, ppb: PulsesPerBeat) {
        self.pulses += 1;
        if self.pulses >= ppb.get() {
            self.micros = Some(self.since_micros);
            self.restart();
        }
    }
}

/// Where the clock is among the pulses of a ratio.
struct Pulses {
    /// How many there are in a beat, one for a ratio of several beats.
    a_beat: u32,
    /// How many have begun, the one beginning now included.
    begun: u32,
    /// How many had begun before now.
    past: u32,
    /// Whether the last begun is past its half.
    second_half: bool,
}

/// `value` as a count that goes round, as [`PulseReader`]'s does.
#[expect(
    clippy::cast_possible_truncation,
    reason = "pulses are counted modulo 2^32, compared by their difference"
)]
const fn count(value: u64) -> u32 {
    value as u32
}

/// Whether `level` has just risen over `before`, which takes it.
const fn rising(before: &mut bool, level: bool) -> bool {
    let rose = level && !*before;
    *before = level;
    rose
}

/// How many beats of pulses a reader owes when it drops all but the last.
const MAX_BEATS_OWED: u32 = 2;

/// What one input reads of the clock: high from each pulse of its ratio
/// until its half, every pulse given once. It gives one every other tick at
/// most: a clock that asks for more (`PPB` left at 1 for a source of 24, read
/// at `x24`) would leave it ever more behind, and playing at full speed long
/// after it is put right, so it never owes two beats: whole ones are dropped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PulseReader {
    /// The ratio it reads, `None` until it reads one.
    ratio: Option<Ratio>,
    /// The clock's [`SharedClock::starts`] its count is from.
    starts: u8,
    /// The pulses given since.
    given: u32,
    high: bool,
}

impl PulseReader {
    /// One that reads nothing.
    pub const IDLE: Self = Self {
        ratio: None,
        starts: 0,
        given: 0,
        high: false,
    };

    /// The level of `clock` at `ratio` on this tick. A reader just plugged
    /// in, or whose ratio has changed, waits for the next pulse.
    pub(crate) fn read(&mut self, clock: &SharedClock, ratio: Ratio) -> bool {
        let pulses = clock.pulses(ratio);
        if self.ratio != Some(ratio) {
            *self = Self {
                ratio: Some(ratio),
                starts: clock.starts,
                given: pulses.as_ref().map_or(0, |pulses| pulses.past),
                high: false,
            };
        } else if self.starts != clock.starts {
            self.starts = clock.starts;
            self.given = 0;
        }
        let Some(pulses) = pulses.filter(|_| clock.is_running()) else {
            self.high = false;
            return false;
        };
        let beats_owed = pulses.begun.wrapping_sub(self.given) / pulses.a_beat;
        if beats_owed >= MAX_BEATS_OWED {
            let dropped = (beats_owed - 1) * pulses.a_beat;
            self.given = self.given.wrapping_add(dropped);
        }
        let due = pulses.begun != self.given;
        self.high = if self.high {
            // A pulse due meanwhile wants a low tick first.
            !due && !pulses.second_half
        } else if due {
            self.given = self.given.wrapping_add(1);
            true
        } else {
            false
        };
        self.high
    }
}

impl Default for PulseReader {
    fn default() -> Self {
        Self::IDLE
    }
}

#[cfg(test)]
mod tests {
    use super::{ClockSettings, PulseReader, PulsesPerBeat, Ratio, SharedClock};
    use crate::apps::{InputSnapshot, InputSource};
    use crate::fmt::TextBuf;
    use core::fmt::Write as _;

    /// The jack the external clocks of these tests come from, then the one
    /// their resets do.
    const CLOCK_JACK: usize = 0;
    const RESET_JACK: usize = 1;

    /// A clock following `TR1` at `ppb` pulses a beat, reset by `TR2`.
    fn external(ppb: u8) -> SharedClock {
        let mut clock = SharedClock::new();
        clock.set(ClockSettings {
            source: InputSource::Jack(0),
            ppb: PulsesPerBeat::new(ppb).expect("a count the clock takes"),
            reset: InputSource::Jack(1),
            ..ClockSettings::DEFAULT
        });
        tick(&mut clock, 1_000, false, false);
        clock
    }

    /// An internal clock reset by `TR2`.
    fn internal(bpm: u16) -> SharedClock {
        let mut clock = SharedClock::new();
        clock.set(ClockSettings {
            bpm,
            reset: InputSource::Jack(1),
            ..ClockSettings::DEFAULT
        });
        clock
    }

    /// `elapsed` microseconds, the two jacks as given.
    fn tick(clock: &mut SharedClock, elapsed: u32, pulse: bool, reset: bool) {
        let mut input = InputSnapshot {
            elapsed_micros: elapsed,
            ..InputSnapshot::default()
        };
        input.triggers[CLOCK_JACK] = pulse;
        input.triggers[RESET_JACK] = reset;
        clock.advance(&input);
    }

    /// A reader with the rises it has given.
    struct Counted {
        reader: PulseReader,
        ratio: Ratio,
        high: bool,
        rises: u32,
    }

    impl Counted {
        fn new(ratio: Ratio) -> Self {
            Self {
                reader: PulseReader::IDLE,
                ratio,
                high: false,
                rises: 0,
            }
        }

        /// Reads `clock` once: whether it has just risen.
        fn read(&mut self, clock: &SharedClock) -> bool {
            let high = self.reader.read(clock, self.ratio);
            let rose = high && !self.high;
            self.high = high;
            self.rises += u32::from(rose);
            rose
        }
    }

    /// A reader at each ratio.
    fn every_ratio() -> [Counted; Ratio::ALL.len()] {
        Ratio::ALL.map(Counted::new)
    }

    #[test]
    fn the_internal_clock_never_drifts() {
        // An hour of ticks of uneven lengths, at tempi that divide nothing.
        for bpm in [30, 97, 137, 300] {
            let mut clock = internal(bpm);
            let mut beat = Counted::new(Ratio::ONE);
            tick(&mut clock, 1_000, false, false);
            beat.read(&clock);
            let mut elapsed = 0_u64;
            for step in (0..3_600_000_u32).map(|n| 990 + n % 21) {
                tick(&mut clock, step, false, false);
                beat.read(&clock);
                elapsed += u64::from(step);
            }
            let beats = elapsed * u64::from(bpm) / 60_000_000;
            assert_eq!(u64::from(beat.rises), beats + 1, "{bpm} BPM");
        }
    }

    #[test]
    fn every_ratio_gives_its_pulses_per_beat_under_jitter() {
        const BEATS: u32 = 192;
        for ppb in PulsesPerBeat::ALL {
            let mut clock = external(ppb.get());
            let mut readers = every_ratio();
            let pulses = BEATS * u32::from(ppb.get());
            let period = 500 / u32::from(ppb.get());
            let mut noise = 1_u32;
            for pulse in 0..=pulses {
                // A third early to a third late, at random.
                noise = noise.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let length = period - period / 3 + (noise >> 16) % (2 * (period / 3) + 1);
                // The last pulse alone: what is due by then, and no more.
                let length = if pulse == pulses { 1 } else { length };
                for ms in 0..length {
                    tick(&mut clock, 1_000, ms < 2, false);
                    for reader in &mut readers {
                        reader.read(&clock);
                    }
                }
            }
            for reader in &mut readers {
                // The pulses still due, given every other tick.
                for _ in 0..100 {
                    reader.read(&clock);
                }
                let (pulses, beats) = reader.ratio.pulses_in_beats();
                let due = u64::from(BEATS) * pulses / beats + 1;
                assert_eq!(
                    u64::from(reader.rises),
                    due,
                    "{} at {} pulses a beat",
                    reader.ratio,
                    ppb.get()
                );
            }
        }
    }

    #[test]
    fn ratios_share_their_phase() {
        let mut clock = internal(120);
        for _ in 0..1_234 {
            tick(&mut clock, 1_000, false, false);
        }
        // Plugged in anywhere in the beat, each waits for its next pulse.
        let mut readers = every_ratio();
        for reader in &mut readers {
            assert!(!reader.read(&clock), "{}: no pulse now", reader.ratio);
        }
        let mut beats = 0;
        for _ in 0..40_000 {
            tick(&mut clock, 1_000, false, false);
            let rose = readers
                .each_mut()
                .map(|reader| (reader.ratio, reader.read(&clock)));
            let slower = rose.iter().any(|&(ratio, rose)| ratio.0 < 0 && rose);
            let beat = rose
                .iter()
                .any(|&(ratio, rose)| ratio == Ratio::ONE && rose);
            assert!(!slower || beat, "a division falls on a beat");
            if beat {
                beats += 1;
                for &(ratio, rose) in rose.iter().filter(|(ratio, _)| ratio.0 > 0) {
                    assert!(rose, "{ratio} starts with the beat");
                }
            }
        }
        assert_eq!(beats, 80);
    }

    #[test]
    fn a_pulse_is_high_for_half_its_period() {
        let mut clock = internal(120);
        let mut reader = Counted::new(Ratio::every(4).expect("a ratio"));
        let mut high = 0;
        for _ in 0..4_000 {
            tick(&mut clock, 1_000, false, false);
            reader.read(&clock);
            high += u32::from(reader.high);
        }
        assert_eq!((reader.rises, high), (2, 2_000));
    }

    /// `count` pulses on `clock`, one every `period` milliseconds: how many
    /// `reader` gives meanwhile.
    fn pulses(clock: &mut SharedClock, reader: &mut Counted, count: u32, period: u32) -> u32 {
        let before = reader.rises;
        for ms in (0..count).flat_map(|_| 0..period) {
            tick(clock, 1_000, ms < 5, false);
            reader.read(clock);
        }
        reader.rises - before
    }

    #[test]
    fn an_external_clock_is_followed_and_stops_with_it() {
        let mut clock = external(1);
        let mut four = Counted::new(Ratio::times(4).expect("a ratio"));
        assert_eq!(clock.bpm(), None, "no pulse yet");
        assert!(!clock.is_running());
        assert_eq!(pulses(&mut clock, &mut four, 4, 400), 16);
        assert_eq!(clock.bpm(), Some(150));
        // Slower: what the beat still owes comes before the next one.
        assert_eq!(pulses(&mut clock, &mut four, 8, 600), 32);
        assert_eq!(clock.bpm(), Some(100));
        // Silent: nothing more, and low.
        for _ in 0..10_000 {
            tick(&mut clock, 1_000, false, false);
            assert!(!four.read(&clock));
        }
        assert!(!four.high);
        assert!(!clock.is_running());
        // Back, the silence is not taken for a period.
        assert_eq!(pulses(&mut clock, &mut four, 3, 600), 12);
        assert_eq!(clock.bpm(), Some(100));
    }

    #[test]
    fn a_source_many_times_slower_than_expected_is_measured_again() {
        // Each far past four of the periods expected: the last measured, or
        // the one `BPM` has it guess before any.
        for (first, guess) in [(Some(125), 120), (None, 300), (None, 120)] {
            let mut clock = external(1);
            clock.set(ClockSettings {
                bpm: guess,
                ..*clock.settings()
            });
            let mut four = Counted::new(Ratio::times(4).expect("a ratio"));
            if let Some(period) = first {
                pulses(&mut clock, &mut four, 8, period);
            }
            pulses(&mut clock, &mut four, 8, 2_400);
            assert_eq!(clock.bpm(), Some(25), "after {first:?}, {guess} BPM");
            // Its pulses spread over the beat, rather than at its start.
            let mut given = [0; 4];
            let mut count = 0;
            for ms in 0..2_400 {
                tick(&mut clock, 1_000, ms < 5, false);
                if four.read(&clock) {
                    given[count] = ms;
                    count += 1;
                }
            }
            assert_eq!((given, count), ([0, 600, 1_200, 1_800], 4));
        }
    }

    #[test]
    fn a_reader_too_slow_for_its_ratio_never_owes_two_beats() {
        // A clock at 24 pulses a beat taken for one a beat, read at x24: more
        // than a thousand pulses a second, where a reader gives 500.
        let mut clock = external(1);
        let mut fast = Counted::new(Ratio::times(24).expect("a ratio"));
        pulses(&mut clock, &mut fast, 480, 21);
        clock.set(ClockSettings {
            ppb: PulsesPerBeat::new(24).expect("a count the clock takes"),
            ..*clock.settings()
        });
        let given = pulses(&mut clock, &mut fast, 24, 21);
        assert!((24..=3 * 24).contains(&given), "{given} in a beat");
        assert_eq!(pulses(&mut clock, &mut fast, 24, 21), 24, "right again");
    }

    #[test]
    fn a_tempo_at_24_pulses_a_beat_reads_steady() {
        // 120 BPM in whole ticks: 21, 21 and 20 ms, over and over, but for
        // the two in a beat that make it 500.
        let mut clock = external(24);
        let mut micros = 0_u32;
        let mut next = 0;
        for ms in 0..10_000_u32 {
            let due = micros >= next;
            next += if due { 20_833 } else { 0 };
            tick(&mut clock, 1_000, due, false);
            micros += 1_000;
            if ms > 1_100 {
                assert_eq!(clock.bpm(), Some(120), "{ms} ms");
            }
        }
    }

    #[test]
    fn a_source_already_high_is_no_pulse() {
        let mut clock = SharedClock::new();
        clock.set(ClockSettings {
            source: InputSource::Jack(0),
            ..ClockSettings::DEFAULT
        });
        let mut beat = Counted::new(Ratio::ONE);
        for _ in 0..100 {
            tick(&mut clock, 1_000, true, false);
            assert!(!beat.read(&clock));
        }
        assert_eq!(pulses(&mut clock, &mut beat, 1, 100), 0, "still high");
        tick(&mut clock, 1_000, false, false);
        assert_eq!(pulses(&mut clock, &mut beat, 2, 100), 2);
    }

    #[test]
    fn run_turned_on_waits_for_the_next_pulse_of_the_source() {
        let mut clock = external(1);
        let mut bar = Counted::new(Ratio::every(4).expect("a ratio"));
        assert_eq!(pulses(&mut clock, &mut bar, 2, 500), 1);
        for run in [false, true] {
            clock.set(ClockSettings {
                run,
                ..*clock.settings()
            });
            for _ in 0..450 {
                tick(&mut clock, 1_000, false, false);
                assert!(!bar.read(&clock), "nothing yet");
            }
        }
        assert_eq!(pulses(&mut clock, &mut bar, 1, 500), 1, "the first beat");
        assert_eq!(pulses(&mut clock, &mut bar, 3, 500), 0);
        assert_eq!(pulses(&mut clock, &mut bar, 1, 500), 1);
    }

    #[test]
    fn a_clock_stopped_in_a_pulse_goes_low_and_does_not_give_it_twice() {
        // At 24 pulses a beat, stopped on the third: CLK is high there.
        let mut clock = external(24);
        let mut beat = Counted::new(Ratio::ONE);
        assert_eq!(pulses(&mut clock, &mut beat, 3, 20), 1);
        assert!(beat.high);
        for _ in 0..1_000 {
            tick(&mut clock, 1_000, false, false);
            beat.read(&clock);
        }
        assert!(!beat.high && !clock.is_running());
        assert_eq!(pulses(&mut clock, &mut beat, 2, 20), 0, "the same beat");
        assert_eq!(pulses(&mut clock, &mut beat, 20, 20), 1, "the next one");
    }

    #[test]
    fn a_reset_realigns_every_ratio() {
        // Internal: at once.
        let mut clock = internal(120);
        let mut readers = every_ratio();
        let mut run = |clock: &mut SharedClock, ticks: u32, reset: bool| {
            for _ in 0..ticks {
                tick(clock, 1_000, false, reset);
                for reader in &mut readers {
                    reader.read(clock);
                }
            }
            readers
                .each_mut()
                .map(|reader| core::mem::take(&mut reader.rises))
        };
        run(&mut clock, 1_300, false);
        assert!(!clock.reset_is_high());
        // A reader still high gives its pulse a tick later.
        assert_eq!(run(&mut clock, 2, true), [1; Ratio::ALL.len()]);
        assert!(clock.reset_is_high());
        let after = run(&mut clock, 2_000 - 2, false);
        assert!(!clock.reset_is_high(), "a pulse, not a level");
        for (ratio, rises) in Ratio::ALL.into_iter().zip(after) {
            let (pulses, beats) = ratio.pulses_in_beats();
            let due = (4 * pulses).div_ceil(beats) - 1;
            assert_eq!(u64::from(rises), due, "{ratio}, four beats on");
        }
    }

    #[test]
    fn an_external_clock_reset_starts_on_its_next_pulse() {
        let mut clock = external(4);
        let mut bar = Counted::new(Ratio::every(4).expect("a ratio"));
        let mut pulse = |clock: &mut SharedClock, reset: bool| {
            let before = bar.rises;
            for ms in 0..125 {
                tick(clock, 1_000, ms < 5, reset && (60..70).contains(&ms));
                bar.read(clock);
            }
            bar.rises - before
        };
        assert_eq!(pulse(&mut clock, false), 1);
        assert_eq!(pulse(&mut clock, false), 0);
        assert_eq!(pulse(&mut clock, true), 0, "armed, not started");
        assert_eq!(pulse(&mut clock, false), 1, "the first beat again");
        for _ in 1..16 {
            assert_eq!(pulse(&mut clock, false), 0);
        }
        assert_eq!(pulse(&mut clock, false), 1, "four beats later");
    }

    #[test]
    fn run_stops_it_low_and_starts_it_from_its_first_beat() {
        let mut clock = internal(120);
        let mut bar = Counted::new(Ratio::every(4).expect("a ratio"));
        let mut run = |clock: &mut SharedClock, on: bool, ticks: u32| {
            let settings = *clock.settings();
            clock.set(ClockSettings {
                run: on,
                ..settings
            });
            for _ in 0..ticks {
                tick(clock, 1_000, false, false);
                bar.read(clock);
            }
            (core::mem::take(&mut bar.rises), bar.high)
        };
        assert_eq!(run(&mut clock, true, 700), (1, true));
        assert_eq!(run(&mut clock, false, 5_000), (0, false));
        assert_eq!(run(&mut clock, true, 1), (1, true), "from the top");
    }

    /// `ratio` as a page shows it.
    fn written(ratio: Ratio) -> TextBuf<8> {
        let mut out = TextBuf::new();
        let _ = write!(out, "{ratio}");
        out
    }

    #[test]
    fn a_ratio_turns_from_end_to_end_and_reads_back() {
        let mut ratio = Ratio::ONE;
        ratio = ratio.stepped(-100);
        assert_eq!(Some(ratio), Ratio::every(64));
        assert_eq!(written(ratio).as_str(), "/64");
        assert_eq!(Some(ratio.stepped(i32::MAX)), Ratio::times(24));
        assert_eq!(written(Ratio::ONE).as_str(), "x1");
        assert_eq!(Ratio::times(5), None);
        assert_eq!(Ratio::every(0), None);
        assert_eq!(Ratio::every(1), Some(Ratio::ONE));
    }
}
