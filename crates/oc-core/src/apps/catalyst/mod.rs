//! The Catalyst applet (journal/D-068): four trigger lanes
//! derived from one pattern, with accents, in the style of the Multi
//! Repetitor.
//!
//! `PRIME` picks a pattern in a bank ([`bank`]); each lane derives its own
//! from it by its `FACTOR`, as `MODIFY` says, and loops on its length; a hit
//! is accented when the neighbouring lane hits on the same step, never twice
//! in a row ([`lanes`]). Each rising edge on `CLOCK` reaches the next step;
//! one on `RESET` arms the lanes, so the next clock plays step 1.
//!
//! The four ports, `OUT1` to `OUT4`, each carry what its setting picks: a
//! lane, its accented hits, its gates, or `LOOP`, step 1 of `PRIME`'s loop.
//! A hit is high from the clock's rising edge that reaches its step until
//! the clock falls, so it needs no tempo and every pulse ends before the
//! next. A gate lasts `GATE` percent of the steps to its lane's next hit, at
//! the clock's measured period, and falls at least a tick before that hit.
//!
//! Panel: the left encoder picks a setting, the right one changes it; the
//! right switch opens the input submenu of a setting that takes one.

pub mod bank;
pub mod lanes;

use core::fmt::Write as _;

use self::bank::{BANK_NAMES, Bank, MAX_LENGTH, MAX_PATTERNS, Pattern};
use self::lanes::{
    ACCENT_NAMES, Accent, Beat, LANES, Lanes, MAX_FACTOR, MODIFY_NAMES, Modify, lane,
};
use crate::acceleration::Turn;
use crate::apps::common::steps::{HIGH_MV, wrapped};
use crate::apps::fresh::{self, Blank, Unstarted};
use crate::apps::param::{Kind, ParamSpec, ParamValue, Refused, Unit};
use crate::apps::sound::Params;
use crate::apps::{App, AppId, InputKind, InputPort, InputSnapshot, Port, TickContext};
use crate::fmt::TextBuf;
use crate::framebuffer::{FrameBuffer, HEIGHT_I32, ROW_HEIGHT, WIDTH_I32};
use crate::gfx::controls::{LIST_LEFT, SCROLL_WIDTH, TITLE_LEFT, row_highlight, scroll_bar};
use crate::gfx::{self, Ink, Point};
use crate::modulation::Rate;
use crate::modulation::editor::Param;
use crate::modulation::pool::{AssignMenu, Assignments, AssignmentsMut};
use crate::platform::{Button, CV_CHANNELS, MilliVolts};
use crate::tempo::Tempo;
use crate::text::fonts::FONT_5X8;
use crate::text::{self, Alignment, TextStyle};

/// Settings shown per page, under the title bar and above the lanes.
const PAGE_ROWS: usize = 4;

/// Pages of settings.
const PAGES: usize = FIELDS.len().div_ceil(PAGE_ROWS);

/// Top of the lanes, a row under the last setting.
const LANES_TOP: i32 = 5 * ROW_HEIGHT + 1;

/// A lane's rows on screen, the gap under it included.
const LANE_PITCH: i32 = 6;

/// A lane's cells' height.
const CELL_HEIGHT: i32 = 5;

/// A step's columns on screen: sixteen fill the width.
const CELL_WIDTH: i32 = WIDTH_I32 / MAX_LENGTH as i32;

/// A hit's height in its cell, an accented hit filling the cell.
const HIT_HEIGHT: i32 = 3;

/// Right edge of the value column, left of the input column.
const VALUE_RIGHT: i32 = 98;

/// Right edge of the input column.
const INPUT_RIGHT: i32 = WIDTH_I32 - 3;

/// The least gap, in pixels, between a pattern's name and `PRIME`'s value.
const NAME_GAP: i32 = 4;

/// Left edge of a row's label.
const LABEL_LEFT: i32 = LIST_LEFT + 2;

/// Left edge of the title's step, `06/16`.
const STEP_LEFT: i32 = 56;

// The title's step ends before the tempo, `999 BPM` at the right.
const _: () = assert!(
    crate::apps::common::note::text_end(STEP_LEFT, "00/00")
        < crate::apps::common::note::text_end(INPUT_RIGHT, "") - 7 * FONT_5X8.advance()
);

// Every lane fits under the settings: four of them.
const _: () = assert!(LANES == 4 && LANES_TOP + 3 * LANE_PITCH + CELL_HEIGHT <= HEIGHT_I32);

/// What a port carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Signal {
    /// Lane `0` to `3`'s hits.
    Hits(u8),
    /// Lane `0` to `3`'s accented hits.
    Accents(u8),
    /// Lane `0` to `3`'s hits held as gates, for `GATE` percent of the
    /// steps to the lane's next hit.
    Gates(u8),
    /// Step 1 of `PRIME`'s loop.
    Loop,
}

/// The signals' names, in the order of their indices.
pub const SIGNAL_NAMES: [&str; 13] = [
    "TRIG1", "TRIG2", "TRIG3", "TRIG4", "ACC1", "ACC2", "ACC3", "ACC4", "GATE1", "GATE2", "GATE3",
    "GATE4", "LOOP",
];

impl Signal {
    /// Its index in [`SIGNAL_NAMES`].
    #[must_use]
    pub const fn index(self) -> usize {
        match self {
            Self::Hits(lane) => lane as usize,
            Self::Accents(lane) => LANES + lane as usize,
            Self::Gates(lane) => 2 * LANES + lane as usize,
            Self::Loop => 3 * LANES,
        }
    }

    /// The signal at `index`, `LOOP` past the others.
    #[must_use]
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a lane is below `LANES`, four"
    )]
    pub const fn from_index(index: usize) -> Self {
        if index < LANES {
            Self::Hits(index as u8)
        } else if index < 2 * LANES {
            Self::Accents((index - LANES) as u8)
        } else if index < 3 * LANES {
            Self::Gates((index - 2 * LANES) as u8)
        } else {
            Self::Loop
        }
    }

    /// Whether it is high on `beat`, while the clock is: a gate's hit
    /// (which then lasts as its lane's gate says).
    #[must_use]
    pub const fn on(self, beat: &Beat) -> bool {
        match self {
            Self::Hits(lane) | Self::Gates(lane) => beat.hits[lane as usize % LANES],
            Self::Accents(lane) => beat.accents[lane as usize % LANES],
            Self::Loop => beat.first,
        }
    }
}

/// What the panel sets, one field each, in the order of the parameters and
/// of the screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Setting {
    /// Where `PRIME` picks its pattern.
    Bank,
    /// The base pattern, from 1.
    Prime,
    /// How each `FACTOR` derives its lane from `PRIME`.
    Modify,
    /// Which lane a lane's accents follow.
    Accent,
    /// Lane `0` to `3`'s factor.
    Factor(u8),
    /// What port `0` to `3` carries.
    Out(u8),
    /// A gate's length, in percent of the steps to its lane's next hit.
    Gate,
}

impl Setting {
    /// Every setting, in the order of the parameters.
    pub const ALL: [Self; 13] = [
        Self::Bank,
        Self::Prime,
        Self::Modify,
        Self::Accent,
        Self::Factor(0),
        Self::Factor(1),
        Self::Factor(2),
        Self::Factor(3),
        Self::Out(0),
        Self::Out(1),
        Self::Out(2),
        Self::Out(3),
        Self::Gate,
    ];

    /// Its parameter's index.
    #[must_use]
    pub const fn param(self) -> usize {
        match self {
            Self::Bank => 0,
            Self::Prime => 1,
            Self::Modify => 2,
            Self::Accent => 3,
            Self::Factor(lane) => 4 + lane as usize,
            Self::Out(port) => 8 + port as usize,
            Self::Gate => 12,
        }
    }

    /// Where this setting's input is kept, `None` for one that takes none:
    /// its rank among the assignable parameters (journal/D-045).
    const fn input_slot(self) -> Option<usize> {
        match self {
            Self::Prime => Some(0),
            Self::Factor(lane) => Some(1 + lane as usize),
            Self::Gate => Some(1 + LANES),
            _ => None,
        }
    }

    /// How an input moves it (journal/D-035), `PRIME` over the patterns of
    /// `bank`, so that an input fitted to it sweeps that bank end to end.
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_possible_wrap,
        reason = "every bound here is below a hundred; `From` is not `const`"
    )]
    const fn rate(self, bank: Bank) -> Option<Rate> {
        let rate = match self {
            // Ten patterns a volt.
            Self::Prime => Rate::new((1, bank.size() as i32), 1, (1, 100)),
            // Three a volt: the sixteen factors over 5 V.
            Self::Factor(_) => Rate::new((0, MAX_FACTOR as i32), 0, (3, 1_000)),
            // 20 % a volt.
            Self::Gate => Rate::new((1, 100), 1, (1, 50)),
            _ => return None,
        };
        Some(rate)
    }

    /// Its label on screen, its parameter's name.
    #[must_use]
    pub const fn label(self) -> &'static str {
        PARAM_SPECS[self.param()].name
    }
}

/// The fields in the order the left encoder walks them and the screen lists
/// them, four a page: the pattern and its accents; the factors; the ports;
/// the gates' length.
pub const FIELDS: [Setting; 13] = Setting::ALL;

/// The signal that sweeps `setting` over all its values when it follows its
/// input, `PRIME` over `bank`'s patterns; `None` for a setting that takes no
/// input.
#[must_use]
pub fn sweep(setting: Setting, bank: Bank) -> Option<(MilliVolts, MilliVolts)> {
    setting.rate(bank).map(Rate::sweep)
}

/// What `CATALYST` is set by (journal/D-043), in the order of the screen.
#[expect(
    clippy::cast_possible_wrap,
    clippy::cast_possible_truncation,
    reason = "every bound here is below a hundred; `From` is not `const`"
)]
pub const PARAM_SPECS: [ParamSpec; 13] = [
    ParamSpec::choice("BANK", &BANK_NAMES),
    ParamSpec::number("PRIME", (1, MAX_PATTERNS as i32), 1, 0, Unit::None).assignable(),
    ParamSpec::choice("MODIFY", &MODIFY_NAMES),
    ParamSpec::choice("ACCENT", &ACCENT_NAMES),
    ParamSpec::number("FACTOR 1", (0, MAX_FACTOR as i32), 1, 0, Unit::None).assignable(),
    ParamSpec::number("FACTOR 2", (0, MAX_FACTOR as i32), 1, 0, Unit::None).assignable(),
    ParamSpec::number("FACTOR 3", (0, MAX_FACTOR as i32), 1, 0, Unit::None).assignable(),
    ParamSpec::number("FACTOR 4", (0, MAX_FACTOR as i32), 1, 0, Unit::None).assignable(),
    ParamSpec::choice("OUT1", &SIGNAL_NAMES),
    ParamSpec::choice("OUT2", &SIGNAL_NAMES),
    ParamSpec::choice("OUT3", &SIGNAL_NAMES),
    ParamSpec::choice("OUT4", &SIGNAL_NAMES),
    ParamSpec::number("GATE", (1, 100), 1, 0, Unit::Percent).assignable(),
];

/// What `CATALYST` can be read for: `PRIME`'s step reached last, from 1.
pub const OBSERVABLES: [ParamSpec; 1] = [ParamSpec::number(
    "STEP",
    (1, MAX_LENGTH as i32),
    1,
    0,
    Unit::None,
)];

/// What `CATALYST` can be asked to do: arm the lanes, as `RESET` does.
pub const ACTIONS: [&str; 1] = ["RESET"];

/// What the panel sets, inputs aside.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Settings {
    /// Where `PRIME` picks its pattern.
    pub bank: Bank,
    /// The base pattern's index in its bank, from 0, below its size.
    pub prime: u8,
    /// How each factor derives its lane.
    pub modify: Modify,
    /// Which lane a lane's accents follow.
    pub accent: Accent,
    /// Each lane's factor, 0 to [`MAX_FACTOR`].
    pub factors: [u8; LANES],
    /// What each port carries.
    pub outs: [Signal; CV_CHANNELS],
    /// A gate's length, in percent of the steps to its lane's next hit.
    pub gate_percent: u8,
}

impl Settings {
    /// The settings at start: four on the floor, four lanes a step apart,
    /// the accents following the previous lane, the four lanes on the
    /// four ports.
    pub const DEFAULT: Self = Self {
        bank: Bank::Numeric,
        prime: 0,
        modify: Modify::Shift,
        accent: Accent::Prev,
        factors: [0, 1, 2, 3],
        outs: [
            Signal::Hits(0),
            Signal::Hits(1),
            Signal::Hits(2),
            Signal::Hits(3),
        ],
        gate_percent: 50,
    };

    /// The value of a setting that takes an input, as a number: `PRIME`
    /// from 1.
    fn number(&self, setting: Setting) -> i32 {
        match setting {
            Setting::Prime => i32::from(self.prime) + 1,
            Setting::Factor(lane) => i32::from(self.factors[usize::from(lane) % LANES]),
            Setting::Gate => i32::from(self.gate_percent),
            _ => 0,
        }
    }

    /// Sets a setting that takes an input from a number within its bounds,
    /// `PRIME` narrowed to its bank.
    fn set_number(&mut self, setting: Setting, value: i32) {
        match setting {
            Setting::Prime => self.prime = self.narrowed(value - 1),
            Setting::Factor(lane) => {
                self.factors[usize::from(lane) % LANES] =
                    u8::try_from(value.clamp(0, i32::from(MAX_FACTOR))).unwrap_or(0);
            }
            Setting::Gate => self.gate_percent = u8::try_from(value.clamp(1, 100)).unwrap_or(1),
            _ => {}
        }
    }

    /// `index` held within the bank, from 0.
    fn narrowed(&self, index: i32) -> u8 {
        let last = i32::try_from(self.bank.size()).unwrap_or(1) - 1;
        u8::try_from(index.clamp(0, last)).unwrap_or(0)
    }

    /// `PRIME`'s pattern.
    #[must_use]
    pub const fn prime(&self) -> Pattern {
        self.bank.pattern(self.prime as usize)
    }

    /// Each lane's pattern.
    #[must_use]
    pub fn patterns(&self) -> [Pattern; LANES] {
        core::array::from_fn(|index| {
            lane(
                self.bank,
                usize::from(self.prime),
                self.modify,
                index,
                self.factors[index],
            )
        })
    }
}

/// Four trigger lanes derived from one pattern, with accents.
#[derive(Debug, Clone)]
pub struct CatalystApp {
    settings: Settings,
    lanes: Lanes,
    /// What the step reached last plays.
    beat: Beat,
    /// `PRIME`'s length at the step reached last, for the title.
    prime_length: u8,
    /// The rate of `CLOCK`, for the title.
    tempo: Tempo,
    /// The submenu of a setting's input; the inputs themselves are the
    /// host's (journal/D-056).
    assign_menu: AssignMenu,
    selected: usize,
    /// `CLOCK` and `RESET` on the last tick, for their rising edges.
    high: [bool; 2],
    /// Each lane's gate.
    gates: [LaneGate; LANES],
    outputs: [MilliVolts; CV_CHANNELS],
}

/// A lane's gate: open for a time from a hit, or while the clock is high
/// until the tempo is known.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct LaneGate {
    /// Time left open.
    micros: u32,
    /// Whether it follows the clock rather than a time: the tempo was
    /// unknown at its hit.
    follows_clock: bool,
    /// Whether it is kept low on this tick, so that a hit while the gate is
    /// still open shows a rising edge.
    gap: bool,
    /// Whether it was open on the last tick: a hit then keeps it low for
    /// this one, even if its time ran out on this very tick.
    was_open: bool,
}

impl LaneGate {
    /// Shut.
    const SHUT: Self = Self {
        micros: 0,
        follows_clock: false,
        gap: false,
        was_open: false,
    };

    /// Whether it is open now, the clock being `clock`.
    const fn open(self, clock: bool) -> bool {
        !self.gap && (self.micros > 0 || (self.follows_clock && clock))
    }
}

/// The shortest gate.
const MIN_GATE_MICROS: u32 = 1_000;

/// What a full gate leaves low before its lane's next hit: a tick, so that
/// an envelope sees the next hit's rising edge.
const GATE_REST_MICROS: u32 = 1_000;

impl CatalystApp {
    /// The default settings, armed.
    #[must_use]
    pub fn new() -> Self {
        fresh::blank(Self::blank).start()
    }

    /// What [`Self::new`] starts from, not yet started (journal/D-057).
    pub const fn blank(token: Blank) -> Unstarted<Self> {
        Unstarted::new(
            Self {
                settings: Settings::DEFAULT,
                lanes: Lanes::ARMED,
                beat: Beat {
                    hits: [false; LANES],
                    accents: [false; LANES],
                    first: false,
                },
                prime_length: MAX_LENGTH,
                tempo: Tempo::new(),
                assign_menu: AssignMenu::new(),
                selected: 0,
                high: [false; 2],
                gates: [LaneGate::SHUT; LANES],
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

    /// The lanes' step counter and their accents as played.
    #[must_use]
    pub const fn lanes(&self) -> &Lanes {
        &self.lanes
    }

    /// The setting the right encoder changes.
    #[must_use]
    pub const fn selected(&self) -> Setting {
        FIELDS[self.selected]
    }

    /// The page of settings on screen, from 0: the selected setting's.
    #[must_use]
    pub const fn page(&self) -> usize {
        self.selected / PAGE_ROWS
    }

    /// Whether the input submenu is open.
    #[must_use]
    pub const fn assigning(&self) -> bool {
        self.assign_menu.is_open()
    }

    /// The levels of the four ports now.
    #[must_use]
    pub const fn outputs(&self) -> [MilliVolts; CV_CHANNELS] {
        self.outputs
    }

    /// `PRIME`'s step reached last, from 0, `None` while armed.
    #[must_use]
    pub fn step(&self) -> Option<usize> {
        let step = usize::try_from(self.lanes.step()?).unwrap_or(0);
        Some(step % usize::from(self.prime_length.max(1)))
    }

    /// Follows the panel, `CLOCK` and `RESET`, sets the outputs.
    pub fn update(
        &mut self,
        input: &InputSnapshot,
        assigned: &mut AssignmentsMut<'_>,
    ) -> [MilliVolts; CV_CHANNELS] {
        self.follow_panel(input, assigned);
        let assigned = &assigned.as_ref();
        self.assign_menu.read(input, assigned);
        self.tempo.advance(input.elapsed_micros);
        for gate in &mut self.gates {
            gate.micros = gate.micros.saturating_sub(input.elapsed_micros);
            gate.gap = false;
        }

        let [clock, reset] = [input.triggers[0], input.triggers[1]];
        if reset && !self.high[1] {
            self.arm();
        }
        if clock && !self.high[0] {
            self.tempo.edge();
            let latched = self.with_inputs(assigned);
            let prime = latched.prime();
            self.prime_length = prime.length();
            let patterns = latched.patterns();
            self.beat = self.lanes.advance(&patterns, prime, latched.accent);
            self.open_gates(&patterns, latched.gate_percent);
        }
        self.high = [clock, reset];

        let playing = clock && self.lanes.step().is_some();
        self.outputs = core::array::from_fn(|port| {
            let high = match self.settings.outs[port] {
                Signal::Gates(lane) => self.gates[usize::from(lane) % LANES].open(clock),
                other => playing && other.on(&self.beat),
            };
            if high { HIGH_MV } else { 0 }
        });
        for gate in &mut self.gates {
            gate.was_open = gate.open(clock);
        }
        self.outputs
    }

    /// Opens the gate of each lane the step just reached hits: for
    /// `percent` of the steps to the lane's next hit, at the clock's
    /// measured period, at most until a tick before that hit; while the
    /// period is unknown, for as long as the clock is high. A gate still
    /// open is kept low for this tick first.
    fn open_gates(&mut self, patterns: &[Pattern; LANES], percent: u8) {
        let Some(step) = self.lanes.step() else {
            return;
        };
        let at = usize::try_from(step).unwrap_or(0);
        let period = self.tempo.period_micros();
        for (lane, gate) in self.gates.iter_mut().enumerate() {
            if !self.beat.hits[lane] {
                gate.follows_clock = false;
                continue;
            }
            gate.gap = gate.was_open;
            if let Some(period) = period {
                let span =
                    u64::from(period) * u64::try_from(patterns[lane].gap_after(at)).unwrap_or(1);
                let share = span * u64::from(percent) / 100;
                let longest = span.saturating_sub(u64::from(GATE_REST_MICROS));
                let micros = share.min(longest).max(u64::from(MIN_GATE_MICROS));
                gate.micros = u32::try_from(micros).unwrap_or(u32::MAX);
                gate.follows_clock = false;
            } else {
                gate.micros = 0;
                gate.follows_clock = true;
            }
        }
    }

    /// The panel's settings, each input applied as it reads now.
    fn with_inputs(&self, assigned: &Assignments<'_>) -> Settings {
        let mut settings = self.settings;
        for setting in Setting::ALL {
            let (Some(slot), Some(rate)) = (setting.input_slot(), setting.rate(settings.bank))
            else {
                continue;
            };
            if let Some((millivolts, effect)) = assigned.reading(slot) {
                let moved = rate.apply(settings.number(setting), millivolts, effect);
                settings.set_number(setting, moved);
            }
        }
        settings
    }

    /// Arms the lanes: the next clock plays step 1.
    fn arm(&mut self) {
        self.lanes.arm();
    }

    fn follow_panel(&mut self, input: &InputSnapshot, assigned: &mut AssignmentsMut<'_>) {
        if self
            .assign_menu
            .follow(input, sweep(self.selected(), self.settings.bank), assigned)
        {
            return;
        }
        let picks = i32::from(input.controls.delta(0));
        if picks != 0 {
            self.selected = wrapped(self.selected, FIELDS.len(), picks);
        }
        if input.buttons.tapped(Button::RightEncoder)
            && let Some(slot) = self.selected().input_slot()
        {
            self.assign_menu.open(slot);
        }
        let turn = input.turn(1);
        if !turn.is_still() {
            self.change(self.selected(), turn);
        }
    }

    /// Turns `setting` by `turn`, within its bounds: a number accelerated
    /// by its number of values (journal/D-059), `PRIME` by its bank's, a
    /// choice a name a detent, stopping at its ends.
    fn change(&mut self, setting: Setting, turn: Turn) {
        let index = setting.param();
        let values = match setting {
            Setting::Prime => u32::try_from(self.settings.bank.size()).unwrap_or(1),
            _ => PARAM_SPECS[index].values(),
        };
        let value = match (self.get(index), PARAM_SPECS[index].kind) {
            (Some(ParamValue::Number(value)), Kind::Number { min, max, .. }) => {
                let moved = value.saturating_add(turn.over(values));
                ParamValue::Number(moved.clamp(min, max))
            }
            (Some(ParamValue::Choice(choice)), Kind::Choice(names)) => {
                let last = i32::try_from(names.len()).unwrap_or(1) - 1;
                let moved = (i32::from(choice) + turn.detents()).clamp(0, last);
                ParamValue::Choice(u8::try_from(moved).unwrap_or(0))
            }
            _ => return,
        };
        let _ = self.set(index, value);
    }

    /// The value of `setting` in `settings`, as the screen shows it.
    fn write_value(setting: Setting, settings: &Settings, out: &mut TextBuf<16>) {
        let _ = match setting {
            Setting::Bank => write!(out, "{}", BANK_NAMES[settings.bank.index()]),
            Setting::Prime => write!(out, "{}", u16::from(settings.prime) + 1),
            Setting::Modify => write!(out, "{}", MODIFY_NAMES[settings.modify.index()]),
            Setting::Accent => write!(out, "{}", ACCENT_NAMES[settings.accent.index()]),
            Setting::Factor(lane) => {
                write!(out, "{}", settings.factors[usize::from(lane) % LANES])
            }
            Setting::Out(port) => write!(
                out,
                "{}",
                SIGNAL_NAMES[settings.outs[usize::from(port) % CV_CHANNELS].index()]
            ),
            Setting::Gate => write!(out, "{}%", settings.gate_percent),
        };
    }

    /// Draws the settings, the lanes and, open, the input submenu.
    pub fn render(
        &self,
        frame: &mut FrameBuffer,
        _context: &TickContext,
        assigned: &Assignments<'_>,
    ) {
        frame.clear();
        self.render_title(frame, assigned);
        self.render_settings(frame, assigned);
        self.render_lanes(frame, assigned);
        if self.assign_menu.is_open() {
            self.render_submenu(frame, assigned);
        }
    }

    /// The title bar: the applet, `PRIME`'s step reached of its length, the
    /// clock's tempo at the right. Running, both as the last clock latched
    /// them, inputs included; armed, the length `PRIME` and its input give
    /// now.
    fn render_title(&self, frame: &mut FrameBuffer, assigned: &Assignments<'_>) {
        let lit = TextStyle::lit(&FONT_5X8);
        text::draw(frame, "CATALYST", Point::new(TITLE_LEFT, 0), lit);
        let mut at = TextBuf::<8>::new();
        let _ = match self.step() {
            Some(step) => write!(at, "{:02}/{:02}", step + 1, self.prime_length),
            None => write!(at, "--/{:02}", self.with_inputs(assigned).prime().length()),
        };
        text::draw(frame, at.as_str(), Point::new(STEP_LEFT, 0), lit);
        let mut right = TextBuf::<8>::new();
        let _ = match self.tempo.bpm() {
            Some(bpm) => write!(right, "{bpm:>3} BPM"),
            None => write!(right, "--- BPM"),
        };
        text::draw(
            frame,
            right.as_str(),
            Point::new(INPUT_RIGHT, 0),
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
        let first = self.page() * PAGE_ROWS;
        let shown = &FIELDS[first..(first + PAGE_ROWS).min(FIELDS.len())];
        for (row, &setting) in (1..).zip(shown) {
            let top = row * ROW_HEIGHT;
            let picked = setting == self.selected();
            if picked {
                row_highlight(frame, top, ROW_HEIGHT, Ink::Lit);
            }
            let style = if picked {
                TextStyle::dark(&FONT_5X8)
            } else {
                TextStyle::lit(&FONT_5X8)
            };
            text::draw(
                frame,
                self.row_label(setting, assigned),
                Point::new(LABEL_LEFT, top),
                style.proportional(),
            );
            let slot = setting.input_slot();
            // A setting that follows its input shows the input alone.
            let hidden = slot.is_some_and(|slot| assigned.assign(slot).sets());
            if !hidden {
                let mut value = TextBuf::<16>::new();
                Self::write_value(setting, &self.settings, &mut value);
                text::draw(
                    frame,
                    value.as_str(),
                    Point::new(VALUE_RIGHT, top),
                    style.aligned(Alignment::Right),
                );
            }
            if let Some(slot) = slot {
                assigned.draw_input(frame, slot, INPUT_RIGHT, top, style);
            }
        }
    }

    /// The label of `setting`'s row: on `PRIME`'s, the name of the pattern
    /// `PRIME` and its input pick now, when it has one, so that it shows even
    /// when the input hides the number; `PRIME` otherwise, or for a name too
    /// long for its place (`every_name_fits_left_of_prime_s_value`).
    fn row_label(&self, setting: Setting, assigned: &Assignments<'_>) -> &'static str {
        if setting != Setting::Prime {
            return setting.label();
        }
        let latched = self.with_inputs(assigned);
        latched
            .bank
            .name(usize::from(latched.prime))
            .filter(|name| LABEL_LEFT + FONT_5X8.proportional_width_of(name) <= name_right())
            .unwrap_or(setting.label())
    }

    /// The four lanes at the bottom, a cell per step of each one's pattern
    /// as the inputs make it now: a short bar on a hit, a full one on a hit
    /// accented when last played, a dot on a rest; the step reached in
    /// inverse video.
    fn render_lanes(&self, frame: &mut FrameBuffer, assigned: &Assignments<'_>) {
        let latched = self.with_inputs(assigned);
        let patterns = latched.patterns();
        let percent = latched.gate_percent;
        // The lanes some port carries as gates, whose gates are drawn.
        let gated: [bool; LANES] = core::array::from_fn(|lane| {
            self.settings
                .outs
                .iter()
                .any(|&out| out == Signal::Gates(u8::try_from(lane).unwrap_or(0)))
        });
        let reached = self
            .lanes
            .step()
            .map(|step| usize::try_from(step).unwrap_or(0));
        for (row, (index, pattern)) in (0..).zip(patterns.iter().enumerate()) {
            let top = LANES_TOP + row * LANE_PITCH;
            let bottom = top + CELL_HEIGHT;
            let played = self.lanes.played(index);
            let length = usize::from(pattern.length());
            if gated[index] {
                Self::render_gates(frame, *pattern, top, percent);
            }
            for (column, step) in (0..).zip(0..length) {
                let x = column * CELL_WIDTH;
                if pattern.hits_at(step) {
                    let height = if played >> step & 1 == 1 {
                        CELL_HEIGHT
                    } else {
                        HIT_HEIGHT
                    };
                    gfx::fill_rect(
                        frame,
                        x + 1,
                        bottom - height,
                        CELL_WIDTH - 2,
                        height,
                        Ink::Lit,
                    );
                } else {
                    gfx::pixel(frame, x + CELL_WIDTH / 2, bottom - 1, Ink::Lit);
                }
                if reached.is_some_and(|reached| reached % length == step) {
                    gfx::fill_rect(frame, x, top, CELL_WIDTH, CELL_HEIGHT, Ink::Invert);
                }
            }
        }
    }

    /// The gates of a lane some port carries as gates: from each hit, a
    /// line along the top of its cells as long as the gate, `percent` of the
    /// steps to the next hit, cut at the lane's end.
    fn render_gates(frame: &mut FrameBuffer, pattern: Pattern, top: i32, percent: u8) {
        let length = usize::from(pattern.length());
        let end = i32::try_from(length).unwrap_or(0) * CELL_WIDTH;
        for (column, step) in (0..).zip(0..length) {
            if !pattern.hits_at(step) {
                continue;
            }
            let x = column * CELL_WIDTH + 1;
            let gap = i32::try_from(pattern.gap_after(step)).unwrap_or(1);
            // A pixel short of the next hit's cell, so that two gates in a
            // row stay apart, as the gate falls before the next hit.
            let width = (gap * CELL_WIDTH * i32::from(percent) / 100)
                .min(gap * CELL_WIDTH - 2)
                .min(end - x);
            if width > 0 {
                gfx::hline(frame, x, top, width, Ink::Lit);
            }
        }
    }

    /// The selected setting's input submenu over the main screen
    /// (journal/D-036).
    fn render_submenu(&self, frame: &mut FrameBuffer, assigned: &Assignments<'_>) {
        let setting = self.selected();
        let Some(rate) = setting.rate(self.settings.bank) else {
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

/// Right edge a pattern's name, in place of `PRIME`'s label, stays left
/// of: the widest value of `PRIME`, the largest bank's size, right-aligned
/// at [`VALUE_RIGHT`], less the gap.
fn name_right() -> i32 {
    let mut widest = TextBuf::<8>::new();
    let _ = write!(widest, "{MAX_PATTERNS}");
    VALUE_RIGHT - FONT_5X8.width_of(widest.as_str()) - NAME_GAP
}

/// Four ports, each carrying what its setting picks: their names stay
/// fixed, so a patch keeps them whatever they carry
/// (journal/D-068).
const PORTS: [Port; 4] = [
    Port::cv("OUT1"),
    Port::cv("OUT2"),
    Port::cv("OUT3"),
    Port::cv("OUT4"),
];

/// `TR1` reaches the steps, `TR2` arms step 1.
const INPUTS: [InputPort; 2] = [
    InputPort::new("CLOCK", InputKind::Trigger, 0),
    InputPort::new("RESET", InputKind::Trigger, 1),
];

impl App for CatalystApp {
    /// Nothing to compute: the lanes follow the settings.
    fn start(&mut self, _: &Blank) {}

    /// Keeps, after a freeze, the setting picked and the input submenu
    /// (journal/D-049); the settings come back as parameters.
    fn adopt(&mut self, edited: &dyn core::any::Any) {
        if let Some(edited) = edited.downcast_ref::<Self>() {
            self.selected = edited.selected;
            self.assign_menu = edited.assign_menu;
        }
    }

    fn id(&self) -> AppId {
        AppId::Catalyst
    }

    fn update(&mut self, input: &InputSnapshot, assigned: &mut AssignmentsMut<'_>) -> Params {
        CatalystApp::update(self, input, assigned).into()
    }

    fn render(&self, frame: &mut FrameBuffer, context: &TickContext, assigned: &Assignments<'_>) {
        CatalystApp::render(self, frame, context, assigned);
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
        let choice = |index: usize| Some(ParamValue::Choice(u8::try_from(index).unwrap_or(0)));
        match *Setting::ALL.get(index)? {
            Setting::Bank => choice(settings.bank.index()),
            Setting::Prime => Some(ParamValue::Number(i32::from(settings.prime) + 1)),
            Setting::Modify => choice(settings.modify.index()),
            Setting::Accent => choice(settings.accent.index()),
            Setting::Factor(lane) => Some(ParamValue::Number(i32::from(
                settings.factors[usize::from(lane) % LANES],
            ))),
            Setting::Out(port) => choice(settings.outs[usize::from(port) % CV_CHANNELS].index()),
            Setting::Gate => Some(ParamValue::Number(i32::from(settings.gate_percent))),
        }
    }

    /// Sets a parameter; `BANK` narrows `PRIME` to its size, and `PRIME` is
    /// held within it.
    fn set(&mut self, index: usize, value: ParamValue) -> Result<ParamValue, Refused> {
        let spec = PARAM_SPECS.get(index).ok_or(Refused::NoSuch)?;
        let value = spec.check(value)?;
        let settings = &mut self.settings;
        match (Setting::ALL[index], value) {
            (Setting::Bank, ParamValue::Choice(bank)) => {
                settings.bank = Bank::from_index(usize::from(bank));
                settings.prime = settings.narrowed(i32::from(settings.prime));
            }
            (Setting::Prime, ParamValue::Number(prime)) => {
                settings.prime = settings.narrowed(prime - 1);
            }
            (Setting::Modify, ParamValue::Choice(modify)) => {
                settings.modify = Modify::from_index(usize::from(modify));
            }
            (Setting::Accent, ParamValue::Choice(accent)) => {
                settings.accent = Accent::from_index(usize::from(accent));
            }
            (Setting::Factor(lane), ParamValue::Number(factor)) => {
                settings.set_number(Setting::Factor(lane), factor);
            }
            (Setting::Out(port), ParamValue::Choice(signal)) => {
                settings.outs[usize::from(port) % CV_CHANNELS] =
                    Signal::from_index(usize::from(signal));
            }
            (Setting::Gate, ParamValue::Number(percent)) => {
                settings.set_number(Setting::Gate, percent);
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
                i32::try_from(self.step()? + 1).unwrap_or(0),
            )),
            _ => None,
        }
    }

    fn actions(&self) -> &'static [&'static str] {
        &ACTIONS
    }

    fn act(&mut self, index: usize, _assigned: &Assignments<'_>) -> Result<(), Refused> {
        match index {
            0 => self.arm(),
            _ => return Err(Refused::NoSuch),
        }
        Ok(())
    }

    fn assign_sweep(&self, index: usize) -> Option<(MilliVolts, MilliVolts)> {
        sweep(*Setting::ALL.get(index)?, self.settings.bank)
    }
}

impl Default for CatalystApp {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    extern crate std;
    use std::vec::Vec;

    use super::{
        CatalystApp, FIELDS, PAGES, PARAM_SPECS, SIGNAL_NAMES, Setting, Settings, Signal, sweep,
    };
    use crate::apps::catalyst::bank::{BANK_NAMES, Bank, MAX_PATTERNS};
    use crate::apps::catalyst::lanes::{ACCENT_NAMES, MAX_FACTOR, MODIFY_NAMES};
    use crate::apps::param::ParamValue;
    use crate::apps::{App, InputSnapshot};
    use crate::fmt::TextBuf;
    use crate::modulation::slots::slot_of;
    use crate::modulation::{Assign, Source};
    use crate::platform::CvChannel;
    use crate::platform::TRIGGER_CHANNELS;
    use crate::testing::Standalone;

    #[test]
    fn every_parameter_is_its_setting() {
        for (index, spec) in PARAM_SPECS.iter().enumerate() {
            let setting = Setting::ALL[index];
            assert_eq!(setting.param(), index);
            assert_eq!(spec.name, setting.label(), "{index}");
            assert_eq!(
                slot_of(&PARAM_SPECS, index),
                setting.input_slot(),
                "{index}"
            );
            assert_eq!(
                spec.assignable,
                sweep(setting, Bank::Numeric).is_some(),
                "{index}"
            );
        }
        assert_eq!(PAGES, 4);
        assert_eq!(FIELDS.len(), PARAM_SPECS.len());
    }

    #[test]
    fn every_value_fits_its_column() {
        let names = BANK_NAMES
            .iter()
            .chain(&MODIFY_NAMES)
            .chain(&ACCENT_NAMES)
            .chain(&SIGNAL_NAMES);
        for name in names {
            assert!(name.len() <= 7, "{name}");
        }
        let mut widest = Settings::DEFAULT;
        widest.prime = 71;
        widest.factors = [MAX_FACTOR; 4];
        for setting in Setting::ALL {
            let mut value = TextBuf::<16>::new();
            CatalystApp::write_value(setting, &widest, &mut value);
            assert!(value.as_str().len() <= 7, "{setting:?}: {}", value.as_str());
        }
    }

    #[test]
    fn an_input_on_prime_stays_within_the_bank() {
        let mut app = Standalone::new(CatalystApp::new());
        app.set(Setting::Bank.param(), ParamValue::Choice(1))
            .unwrap();
        let on_cv1 = Assign {
            input: Some(Source::Jack(CvChannel::One)),
            ..Assign::NONE
        };
        app.set_assign(Setting::Prime.param(), on_cv1).unwrap();
        // SET at 5 V: fifty patterns past the first, held at MOTHER's last.
        let input = InputSnapshot {
            cv: [5_000, 0, 0, 0],
            ..InputSnapshot::default()
        };
        app.update(&input);
        let latched = app.with_inputs(&app.assigned());
        assert_eq!(latched.prime, 29);
        assert_eq!(latched.prime(), Bank::Mother.pattern(29));
        // Fitted to MOTHER: the sweep spans its thirty patterns.
        let (low, high) = sweep(Setting::Prime, Bank::Mother).unwrap();
        assert_eq!((low, high), (0, 2_900));
    }

    #[test]
    fn every_name_fits_left_of_prime_s_value() {
        use crate::text::fonts::FONT_5X8;
        for bank in Bank::ALL {
            assert!(bank.size() <= MAX_PATTERNS, "{bank:?}: no value wider");
            for index in 0..bank.size() {
                let Some(name) = bank.name(index) else {
                    continue;
                };
                let right = super::LABEL_LEFT + FONT_5X8.proportional_width_of(name);
                assert!(
                    right <= super::name_right(),
                    "{name}: ends at {right}, past {}",
                    super::name_right()
                );
            }
        }
    }

    #[test]
    fn prime_is_narrowed_to_its_bank() {
        let mut app = CatalystApp::new();
        let prime = Setting::Prime.param();
        assert_eq!(
            app.set(prime, ParamValue::Number(72)),
            Ok(ParamValue::Number(72))
        );
        // MOTHER holds thirty patterns: PRIME comes down to the last.
        app.set(Setting::Bank.param(), ParamValue::Choice(1))
            .unwrap();
        assert_eq!(app.get(prime), Some(ParamValue::Number(30)));
        assert_eq!(
            app.set(prime, ParamValue::Number(40)),
            Ok(ParamValue::Number(30)),
            "held within the bank"
        );
        assert_eq!(app.settings().bank, Bank::Mother);
    }

    /// A tick of 1 ms, `CLOCK` and `RESET` as given: the four ports.
    fn tick(app: &mut Standalone<CatalystApp>, clock: bool, reset: bool) -> [i32; 4] {
        let mut triggers = [false; TRIGGER_CHANNELS];
        triggers[0] = clock;
        triggers[1] = reset;
        app.update(&InputSnapshot {
            triggers,
            elapsed_micros: 1_000,
            ..InputSnapshot::default()
        });
        app.outputs()
    }

    #[test]
    fn a_hit_is_high_while_the_clock_is_high() {
        let mut app = Standalone::new(CatalystApp::new());
        // Four on the floor, lanes a step apart: lane 1 on step 1, lane 2
        // on step 2.
        let seen: Vec<[i32; 4]> = (0..20)
            .map(|ms| tick(&mut app, ms % 10 < 3, false))
            .collect();
        for (ms, levels) in seen.iter().enumerate() {
            let (step, high) = (ms / 10, ms % 10 < 3);
            let expected: [i32; 4] =
                core::array::from_fn(|lane| if high && lane == step { 5_000 } else { 0 });
            assert_eq!(*levels, expected, "at {ms} ms");
        }
    }

    #[test]
    fn reset_arms_step_one() {
        let mut app = Standalone::new(CatalystApp::new());
        for ms in 0..30 {
            let _ = tick(&mut app, ms % 10 < 3, false);
        }
        assert_eq!(app.step(), Some(2));
        let _ = tick(&mut app, false, true);
        assert_eq!(app.step(), None, "armed");
        assert_eq!(
            tick(&mut app, true, false),
            [5_000, 0, 0, 0],
            "step 1 again"
        );
        assert_eq!(app.step(), Some(0));
    }

    #[test]
    fn each_out_carries_its_pick() {
        let mut app = Standalone::new(CatalystApp::new());
        // Every lane four on the floor, accents from the next lane.
        for lane in 0..4 {
            app.set(Setting::Factor(lane).param(), ParamValue::Number(0))
                .unwrap();
        }
        app.set(Setting::Accent.param(), ParamValue::Choice(1))
            .unwrap();
        let picks = [
            Signal::Hits(0),
            Signal::Accents(0),
            Signal::Loop,
            Signal::Hits(3),
        ];
        for (port, pick) in (0..).zip(picks) {
            app.set(
                Setting::Out(port).param(),
                ParamValue::Choice(u8::try_from(pick.index()).unwrap()),
            )
            .unwrap();
        }
        // Step 1: a hit, accented, PRIME's first.
        assert_eq!(tick(&mut app, true, false), [5_000; 4]);
        let _ = tick(&mut app, false, false);
        // Steps 2 to 4: rests.
        for _ in 1..4 {
            assert_eq!(tick(&mut app, true, false), [0; 4]);
            let _ = tick(&mut app, false, false);
        }
        // Step 5: a hit, not accented after an accent, not the first.
        assert_eq!(tick(&mut app, true, false), [5_000, 0, 0, 5_000]);
    }

    /// `OUT1` on `GATE1`, `GATE` at `percent`; lane 1 four on the floor.
    fn gated(percent: i32) -> Standalone<CatalystApp> {
        let mut app = Standalone::new(CatalystApp::new());
        let gate1 = u8::try_from(Signal::Gates(0).index()).unwrap();
        app.set(Setting::Out(0).param(), ParamValue::Choice(gate1))
            .unwrap();
        app.set(Setting::Gate.param(), ParamValue::Number(percent))
            .unwrap();
        app
    }

    /// `OUT1` over `ms` ticks of 1 ms, a clock of 10 ms high for 3.
    fn gate_levels(app: &mut Standalone<CatalystApp>, ms: usize) -> Vec<bool> {
        (0..ms)
            .map(|ms| tick(app, ms % 10 < 3, false)[0] > 0)
            .collect()
    }

    #[test]
    fn until_the_tempo_is_known_a_gate_follows_the_clock() {
        let mut app = gated(50);
        let levels = gate_levels(&mut app, 10);
        assert_eq!(
            &levels[..4],
            [true, true, true, false],
            "the clock's high time"
        );
    }

    #[test]
    fn a_gate_lasts_its_share_of_the_steps_to_the_next_hit() {
        let mut app = gated(50);
        let levels = gate_levels(&mut app, 80);
        // The hit on step 5, at 40 ms, the period known: half of four
        // steps of 10 ms.
        let high: usize = levels[40..80].iter().filter(|&&high| high).count();
        assert_eq!(high, 20);
        assert!(levels[40] && levels[59] && !levels[60]);
    }

    #[test]
    fn a_full_gate_falls_for_a_tick_before_the_next_hit() {
        let mut app = gated(100);
        let levels = gate_levels(&mut app, 130);
        // Hits on 40, 80 and 120 ms: held to a tick before each next one.
        assert!(levels[40..79].iter().all(|&high| high));
        assert!(!levels[79], "a tick low before the hit");
        assert!(levels[80] && levels[118] && !levels[119] && levels[120]);
    }

    #[test]
    fn a_hit_on_the_tick_its_last_gate_ends_still_rises() {
        let mut app = gated(100);
        // A clock of 10 ms, its edge for step 9 a millisecond early: the
        // gate of step 5, 39 ms long, ends on the very tick of that edge.
        let edges = [0, 10, 20, 30, 40, 50, 60, 70, 79];
        let levels: Vec<bool> = (0..90)
            .map(|ms| {
                let clock = edges.iter().any(|&edge| (edge..edge + 3).contains(&ms));
                tick(&mut app, clock, false)[0] > 0
            })
            .collect();
        assert!(levels[78], "the gate of step 5, still open");
        assert!(!levels[79], "a tick low on the early hit");
        assert!(levels[80], "then the new gate");
    }

    #[test]
    fn a_gate_is_drawn_on_its_lane_only_when_a_port_carries_it() {
        use crate::framebuffer::FrameBuffer;
        // Lane 1's top row, from its first hit: lit only as a gate.
        let lit = |app: &Standalone<CatalystApp>| {
            let mut frame = FrameBuffer::new();
            app.render_lanes(&mut frame, &app.assigned());
            // The first hit's line, up to the next hit's cell.
            (0..33)
                .filter(|&x| frame.pixel(x, super::LANES_TOP))
                .count()
        };
        let mut app = gated(50);
        assert_eq!(lit(&app), 16, "half of four steps of 8 pixels");
        app.set(Setting::Gate.param(), ParamValue::Number(100))
            .unwrap();
        assert_eq!(lit(&app), 30, "the whole gap, a pixel short each side");
        app.set(Setting::Gate.param(), ParamValue::Number(50))
            .unwrap();
        app.set(Setting::Out(0).param(), ParamValue::Choice(0))
            .unwrap();
        assert_eq!(lit(&app), 0, "no port carries the gate");
    }
}
