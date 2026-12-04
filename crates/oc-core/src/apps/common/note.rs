//! `NOTE`, C1 to C8, and its pitch: equal temperament from A4 = 440 Hz, one
//! volt per octave, in `TONE`, `SUPERSAW` and `ACIDITY`; the notes' names in
//! `MELODY` and the parameter model too. An input adds to the note at one
//! volt per octave, sets it from C4 at 0 V, or multiplies its frequency.

use core::fmt::Write as _;

use crate::apps::param::{ParamSpec, Unit};
use crate::audio::MilliHertz;
use crate::fixed;
use crate::fmt::TextBuf;
use crate::modulation::{Effect, multiplied};
use crate::platform::MilliVolts;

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
    let octave = i32::from(note / 12) - 1;
    let _ = write!(name, "{}{octave}", NOTE_NAMES[usize::from(note % 12)]);
    name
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

/// A pitch as the title row shows it, `110.00 Hz`.
#[must_use]
pub fn write_hertz(frequency: MilliHertz) -> TextBuf<16> {
    let mut line = TextBuf::<16>::new();
    let hertz = frequency.saturating_add(5) / 10;
    let _ = write!(line, "{}.{:02} Hz", hertz / 100, hertz % 100);
    line
}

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
        FREQUENCY_RANGE, HIGHEST_NOTE, LOWEST_NOTE, NOTE_SPEC, NOTE_SWEEP, SET_NOTE, frequency,
        frequency_from, note_name, pitch_permille, write_hertz,
    };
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
        assert_eq!(NOTE_SPEC.turned(60, 3), 63);
        assert_eq!(NOTE_SPEC.turned(60, -100), i32::from(LOWEST_NOTE));
        assert_eq!(NOTE_SPEC.turned(60, 100), i32::from(HIGHEST_NOTE));
    }

    #[test]
    fn the_pitch_sits_on_its_course_in_octaves() {
        assert_eq!(pitch_permille(frequency(LOWEST_NOTE, 0)), 0);
        assert_eq!(pitch_permille(frequency(HIGHEST_NOTE, 0)), 1_000);
        let middle = pitch_permille(frequency(LOWEST_NOTE + 42, 0));
        assert!((499..=501).contains(&middle), "{middle}");
        assert_eq!(write_hertz(110_000).as_str(), "110.00 Hz");
    }
}
