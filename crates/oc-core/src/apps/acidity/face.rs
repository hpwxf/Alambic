//! A face beside the trace that plays along with the note: the gate opens
//! its mouth, an accent widens its eyes, a slide makes it whistle, a hard
//! resonance or drive makes it grit its teeth, and a long silence puts it to
//! sleep. Nothing it shows is not on the screen already; it is there for
//! the fun of it.
//!
//! It follows the phrase rather than each note: a livelier mood shows at
//! once, a calmer one only after [`HOLD_MICROS`] of asking for it, so the
//! gaps between sixteenths do not make it twitch ([`Face`]).

use super::dsp::Note;
use crate::framebuffer::FrameBuffer;
use crate::gfx::{self, Ink, Point};

/// The face's radius: its circle is 23 pixels across.
pub const RADIUS: i32 = 11;

/// How long the gate must have been low before the face falls asleep.
pub const SLEEP_MICROS: u32 = 4_000_000;

/// From this amount of resonance or drive on (in thousandths), a note makes
/// the face grit its teeth.
pub const GRIT: i32 = 800;

/// How long a calmer mood must be asked for before it replaces the one
/// shown: longer than the gap between two sixteenths at 60 BPM.
pub const HOLD_MICROS: u32 = 250_000;

/// Ticks between two blinks at rest, and how long a blink lasts.
const BLINK_PERIOD: u64 = 3_000;
const BLINK_TICKS: u64 = 120;

/// What the face shows, from what the note does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mood {
    /// No note for a while: eyes shut, mouth flat.
    Asleep,
    /// No note: a smile, and a blink now and then.
    Resting,
    /// A note held: the mouth open.
    Singing,
    /// An accented note: the eyes wide, the mouth wider.
    Accented,
    /// The pitch sliding: eyes to the side, whistling.
    Sliding,
    /// A note through a hard resonance or drive: teeth gritted.
    Gritting,
}

impl Mood {
    /// What `note` shows while its gate is high, an accent first, then a
    /// slide (`sliding`: the pitch on its way to a new one), then a `hard`
    /// sound; at rest, sleep once the gate has been low long enough
    /// (`idle`, in microseconds).
    #[must_use]
    pub const fn of(note: Note, sliding: bool, hard: bool, idle: u32) -> Self {
        match (note.gate, note.accented, sliding, hard) {
            (false, ..) if idle >= SLEEP_MICROS => Self::Asleep,
            (false, ..) => Self::Resting,
            (true, true, ..) => Self::Accented,
            (true, false, true, _) => Self::Sliding,
            (true, false, false, true) => Self::Gritting,
            (true, false, false, false) => Self::Singing,
        }
    }
}

impl Mood {
    /// How lively the mood is: a livelier one replaces the one shown at
    /// once.
    const fn liveliness(self) -> u8 {
        match self {
            Self::Asleep => 0,
            Self::Resting => 1,
            Self::Singing => 2,
            Self::Gritting => 3,
            Self::Sliding => 4,
            Self::Accented => 5,
        }
    }
}

/// The mood shown, and how long a different one has been asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Face {
    mood: Mood,
    asked_micros: u32,
}

impl Face {
    /// Asleep, as before any note.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            mood: Mood::Asleep,
            asked_micros: 0,
        }
    }

    /// Takes the mood the note asks for, `elapsed_micros` after the last:
    /// a livelier one at once, a calmer one once it has been asked for
    /// [`HOLD_MICROS`] in a row.
    pub const fn follow(&mut self, wanted: Mood, elapsed_micros: u32) {
        if wanted.liveliness() > self.mood.liveliness() {
            self.mood = wanted;
            self.asked_micros = 0;
        } else if wanted.liveliness() == self.mood.liveliness() {
            self.asked_micros = 0;
        } else {
            self.asked_micros = self.asked_micros.saturating_add(elapsed_micros);
            if self.asked_micros >= HOLD_MICROS {
                self.mood = wanted;
                self.asked_micros = 0;
            }
        }
    }

    /// The mood shown.
    #[must_use]
    pub const fn mood(&self) -> Mood {
        self.mood
    }
}

impl Default for Face {
    fn default() -> Self {
        Self::new()
    }
}

/// One feature of the face, rows of `#` from its top-left corner, in the
/// face's square of `2 RADIUS + 1` pixels: dark on the lit disc.
#[derive(Debug, Clone, Copy)]
struct Sprite {
    left: i32,
    top: i32,
    rows: &'static [&'static [u8]],
}

/// A left eye; the right one is its mirror image.
const EYE_DOT: Sprite = Sprite {
    left: 7,
    top: 4,
    rows: &[b"##", b"##", b"##", b"##"],
};
/// Wide, with a glint.
const EYE_WIDE: Sprite = Sprite {
    left: 6,
    top: 3,
    rows: &[b".##.", b"##.#", b"####", b"####", b".##."],
};
const EYE_SHUT: Sprite = Sprite {
    left: 6,
    top: 6,
    rows: &[b"####"],
};
/// Glancing to the right, drawn twice as it is.
const EYE_SIDE: Sprite = Sprite {
    left: 8,
    top: 4,
    rows: &[b"##", b"##", b"##", b"##"],
};
const EYE_SQUINT: Sprite = Sprite {
    left: 6,
    top: 4,
    rows: &[b"#..", b"##.", b".##", b"##.", b"#.."],
};

const MOUTH_SMILE: Sprite = Sprite {
    left: 5,
    top: 12,
    rows: &[
        b"#...........#",
        b"##.........##",
        b".###.....###.",
        b"...#######...",
    ],
};
/// Open, filled.
const MOUTH_OPEN: Sprite = Sprite {
    left: 6,
    top: 12,
    rows: &[
        b"###########",
        b"###########",
        b".#########.",
        b"..#######..",
        b"....###....",
    ],
};
/// Wide open, the tongue showing.
const MOUTH_WIDE: Sprite = Sprite {
    left: 5,
    top: 12,
    rows: &[
        b"#############",
        b"#############",
        b".###########.",
        b"..###...###..",
        b"...#.....#...",
        b"....#####....",
    ],
};
const MOUTH_WHISTLE: Sprite = Sprite {
    left: 12,
    top: 13,
    rows: &[b".##.", b"#..#", b"#..#", b".##."],
};
/// Gritted: the teeth lit between dark lines.
const MOUTH_TEETH: Sprite = Sprite {
    left: 5,
    top: 13,
    rows: &[
        b"#############",
        b"#..#..#..#..#",
        b"#############",
        b"#..#..#..#..#",
        b"#############",
    ],
};
const MOUTH_FLAT: Sprite = Sprite {
    left: 8,
    top: 15,
    rows: &[b"#######"],
};

/// Columns between the left eye and the right one, as [`EYE_DOT`] spaces
/// them.
const EYE_SPACING: i32 = 7;

/// Where a sprite goes: as drawn, mirrored across the face's middle column
/// (the right eye of a pair), or moved [`EYE_SPACING`] to the right as
/// drawn (a right eye that looks the same way as the left).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Place {
    AsDrawn,
    Mirrored,
    Moved,
}

/// Draws the face showing `mood` in the square whose top-left corner is
/// `corner`; `tick` paces the blinks at rest.
pub fn draw(frame: &mut FrameBuffer, corner: Point, mood: Mood, tick: u64) {
    // A lit disc, the features dark on it: the yellow smiley's look.
    let centre = Point::new(corner.x + RADIUS, corner.y + RADIUS);
    gfx::fill_circle(frame, centre, RADIUS, Ink::Lit);
    let blinking = tick % BLINK_PERIOD < BLINK_TICKS;
    let (eye, mouth) = match mood {
        Mood::Asleep => (EYE_SHUT, MOUTH_FLAT),
        Mood::Resting if blinking => (EYE_SHUT, MOUTH_SMILE),
        Mood::Resting => (EYE_DOT, MOUTH_SMILE),
        Mood::Singing => (EYE_DOT, MOUTH_OPEN),
        Mood::Accented => (EYE_WIDE, MOUTH_WIDE),
        Mood::Sliding => (EYE_SIDE, MOUTH_WHISTLE),
        Mood::Gritting => (EYE_SQUINT, MOUTH_TEETH),
    };
    // Both eyes glance the same way.
    let right = if mood == Mood::Sliding {
        Place::Moved
    } else {
        Place::Mirrored
    };
    sprite(frame, corner, eye, Place::AsDrawn);
    sprite(frame, corner, eye, right);
    sprite(frame, corner, mouth, Place::AsDrawn);
}

/// Draws `sprite` in the face whose square starts at `corner`, at `place`.
fn sprite(frame: &mut FrameBuffer, corner: Point, sprite: Sprite, place: Place) {
    let last = 2 * RADIUS;
    for (y, row) in (sprite.top..).zip(sprite.rows) {
        for (x, &cell) in (sprite.left..).zip(row.iter()) {
            if cell != b'#' {
                continue;
            }
            let x = match place {
                Place::AsDrawn => x,
                Place::Mirrored => last - x,
                Place::Moved => x + EYE_SPACING,
            };
            gfx::pixel(frame, corner.x + x, corner.y + y, Ink::Dark);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Face, HOLD_MICROS, Mood, SLEEP_MICROS};
    use crate::apps::acidity::dsp::Note;

    fn note(gate: bool, accented: bool, glide: bool) -> Note {
        Note {
            strike: 1,
            gate,
            glide,
            accented,
        }
    }

    #[test]
    fn an_accent_beats_a_slide_and_a_slide_beats_a_hard_sound() {
        assert_eq!(
            Mood::of(note(true, true, true), true, true, 0),
            Mood::Accented
        );
        assert_eq!(
            Mood::of(note(true, false, true), true, true, 0),
            Mood::Sliding
        );
        assert_eq!(
            Mood::of(note(true, false, true), false, true, 0),
            Mood::Gritting
        );
        assert_eq!(
            Mood::of(note(true, false, false), false, false, 0),
            Mood::Singing
        );
    }

    #[test]
    fn a_long_silence_puts_it_to_sleep() {
        let rest = note(false, true, true);
        assert_eq!(Mood::of(rest, true, true, 0), Mood::Resting);
        assert_eq!(Mood::of(rest, true, true, SLEEP_MICROS), Mood::Asleep);
    }

    #[test]
    fn a_livelier_mood_shows_at_once_a_calmer_one_waits() {
        let mut face = Face::new();
        face.follow(Mood::Accented, 1_000);
        assert_eq!(face.mood(), Mood::Accented, "at once");
        face.follow(Mood::Singing, HOLD_MICROS - 1);
        assert_eq!(face.mood(), Mood::Accented, "not yet");
        face.follow(Mood::Singing, 1);
        assert_eq!(face.mood(), Mood::Singing);
    }

    #[test]
    fn the_gaps_between_sixteenths_do_not_make_it_twitch() {
        let mut face = Face::new();
        // Sixteenths at 120 BPM: 70 ms of gate, 55 ms without, for a second.
        for _ in 0..8 {
            for _ in 0..70 {
                face.follow(Mood::Singing, 1_000);
                assert_eq!(face.mood(), Mood::Singing);
            }
            for _ in 0..55 {
                face.follow(Mood::Resting, 1_000);
                assert_eq!(face.mood(), Mood::Singing, "still singing between notes");
            }
        }
        for _ in 0..250 {
            face.follow(Mood::Resting, 1_000);
        }
        assert_eq!(face.mood(), Mood::Resting, "at rest after a quarter second");
    }
}
