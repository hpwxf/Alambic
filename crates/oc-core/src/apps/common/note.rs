//! `NOTE`, C1 to C8, and its pitch: equal temperament from A4 = 440 Hz, one
//! volt per octave, in `TONE`, `SUPERSAW` and `ACIDITY`; the notes' names in
//! `MELODY` and the parameter model too. An input adds to the note at one
//! volt per octave, sets it from C4 at 0 V, or multiplies its frequency.

use core::fmt::Write as _;

use crate::apps::param::{ParamSpec, Unit};
use crate::audio::MilliHertz;
use crate::fixed;
use crate::fmt::TextBuf;
use crate::framebuffer::FrameBuffer;
use crate::gfx::Point;
use crate::modulation::{Effect, multiplied};
use crate::platform::MilliVolts;
use crate::text::fonts::FONT_5X8;
use crate::text::{self, Alignment, TextStyle};

/// The lowest note, C1, as a MIDI number.
pub const LOWEST_NOTE: u8 = 24;

/// The highest note, C8.
pub const HIGHEST_NOTE: u8 = 108;

/// The note the pitch is reckoned from, A4.
pub const REFERENCE_NOTE: u8 = 69;

/// The frequency of [`REFERENCE_NOTE`].
pub const REFERENCE_FREQUENCY: MilliHertz = 440_000;

/// The pitch range, whatever an input adds: below a hertz is not a tone, and
/// above 20 kHz not audible.
pub const FREQUENCY_RANGE: (MilliHertz, MilliHertz) = (1_000, 20_000_000);

/// The note an input that sets the note gives at 0 V, C4: −3 V reach C1 and
/// +4 V C8.
pub const SET_NOTE: u8 = 60;

/// The signal that sweeps the note from C1 to C8 when it follows its input,
/// at one volt per octave, [`SET_NOTE`] at 0 V.
#[allow(clippy::cast_lossless)]
// `From` is not `const`.
pub const NOTE_SWEEP: (MilliVolts, MilliVolts) = (
    (LOWEST_NOTE as MilliVolts - SET_NOTE as MilliVolts) * 1_000 / 12,
    (HIGHEST_NOTE as MilliVolts - SET_NOTE as MilliVolts) * 1_000 / 12,
);

/// `NOTE`, a MIDI number from C1 to C8, read as a note's name, that takes
/// an input.
#[allow(clippy::cast_lossless)]
// `From` is not `const`.
pub const NOTE_SPEC: ParamSpec = ParamSpec::number(
    "NOTE",
    (LOWEST_NOTE as i32, HIGHEST_NOTE as i32),
    1,
    0,
    Unit::Note,
)
.assignable();

/// Names of the notes of an octave, from C.
const NOTE_NAMES: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];

/// The frequency of MIDI `note` raised by `cv` at one volt per octave, held
/// within [`FREQUENCY_RANGE`].
#[must_use]
pub fn frequency(note: u8, cv: MilliVolts) -> MilliHertz {
    let one = i64::from(fixed::ONE);
    let semitones = i64::from(note) - i64::from(REFERENCE_NOTE);
    // Octaves above A4, in 16.16; twenty either way is past the range.
    let octaves = (semitones * one / 12 + i64::from(cv) * one / 1_000).clamp(-20 * one, 20 * one);
    // The fraction of an octave through the table, the whole octaves as a
    // shift: a low note keeps every bit of its mantissa.
    let whole = octaves.div_euclid(one);
    let scaled = i64::from(REFERENCE_FREQUENCY) * fixed::exp2(octaves.rem_euclid(one));
    let frequency = if whole >= 0 {
        (scaled << whole) / one
    } else {
        (scaled >> -whole) / one
    };
    let (low, high) = FREQUENCY_RANGE;
    u32::try_from(frequency.clamp(i64::from(low), i64::from(high))).unwrap_or(high)
}

/// The name of MIDI `note`, such as `A4` or `C#3`.
#[must_use]
pub fn note_name(note: u8) -> TextBuf<4> {
    let mut name = TextBuf::<4>::new();
    write_name(&mut name, i32::from(note));
    name
}

/// Writes the name of MIDI `note`, which may lie below C-1 when a pitch
/// reaches down to a hertz.
fn write_name<const N: usize>(line: &mut TextBuf<N>, note: i32) {
    let octave = note.div_euclid(12) - 1;
    let index = usize::try_from(note.rem_euclid(12)).unwrap_or(0);
    let _ = write!(line, "{}{octave}", NOTE_NAMES[index]);
}

/// The pitch an input makes of `note`: added at one volt per octave, set at
/// one volt per octave from [`SET_NOTE`], or the frequency multiplied (5 V
/// leaving it, 10 V an octave up).
#[must_use]
pub fn frequency_from(note: u8, millivolts: MilliVolts, effect: Effect) -> MilliHertz {
    match effect {
        Effect::Add => frequency(note, millivolts),
        Effect::Set => frequency(SET_NOTE, millivolts),
        Effect::Mul => {
            let product = multiplied(i64::from(frequency(note, 0)), millivolts);
            let (low, high) = FREQUENCY_RANGE;
            MilliHertz::try_from(product.clamp(i64::from(low), i64::from(high))).unwrap_or(low)
        }
    }
}

/// A pitch in cents above MIDI note 0, a hundred a semitone: what a
/// sequencer that knows its pitch exactly shows without going through
/// hertz.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MidiPitch {
    /// Cents above MIDI note 0, C-1.
    pub cents: i32,
}

impl MidiPitch {
    /// `frequency`'s pitch, to the cent.
    #[must_use]
    pub fn of_frequency(frequency: MilliHertz) -> Self {
        let one = i64::from(fixed::ONE);
        // Both logarithms from the millihertz themselves, so that a pitch
        // near a hertz keeps its precision rather than a ratio truncated to
        // 16.16.
        let log2 = |millihertz: MilliHertz| fixed::log2(i64::from(millihertz.max(1)) * one);
        let octaves = log2(frequency).unwrap_or(0) - log2(REFERENCE_FREQUENCY).unwrap_or(0);
        let cents = (octaves * 1_200 + one / 2).div_euclid(one) + i64::from(REFERENCE_NOTE) * 100;
        Self {
            cents: i32::try_from(cents).unwrap_or(0),
        }
    }

    /// The nearest note, as a MIDI number, and how far the pitch lies from
    /// it in cents, from −50 to +49: halfway between two notes goes to the
    /// upper.
    #[must_use]
    pub const fn nearest(self) -> (i32, i32) {
        let note = (self.cents + 50).div_euclid(100);
        (note, self.cents - note * 100)
    }
}

/// The note nearest `frequency`, as a MIDI number, and how far the pitch
/// lies from it in cents, from −50 to +49.
#[must_use]
pub fn nearest_note(frequency: MilliHertz) -> (i32, i32) {
    MidiPitch::of_frequency(frequency).nearest()
}

/// The most characters a pitch's note takes: `C#-4` at a hertz, `D#10` at
/// 20 kHz.
pub const NOTE_CHARS: usize = 4;

/// The most characters a pitch's cents take: `+49c` and `-50c`.
pub const CENTS_CHARS: usize = 4;

/// A pitch as its nearest note and the cents it lies off it, apart, so that
/// a screen can set each in a column of its own: what a player tunes by,
/// where hertz must be worked out.
#[derive(Debug, Clone, Copy)]
pub struct PitchText {
    /// The nearest note, `A4` or `C#3`, at most [`NOTE_CHARS`].
    pub note: TextBuf<NOTE_CHARS>,
    /// The cents off it, `+ 0c` or `-12c`, always [`CENTS_CHARS`]: the
    /// sign first, the figure right-aligned after it, so that neither the
    /// sign nor the units jump as the pitch drifts across a tens.
    pub cents: TextBuf<CENTS_CHARS>,
}

/// `frequency` as its nearest note and the cents off it.
#[must_use]
pub fn pitch_text(frequency: MilliHertz) -> PitchText {
    midi_pitch_text(MidiPitch::of_frequency(frequency))
}

/// `pitch` as its nearest note and the cents off it.
#[must_use]
pub fn midi_pitch_text(pitch: MidiPitch) -> PitchText {
    let (note, cents) = pitch.nearest();
    let mut text = PitchText {
        note: TextBuf::new(),
        cents: TextBuf::new(),
    };
    write_name(&mut text.note, note);
    let sign = if cents < 0 { '-' } else { '+' };
    let _ = write!(text.cents, "{sign}{:>2}c", cents.unsigned_abs());
    text
}

/// A pitch on one line, `A4   + 0c` or `C#3  -12c`, for a place with
/// a single value.
///
/// Always [`PITCH_WIDTH`] characters, the name left in a field as wide as
/// the widest and the cents right in one as wide as `-50c`: in a monospace
/// font neither the name nor the figure moves when the pitch drifts by a
/// cent or crosses into the next note.
#[must_use]
pub fn write_pitch(frequency: MilliHertz) -> TextBuf<16> {
    let text = pitch_text(frequency);
    let mut line = TextBuf::<16>::new();
    let _ = write!(
        line,
        "{:<NOTE_CHARS$} {:>CENTS_CHARS$}",
        text.note.as_str(),
        text.cents.as_str()
    );
    line
}

/// Where the title row's pitch goes: the right edges of its note, over
/// `NOTE`'s value in the list below, and of its cents, over the inputs'
/// column. Each applet names its own, its columns being its own.
#[derive(Debug, Clone, Copy)]
pub struct PitchColumns {
    /// Right edge of the note, right-aligned in [`NOTE_CHARS`].
    pub note_right: i32,
    /// Right edge of the cents, always [`CENTS_CHARS`].
    pub cents_right: i32,
}

impl PitchColumns {
    /// Whether the widest note and cents both fit right of `used`, the
    /// first pixel the rest of the title row leaves free, a space apart
    /// from it and from each other: for a `const` assertion beside the
    /// applet's layout.
    #[must_use]
    #[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap)]
    // A note and its cents are a handful of characters.
    pub const fn fit_after(self, used: i32) -> bool {
        let advance = FONT_5X8.advance();
        let note_left = self.note_right - NOTE_CHARS as i32 * advance;
        let cents_left = self.cents_right - CENTS_CHARS as i32 * advance;
        used + advance <= note_left && self.note_right + advance <= cents_left
    }
}

/// The first pixel right of `line` drawn from `left` in the title's font:
/// where the title row's text ends, for [`PitchColumns::fit_after`].
#[must_use]
#[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap)]
// A title is a handful of characters.
pub const fn text_end(left: i32, line: &str) -> i32 {
    left + line.len() as i32 * FONT_5X8.advance()
}

/// Draws `frequency` at the right of the title row, in `columns`. The
/// note and the cents each have a place as wide as their widest
/// ([`NOTE_CHARS`], [`CENTS_CHARS`]), so neither moves the other however
/// the pitch drifts; an applet checks with [`PitchColumns::fit_after`]
/// that both clear the rest of its title.
pub fn draw_pitch(frame: &mut FrameBuffer, frequency: MilliHertz, columns: PitchColumns) {
    draw_midi_pitch(frame, MidiPitch::of_frequency(frequency), columns);
}

/// Draws `pitch` as [`draw_pitch`] draws a frequency.
pub fn draw_midi_pitch(frame: &mut FrameBuffer, pitch: MidiPitch, columns: PitchColumns) {
    let style = TextStyle::lit(&FONT_5X8).aligned(Alignment::Right);
    let pitch = midi_pitch_text(pitch);
    let note = Point::new(columns.note_right, 0);
    text::draw(frame, pitch.note.as_str(), note, style);
    let cents = Point::new(columns.cents_right, 0);
    text::draw(frame, pitch.cents.as_str(), cents, style);
}

/// The characters [`write_pitch`] always writes.
pub const PITCH_WIDTH: usize = NOTE_CHARS + 1 + CENTS_CHARS;

/// Where `frequency` sits from C1 to C8, in thousandths, an octave a
/// seventh of the course: the submenu's gauge of a pitch.
#[must_use]
pub fn pitch_permille(frequency: MilliHertz) -> i32 {
    let lowest = i64::from(self::frequency(LOWEST_NOTE, 0));
    let octaves = fixed::log2(i64::from(frequency) * i64::from(fixed::ONE) / lowest).unwrap_or(0);
    let span = i64::from(HIGHEST_NOTE - LOWEST_NOTE) / 12;
    i32::try_from(octaves * 1_000 / (span * i64::from(fixed::ONE))).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::{
        CENTS_CHARS, FREQUENCY_RANGE, HIGHEST_NOTE, LOWEST_NOTE, NOTE_CHARS, NOTE_SPEC, NOTE_SWEEP,
        PITCH_WIDTH, PitchColumns, SET_NOTE, frequency, frequency_from, nearest_note, note_name,
        pitch_permille, pitch_text, text_end, write_pitch,
    };
    use crate::acceleration::Turn;
    use crate::modulation::Effect;

    #[test]
    fn a4_is_440_hz_and_octaves_double() {
        assert_eq!(frequency(69, 0), 440_000);
        assert_eq!(frequency(81, 0), 880_000);
        assert_eq!(frequency(57, 0), 220_000);
        assert_eq!(frequency(69, 1_000), 880_000, "one volt, one octave");
        assert_eq!(frequency(69, -2_000), 110_000);
    }

    #[test]
    fn notes_are_named_with_their_octave() {
        assert_eq!(note_name(69).as_str(), "A4");
        assert_eq!(note_name(LOWEST_NOTE).as_str(), "C1");
        assert_eq!(note_name(61).as_str(), "C#4");
        assert_eq!(note_name(HIGHEST_NOTE).as_str(), "C8");
    }

    #[test]
    fn an_input_adds_sets_from_c4_or_multiplies_the_frequency() {
        assert_eq!(frequency_from(45, 1_000, Effect::Add), 220_000);
        assert_eq!(frequency_from(45, 0, Effect::Set), frequency(SET_NOTE, 0));
        assert_eq!(frequency_from(45, 5_000, Effect::Mul), 110_000);
        assert_eq!(frequency_from(45, 10_000, Effect::Mul), 220_000);
        assert_eq!(frequency_from(45, 0, Effect::Mul), FREQUENCY_RANGE.0);
        assert_eq!(NOTE_SWEEP, (-3_000, 4_000), "C1 to C8");
    }

    #[test]
    fn a_detent_is_a_semitone_from_c1_to_c8() {
        assert_eq!(NOTE_SPEC.turned(60, Turn::fine(3)), 63);
        assert_eq!(
            NOTE_SPEC.turned(60, Turn::fine(-100)),
            i32::from(LOWEST_NOTE)
        );
        assert_eq!(
            NOTE_SPEC.turned(60, Turn::fine(100)),
            i32::from(HIGHEST_NOTE)
        );
    }

    #[test]
    fn the_pitch_sits_on_its_course_in_octaves() {
        assert_eq!(pitch_permille(frequency(LOWEST_NOTE, 0)), 0);
        assert_eq!(pitch_permille(frequency(HIGHEST_NOTE, 0)), 1_000);
        let middle = pitch_permille(frequency(LOWEST_NOTE + 42, 0));
        assert!((499..=501).contains(&middle), "{middle}");
    }

    #[test]
    fn a_pitch_is_its_nearest_note_and_the_cents_off_it() {
        assert_eq!(write_pitch(440_000).as_str(), "A4   + 0c");
        assert_eq!(nearest_note(frequency(LOWEST_NOTE, 0)), (24, 0));
        assert_eq!(nearest_note(frequency(HIGHEST_NOTE, 0)), (108, 0));
        assert_eq!(nearest_note(446_000), (69, 23));
        assert_eq!(nearest_note(430_000), (69, -40));
        // Ten millivolts are twelve cents, a volt being twelve hundred.
        assert_eq!(write_pitch(frequency(61, 10)).as_str(), "C#4  +12c");
        // Sixty cents above A4 are nearer A#4.
        assert_eq!(nearest_note(frequency(69, 50)), (70, -40));
        assert_eq!(write_pitch(frequency(45, -20)).as_str(), "A2   -24c");
        // A hertz is far below C-1, and 20 kHz above C8.
        assert_eq!(nearest_note(FREQUENCY_RANGE.0), (-36, -38));
        assert_eq!(nearest_note(FREQUENCY_RANGE.1).0, 135);
        assert_eq!(write_pitch(FREQUENCY_RANGE.0).as_str(), "C-4  -38c");
    }

    #[test]
    fn the_title_must_leave_the_pitch_its_place() {
        let columns = PitchColumns {
            note_right: 98,
            cents_right: 126,
        };
        assert!(columns.fit_after(text_end(4, "SUPERSAW")));
        assert!(
            !columns.fit_after(text_end(40, "SUPERSAW")),
            "the note over the title"
        );
        let crowded = PitchColumns {
            note_right: 110,
            ..columns
        };
        assert!(
            !crowded.fit_after(text_end(4, "TONE")),
            "the note over the cents"
        );
    }

    #[test]
    fn a_pitch_takes_the_same_width_over_the_whole_range() {
        let (low, high) = FREQUENCY_RANGE;
        // Every few cents from a hertz to 20 kHz, the widest names and
        // the extreme cents included.
        let mut pitch = low;
        while pitch <= high {
            let line = write_pitch(pitch);
            assert_eq!(
                line.as_str().chars().count(),
                PITCH_WIDTH,
                "{}",
                line.as_str()
            );
            assert_eq!(line.as_str().as_bytes()[PITCH_WIDTH - 1], b'c');
            let text = pitch_text(pitch);
            assert!(text.note.as_str().len() <= NOTE_CHARS, "{}", line.as_str());
            assert_eq!(text.cents.as_str().len(), CENTS_CHARS, "{}", line.as_str());
            assert!(matches!(text.cents.as_str().as_bytes()[0], b'+' | b'-'));
            pitch += pitch / 1_000 + 1;
        }
        assert_eq!(write_pitch(high).as_str(), "D#10 + 8c");
        assert_eq!(write_pitch(frequency(69, 42)).as_str(), "A#4  -50c");
    }
}
