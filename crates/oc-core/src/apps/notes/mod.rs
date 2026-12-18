//! The Notes applet (journal/D-058): `MELODY`'s pitches without its rhythm,
//! a looping sequence of random but controllable notes, clocked from
//! outside.
//!
//! Each rising edge on `CLOCK` moves to the next step, redrawing it first
//! with the chance `CHANGE` ([`sequence`]); a rising edge on `RESET` arms the
//! sequence, so the next clock plays its first step, and is read before the
//! clock of the same tick. `NOTE` carries the step's note, quantised to
//! `SCALE` from `ROOT`, moved by `OCTAVE` and `TRANSPOSE`; `CH1` and `CH2`
//! a chord stacked in the scale on it; `GATE` the `GATE` input as it reads
//! on this very tick, so that a module downstream that samples the pitch
//! on the gate's edge reads the new one. The `GATE` input routed to `OFF`
//! follows `CLOCK`: alone, `NOTES` gives a gate as wide as its clock.
//!
//! `WEAVE`'s `TRIG1` on `CLOCK`, its `GATE1` on `GATE` and the reset of
//! both on `RESET` make the pair play a note per step that plays: what `MELODY` plays when
//! every step does.
//!
//! Panel: the left encoder picks a setting, the right one changes it; the
//! right switch opens the setting's input submenu, or rerolls the whole
//! sequence on `REROLL`. The left switch enters the sequence at the bottom of
//! the screen: there the left encoder picks a step, the right one moves its
//! note through the scale, the right switch draws that step anew, on a
//! click or a long press, which there is not the freeze's, and the left
//! switch leaves.

pub mod sequence;

use core::fmt::Write as _;

use self::sequence::{Draw, MAX_JUMP, MAX_STEPS, Places, Sequence};
use crate::acceleration::Turn;
use crate::apps::common::marks;
use crate::apps::common::note::{self, MidiPitch, PitchColumns, draw_midi_pitch};
use crate::apps::common::steps::{HIGH_MV, playhead, wrapped, write_percent, write_signed};
use crate::apps::fresh::{self, Blank, Unstarted};
use crate::apps::melody::scale::{
    CHORD_NAMES, Chord, Pitch, ROOT_NAMES, SCALE_NAMES, Scale, chord,
};
use crate::apps::melody::window::{MAX_PERCENT, MAX_SPREAD, PLACE_MAX, Part, Window};
use crate::apps::param::{Kind, ParamSpec, ParamValue, Refused, Unit};
use crate::apps::sound::Params;
use crate::apps::{
    App, AppId, InputKind, InputPort, InputSnapshot, InputSource, Port, Rest, TickContext,
};
use crate::fmt::TextBuf;
use crate::framebuffer::{FrameBuffer, HEIGHT_I32, ROW_HEIGHT, WIDTH_I32};
use crate::gfx::controls::{LIST_LEFT, SCROLL_WIDTH, TITLE_LEFT, row_highlight, scroll_bar};
use crate::gfx::{self, Ink, Point};
use crate::modulation::editor::Param;
use crate::modulation::pool::{AssignMenu, Assignments, AssignmentsMut};
use crate::modulation::{Assign, Rate};
use crate::platform::{Button, CV_CHANNELS, MilliVolts};
use crate::render_cache::RenderCache;
use crate::text::fonts::FONT_5X8;
use crate::text::{self, Alignment, TextStyle};
use crate::walk::Walk;

/// The MIDI note at 0 V: C4, as `SUPERSAW` and `TONE` read their `NOTE`.
const ZERO_VOLT_NOTE: i32 = 60;

/// Settings shown per page, under the title bar and above the sequence.
const PAGE_ROWS: usize = 4;

/// Pages of settings.
const PAGES: usize = ROWS.len().div_ceil(PAGE_ROWS);

/// Top of the notes, a row under the last setting.
const NOTES_TOP: i32 = 5 * ROW_HEIGHT + 1;

/// A note's mark: two rows.
const MARK_HEIGHT: i32 = 2;

/// Right edge of the value column, left of the input column.
const VALUE_RIGHT: i32 = 98;

/// The column of the marks of `SPREAD`, `CENTER` and `BIAS`, one above the
/// other on their page: centred between the longest label, `SPREAD`, and
/// the widest value, `-100%` (`48 ST` as wide), so that none moves.
const MARKS_LEFT: i32 = marks::left(LIST_LEFT + 2, "SPREAD", VALUE_RIGHT, "-100%");

const _: () = assert!(marks::fit(
    MARKS_LEFT,
    LIST_LEFT + 2,
    "SPREAD",
    VALUE_RIGHT,
    "-100%"
));

/// Right edge of the input column.
const INPUT_RIGHT: i32 = WIDTH_I32 - 3;

/// Left edge of the title's step, `06/16`.
const STEP_LEFT: i32 = 48;

/// The title's pitch: the note over the values' column, the cents over the
/// inputs'.
const PITCH: PitchColumns = PitchColumns {
    note_right: VALUE_RIGHT,
    cents_right: INPUT_RIGHT,
};

// The title ends before the step, and the step leaves the pitch its place.
const _: () = assert!(note::text_end(TITLE_LEFT, "NOTES") < STEP_LEFT);
const _: () = assert!(PITCH.fit_after(note::text_end(STEP_LEFT, "00/00")));

/// Steps at start: `MELODY`'s.
const DEFAULT_LENGTH: u8 = 8;

/// How long `REROLL` reads `DONE` after a reroll.
const REROLLED_MICROS: u32 = 500_000;

/// Pixels between the two fields of a row.
const FIELD_GAP: i32 = 6;

/// The inversion's arrow: five columns.
const ARROW_WIDTH: i32 = 5;

/// The most semitones `TRANSPOSE` moves the notes by, either way.
pub const MAX_TRANSPOSE: i32 = 24;

/// The most octaves `OCTAVE` moves the whole by, either way.
pub const MAX_OCTAVE: i32 = 3;

/// [`Setting::Invert`]'s range: the upper tone down an octave (−1), the
/// chord as stacked (0), the lower tone up an octave (+1).
pub const MAX_INVERSION: i32 = 1;

/// [`Setting::Jump`]'s values: a free draw, one that never repeats the
/// step before, a walk of 1 to 7 degrees.
pub const JUMP_NAMES: [&str; 2 + MAX_JUMP as usize] =
    ["OFF", "NO REP", "1", "2", "3", "4", "5", "6", "7"];

/// What the panel sets, one field each, in the order of the parameters: the
/// index of each but `REROLL` is its parameter's. The screen lays them out
/// in [`ROWS`], some two to a row, and the left encoder walks them in
/// [`FIELDS`]' order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Setting {
    /// Steps in the loop.
    Length,
    /// The chance a step is redrawn as the clock reaches it.
    Chance,
    /// The scale's root.
    Root,
    /// The scale the notes are quantised to.
    Scale,
    /// The chord on `CH1` and `CH2`.
    Chord,
    /// Its inversion.
    Invert,
    /// Octaves the whole moves by.
    Octave,
    /// Semitones the notes move by before they are quantised.
    Transpose,
    /// How a step is drawn: an even place, one whose note does not repeat
    /// the step before's, or a walk of up to so many degrees from it.
    Jump,
    /// The window's width, in semitones.
    Spread,
    /// The window's place around the root.
    Center,
    /// The curve the steps' places are bent by in the window.
    Bias,
    /// Draws the whole melody anew.
    Reroll,
}

impl Setting {
    /// Every setting, in the order of the parameters, the action last.
    pub const ALL: [Self; 13] = [
        Self::Length,
        Self::Chance,
        Self::Root,
        Self::Scale,
        Self::Chord,
        Self::Invert,
        Self::Octave,
        Self::Transpose,
        Self::Jump,
        Self::Spread,
        Self::Center,
        Self::Bias,
        Self::Reroll,
    ];

    /// Its parameter's index, `None` for `REROLL`, an action.
    const fn param(self) -> Option<usize> {
        match self {
            Self::Reroll => None,
            other => Some(other as usize),
        }
    }

    /// Where this setting's input is kept, `None` for one that takes none:
    /// its rank among the assignable parameters (journal/D-045).
    const fn input_slot(self) -> Option<usize> {
        match self {
            Self::Length => Some(0),
            Self::Chance => Some(1),
            Self::Transpose => Some(2),
            Self::Spread => Some(3),
            Self::Center => Some(4),
            Self::Bias => Some(5),
            _ => None,
        }
    }

    /// How an input moves it: `MELODY`'s rates.
    #[expect(
        clippy::cast_possible_wrap,
        clippy::cast_possible_truncation,
        reason = "every bound here is below a hundred; `From` is not `const`"
    )]
    const fn rate(self) -> Option<Rate> {
        let rate = match self {
            // Four steps a volt.
            Self::Length => Rate::new((1, MAX_STEPS as i32), 1, (1, 250)),
            // One volt an octave.
            Self::Transpose => Rate::new((-MAX_TRANSPOSE, MAX_TRANSPOSE), 0, (12, 1_000)),
            // One volt an octave of width.
            Self::Spread => Rate::new((0, MAX_SPREAD as i32), 0, (12, 1_000)),
            // 20 % a volt.
            Self::Chance => Rate::new((0, 100), 0, (1, 50)),
            Self::Center | Self::Bias => {
                Rate::new((-(MAX_PERCENT as i32), MAX_PERCENT as i32), 0, (1, 50))
            }
            _ => return None,
        };
        Some(rate)
    }

    const fn label(self) -> &'static str {
        match self {
            Self::Length => "LENGTH",
            Self::Chance => "CHANGE",
            Self::Root => "ROOT",
            Self::Scale => "SCALE",
            Self::Chord => "CHORD",
            Self::Invert => "INVERT",
            Self::Octave => "OCTAVE",
            Self::Transpose => "TRANSPOSE",
            Self::Jump => "JUMP",
            Self::Spread => "SPREAD",
            Self::Center => "CENTER",
            Self::Bias => "BIAS",
            Self::Reroll => "REROLL",
        }
    }
}

/// The fields in the order the left encoder walks them: [`ROWS`] read
/// left to right, top to bottom.
pub const FIELDS: [Setting; 13] = [
    Setting::Length,
    Setting::Chance,
    Setting::Root,
    Setting::Scale,
    Setting::Chord,
    Setting::Invert,
    Setting::Octave,
    Setting::Transpose,
    Setting::Jump,
    Setting::Reroll,
    Setting::Spread,
    Setting::Center,
    Setting::Bias,
];

/// The rows of the screen, four a page: the loop, its key and its chord;
/// the pitch, how steps are drawn and the action; the window they sound
/// in.
pub const ROWS: [&[Setting]; 11] = [
    &[Setting::Length],
    &[Setting::Chance],
    &[Setting::Root, Setting::Scale],
    &[Setting::Chord, Setting::Invert],
    &[Setting::Octave],
    &[Setting::Transpose],
    &[Setting::Jump],
    &[Setting::Reroll],
    &[Setting::Spread],
    &[Setting::Center],
    &[Setting::Bias],
];

/// The row `setting` is on.
fn row_of(setting: Setting) -> usize {
    ROWS.iter()
        .position(|row| row.contains(&setting))
        .unwrap_or(0)
}

/// How the screen labels a row: its field's name, or for two, what they
/// make together.
fn row_label(row: &[Setting]) -> &'static str {
    match row {
        [Setting::Root, Setting::Scale] => "KEY",
        [first, ..] => first.label(),
        [] => "",
    }
}

/// The signal that sweeps `setting` over all its values when it follows its
/// input; `None` for a setting that takes no input.
#[must_use]
pub fn sweep(setting: Setting) -> Option<(MilliVolts, MilliVolts)> {
    setting.rate().map(Rate::sweep)
}

/// What the panel sets, inputs aside.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Settings {
    /// Steps in the loop.
    pub length: u8,
    /// The chance a step is redrawn, in percent.
    pub chance_percent: u8,
    /// The scale.
    pub scale: Scale,
    /// The root, 0 for C.
    pub root: u8,
    /// Octaves the whole moves by.
    pub octave: i8,
    /// Semitones the notes move by before they are quantised.
    pub transpose: i8,
    /// The window the steps' places sound in.
    pub window: Window,
    /// See [`Draw::jump`].
    pub jump: u8,
    /// See [`Draw::repeat`]; `JUMP`'s `NO REP` when `false` without a walk.
    pub repeat: bool,
    /// The chord on `CH1` and `CH2`.
    pub chord: Chord,
    /// Its inversion, −1 to +1.
    pub inversion: i8,
}

impl Settings {
    /// The settings at start: `MELODY`'s.
    pub const DEFAULT: Self = Self {
        length: DEFAULT_LENGTH,
        chance_percent: 0,
        scale: Draw::DEFAULT.scale,
        root: 0,
        octave: 0,
        transpose: 0,
        window: Window::DEFAULT,
        jump: Draw::DEFAULT.jump,
        repeat: Draw::DEFAULT.repeat,
        chord: Chord::Triad,
        inversion: 0,
    };

    /// How a new note is drawn with these settings.
    #[must_use]
    pub const fn draw(&self) -> Draw {
        Draw {
            scale: self.scale,
            window: self.window,
            jump: self.jump,
            repeat: self.repeat,
        }
    }

    /// The value of a setting that takes an input, as a number.
    fn number(&self, setting: Setting) -> i32 {
        match setting {
            Setting::Length => i32::from(self.length),
            Setting::Chance => i32::from(self.chance_percent),
            Setting::Transpose => i32::from(self.transpose),
            Setting::Spread => i32::from(self.window.spread),
            Setting::Center => i32::from(self.window.center),
            Setting::Bias => i32::from(self.window.bias),
            _ => 0,
        }
    }

    /// Sets a setting that takes an input from a number within its bounds.
    fn set_number(&mut self, setting: Setting, value: i32) {
        let byte = u8::try_from(value).unwrap_or(0);
        let signed = i8::try_from(value).unwrap_or(0);
        match setting {
            Setting::Length => self.length = byte,
            Setting::Chance => self.chance_percent = byte,
            Setting::Transpose => self.transpose = signed,
            Setting::Spread => self.window.spread = byte,
            Setting::Center => self.window.center = signed,
            Setting::Bias => self.window.bias = signed,
            _ => {}
        }
    }
}

/// What `NOTES` is set by (journal/D-043), in the order of the parameters.
#[expect(
    clippy::cast_possible_wrap,
    clippy::cast_possible_truncation,
    reason = "every bound here is below a hundred; `From` is not `const`"
)]
pub const PARAM_SPECS: [ParamSpec; 12] = [
    ParamSpec::number("LENGTH", (1, MAX_STEPS as i32), 1, 0, Unit::None).assignable(),
    ParamSpec::number("CHANGE", (0, 100), 1, 0, Unit::Percent).assignable(),
    ParamSpec::choice("ROOT", &ROOT_NAMES),
    ParamSpec::choice("SCALE", &SCALE_NAMES),
    ParamSpec::choice("CHORD", &CHORD_NAMES),
    ParamSpec::number("INVERT", (-MAX_INVERSION, MAX_INVERSION), 1, 0, Unit::None),
    ParamSpec::number("OCTAVE", (-MAX_OCTAVE, MAX_OCTAVE), 1, 0, Unit::None),
    ParamSpec::number(
        "TRANSPOSE",
        (-MAX_TRANSPOSE, MAX_TRANSPOSE),
        1,
        0,
        Unit::None,
    )
    .assignable(),
    ParamSpec::choice("JUMP", &JUMP_NAMES),
    ParamSpec::number("SPREAD", (0, MAX_SPREAD as i32), 1, 0, Unit::None).assignable(),
    ParamSpec::number(
        "CENTER",
        (-(MAX_PERCENT as i32), MAX_PERCENT as i32),
        1,
        0,
        Unit::Percent,
    )
    .assignable(),
    ParamSpec::number(
        "BIAS",
        (-(MAX_PERCENT as i32), MAX_PERCENT as i32),
        1,
        0,
        Unit::Percent,
    )
    .assignable(),
];

/// What `NOTES` can be read for: the step playing (from 1) and the note
/// `NOTE` carries.
#[expect(
    clippy::cast_possible_wrap,
    clippy::cast_possible_truncation,
    reason = "`MAX_STEPS` is 32; `From` is not `const`"
)]
pub const OBSERVABLES: [ParamSpec; 2] = [
    ParamSpec::number("STEP", (1, MAX_STEPS as i32), 1, 0, Unit::None),
    ParamSpec::number("NOTE", (0, 127), 1, 0, Unit::Note),
];

/// What `NOTES` can be asked to do: draw the whole melody anew, as `REROLL`
/// does; arm it, as `RESET` does.
pub const ACTIONS: [&str; 2] = ["REROLL", "RESET"];

/// A pitch from C4 as millivolts at one volt per octave, rounded to the
/// nearest: a semitone a twelfth of a volt, a cent a hundredth of that.
fn millivolts(pitch: Pitch) -> MilliVolts {
    let product = pitch.cents * 10;
    (product + product.signum() * 6) / 12
}

/// A looping melody of random but controllable notes, its chord's two tones
/// and the gate it is played by.
#[derive(Debug, Clone)]
pub struct NotesApp {
    settings: Settings,
    sequence: Sequence,
    /// The transposition the step playing started with, inputs included.
    transpose: i32,
    /// The step the outputs carry: the last the clock played, which a
    /// reset leaves until the next clock; the first before any.
    playing: usize,
    /// The submenu of a setting's input; the inputs themselves are the
    /// host's (journal/D-056).
    assign_menu: AssignMenu,
    /// Whether the draws at the clock are held, the applet frozen
    /// (journal/D-049, revision of 2026-11-27).
    holding: bool,
    selected: usize,
    /// The step the panel edits, `None` outside the sequence.
    editing: Option<usize>,
    /// `CLOCK` and `RESET` on the last tick, for their rising edges.
    high: [bool; 2],
    /// The `GATE` input on this tick, echoed on `GATE`.
    gate: bool,
    /// How long `REROLL` still reads `DONE`.
    rerolled: u32,
    outputs: [MilliVolts; CV_CHANNELS],
}

impl NotesApp {
    /// The default settings, a sequence drawn from them, armed.
    #[must_use]
    pub fn new() -> Self {
        fresh::blank(Self::blank).start()
    }

    /// What [`Self::new`] starts from, not yet started (journal/D-057).
    pub const fn blank(token: Blank) -> Unstarted<Self> {
        Unstarted::new(
            Self {
                settings: Settings::DEFAULT,
                sequence: Sequence::BLANK,
                transpose: 0,
                playing: 0,
                assign_menu: AssignMenu::new(),
                holding: false,
                selected: 0,
                editing: None,
                high: [false; 2],
                gate: false,
                rerolled: 0,
                outputs: [0; CV_CHANNELS],
            },
            token,
        )
    }

    /// The settings as the panel set them.
    #[must_use]
    pub const fn settings(&self) -> &Settings {
        &self.settings
    }

    /// The steps and where the clock is in them.
    #[must_use]
    pub const fn sequence(&self) -> &Sequence {
        &self.sequence
    }

    /// The setting the right encoder changes.
    #[must_use]
    pub const fn selected(&self) -> Setting {
        FIELDS[self.selected]
    }

    /// The page of settings on screen, from 0: the selected setting's.
    #[must_use]
    pub fn page(&self) -> usize {
        row_of(self.selected()) / PAGE_ROWS
    }

    /// The step the panel edits, `None` outside the sequence.
    #[must_use]
    pub const fn editing(&self) -> Option<usize> {
        self.editing
    }

    /// Whether the input submenu is open.
    #[must_use]
    pub const fn assigning(&self) -> bool {
        self.assign_menu.is_open()
    }

    /// The input `setting` takes, `None` for one that takes none.
    #[must_use]
    pub fn assign(&self, setting: Setting, assigned: &Assignments<'_>) -> Option<Assign> {
        setting.input_slot().map(|slot| assigned.assign(slot))
    }

    /// The levels of the four ports now: `NOTE`, `CH1`, `CH2`, `GATE`.
    #[must_use]
    pub const fn outputs(&self) -> [MilliVolts; CV_CHANNELS] {
        self.outputs
    }

    /// Follows the panel, `RESET`, `CLOCK` and `GATE`, sets the outputs.
    pub fn update(
        &mut self,
        input: &InputSnapshot,
        assigned: &mut AssignmentsMut<'_>,
    ) -> [MilliVolts; CV_CHANNELS] {
        self.follow_panel(input, assigned);
        let assigned = &assigned.as_ref();
        self.rerolled = self.rerolled.saturating_sub(input.elapsed_micros);
        self.assign_menu.read(input, assigned);

        let [clock, reset, gate, _] = input.triggers;
        // The reset first: a reset and a clock on the same tick play the
        // first step, as a reset shared with `WEAVE` and its `TRIG1` come.
        if reset && !self.high[1] {
            self.sequence.reset();
        }
        if clock && !self.high[0] {
            self.step(assigned);
        }
        self.high = [clock, reset];
        self.gate = gate;

        self.outputs = self.levels(assigned);
        self.outputs
    }

    /// The panel's settings, each input applied as it reads now.
    fn with_inputs(&self, assigned: &Assignments<'_>) -> Settings {
        let mut settings = self.settings;
        for setting in Setting::ALL {
            let (Some(slot), Some(rate)) = (setting.input_slot(), setting.rate()) else {
                continue;
            };
            if let Some((millivolts, effect)) = assigned.reading(slot) {
                let moved = rate.apply(settings.number(setting), millivolts, effect);
                settings.set_number(setting, moved);
            }
        }
        settings
    }

    /// Moves to the next step with the settings its inputs give now; none is
    /// drawn while the draws are held.
    fn step(&mut self, assigned: &Assignments<'_>) {
        let latched = self.with_inputs(assigned);
        self.sequence.set_length(latched.length);
        let chance = if self.holding {
            0
        } else {
            latched.chance_percent
        };
        self.playing = self.sequence.clock(chance, latched.draw());
        self.transpose = i32::from(latched.transpose);
    }

    /// Draws the whole sequence anew, with the inputs as they read now.
    fn reroll(&mut self, assigned: &Assignments<'_>) {
        let draw = self.with_inputs(assigned).draw();
        self.sequence.reroll(draw);
        self.rerolled = REROLLED_MICROS;
    }

    /// The window as it reads now, its inputs applied: they bend the loop
    /// at once, not at the next clock.
    #[must_use]
    pub fn window(&self, assigned: &Assignments<'_>) -> Window {
        self.with_inputs(assigned).window
    }

    /// The pitch step `index` plays in `window`, above the root.
    fn played_in(&self, window: Window, index: usize, transpose: i32) -> Pitch {
        window.played(self.settings.scale, self.sequence.place(index), transpose)
    }

    /// The pitch step `index` plays now, above the root, the transposition
    /// the step started with included.
    #[must_use]
    pub fn played_note(&self, index: usize, assigned: &Assignments<'_>) -> Pitch {
        self.played_in(self.window(assigned), index, self.transpose)
    }

    /// A pitch above the root as one from C4; `FREE` has no root, its
    /// pitches reckoned from C.
    fn above_c4(&self, pitch: Pitch) -> Pitch {
        let settings = &self.settings;
        let root = if settings.scale.quantises() {
            i32::from(settings.root)
        } else {
            0
        };
        pitch.raised(Pitch::semitones(root + 12 * i32::from(settings.octave)).cents)
    }

    /// A pitch above the root as the title shows it.
    fn midi(&self, pitch: Pitch) -> MidiPitch {
        MidiPitch {
            cents: Pitch::semitones(ZERO_VOLT_NOTE).cents + self.above_c4(pitch).cents,
        }
    }

    /// What the four ports carry: the step playing, its chord, the gate.
    fn levels(&self, assigned: &Assignments<'_>) -> [MilliVolts; CV_CHANNELS] {
        let settings = &self.settings;
        let note = self.played_note(self.playing, assigned);
        let [low, high] = chord(settings.scale, note, settings.chord, settings.inversion);
        [
            millivolts(self.above_c4(note)),
            millivolts(self.above_c4(low)),
            millivolts(self.above_c4(high)),
            if self.gate { HIGH_MV } else { 0 },
        ]
    }

    fn follow_panel(&mut self, input: &InputSnapshot, assigned: &mut AssignmentsMut<'_>) {
        if self
            .assign_menu
            .follow(input, sweep(self.selected()), assigned)
        {
            return;
        }
        let assigned = &assigned.as_ref();
        let length = usize::from(self.sequence.length());
        if input.buttons.pressed(Button::LeftEncoder) {
            self.editing = match self.editing {
                Some(_) => None,
                None => Some(self.playing.min(length - 1)),
            };
        }
        if let Some(step) = self.editing {
            let step = wrapped(
                step.min(length - 1),
                length,
                i32::from(input.controls.delta(0)),
            );
            self.editing = Some(step);
            let turns = i32::from(input.controls.delta(1));
            if turns != 0 {
                // The note shown moves a degree a detent, and the step takes
                // the place that gives it; a window of one note has nothing
                // to move to.
                let window = self.window(assigned);
                let scale = self.settings.scale;
                let (lowest, highest) = window.bounds(scale);
                if lowest < highest {
                    let note = window.note(scale, self.sequence.place(step));
                    let moved = scale.step_pitch(note, turns).clamp(lowest, highest);
                    self.sequence.set_place(step, window.place_of(scale, moved));
                }
            }
            if input.buttons.tapped(Button::RightEncoder)
                || input.buttons.long_pressed(Button::RightEncoder)
            {
                let draw = self.with_inputs(assigned).draw();
                self.sequence.redraw(step, draw);
            }
            return;
        }
        let picks = i32::from(input.controls.delta(0));
        if picks != 0 {
            self.selected = Walk::paged(FIELDS.len(), PAGES).moved(self.selected, picks);
        }
        if input.buttons.tapped(Button::RightEncoder) {
            match self.selected() {
                Setting::Reroll => self.reroll(assigned),
                setting => {
                    if let Some(slot) = setting.input_slot() {
                        self.assign_menu.open(slot);
                    }
                }
            }
        }
        let turn = input.turn(1);
        if !turn.is_still() {
            self.change(self.selected(), turn);
        }
    }

    /// Turns `setting` by `turn`, within its bounds; a choice wraps round,
    /// but `JUMP`, an amount, stops at its ends. A number is accelerated by
    /// its number of values (journal/D-059), a choice moves a name a detent.
    fn change(&mut self, setting: Setting, turn: Turn) {
        let turns = turn.detents();
        let Some(index) = setting.param() else {
            return;
        };
        if setting == Setting::Root && !self.settings.scale.quantises() {
            // `FREE` has no root to turn.
            return;
        }
        let value = match (self.get(index), PARAM_SPECS[index].kind) {
            (Some(ParamValue::Number(value)), Kind::Number { min, max, .. }) => {
                let moved = value.saturating_add(turn.over(PARAM_SPECS[index].values()));
                ParamValue::Number(moved.clamp(min, max))
            }
            (Some(ParamValue::Choice(choice)), Kind::Choice(names)) => {
                let next = if setting == Setting::Jump {
                    let last = i32::try_from(names.len()).unwrap_or(1) - 1;
                    let moved = (i32::from(choice) + turns).clamp(0, last);
                    usize::try_from(moved).unwrap_or(0)
                } else {
                    wrapped(usize::from(choice), names.len(), turns)
                };
                ParamValue::Choice(u8::try_from(next).unwrap_or(0))
            }
            _ => return,
        };
        let _ = self.set(index, value);
    }

    /// The value of `setting` in `settings`, as the screen shows it.
    fn write_value(setting: Setting, settings: &Settings, out: &mut TextBuf<16>) {
        let _ = match setting {
            Setting::Length => write!(out, "{}", settings.length),
            Setting::Chance => write!(out, "{}%", settings.chance_percent),
            Setting::Scale => write!(out, "{}", SCALE_NAMES[settings.scale.index()]),
            // `FREE` has no root: the panel's is kept for the next scale.
            Setting::Root if !settings.scale.quantises() => write!(out, "--"),
            Setting::Root => write!(out, "{}", ROOT_NAMES[usize::from(settings.root % 12)]),
            Setting::Octave => write_signed(out, i32::from(settings.octave)),
            Setting::Transpose => write_signed(out, i32::from(settings.transpose)),
            Setting::Spread => write!(out, "{} ST", settings.window.spread),
            Setting::Center => write_percent(out, i32::from(settings.window.center)),
            Setting::Bias => write_percent(out, i32::from(settings.window.bias)),
            Setting::Jump => write!(out, "{}", JUMP_NAMES[jump_choice(settings)]),
            Setting::Chord => write!(out, "{}", CHORD_NAMES[settings.chord.index()]),
            Setting::Reroll => write!(out, "PRESS"),
            // An arrow, drawn rather than written ([`invert_arrow`]).
            Setting::Invert => Ok(()),
        };
    }

    /// Draws the settings, the sequence and, open, the input submenu.
    pub fn render(
        &self,
        frame: &mut FrameBuffer,
        _context: &TickContext,
        assigned: &Assignments<'_>,
    ) {
        frame.clear();
        self.render_title(frame, assigned);
        self.render_settings(frame, assigned);
        self.render_sequence(frame, assigned);
        if self.assign_menu.is_open() {
            self.render_submenu(frame, assigned);
        }
    }

    /// The title bar: the applet, or `EDIT` in the sequence; the step
    /// playing or edited, of the loop; the note it plays.
    fn render_title(&self, frame: &mut FrameBuffer, assigned: &Assignments<'_>) {
        let lit = TextStyle::lit(&FONT_5X8);
        let (title, step) = match self.editing {
            Some(step) => ("EDIT", Some(step)),
            None => ("NOTES", self.sequence.position()),
        };
        text::draw(frame, title, Point::new(TITLE_LEFT, 0), lit);
        let mut at = TextBuf::<8>::new();
        let _ = match step {
            Some(step) => write!(at, "{:02}/{:02}", step + 1, self.sequence.length()),
            None => write!(at, "--/{:02}", self.sequence.length()),
        };
        text::draw(frame, at.as_str(), Point::new(STEP_LEFT, 0), lit);
        let step = self.editing.unwrap_or(self.playing);
        let pitch = self.midi(self.played_note(step, assigned));
        draw_midi_pitch(frame, pitch, PITCH);
    }

    /// A page of settings under the title bar: a row of one field is
    /// highlighted whole when picked; in a row of two, only the field picked.
    fn render_settings(&self, frame: &mut FrameBuffer, assigned: &Assignments<'_>) {
        let lit = TextStyle::lit(&FONT_5X8);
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
        let shown = &ROWS[first..(first + PAGE_ROWS).min(ROWS.len())];
        let picked = self.editing.is_none().then(|| self.selected());
        for (row, &fields) in (1..).zip(shown) {
            let top = row * ROW_HEIGHT;
            let whole = fields.len() == 1 && picked.is_some_and(|picked| fields.contains(&picked));
            if whole {
                row_highlight(frame, top, ROW_HEIGHT, Ink::Lit);
            }
            let style = if whole {
                TextStyle::dark(&FONT_5X8)
            } else {
                lit
            };
            text::draw(
                frame,
                row_label(fields),
                Point::new(LIST_LEFT + 2, top),
                style.proportional(),
            );
            let slot = match fields {
                [setting] => setting.input_slot(),
                _ => None,
            };
            // The fields right to left, each ending a gap left of the next.
            let mut right = VALUE_RIGHT;
            for &setting in fields.iter().rev() {
                let boxed = fields.len() > 1 && picked == Some(setting);
                let width = self.draw_field(frame, setting, right, top, style, boxed, assigned);
                right -= width + FIELD_GAP;
            }
            // The window's settings show what each does alone, the
            // inputs included (journal/D-058).
            if let [setting] = fields
                && let Some(part) = window_part(*setting)
            {
                let window = self.window(assigned);
                marks::draw(frame, MARKS_LEFT, top, window.marks(part), style.color);
                if part == Part::Center {
                    marks::reference(frame, MARKS_LEFT, top, marks::MIDDLE, style.color);
                }
            }
            if let Some(slot) = slot {
                assigned.draw_input(frame, slot, INPUT_RIGHT, top, style);
            }
        }
    }

    /// Draws `setting`'s value ending at `right` on the row from `top`, in a
    /// lit box when `boxed`: its width, for the field left of it.
    #[expect(
        clippy::too_many_arguments,
        reason = "a field's place, look and the inputs it shows"
    )]
    fn draw_field(
        &self,
        frame: &mut FrameBuffer,
        setting: Setting,
        right: i32,
        top: i32,
        style: TextStyle,
        boxed: bool,
        assigned: &Assignments<'_>,
    ) -> i32 {
        let style = if boxed {
            TextStyle::dark(&FONT_5X8)
        } else {
            style
        };
        let hidden = self
            .assign(setting, assigned)
            .is_some_and(|assign| assign.sets());
        let width = if setting == Setting::Invert {
            ARROW_WIDTH
        } else if hidden {
            0
        } else {
            FONT_5X8.width_of(self.value_text(setting).as_str())
        };
        if boxed {
            gfx::fill_rect(
                frame,
                right - width - 1,
                top,
                width + 2,
                ROW_HEIGHT,
                Ink::Lit,
            );
        }
        if setting == Setting::Invert {
            invert_arrow(
                frame,
                right - ARROW_WIDTH,
                top,
                self.settings.inversion,
                style.color,
            );
        } else if !hidden {
            text::draw(
                frame,
                self.value_text(setting).as_str(),
                Point::new(right, top),
                style.aligned(Alignment::Right),
            );
        }
        width
    }

    /// `setting`'s value as its row shows it: `REROLL` says `DONE` for a
    /// moment after a reroll.
    fn value_text(&self, setting: Setting) -> TextBuf<16> {
        let mut value = TextBuf::<16>::new();
        if setting == Setting::Reroll && self.rerolled > 0 {
            let _ = write!(value, "DONE");
        } else {
            Self::write_value(setting, &self.settings, &mut value);
        }
        value
    }

    /// The steps of the loop at the bottom of the screen, side by side: each
    /// note's mark as high as its pitch, the step playing filled below its
    /// mark, the playhead at the top of its column, the step edited framed.
    fn render_sequence(&self, frame: &mut FrameBuffer, assigned: &Assignments<'_>) {
        let length = usize::from(self.sequence.length());
        // Scaled to the window's notes, so a mark sits where its note is in
        // the window.
        let window = self.window(assigned);
        let scale = self.settings.scale;
        let lowest = window.played(scale, 0, self.transpose).cents;
        let highest = window.played(scale, PLACE_MAX, self.transpose).cents;
        let notes_span = (highest - lowest).max(1);
        let bottom = HEIGHT_I32 - MARK_HEIGHT;
        let height = bottom - NOTES_TOP;
        let count = i32::try_from(length).unwrap_or(1);
        let playing = self.sequence.position();
        // Columns from x = 1, a pixel left of the first and one right of
        // each for the editor's frame.
        let span = WIDTH_I32 - 1;
        let left = |index: usize| 1 + i32::try_from(index).unwrap_or(0) * span / count;
        for step in 0..length {
            let note = self.played_in(window, step, self.transpose).cents;
            let x = left(step);
            let width = (left(step + 1) - x - 1).max(1);
            let y = bottom - (note - lowest).clamp(0, notes_span) * height / notes_span;
            if playing == Some(step) {
                gfx::fill_rect(frame, x, y, width, HEIGHT_I32 - y, Ink::Lit);
                playhead(frame, NOTES_TOP, x, width);
            } else {
                gfx::fill_rect(frame, x, y, width, MARK_HEIGHT, Ink::Lit);
            }
            if self.editing == Some(step) {
                gfx::rect(
                    frame,
                    x - 1,
                    NOTES_TOP - 1,
                    width + 2,
                    HEIGHT_I32 - NOTES_TOP + 1,
                    Ink::Lit,
                );
            }
        }
    }

    /// The selected setting's input submenu over the main screen
    /// (journal/D-036).
    fn render_submenu(&self, frame: &mut FrameBuffer, assigned: &Assignments<'_>) {
        let setting = self.selected();
        let Some(rate) = setting.rate() else {
            return;
        };
        let latched = self.with_inputs(assigned);
        let mut now = TextBuf::<16>::new();
        Self::write_value(setting, &latched, &mut now);
        let param = Param {
            name: setting.label(),
            now: now.as_str(),
            zero_permille: rate.permille(rate.zero()),
            panel_permille: rate.permille(self.settings.number(setting)),
            now_permille: rate.permille(latched.number(setting)),
        };
        self.assign_menu.render(frame, &param, assigned);
    }
}

/// The part of the window `setting` sets, if it sets one.
const fn window_part(setting: Setting) -> Option<Part> {
    match setting {
        Setting::Spread => Some(Part::Spread),
        Setting::Center => Some(Part::Center),
        Setting::Bias => Some(Part::Bias),
        _ => None,
    }
}

/// `JUMP`'s value among [`JUMP_NAMES`]: `OFF`, `NO REP`, or the walk.
fn jump_choice(settings: &Settings) -> usize {
    match (settings.jump, settings.repeat) {
        (0, true) => 0,
        (0, false) => 1,
        (jump, _) => 1 + usize::from(jump),
    }
}

/// The inversion as an arrow in the five columns from `x` on the row from
/// `top`: up for the lower tone raised, down for the upper one lowered, a
/// dash for neither.
fn invert_arrow(frame: &mut FrameBuffer, x: i32, top: i32, inversion: i8, ink: Ink) {
    if inversion == 0 {
        gfx::hline(frame, x + 1, top + 3, ARROW_WIDTH - 2, ink);
        return;
    }
    // From the tip, rows widen away from where it points.
    for row in 0..3 {
        let y = if inversion > 0 {
            top + 1 + row
        } else {
            top + 5 - row
        };
        gfx::hline(frame, x + 2 - row, y, 2 * row + 1, ink);
    }
}

/// The note, the chord's two tones and the gate, on A to D by default, as
/// `MELODY`'s.
const PORTS: [Port; 4] = [
    Port::cv("NOTE"),
    Port::cv("CH1"),
    Port::cv("CH2"),
    Port::cv("GATE"),
];

/// `TR1` clocks the steps, `TR2` arms the first; `GATE`, on nothing at
/// first, follows `CLOCK` (journal/D-046, D-058).
const INPUTS: [InputPort; 3] = [
    InputPort::new("CLOCK", InputKind::Trigger, 0),
    InputPort::new("RESET", InputKind::Trigger, 1),
    InputPort::new("GATE", InputKind::Trigger, 2)
        .reading(InputSource::Off)
        .resting(Rest::Follows(0)),
];

impl App for NotesApp {
    /// Draws the sequence from the settings and sets the outputs.
    fn start(&mut self, _: &Blank) {
        self.sequence
            .draw_all(self.settings.length, self.settings.draw());
        self.outputs = self.levels(&Assignments::none());
    }

    /// Its steps' places, which no parameter holds (journal/D-050).
    fn save_state(&self, out: &mut [u8]) -> Option<usize> {
        postcard::to_slice(&self.sequence.saved(), out)
            .ok()
            .map(|used| used.len())
    }

    /// Takes places saved by [`Self::save_state`] back.
    fn load_state(&mut self, bytes: &[u8]) -> Result<(), Refused> {
        let places: Places = postcard::from_bytes(bytes).map_err(|_| Refused::OutOfRange)?;
        self.sequence.restore(&places);
        Ok(())
    }

    /// The step editor's long press draws the step anew, as in `MELODY`'s
    /// and `WEAVE`'s: it is not the freeze's (journal/D-049).
    fn takes_long_right(&self) -> bool {
        self.editing.is_some()
    }

    /// Frozen, the clock plays the steps as they were drawn.
    fn hold_draws(&mut self, held: bool) {
        self.holding = held;
    }

    /// Keeps, after a freeze, the steps the panel edited or drew on the copy,
    /// the setting picked, the editor and the input submenu (journal/D-049).
    fn adopt(&mut self, edited: &dyn core::any::Any) {
        if let Some(edited) = edited.downcast_ref::<Self>() {
            self.sequence.adopt_places(&edited.sequence);
            self.selected = edited.selected;
            self.editing = edited.editing;
            self.assign_menu = edited.assign_menu;
        }
    }

    fn id(&self) -> AppId {
        AppId::Notes
    }

    fn update(&mut self, input: &InputSnapshot, assigned: &mut AssignmentsMut<'_>) -> Params {
        NotesApp::update(self, input, assigned).into()
    }

    fn render(
        &self,
        frame: &mut FrameBuffer,
        context: &TickContext,
        assigned: &Assignments<'_>,
        _cache: &mut RenderCache,
    ) {
        NotesApp::render(self, frame, context, assigned);
    }

    fn output_ports(&self) -> &'static [Port] {
        &PORTS
    }

    fn input_ports(&self) -> &'static [InputPort] {
        &INPUTS
    }

    fn param_specs(&self) -> &'static [ParamSpec] {
        &PARAM_SPECS
    }

    fn get(&self, index: usize) -> Option<ParamValue> {
        let settings = &self.settings;
        let number = |value: i32| Some(ParamValue::Number(value));
        let choice = |value: usize| Some(ParamValue::Choice(u8::try_from(value).unwrap_or(0)));
        match Setting::ALL.get(index)? {
            Setting::Length => number(i32::from(settings.length)),
            Setting::Chance => number(i32::from(settings.chance_percent)),
            Setting::Root => choice(usize::from(settings.root)),
            Setting::Scale => choice(settings.scale.index()),
            Setting::Chord => choice(settings.chord.index()),
            Setting::Invert => number(i32::from(settings.inversion)),
            Setting::Octave => number(i32::from(settings.octave)),
            Setting::Transpose => number(i32::from(settings.transpose)),
            Setting::Jump => choice(jump_choice(settings)),
            Setting::Spread => number(i32::from(settings.window.spread)),
            Setting::Center => number(i32::from(settings.window.center)),
            Setting::Bias => number(i32::from(settings.window.bias)),
            Setting::Reroll => None,
        }
    }

    fn set(&mut self, index: usize, value: ParamValue) -> Result<ParamValue, Refused> {
        let spec = PARAM_SPECS.get(index).ok_or(Refused::NoSuch)?;
        let value = spec.check(value)?;
        let settings = &mut self.settings;
        let byte = |value: i32| u8::try_from(value).unwrap_or(0);
        let signed = |value: i32| i8::try_from(value).unwrap_or(0);
        match (Setting::ALL[index], value) {
            (Setting::Length, ParamValue::Number(length)) => {
                settings.length = byte(length);
                // The loop shortens at once, not at the next clock.
                self.sequence.set_length(settings.length);
            }
            (Setting::Chance, ParamValue::Number(chance)) => settings.chance_percent = byte(chance),
            (Setting::Root, ParamValue::Choice(root)) => settings.root = root,
            (Setting::Scale, ParamValue::Choice(scale)) => {
                settings.scale = Scale::from_index(usize::from(scale));
            }
            (Setting::Chord, ParamValue::Choice(chord)) => {
                settings.chord = Chord::from_index(usize::from(chord));
            }
            (Setting::Invert, ParamValue::Number(inversion)) => {
                settings.inversion = signed(inversion);
            }
            (Setting::Octave, ParamValue::Number(octave)) => settings.octave = signed(octave),
            (Setting::Transpose, ParamValue::Number(semitones)) => {
                settings.transpose = signed(semitones);
            }
            (Setting::Jump, ParamValue::Choice(choice)) => {
                // `OFF` and `NO REP` draw over the range; past them, a walk.
                settings.repeat = choice != 1;
                settings.jump = choice.saturating_sub(1);
            }
            (Setting::Spread, ParamValue::Number(spread)) => settings.window.spread = byte(spread),
            (Setting::Center, ParamValue::Number(center)) => {
                settings.window.center = signed(center);
            }
            (Setting::Bias, ParamValue::Number(bias)) => settings.window.bias = signed(bias),
            _ => {}
        }
        self.get(index).ok_or(Refused::NoSuch)
    }

    fn observables(&self) -> &'static [ParamSpec] {
        &OBSERVABLES
    }

    fn observe(&self, index: usize, assigned: &Assignments<'_>) -> Option<ParamValue> {
        let number = match index {
            0 => i32::try_from(self.sequence.position()? + 1).unwrap_or(0),
            1 => {
                let played = self.played_note(self.playing, assigned);
                self.midi(played).nearest().0.clamp(0, 127)
            }
            _ => return None,
        };
        Some(ParamValue::Number(number))
    }

    fn actions(&self) -> &'static [&'static str] {
        &ACTIONS
    }

    fn act(&mut self, index: usize, assigned: &Assignments<'_>) -> Result<(), Refused> {
        match index {
            0 => self.reroll(assigned),
            1 => self.sequence.reset(),
            _ => return Err(Refused::NoSuch),
        }
        self.outputs = self.levels(assigned);
        Ok(())
    }

    fn assign_sweep(&self, index: usize) -> Option<(MilliVolts, MilliVolts)> {
        sweep(*Setting::ALL.get(index)?)
    }
}

impl Default for NotesApp {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::{
        FIELDS, NotesApp, PAGES, PARAM_SPECS, ROWS, Setting, Settings, millivolts, row_label, sweep,
    };
    use crate::apps::melody::scale::Pitch;
    use crate::apps::{App, InputSnapshot};
    use crate::fmt::TextBuf;
    use crate::modulation::slots::slot_of;
    use crate::platform::TRIGGER_CHANNELS;
    use crate::testing::Standalone;

    #[test]
    fn a_semitone_is_a_twelfth_of_a_volt_rounded() {
        assert_eq!(millivolts(Pitch::semitones(12)), 1_000);
        assert_eq!(millivolts(Pitch::semitones(-1)), -83);
    }

    #[test]
    fn every_parameter_is_its_setting() {
        for (index, spec) in PARAM_SPECS.iter().enumerate() {
            let setting = Setting::ALL[index];
            assert_eq!(spec.name, setting.label(), "{index}");
            assert_eq!(setting.param(), Some(index));
            assert_eq!(
                slot_of(&PARAM_SPECS, index),
                setting.input_slot(),
                "{index}"
            );
            assert_eq!(spec.assignable, sweep(setting).is_some(), "{index}");
        }
        assert_eq!(Setting::ALL.len(), PARAM_SPECS.len() + 1, "one action");
    }

    #[test]
    fn the_rows_hold_every_field_once_in_three_pages() {
        let mut walked = ROWS.iter().flat_map(|row| row.iter().copied());
        for field in FIELDS {
            assert_eq!(walked.next(), Some(field), "the rows read in FIELDS' order");
        }
        assert_eq!(walked.next(), None);
        for setting in Setting::ALL {
            assert!(FIELDS.contains(&setting), "{setting:?}");
        }
        assert_eq!(PAGES, 3);
        assert_eq!(row_label(ROWS[2]), "KEY");
    }

    #[test]
    fn every_value_fits_its_column() {
        for setting in Setting::ALL {
            let mut value = TextBuf::<16>::new();
            NotesApp::write_value(setting, &Settings::DEFAULT, &mut value);
            assert!(value.as_str().len() <= 9, "{setting:?}: {}", value.as_str());
        }
    }

    /// A tick of 1 ms with `CLOCK`, `RESET` and `GATE` as given.
    fn tick(app: &mut Standalone<NotesApp>, [clock, reset, gate]: [bool; 3]) -> [i32; 4] {
        let mut triggers = [false; TRIGGER_CHANNELS];
        triggers[..3].copy_from_slice(&[clock, reset, gate]);
        app.update(&InputSnapshot {
            triggers,
            elapsed_micros: 1_000,
            ..InputSnapshot::default()
        });
        app.outputs()
    }

    #[test]
    fn the_gate_is_echoed_on_the_tick_the_note_changes() {
        let mut app = Standalone::new(NotesApp::new());
        let first = tick(&mut app, [true, false, true]);
        assert_eq!(first[3], 5_000, "the gate on the clock's tick");
        let _ = tick(&mut app, [false, false, false]);
        let second = tick(&mut app, [true, false, true]);
        assert_eq!(second[3], 5_000);
        assert_eq!(app.sequence().position(), Some(1), "the second step");
    }

    #[test]
    fn a_reset_and_a_clock_on_one_tick_play_the_first_step() {
        let mut app = Standalone::new(NotesApp::new());
        for _ in 0..3 {
            let _ = tick(&mut app, [true, false, false]);
            let _ = tick(&mut app, [false, false, false]);
        }
        assert_eq!(app.sequence().position(), Some(2));
        let _ = tick(&mut app, [true, true, false]);
        assert_eq!(app.sequence().position(), Some(0));
    }

    #[test]
    fn reroll_says_to_press_and_that_it_acted() {
        let mut app = Standalone::new(NotesApp::new());
        assert_eq!(app.value_text(Setting::Reroll).as_str(), "PRESS");
        app.act(0).unwrap();
        assert_eq!(app.value_text(Setting::Reroll).as_str(), "DONE");
        assert!(
            app.set(0, crate::apps::param::ParamValue::Number(4))
                .is_ok()
        );
    }
}
