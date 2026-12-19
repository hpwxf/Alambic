//! What `ACIDITY`'s filter envelope does, drawn as it moves: the voice's own
//! envelope ([`FilterEnvelope`]) run at the tick rate on the applet's
//! parameters, its output (what `ENV` carries, accent sweep included) kept
//! for the last second and a half, one column at a time. The applet never
//! sees the voice a backend plays (journal/D-044); running the same
//! envelope on the same parameters draws what it does, without a copy of
//! its arithmetic, and whether `ENV` is routed to a jack or not. Its level
//! is also what another instance reads on `ENV` ([`Trace::level`]).
//!
//! The columns of an accented note are filled down to the bottom: a plain
//! note and an accented one differ by a couple of pixels only in height,
//! and the accent is what makes an acid line.

use super::dsp::{Acidity, ENV_ACCENT_MV, ENV_PEAK_MV, EnvelopeCoefficients, FilterEnvelope, Note};
use crate::framebuffer::FrameBuffer;
use crate::gfx::{self, Ink, Point};
use crate::platform::MilliVolts;

/// The rate the envelope runs at here: one step a millisecond.
const RATE_HZ: u32 = 1_000;

/// Microseconds a step of the envelope stands for.
const STEP_MICROS: u32 = 1_000_000 / RATE_HZ;

/// The most steps one update catches up on: a long pause (a freeze, a
/// stalled backend) is not replayed.
const MAX_STEPS: u32 = 64;

/// Steps of the envelope per column of the trace: 98 columns hold about
/// 1.6 s, a dozen sixteenths at 120 BPM.
const STEPS_PER_COLUMN: u8 = 16;

/// The bit of the column under way that marks an accented note, above its
/// height.
const ACCENTED: u8 = 0x80;

/// Columns kept, one pixel each: an even count, two to a byte.
pub const COLUMNS: usize = 98;

/// The trace's height in pixels: 0 V at the bottom, the envelope's peak
/// with a full accent at the top.
pub const HEIGHT: i32 = 14;

/// What the envelope depends on among the parameters: its coefficients are
/// prepared again only when it changes. Kept apart from the whole
/// [`Acidity`], which is three times its size, in an applet's state that the
/// engine's largest one sets (journal/D-038).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Key {
    resonance: u16,
    decay_ms: u16,
    accent: u16,
    note: Note,
}

impl Key {
    const OFF: Self = Self::of(&Acidity::OFF);

    const fn of(played: &Acidity) -> Self {
        Self {
            resonance: played.resonance,
            decay_ms: played.decay_ms,
            accent: played.accent,
            note: played.note,
        }
    }
}

/// The filter envelope run at the tick rate and the columns it drew.
#[derive(Debug, Clone)]
pub struct Trace {
    key: Key,
    coefficients: EnvelopeCoefficients,
    envelope: FilterEnvelope,
    /// Microseconds not yet turned into steps.
    pending_micros: u32,
    /// The column under way: its steps so far, and its highest point, with
    /// [`ACCENTED`] if an accented note sounded in it.
    steps: u8,
    current: u8,
    /// The index of the oldest column, the one the next replaces.
    next: u8,
    /// Each column's height in pixels, below [`HEIGHT`], two to a byte (the
    /// even column in the low half), and whether an accented note sounded
    /// in it, a bit each.
    heights: [u8; COLUMNS / 2],
    accents: [u8; COLUMNS.div_ceil(8)],
}

impl Trace {
    /// Silent: a flat line at the bottom.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            key: Key::OFF,
            coefficients: EnvelopeCoefficients::OFF,
            envelope: FilterEnvelope::NEW,
            pending_micros: 0,
            steps: 0,
            current: 0,
            next: 0,
            heights: [0; COLUMNS / 2],
            accents: [0; COLUMNS.div_ceil(8)],
        }
    }

    /// What the envelope puts out now, in millivolts: `ENV`'s level at the
    /// tick, which the other instances read (journal/D-048).
    #[must_use]
    pub fn level(&self) -> MilliVolts {
        self.envelope.output(&self.coefficients)
    }

    /// Column `index`: its height, and whether it was accented.
    fn column(&self, index: usize) -> (u8, bool) {
        let height = self.heights[index / 2] >> (4 * (index % 2)) & 0x0f;
        let accented = self.accents[index / 8] & (1 << (index % 8)) != 0;
        (height, accented)
    }

    /// Sets column `index` to `height` (below 16) and `accented`.
    fn set_column(&mut self, index: usize, height: u8, accented: bool) {
        let shift = 4 * (index % 2);
        let pair = &mut self.heights[index / 2];
        *pair = (*pair & !(0x0f << shift)) | ((height & 0x0f) << shift);
        let bit = 1 << (index % 8);
        let byte = &mut self.accents[index / 8];
        *byte = if accented { *byte | bit } else { *byte & !bit };
    }

    /// Runs the envelope under `played` for `elapsed_micros`, a step a
    /// millisecond, and keeps a column every [`STEPS_PER_COLUMN`] steps.
    pub fn follow(&mut self, played: &Acidity, elapsed_micros: u32) {
        let key = Key::of(played);
        if key != self.key {
            self.key = key;
            self.coefficients = EnvelopeCoefficients::new(played, RATE_HZ);
            self.envelope.apply(&self.coefficients, played.note);
        }
        self.pending_micros = self.pending_micros.saturating_add(elapsed_micros);
        let steps = (self.pending_micros / STEP_MICROS).min(MAX_STEPS);
        self.pending_micros %= STEP_MICROS;
        for _ in 0..steps {
            self.envelope.next(&self.coefficients);
            let height = height(self.level());
            self.current = (self.current & ACCENTED) | (self.current & !ACCENTED).max(height);
            if played.note.accented && played.note.strike != 0 {
                self.current |= ACCENTED;
            }
            self.steps += 1;
            if self.steps == STEPS_PER_COLUMN {
                let next = usize::from(self.next);
                let current = self.current;
                self.set_column(next, current & !ACCENTED, current & ACCENTED != 0);
                self.next = u8::try_from((next + 1) % COLUMNS).unwrap_or(0);
                self.steps = 0;
                self.current = 0;
            }
        }
    }

    /// Draws the columns as a line, oldest at `left`, the top at `top`, an
    /// accented note's filled down to the bottom, then a dotted playhead
    /// right of the newest.
    pub fn draw(&self, frame: &mut FrameBuffer, left: i32, top: i32) {
        let bottom = top + HEIGHT - 1;
        let mut previous: Option<Point> = None;
        for (x, i) in (left..).zip(0..COLUMNS) {
            let (height, accented) = self.column((usize::from(self.next) + i) % COLUMNS);
            let at = Point::new(x, bottom - i32::from(height));
            gfx::line(frame, previous.unwrap_or(at), at, Ink::Lit);
            if accented {
                gfx::line(frame, at, Point::new(x, bottom), Ink::Lit);
            }
            previous = Some(at);
        }
        let playhead = left + i32::try_from(COLUMNS).unwrap_or(0);
        gfx::dotted_vline(frame, playhead, top, HEIGHT, 2, Ink::Lit);
    }
}

impl Default for Trace {
    fn default() -> Self {
        Self::new()
    }
}

/// The envelope's output, in millivolts, as a height in pixels from the
/// bottom of the trace.
fn height(millivolts: MilliVolts) -> u8 {
    let top = ENV_PEAK_MV + ENV_ACCENT_MV;
    let pixels = millivolts.clamp(0, top) * (HEIGHT - 1) / top;
    u8::try_from(pixels).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::{COLUMNS, HEIGHT, STEPS_PER_COLUMN, Trace};
    use crate::apps::acidity::dsp::{Acidity, Note};

    fn played(strike: u8, gate: bool, accented: bool) -> Acidity {
        Acidity {
            resonance: 0,
            decay_ms: 200,
            accent: 1_000,
            note: Note {
                strike,
                gate,
                glide: false,
                accented,
            },
            ..Acidity::OFF
        }
    }

    /// The newest column.
    fn newest(trace: &Trace) -> u8 {
        trace
            .column((usize::from(trace.next) + COLUMNS - 1) % COLUMNS)
            .0
    }

    fn column(trace: &mut Trace, played: &Acidity) -> u8 {
        trace.follow(played, u32::from(STEPS_PER_COLUMN) * 1_000);
        newest(trace)
    }

    #[test]
    fn silence_stays_at_the_bottom_without_a_gate() {
        let mut trace = Trace::new();
        assert_eq!(column(&mut trace, &played(0, false, false)), 0);
    }

    #[test]
    fn a_strike_lifts_the_trace_and_the_decay_brings_it_down() {
        let mut trace = Trace::new();
        let peak = column(&mut trace, &played(1, true, false));
        assert_eq!(peak, 10, "4 V of 5");
        for _ in 0..20 {
            column(&mut trace, &played(1, true, false));
        }
        assert!(newest(&trace) < 2, "fallen after 320 ms");
    }

    #[test]
    fn an_accent_climbs_higher_than_a_plain_note_but_stays_in() {
        let peak = |accented| {
            let mut trace = Trace::new();
            column(&mut trace, &played(1, true, accented))
        };
        assert!(peak(true) > peak(false));
        assert!(i32::from(peak(true)) < HEIGHT);
    }

    #[test]
    fn an_accented_note_marks_its_columns_a_plain_one_does_not() {
        let marked = |accented| {
            let mut trace = Trace::new();
            trace.follow(
                &played(1, true, accented),
                u32::from(STEPS_PER_COLUMN) * 1_000,
            );
            trace
                .column((usize::from(trace.next) + COLUMNS - 1) % COLUMNS)
                .1
        };
        assert!(marked(true));
        assert!(!marked(false));
    }

    #[test]
    fn packed_columns_keep_their_neighbours() {
        let mut trace = Trace::new();
        for index in 0..COLUMNS {
            let height = u8::try_from(index % 14).unwrap();
            trace.set_column(index, height, index % 3 == 0);
        }
        trace.set_column(7, 13, true);
        trace.set_column(7, 2, false);
        for index in 0..COLUMNS {
            let expected = if index == 7 {
                (2, false)
            } else {
                (u8::try_from(index % 14).unwrap(), index % 3 == 0)
            };
            assert_eq!(trace.column(index), expected, "column {index}");
        }
    }

    #[test]
    fn time_is_kept_across_short_updates_and_a_pause_is_not_replayed() {
        let mut trace = Trace::new();
        let note = played(1, true, false);
        for _ in 0..u32::from(STEPS_PER_COLUMN) * 2 {
            trace.follow(&note, 500);
        }
        assert_eq!(trace.next, 1, "a column every 16 ms");
        trace.follow(&note, 10_000_000);
        assert_eq!(trace.next, 5, "64 steps at most");
    }
}
