//! The `ACIDITY` applet (journal/D-051): one voice in the manner of the
//! TB-303, its DSP in [`dsp`], reaching the outputs as a generator
//! ([`generator`], journal/D-044). Its `SHAPE` and `WIDTH` are
//! `SUPERSAW`'s, waveform drawn beside `SHAPE` included
//! ([`crate::apps::common::shape`]).
//!
//! `TR1` both strikes the notes (`STRIKE`, its rising edge) and gates them
//! (`GATE`, its level), `TR2` accents them (`ACC`), `TR3` makes them slide
//! (`SLIDE`); the routing page may plug other triggers or the ports of
//! another instance in (journal/D-046, D-048), and turn `GATE` off (`OPEN`:
//! it rests high). With `STRIKE` off too, nothing can strike: the VCA is
//! held open and `VCA DECAY` is inactive (journal/D-051, R7). A strike starts the
//! envelopes again, and `ACC` high then (or in the next two milliseconds)
//! accents it. A gate held from one note to the next with no strike between
//! ties them; with `LEGATO ON` the pitch slides to a new note once the gate
//! has been held a little past the strike, as the TB-303's does, and
//! `SLIDE` high slides it whatever the gate. A dropped gate lets the VCA
//! fall silent.
//!
//! The sound comes out on `OUT` (A by default), the filter envelope, accent
//! included, on `ENV` (B). The left encoder picks a setting, the right one
//! changes it; every setting but `LEGATO` takes an input, chosen in the
//! submenu its click opens (journal/D-036). `NOTE` takes `CV1` at start,
//! added at one volt per octave, as `SUPERSAW`'s; `CUTOFF` follows its input
//! at one volt per octave too, so that a pitch tracks it.

pub mod dsp;
pub mod face;
pub mod generator;
pub mod trace;

use crate::apps::fresh::{self, Blank, Unstarted};
use core::fmt::Write as _;

use self::dsp::{
    Acidity, FULL, HIGHEST_CUTOFF_HZ, LONGEST_DECAY_MS, LONGEST_SLIDE_MS, LONGEST_VCA_DECAY_MS,
    LOWEST_CUTOFF_HZ, Note, SHORTEST_DECAY_MS, SHORTEST_SLIDE_MS, SHORTEST_VCA_DECAY_MS,
    SQUARE_WIDTH, VCA_HOLD_MS,
};
use crate::acceleration::Turn;
use crate::apps::common::amount::{self, write_percent};
use crate::apps::common::level::{LEVEL_RATE, LEVEL_SPEC, level_text};
use crate::apps::common::note::{
    self, NOTE_SPEC, NOTE_SWEEP, PitchColumns, draw_pitch, frequency_from, note_name,
    pitch_permille, write_pitch,
};
use crate::apps::common::shape::{self, SHAPE_RATE, SHAPE_SPEC, WIDTH_RATE, WIDTH_SPEC};
use crate::apps::param::{ParamSpec, ParamValue, Refused, Unit};
use crate::apps::sound::Params;
use crate::apps::{
    App, AppId, InputKind, InputPort, InputSnapshot, InputSource, Port, Rest, TickContext,
};
use crate::audio::MilliHertz;
use crate::fixed;
use crate::fmt::TextBuf;
use crate::framebuffer::{FrameBuffer, HEIGHT_I32, ROW_HEIGHT, WIDTH_I32};
use crate::gfx::controls::{LIST_LEFT, SCROLL_WIDTH, TITLE_LEFT, row_highlight, scroll_bar};
use crate::gfx::{self, Ink, Point};
use crate::modulation::editor::Param;
use crate::modulation::pool::{AssignMenu, Assignments, AssignmentsMut};
use crate::modulation::{Assign, AssignLine, Rate, Source};
use crate::platform::{Button, CvChannel, MilliVolts, TRIGGER_CHANNELS};
use crate::text::fonts::{FONT_4X6, FONT_5X8};
use crate::text::{self, Alignment, TextStyle};

use self::face::{Face, Mood};
use self::trace::Trace;

/// The note at start, C2: a bass line.
pub const DEFAULT_NOTE: u8 = 36;

/// How long a gate must have been high before `LEGATO` slides: a pitch that
/// comes a millisecond after its gate (a sequencer's CV settling, a port
/// read a tick late) is a new note, not a slide.
pub const SETTLE_MICROS: u32 = 2_000;

/// One setting of the applet, in the order of the screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Setting {
    /// The note, C1 to C8.
    Note,
    /// The waveform, from a sawtooth to a pulse.
    Shape,
    /// The pulse's width, 5 to 50 % of the period.
    Width,
    /// The peak level of the sawtooth into the filter.
    Level,
    /// The filter's cutoff, 50 Hz to 10 kHz.
    Cutoff,
    /// The filter's resonance.
    Resonance,
    /// How far the envelope lifts the cutoff.
    EnvMod,
    /// The filter envelope's fall.
    Decay,
    /// What an accented note adds.
    Accent,
    /// How long a slide takes.
    Slide,
    /// The output's saturation.
    Drive,
    /// Whether a held gate slides to the next note.
    Legato,
    /// The VCA's fall while the gate is held, or none (`HOLD`).
    VcaDecay,
}

impl Setting {
    /// Every setting, top to bottom.
    pub const ALL: [Self; 13] = [
        Self::Note,
        Self::Shape,
        Self::Width,
        Self::Level,
        Self::Cutoff,
        Self::Resonance,
        Self::EnvMod,
        Self::Decay,
        Self::Accent,
        Self::Slide,
        Self::Drive,
        Self::Legato,
        Self::VcaDecay,
    ];

    /// The label on screen.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Note => "NOTE",
            Self::Shape => "SHAPE",
            Self::Width => "WIDTH",
            Self::Level => "LEVEL",
            Self::Cutoff => "CUTOFF",
            Self::Resonance => "RESO",
            Self::EnvMod => "ENV MOD",
            Self::Decay => "DECAY",
            Self::Accent => "ACCENT",
            Self::Slide => "SLIDE",
            Self::Drive => "DRIVE",
            Self::Legato => "LEGATO",
            Self::VcaDecay => "VCA DECAY",
        }
    }

    /// Where this setting's input is kept, its rank among the assignable
    /// parameters (journal/D-045): every setting but `LEGATO`, which takes
    /// none.
    const fn input_slot(self) -> Option<usize> {
        match self {
            Self::Legato => None,
            Self::VcaDecay => Some(Self::Legato as usize),
            setting => Some(setting as usize),
        }
    }

    /// How an input moves it, `NOTE` aside (its pitch is
    /// [`frequency_from`]'s); `None` for `LEGATO`.
    // Every bound here is in the thousands at most; `From` is not `const`.
    #[allow(clippy::cast_possible_wrap)]
    const fn rate(self) -> Option<Rate> {
        let rate = match self {
            Self::Note | Self::Legato => return None,
            // `SUPERSAW`'s.
            Self::Shape => SHAPE_RATE,
            Self::Width => WIDTH_RATE,
            Self::Level => LEVEL_RATE,
            Self::Resonance | Self::EnvMod | Self::Accent | Self::Drive => amount::RATE,
            // One volt an octave: the course is 7.64 octaves, 131 a volt.
            Self::Cutoff => Rate::new((0, FULL as i32), 0, (131, 1_000)),
            // Its course over 5 V.
            Self::Decay => Rate::new(
                (SHORTEST_DECAY_MS as i32, LONGEST_DECAY_MS as i32),
                SHORTEST_DECAY_MS as i32,
                (9, 25),
            ),
            Self::Slide => Rate::new(
                (SHORTEST_SLIDE_MS as i32, LONGEST_SLIDE_MS as i32),
                SHORTEST_SLIDE_MS as i32,
                (19, 500),
            ),
            // `HOLD` included.
            Self::VcaDecay => Rate::new(
                (SHORTEST_VCA_DECAY_MS as i32, VCA_HOLD_MS as i32),
                SHORTEST_VCA_DECAY_MS as i32,
                (3, 5),
            ),
        };
        Some(rate)
    }
}

/// The range of the signal that sweeps `setting` over all its values when
/// it follows its input (journal/D-036); `None` for `LEGATO`.
#[must_use]
pub fn sweep(setting: Setting) -> Option<(MilliVolts, MilliVolts)> {
    match setting {
        // C1 to C8 at one volt per octave, C4 at 0 V.
        Setting::Note => Some(NOTE_SWEEP),
        setting => setting.rate().map(Rate::sweep),
    }
}

/// What `ACIDITY` is set by (journal/D-043), in the order of the screen: one
/// per [`Setting`]. Amounts are in thousandths, read as percent with one
/// decimal; the cutoff too, on its course in octaves; times in
/// milliseconds; the level in millivolts, read as volts.
#[allow(clippy::cast_possible_wrap)]
// Every bound here is in the thousands at most.
pub const PARAM_SPECS: [ParamSpec; 13] = [
    NOTE_SPEC,
    SHAPE_SPEC,
    WIDTH_SPEC,
    LEVEL_SPEC,
    amount::spec("CUTOFF"),
    amount::spec("RESO"),
    amount::spec("ENV MOD"),
    ParamSpec::number(
        "DECAY",
        (SHORTEST_DECAY_MS as i32, LONGEST_DECAY_MS as i32),
        20,
        0,
        Unit::Milliseconds,
    )
    .assignable(),
    amount::spec("ACCENT"),
    ParamSpec::number(
        "SLIDE",
        (SHORTEST_SLIDE_MS as i32, LONGEST_SLIDE_MS as i32),
        5,
        0,
        Unit::Milliseconds,
    )
    .assignable(),
    amount::spec("DRIVE"),
    ParamSpec::toggle("LEGATO"),
    // In tenths of a second; its top, `VCA_HOLD_MS`, is `HOLD`.
    ParamSpec::number(
        "VCA DECAY",
        (SHORTEST_VCA_DECAY_MS as i32, VCA_HOLD_MS as i32),
        100,
        0,
        Unit::Milliseconds,
    )
    .assignable(),
];

/// What `ACIDITY` plays once its inputs moved its settings, and the note under
/// way.
pub const OBSERVABLES: [ParamSpec; 5] = [
    ParamSpec::number("FREQ", (0, 20_000_000), 1, 3, Unit::Hertz),
    ParamSpec::number("CUTOFF NOW", (0, 20_000), 1, 0, Unit::Hertz),
    ParamSpec::toggle("GATE"),
    ParamSpec::toggle("ACCENTED"),
    ParamSpec::toggle("GLIDE"),
];

/// What each setting takes at start: `CV1` added to the note, the V/oct an
/// oscillator is patched by; nothing for the others, so that an unplugged
/// input's noise moves nothing (journal/D-037, revision of 2026-11-18).
const DEFAULT_ASSIGNS: [(usize, Assign); 1] = [(
    0,
    Assign {
        input: Some(Source::Jack(CvChannel::One)),
        ..Assign::NONE
    },
)];

/// The panel's value of each setting at start, `NOTE` to `DRIVE`, then
/// `LEGATO` as 1 and `VCA DECAY`: C2, a sawtooth, 1.5 V, a cutoff near
/// 400 Hz, some resonance and envelope, half an accent, the TB-303's 60 ms
/// slide and three seconds of VCA.
const DEFAULTS: [i32; 13] = [
    DEFAULT_NOTE as i32,
    0,
    SQUARE_WIDTH as i32,
    1_500,
    400,
    600,
    500,
    400,
    500,
    60,
    0,
    1,
    LONGEST_VCA_DECAY_MS as i32,
];

/// Right edge of a setting's value, left of the input's name; of the
/// title's note too, over `NOTE`'s value.
const VALUE_RIGHT: i32 = 98;

/// The title's pitch: the note over `NOTE`'s value, the cents over the
/// inputs' column.
const PITCH: PitchColumns = PitchColumns {
    note_right: VALUE_RIGHT,
    cents_right: WIDTH_I32 - 2,
};

const _: () = assert!(PITCH.fit_after(note::text_end(TITLE_LEFT, AppId::Acidity.name())));

/// Settings shown per page: the oscillator's, the filter's, the playing's.
const PAGE_ROWS: usize = 4;

/// Pages of settings.
const PAGES: usize = Setting::ALL.len().div_ceil(PAGE_ROWS);

/// Top row of the lamps, the screen's last.
const LAMPS_TOP: i32 = 7 * ROW_HEIGHT;

/// Pixels between a lamp and the next label.
const LAMP_GAP: i32 = 3;

/// The smallest change of the pitch asked for that counts as a move, in
/// thousandths: 1 %, about 17 cents, above the noise of a CV input.
const PITCH_MOVE_PERMILLE: u32 = 10;

/// Where the trace of the cutoff starts: a pixel under the settings.
const TRACE_LEFT: i32 = 1;
const TRACE_TOP: i32 = 5 * ROW_HEIGHT + 1;

/// The top-left corner of the face's square, right of the trace's playhead,
/// its disc touching the bottom and the right of the screen, a pixel under
/// the settings.
const FACE_CORNER: Point = Point::new(
    WIDTH_I32 - 2 * face::RADIUS - 1,
    HEIGHT_I32 - 2 * face::RADIUS - 1,
);

/// The sound and its filter envelope, on A and B by default; a route may
/// turn either off to free the jack (journal/D-046). Both are rendered at
/// the audio rate: nothing another instance's assignment could read
/// (journal/D-048).
const PORTS: [Port; 2] = [Port::audio("OUT"), Port::audio("ENV")];

/// `TR1` gates the notes and strikes them, `TR2` accents them, `TR3`
/// slides them (revision of 2026-12-04 of journal/D-051). `GATE` rests
/// high: routed nowhere, it reads high. `STRIKE` is routed nowhere at
/// first and then follows `GATE`'s source, so that a gate plugged elsewhere
/// (another instance's) strikes too; plugged in itself, it strikes alone.
const INPUTS: [InputPort; 4] = [
    InputPort::new("GATE", InputKind::Trigger, GATE_LANE as usize).resting(Rest::High),
    InputPort::new("STRIKE", InputKind::Trigger, STRIKE_LANE)
        .reading(InputSource::Off)
        .resting(Rest::Follows(GATE_LANE)),
    InputPort::new("ACC", InputKind::Trigger, 1),
    InputPort::new("SLIDE", InputKind::Trigger, 2),
];

/// The trigger lane `GATE` reads, as [`Rest::Follows`] names it.
const GATE_LANE: u8 = 0;

/// The trigger lane `STRIKE` reads: when it reads nothing, `GATE` reads
/// nothing either, for `STRIKE` then follows it, and nothing can strike.
const STRIKE_LANE: usize = 3;

/// How long the `STRIKE` lamp stays lit after a strike, so that a trigger
/// of a millisecond shows.
const STRIKE_LAMP_MICROS: u32 = 50_000;

/// One TB-303 style voice.
#[derive(Debug, Clone)]
pub struct AcidityApp {
    selected: usize,
    /// The panel's value of each setting, in [`Setting::ALL`]'s order,
    /// `LEGATO` as 0 or 1.
    values: [i32; 13],
    /// The submenu of a setting's input; the inputs themselves are the
    /// host's (journal/D-056).
    assign_menu: AssignMenu,
    /// The note under way, as the voice takes it.
    note: Note,
    /// Whether `STRIKE` was high on the last tick, and how long since the
    /// last strike, saturating.
    striking: bool,
    since_strike_micros: u32,
    /// How long it has been low, saturating: what puts the face to sleep.
    idle_micros: u32,
    /// The pitch asked for since it last moved, for how long, saturating,
    /// and whether the move was to slide: what lights `SLIDE` and makes the
    /// face whistle while a slide is under way.
    pitch: MilliHertz,
    pitch_held_micros: u32,
    glided: bool,
    /// The mood shown, held across the gaps between notes.
    face: Face,
    /// The cutoff played, as it moved.
    trace: Trace,
    /// Whether anything can strike: `STRIKE` reads a source, its own or
    /// `GATE`'s. When nothing can, the VCA is held open and `VCA DECAY`
    /// is inactive (journal/D-051, R7).
    strikes: bool,
}

impl AcidityApp {
    /// C2, a sawtooth through a resonant filter; `CV1` on the note, no note
    /// struck.
    #[must_use]
    pub fn new() -> Self {
        fresh::blank(Self::blank).start()
    }

    /// What [`Self::new`] starts from, not yet started, so only to be
    /// started: only [`fresh`] holds the token it takes (journal/D-057).
    pub const fn blank(token: Blank) -> Unstarted<Self> {
        Unstarted::new(
            Self {
                selected: 0,
                values: DEFAULTS,
                assign_menu: AssignMenu::new(),
                note: Note {
                    strike: 0,
                    gate: false,
                    glide: false,
                    accented: false,
                },
                striking: false,
                since_strike_micros: u32::MAX,
                idle_micros: face::SLEEP_MICROS,
                pitch: 0,
                pitch_held_micros: 0,
                glided: false,
                face: Face::new(),
                trace: Trace::new(),
                // `STRIKE` follows `GATE`, on `TR1` at start.
                strikes: true,
            },
            token,
        )
    }

    /// Consumes one snapshot and returns what the outputs carry.
    pub fn update(&mut self, input: &InputSnapshot, assigned: &mut AssignmentsMut<'_>) -> Params {
        self.follow_panel(input, assigned);
        let assigned = &assigned.as_ref();
        self.assign_menu.read(input, assigned);
        self.follow_note(input);
        let played = self.acidity(assigned);
        self.trace.follow(&played, input.elapsed_micros);
        self.idle_micros = if self.note.gate {
            0
        } else {
            self.idle_micros.saturating_add(input.elapsed_micros)
        };
        self.follow_pitch(played.frequency, input.elapsed_micros);
        self.face.follow(self.mood(assigned), input.elapsed_micros);
        Params::acidity(played)
    }

    /// The submenu follows the panel while it is open; otherwise the left
    /// encoder picks a setting, the right one changes it, and its click
    /// opens the setting's submenu.
    fn follow_panel(&mut self, input: &InputSnapshot, assigned: &mut AssignmentsMut<'_>) {
        if self
            .assign_menu
            .follow(input, sweep(self.selected()), assigned)
        {
            return;
        }
        let pick = i32::try_from(self.selected).unwrap_or(0) + i32::from(input.controls.delta(0));
        let last = i32::try_from(Setting::ALL.len() - 1).unwrap_or(0);
        self.selected = usize::try_from(pick.clamp(0, last)).unwrap_or(0);
        if let (true, Some(slot)) = (
            input.buttons.tapped(Button::RightEncoder),
            self.selected().input_slot(),
        ) {
            self.assign_menu.open(slot);
        }
        let turn = input.turn(1);
        if !turn.is_still() {
            self.change(self.selected(), turn);
        }
    }

    /// Turns `setting` by `turn` (journal/D-059); an inactive one stays.
    fn change(&mut self, setting: Setting, turn: Turn) {
        let index = setting as usize;
        if !self.active(setting) {
            return;
        }
        if setting == Setting::Legato {
            // Any detent flips it.
            self.values[index] = 1 - self.values[index];
            return;
        }
        self.values[index] = PARAM_SPECS[index].turned(self.values[index], turn);
    }

    /// Follows the strike, the gate, the accent and the slide: a rising
    /// `STRIKE` strikes a note, accented if `ACC` is high then or within
    /// [`SETTLE_MICROS`]; the pitch slides while `SLIDE` is high, or with
    /// `LEGATO ON` while the gate is high that long after the strike.
    fn follow_note(&mut self, input: &InputSnapshot) {
        let [gate, accent, slide, strike] = input.triggers;
        if strike && !self.striking {
            self.note.strike = self.note.strike.wrapping_add(1);
            self.note.accented = accent;
            self.since_strike_micros = 0;
        } else {
            self.since_strike_micros = self
                .since_strike_micros
                .saturating_add(input.elapsed_micros);
            if self.since_strike_micros < SETTLE_MICROS {
                self.note.accented |= accent;
            }
        }
        self.striking = strike;
        self.note.gate = gate;
        let settled = self.since_strike_micros >= SETTLE_MICROS;
        self.note.glide = slide || (self.legato() && gate && settled);
    }

    /// What the outputs carry.
    #[must_use]
    pub fn params(&self, assigned: &Assignments<'_>) -> Params {
        Params::acidity(self.acidity(assigned))
    }

    /// What the voice plays: the settings moved by their inputs, and the
    /// note under way.
    #[must_use]
    pub fn acidity(&self, assigned: &Assignments<'_>) -> Acidity {
        let amount = |setting| u16::try_from(self.played(setting, assigned)).unwrap_or(0);
        Acidity {
            frequency: self.frequency(assigned),
            shape: amount(Setting::Shape),
            width: amount(Setting::Width),
            cutoff: amount(Setting::Cutoff),
            resonance: amount(Setting::Resonance),
            env_mod: amount(Setting::EnvMod),
            decay_ms: amount(Setting::Decay),
            vca_decay_ms: amount(Setting::VcaDecay),
            vca_open: !self.strikes,
            accent: amount(Setting::Accent),
            slide_ms: amount(Setting::Slide),
            drive: amount(Setting::Drive),
            amplitude: self.played(Setting::Level, assigned),
            note: self.note,
        }
    }

    /// The setting the right encoder changes.
    #[must_use]
    pub const fn selected(&self) -> Setting {
        Setting::ALL[self.selected]
    }

    /// The page of settings on screen, from 0: the selected setting's.
    #[must_use]
    pub const fn page(&self) -> usize {
        self.selected / PAGE_ROWS
    }

    /// The panel's value of `setting`, `LEGATO` as 0 or 1.
    #[must_use]
    pub const fn value(&self, setting: Setting) -> i32 {
        self.values[setting as usize]
    }

    /// Whether `setting` acts now: `VCA DECAY` does not when nothing can
    /// strike, the VCA held open.
    #[must_use]
    pub fn active(&self, setting: Setting) -> bool {
        setting != Setting::VcaDecay || self.strikes
    }

    /// Whether a held gate slides to the next note.
    #[must_use]
    pub const fn legato(&self) -> bool {
        self.values[Setting::Legato as usize] != 0
    }

    /// The note under way.
    #[must_use]
    pub const fn note(&self) -> Note {
        self.note
    }

    /// The input `setting` takes, `None` for `LEGATO`.
    #[must_use]
    pub fn assign(&self, setting: Setting, assigned: &Assignments<'_>) -> Option<Assign> {
        setting.input_slot().map(|slot| assigned.assign(slot))
    }

    /// The field picked in the selected setting's input submenu, `None`
    /// while it is closed.
    #[must_use]
    pub const fn assigning(&self) -> Option<AssignLine> {
        self.assign_menu.line()
    }

    /// The panel's value of `setting` moved by its input, if it has one.
    #[must_use]
    pub fn played(&self, setting: Setting, assigned: &Assignments<'_>) -> i32 {
        let panel = self.value(setting);
        match (
            setting.rate(),
            setting.input_slot().and_then(|slot| assigned.reading(slot)),
        ) {
            (Some(rate), Some((millivolts, effect))) => rate.apply(panel, millivolts, effect),
            _ => panel,
        }
    }

    /// The pitch played: the note and its input.
    #[must_use]
    pub fn frequency(&self, assigned: &Assignments<'_>) -> MilliHertz {
        let note = u8::try_from(self.value(Setting::Note)).unwrap_or(DEFAULT_NOTE);
        Setting::Note
            .input_slot()
            .and_then(|slot| assigned.reading(slot))
            .map_or(note::frequency(note, 0), |(millivolts, effect)| {
                frequency_from(note, millivolts, effect)
            })
    }

    /// Draws the title, a page of settings and their inputs, the cutoff
    /// played as it moved, the face and the lamps of the note under way;
    /// the selected setting's input submenu over them while it is open.
    pub fn render(
        &self,
        frame: &mut FrameBuffer,
        context: &TickContext,
        assigned: &Assignments<'_>,
    ) {
        frame.clear();
        let lit = TextStyle::lit(&FONT_5X8);
        let right = lit.aligned(Alignment::Right);
        let last = WIDTH_I32 - 1;
        text::draw(frame, AppId::Acidity.name(), Point::new(TITLE_LEFT, 0), lit);
        draw_pitch(frame, self.frequency(assigned), PITCH);

        let rows = i32::try_from(PAGE_ROWS).unwrap_or(4);
        scroll_bar(
            frame,
            0,
            ROW_HEIGHT,
            SCROLL_WIDTH,
            rows * ROW_HEIGHT,
            self.page(),
            PAGES,
        );
        let first = self.page() * PAGE_ROWS;
        let shown = &Setting::ALL[first..(first + PAGE_ROWS).min(Setting::ALL.len())];
        for (row, &setting) in (1..).zip(shown) {
            let top = row * ROW_HEIGHT;
            text::draw(
                frame,
                setting.label(),
                Point::new(LIST_LEFT + 1, top),
                lit.proportional(),
            );
            // A setting that follows its input has no use for the panel's
            // value: its input stands in its place. An inactive one says
            // so, whatever its input.
            if !self.active(setting)
                || !self
                    .assign(setting, assigned)
                    .is_some_and(|assign| assign.sets())
            {
                let value = self.value_text(setting, self.value(setting));
                text::draw(frame, value.as_str(), Point::new(VALUE_RIGHT, top), right);
            }
            if let Some(slot) = setting.input_slot() {
                assigned.draw_input(frame, slot, last - 1, top, lit);
            }
            if setting == Setting::Shape {
                let played = |setting| u16::try_from(self.played(setting, assigned)).unwrap_or(0);
                shape::draw(frame, top, played(Setting::Shape), played(Setting::Width));
            }
            if setting == self.selected() {
                row_highlight(frame, top, ROW_HEIGHT, Ink::Invert);
            }
        }
        self.trace.draw(frame, TRACE_LEFT, TRACE_TOP);
        face::draw(frame, FACE_CORNER, self.face.mood(), context.tick_count);
        self.draw_lamps(frame, assigned);
        if self.assign_menu.is_open() {
            self.render_submenu(frame, assigned);
        }
    }

    /// Keeps the pitch asked for, how long it has held and whether it moved
    /// to slide: a move under [`PITCH_MOVE_PERMILLE`] (the noise of a CV) is
    /// no move.
    fn follow_pitch(&mut self, frequency: MilliHertz, elapsed_micros: u32) {
        let step = self.pitch / 1_000 * PITCH_MOVE_PERMILLE;
        if frequency.abs_diff(self.pitch) > step {
            self.pitch = frequency;
            self.pitch_held_micros = 0;
            self.glided = self.note.glide;
        } else {
            self.pitch_held_micros = self.pitch_held_micros.saturating_add(elapsed_micros);
        }
    }

    /// Whether the pitch is on its way to a new one: it moved while the
    /// note slid, `SLIDE`'s time ago at most, and still slides. Not every
    /// note held with `LEGATO ON`, nor a note struck at a new pitch, whose
    /// slide only starts once the gate has settled.
    #[must_use]
    pub fn sliding(&self, assigned: &Assignments<'_>) -> bool {
        let slide_micros =
            u32::try_from(self.played(Setting::Slide, assigned)).unwrap_or(0) * 1_000;
        self.glided && self.note.glide && self.pitch_held_micros < slide_micros
    }

    /// What the note under way asks of the face: it whistles only while a
    /// slide is under way ([`Self::sliding`]).
    fn mood(&self, assigned: &Assignments<'_>) -> Mood {
        let hard = self.played(Setting::Resonance, assigned) >= face::GRIT
            || self.played(Setting::Drive, assigned) >= face::GRIT;
        Mood::of(self.note, self.sliding(assigned), hard, self.idle_micros)
    }

    /// The gate, the accent and the slide of the note under way, each a
    /// label and a round filled while it holds, packed left of the face.
    fn draw_lamps(&self, frame: &mut FrameBuffer, assigned: &Assignments<'_>) {
        // The small font: four names and their rounds fit left of the face.
        let lit = TextStyle::lit(&FONT_4X6);
        let lamps = [
            ("GATE", self.note.gate),
            ("STRIKE", self.since_strike_micros < STRIKE_LAMP_MICROS),
            ("ACC", self.note.accented && self.note.gate),
            ("SLIDE", self.sliding(assigned)),
        ];
        let mut left = TRACE_LEFT;
        for (label, on) in lamps {
            text::draw(frame, label, Point::new(left, LAMPS_TOP + 1), lit);
            let end = left + FONT_4X6.width_of(label);
            let centre = Point::new(end + 3, LAMPS_TOP + 3);
            if on {
                gfx::fill_circle(frame, centre, 2, Ink::Lit);
            } else {
                gfx::circle(frame, centre, 2, Ink::Lit);
            }
            left = centre.x + 2 + LAMP_GAP;
        }
    }

    /// The selected setting's input submenu over the main screen: the
    /// setting, the value played now and where both sit in its course
    /// (journal/D-036).
    fn render_submenu(&self, frame: &mut FrameBuffer, assigned: &Assignments<'_>) {
        let setting = self.selected();
        let (now, panel, played) = if setting == Setting::Note {
            let note = u8::try_from(self.value(Setting::Note)).unwrap_or(DEFAULT_NOTE);
            (
                write_pitch(self.frequency(assigned)),
                pitch_permille(note::frequency(note, 0)),
                pitch_permille(self.frequency(assigned)),
            )
        } else {
            let played = self.played(setting, assigned);
            let permille = |value| setting.rate().map_or(0, |rate: Rate| rate.permille(value));
            (
                self.value_text(setting, played),
                permille(self.value(setting)),
                permille(played),
            )
        };
        let param = Param {
            name: setting.label(),
            now: now.as_str(),
            zero_permille: 0,
            panel_permille: panel,
            now_permille: played,
        };
        self.assign_menu.render(frame, &param, assigned);
    }

    /// `value` of `setting` as the screen shows it; `VCA DECAY` inactive
    /// as `OPEN`, the word `GATE` shows for the same patch.
    fn value_text(&self, setting: Setting, value: i32) -> TextBuf<16> {
        let mut line = TextBuf::<16>::new();
        match setting {
            Setting::VcaDecay if !self.active(setting) => {
                let _ = write!(line, "OPEN");
            }
            Setting::Note => {
                let note = note_name(u8::try_from(value).unwrap_or(DEFAULT_NOTE));
                let _ = write!(line, "{}", note.as_str());
            }
            Setting::Level => return level_text(value),
            Setting::Cutoff => write_cutoff(&mut line, cutoff_hertz(value)),
            Setting::Decay | Setting::Slide => {
                let _ = write!(line, "{value} MS");
            }
            Setting::VcaDecay if value >= i32::from(VCA_HOLD_MS) => {
                let _ = write!(line, "HOLD");
            }
            Setting::VcaDecay => {
                let tenths = (value + 50) / 100;
                let _ = write!(line, "{}.{} S", tenths / 10, tenths % 10);
            }
            Setting::Legato => {
                let _ = write!(line, "{}", if self.legato() { "ON" } else { "OFF" });
            }
            Setting::Shape
            | Setting::Width
            | Setting::Resonance
            | Setting::EnvMod
            | Setting::Accent
            | Setting::Drive => {
                write_percent(&mut line, value);
            }
        }
        line
    }
}

/// The cutoff, in hertz, at `position` thousandths of its course, evenly in
/// octaves from [`LOWEST_CUTOFF_HZ`] to [`HIGHEST_CUTOFF_HZ`]: what the
/// voice computes in `f32`, here in 16.16 for the screen and the probe.
#[must_use]
pub fn cutoff_hertz(position: i32) -> u32 {
    let one = i64::from(fixed::ONE);
    let ratio = i64::from(HIGHEST_CUTOFF_HZ) * one / i64::from(LOWEST_CUTOFF_HZ);
    let course = fixed::log2(ratio).unwrap_or(0);
    let octaves = course * i64::from(position.clamp(0, i32::from(FULL))) / i64::from(FULL);
    let hertz = i64::from(LOWEST_CUTOFF_HZ) * fixed::exp2(octaves) / one;
    u32::try_from(hertz).unwrap_or(u32::from(HIGHEST_CUTOFF_HZ))
}

/// A cutoff in hertz as the screen shows it: `415HZ`, `2.4KHZ`.
fn write_cutoff<const N: usize>(line: &mut TextBuf<N>, hertz: u32) {
    let _ = if hertz < 1_000 {
        write!(line, "{hertz}HZ")
    } else {
        let tenths = (hertz + 50) / 100;
        write!(line, "{}.{}KHZ", tenths / 10, tenths % 10)
    };
}

impl App for AcidityApp {
    /// Nothing computed at start: the constant is the applet.
    fn start(&mut self, _: &Blank) {}

    /// Keeps the setting the panel picked during a freeze and the input
    /// submenu as it was left (journal/D-049); the values came through the
    /// parameter model. The note under way stays the live one's.
    fn adopt(&mut self, edited: &dyn core::any::Any) {
        if let Some(edited) = edited.downcast_ref::<Self>() {
            self.selected = edited.selected;
            self.assign_menu = edited.assign_menu;
        }
    }

    fn id(&self) -> AppId {
        AppId::Acidity
    }

    fn set_sourced(&mut self, sourced: [bool; TRIGGER_CHANNELS]) {
        self.strikes = sourced[STRIKE_LANE];
    }

    fn param_specs(&self) -> &'static [ParamSpec] {
        &PARAM_SPECS
    }

    /// `VCA DECAY` is inactive when nothing can strike; the probe and a
    /// patch still set it, its value kept for when it acts again.
    fn param_active(&self, index: usize) -> bool {
        Setting::ALL
            .get(index)
            .is_none_or(|&setting| self.active(setting))
    }

    fn get(&self, index: usize) -> Option<ParamValue> {
        let setting = *Setting::ALL.get(index)?;
        Some(if setting == Setting::Legato {
            ParamValue::Toggle(self.legato())
        } else {
            ParamValue::Number(self.values[index])
        })
    }

    fn set(&mut self, index: usize, value: ParamValue) -> Result<ParamValue, Refused> {
        let spec = PARAM_SPECS.get(index).ok_or(Refused::NoSuch)?;
        match spec.check(value)? {
            ParamValue::Number(number) => self.values[index] = number,
            ParamValue::Toggle(on) => self.values[index] = i32::from(on),
            ParamValue::Choice(_) => {}
        }
        self.get(index).ok_or(Refused::NoSuch)
    }

    fn observables(&self) -> &'static [ParamSpec] {
        &OBSERVABLES
    }

    fn observe(&self, index: usize, assigned: &Assignments<'_>) -> Option<ParamValue> {
        let value = match index {
            0 => ParamValue::Number(i32::try_from(self.frequency(assigned)).unwrap_or(i32::MAX)),
            1 => ParamValue::Number(
                i32::try_from(cutoff_hertz(self.played(Setting::Cutoff, assigned))).unwrap_or(0),
            ),
            2 => ParamValue::Toggle(self.note.gate),
            3 => ParamValue::Toggle(self.note.accented),
            4 => ParamValue::Toggle(self.note.glide),
            _ => return None,
        };
        Some(value)
    }

    fn assign_sweep(&self, index: usize) -> Option<(MilliVolts, MilliVolts)> {
        sweep(*Setting::ALL.get(index)?)
    }

    fn default_assigns(&self) -> &'static [(usize, Assign)] {
        &DEFAULT_ASSIGNS
    }

    fn output_ports(&self) -> &'static [Port] {
        &PORTS
    }

    fn input_ports(&self) -> &'static [InputPort] {
        &INPUTS
    }

    fn update(&mut self, input: &InputSnapshot, assigned: &mut AssignmentsMut<'_>) -> Params {
        AcidityApp::update(self, input, assigned)
    }

    fn render(&self, frame: &mut FrameBuffer, context: &TickContext, assigned: &Assignments<'_>) {
        AcidityApp::render(self, frame, context, assigned);
    }
}

impl Default for AcidityApp {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests;
