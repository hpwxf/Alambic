//! The Weave applet (journal/D-058, D-073): `MELODY`'s rhythm without its
//! pitches, a looping pattern of steps that play, rest or tie, each lasting
//! its share of a group of clock periods.
//!
//! Each rising edge on `CLOCK` counts a period; the edge that starts a group
//! of `GROUP` steps shares its periods between them by their weights,
//! contrasted by `VARIATION`, leaned and ordered by `FLOW`, on the quantum `GRID`
//! ([`timing`]). A step that plays sends a pulse on `TRIG1` and opens `GATE1`
//! for `GATE` percent of its duration, or holds it into the next when that
//! one ties to it; a silent step sends nothing. `ACC1` is high while the
//! step that played last was accented (`ACCENTS`). A step given no share of
//! its group, or starting less than [`MIN_SPACING_MICROS`] after the last
//! trigger, is absorbed: reached, but it sends nothing, so an applet
//! clocked by `TRIG1` does not move on. `RESET` arms the pattern: the next
//! clock starts a group on the first step.
//!
//! Voices 2 to 4 are derived from the first a group at a time ([`voices`]):
//! `MODIFY` and each one's `FACTOR` turn the first voice's group into steps
//! of their own, which start at other times within the group and realign
//! with it at the next; they never tie.
//!
//! `NOTES` clocked by `TRIG1` and gated by `GATE1` plays a
//! note per step that plays: what `MELODY` plays when every step does; any
//! other applet can read the four ports, `OUT1` to `OUT4`, each carrying
//! what its setting picks ([`Signal`]).
//!
//! Panel: the left encoder picks a setting, the right one changes it; the
//! right switch opens the setting's input submenu, or rerolls the pattern on
//! `REROLL`. The left switch enters the steps at the bottom of the screen:
//! there the left encoder picks a step, the right one gives it a duration of
//! its own, a click of the right switch moves it on from plain to accented
//! to silent and back to plain, a long press
//! draws its beat anew and gives it back its share, and the left switch
//! leaves.

pub mod pattern;
pub mod timing;
pub mod voices;

use core::fmt::Write as _;

use self::pattern::{MAX_STEPS, Pattern, Ranks, Rhythm};
use self::timing::{
    Edge, GRID_NAMES, Grid, MAX_FLOW, MAX_GROUP, Plan, Schedule, Shape, TICKS_PER_PERIOD, Ticks,
    plan_loop, starts_with_fixed,
};
use self::voices::{Derived, Group, MAX_FACTOR, MODIFY_NAMES, Modify, derive, source_in};
use crate::acceleration::Turn;
use crate::apps::common::marks;
use crate::apps::common::row::{self, Look};
use crate::apps::common::steps::{HIGH_MV, Pulse, playhead, wrapped, write_percent};
use crate::apps::common::title;
use crate::apps::fresh::{self, Blank, Unstarted};
use crate::apps::param::{Kind, ParamSpec, ParamValue, Refused, Unit};
use crate::apps::sound::Params;
use crate::apps::{App, AppId, InputKind, InputPort, InputSnapshot, Port, TickContext};
use crate::fmt::TextBuf;
use crate::framebuffer::{FrameBuffer, HEIGHT_I32, ROW_HEIGHT, WIDTH_I32};
use crate::gfx::controls::{SCROLL_WIDTH, draw_title, scroll_bar};
use crate::gfx::{self, Ink, Point};
use crate::modulation::Rate;
use crate::modulation::editor::Param;
use crate::modulation::pool::{AssignMenu, Assignments, AssignmentsMut};
use crate::platform::{Button, CV_CHANNELS, MilliVolts};
use crate::render_cache::RenderCache;
use crate::tempo::Tempo;
use crate::text::fonts::FONT_5X8;
use crate::text::{self, Alignment, TextStyle};
use crate::walk::Walk;

/// A gate's length while the clock's period is unknown.
pub const UNKNOWN_GATE_MICROS: u32 = 10_000;

/// The shortest gate.
const MIN_GATE_MICROS: u32 = 1_000;

/// The least time between two triggers: a tick high ([`Pulse::MICROS`]) and
/// as long again low, so that an input reading the port sees every one of
/// them (journal/D-058). A step that would start sooner is absorbed; a
/// trigger falls this long before its step ends.
pub const MIN_SPACING_MICROS: u32 = 2 * Pulse::MICROS;

/// Settings shown per page, under the title bar and above the steps.
const PAGE_ROWS: usize = 4;

/// Pages of settings ([`PAGE_STARTS`]).
const PAGES: usize = 5;

/// Top of the steps, a row under the last setting.
const STEPS_TOP: i32 = 5 * ROW_HEIGHT + 1;

/// A derived voice's row of steps: a pixel apart from the row above, three
/// pixels high.
const VOICE_ROW: i32 = 4;

/// Top of the derived voices' rows, under the first voice's bars.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    reason = "three derived voices; `From` is not `const`"
)]
const VOICES_TOP: i32 = HEIGHT_I32 - DERIVED as i32 * VOICE_ROW;

/// Under the first voice's bars, a row above the derived voices'.
const BARS_BOTTOM: i32 = VOICES_TOP - 1;

/// An accented step's bar: the first voice's whole height.
const ACCENTED_BAR: i32 = BARS_BOTTOM - STEPS_TOP;

/// A plain step's bar: half an accented one, so that the two read apart at
/// a glance.
const PLAIN_BAR: i32 = ACCENTED_BAR / 2;

/// How the settings' rows are laid out, the edges the title and the marks
/// keep to.
const LOOK: Look = Look::BANDED;

/// Left edge of the title's step, `06/16`.
const STEP_LEFT: i32 = 48;

/// The longest the title's right writes: in the editor, a whole group of 32
/// periods on the finest grid, `~768/64T`.
const TITLE_RIGHT_CHARS: i32 = 8;

// The title's step ends before what the right writes: the tempo, `999 BPM`,
// or the edited step's duration.
const _: () = assert!(
    crate::apps::common::note::text_end(STEP_LEFT, "00/00")
        < crate::apps::common::note::text_end(LOOK.input_right, "")
            - TITLE_RIGHT_CHARS * FONT_5X8.advance()
);

/// Steps at start: `MELODY`'s.
const DEFAULT_LENGTH: u8 = 8;

/// Steps in a group at start: four clock periods, a bar of four beats.
pub const DEFAULT_GROUP: u8 = 4;

/// The playhead's rows, which a group's separator leaves free.
const PLAYHEAD_ROWS: i32 = 3;

/// The column of `FLOW`'s and `VARIATION`'s marks, one above the other on
/// their page: centred between the longer label, `VARIATION`, and the
/// wider value, `-100%`, so that neither moves.
const MARKS_LEFT: i32 = marks::left(LOOK.label_left, "VARIATION", LOOK.value_right, "-100%");

const _: () = assert!(marks::fit(
    MARKS_LEFT,
    LOOK.label_left,
    "VARIATION",
    LOOK.value_right,
    "-100%"
));

/// How long an action's row, `REROLL` or `UNEDIT`, reads `DONE` after it.
const DONE_MICROS: u32 = 500_000;

/// How long the editor's frame blinks once a step is given back as drawn:
/// off and on three times.
const RESTORED_MICROS: u32 = 600_000;

/// Half a blink of the editor's frame.
const BLINK_MICROS: u32 = 100_000;

/// The voices: the first, drawn and edited, and those derived from it.
pub const VOICES: usize = 4;

/// The voices derived from the first.
const DERIVED: usize = VOICES - 1;

/// What a port carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Signal {
    /// A voice's trigger, a pulse on each step it plays.
    Trig(u8),
    /// A voice's gate.
    Gate(u8),
    /// A voice's accent, high while the step it played last was accented.
    Accent(u8),
}

/// The signals' names, in the order of their indices: the triggers, the
/// gates, then the accents.
pub const SIGNAL_NAMES: [&str; 3 * VOICES] = [
    "TRIG1", "TRIG2", "TRIG3", "TRIG4", "GATE1", "GATE2", "GATE3", "GATE4", "ACC1", "ACC2", "ACC3",
    "ACC4",
];

impl Signal {
    /// Its index in [`SIGNAL_NAMES`].
    #[must_use]
    pub const fn index(self) -> usize {
        match self {
            Self::Trig(voice) => voice as usize,
            Self::Gate(voice) => VOICES + voice as usize,
            Self::Accent(voice) => 2 * VOICES + voice as usize,
        }
    }

    /// The signal at `index`, the last voice's accent past the others.
    #[must_use]
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a voice is below `VOICES`, four at most"
    )]
    pub const fn from_index(index: usize) -> Self {
        if index < VOICES {
            Self::Trig(index as u8)
        } else if index < 2 * VOICES {
            Self::Gate((index - VOICES) as u8)
        } else if index < 3 * VOICES {
            Self::Accent((index - 2 * VOICES) as u8)
        } else {
            Self::Accent((VOICES - 1) as u8)
        }
    }
}

/// What the panel sets, one field each, in the order of the parameters and
/// of the screen: the index of each but `REROLL` is its parameter's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Setting {
    /// Steps in the loop.
    Length,
    /// The chance a step's beat is redrawn as the clock reaches it.
    Chance,
    /// The share of the steps that play.
    Density,
    /// The share of the played steps that tie to the one before.
    Legato,
    /// The gate's length, in percent of the step's duration.
    Gate,
    /// The contrast of the steps' durations within a group.
    Variation,
    /// Steps whose durations sum to as many clock periods.
    Group,
    /// The quantum of the durations.
    Grid,
    /// The durations' lean and order: mostly long, the long ones first,
    /// or mostly short, the long ones last (journal/D-073).
    Flow,
    /// The share of the played steps accented.
    Accents,
    /// What port `0` to `3` carries.
    Out(u8),
    /// How the voices after the first read its groups.
    Modify,
    /// Voice `1` to `3`'s factor, from 0: `FACTOR 2` to `FACTOR 4`.
    Factor(u8),
    /// Draws the whole pattern anew.
    Reroll,
    /// Gives every step back as drawn: the editor's durations and plays
    /// taken off.
    Unedit,
}

impl Setting {
    /// Every setting, in the order of the parameters, the action last.
    pub const ALL: [Self; 20] = [
        Self::Length,
        Self::Chance,
        Self::Density,
        Self::Legato,
        Self::Gate,
        Self::Variation,
        Self::Group,
        Self::Grid,
        Self::Flow,
        Self::Accents,
        Self::Out(0),
        Self::Out(1),
        Self::Out(2),
        Self::Out(3),
        Self::Modify,
        Self::Factor(1),
        Self::Factor(2),
        Self::Factor(3),
        Self::Reroll,
        Self::Unedit,
    ];

    /// Its parameter's index, `None` for `REROLL` and `UNEDIT`, actions.
    const fn param(self) -> Option<usize> {
        let index = match self {
            Self::Length => 0,
            Self::Chance => 1,
            Self::Density => 2,
            Self::Legato => 3,
            Self::Gate => 4,
            Self::Variation => 5,
            Self::Group => 6,
            Self::Grid => 7,
            Self::Flow => 8,
            Self::Accents => 9,
            Self::Out(port) => 10 + port as usize,
            Self::Modify => 14,
            Self::Factor(voice) => 14 + voice as usize,
            Self::Reroll | Self::Unedit => return None,
        };
        Some(index)
    }

    /// Where this setting's input is kept, `None` for one that takes none:
    /// its rank among the assignable parameters (journal/D-045).
    const fn input_slot(self) -> Option<usize> {
        match self {
            Self::Length => Some(0),
            Self::Chance => Some(1),
            Self::Density => Some(2),
            Self::Variation => Some(3),
            Self::Flow => Some(4),
            Self::Accents => Some(5),
            Self::Factor(voice) => Some(5 + voice as usize),
            _ => None,
        }
    }

    /// How an input moves it (journal/D-035).
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_possible_wrap,
        reason = "every bound here is below a hundred; `From` is not `const`"
    )]
    const fn rate(self) -> Option<Rate> {
        let rate = match self {
            // Four steps a volt.
            Self::Length => Rate::new((1, MAX_STEPS as i32), 1, (1, 250)),
            // 20 % a volt.
            Self::Chance | Self::Density | Self::Variation | Self::Accents => {
                Rate::new((0, 100), 0, (1, 50))
            }
            // 20 % a volt too, both ways: ±5 V sweeps it whole.
            Self::Flow => Rate::new((-(MAX_FLOW as i32), MAX_FLOW as i32), 0, (1, 50)),
            // Three factors a volt, as `CATALYST`'s.
            Self::Factor(_) => Rate::new((0, MAX_FACTOR as i32), 0, (3, 1_000)),
            _ => return None,
        };
        Some(rate)
    }

    const fn label(self) -> &'static str {
        match self {
            Self::Length => "LENGTH",
            Self::Chance => "CHANGE",
            Self::Density => "DENSITY",
            Self::Legato => "LEGATO",
            Self::Gate => "GATE",
            Self::Variation => "VARIATION",
            Self::Group => "GROUP",
            Self::Grid => "GRID",
            Self::Flow => "FLOW",
            Self::Accents => "ACCENTS",
            Self::Out(0) => "OUT1",
            Self::Out(1) => "OUT2",
            Self::Out(2) => "OUT3",
            Self::Out(_) => "OUT4",
            Self::Modify => "MODIFY",
            Self::Factor(1) => "FACTOR 2",
            Self::Factor(2) => "FACTOR 3",
            Self::Factor(_) => "FACTOR 4",
            Self::Reroll => "REROLL",
            Self::Unedit => "UNEDIT",
        }
    }
}

/// The fields in the order the left encoder walks them and the screen lists
/// them, a page a group ([`PAGE_STARTS`]): the loop's frame and how much of
/// it plays; the durations' shape, the ties and the accents; how the voices
/// after the first are derived; the gate and the draws; what each port
/// carries, changed least often, last.
pub const FIELDS: [Setting; 20] = [
    Setting::Length,
    Setting::Group,
    Setting::Grid,
    Setting::Density,
    Setting::Flow,
    Setting::Variation,
    Setting::Legato,
    Setting::Accents,
    Setting::Modify,
    Setting::Factor(1),
    Setting::Factor(2),
    Setting::Factor(3),
    Setting::Gate,
    Setting::Chance,
    Setting::Reroll,
    Setting::Unedit,
    Setting::Out(0),
    Setting::Out(1),
    Setting::Out(2),
    Setting::Out(3),
];

/// Where each page starts in [`FIELDS`], then its end: a page a group of
/// settings, [`PAGE_ROWS`] at most.
const PAGE_STARTS: [usize; PAGES + 1] = [0, 4, 8, 12, 16, FIELDS.len()];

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
    /// The chance a step's beat is redrawn, in percent.
    pub chance_percent: u8,
    /// Which steps play and which tie.
    pub rhythm: Rhythm,
    /// The gate's length, in percent of the step's duration.
    pub gate_percent: u8,
    /// How a group's durations are shaped.
    pub shape: Shape,
    /// Steps in a group, 1 to [`MAX_GROUP`]; at most the loop's length.
    pub group: u8,
    /// How the voices after the first read its groups.
    pub modify: Modify,
    /// The factor of each voice after the first, 0 to [`MAX_FACTOR`].
    pub factors: [u8; DERIVED],
    /// What each port carries.
    pub outs: [Signal; CV_CHANNELS],
}

impl Settings {
    /// The settings at start: `MELODY`'s rhythm at start, each voice after
    /// the first a step later than the one before, the first voice's
    /// trigger, gate and accent and the second voice's trigger on the four
    /// ports.
    pub const DEFAULT: Self = Self {
        length: DEFAULT_LENGTH,
        chance_percent: 0,
        rhythm: Rhythm::DEFAULT,
        gate_percent: 50,
        shape: Shape::DEFAULT,
        group: DEFAULT_GROUP,
        modify: Modify::Shift,
        factors: [1, 2, 3],
        outs: [
            Signal::Trig(0),
            Signal::Gate(0),
            Signal::Accent(0),
            Signal::Trig(1),
        ],
    };

    /// The value of a setting that takes an input, as a number.
    fn number(&self, setting: Setting) -> i32 {
        match setting {
            Setting::Length => i32::from(self.length),
            Setting::Chance => i32::from(self.chance_percent),
            Setting::Density => i32::from(self.rhythm.density),
            Setting::Variation => i32::from(self.shape.variation),
            Setting::Flow => i32::from(self.shape.flow),
            Setting::Accents => i32::from(self.rhythm.accents),
            Setting::Factor(voice) => i32::from(self.factors[usize::from(voice) - 1]),
            _ => 0,
        }
    }

    /// Sets a setting that takes an input from a number within its bounds.
    fn set_number(&mut self, setting: Setting, value: i32) {
        let byte = u8::try_from(value).unwrap_or(0);
        match setting {
            Setting::Length => self.length = byte,
            Setting::Chance => self.chance_percent = byte,
            Setting::Density => self.rhythm.density = byte,
            Setting::Variation => self.shape.variation = byte,
            Setting::Flow => self.shape.flow = i8::try_from(value).unwrap_or(0),
            Setting::Accents => self.rhythm.accents = byte,
            Setting::Factor(voice) => self.factors[usize::from(voice) - 1] = byte,
            _ => {}
        }
    }
}

/// What `WEAVE` is set by (journal/D-043), in the order of the screen.
#[expect(
    clippy::cast_possible_wrap,
    clippy::cast_possible_truncation,
    reason = "every bound here is below a hundred; `From` is not `const`"
)]
pub const PARAM_SPECS: [ParamSpec; 18] = [
    ParamSpec::number("LENGTH", (1, MAX_STEPS as i32), 1, 0, Unit::None).assignable(),
    ParamSpec::number("CHANGE", (0, 100), 1, 0, Unit::Percent).assignable(),
    ParamSpec::number("DENSITY", (0, 100), 1, 0, Unit::Percent).assignable(),
    ParamSpec::number("LEGATO", (0, 100), 1, 0, Unit::Percent),
    ParamSpec::number("GATE", (1, 99), 1, 0, Unit::Percent),
    ParamSpec::number("VARIATION", (0, 100), 1, 0, Unit::Percent).assignable(),
    ParamSpec::number("GROUP", (1, MAX_GROUP as i32), 1, 0, Unit::None),
    ParamSpec::choice("GRID", &GRID_NAMES),
    ParamSpec::number(
        "FLOW",
        (-(MAX_FLOW as i32), MAX_FLOW as i32),
        1,
        0,
        Unit::Percent,
    )
    .assignable(),
    ParamSpec::number("ACCENTS", (0, 100), 1, 0, Unit::Percent).assignable(),
    ParamSpec::choice("OUT1", &SIGNAL_NAMES),
    ParamSpec::choice("OUT2", &SIGNAL_NAMES),
    ParamSpec::choice("OUT3", &SIGNAL_NAMES),
    ParamSpec::choice("OUT4", &SIGNAL_NAMES),
    ParamSpec::choice("MODIFY", &MODIFY_NAMES),
    ParamSpec::number("FACTOR 2", (0, MAX_FACTOR as i32), 1, 0, Unit::None).assignable(),
    ParamSpec::number("FACTOR 3", (0, MAX_FACTOR as i32), 1, 0, Unit::None).assignable(),
    ParamSpec::number("FACTOR 4", (0, MAX_FACTOR as i32), 1, 0, Unit::None).assignable(),
];

/// What `WEAVE` can be read for: the step reached last, from 1.
#[expect(
    clippy::cast_possible_wrap,
    clippy::cast_possible_truncation,
    reason = "`MAX_STEPS` is 32; `From` is not `const`"
)]
pub const OBSERVABLES: [ParamSpec; 1] = [ParamSpec::number(
    "STEP",
    (1, MAX_STEPS as i32),
    1,
    0,
    Unit::None,
)];

/// What `WEAVE` can be asked to do: draw the whole pattern anew, as
/// `REROLL` does; arm it, as `RESET` does; give every step back as drawn,
/// as `UNEDIT` does.
pub const ACTIONS: [&str; 3] = ["REROLL", "RESET", "UNEDIT"];

/// The gate on `GATE`: open for a time, or held to the next step for a tie.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Gate {
    /// Time left open.
    micros: u32,
    /// Whether it stays open until the next step, which ties to the step
    /// playing.
    held: bool,
    /// Whether it is kept low on this tick, so that a new gate after an open
    /// one shows its rising edge.
    gap: bool,
    /// Whether it was open on the last tick.
    was_open: bool,
}

impl Gate {
    /// Shut, nothing held.
    const SHUT: Self = Self {
        micros: 0,
        held: false,
        gap: false,
        was_open: false,
    };

    /// Whether it is open now.
    const fn open(self) -> bool {
        !self.gap && (self.held || self.micros > 0)
    }

    /// Lets `elapsed` microseconds pass: the gap lasts a tick, and a gate that
    /// would end within it opens for the next one, or its edge would be lost.
    const fn advance(&mut self, elapsed: u32) {
        self.was_open = self.open();
        if !self.gap || self.micros > elapsed {
            self.micros = self.micros.saturating_sub(elapsed);
        }
        self.gap = false;
    }

    /// Opens it for `micros`, a tick low first if it was open on the last
    /// tick, so that a reader sees its rising edge. The last tick rather than
    /// the time left: a gate that ended within this one was never seen low.
    const fn raise(&mut self, micros: u32) {
        if self.was_open {
            self.gap = true;
        }
        self.micros = micros;
    }
}

/// Where the steps' screen puts each voice's steps, computed from the
/// plans of the whole loop and kept in the render cache while what they are
/// computed from stays (journal/D-073, D-071): planning a loop of 32
/// steps took the most of a frame, on every frame. Laid out a voice a tick
/// before the frame that needs it, so that no tick plans every voice.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Layout {
    /// What it is computed from; `None` before the first frame.
    drawn: Option<Drawn>,
    /// The voices laid out for it, the first voice's first: all
    /// [`VOICES`] once it is whole.
    laid: u8,
    /// When each of the first voice's steps starts, in clock periods
    /// (16.16), the loop's end after the last: what the derived voices are
    /// placed by.
    starts: [u32; MAX_STEPS + 1],
    /// Each of the first voice's steps' length, in its group's units.
    lengths: [u16; MAX_STEPS],
    /// Each voice's row, the first voice's first.
    rows: [Row; VOICES],
}

impl Layout {
    /// Nothing computed yet.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            drawn: None,
            laid: 0,
            starts: [0; MAX_STEPS + 1],
            lengths: [0; MAX_STEPS],
            rows: [Row::EMPTY; VOICES],
        }
    }

    /// Takes in what `pattern` and `latched` lay the steps out from now,
    /// starting over when it changed: whether it is laid out whole for it.
    fn follow(&mut self, pattern: &Pattern, latched: &Settings) -> bool {
        let fresh = self.drawn.is_none();
        let drawn = self.drawn.get_or_insert(Drawn::NONE);
        if drawn.take(pattern, latched) || fresh {
            self.laid = 0;
        }
        usize::from(self.laid) == VOICES
    }

    /// Lays out the next voice not laid out yet: the first voice's columns
    /// by its steps' durations, a pixel each and the rest shared, from
    /// x = 1, a pixel left of the first and one right of each for the
    /// editor's frame, each group planned once; a derived voice's slots at
    /// the times its durations give them, in the first voice's columns.
    #[inline(never)]
    fn lay_out_next(&mut self) {
        let Some(drawn) = &self.drawn else {
            return;
        };
        let voice = usize::from(self.laid);
        match voice {
            0 => lay_out_first(
                drawn,
                &mut self.starts,
                &mut self.lengths,
                &mut self.rows[0],
            ),
            _ if voice < VOICES => lay_out_derived(
                drawn,
                &self.starts,
                &self.lengths,
                voice - 1,
                &mut self.rows[voice],
            ),
            _ => return,
        }
        self.laid += 1;
    }
}

/// The column a step that starts at `time`, in clock periods (16.16),
/// takes in a loop of `length` steps that `starts` places: a pixel each and
/// the rest shared by time, from x = 1.
fn column(length: usize, starts: &[u32; MAX_STEPS + 1], step: usize, time: u32) -> u8 {
    let count = i32::try_from(length).unwrap_or(1);
    let span = WIDTH_I32 - 1;
    let loop_end = i64::from(starts[length].max(1));
    let shared = i64::from(span - count) * i64::from(time) / loop_end;
    let x = 1 + i32::try_from(step).unwrap_or(0) + i32::try_from(shared).unwrap_or(0);
    u8::try_from(x).unwrap_or(u8::MAX)
}

/// The column of a time in the loop, in clock periods (16.16): in the step
/// that starts last at or before it, as the first voice's columns.
fn column_at(length: usize, starts: &[u32; MAX_STEPS + 1], time: u32) -> u8 {
    let step = starts[..=length]
        .iter()
        .rposition(|&start| start <= time)
        .unwrap_or(0);
    column(length, starts, step, time)
}

/// The first voice's row, its steps' starts and lengths, from `drawn`.
fn lay_out_first(
    drawn: &Drawn,
    starts: &mut [u32; MAX_STEPS + 1],
    lengths: &mut [u16; MAX_STEPS],
    row: &mut Row,
) {
    let length = usize::from(drawn.length);
    let group = usize::from(drawn.group.max(1));
    *lengths = [0; MAX_STEPS];
    *starts = plan_loop(
        &drawn.weights[..length],
        &drawn.fixed[..length],
        group,
        drawn.shape,
        |plan| {
            for (index, length) in lengths[plan.first()..]
                .iter_mut()
                .take(plan.count())
                .enumerate()
            {
                *length = plan.length(index);
            }
        },
    );
    *row = Row::EMPTY;
    for step in 0..=length {
        row.columns[step] = column(length, starts, step, starts[step]);
        // Absorbed by its plan, given no unit: the last step of a group
        // given nothing still ends where the next group starts.
        if step < length && lengths[step] == 0 {
            row.absorbed |= 1 << step;
        }
    }
}

/// Derived voice `index`'s row, from `drawn` and the first voice's steps'
/// `starts` and `lengths`.
fn lay_out_derived(
    drawn: &Drawn,
    starts: &[u32; MAX_STEPS + 1],
    lengths: &[u16; MAX_STEPS],
    index: usize,
    row: &mut Row,
) {
    let length = usize::from(drawn.length);
    let group = usize::from(drawn.group.max(1));
    let shape = drawn.shape;
    *row = Row::EMPTY;
    for first in (0..length).step_by(group) {
        let count = group.min(length - first);
        let units = shape.grid.units(u32::try_from(count).unwrap_or(1));
        let plan = Plan::with_lengths(first, units, &lengths[first..first + count]);
        let shared = Group {
            plan: &plan,
            weights: &drawn.weights[first..first + count],
            fixed: &drawn.fixed[first..],
            shape,
        };
        let (from, to) = (starts[first], starts[first + count]);
        let time = |onset: u32| {
            let into = u64::from(to - from) * u64::from(onset) / u64::from(units.max(1));
            from + u32::try_from(into).unwrap_or(0)
        };
        let derived = derive(drawn.modify, drawn.factors[index], &shared);
        row.shift = derived.shift();
        row.fill = derived.fill;
        let mut onset = 0;
        for slot in 0..count {
            row.columns[first + slot] = column_at(length, starts, time(onset));
            let length = derived.plan.length(slot);
            if length == 0 {
                row.absorbed |= 1 << (first + slot);
            }
            onset += u32::from(length);
        }
    }
    row.columns[length] = column_at(length, starts, starts[length]);
}

impl Default for Layout {
    fn default() -> Self {
        Self::new()
    }
}

/// What a [`Layout`] is computed from, whole rather than folded: the
/// render cache is the screen's in front, whichever instance it shows, and
/// a layout is reused only for exactly what it was laid out from. Taken in
/// place, each frame, so that the stack holds no copy.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Drawn {
    /// The loop's steps.
    length: u8,
    /// Steps a group.
    group: u8,
    /// The durations' shape.
    shape: Shape,
    /// How the voices after the first are derived.
    modify: Modify,
    /// Their factors.
    factors: [u8; DERIVED],
    /// Each step's weight, 0 past the loop's end.
    weights: [u8; MAX_STEPS],
    /// Each step's own duration, `None` past the loop's end.
    fixed: [Option<Ticks>; MAX_STEPS],
}

impl Drawn {
    /// Nothing yet.
    const NONE: Self = Self {
        length: 0,
        group: 0,
        shape: Shape {
            variation: 0,
            grid: Grid::Quarter,
            flow: 0,
        },
        modify: Modify::Shift,
        factors: [0; DERIVED],
        weights: [0; MAX_STEPS],
        fixed: [None; MAX_STEPS],
    };

    /// Takes in what `pattern` and `latched` lay the steps out from now:
    /// whether it differs from what it held.
    fn take(&mut self, pattern: &Pattern, latched: &Settings) -> bool {
        let length = pattern.length();
        let mut changed = self.length != length
            || self.group != latched.group
            || self.shape != latched.shape
            || self.modify != latched.modify
            || self.factors != latched.factors;
        self.length = length;
        self.group = latched.group;
        self.shape = latched.shape;
        self.modify = latched.modify;
        self.factors = latched.factors;
        for (step, (weight, fixed)) in self.weights.iter_mut().zip(&mut self.fixed).enumerate() {
            let (now_weight, now_fixed) = if step < usize::from(length) {
                let beat = pattern.drawn(step);
                (beat.weight, beat.fixed())
            } else {
                (0, None)
            };
            changed |= *weight != now_weight || *fixed != now_fixed;
            *weight = now_weight;
            *fixed = now_fixed;
        }
        changed
    }
}

/// A voice's row on the steps' screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Row {
    /// The column each step or slot of the loop starts in, the loop's end
    /// after the last.
    columns: [u8; MAX_STEPS + 1],
    /// A bit per step or slot given nothing: absorbed, not drawn.
    absorbed: u32,
    /// How many steps a derived voice's slots are moved by.
    shift: u8,
    /// The factor a derived voice fills the first voice's rests by.
    fill: Option<u8>,
}

impl Row {
    /// No step.
    const EMPTY: Self = Self {
        columns: [0; MAX_STEPS + 1],
        absorbed: 0,
        shift: 0,
        fill: None,
    };

    /// The column step or slot `index` starts in.
    fn column(&self, index: usize) -> i32 {
        i32::from(self.columns.get(index).copied().unwrap_or(0))
    }

    /// Whether step or slot `index` is given nothing.
    const fn absorbed(&self, index: usize) -> bool {
        index < MAX_STEPS && self.absorbed & (1 << index) != 0
    }
}

/// What the derived voices' groups are rebuilt from as their slots start
/// (journal/D-073): the first voice's group as it began, since a
/// step reached is redrawn under it, and the settings read then.
#[derive(Debug, Clone, Copy)]
struct Derivation {
    /// The rule the three voices follow.
    modify: Modify,
    /// Each voice's factor.
    factors: [u8; DERIVED],
    /// The durations' shape.
    shape: Shape,
    /// The group's drawn weights, from its first step.
    weights: [u8; MAX_STEPS],
}

impl Derivation {
    /// Before any group.
    const NONE: Self = Self {
        modify: Settings::DEFAULT.modify,
        factors: Settings::DEFAULT.factors,
        shape: Settings::DEFAULT.shape,
        weights: [0; MAX_STEPS],
    };
}

/// A voice after the first (journal/D-073): where its group, derived
/// from the first voice's, is under way, and what it plays.
#[derive(Debug, Clone, Copy)]
struct Voice {
    /// Where its next slot starts, in the group's units; `None` until a
    /// group starts.
    onset: Option<u16>,
    /// Its slots of the group started so far.
    started: u8,
    /// Its trigger, as wide as the clock's pulses ([`WeaveApp::trigger_micros`]).
    trigger: Gate,
    /// Its gate, never held: a derived voice does not tie.
    gate: Gate,
    /// Whether the slot it pulsed for last was accented.
    accent: bool,
    /// Time since its last pulse, saturated.
    since_trigger: u32,
}

impl Voice {
    /// Silent, waiting for a group.
    const IDLE: Self = Self {
        onset: None,
        started: 0,
        trigger: Gate::SHUT,
        gate: Gate::SHUT,
        accent: false,
        since_trigger: MIN_SPACING_MICROS,
    };

    /// Lets `elapsed` microseconds pass.
    fn advance(&mut self, elapsed: u32) {
        self.gate.advance(elapsed);
        self.trigger.advance(elapsed);
        self.since_trigger = self.since_trigger.saturating_add(elapsed);
    }
}

/// A looping rhythm in four voices: a trigger per step, a gate and an
/// accent each.
#[derive(Debug, Clone)]
pub struct WeaveApp {
    settings: Settings,
    pattern: Pattern,
    /// The rate of `CLOCK`, which the durations are shares of.
    tempo: Tempo,
    /// The submenu of a setting's input; the inputs themselves are the
    /// host's (journal/D-056).
    assign_menu: AssignMenu,
    /// The group under way and which of its steps have started.
    schedule: Schedule,
    /// Whether the step `TRIG` pulsed for last, the last that played, was
    /// accented as it played: `ACCENT` holds it over the rests, even if
    /// that step is redrawn meanwhile. Not before any step plays.
    accent: bool,
    /// `TRIG1`, as wide as the clock's pulses ([`Self::trigger_micros`]).
    trigger: Gate,
    /// How long `CLOCK` has been high, since its last rising edge.
    clock_high: u32,
    /// How long `CLOCK` stayed high the last time it fell, 0 until it has
    /// fallen once.
    clock_width: u32,
    /// Time since the last pulse on `TRIG`, saturated.
    since_trigger: u32,
    /// The field picked, an index in [`FIELDS`]; a byte, as every field
    /// of the largest applet counts (journal/D-038).
    selected: u8,
    /// The step the panel edits, `None` outside the steps.
    editing: Option<u8>,
    /// `CLOCK` and `RESET` on the last tick, for their rising edges.
    high: [bool; 2],
    gate: Gate,
    /// How long `REROLL` still reads `DONE`.
    rerolled: u32,
    /// How long `UNEDIT` still reads `DONE`.
    unedited: u32,
    /// How long the editor's frame still blinks, a step given back as drawn.
    restored: u32,
    /// The voices after the first.
    voices: [Voice; DERIVED],
    /// What they are rebuilt from as their slots start.
    derivation: Derivation,
}

impl WeaveApp {
    /// The default settings, a pattern drawn, armed.
    #[must_use]
    pub fn new() -> Self {
        fresh::blank(Self::blank).start()
    }

    /// What [`Self::new`] starts from, not yet started (journal/D-057).
    pub const fn blank(token: Blank) -> Unstarted<Self> {
        Unstarted::new(
            Self {
                settings: Settings::DEFAULT,
                pattern: Pattern::BLANK,
                tempo: Tempo::new(),
                assign_menu: AssignMenu::new(),
                schedule: Schedule::ARMED,
                accent: false,
                trigger: Gate::SHUT,
                clock_high: 0,
                clock_width: 0,
                since_trigger: MIN_SPACING_MICROS,
                selected: 0,
                editing: None,
                high: [false; 2],
                gate: Gate::SHUT,
                rerolled: 0,
                unedited: 0,
                restored: 0,
                voices: [Voice::IDLE; DERIVED],
                derivation: Derivation::NONE,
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
    pub const fn pattern(&self) -> &Pattern {
        &self.pattern
    }

    /// The setting the right encoder changes.
    #[must_use]
    pub const fn selected(&self) -> Setting {
        FIELDS[self.selected as usize]
    }

    /// The page of settings on screen, from 0: the selected setting's.
    #[must_use]
    pub fn page(&self) -> usize {
        let selected = usize::from(self.selected);
        (0..PAGES)
            .find(|&page| selected < PAGE_STARTS[page + 1])
            .unwrap_or(PAGES - 1)
    }

    /// The indices in [`FIELDS`] of the page on screen.
    fn page_rows(&self) -> core::ops::Range<usize> {
        let page = self.page();
        PAGE_STARTS[page]..PAGE_STARTS[page + 1]
    }

    /// The step the panel edits, `None` outside the steps.
    #[must_use]
    pub fn editing(&self) -> Option<usize> {
        self.editing.map(usize::from)
    }

    /// Whether the input submenu is open.
    #[must_use]
    pub const fn assigning(&self) -> bool {
        self.assign_menu.is_open()
    }

    /// The levels of the four ports now, `OUT1` to `OUT4`, each its pick.
    #[must_use]
    pub fn outputs(&self) -> [MilliVolts; CV_CHANNELS] {
        self.levels()
    }

    /// Follows the panel, `CLOCK` and `RESET`, sets the outputs.
    pub fn update(
        &mut self,
        input: &InputSnapshot,
        assigned: &mut AssignmentsMut<'_>,
    ) -> [MilliVolts; CV_CHANNELS] {
        self.follow_panel(input, assigned);
        let assigned = &assigned.as_ref();
        let elapsed = input.elapsed_micros;
        self.gate.advance(elapsed);
        self.trigger.advance(elapsed);
        self.since_trigger = self.since_trigger.saturating_add(elapsed);
        self.rerolled = self.rerolled.saturating_sub(elapsed);
        self.unedited = self.unedited.saturating_sub(elapsed);
        self.restored = self.restored.saturating_sub(elapsed);
        for voice in &mut self.voices {
            voice.advance(elapsed);
        }
        self.assign_menu.read(input, assigned);
        self.tempo.advance(elapsed);

        let [clock, reset] = [input.triggers[0], input.triggers[1]];
        if self.high[0] {
            self.clock_high = self.clock_high.saturating_add(elapsed);
            if !clock {
                self.clock_width = self.clock_high;
            }
        }
        if clock && !self.high[0] {
            self.clock_high = 0;
        }
        if reset && !self.high[1] {
            self.arm();
        }
        if clock && !self.high[0] {
            self.tempo.edge();
            self.edge(assigned);
        }
        self.high = [clock, reset];
        self.start_due(assigned);

        self.levels()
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

    /// Arms the pattern: the next clock starts a group on the first step,
    /// the rest of the group under way abandoned.
    fn arm(&mut self) {
        self.pattern.reset();
        self.schedule.arm();
        for voice in &mut self.voices {
            voice.onset = None;
        }
    }

    /// Reaches step `step`, redrawing its beat first with `chance`.
    fn reach(&mut self, step: usize, chance: u8) {
        self.pattern.enter(step, chance);
    }

    /// Counts a clock edge; one that starts a group reaches the steps the
    /// last one left and plans the new one with the settings its inputs
    /// give now.
    fn edge(&mut self, assigned: &Assignments<'_>) {
        let latched = self.with_inputs(assigned);
        self.pattern.set_length(latched.length);
        let length = usize::from(self.pattern.length());
        let Edge::Starts { skipped, first } = self.schedule.edge(length) else {
            return;
        };
        let chance = latched.chance_percent;
        for step in skipped.filter(|&step| step < length) {
            self.reach(step, chance);
        }
        let count = usize::from(latched.group.max(1)).min(length - first);
        let weights = self.pattern.weights();
        let fixed = self.pattern.fixed();
        let (weights, fixed) = (&weights[first..first + count], &fixed[first..first + count]);
        let plan = Plan::with_fixed(first, weights, fixed, latched.shape);
        self.schedule.begin(plan);
        let mut kept = [0; MAX_STEPS];
        kept[..count].copy_from_slice(weights);
        self.derivation = Derivation {
            modify: latched.modify,
            factors: latched.factors,
            shape: latched.shape,
            weights: kept,
        };
        for voice in &mut self.voices {
            voice.onset = Some(0);
            voice.started = 0;
        }
    }

    /// Starts every step of the group now due.
    fn start_due(&mut self, assigned: &Assignments<'_>) {
        let since = self.tempo.since_micros().unwrap_or(0);
        let period = self.tempo.period_micros();
        while let Some(index) = self.schedule.due(since, period) {
            self.start(index, assigned);
        }
        let edges = self.schedule.edges();
        let Some(plan) = self.schedule.plan().copied() else {
            return;
        };
        for voice in 0..DERIVED {
            // Rebuilt once a tick at most, and only when a slot is due.
            let mut built = None;
            while let Some(onset) = self.voices[voice].onset {
                let index = usize::from(self.voices[voice].started);
                if index >= plan.count() || !plan.reached_at(u32::from(onset), edges, since, period)
                {
                    break;
                }
                let Some(derived) = built.or_else(|| self.derived(voice)) else {
                    break;
                };
                built = Some(derived);
                let state = &mut self.voices[voice];
                state.started += 1;
                state.onset = Some(onset.saturating_add(derived.plan.length(index)));
                self.start_derived(voice, &derived, index, assigned);
            }
        }
    }

    /// Derived voice `voice`'s group under way, rebuilt from the first
    /// voice's as it began; `None` before any group. Its steps' own
    /// durations are read as they are now, an edit under the group heard
    /// from the voice's next slot.
    fn derived(&self, voice: usize) -> Option<Derived> {
        let plan = self.schedule.plan()?;
        let derivation = &self.derivation;
        let (first, count) = (plan.first(), plan.count());
        let fixed = self.pattern.fixed();
        let group = Group {
            plan,
            weights: derivation.weights.get(..count)?,
            fixed: fixed.get(first..first + count)?,
            shape: derivation.shape,
        };
        let factor = derivation.factors.get(voice).copied()?;
        Some(derive(derivation.modify, factor, &group))
    }

    /// Starts slot `index` of derived voice `voice`'s group with the
    /// settings its inputs give now: by its source step's ranks as the
    /// voice reads them ([`voices::voice_beat`]), or in the first voice's
    /// rests when it fills; never
    /// tied, its gate `GATE` percent of the slot's duration.
    fn start_derived(
        &mut self,
        voice: usize,
        derived: &Derived,
        index: usize,
        assigned: &Assignments<'_>,
    ) {
        let plan = derived.plan;
        if plan.length(index) == 0 {
            return;
        }
        let latched = self.with_inputs(assigned);
        let step = plan.first() + derived.source(index);
        if step >= usize::from(self.pattern.length()) {
            return;
        }
        let rhythm = latched.rhythm;
        let first = self.pattern.beat(step);
        let beat = voices::voice_beat(voice, self.pattern.drawn(step), self.pattern.edit(step));
        let plays = match derived.fill {
            Some(factor) => !first.plays(rhythm) && beat.fills(factor),
            None => beat.plays(rhythm),
        };
        let period = self.tempo.period_micros();
        let trigger = self.trigger_micros(period.map(|period| plan.duration_micros(index, period)));
        let state = &mut self.voices[voice];
        if !plays || state.since_trigger < MIN_SPACING_MICROS {
            return;
        }
        state.trigger.raise(trigger);
        state.since_trigger = 0;
        state.accent = beat.accented(rhythm);
        let gate = period.map_or(UNKNOWN_GATE_MICROS, |period| {
            let duration = u64::from(plan.duration_micros(index, period));
            let part = duration * u64::from(latched.gate_percent) / 100;
            u32::try_from(part).unwrap_or(u32::MAX)
        });
        state.gate.raise(gate.max(MIN_GATE_MICROS));
    }

    /// Starts step `index` of the group with the settings its inputs give
    /// now.
    ///
    /// A silent step sends nothing and closes a held gate, so that `TRIG`
    /// clocks only what is heard and `ACCENT` keeps the accent of the note
    /// still sounding. An absorbed step (no share of the group, or too soon
    /// after the last pulse) sends nothing either. One that plays pulses
    /// `TRIG`, ties to a held gate or opens a new one (a tick low first after
    /// an open one) for `GATE` percent of its duration, and holds it to the
    /// next step that plays when that one ties to it.
    fn start(&mut self, index: usize, assigned: &Assignments<'_>) {
        let Some(plan) = self.schedule.plan().copied() else {
            return;
        };
        let latched = self.with_inputs(assigned);
        self.pattern.set_length(latched.length);
        let step = plan.first() + index;
        if step >= usize::from(self.pattern.length()) {
            // The loop shrank under the group: the next edge goes on.
            return;
        }
        self.reach(step, latched.chance_percent);
        if plan.length(index) == 0 {
            return;
        }
        let rhythm = latched.rhythm;
        let beat = self.pattern.beat(step);
        if !beat.plays(rhythm) {
            self.gate.held = false;
            return;
        }
        if self.since_trigger < MIN_SPACING_MICROS {
            return;
        }
        let duration = self
            .tempo
            .period_micros()
            .map(|period| plan.duration_micros(index, period));
        self.trigger.raise(self.trigger_micros(duration));
        self.since_trigger = 0;
        self.accent = beat.accented(rhythm);
        let tied = beat.ties(rhythm) && self.gate.held;
        let next = match plan.next_played(index) {
            Some(next) => plan.first() + next,
            None => self.pattern.after(plan.first() + plan.count() - 1),
        };
        self.gate.held = self.pattern.beat(next).ties(rhythm);
        let gate = self
            .tempo
            .period_micros()
            .map_or(UNKNOWN_GATE_MICROS, |period| {
                let duration = u64::from(plan.duration_micros(index, period));
                let part = duration * u64::from(latched.gate_percent) / 100;
                u32::try_from(part).unwrap_or(u32::MAX)
            });
        let gate = gate.max(MIN_GATE_MICROS);
        if tied {
            self.gate.micros = gate;
        } else {
            self.gate.raise(gate);
        }
    }

    /// How long a trigger stays high on a step of `duration` microseconds
    /// (`None` until the clock's rate is known): as long as the clock's last
    /// pulse, as `CATALYST`'s, a tick until the clock has once fallen; two
    /// ticks shorter than the step at most, so that it falls a tick before
    /// the next one even when that one starts a tick late; a tick at
    /// least, so that a reader sees it.
    fn trigger_micros(&self, duration: Option<u32>) -> u32 {
        let width = self.clock_width.max(Pulse::MICROS);
        let width = duration.map_or(width, |duration| {
            width.min(duration.saturating_sub(MIN_SPACING_MICROS))
        });
        width.max(Pulse::MICROS)
    }

    /// Whether the editor's frame shows now: off in the first half of each
    /// blink while it blinks, a step given back as drawn.
    const fn framed(&self) -> bool {
        self.restored == 0 || (RESTORED_MICROS - self.restored) / BLINK_MICROS % 2 == 1
    }

    /// Moves step `step`'s edit on: from its draw to the next of NORMAL,
    /// ACCENT and SILENCE after what it plays now, round them, then back to
    /// its draw once round, at the state it was drawn in (journal/D-073).
    /// The step plays plain, accented, or rests, whatever `DENSITY` (above
    /// 0 %) and `ACCENTS`; its draw stays under the edit.
    fn cycle_step(&mut self, step: usize, assigned: &Assignments<'_>) {
        use self::pattern::Edit;
        let rhythm = self.with_inputs(assigned).rhythm;
        let state = |beat: pattern::Beat| {
            if !beat.plays(rhythm) {
                Edit::Silence
            } else if beat.accented(rhythm) {
                Edit::Accent
            } else {
                Edit::Normal
            }
        };
        let next = |edit: Edit| match edit {
            Edit::Normal => Edit::Accent,
            Edit::Accent => Edit::Silence,
            Edit::Drawn | Edit::Silence => Edit::Normal,
        };
        let drawn = state(self.pattern.drawn(step));
        let edit = match self.pattern.edit(step) {
            Edit::Drawn => next(drawn),
            edit if edit == drawn => {
                self.restored = RESTORED_MICROS;
                Edit::Drawn
            }
            edit => next(edit),
        };
        self.pattern.set_edit(step, edit);
    }

    /// Draws the whole pattern anew.
    fn reroll(&mut self) {
        self.pattern.reroll();
        self.rerolled = DONE_MICROS;
    }

    /// Gives every step back as drawn, the draw kept: what the editor
    /// imposed taken off, durations and plays alike.
    fn unedit(&mut self) {
        self.pattern.unedit();
        self.unedited = DONE_MICROS;
    }

    /// What the four ports carry, each its pick.
    fn levels(&self) -> [MilliVolts; CV_CHANNELS] {
        let high = |on: bool| if on { HIGH_MV } else { 0 };
        let derived = |voice: u8| &self.voices[usize::from(voice).clamp(1, DERIVED) - 1];
        self.settings.outs.map(|signal| match signal {
            Signal::Trig(0) => high(self.trigger.open()),
            Signal::Gate(0) => high(self.gate.open()),
            Signal::Accent(0) => high(self.accent),
            Signal::Trig(voice) => high(derived(voice).trigger.open()),
            Signal::Gate(voice) => high(derived(voice).gate.open()),
            Signal::Accent(voice) => high(derived(voice).accent),
        })
    }

    fn follow_panel(&mut self, input: &InputSnapshot, assigned: &mut AssignmentsMut<'_>) {
        if self.assign_menu.follow(input, assigned) {
            return;
        }
        let assigned = &assigned.as_ref();
        let length = usize::from(self.pattern.length());
        if input.buttons.pressed(Button::LeftEncoder) {
            self.editing = match self.editing {
                Some(_) => None,
                None => u8::try_from(self.pattern.position().unwrap_or(0).min(length - 1)).ok(),
            };
        }
        if let Some(step) = self.editing() {
            let step = wrapped(
                step.min(length - 1),
                length,
                i32::from(input.controls.delta(0)),
            );
            self.editing = u8::try_from(step).ok();
            let turn = input.turn(1);
            if !turn.is_still() {
                self.turn_duration(step, turn, assigned);
            }
            if input.buttons.tapped(Button::RightEncoder) {
                self.cycle_step(step, assigned);
            }
            if input.buttons.long_pressed(Button::RightEncoder) {
                // A new beat, shared by weight again.
                self.pattern.redraw(step);
                self.pattern.set_fixed(step, None);
            }
            return;
        }
        let picks = i32::from(input.controls.delta(0));
        if picks != 0 {
            let picked = Walk::paged(FIELDS.len(), PAGES).moved(usize::from(self.selected), picks);
            self.selected = u8::try_from(picked).unwrap_or(0);
        }
        if input.buttons.tapped(Button::RightEncoder) {
            match self.selected() {
                Setting::Reroll => self.reroll(),
                Setting::Unedit => self.unedit(),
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

    /// Turns `setting` by `turn`, within its bounds; `GRID`, an amount,
    /// stops at its ends. A number is accelerated by its number of values
    /// (journal/D-059), a choice moves a name a detent.
    fn change(&mut self, setting: Setting, turn: Turn) {
        let turns = turn.detents();
        let Some(index) = setting.param() else {
            return;
        };
        let value = match (self.get(index), PARAM_SPECS[index].kind) {
            (Some(ParamValue::Number(value)), Kind::Number { min, max, .. }) => {
                let moved = value.saturating_add(turn.over(PARAM_SPECS[index].values()));
                ParamValue::Number(moved.clamp(min, max))
            }
            (Some(ParamValue::Choice(choice)), Kind::Choice(names)) => {
                let last = i32::try_from(names.len()).unwrap_or(1) - 1;
                let moved = (i32::from(choice) + turns).clamp(0, last);
                ParamValue::Choice(u8::try_from(moved).unwrap_or(0))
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
            Setting::Density => write!(out, "{}%", settings.rhythm.density),
            Setting::Legato => write!(out, "{}%", settings.rhythm.legato),
            Setting::Gate => write!(out, "{}%", settings.gate_percent),
            Setting::Variation => write!(out, "{}%", settings.shape.variation),
            Setting::Group => write!(out, "{}", settings.group),
            Setting::Grid => write!(out, "{}", GRID_NAMES[settings.shape.grid.index()]),
            Setting::Flow => write_percent(out, i32::from(settings.shape.flow)),
            Setting::Accents => write!(out, "{}%", settings.rhythm.accents),
            Setting::Out(port) => write!(
                out,
                "{}",
                SIGNAL_NAMES[settings.outs[usize::from(port)].index()]
            ),
            Setting::Modify => write!(out, "{}", MODIFY_NAMES[settings.modify.index()]),
            Setting::Factor(voice) => write!(out, "{}", settings.factors[usize::from(voice) - 1]),
            Setting::Reroll | Setting::Unedit => write!(out, "PRESS"),
        };
    }

    /// `setting`'s value as its row shows it: an action's row says `DONE`
    /// for a moment after it.
    fn value_text(&self, setting: Setting) -> TextBuf<16> {
        let mut value = TextBuf::<16>::new();
        let done = match setting {
            Setting::Reroll => self.rerolled,
            Setting::Unedit => self.unedited,
            _ => 0,
        };
        if done > 0 {
            let _ = write!(value, "DONE");
        } else {
            Self::write_value(setting, &self.settings, &mut value);
        }
        value
    }

    /// Draws the settings and the steps, these by the layout `kept` holds if
    /// it is still theirs, laid out there anew otherwise.
    pub fn render(
        &self,
        frame: &mut FrameBuffer,
        _context: &TickContext,
        assigned: &Assignments<'_>,
        kept: &mut Layout,
    ) {
        frame.clear();
        self.render_title(frame, assigned);
        self.render_settings(frame, assigned);
        self.render_steps(frame, assigned, kept);
    }

    /// The title bar: the applet and the clock's tempo at the right, or
    /// `EDIT` in the steps with the step's duration there; the step reached or
    /// edited, of the loop.
    fn render_title(&self, frame: &mut FrameBuffer, assigned: &Assignments<'_>) {
        let lit = TextStyle::lit(&FONT_5X8);
        let (name, step) = match self.editing() {
            Some(step) => ("EDIT", Some(step)),
            None => ("WEAVE", self.pattern.position()),
        };
        draw_title(frame, name);
        title::draw_position(frame, step, self.pattern.length(), STEP_LEFT);
        // At the right, the clock's tempo, as `RATCHET` writes it; in the
        // editor, the edited step's duration in its place, in detents of
        // the grid as a note value (`12/64`), after `~` while it is its
        // share by weight.
        let (tempo, duration);
        let right = match self.editing() {
            None => {
                tempo = title::tempo(self.tempo.bpm());
                tempo.as_str()
            }
            Some(step) => {
                let (ticks, shared) = match self.pattern.fixed()[step] {
                    Some(fixed) => (fixed, false),
                    None => (self.planned(step, assigned), true),
                };
                duration = Self::written_duration(self.settings.shape.grid, ticks, shared);
                duration.as_str()
            }
        };
        text::draw(
            frame,
            right,
            Point::new(LOOK.input_right, 0),
            lit.aligned(Alignment::Right),
        );
    }

    /// A page of settings under the title bar, the one picked highlighted.
    fn render_settings(&self, frame: &mut FrameBuffer, assigned: &Assignments<'_>) {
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
        let shown = &FIELDS[self.page_rows()];
        for (row, &setting) in (1..).zip(shown) {
            let top = row * ROW_HEIGHT;
            let slot = setting.input_slot();
            // A setting that follows its input shows the input alone.
            let hidden = slot.is_some_and(|slot| assigned.assign(slot).sets());
            let value = (!hidden).then(|| self.value_text(setting));
            let picked = self.editing.is_none() && setting == self.selected();
            row::draw(
                frame,
                Some(assigned),
                top,
                &row::Row {
                    label: setting.label(),
                    value: value.as_ref(),
                    slot,
                    picked,
                },
                LOOK,
            );
            // Left of the widest value, so they never move, and as the
            // durations are shaped now, the input included: the marks show
            // even when `SET` hides the value.
            if matches!(setting, Setting::Flow | Setting::Variation) {
                let shape = self.with_inputs(assigned).shape;
                let columns = if setting == Setting::Flow {
                    flow_marks(shape.flow)
                } else {
                    variation_marks(shape.variation)
                };
                let ink = row::style(LOOK, picked).color;
                marks::draw(frame, MARKS_LEFT, top, columns, ink);
            }
        }
    }

    /// Where each step of the loop starts, in 16.16 clock periods, as the
    /// settings and their inputs share the groups now.
    fn starts(&self, assigned: &Assignments<'_>) -> [u32; MAX_STEPS + 1] {
        let latched = self.with_inputs(assigned);
        let length = usize::from(self.pattern.length());
        starts_with_fixed(
            &self.pattern.weights()[..length],
            &self.pattern.fixed()[..length],
            usize::from(latched.group),
            latched.shape,
        )
    }

    /// How long step `step` lasts the next time round, in [`Ticks`], as
    /// the settings share its group now.
    fn planned(&self, step: usize, assigned: &Assignments<'_>) -> Ticks {
        let starts = self.starts(assigned);
        let (from, to) = (
            starts[step.min(MAX_STEPS)],
            starts[(step + 1).min(MAX_STEPS)],
        );
        let span = u64::from(to.saturating_sub(from)) * u64::from(TICKS_PER_PERIOD);
        Ticks(u16::try_from((span + (1 << 15)) >> 16).unwrap_or(u16::MAX))
    }

    /// The longest step `step` may be given: its whole group, as many
    /// periods as the group has steps.
    fn longest(&self, step: usize, assigned: &Assignments<'_>) -> u16 {
        let length = usize::from(self.pattern.length());
        let group = usize::from(self.with_inputs(assigned).group.max(1));
        let first = step / group * group;
        let count = group.min(length.saturating_sub(first)).max(1);
        u16::try_from(count).unwrap_or(1) * TICKS_PER_PERIOD
    }

    /// A step's duration as the editor's title writes it: in units of
    /// `grid` as a note value (`12/64T`), after `~` while it is its share by
    /// weight.
    fn written_duration(grid: Grid, Ticks(ticks): Ticks, shared: bool) -> TextBuf<9> {
        let unit = grid.ticks();
        let count = (ticks + unit / 2) / unit;
        let mark = if shared { "~" } else { "" };
        // The note value's denominator: `1/16T` less its `1`.
        let denominator = grid.name().get(1..).unwrap_or("");
        let mut text = TextBuf::new();
        let _ = write!(text, "{mark}{count}{denominator}");
        text
    }

    /// Turns step `step`'s duration by `turn`, a unit of the grid a detent,
    /// more when turned fast (journal/D-059), from the duration it has now,
    /// between nothing (the step absorbed, as a share of nothing) and the
    /// whole group, stopping at both: never round to its share again, which
    /// only the long press gives back.
    fn turn_duration(&mut self, step: usize, turn: Turn, assigned: &Assignments<'_>) {
        let unit = i32::from(self.settings.shape.grid.ticks());
        let rung = |ticks: i32| (ticks + unit / 2) / unit;
        let Ticks(now) = self.pattern.fixed()[step].unwrap_or(self.planned(step, assigned));
        let longest = i32::from(self.longest(step, assigned));
        let rungs = rung(longest);
        let values = u32::try_from(rungs + 1).unwrap_or(1);
        let moved = (rung(i32::from(now)) + turn.over(values)).clamp(0, rungs);
        let moved = (moved * unit).min(longest);
        self.pattern
            .set_fixed(step, Some(Ticks(u16::try_from(moved).unwrap_or(0))));
    }

    /// The steps of the loop at the bottom of the screen, side by side, each
    /// column as wide as the step lasts (a pixel at least, so an absorbed
    /// step can still be edited): a bar at full height when accented, at
    /// half when plain, filled when it plays, its top dotted at half when
    /// it rests or is absorbed, joined to the
    /// bar before when it ties; the playhead over the step reached, the step
    /// edited framed.
    fn render_steps(&self, frame: &mut FrameBuffer, assigned: &Assignments<'_>, kept: &mut Layout) {
        let length = usize::from(self.pattern.length());
        let latched = self.with_inputs(assigned);
        let rhythm = latched.rhythm;
        let layout = self.layout(&latched, kept);
        let row = &layout.rows[0];
        let reached = self.pattern.position();
        // Between two groups, a line in the gap, under the playhead's rows
        // and above a plain bar's top: lower, it would fill the gap the two
        // bars beside it keep, and join them into one.
        let group = usize::from(latched.group.max(1));
        let top = STEPS_TOP + PLAYHEAD_ROWS;
        for first in (group..length).step_by(group) {
            gfx::vline(
                frame,
                row.column(first) - 1,
                top,
                BARS_BOTTOM - PLAIN_BAR - top,
                Ink::Lit,
            );
        }
        // The bar before, if it plays, for a tie to join.
        let mut before: Option<i32> = None;
        for step in 0..length {
            let beat = self.pattern.beat(step);
            let x = row.column(step);
            let width = (row.column(step + 1) - x - 1).max(1);
            let absorbed = row.absorbed(step);
            let plays = beat.plays(rhythm) && !absorbed;
            let bar = if plays && beat.accented(rhythm) {
                ACCENTED_BAR
            } else {
                PLAIN_BAR
            };
            if plays {
                gfx::fill_rect(frame, x, BARS_BOTTOM - bar, width, bar, Ink::Lit);
            } else {
                // A rest: dotted at the bars' foot, as `CATALYST`'s.
                gfx::dotted_hline(frame, x, BARS_BOTTOM - 1, width, 2, Ink::Lit);
            }
            if let (true, Some(height)) = (beat.ties(rhythm) && plays, before) {
                // Tied: the gap before filled to the lower of the two bars.
                let joined = height.min(bar);
                gfx::vline(frame, x - 1, BARS_BOTTOM - joined, joined, Ink::Lit);
            }
            if !absorbed {
                before = plays.then_some(bar);
            }
            if reached == Some(step) {
                playhead(frame, STEPS_TOP, x, width);
            }
            if self.pattern.edit(step) != pattern::Edit::Drawn || beat.fixed().is_some() {
                // Edited: a dot at the column's top, flipped, so that it
                // shows over the playhead and an accented bar alike.
                gfx::pixel(frame, x + (width - 1) / 2, STEPS_TOP, Ink::Invert);
            }
            if self.editing() == Some(step) && self.framed() {
                gfx::rect(
                    frame,
                    x - 1,
                    STEPS_TOP - 1,
                    width + 2,
                    HEIGHT_I32 - STEPS_TOP + 1,
                    Ink::Lit,
                );
            }
        }
        self.render_voices(frame, &latched, layout);
    }

    /// The derived voices' steps, a row each under the first voice's, each
    /// placed by its own durations, as the settings derive them now: a
    /// step that plays three pixels high when accented, one when plain; a
    /// rest left dark.
    fn render_voices(&self, frame: &mut FrameBuffer, latched: &Settings, layout: &Layout) {
        let length = usize::from(self.pattern.length());
        let rhythm = latched.rhythm;
        let group = usize::from(latched.group.max(1));
        for (voice, row) in layout.rows[1..].iter().enumerate() {
            let low = VOICES_TOP + VOICE_ROW * i32::try_from(voice + 1).unwrap_or(1) - 1;
            for slot in 0..length {
                if row.absorbed(slot) {
                    continue;
                }
                let first = slot - slot % group;
                let count = group.min(length - first);
                let step = first + source_in(row.shift, count, slot - first);
                let source = self.pattern.beat(step);
                let beat =
                    voices::voice_beat(voice, self.pattern.drawn(step), self.pattern.edit(step));
                let plays = match row.fill {
                    Some(factor) => !source.plays(rhythm) && beat.fills(factor),
                    None => beat.plays(rhythm),
                };
                if !plays {
                    continue;
                }
                let x = row.column(slot);
                // A pixel dark before the next step, as between bars.
                let width = (row.column(slot + 1) - x - 1).max(1);
                let height = if beat.accented(rhythm) { 3 } else { 1 };
                gfx::fill_rect(frame, x, low + 1 - height, width, height, Ink::Lit);
            }
        }
    }

    /// The voices' layout for `latched`: `kept` if laid out from what
    /// they are drawn from now, the voices not laid out yet laid out there
    /// otherwise.
    fn layout<'kept>(&self, latched: &Settings, kept: &'kept mut Layout) -> &'kept Layout {
        if !kept.follow(&self.pattern, latched) {
            while usize::from(kept.laid) < VOICES {
                kept.lay_out_next();
            }
        }
        kept
    }
}

/// Four ports, each carrying what its `OUT` picks, on the first free jacks
/// (journal/D-046): another applet reads them through its input ports or
/// its assignments (journal/D-048), so none needs a jack. Their names stay
/// whatever they carry, so that a patch or a routing page finds them.
const PORTS: [Port; CV_CHANNELS] = [
    Port::cv("OUT1"),
    Port::cv("OUT2"),
    Port::cv("OUT3"),
    Port::cv("OUT4"),
];

/// `TR1` clocks the periods, `TR2` arms the first step.
const INPUTS: [InputPort; 2] = [
    InputPort::new("CLOCK", InputKind::Trigger, 0),
    InputPort::new("RESET", InputKind::Trigger, 1),
];

impl App for WeaveApp {
    /// Draws the pattern and sets the outputs.
    fn start(&mut self, _: &Blank) {
        self.pattern.draw_all(self.settings.length);
    }

    /// Its steps' ranks, which no parameter holds (journal/D-050).
    fn save_state(&self, out: &mut [u8]) -> Option<usize> {
        postcard::to_slice(&self.pattern.ranks(), out)
            .ok()
            .map(|used| used.len())
    }

    /// Takes ranks saved by [`Self::save_state`] back.
    fn load_state(&mut self, bytes: &[u8]) -> Result<(), Refused> {
        let ranks: Ranks = postcard::from_bytes(bytes).map_err(|_| Refused::OutOfRange)?;
        self.pattern.set_ranks(&ranks);
        Ok(())
    }

    fn id(&self) -> AppId {
        AppId::Weave
    }

    fn update(&mut self, input: &InputSnapshot, assigned: &mut AssignmentsMut<'_>) -> Params {
        WeaveApp::update(self, input, assigned).into()
    }

    fn render(
        &self,
        frame: &mut FrameBuffer,
        context: &TickContext,
        assigned: &Assignments<'_>,
        cache: &mut RenderCache,
    ) {
        WeaveApp::render(self, frame, context, assigned, cache.weave());
    }

    fn assign_menu(&self) -> Option<&AssignMenu> {
        Some(&self.assign_menu)
    }

    fn input_param(&self, assigned: &Assignments<'_>) -> Option<Param> {
        let setting = self.selected();
        let rate = setting.rate()?;
        let latched = self.with_inputs(assigned);
        let mut now = TextBuf::<16>::new();
        Self::write_value(setting, &latched, &mut now);
        Some(Param {
            name: setting.label(),
            now,
            zero_permille: rate.permille(rate.zero()),
            panel_permille: rate.permille(self.settings.number(setting)),
            now_permille: rate.permille(latched.number(setting)),
        })
    }

    /// Lays out a voice of the steps' screen a call, before the frame that
    /// needs them (journal/D-073).
    fn prepare(&self, assigned: &Assignments<'_>, cache: &mut RenderCache) -> bool {
        let latched = self.with_inputs(assigned);
        let kept = cache.weave();
        if kept.follow(&self.pattern, &latched) {
            return true;
        }
        kept.lay_out_next();
        false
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
        match Setting::ALL.get(index)? {
            Setting::Length => number(i32::from(settings.length)),
            Setting::Chance => number(i32::from(settings.chance_percent)),
            Setting::Density => number(i32::from(settings.rhythm.density)),
            Setting::Legato => number(i32::from(settings.rhythm.legato)),
            Setting::Gate => number(i32::from(settings.gate_percent)),
            Setting::Variation => number(i32::from(settings.shape.variation)),
            Setting::Group => number(i32::from(settings.group)),
            Setting::Grid => Some(ParamValue::Choice(
                u8::try_from(settings.shape.grid.index()).unwrap_or(0),
            )),
            Setting::Flow => number(i32::from(settings.shape.flow)),
            Setting::Accents => number(i32::from(settings.rhythm.accents)),
            Setting::Out(port) => Some(ParamValue::Choice(
                u8::try_from(settings.outs[usize::from(*port)].index()).unwrap_or(0),
            )),
            Setting::Modify => Some(ParamValue::Choice(
                u8::try_from(settings.modify.index()).unwrap_or(0),
            )),
            Setting::Factor(voice) => number(i32::from(settings.factors[usize::from(*voice) - 1])),
            Setting::Reroll | Setting::Unedit => None,
        }
    }

    fn set(&mut self, index: usize, value: ParamValue) -> Result<ParamValue, Refused> {
        let spec = PARAM_SPECS.get(index).ok_or(Refused::NoSuch)?;
        let value = spec.check(value)?;
        let settings = &mut self.settings;
        let byte = |value: i32| u8::try_from(value).unwrap_or(0);
        match (Setting::ALL[index], value) {
            (Setting::Length, ParamValue::Number(length)) => {
                settings.length = byte(length);
                // The loop shortens at once, not at the next clock.
                self.pattern.set_length(settings.length);
            }
            (Setting::Chance, ParamValue::Number(chance)) => settings.chance_percent = byte(chance),
            (Setting::Density, ParamValue::Number(density)) => {
                settings.rhythm.density = byte(density);
            }
            (Setting::Legato, ParamValue::Number(legato)) => settings.rhythm.legato = byte(legato),
            (Setting::Gate, ParamValue::Number(gate)) => settings.gate_percent = byte(gate),
            (Setting::Variation, ParamValue::Number(variation)) => {
                settings.shape.variation = byte(variation);
            }
            (Setting::Group, ParamValue::Number(group)) => settings.group = byte(group),
            (Setting::Grid, ParamValue::Choice(grid)) => {
                settings.shape.grid = Grid::from_index(usize::from(grid));
            }
            (Setting::Flow, ParamValue::Number(skew)) => {
                settings.shape.flow = i8::try_from(skew).unwrap_or(0);
            }
            (Setting::Accents, ParamValue::Number(accents)) => {
                settings.rhythm.accents = byte(accents);
            }
            (Setting::Out(port), ParamValue::Choice(signal)) => {
                settings.outs[usize::from(port)] = Signal::from_index(usize::from(signal));
            }
            (Setting::Modify, ParamValue::Choice(modify)) => {
                settings.modify = Modify::from_index(usize::from(modify));
            }
            (Setting::Factor(voice), ParamValue::Number(factor)) => {
                settings.factors[usize::from(voice) - 1] = byte(factor);
            }
            _ => {}
        }
        self.get(index).ok_or(Refused::NoSuch)
    }

    fn observables(&self) -> &'static [ParamSpec] {
        &OBSERVABLES
    }

    fn observe(&self, index: usize, _assigned: &Assignments<'_>) -> Option<ParamValue> {
        match index {
            0 => Some(ParamValue::Number(
                i32::try_from(self.pattern.position()? + 1).unwrap_or(0),
            )),
            _ => None,
        }
    }

    fn actions(&self) -> &'static [&'static str] {
        &ACTIONS
    }

    fn act(&mut self, index: usize, _assigned: &Assignments<'_>) -> Result<(), Refused> {
        match index {
            0 => self.reroll(),
            1 => self.arm(),
            2 => self.unedit(),
            _ => return Err(Refused::NoSuch),
        }
        Ok(())
    }

    fn assign_sweep(&self, index: usize) -> Option<(MilliVolts, MilliVolts)> {
        sweep(*Setting::ALL.get(index)?)
    }
}

/// Where `VARIATION` puts weights drawn evenly, on a scale of octaves
/// (the contrast is one): all on the middle at 0 %, spread over the whole
/// width at 100 %, the lightest at the left.
fn variation_marks(variation: u8) -> [i32; marks::MARKS] {
    marks::spread(i32::from(variation.min(100)) * 10)
}

/// Where a group's steps start under `FLOW`, read as time from the left:
/// evenly spaced at 0; above, spread at the left and crowded at the right,
/// the long steps first; below, crowded at the left and spread at the
/// right, the long steps last.
fn flow_marks(flow: i8) -> [i32; marks::MARKS] {
    let flow = i32::from(flow.clamp(-MAX_FLOW, MAX_FLOW));
    marks::crowd(-2 * flow * 1_000 / i32::from(MAX_FLOW))
}

impl Default for WeaveApp {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    extern crate std;

    use std::vec::Vec;

    use super::timing::Ticks;
    use super::{
        FIELDS, Layout, PAGE_ROWS, PAGES, PARAM_SPECS, Setting, Settings, WeaveApp, sweep,
    };
    use crate::acceleration::{Gain, Turn};
    use crate::apps::param::ParamValue;
    use crate::apps::{App, InputSnapshot, Refused, TickContext};
    use crate::render_cache::RenderCache;

    /// A tick's context, for a frame drawn.
    fn context() -> TickContext {
        TickContext {
            tick_count: 0,
            duration_micros: 0,
            cv_out: [0; 4],
            outputs_forced: false,
        }
    }
    use crate::fmt::TextBuf;
    use crate::framebuffer::FrameBuffer;
    use crate::modulation::slots::slot_of;
    use crate::platform::TRIGGER_CHANNELS;
    use crate::testing::Standalone;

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
        assert_eq!(Setting::ALL.len(), PARAM_SPECS.len() + 2, "two actions");
        assert_eq!(PAGES, 5);
        // Each page a whole group of settings, as the guide lists them.
        let pages: [&[Setting]; PAGES] = [
            &[
                Setting::Length,
                Setting::Group,
                Setting::Grid,
                Setting::Density,
            ],
            &[
                Setting::Flow,
                Setting::Variation,
                Setting::Legato,
                Setting::Accents,
            ],
            &[
                Setting::Modify,
                Setting::Factor(1),
                Setting::Factor(2),
                Setting::Factor(3),
            ],
            &[
                Setting::Gate,
                Setting::Chance,
                Setting::Reroll,
                Setting::Unedit,
            ],
            &[
                Setting::Out(0),
                Setting::Out(1),
                Setting::Out(2),
                Setting::Out(3),
            ],
        ];
        assert_eq!(pages.concat(), FIELDS);
        let mut app = WeaveApp::new();
        for (page, settings) in pages.iter().enumerate() {
            for &setting in *settings {
                let index = FIELDS.iter().position(|&field| field == setting).unwrap();
                app.selected = u8::try_from(index).unwrap();
                assert_eq!(app.page(), page, "{setting:?}");
                assert!(app.page_rows().contains(&index), "{setting:?}");
                assert!(app.page_rows().len() <= PAGE_ROWS, "{page}");
            }
        }
        assert_eq!(FIELDS.len(), Setting::ALL.len());
        for setting in Setting::ALL {
            assert!(FIELDS.contains(&setting), "{setting:?}");
        }
    }

    #[test]
    fn every_value_fits_its_column() {
        for setting in Setting::ALL {
            let mut value = TextBuf::<16>::new();
            WeaveApp::write_value(setting, &Settings::DEFAULT, &mut value);
            assert!(value.as_str().len() <= 9, "{setting:?}: {}", value.as_str());
        }
    }

    /// A tick of `micros`, `CLOCK` as given.
    fn tick_of(app: &mut Standalone<WeaveApp>, micros: u32, clock: bool) -> [i32; 4] {
        let mut triggers = [false; TRIGGER_CHANNELS];
        triggers[0] = clock;
        app.update(&InputSnapshot {
            triggers,
            elapsed_micros: micros,
            ..InputSnapshot::default()
        });
        app.outputs()
    }

    /// A tick of 1 ms, `CLOCK` as given.
    fn tick(app: &mut Standalone<WeaveApp>, clock: bool) -> [i32; 4] {
        tick_of(app, 1_000, clock)
    }

    #[test]
    fn a_step_raises_trig() {
        let mut app = Standalone::new(WeaveApp::new());
        let mut trigs = [0; 16];
        let mut count = 0;
        let mut was = false;
        // Sixteen clocks of 10 ms, 2 ms high: eight steps, twice round.
        for ms in 0..160 {
            let trig = tick(&mut app, ms % 10 < 2)[0] > 0;
            if trig && !was {
                trigs[count] = ms;
                count += 1;
            }
            was = trig;
        }
        assert_eq!(trigs, core::array::from_fn(|clock| clock * 10));
    }

    /// How long `TRIG1` stays high each time it rises, over `clocks`
    /// clocks of 10 ms, each `high` ms high.
    fn trig_widths(app: &mut Standalone<WeaveApp>, clocks: usize, high: usize) -> Vec<usize> {
        let mut widths: Vec<usize> = Vec::new();
        let mut was = false;
        for ms in 0..clocks * 10 {
            let up = tick(app, ms % 10 < high)[0] > 0;
            match (was, up) {
                (false, true) => widths.push(1),
                (true, true) => *widths.last_mut().unwrap() += 1,
                _ => {}
            }
            was = up;
        }
        widths
    }

    #[test]
    fn trig_stays_high_as_long_as_the_clock_does() {
        let mut app = Standalone::new(WeaveApp::new());
        let widths = trig_widths(&mut app, 8, 4);
        // A tick until the clock has once fallen, then the clock's 4 ms.
        assert_eq!(widths, [1, 4, 4, 4, 4, 4, 4, 4]);
    }

    #[test]
    fn trig_falls_before_the_next_step_whatever_the_clock() {
        // Short steps and long ones, from the same draw.
        let steps = |high| {
            let mut app = Standalone::new(WeaveApp::new());
            app.set(5, ParamValue::Number(100)).unwrap();
            app.set(7, ParamValue::Choice(6)).unwrap();
            trig_widths(&mut app, 16, high)
        };
        let (short, long) = (steps(1), steps(9));
        assert_eq!(long.len(), short.len(), "every step heard: {long:?}");
        assert!(long.iter().any(|&width| width > 1), "{long:?}");
    }

    #[test]
    fn the_title_shows_the_clocks_tempo() {
        use crate::framebuffer::FrameBuffer;
        let mut app = Standalone::new(WeaveApp::new());
        assert_eq!(app.tempo.bpm(), None, "unknown before two clocks");
        // A clock every 125 ms: 480 BPM, sixteenths at 120.
        for ms in 0..500 {
            let _ = tick(&mut app, ms % 125 < 5);
        }
        assert_eq!(app.tempo.bpm(), Some(480));
        let mut frame = FrameBuffer::new();
        app.render_title(&mut frame, &app.assigned());
        let lit = (80..128).any(|x| (0..8).any(|y| frame.pixel(x, y)));
        assert!(lit, "the tempo at the right of the title");
    }

    #[test]
    fn the_flow_marks_spread_evenly_or_crowd_where_the_short_steps_fall() {
        use super::flow_marks;
        let mean = |flow| flow_marks(flow).iter().sum::<i32>();
        assert_eq!(flow_marks(0), [0, 3, 6, 9, 12, 15, 18], "evenly");
        assert!(
            mean(100) > mean(0),
            "+: crowded to the right, the short steps last"
        );
        assert!(
            mean(-100) < mean(0),
            "−: crowded to the left, the short steps first"
        );
    }

    #[test]
    fn the_variation_marks_gather_on_the_middle_or_spread() {
        use super::variation_marks;
        assert_eq!(variation_marks(0), [9; 7], "all on the middle");
        assert_eq!(variation_marks(100), [0, 3, 6, 9, 12, 15, 18]);
        assert!(variation_marks(50)[0] > 0, "halfway: nearer the middle");
    }

    #[test]
    fn the_editor_gives_a_step_from_nothing_to_its_whole_group() {
        use super::timing::Ticks;
        let mut app = Standalone::new(WeaveApp::new());
        // GRID 1/16T: a unit of 8 ticks.
        app.set(7, ParamValue::Choice(7)).unwrap();
        let (app, assigned) = app.parts_mut();
        let assigned = assigned.as_ref();
        // From its share, a period, one unit down.
        app.turn_duration(1, Turn::fine(-1), &assigned);
        assert_eq!(app.pattern.fixed()[1], Some(Ticks(40)));
        // Down to a unit, then to nothing, where it stops.
        app.turn_duration(1, Turn::fine(-4), &assigned);
        assert_eq!(app.pattern.fixed()[1], Some(Ticks(8)), "1/16T");
        app.turn_duration(1, Turn::fine(-1), &assigned);
        assert_eq!(app.pattern.fixed()[1], Some(Ticks(0)), "nothing");
        let starts = app.starts(&assigned);
        assert_eq!(
            starts[1], starts[2],
            "the step absorbed, as a share of nothing"
        );
        app.turn_duration(1, Turn::fine(-3), &assigned);
        assert_eq!(app.pattern.fixed()[1], Some(Ticks(0)), "no further down");
        // Up to the whole group of four periods, and no further.
        app.turn_duration(1, Turn::fine(100), &assigned);
        assert_eq!(app.pattern.fixed()[1], Some(Ticks(192)));
        let lengths: [u32; 5] = core::array::from_fn(|step| app.starts(&assigned)[step]);
        assert_eq!(
            lengths,
            [0, 0, 4 << 16, 4 << 16, 4 << 16],
            "the step takes the group, the others absorbed"
        );
    }

    #[test]
    fn the_editors_click_cycles_a_step_normal_accent_silence_then_drawn() {
        let mut app = Standalone::new(WeaveApp::new());
        // At start every step plays, none accented: NORMAL.
        let (app, assigned) = app.parts_mut();
        let assigned = assigned.as_ref();
        let rhythm = app.with_inputs(&assigned).rhythm;
        let state = |app: &WeaveApp| {
            let beat = app.pattern.beat(3);
            (beat.plays(rhythm), beat.accented(rhythm))
        };
        assert_eq!(state(app), (true, false), "NORMAL");
        let drawn = app.pattern.beat(3);
        app.cycle_step(3, &assigned);
        assert_eq!(state(app), (true, true), "ACCENT, at ACCENTS 0 % too");
        let sparse = super::pattern::Rhythm {
            density: 1,
            ..rhythm
        };
        assert!(
            app.pattern.beat(3).accented(sparse),
            "an ACCENT given plays at any DENSITY above 0 %"
        );
        app.cycle_step(3, &assigned);
        assert_eq!(state(app), (false, false), "SILENCE");
        app.cycle_step(3, &assigned);
        assert_eq!(state(app), (true, false), "NORMAL, even at ACCENTS 100 %");
        let mut full = app.with_inputs(&assigned).rhythm;
        full.accents = 100;
        assert!(!app.pattern.beat(3).accented(full));
        // Back where the draw had it: the next click takes the edit off.
        app.cycle_step(3, &assigned);
        assert_eq!(app.pattern.edit(3), super::pattern::Edit::Drawn);
        assert_eq!(app.pattern.beat(3), drawn, "the draw as it was");
    }

    #[test]
    fn the_editors_frame_blinks_when_a_step_is_given_back_as_drawn() {
        use crate::framebuffer::{FrameBuffer, WIDTH_I32};
        let mut app = Standalone::new(WeaveApp::new());
        app.editing = Some(3);
        // The frame's top edge, the one thing on the row above the steps.
        let framed = |app: &Standalone<WeaveApp>| {
            let mut frame = FrameBuffer::new();
            app.render_steps(&mut frame, &app.assigned(), &mut Layout::new());
            (0..WIDTH_I32).any(|x| frame.pixel(x, super::STEPS_TOP - 1))
        };
        let wait = |app: &mut Standalone<WeaveApp>, micros| {
            app.update(&InputSnapshot {
                elapsed_micros: micros,
                ..InputSnapshot::default()
            });
        };
        let click = |app: &mut Standalone<WeaveApp>| {
            let (app, assigned) = app.parts_mut();
            app.cycle_step(3, &assigned.as_ref());
        };
        for edit in ["ACCENT", "SILENCE", "NORMAL"] {
            click(&mut app);
            assert!(framed(&app), "{edit}: no blink");
        }
        // Back as drawn: off, on, three times over 600 ms, then on.
        click(&mut app);
        let mut seen = Vec::new();
        for _ in 0..7 {
            seen.push(framed(&app));
            wait(&mut app, 100_000);
        }
        assert_eq!(seen, [false, true, false, true, false, true, true]);
    }

    #[test]
    fn a_loop_of_steps_given_nothing_stays_silent() {
        use super::timing::Ticks;
        for modify in 0..5 {
            let mut app = Standalone::new(WeaveApp::new());
            app.set(MODIFY, ParamValue::Choice(modify)).unwrap();
            for step in 0..8 {
                app.pattern.set_fixed(step, Some(Ticks(0)));
            }
            for ms in 0..400 {
                let trig = tick(&mut app, ms % 10 < 2)[0];
                assert_eq!(trig, 0, "MODIFY {modify}, at {ms} ms");
            }
        }
    }

    #[test]
    fn on_the_finest_grid_a_step_goes_down_to_nothing_by_its_unit() {
        use super::timing::Ticks;
        let mut app = Standalone::new(WeaveApp::new());
        app.set(7, ParamValue::Choice(11)).unwrap();
        let (app, assigned) = app.parts_mut();
        let assigned = assigned.as_ref();
        app.turn_duration(0, Turn::fine(-100), &assigned);
        assert_eq!(app.pattern.fixed()[0], Some(Ticks(0)), "nothing");
        app.turn_duration(0, Turn::fine(1), &assigned);
        assert_eq!(app.pattern.fixed()[0], Some(Ticks(2)), "a 1/64T");
        app.turn_duration(0, Turn::fine(1), &assigned);
        assert_eq!(app.pattern.fixed()[0], Some(Ticks(4)), "two");
        app.turn_duration(0, Turn::fine(-1), &assigned);
        assert_eq!(app.pattern.fixed()[0], Some(Ticks(2)), "and back");
    }

    #[test]
    fn a_fast_turn_moves_a_duration_by_several_units() {
        // A whole group of 32 periods on 1/64T is 768 units: a detent
        // each would take 768 detents (journal/D-059).
        use super::timing::Ticks;
        let mut app = Standalone::new(WeaveApp::new());
        app.set(6, ParamValue::Number(32)).unwrap();
        app.set(0, ParamValue::Number(32)).unwrap();
        app.set(7, ParamValue::Choice(11)).unwrap();
        let (app, assigned) = app.parts_mut();
        let assigned = assigned.as_ref();
        app.turn_duration(0, Turn::fine(-1_000), &assigned);
        assert_eq!(app.pattern.fixed()[0], Some(Ticks(0)));
        app.turn_duration(0, Turn::new(1, Gain::new(8)), &assigned);
        assert_eq!(app.pattern.fixed()[0], Some(Ticks(16)), "eight units");
        app.turn_duration(0, Turn::fine(-1), &assigned);
        assert_eq!(
            app.pattern.fixed()[0],
            Some(Ticks(14)),
            "a slow detent, one"
        );
    }

    #[test]
    fn the_editor_writes_a_duration_in_units_of_its_grid() {
        use super::timing::{Grid, Ticks};
        let written = |grid, ticks, shared| {
            let text = WeaveApp::written_duration(grid, Ticks(ticks), shared);
            std::string::String::from(text.as_str())
        };
        assert_eq!(written(Grid::Quarter, 48, false), "1/4");
        assert_eq!(written(Grid::SixteenthTriplet, 24, true), "~3/16T");
        // The longest, a whole group of 32 periods on the finest grid,
        // within the title (a const assertion keeps it clear of the step).
        assert_eq!(written(Grid::SixtyFourthTriplet, 1_536, true), "~768/64T");
    }

    #[test]
    fn a_rest_pulses_neither_trig_nor_gate() {
        let mut app = Standalone::new(WeaveApp::new());
        app.set(2, ParamValue::Number(0)).unwrap();
        app.set(ACCENTS, ParamValue::Number(100)).unwrap();
        let mut seen = [false; 4];
        for ms in 0..80 {
            let levels = tick(&mut app, ms % 10 < 2);
            for (seen, level) in seen.iter_mut().zip(levels) {
                *seen |= level > 0;
            }
        }
        let [trig, gate, accent, second] = seen;
        assert!(!gate, "DENSITY 0 %: no step plays");
        assert!(!trig, "and none pulses TRIG");
        assert!(!second, "nor the second voice's");
        assert!(!accent, "nor gives an accent, even at ACCENTS 100 %");
        assert_eq!(
            app.pattern.position(),
            Some(7),
            "every step reached all the same"
        );
    }

    /// `ACCENTS`'s parameter.
    const ACCENTS: usize = 9;

    /// `LEGATO`'s parameter.
    const LEGATO: usize = 3;

    /// `GATE1`'s level each ms over `clocks` clocks of 10 ms, 2 ms high.
    fn gates(app: &mut Standalone<WeaveApp>, clocks: usize) -> Vec<bool> {
        (0..clocks * 10)
            .map(|ms| tick(app, ms % 10 < 2)[1] > 0)
            .collect()
    }

    /// Nothing ties at `LEGATO` 0: a gate rises with every trigger of its
    /// voice, one that lasts to the next step's a tick low first, even when
    /// that tick is all that was left of the step.
    #[test]
    fn a_gate_rises_on_every_step_however_long_the_one_before() {
        for voice in 0..4 {
            for (period, percent, variation, grid) in [
                (125, 50, 0, super::Grid::Quarter),
                (125, 99, 60, super::Grid::Sixteenth),
                (50, 99, 0, super::Grid::Quarter),
                (10, 95, 0, super::Grid::Quarter),
            ] {
                let mut app = Standalone::new(WeaveApp::new());
                for (name, value) in [("LEGATO", 0), ("GATE", percent), ("VARIATION", variation)] {
                    let index = PARAM_SPECS.iter().position(|spec| spec.name == name);
                    app.set(index.unwrap(), ParamValue::Number(value)).unwrap();
                }
                app.settings.shape.grid = grid;
                let [trigger, gate] = [super::Signal::Trig(voice), super::Signal::Gate(voice)];
                app.settings.outs = [trigger, gate, trigger, gate];
                let mut was = [0; 4];
                let mut rises = [0; 4];
                // The rate known from the second clock on.
                for ms in 0..period * 64 {
                    let outputs = tick(&mut app, ms % period < 2);
                    for (lane, rises) in rises.iter_mut().enumerate() {
                        *rises += u32::from(ms >= 2 * period && outputs[lane] > was[lane]);
                    }
                    was = outputs;
                }
                let case = (voice, period, percent, variation, grid);
                assert!(rises[0] > 20, "{case:?}: {rises:?}");
                assert_eq!(rises[1], rises[0], "{case:?}");
            }
        }
    }

    /// Held to a step that no longer ties, it is a tick low, then opens, even
    /// for the shortest gate, which lasts that tick.
    #[test]
    fn the_shortest_gate_opens_after_a_held_one() {
        let mut app = Standalone::new(WeaveApp::new());
        app.set(LEGATO, ParamValue::Number(100)).unwrap();
        for ms in 0..250 {
            tick(&mut app, ms % 50 < 2);
        }
        let shortest = PARAM_SPECS.iter().position(|spec| spec.name == "GATE");
        app.set(shortest.unwrap(), ParamValue::Number(1)).unwrap();
        app.set(LEGATO, ParamValue::Number(0)).unwrap();
        let open: [bool; 4] = core::array::from_fn(|ms| tick(&mut app, ms < 2)[1] > 0);
        assert_eq!(open, [false, true, false, false]);
    }

    #[test]
    fn at_legato_100_the_gate_stays_open_across_the_steps() {
        let mut app = Standalone::new(WeaveApp::new());
        app.set(LEGATO, ParamValue::Number(100)).unwrap();
        // Two clocks to learn the rate, then the loop twice round.
        let levels = gates(&mut app, 18);
        let open = levels[20..].iter().filter(|&&open| open).count();
        assert_eq!(open, levels.len() - 20, "every step tied to the one before");
    }

    #[test]
    fn accent_is_high_on_an_accented_step_and_held_over_a_rest() {
        use crate::apps::common::steps::HIGH_MV;
        let mut app = Standalone::new(WeaveApp::new());
        app.set(ACCENTS, ParamValue::Number(100)).unwrap();
        app.pattern.set_edit(1, super::pattern::Edit::Silence);
        // Step 0 from 0 ms, the rest from 10 ms, step 2 from 20 ms.
        for ms in 0..20 {
            let [trig, _, accent, _] = tick(&mut app, ms % 10 < 2);
            assert_eq!(accent, HIGH_MV, "at {ms} ms");
            if ms >= 10 {
                assert_eq!(trig, 0, "the rest pulses nothing, at {ms} ms");
            }
        }
        app.set(ACCENTS, ParamValue::Number(0)).unwrap();
        let [trig, _, accent, _] = tick(&mut app, true);
        assert!(trig > 0);
        assert_eq!(accent, 0, "step 2 plays without an accent");
    }

    #[test]
    fn beats_saved_before_the_accents_are_refused() {
        let mut bytes = [0; 256];
        let used = Standalone::new(WeaveApp::new())
            .save_state(&mut bytes)
            .unwrap();
        // That state ended before the accent ranks and the edits, of which
        // there are none here: a byte.
        let before = used - super::MAX_STEPS - 1;
        let mut app = Standalone::new(WeaveApp::new());
        app.reroll();
        let ranks = app.pattern.ranks();
        assert_eq!(app.load_state(&bytes[..before]), Err(Refused::OutOfRange));
        assert_eq!(app.pattern.ranks(), ranks, "the beats drawn stay");
        assert_eq!(app.load_state(&bytes[..used]), Ok(()));
        assert_ne!(app.pattern.ranks(), ranks);
    }

    #[test]
    fn accent_moves_only_with_trig_even_when_the_steps_are_redrawn() {
        use crate::apps::common::steps::HIGH_MV;
        let mut app = Standalone::new(WeaveApp::new());
        // One step, redrawn at every clock, playing one time in two or so.
        app.set(0, ParamValue::Number(1)).unwrap();
        app.set(1, ParamValue::Number(100)).unwrap();
        app.set(2, ParamValue::Number(50)).unwrap();
        app.set(ACCENTS, ParamValue::Number(50)).unwrap();
        let mut before = 0;
        let mut moves = 0;
        for ms in 0..2_000 {
            let [trig, _, accent, _] = tick(&mut app, ms % 10 < 2);
            assert!(accent == 0 || accent == HIGH_MV, "{accent} mV at {ms} ms");
            if accent != before {
                assert!(trig > 0, "ACCENT moved without TRIG at {ms} ms");
                moves += 1;
            }
            before = accent;
        }
        assert!(moves > 10, "the accent follows the notes: {moves}");
    }

    #[test]
    fn a_bar_stands_tall_when_accented_low_when_plain_whatever_its_weight() {
        use super::pattern::{Edit, RANK_DRAWN_MAX};
        use crate::framebuffer::{FrameBuffer, HEIGHT_I32};
        let mut app = Standalone::new(WeaveApp::new());
        let mut ranks = app.pattern.ranks();
        // `ACCENTS` at 0 %: the first step accented in the editor alone.
        ranks.edits.set(0, Edit::Accent);
        // The plain steps at both ends of the weights.
        ranks.weights[1] = 0;
        ranks.weights[2] = RANK_DRAWN_MAX;
        app.pattern.set_ranks(&ranks);
        let mut frame = FrameBuffer::new();
        app.render_steps(&mut frame, &app.assigned(), &mut Layout::new());
        // Eight steps of fifteen columns from x = 1; above a plain bar, below
        // an accented one.
        let column = |step: i32| 4 + 15 * step;
        let lit = |step, y| frame.pixel(column(step), y);
        let above_plain = super::BARS_BOTTOM - super::PLAIN_BAR - 1;
        assert!(lit(0, above_plain), "accented: tall");
        assert!(!lit(1, above_plain) && !lit(2, above_plain), "plain: low");
        let low = super::VOICES_TOP - 2;
        assert!(lit(1, low) && lit(2, low), "but drawn");
        let top = |step| (super::STEPS_TOP..HEIGHT_I32).find(|&y| lit(step, y));
        assert_eq!(top(1), top(2), "the weight does not show");
    }

    #[test]
    fn a_rest_is_a_dotted_line_at_the_bars_foot() {
        use super::{BARS_BOTTOM, PLAIN_BAR};
        use crate::framebuffer::FrameBuffer;
        let mut app = Standalone::new(WeaveApp::new());
        app.set(2, ParamValue::Number(0)).unwrap();
        let mut frame = FrameBuffer::new();
        app.render_steps(&mut frame, &app.assigned(), &mut Layout::new());
        // Inside the second step's columns, clear of the group lines.
        let lit = |y| (17..29).filter(|&x| frame.pixel(x, y)).count();
        assert!(lit(BARS_BOTTOM - 1) >= 5, "dotted at the foot");
        assert_eq!(lit(BARS_BOTTOM - PLAIN_BAR), 0, "not halfway up");
    }

    #[test]
    fn a_derived_step_is_three_pixels_high_when_accented_one_when_plain() {
        use super::{VOICE_ROW, VOICES_TOP};
        use crate::framebuffer::FrameBuffer;
        let heights = |accents: i32| {
            let mut app = Standalone::new(WeaveApp::new());
            app.set(ACCENTS, ParamValue::Number(accents)).unwrap();
            let mut frame = FrameBuffer::new();
            app.render_steps(&mut frame, &app.assigned(), &mut Layout::new());
            core::array::from_fn::<usize, 3, _>(|voice| {
                let voice = i32::try_from(voice).unwrap();
                let rows = VOICES_TOP + VOICE_ROW * voice..VOICES_TOP + VOICE_ROW * (voice + 1);
                rows.filter(|&y| frame.pixel(5, y)).count()
            })
        };
        assert_eq!(heights(0), [1; 3], "plain");
        assert_eq!(heights(100), [3; 3], "accented");
    }

    #[test]
    fn the_derived_voices_lie_under_the_first_by_their_own_durations() {
        use super::{VOICE_ROW, VOICES_TOP};
        use crate::framebuffer::{FrameBuffer, WIDTH_I32};
        let mut app = Standalone::new(WeaveApp::new());
        // The low pixel of each row's bars, the first voice's then the
        // others'.
        let rows = [VOICES_TOP - 2]
            .into_iter()
            .chain((1..4).map(|voice| VOICES_TOP + VOICE_ROW * voice - 1));
        let starts = |app: &Standalone<WeaveApp>, y: i32| {
            let mut frame = FrameBuffer::new();
            app.render_steps(&mut frame, &app.assigned(), &mut Layout::new());
            (1..WIDTH_I32)
                .filter(|&x| frame.pixel(x, y) && !frame.pixel(x - 1, y))
                .collect::<Vec<_>>()
        };
        // Every step plays, even: each voice's steps under the first's.
        let first = starts(&app, VOICES_TOP - 2);
        assert_eq!(first.len(), 8, "{first:?}");
        for y in rows {
            assert_eq!(starts(&app, y), first, "row {y}");
        }
        // Every row ends where the loop does.
        let mut frame = FrameBuffer::new();
        app.render_steps(&mut frame, &app.assigned(), &mut Layout::new());
        let end = |y| (0..WIDTH_I32).rev().find(|&x| frame.pixel(x, y));
        for voice in 1..4 {
            let y = VOICES_TOP + VOICE_ROW * voice - 1;
            assert_eq!(end(y), end(VOICES_TOP - 2), "row {y}");
        }
        // Wide durations for the first voice, even ones for the second:
        // starts of its own, the groups' in common.
        app.set(5, ParamValue::Number(100)).unwrap();
        app.set(7, ParamValue::Choice(6)).unwrap();
        app.set(MODIFY, ParamValue::Choice(3)).unwrap();
        app.set(MODIFY + 1, ParamValue::Number(0)).unwrap();
        let first = starts(&app, VOICES_TOP - 2);
        let second = starts(&app, VOICES_TOP + VOICE_ROW - 1);
        assert_eq!(second.len(), 8, "{second:?}");
        assert!(
            second.iter().any(|x| !first.contains(x)),
            "{first:?} {second:?}"
        );
        // The second group's start, right of the dotted line between groups.
        let mut frame = FrameBuffer::new();
        app.render_steps(&mut frame, &app.assigned(), &mut Layout::new());
        let separator = (1..WIDTH_I32)
            .find(|&x| frame.pixel(x, super::STEPS_TOP + super::PLAYHEAD_ROWS))
            .unwrap();
        assert_eq!((second[0], second[4]), (1, separator + 1));
    }

    #[test]
    fn the_line_between_groups_keeps_the_bars_apart() {
        use super::{BARS_BOTTOM, PLAIN_BAR};
        use crate::framebuffer::{FrameBuffer, WIDTH_I32};
        // Sixteen steps alike in groups of four: sixteen bars apart on
        // every row they fill, whichever gap marks a group.
        let mut app = Standalone::new(WeaveApp::new());
        app.set(0, ParamValue::Number(16)).unwrap();
        app.set(6, ParamValue::Number(4)).unwrap();
        let mut frame = FrameBuffer::new();
        app.render_steps(&mut frame, &app.assigned(), &mut Layout::new());
        let runs = |y| {
            (1..WIDTH_I32)
                .filter(|&x| frame.pixel(x, y) && !frame.pixel(x - 1, y))
                .count()
        };
        for y in BARS_BOTTOM - PLAIN_BAR..BARS_BOTTOM {
            assert_eq!(runs(y), 16, "row {y}: the bars apart");
        }
        // Above them, the line marks the three gaps between groups.
        let top = super::STEPS_TOP + super::PLAYHEAD_ROWS;
        for y in top..BARS_BOTTOM - PLAIN_BAR {
            assert_eq!(runs(y), 3, "row {y}: a mark per gap between groups");
        }
    }

    #[test]
    fn unedit_gives_every_step_back_as_drawn() {
        use super::ACTIONS;
        use super::pattern::{Edit, MAX_STEPS};
        use super::timing::Ticks;
        let mut app = Standalone::new(WeaveApp::new());
        let drawn: [_; 8] = core::array::from_fn(|step| app.pattern.drawn(step));
        app.pattern.set_fixed(1, Some(Ticks(96)));
        app.pattern.set_fixed(5, Some(Ticks(0)));
        app.pattern.set_edit(2, Edit::Silence);
        app.pattern.set_edit(6, Edit::Accent);
        assert_eq!(ACTIONS[2], "UNEDIT");
        app.act(2).unwrap();
        assert_eq!(
            app.pattern.fixed(),
            [None; MAX_STEPS],
            "every duration shared"
        );
        for (step, &drawn) in drawn.iter().enumerate() {
            assert_eq!(app.pattern.edit(step), Edit::Drawn, "step {step}");
            assert_eq!(app.pattern.drawn(step), drawn, "the draw kept");
        }
        // Its row says so for a moment, and only its row.
        assert_eq!(app.value_text(Setting::Unedit).as_str(), "DONE");
        assert_eq!(app.value_text(Setting::Reroll).as_str(), "PRESS");
    }

    #[test]
    fn an_edited_step_shows_a_dot_at_the_top() {
        use super::pattern::Edit;
        use super::timing::Ticks;
        use crate::framebuffer::{FrameBuffer, WIDTH_I32};
        let drawn = |app: &Standalone<WeaveApp>| {
            let mut frame = FrameBuffer::new();
            app.render_steps(&mut frame, &app.assigned(), &mut Layout::new());
            frame
        };
        let mut app = Standalone::new(WeaveApp::new());
        let plain = drawn(&app);
        // A duration of its own on step 2 and a play edit on step 5, each
        // as drawn: a pixel flipped at the top of each column, nothing
        // else in the first voice's rows.
        app.pattern.set_fixed(1, Some(Ticks(48)));
        app.pattern.set_edit(4, Edit::Normal);
        let edited = drawn(&app);
        let changed: Vec<_> = (super::STEPS_TOP..super::BARS_BOTTOM)
            .flat_map(|y| (0..WIDTH_I32).map(move |x| (x, y)))
            .filter(|&(x, y)| plain.pixel(x, y) != edited.pixel(x, y))
            .collect();
        let row = super::STEPS_TOP;
        assert_eq!(changed.len(), 2, "{changed:?}");
        assert!(changed.iter().all(|&(_, y)| y == row), "{changed:?}");
        // Over an accented bar, which reaches the top, flipped: a notch.
        app.set(ACCENTS, ParamValue::Number(100)).unwrap();
        let accented = drawn(&app);
        let (x, _) = changed[0];
        assert!(!accented.pixel(x, row), "the notch");
        assert!(accented.pixel(x - 1, row) && accented.pixel(x + 1, row));
    }

    #[test]
    fn a_group_given_nothing_draws_no_bar() {
        use super::timing::Ticks;
        use super::{BARS_BOTTOM, PLAIN_BAR};
        use crate::framebuffer::{FrameBuffer, WIDTH_I32};
        // Eight steps in groups of four, the first group's steps each
        // given nothing: it is silent, so its columns hold no bar, its
        // last step's no more than the others'.
        let mut app = Standalone::new(WeaveApp::new());
        for step in 0..4 {
            app.pattern.set_fixed(step, Some(Ticks(0)));
        }
        let mut frame = FrameBuffer::new();
        app.render_steps(&mut frame, &app.assigned(), &mut Layout::new());
        let lit = |y| (0..WIDTH_I32).filter(|&x| frame.pixel(x, y)).count();
        let top = BARS_BOTTOM - PLAIN_BAR;
        let first = (0..WIDTH_I32 / 2).filter(|&x| frame.pixel(x, top)).count();
        assert_eq!(first, 0, "no bar in the silent group: {}", lit(top));
        assert!(lit(top) > 0, "the second group's bars");
    }

    #[test]
    fn the_ports_carry_the_voices_and_nothing_else() {
        use super::{SIGNAL_NAMES, Signal};
        assert_eq!(SIGNAL_NAMES.len(), 12);
        assert!(!SIGNAL_NAMES.contains(&"LOOP"));
        assert_eq!(
            Settings::DEFAULT.outs,
            [
                Signal::Trig(0),
                Signal::Gate(0),
                Signal::Accent(0),
                Signal::Trig(1)
            ]
        );
    }

    #[test]
    fn each_out_carries_its_pick() {
        use super::{SIGNAL_NAMES, Signal};
        for (index, name) in SIGNAL_NAMES.iter().enumerate() {
            assert_eq!(Signal::from_index(index).index(), index, "{name}");
        }
        let mut picked = Standalone::new(WeaveApp::new());
        // OUT1 the second voice's triggers, OUT2 the first's, OUT3 the
        // gate, OUT4 the accent.
        for (port, signal) in [(10, Signal::Trig(1)), (11, Signal::Trig(0))]
            .into_iter()
            .chain([(12, Signal::Gate(0)), (13, Signal::Accent(0))])
        {
            let choice = u8::try_from(signal.index()).unwrap();
            picked.set(port, ParamValue::Choice(choice)).unwrap();
        }
        picked.set(ACCENTS, ParamValue::Number(50)).unwrap();
        let mut plain = Standalone::new(WeaveApp::new());
        plain.set(ACCENTS, ParamValue::Number(50)).unwrap();
        for ms in 0..400 {
            let [trig, gate, accent, second] = tick(&mut plain, ms % 10 < 2);
            let levels = tick(&mut picked, ms % 10 < 2);
            assert_eq!(levels, [second, trig, gate, accent], "at {ms} ms");
        }
    }

    /// `MODIFY`'s parameter, then `FACTOR 2` to `FACTOR 4`.
    const MODIFY: usize = 14;

    /// The steps' screen as `app` draws it, and as it draws it with its
    /// layout forgotten: what the cache must not change.
    /// Its steps drawn with the layout `kept` holds, then laid out anew.
    fn steps_with_and_without_the_layout(
        app: &Standalone<WeaveApp>,
        kept: &mut Layout,
    ) -> (FrameBuffer, FrameBuffer) {
        let mut cached = FrameBuffer::new();
        app.render_steps(&mut cached, &app.assigned(), kept);
        let mut drawn = FrameBuffer::new();
        app.render_steps(&mut drawn, &app.assigned(), &mut Layout::new());
        (cached, drawn)
    }

    #[test]
    fn the_steps_layout_follows_every_change_it_is_drawn_from() {
        let mut app = Standalone::new(WeaveApp::new());
        let mut kept = Layout::new();
        let mut same = |app: &Standalone<WeaveApp>, what: &str| {
            let (cached, drawn) = steps_with_and_without_the_layout(app, &mut kept);
            assert!(cached == drawn, "after {what}");
        };
        same(&app, "the start");
        // Settings the durations and the voices are drawn from.
        for (index, value, what) in [
            (5, ParamValue::Number(100), "VARIATION"),
            (7, ParamValue::Choice(11), "GRID"),
            (8, ParamValue::Number(60), "FLOW"),
            (6, ParamValue::Number(3), "GROUP"),
            (0, ParamValue::Number(13), "LENGTH"),
            (MODIFY, ParamValue::Choice(3), "MODIFY"),
            (MODIFY + 2, ParamValue::Number(9), "FACTOR 3"),
            (8, ParamValue::Number(-70), "FLOW below"),
            (MODIFY, ParamValue::Choice(0), "SHIFT"),
            (MODIFY + 1, ParamValue::Number(5), "FACTOR 2"),
        ] {
            app.set(index, value).unwrap();
            same(&app, what);
        }
        // Steps redrawn as they are reached, a step's own duration, a
        // weight, the whole loop drawn anew.
        app.set(1, ParamValue::Number(100)).unwrap();
        for ms in 0..120 {
            tick(&mut app, ms % 10 < 2);
            if ms % 10 == 5 {
                same(&app, "a step reached");
            }
        }
        app.pattern.set_fixed(2, Some(Ticks(96)));
        same(&app, "a duration of its own");
        app.pattern.set_weight(4, 3);
        same(&app, "a weight");
        app.reroll();
        same(&app, "REROLL");
    }

    #[test]
    fn a_frame_drawn_again_plans_nothing() {
        // Drawn twice unchanged, the second frame takes its layout as
        // the first left it.
        let mut app = Standalone::new(WeaveApp::new());
        app.set(5, ParamValue::Number(100)).unwrap();
        let mut cache = RenderCache::Empty;
        let mut frame = FrameBuffer::new();
        app.render_with_cache(&mut frame, &context(), &mut cache);
        let kept = cache.weave().clone();
        assert!(kept.drawn.is_some());
        app.render_with_cache(&mut frame, &context(), &mut cache);
        assert_eq!(*cache.weave(), kept);
    }

    #[test]
    fn preparing_lays_the_voices_out_one_a_call() {
        let mut app = Standalone::new(WeaveApp::new());
        app.set(5, ParamValue::Number(100)).unwrap();
        app.set(MODIFY, ParamValue::Choice(3)).unwrap();
        let mut cache = RenderCache::Empty;
        for voice in 0..super::VOICES {
            assert!(!app.prepare(&mut cache), "voice {voice} laid out");
        }
        assert!(app.prepare(&mut cache), "every voice laid out");
        let mut prepared = FrameBuffer::new();
        app.render_with_cache(&mut prepared, &context(), &mut cache);
        let mut alone = FrameBuffer::new();
        app.render(&mut alone, &context());
        assert!(prepared == alone, "as laid out at once");
    }

    #[test]
    fn a_frame_drawn_half_prepared_lays_the_rest_out() {
        let mut app = Standalone::new(WeaveApp::new());
        app.set(5, ParamValue::Number(100)).unwrap();
        let mut cache = RenderCache::Empty;
        assert!(!app.prepare(&mut cache));
        assert!(!app.prepare(&mut cache));
        let mut drawn = FrameBuffer::new();
        app.render_with_cache(&mut drawn, &context(), &mut cache);
        let mut alone = FrameBuffer::new();
        app.render(&mut alone, &context());
        assert!(drawn == alone, "the voices left laid out by the frame");
        assert!(app.prepare(&mut cache), "and kept");
        // A change starts it over.
        app.set(5, ParamValue::Number(40)).unwrap();
        assert!(!app.prepare(&mut cache));
    }

    #[test]
    fn its_layout_is_kept_in_the_render_cache_not_in_its_state() {
        // A frame's layout, 168 bytes, made WEAVE the largest applet,
        // every instance as large (journal/D-038, D-071).
        let (weave, entropic) = (
            core::mem::size_of::<WeaveApp>(),
            core::mem::size_of::<crate::apps::entropic::EntropicApp>(),
        );
        assert!(weave < entropic, "{weave} against {entropic}");
    }

    #[test]
    fn two_weaves_drawn_through_one_render_cache_each_draw_their_own_steps() {
        // The cache is the screen's in front, whichever instance it shows:
        // a layout is reused only for what it was laid out from.
        let first = Standalone::new(WeaveApp::new());
        let mut second = Standalone::new(WeaveApp::new());
        second.set(5, ParamValue::Number(100)).unwrap();
        second.set(6, ParamValue::Number(3)).unwrap();
        let mut cache = RenderCache::Empty;
        let mut frame = FrameBuffer::new();
        for app in [&first, &second, &first] {
            app.render_with_cache(&mut frame, &context(), &mut cache);
            let mut alone = FrameBuffer::new();
            app.render(&mut alone, &context());
            assert!(frame == alone, "each its own steps");
        }
    }

    #[test]
    fn it_takes_the_render_cache_over_from_another_user() {
        let app = Standalone::new(WeaveApp::new());
        let mut cache = RenderCache::Empty;
        cache.screensaver();
        app.render_with_cache(&mut FrameBuffer::new(), &context(), &mut cache);
        assert!(matches!(cache, RenderCache::Weave(_)));
    }

    #[test]
    fn a_derived_voice_keeps_no_plan_of_its_own() {
        // Its slots' lengths are rebuilt as each starts: what it keeps is
        // small beside the 68 bytes of a plan.
        assert!(
            core::mem::size_of::<super::Voice>() <= 32,
            "{}",
            core::mem::size_of::<super::Voice>()
        );
    }

    #[test]
    fn a_derived_voice_is_rebuilt_from_its_group_as_it_began() {
        let mut app = Standalone::new(WeaveApp::new());
        // One group of eight steps, wide durations by weight on a free
        // grid, the second voice's inverted from the weights, every step
        // redrawn as it is reached.
        app.set(6, ParamValue::Number(8)).unwrap();
        app.set(5, ParamValue::Number(100)).unwrap();
        app.set(7, ParamValue::Choice(11)).unwrap();
        app.set(MODIFY, ParamValue::Choice(2)).unwrap();
        app.set(MODIFY + 1, ParamValue::Number(15)).unwrap();
        app.set(1, ParamValue::Number(100)).unwrap();
        tick(&mut app, true);
        tick(&mut app, false);
        let began = app.derived(0).unwrap();
        let weights = app.pattern.weights();
        // Six clocks into the group: six steps redrawn.
        for ms in 2..60 {
            tick(&mut app, ms % 10 < 2);
        }
        assert_ne!(app.pattern.weights(), weights);
        assert_eq!(app.derived(0).unwrap(), began);
    }

    /// The clocks of `clocks` periods of 10 ms each port pulsed on, `OUT1`
    /// carrying the first voice's triggers and `OUT2` the second's.
    fn triggers(app: &mut Standalone<WeaveApp>, clocks: usize) -> [Vec<usize>; 2] {
        use super::Signal;
        for (port, voice) in [(10, 0), (11, 1)] {
            let choice = u8::try_from(Signal::Trig(voice).index()).unwrap();
            app.set(port, ParamValue::Choice(choice)).unwrap();
        }
        let mut pulsed = [Vec::new(), Vec::new()];
        let mut was = [false; 2];
        for ms in 0..clocks * 10 {
            let levels = tick(app, ms % 10 < 2);
            for (voice, list) in pulsed.iter_mut().enumerate() {
                let high = levels[voice] > 0;
                if high && !was[voice] {
                    list.push(ms);
                }
                was[voice] = high;
            }
        }
        pulsed
    }

    #[test]
    fn a_derived_voice_starts_within_the_first_voices_steps() {
        let mut app = Standalone::new(WeaveApp::new());
        // Wide durations on a fine grid for the first voice, even ones for
        // the second.
        app.set(5, ParamValue::Number(100)).unwrap();
        app.set(7, ParamValue::Choice(6)).unwrap();
        app.set(MODIFY, ParamValue::Choice(3)).unwrap();
        app.set(MODIFY + 1, ParamValue::Number(0)).unwrap();
        let [first, second] = triggers(&mut app, 32);
        assert!(!first.is_empty() && !second.is_empty());
        assert!(
            second.iter().any(|ms| !first.contains(ms)),
            "a start of its own: {first:?} {second:?}"
        );
        // Every group of four clocks realigns them.
        for group in (40..320).step_by(40) {
            assert_eq!(
                first.contains(&group),
                second.contains(&group),
                "at {group} ms"
            );
        }
    }

    #[test]
    fn fill_at_0_plays_in_every_rest_of_the_first_voice() {
        let mut app = Standalone::new(WeaveApp::new());
        app.set(2, ParamValue::Number(50)).unwrap();
        app.set(MODIFY, ParamValue::Choice(4)).unwrap();
        app.set(MODIFY + 1, ParamValue::Number(0)).unwrap();
        let [first, second] = triggers(&mut app, 16);
        assert!(!first.is_empty() && !second.is_empty());
        assert!(
            first.iter().all(|ms| !second.contains(ms)),
            "never together"
        );
        let mut all: Vec<usize> = first.iter().chain(&second).copied().collect();
        all.sort_unstable();
        assert_eq!(all, (0..16).map(|clock| clock * 10).collect::<Vec<_>>());
    }

    #[test]
    fn a_step_silenced_in_the_first_voice_still_plays_in_the_others_at_full_density() {
        let run = |silenced: bool| {
            let mut app = Standalone::new(WeaveApp::new());
            app.set(MODIFY + 1, ParamValue::Number(0)).unwrap();
            if silenced {
                app.pattern.set_edit(1, super::pattern::Edit::Silence);
            }
            triggers(&mut app, 8)
        };
        let ([first, second], [edited, beside]) = (run(false), run(true));
        assert!(first.contains(&10) && !edited.contains(&10));
        assert_eq!(beside, second, "the second voice as it was");
    }

    #[test]
    fn an_edit_of_the_first_voice_sways_the_others() {
        // Every step of a loop of 32 made to play, or silenced, in the
        // first voice: the second plays more, or fewer, but still not all,
        // or still some.
        let plays = |play: Option<bool>| {
            let mut app = Standalone::new(WeaveApp::new());
            app.set(0, ParamValue::Number(32)).unwrap();
            app.set(2, ParamValue::Number(50)).unwrap();
            app.set(MODIFY + 1, ParamValue::Number(0)).unwrap();
            if let Some(play) = play {
                for step in 0..32 {
                    let edit = if play {
                        super::pattern::Edit::Normal
                    } else {
                        super::pattern::Edit::Silence
                    };
                    app.pattern.set_edit(step, edit);
                }
            }
            triggers(&mut app, 32)[1].len()
        };
        let counts = [plays(Some(false)), plays(None), plays(Some(true))];
        assert!(0 < counts[0] && counts[0] < counts[1], "{counts:?}");
        assert!(counts[1] < counts[2] && counts[2] < 32, "{counts:?}");
    }

    #[test]
    fn fill_leans_into_the_steps_the_editor_silenced() {
        // DENSITY 0 %: the first voice rests everywhere, drawn or silenced.
        let fills = |silenced: bool| {
            let mut app = Standalone::new(WeaveApp::new());
            app.set(0, ParamValue::Number(32)).unwrap();
            app.set(2, ParamValue::Number(0)).unwrap();
            app.set(MODIFY, ParamValue::Choice(4)).unwrap();
            app.set(MODIFY + 1, ParamValue::Number(8)).unwrap();
            if silenced {
                for step in 0..32 {
                    app.pattern.set_edit(step, super::pattern::Edit::Silence);
                }
            }
            triggers(&mut app, 32)[1].len()
        };
        assert!(fills(true) > fills(false));
    }

    #[test]
    fn fill_plays_in_a_step_the_editor_silenced() {
        let mut app = Standalone::new(WeaveApp::new());
        app.set(MODIFY, ParamValue::Choice(4)).unwrap();
        app.set(MODIFY + 1, ParamValue::Number(0)).unwrap();
        app.pattern.set_edit(3, super::pattern::Edit::Silence);
        // DENSITY 100 %: the only rest of the first voice.
        assert_eq!(triggers(&mut app, 16)[1], [30, 110]);
    }

    #[test]
    fn fill_takes_fewer_rests_as_its_factor_rises() {
        // DENSITY 0 %: the first voice rests on every step.
        let fills = |factor: i32| {
            let mut app = Standalone::new(WeaveApp::new());
            app.set(0, ParamValue::Number(32)).unwrap();
            app.set(2, ParamValue::Number(0)).unwrap();
            app.set(MODIFY, ParamValue::Choice(4)).unwrap();
            app.set(MODIFY + 1, ParamValue::Number(factor)).unwrap();
            triggers(&mut app, 32)[1].len()
        };
        let counts = [fills(0), fills(8), fills(15)];
        assert_eq!(counts[0], 32, "every rest at 0");
        assert!((8..=24).contains(&counts[1]), "about half at 8: {counts:?}");
        assert!(counts[2] <= 8, "a few at 15: {counts:?}");
    }

    #[test]
    fn a_cv_moves_flow_twenty_percent_a_volt_both_ways() {
        use crate::modulation::{Assign, Source};
        use crate::platform::CvChannel;
        let flow = |millivolts: i32| {
            let mut app = Standalone::new(WeaveApp::new());
            let on_cv1 = Assign {
                input: Some(Source::Jack(CvChannel::One)),
                ..Assign::NONE
            };
            let flow = super::Setting::Flow.param().expect("FLOW is a parameter");
            app.set_assign(flow, on_cv1).unwrap();
            app.update(&InputSnapshot {
                cv: [millivolts, 0, 0, 0],
                elapsed_micros: 1_000,
                ..InputSnapshot::default()
            });
            let (app, assigned) = app.parts_mut();
            app.with_inputs(&assigned.as_ref()).shape.flow
        };
        assert_eq!(flow(0), 0);
        assert_eq!(flow(2_500), 50, "+2.5 V");
        assert_eq!(flow(-2_500), -50, "-2.5 V");
        assert_eq!(flow(-10_000), -100, "held at its bound");
    }

    #[test]
    fn fill_reads_its_factor_at_the_group_s_start() {
        use crate::modulation::{Assign, Source};
        use crate::platform::CvChannel;
        // The second voice's pulses over one group of four clocks of 10 ms,
        // CV1 on FACTOR 2 reading `late` from 5 ms on.
        let pulses = |late: i32| {
            let mut app = Standalone::new(WeaveApp::new());
            app.set(2, ParamValue::Number(50)).unwrap();
            app.set(MODIFY, ParamValue::Choice(4)).unwrap();
            app.set(MODIFY + 1, ParamValue::Number(0)).unwrap();
            let on_cv1 = Assign {
                input: Some(Source::Jack(CvChannel::One)),
                ..Assign::NONE
            };
            app.set_assign(MODIFY + 1, on_cv1).unwrap();
            let choice = u8::try_from(super::Signal::Trig(1).index()).unwrap();
            app.set(10, ParamValue::Choice(choice)).unwrap();
            let mut triggers = [false; TRIGGER_CHANNELS];
            let mut pulsed = Vec::new();
            for ms in 0..40 {
                triggers[0] = ms % 10 < 2;
                app.update(&InputSnapshot {
                    triggers,
                    cv: [if ms < 5 { 0 } else { late }, 0, 0, 0],
                    elapsed_micros: 1_000,
                    ..InputSnapshot::default()
                });
                if app.outputs()[0] > 0 {
                    pulsed.push(ms);
                }
            }
            pulsed
        };
        assert_eq!(pulses(5_000), pulses(0), "the factor of the group's start");
    }

    #[test]
    fn a_derived_voice_rests_elsewhere_than_the_first() {
        // Every rule at factor 0 keeps the first voice's durations, a step
        // per clock: what differs is where each voice plays.
        for modify in 0..4 {
            let mut app = Standalone::new(WeaveApp::new());
            app.set(0, ParamValue::Number(32)).unwrap();
            app.set(2, ParamValue::Number(50)).unwrap();
            app.set(MODIFY, ParamValue::Choice(modify)).unwrap();
            app.set(MODIFY + 1, ParamValue::Number(0)).unwrap();
            let [first, second] = triggers(&mut app, 32);
            let played = |list: &[usize], clock: usize| list.contains(&(clock * 10));
            let apart = (0..32)
                .filter(|&clock| played(&first, clock) != played(&second, clock))
                .count();
            assert!(apart >= 8, "MODIFY {modify}: {first:?} {second:?}");
            assert!(
                (8..=24).contains(&second.len()),
                "MODIFY {modify}: DENSITY's share, {second:?}"
            );
        }
    }

    #[test]
    fn a_step_too_close_to_the_last_pulse_is_absorbed() {
        let mut app = Standalone::new(WeaveApp::new());
        // Ticks of half a millisecond, the clock high and low by turns: an
        // edge a millisecond, a pulse two ticks long.
        let mut trigs = 0;
        for half in 0..16 {
            let [trig, ..] = tick_of(&mut app, 500, half % 2 == 0);
            trigs += usize::from(trig > 0);
        }
        assert_eq!(trigs, 2 * 4, "one step in two, two ticks each");
    }
}
