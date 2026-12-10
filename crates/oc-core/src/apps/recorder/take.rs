//! A recording in the arena (journal/D-062): its frames, the overview the
//! screen draws, and a position in it. Nothing here owns the words: every
//! function reads or writes the slice the host lends for the tick, which the
//! [`Take`] describes.
//!
//! The arena is laid out as the frames from its start, `voices` words each,
//! and the overview at its end, [`OVERVIEW_WORDS`] words: a minimum and a
//! maximum per voice and per column of the screen.

use crate::platform::MilliVolts;

/// Voices a frame holds at most: two, so that the overview's bands stay
/// readable under four rows of settings (journal/D-062, revision of
/// 2026-12-06).
pub const MAX_VOICES: usize = 2;

/// Columns of the overview: the screen's width.
pub const COLUMNS: usize = 128;

/// [`COLUMNS`] for arithmetic in frames.
pub const COLUMNS_U32: u32 = 128;

const _: () = assert!(COLUMNS == COLUMNS_U32 as usize);

/// Words the overview takes at the end of the arena.
pub const OVERVIEW_WORDS: usize = MAX_VOICES * COLUMNS * 2;

/// Frames the overview is rebuilt by on one tick: enough to rebuild the
/// longest recording in a few ticks, few enough not to lengthen one.
pub const REBUILD_CHUNK: u32 = 2_048;

/// Fractional bits of a position in frames.
pub const FRACTION_BITS: u32 = 16;

/// A position in frames, in 16.16 fixed point.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct Position(pub u64);

impl Position {
    /// Frame `frame`, exactly.
    #[must_use]
    pub const fn at(frame: u32) -> Self {
        Self((frame as u64) << FRACTION_BITS)
    }

    /// The frame it is in.
    #[must_use]
    pub const fn frame(self) -> u32 {
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a position never goes past a frame count, a `u32`"
        )]
        let frame = (self.0 >> FRACTION_BITS) as u32;
        frame
    }

    /// How far into its frame, out of `1 << FRACTION_BITS`.
    #[must_use]
    pub const fn fraction(self) -> i64 {
        #[expect(clippy::cast_possible_wrap, reason = "below `1 << 16`")]
        let fraction = (self.0 & ((1 << FRACTION_BITS) - 1)) as i64;
        fraction
    }
}

/// What the last steps of the playback left below a 16.16 frame, so that
/// the playhead does not drift behind the rate: a remainder out of the
/// divisor of the [`Speed`] it was left at, times a million.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Carry {
    remainder: u64,
    divisor: u64,
}

impl Carry {
    /// Nothing left over: the playback at a whole position.
    pub const ZERO: Self = Self {
        remainder: 0,
        divisor: 1,
    };

    /// The remainder, out of the divisor of the speed it was left at times a
    /// million.
    #[must_use]
    pub const fn remainder(self) -> u64 {
        self.remainder
    }
}

/// The playback's speed against the recording, as a fraction: a ratio,
/// times the recorded clock's period over the current one with
/// `SPEED CLOCK`. Each term is a `u8` times a `u32`, below 2^40, which
/// bounds the step's arithmetic for any input (issue #76).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Speed {
    multiplier: u64,
    divisor: u64,
}

impl Speed {
    /// The ratio `(multiplier, divisor)`, times `recorded / now` when both
    /// periods, in microseconds, are known.
    #[must_use]
    pub fn new((multiplier, divisor): (u8, u8), periods: Option<(u32, u32)>) -> Self {
        let (recorded, now) = periods.unwrap_or((1, 1));
        Self {
            multiplier: u64::from(multiplier) * u64::from(recorded),
            divisor: u64::from(divisor.max(1)) * u64::from(now.max(1)),
        }
    }

    /// The playback's step for `elapsed` microseconds at `rate`, in 16.16
    /// frames; `carry` keeps what is left below the last bit for the next
    /// step.
    ///
    /// Computed in `u128`: a tick of 1 s (the longest the engine reports) at
    /// 1 kHz, `X4` and a recorded period of 2 s make 2^53 before the 16
    /// bits of fraction, past a `u64` after them; any input stays below
    /// 2^99. The divisor stays below 2^60, so the carry fits its `u64`; only
    /// a step past a `u64`, out of reach of any tempo, saturates, as the
    /// playhead does.
    ///
    /// A carry left at another speed is brought to this one's divisor
    /// first: taken as it was, a remainder out of 8·10^12 (`RATIO /4`
    /// against a 2 s clock) would add up to 122 frames at `X4`, an audible
    /// skip, where it stands for less than a bit of the fraction.
    pub fn step(self, elapsed: u32, rate: Rate, carry: &mut Carry) -> u64 {
        let frames = u128::from(elapsed) * u128::from(rate.hertz()) * u128::from(self.multiplier);
        let divisor = u128::from(self.divisor) * 1_000_000;
        // Below both divisors' product, under 2^100; the quotient below this
        // divisor times a million, as the remainder was below its own.
        let carried = u128::from(carry.remainder) * u128::from(self.divisor)
            / u128::from(carry.divisor.max(1));
        let total = (frames << FRACTION_BITS) + carried;
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a remainder below the divisor, under 2^60"
        )]
        let remainder = (total % divisor) as u64;
        *carry = Carry {
            remainder,
            divisor: self.divisor,
        };
        u64::try_from(total / divisor).unwrap_or(u64::MAX)
    }
}

/// How often a frame is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rate {
    /// A frame a millisecond.
    Khz1,
    /// A frame every two milliseconds.
    Hz500,
    /// A frame every four milliseconds.
    Hz250,
    /// A frame every ten milliseconds.
    Hz100,
}

impl Rate {
    /// Every rate, in the order of the setting.
    pub const ALL: [Self; 4] = [Self::Khz1, Self::Hz500, Self::Hz250, Self::Hz100];

    /// As the screen writes them.
    pub const NAMES: [&'static str; 4] = ["1KHZ", "500HZ", "250HZ", "100HZ"];

    /// Frames a second.
    #[must_use]
    pub const fn hertz(self) -> u32 {
        match self {
            Self::Khz1 => 1_000,
            Self::Hz500 => 500,
            Self::Hz250 => 250,
            Self::Hz100 => 100,
        }
    }

    /// Time between two frames.
    #[must_use]
    pub const fn frame_micros(self) -> u32 {
        1_000_000 / self.hertz()
    }

    /// Its rank in [`Self::ALL`].
    #[must_use]
    pub const fn index(self) -> usize {
        self as usize
    }

    /// The rate of rank `index`, the first past the last.
    #[must_use]
    pub const fn from_index(index: usize) -> Self {
        match index {
            1 => Self::Hz500,
            2 => Self::Hz250,
            3 => Self::Hz100,
            _ => Self::Khz1,
        }
    }
}

/// What a voice carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A level, recorded as it reads and interpolated on playback.
    Cv,
    /// A gate: its input compared to a threshold, recorded and played as
    /// 0 or 5 V, never interpolated nor held.
    Gate,
}

/// What the arena holds: how its frames are laid out, how many, and the
/// part that plays.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Take {
    /// Voices in a frame, 1 to [`MAX_VOICES`].
    pub voices: u8,
    /// How often a frame was written.
    pub rate: Rate,
    /// What each voice carries, fixed when the take begins.
    pub kinds: [Kind; MAX_VOICES],
    /// Frames written.
    pub frames: u32,
    /// The period of `CLOCK` while it was recorded, if it had one.
    pub period_micros: Option<u32>,
    /// The first frame that plays.
    pub start: u32,
    /// One past the last frame that plays.
    pub end: u32,
}

impl Take {
    /// Nothing recorded.
    #[expect(
        clippy::cast_possible_truncation,
        reason = "`MAX_VOICES` is 2; `From` is not `const`"
    )]
    pub const EMPTY: Self = Self {
        voices: MAX_VOICES as u8,
        rate: Rate::Khz1,
        kinds: [Kind::Cv; MAX_VOICES],
        frames: 0,
        period_micros: None,
        start: 0,
        end: 0,
    };

    /// A new take of `voices` voices at `rate`, nothing written yet.
    #[must_use]
    pub const fn new(voices: u8, rate: Rate, kinds: [Kind; MAX_VOICES]) -> Self {
        Self {
            voices,
            rate,
            kinds,
            ..Self::EMPTY
        }
    }

    /// Whether nothing is recorded.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.frames == 0
    }

    /// Voices in a frame, as an index bound.
    #[must_use]
    pub const fn voice_count(&self) -> usize {
        self.voices as usize
    }

    /// Frames an arena of `words` words holds in this layout.
    #[must_use]
    pub fn capacity(&self, words: usize) -> u32 {
        let frames = words.saturating_sub(OVERVIEW_WORDS) / self.voice_count().max(1);
        u32::try_from(frames).unwrap_or(u32::MAX)
    }

    /// Writes `levels` as frame [`Self::frames`] and counts it: `false`, and
    /// nothing written, once `words` is full.
    pub fn push(&mut self, words: &mut [i16], levels: &[MilliVolts; MAX_VOICES]) -> bool {
        if self.frames >= self.capacity(words.len()) {
            return false;
        }
        let voices = self.voice_count();
        let first = self.frames as usize * voices;
        for (word, &level) in words[first..first + voices].iter_mut().zip(levels) {
            *word = saturate(level);
        }
        self.frames += 1;
        true
    }

    /// The level of voice `voice` at frame `frame`, 0 past the last.
    #[must_use]
    pub fn level(&self, words: &[i16], frame: u32, voice: usize) -> MilliVolts {
        if frame >= self.frames || voice >= self.voice_count() {
            return 0;
        }
        let index = frame as usize * self.voice_count() + voice;
        words.get(index).map_or(0, |&word| MilliVolts::from(word))
    }

    /// The frame after `frame` within the range: the first again at the end
    /// when looping, `frame` itself otherwise.
    #[must_use]
    pub const fn next(&self, frame: u32, looping: bool) -> u32 {
        if frame + 1 < self.end {
            frame + 1
        } else if looping {
            self.start
        } else {
            frame
        }
    }

    /// The level of voice `voice` at `position`: interpolated between its
    /// frame and the next for a CV, the frame's own for a gate.
    #[must_use]
    pub fn level_at(
        &self,
        words: &[i16],
        position: Position,
        voice: usize,
        looping: bool,
    ) -> MilliVolts {
        let frame = position.frame();
        let here = self.level(words, frame, voice);
        if self.kinds[voice] == Kind::Gate {
            return here;
        }
        let there = self.level(words, self.next(frame, looping), voice);
        let moved = ((i64::from(there) - i64::from(here)) * position.fraction()) >> FRACTION_BITS;
        #[expect(clippy::cast_possible_truncation, reason = "between two `i16` levels")]
        let level = here + moved as MilliVolts;
        level
    }

    /// Sets the range that plays to `start..end`, kept within the frames
    /// and a frame long at least.
    pub fn set_range(&mut self, start: u32, end: u32) {
        let last = self.frames.max(1);
        let start = start.min(last - 1);
        self.start = start;
        self.end = end.clamp(start + 1, last);
    }

    /// `position` moved on by `step` within the range: round to its start
    /// when looping, held on its last frame otherwise. Whether it reached
    /// the end without looping.
    #[must_use]
    pub fn advance(&self, position: Position, step: u64, looping: bool) -> (Position, bool) {
        let start = Position::at(self.start);
        let end = Position::at(self.end);
        if end <= start {
            return (start, true);
        }
        let moved = Position(position.max(start).0.saturating_add(step));
        if moved < end {
            return (moved, false);
        }
        if looping {
            let span = end.0 - start.0;
            (Position(start.0 + (moved.0 - start.0) % span), false)
        } else {
            (Position::at(self.end - 1), true)
        }
    }
}

/// `level` in an `i16`, clamped.
fn saturate(level: MilliVolts) -> i16 {
    i16::try_from(level).unwrap_or(if level < 0 { i16::MIN } else { i16::MAX })
}

/// The overview's two words for voice `voice` and column `column`, from the
/// end of `words`; `None` for an arena too small to hold it.
fn overview_index(words_len: usize, voice: usize, column: usize) -> Option<usize> {
    let base = words_len.checked_sub(OVERVIEW_WORDS)?;
    Some(base + (voice * COLUMNS + column) * 2)
}

/// The column of frame `frame` on an overview `scale` frames wide.
#[must_use]
pub fn column(frame: u32, scale: u32) -> usize {
    let column = u64::from(frame) * u64::from(COLUMNS_U32) / u64::from(scale.max(1));
    usize::try_from(column).unwrap_or(COLUMNS).min(COLUMNS - 1)
}

/// The least and greatest levels of voice `voice` in column `column`,
/// `None` while nothing is in it.
#[must_use]
pub fn overview(words: &[i16], voice: usize, column: usize) -> Option<(i16, i16)> {
    let index = overview_index(words.len(), voice, column)?;
    let (low, high) = (words[index], words[index + 1]);
    (low <= high).then_some((low, high))
}

/// Empties every column of the overview.
pub fn clear_overview(words: &mut [i16]) {
    if let Some(base) = words.len().checked_sub(OVERVIEW_WORDS) {
        for pair in words[base..].as_chunks_mut::<2>().0 {
            *pair = [i16::MAX, i16::MIN];
        }
    }
}

/// Adds frame `frame` of `take` to the overview, `scale` frames wide.
pub fn add_to_overview(words: &mut [i16], take: &Take, frame: u32, scale: u32) {
    let column = column(frame, scale);
    for voice in 0..take.voice_count() {
        let level = saturate(take.level(words, frame, voice));
        if let Some(index) = overview_index(words.len(), voice, column) {
            words[index] = words[index].min(level);
            words[index + 1] = words[index + 1].max(level);
        }
    }
}

/// An overview being rebuilt, a few frames a tick.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rebuild {
    /// The next frame to add.
    pub next: u32,
    /// One past the last frame to add.
    pub end: u32,
}

impl Rebuild {
    /// Adds up to [`REBUILD_CHUNK`] frames of `take` to the overview, `scale`
    /// frames wide: what is left, `None` once done.
    #[must_use]
    pub fn step(self, words: &mut [i16], take: &Take, scale: u32) -> Option<Self> {
        let until = self.end.min(self.next.saturating_add(REBUILD_CHUNK));
        for frame in self.next..until {
            add_to_overview(words, take, frame, scale);
        }
        (until < self.end).then_some(Self {
            next: until,
            end: self.end,
        })
    }
}
