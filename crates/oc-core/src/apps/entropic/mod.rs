//! The `ENTROPIC` applet (journal/D-061): a noise in the manner of a noise
//! plethora, its DSP in [`dsp`], reaching the outputs as a generator
//! ([`generator`], journal/D-044).
//!
//! One noise on its audio port, `OUT` (A at start): an algorithm (`ALGO`)
//! picked among seventeen ([`Program::ALL`]), then a multimode filter. The
//! first page shows the algorithm and, under it, only the settings it takes,
//! its fourth row empty if they are fewer. The second page is the filter,
//! `OFF` at start, or low-, band- or high-pass, its cutoff, its resonance,
//! and `CRUSH`, the bits taken from the levels. The third is the envelope's
//! `DECAY`, which a rising edge on `TRIG` starts again (`OFF`: the level
//! holds), the `LEVEL`, the `LOOP` that starts the noise again at a rate,
//! and `RND RATE`, the rate of `RANDOM` (revisions of 2026-12-06 of
//! journal/D-061).
//!
//! `RANDOM` (B at start) is a control voltage, not a sound: a level drawn
//! between 0 and 5 V at `RND RATE`, or at each trigger with `RND RATE` at
//! `TRIG`, held in between. It is a port of levels, so that another
//! applet's setting can read it without a cable (journal/D-048); `OUT`,
//! rendered at the audio rate, cannot be.
//!
//! The left encoder walks the settings shown, the right one changes the
//! selected one, and its click opens its input submenu (journal/D-036).
//! Frequencies, density, cutoff and rates follow their input at one volt
//! per octave. At start no setting takes an input: a jack carries what
//! another applet's patch put there, and should move nothing unasked.
//!
//! Under the settings, the noise is drawn as it sounds: its spectrum in
//! bands half an octave apart, and the distribution of its levels beside it
//! ([`view`]). The applet runs a copy of the lane for the picture, at a
//! fixed rate, a few dozen samples a tick.

pub mod dsp;
pub mod generator;
pub mod view;

use core::fmt::Write as _;

use self::dsp::analysis::PREVIEW_RATE_HZ;
use self::dsp::{
    Analysis, COURSE, Entropic, FORMULAS, LOWEST_CUTOFF_HZ, LOWEST_FREQUENCY_HZ, Lane,
    LaneCoefficients, LaneVoice, Mode, Program, UNITS_PER_OCTAVE,
};
use crate::acceleration::Turn;
use crate::apps::common::amount::{self, write_percent};
use crate::apps::common::level::{LEVEL_RATE, LEVEL_SPEC, level_text};
use crate::apps::fresh::{self, Blank, Unstarted};
use crate::apps::param::{ParamSpec, ParamValue, Refused, Unit};
use crate::apps::sound::Params;
use crate::apps::{App, AppId, InputKind, InputPort, InputSnapshot, Port, TickContext};
use crate::fixed;
use crate::fmt::TextBuf;
use crate::framebuffer::{FrameBuffer, ROW_HEIGHT, WIDTH_I32};
use crate::gfx::controls::{LIST_LEFT, SCROLL_WIDTH, TITLE_LEFT, row_highlight, scroll_bar};
use crate::gfx::{Ink, Point};
use crate::modulation::editor::Param;
use crate::modulation::pool::{AssignMenu, Assignments, AssignmentsMut};
use crate::modulation::{Assign, AssignLine, Rate};
use crate::platform::{Button, CV_CHANNELS, MilliVolts};
use crate::render_cache::RenderCache;
use crate::text::fonts::FONT_5X8;
use crate::text::{self, Alignment, TextStyle};
use crate::walk::Walk;

use self::view::{BINS, View};

/// One setting of the applet, in the order of the parameter model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Setting {
    /// The algorithm, one of [`Program::ALL`].
    Algo,
    /// A program's frequency or clock.
    Frequency,
    /// A program's shape, its second dimension.
    Shape,
    /// The grit's and the velvet's density.
    Density,
    /// The colour's slope, in tenths of a decibel per octave.
    Slope,
    /// The colour's sample-and-hold rate, `OFF` at the top.
    Rate,
    /// The distribution of the grit's and the colour's levels.
    Dist,
    /// `BAND`'s width.
    Width,
    /// `METAL`'s sustain.
    Sustain,
    /// `BYTE`'s formula.
    Formula,
    /// The filter's mode, one of [`Mode::ALL`].
    Filter,
    /// The filter's cutoff.
    Cutoff,
    /// The filter's resonance.
    Resonance,
    /// Bits taken from the levels, `OFF` at none.
    Crush,
    /// The envelope's fall after a trigger, `OFF` at the top.
    Decay,
    /// The peak level.
    Level,
    /// How often the noise starts again, `OFF` at the bottom.
    Loop,
    /// How often `RANDOM` draws, `TRIG` at the bottom.
    RandomRate,
}

impl Setting {
    /// Every setting, in the parameter model's order.
    pub const ALL: [Self; 18] = [
        Self::Algo,
        Self::Frequency,
        Self::Shape,
        Self::Density,
        Self::Slope,
        Self::Rate,
        Self::Dist,
        Self::Width,
        Self::Sustain,
        Self::Formula,
        Self::Filter,
        Self::Cutoff,
        Self::Resonance,
        Self::Crush,
        Self::Decay,
        Self::Level,
        Self::Loop,
        Self::RandomRate,
    ];

    /// Its name, on screen and for the probe and the patch file.
    #[must_use]
    pub const fn label(self) -> &'static str {
        PARAM_SPECS[self as usize].name
    }

    /// Where this setting's input is kept, its rank among the assignable
    /// parameters (journal/D-045): every number; none of the names.
    const fn input_slot(self) -> Option<usize> {
        let slot = match self {
            Self::Algo | Self::Formula | Self::Filter => return None,
            Self::Frequency => 0,
            Self::Shape => 1,
            Self::Density => 2,
            Self::Slope => 3,
            Self::Rate => 4,
            Self::Dist => 5,
            Self::Width => 6,
            Self::Sustain => 7,
            Self::Cutoff => 8,
            Self::Resonance => 9,
            Self::Crush => 10,
            Self::Decay => 11,
            Self::Level => 12,
            Self::Loop => 13,
            Self::RandomRate => 14,
        };
        Some(slot)
    }

    /// How an input moves it; `None` for a name.
    const fn rate(self) -> Option<Rate> {
        match self {
            Self::Algo | Self::Formula | Self::Filter => None,
            Self::Frequency
            | Self::Density
            | Self::Rate
            | Self::Cutoff
            | Self::Decay
            | Self::Loop
            | Self::RandomRate => Some(OCTAVE_RATE),
            Self::Slope => Some(SLOPE_RATE),
            Self::Crush => Some(CRUSH_RATE),
            Self::Shape | Self::Dist | Self::Width | Self::Sustain | Self::Resonance => {
                Some(amount::RATE)
            }
            Self::Level => Some(LEVEL_RATE),
        }
    }

    /// The names it picks from, if it is a name.
    const fn names(self) -> Option<&'static [&'static str]> {
        match self {
            Self::Algo => Some(&ALGO_NAMES),
            Self::Formula => Some(&FORMULA_NAMES),
            Self::Filter => Some(&FILTER_NAMES),
            _ => None,
        }
    }
}

/// How an input moves a frequency, a density, a cutoff, a time or a rate:
/// one volt an octave, a hundredth of an octave its unit.
// A hundred, a thousand: `From` is not `const`.
const OCTAVE_RATE: Rate = Rate::new((0, COURSE as i32), 0, (UNITS_PER_OCTAVE as i32, 1_000));

/// The steepest slope either way, in tenths of a decibel per octave: brown
/// below, violet above.
pub const STEEPEST: i32 = 60;

/// The slopes with a name, in tenths of a decibel per octave, darkest
/// first. Red noise is another name of brown.
const NAMED_SLOPES: [(i32, &str); 5] = [
    (-STEEPEST, "BROWN"),
    (-30, "PINK"),
    (0, "WHITE"),
    (30, "BLUE"),
    (STEEPEST, "VIOLET"),
];

/// The distributions with a name, in thousandths of `DIST`'s course.
const NAMED_DISTS: [(i32, &str); 3] = [(0, "UNIFORM"), (500, "GAUSS"), (1_000, "BINARY")];

/// How an input moves the slope: 3 dB an octave a volt, white at 0 V, brown
/// to violet over -2 to +2 V.
const SLOPE_RATE: Rate = Rate::new((-STEEPEST, STEEPEST), 0, (30, 1_000));

/// The most bits `CRUSH` takes: one left of sixteen.
pub const MOST_CRUSH: i32 = 15;

/// How an input moves `CRUSH`: three bits a volt, none at 0 V.
const CRUSH_RATE: Rate = Rate::new((0, MOST_CRUSH), 0, (3, 1_000));

/// `RATE` and `DECAY` at the top of their course: no sample and hold, no
/// envelope.
// A thousand: `From` is not `const`.
const TOP: i32 = COURSE as i32;

/// `DECAY` at the bottom of its course, in microseconds: ten octaves up to
/// two seconds.
const SHORTEST_DECAY_MICROS: u16 = 2_000;

/// `RND RATE` at the bottom of its course that draws, in millihertz: ten
/// octaves up to 51 Hz; the bottom itself draws at each trigger.
const SLOWEST_RANDOM_MILLIHERTZ: u16 = 50;

/// The highest level `RANDOM` draws: 0 to 5 V, a CV's course.
pub const RANDOM_TOP_MV: MilliVolts = 5_000;

/// The names of [`Program::ALL`], in its order.
const ALGO_NAMES: [&str; Program::ALL.len()] = {
    let mut names = [""; Program::ALL.len()];
    let mut index = 0;
    while index < names.len() {
        names[index] = Program::ALL[index].name();
        index += 1;
    }
    names
};

/// The names of `BYTE`'s formulas.
const FORMULA_NAMES: [&str; FORMULAS as usize] = ["1", "2", "3", "4", "5", "6", "7", "8"];

/// The names of [`Mode::ALL`], in its order.
const FILTER_NAMES: [&str; Mode::ALL.len()] = [
    Mode::ALL[0].name(),
    Mode::ALL[1].name(),
    Mode::ALL[2].name(),
    Mode::ALL[3].name(),
];

/// A frequency, a cutoff, a time or a rate named `name`, in hundredths of
/// an octave, a detent a tenth of one, that takes an input.
// A thousand at most: `From` is not `const`.
const fn octaves(name: &'static str) -> ParamSpec {
    ParamSpec::number(name, (0, COURSE as i32), 10, 2, Unit::Octaves).assignable()
}

/// What `ENTROPIC` is set by (journal/D-043): one per [`Setting`].
/// Frequencies, cutoffs, times and rates in hundredths of an octave above
/// their lowest, read as octaves; amounts in thousandths, read as percent;
/// names by their index; the level in millivolts, read as volts.
pub const PARAM_SPECS: [ParamSpec; 18] = [
    ParamSpec::choice("ALGO", &ALGO_NAMES),
    octaves("FREQ"),
    amount::spec("SHAPE"),
    octaves("DENSITY"),
    ParamSpec::number("SLOPE", (-STEEPEST, STEEPEST), 5, 1, Unit::None).assignable(),
    octaves("RATE"),
    amount::spec("DIST"),
    amount::spec("WIDTH"),
    amount::spec("SUSTAIN"),
    ParamSpec::choice("FORMULA", &FORMULA_NAMES),
    ParamSpec::choice("FILTER", &FILTER_NAMES),
    octaves("CUTOFF"),
    amount::spec("RESO"),
    ParamSpec::number("CRUSH", (0, MOST_CRUSH), 1, 0, Unit::None).assignable(),
    octaves("DECAY"),
    LEVEL_SPEC,
    octaves("LOOP"),
    octaves("RND RATE"),
];

/// What the lane plays once its inputs moved its settings: its frequency
/// (the grit's density, the colour's rate) and its cutoff, in hertz; the
/// level `RANDOM` holds.
pub const OBSERVABLES: [ParamSpec; 3] = [
    ParamSpec::number("FREQ NOW", (0, 20_000_000), 1, 3, Unit::Hertz),
    ParamSpec::number("CUTOFF NOW", (0, 20_000_000), 1, 3, Unit::Hertz),
    ParamSpec::number("RANDOM NOW", (0, RANDOM_TOP_MV), 1, 3, Unit::Volts),
];

/// The panel's value of each setting at start: a cluster at 160 Hz, half
/// detuned, unfiltered, uncrushed, no envelope, 1.5 V, no loop; when
/// picked, the grit at 1.3 kHz, the colour white and not held, uniform
/// draws, a third of `BAND`'s width, half of `METAL`'s sustain, the first
/// formula; the filter, once on, nearly open with a little resonance;
/// `RANDOM` at 3.2 Hz.
const DEFAULTS: [i32; 18] = [
    0, 400, 500, 700, 0, TOP, 0, 300, 500, 0, // source
    0, 900, 200, 0, // filter
    TOP, 1_500, 0, 600, // envelope, level, loop, random
];

/// The first page's rows, by kind of algorithm: `ALGO` and what it takes.
const BANK_ROWS: [Setting; 3] = [Setting::Algo, Setting::Frequency, Setting::Shape];
const GRIT_ROWS: [Setting; 3] = [Setting::Algo, Setting::Density, Setting::Dist];
const COLOR_ROWS: [Setting; 4] = [Setting::Algo, Setting::Slope, Setting::Rate, Setting::Dist];
const BAND_ROWS: [Setting; 3] = [Setting::Algo, Setting::Frequency, Setting::Width];
const METAL_ROWS: [Setting; 4] = [
    Setting::Algo,
    Setting::Frequency,
    Setting::Shape,
    Setting::Sustain,
];
const VELVET_ROWS: [Setting; 2] = [Setting::Algo, Setting::Density];
const BYTE_ROWS: [Setting; 3] = [Setting::Algo, Setting::Frequency, Setting::Formula];

/// The second page: the filter and the crush. Never moved up to the first
/// page, even when the algorithm leaves a row free there: it stays where
/// the hand finds it.
const FILTER_ROWS: [Setting; 4] = [
    Setting::Filter,
    Setting::Cutoff,
    Setting::Resonance,
    Setting::Crush,
];

/// The third page: the envelope, the level, the loop, `RANDOM`'s rate.
const OUTPUT_ROWS: [Setting; 4] = [
    Setting::Decay,
    Setting::Level,
    Setting::Loop,
    Setting::RandomRate,
];

/// Pages of settings: the algorithm, the filter, the output.
const PAGES: usize = 3;

/// The most rows a page has: the picture takes the rest of the screen.
pub const PAGE_ROWS: usize = 4;

/// Right edge of a setting's value, left of the input's name.
const VALUE_RIGHT: i32 = 98;

/// The noise on A at start, `RANDOM` on B. The noise is rendered at the
/// audio rate, nothing another instance's assignment could read; `RANDOM`
/// is a level held a tick, which can be (journal/D-048). Routed nowhere,
/// the noise is not computed (journal/D-046).
const PORTS: [Port; 2] = [Port::audio("OUT"), Port::cv("RANDOM")];

/// `TRIG` reads `TR1` at start.
const INPUTS: [InputPort; 1] = [InputPort::new("TRIG", InputKind::Trigger, 0)];

/// A noise through a filter, its picture, and a random level.
#[derive(Debug, Clone)]
pub struct EntropicApp {
    /// The setting the right encoder changes.
    selected: Setting,
    /// The panel's value of each setting, in [`Setting::ALL`]'s order,
    /// names by their index.
    values: [i32; 18],
    /// The submenu of a setting's input; the inputs themselves are the
    /// host's (journal/D-056).
    assign_menu: AssignMenu,
    /// Whether the noise reaches a jack: otherwise it is neither prepared
    /// nor rendered.
    routed: bool,
    /// Whether `TRIG` was high on the last tick, and the triggers counted.
    triggered: bool,
    strike: u8,
    /// `RANDOM`'s draws.
    random: Random,
    /// The lane, played again for the picture.
    preview: Preview,
}

/// `RANDOM`: its random state, the level it holds, and the time since its
/// last draw, in millionths of a cycle of its rate.
#[derive(Debug, Clone, Copy)]
struct Random {
    state: u32,
    level: MilliVolts,
    phase: u64,
}

impl Random {
    /// The draws a tick makes at most: a bound on the time `follow` takes,
    /// whatever a tick lasted.
    const MOST_DRAWS: u64 = 64;

    /// Nothing drawn yet: 0 V.
    const NEW: Self = Self {
        state: 0x6A09_E667,
        level: 0,
        phase: 0,
    };

    /// A new level, from 0 V to [`RANDOM_TOP_MV`].
    fn draw(&mut self) {
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.state = x;
        let level = (u64::from(x >> 8) * u64::from(RANDOM_TOP_MV.unsigned_abs())) >> 24;
        self.level = MilliVolts::try_from(level).unwrap_or(0);
    }

    /// Lets `elapsed_micros` pass at `millihertz`, drawing as many times as
    /// the cycles it completes: the levels are the same whatever a
    /// backend's tick, up to [`Self::MOST_DRAWS`] cycles a tick (a second
    /// and more at the fastest rate), beyond which a stalled tick skips
    /// the rest.
    fn follow(&mut self, millihertz: u32, elapsed_micros: u32) {
        const CYCLE: u64 = 1_000_000_000;
        self.phase += u64::from(millihertz) * u64::from(elapsed_micros);
        // Most ticks complete no cycle: no 64-bit division then.
        if self.phase < CYCLE {
            return;
        }
        let cycles = self.phase / CYCLE;
        self.phase %= CYCLE;
        for _ in 0..cycles.min(Self::MOST_DRAWS) {
            self.draw();
        }
    }
}

/// A copy of the lane, at [`PREVIEW_RATE_HZ`], and what it shows.
#[derive(Debug, Clone)]
struct Preview {
    /// The lane it plays, once it has played one.
    shown: Option<Lane>,
    coefficients: LaneCoefficients,
    voice: LaneVoice,
    analysis: Analysis<BINS>,
}

/// Samples of the picture's lane a tick: two thirds of the module's rate,
/// enough for the bands to settle, the same on every backend.
const PREVIEW_SAMPLES: usize = 32;

impl Preview {
    /// Nothing played yet.
    const NEW: Self = Self {
        shown: None,
        coefficients: LaneCoefficients::SILENT,
        voice: LaneVoice::new(0x2545_F491),
        analysis: Analysis::NEW,
    };

    /// Plays [`PREVIEW_SAMPLES`] of `lane` into the picture: a lane changed
    /// is prepared again, another algorithm starts the picture afresh.
    fn follow(&mut self, lane: Lane) {
        if self.shown.map(|shown| shown.program) != Some(lane.program) {
            self.analysis.clear();
        }
        if self.shown != Some(lane) {
            self.coefficients = lane.coefficients(PREVIEW_RATE_HZ);
            self.voice.apply(&self.coefficients);
            self.shown = Some(lane);
        }
        for _ in 0..PREVIEW_SAMPLES {
            let sample = self.voice.next(&self.coefficients);
            self.analysis.feed(sample);
        }
        self.analysis.settle();
    }
}

/// The settings the screen shows, page after page: at most every one, kept
/// without the heap.
#[derive(Debug, Clone, Copy, Default)]
struct Shown {
    settings: [Option<Setting>; Setting::ALL.len()],
    len: usize,
}

impl Shown {
    /// Adds `setting` at the end.
    fn push(&mut self, setting: Setting) {
        if let Some(place) = self.settings.get_mut(self.len) {
            *place = Some(setting);
            self.len += 1;
        }
    }

    /// Where `setting` is in the list, if it is.
    fn position(&self, setting: Setting) -> Option<usize> {
        self.settings[..self.len]
            .iter()
            .position(|shown| *shown == Some(setting))
    }

    /// The setting `index` places along, held at the last.
    fn at(&self, index: usize) -> Setting {
        self.settings
            .get(index.min(self.len.saturating_sub(1)))
            .copied()
            .flatten()
            .unwrap_or(Setting::Algo)
    }
}

impl EntropicApp {
    /// A cluster, unfiltered; the first version's inputs on its cutoff and
    /// its frequency; `RANDOM` drawing at 3.2 Hz.
    #[must_use]
    pub fn new() -> Self {
        fresh::blank(Self::blank).start()
    }

    /// What [`Self::new`] starts from, not yet started, so only to be
    /// started: only [`fresh`] holds the token it takes (journal/D-057).
    pub const fn blank(token: Blank) -> Unstarted<Self> {
        Unstarted::new(
            Self {
                selected: Setting::Algo,
                values: DEFAULTS,
                assign_menu: AssignMenu::new(),
                routed: true,
                triggered: false,
                strike: 0,
                random: Random::NEW,
                preview: Preview::NEW,
            },
            token,
        )
    }

    /// Consumes one snapshot and returns what the outputs carry.
    pub fn update(&mut self, input: &InputSnapshot, assigned: &mut AssignmentsMut<'_>) -> Params {
        self.follow_panel(input, assigned);
        let assigned = &assigned.as_ref();
        self.assign_menu.read(input, assigned);
        let rate = self.played(Setting::RandomRate, assigned);
        let [trigger, ..] = input.triggers;
        if trigger && !self.triggered {
            self.strike = self.strike.wrapping_add(1);
            if rate <= 0 {
                self.random.draw();
            }
        }
        self.triggered = trigger;
        if rate > 0 {
            let millihertz = scaled(u32::from(SLOWEST_RANDOM_MILLIHERTZ), rate);
            self.random.follow(millihertz, input.elapsed_micros);
        }
        self.preview.follow(self.lane(assigned));
        self.params(assigned)
    }

    /// The submenu follows the panel while it is open; otherwise the left
    /// encoder walks the settings shown, the right one changes the selected
    /// one, and its click opens the setting's submenu.
    fn follow_panel(&mut self, input: &InputSnapshot, assigned: &mut AssignmentsMut<'_>) {
        if self
            .assign_menu
            .follow(input, sweep(self.selected), assigned)
        {
            return;
        }
        self.walk(i32::from(input.controls.delta(0)));
        if let (true, Some(slot)) = (
            input.buttons.tapped(Button::RightEncoder),
            self.selected.input_slot(),
        ) {
            self.assign_menu.open(slot);
        }
        let setting = self.selected;
        if let Some(names) = setting.names() {
            // A name is picked by the detents alone, stopping at the ends.
            let detents = i32::from(input.controls.delta(1));
            let last = i32::try_from(names.len() - 1).unwrap_or(0);
            let index = setting as usize;
            self.values[index] = (self.values[index] + detents).clamp(0, last);
        } else {
            let turn = input.turn(1);
            if !turn.is_still() {
                self.change(setting, turn);
            }
        }
    }

    /// Moves the selection `detents` settings along those shown, stopping
    /// at the ends, the list spanning pages (journal/D-069);
    /// a selection the algorithm no longer shows (its setting
    /// changed through the probe) starts again from `ALGO`.
    fn walk(&mut self, detents: i32) {
        let shown = self.shown();
        let at = shown.position(self.selected).unwrap_or(0);
        // Every page holds a row whatever the settings: paged, stopping.
        self.selected = shown.at(Walk::paged(shown.len, PAGES).moved(at, detents));
    }

    /// Every setting the screen shows now, page after page.
    fn shown(&self) -> Shown {
        let mut shown = Shown::default();
        for page in 0..PAGES {
            for &setting in self.rows(page) {
                shown.push(setting);
            }
        }
        shown
    }

    /// The rows of `page`: the algorithm and what it takes; the filter and
    /// the crush; the envelope, the level, the loop and `RANDOM`'s rate.
    #[must_use]
    pub fn rows(&self, page: usize) -> &'static [Setting] {
        match page {
            0 => match self.algo() {
                Program::Grit => &GRIT_ROWS,
                Program::Color => &COLOR_ROWS,
                Program::Band => &BAND_ROWS,
                Program::Metal => &METAL_ROWS,
                Program::Velvet => &VELVET_ROWS,
                Program::Byte => &BYTE_ROWS,
                _ => &BANK_ROWS,
            },
            1 => &FILTER_ROWS,
            _ => &OUTPUT_ROWS,
        }
    }

    /// Turns `setting`, a number, by `turn` (journal/D-059).
    fn change(&mut self, setting: Setting, turn: Turn) {
        let index = setting as usize;
        self.values[index] = PARAM_SPECS[index].turned(self.values[index], turn);
    }

    /// What the outputs carry.
    #[must_use]
    pub fn params(&self, assigned: &Assignments<'_>) -> Params {
        Params::entropic(self.entropic(assigned))
    }

    /// What the voice plays: the lane if it is routed somewhere, its
    /// settings moved by their inputs, the envelope, and `RANDOM`'s level.
    #[must_use]
    pub fn entropic(&self, assigned: &Assignments<'_>) -> Entropic {
        let decay = u16::try_from(self.played(Setting::Decay, assigned)).unwrap_or(COURSE);
        Entropic {
            lane: self.routed.then(|| self.lane(assigned)),
            amplitude: self.played(Setting::Level, assigned),
            strike: self.strike,
            decay,
            random: self.random.level,
        }
    }

    /// The level `RANDOM` holds.
    #[must_use]
    pub const fn random(&self) -> MilliVolts {
        self.random.level
    }

    /// The algorithm picked.
    #[must_use]
    pub fn algo(&self) -> Program {
        usize::try_from(self.value(Setting::Algo))
            .ok()
            .and_then(|index| Program::ALL.get(index))
            .copied()
            .unwrap_or(Program::Cluster)
    }

    /// The lane as it plays, routed or not: each algorithm takes its own
    /// settings for its frequency, its shape and its third dimension.
    #[must_use]
    pub fn lane(&self, assigned: &Assignments<'_>) -> Lane {
        let played = |setting| u16::try_from(self.played(setting, assigned)).unwrap_or(0);
        let program = self.algo();
        let (frequency, shape, extra) = match program {
            Program::Grit => (played(Setting::Density), 0, played(Setting::Dist)),
            Program::Velvet => (played(Setting::Density), 0, 0),
            Program::Color => (
                played(Setting::Rate),
                slope_shape(self.played(Setting::Slope, assigned)),
                played(Setting::Dist),
            ),
            Program::Band => (played(Setting::Frequency), played(Setting::Width), 0),
            Program::Metal => (
                played(Setting::Frequency),
                played(Setting::Shape),
                played(Setting::Sustain),
            ),
            Program::Byte => (played(Setting::Frequency), 0, played(Setting::Formula)),
            _ => (played(Setting::Frequency), played(Setting::Shape), 0),
        };
        Lane {
            program,
            frequency,
            shape,
            extra,
            mode: usize::try_from(self.value(Setting::Filter))
                .ok()
                .and_then(|index| Mode::ALL.get(index))
                .copied()
                .unwrap_or(Mode::Off),
            cutoff: played(Setting::Cutoff),
            resonance: played(Setting::Resonance),
            crush: u8::try_from(self.played(Setting::Crush, assigned)).unwrap_or(0),
            looping: played(Setting::Loop),
        }
    }

    /// The setting the right encoder changes.
    #[must_use]
    pub const fn selected(&self) -> Setting {
        self.selected
    }

    /// The page of settings on screen, from 0: the selected setting's.
    #[must_use]
    pub fn page(&self) -> usize {
        (0..PAGES)
            .find(|&page| self.rows(page).contains(&self.selected))
            .unwrap_or(0)
    }

    /// The panel's value of `setting`, a name by its index.
    #[must_use]
    pub const fn value(&self, setting: Setting) -> i32 {
        self.values[setting as usize]
    }

    /// The input `setting` takes, `None` for a name.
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

    /// The picture of the lane.
    #[must_use]
    pub fn view(&self) -> View<'_> {
        View::new(&self.preview.analysis)
    }

    /// Draws the title, a page of settings and their inputs, the picture
    /// of the lane; the selected setting's input submenu over them while it
    /// is open.
    pub fn render(
        &self,
        frame: &mut FrameBuffer,
        _context: &TickContext,
        assigned: &Assignments<'_>,
    ) {
        frame.clear();
        let lit = TextStyle::lit(&FONT_5X8);
        let right = lit.aligned(Alignment::Right);
        let last = WIDTH_I32 - 1;
        text::draw(
            frame,
            AppId::Entropic.name(),
            Point::new(TITLE_LEFT, 0),
            lit,
        );
        let page = self.page();
        let rows = i32::try_from(PAGE_ROWS).unwrap_or(4);
        scroll_bar(
            frame,
            0,
            ROW_HEIGHT,
            SCROLL_WIDTH,
            rows * ROW_HEIGHT,
            page,
            PAGES,
        );
        for (row, &setting) in (1..).zip(self.rows(page)) {
            let top = row * ROW_HEIGHT;
            text::draw(
                frame,
                setting.label(),
                Point::new(LIST_LEFT + 1, top),
                lit.proportional(),
            );
            // A setting that follows its input has no use for the panel's
            // value: its input stands in its place.
            if !self
                .assign(setting, assigned)
                .is_some_and(|assign| assign.sets())
            {
                let value = value_text(setting, self.value(setting));
                text::draw(frame, value.as_str(), Point::new(VALUE_RIGHT, top), right);
            }
            if let Some(slot) = setting.input_slot() {
                assigned.draw_input(frame, slot, last - 1, top, lit);
            }
            if setting == self.selected {
                row_highlight(frame, top, ROW_HEIGHT, Ink::Invert);
            }
        }
        self.view().draw(frame);
        if self.assign_menu.is_open() {
            self.render_submenu(frame, assigned);
        }
    }

    /// The selected setting's input submenu over the main screen: the
    /// setting, the value played now and where both sit in its course
    /// (journal/D-036).
    fn render_submenu(&self, frame: &mut FrameBuffer, assigned: &Assignments<'_>) {
        let setting = self.selected;
        let played = self.played(setting, assigned);
        let permille = |value| setting.rate().map_or(0, |rate: Rate| rate.permille(value));
        let now = value_text(setting, played);
        let param = Param {
            name: setting.label(),
            now: now.as_str(),
            zero_permille: 0,
            panel_permille: permille(self.value(setting)),
            now_permille: permille(played),
        };
        self.assign_menu.render(frame, &param, assigned);
    }
}

/// `slope`, in tenths of a decibel per octave, as the colour's shape: brown
/// at 0, white at the middle, violet at the top.
fn slope_shape(slope: i32) -> u16 {
    let position =
        (slope.clamp(-STEEPEST, STEEPEST) + STEEPEST) * i32::from(dsp::FULL) / (2 * STEEPEST);
    u16::try_from(position).unwrap_or(0)
}

/// The range of the signal that sweeps `setting` over all its values when
/// it follows its input (journal/D-036); `None` for a name.
#[must_use]
pub fn sweep(setting: Setting) -> Option<(MilliVolts, MilliVolts)> {
    setting.rate().map(Rate::sweep)
}

/// `lowest` times two to the `position` hundredths of an octave, in 16.16:
/// what the voice computes in `f32`, here for the screen, the probe and
/// `RANDOM`'s clock.
fn scaled(lowest: u32, position: i32) -> u32 {
    let position = i64::from(position.clamp(0, TOP));
    let octaves = position * i64::from(fixed::ONE) / i64::from(UNITS_PER_OCTAVE);
    let value = i64::from(lowest) * fixed::exp2(octaves) / i64::from(fixed::ONE);
    u32::try_from(value).unwrap_or(u32::MAX)
}

/// The frequency `position` hundredths of an octave above `lowest_hz`, in
/// millihertz.
#[must_use]
pub fn millihertz(lowest_hz: u16, position: i32) -> u32 {
    scaled(u32::from(lowest_hz) * 1_000, position)
}

/// `value` of `setting` as the screen shows it.
fn value_text(setting: Setting, value: i32) -> TextBuf<16> {
    let mut line = TextBuf::<16>::new();
    if let Some(names) = setting.names() {
        let name = usize::try_from(value)
            .ok()
            .and_then(|index| names.get(index))
            .copied()
            .unwrap_or("?");
        let _ = write!(line, "{name}");
        return line;
    }
    match setting {
        Setting::Frequency | Setting::Density => {
            write_hertz(&mut line, millihertz(LOWEST_FREQUENCY_HZ, value));
        }
        Setting::Rate | Setting::Decay if value >= TOP => {
            let _ = write!(line, "OFF");
        }
        Setting::Loop | Setting::Crush if value <= 0 => {
            let _ = write!(line, "OFF");
        }
        Setting::RandomRate if value <= 0 => {
            let _ = write!(line, "TRIG");
        }
        Setting::Cutoff | Setting::Rate => {
            write_hertz(&mut line, millihertz(LOWEST_CUTOFF_HZ, value));
        }
        Setting::Loop => write_hertz(&mut line, millihertz(LOWEST_FREQUENCY_HZ, value)),
        Setting::RandomRate => {
            write_hertz(
                &mut line,
                scaled(u32::from(SLOWEST_RANDOM_MILLIHERTZ), value),
            );
        }
        Setting::Decay => write_time(&mut line, scaled(u32::from(SHORTEST_DECAY_MICROS), value)),
        Setting::Crush => {
            let _ = write!(line, "{}BIT", 16 - value.clamp(0, MOST_CRUSH));
        }
        Setting::Slope => write_named(&mut line, &NAMED_SLOPES, value, write_slope),
        Setting::Dist => write_named(&mut line, &NAMED_DISTS, value, write_percent),
        Setting::Level => return level_text(value),
        _ => write_percent(&mut line, value),
    }
    line
}

/// `value`'s name in `named` where it has one, `write` otherwise.
fn write_named<const N: usize>(
    line: &mut TextBuf<N>,
    named: &[(i32, &str)],
    value: i32,
    write: fn(&mut TextBuf<N>, i32),
) {
    match named.iter().find(|(at, _)| *at == value) {
        Some((_, name)) => {
            let _ = write!(line, "{name}");
        }
        None => write(line, value),
    }
}

/// A slope in tenths of a decibel per octave: `-4.5DB`.
fn write_slope<const N: usize>(line: &mut TextBuf<N>, slope: i32) {
    let sign = if slope < 0 { '-' } else { '+' };
    let tenths = slope.unsigned_abs();
    let _ = write!(line, "{sign}{}.{}DB", tenths / 10, tenths % 10);
}

/// A time in microseconds: `12MS`, `1.2S`.
fn write_time<const N: usize>(line: &mut TextBuf<N>, micros: u32) {
    let millis = (micros + 500) / 1_000;
    let _ = if millis < 1_000 {
        write!(line, "{millis}MS")
    } else {
        let tenths = (millis + 50) / 100;
        write!(line, "{}.{}S", tenths / 10, tenths % 10)
    };
}

/// A frequency in millihertz as the screen shows it: `0.05HZ`, `3.2HZ`,
/// `160HZ`, `1.3KHZ`, `20KHZ`.
fn write_hertz<const N: usize>(line: &mut TextBuf<N>, millihertz: u32) {
    let hertz = (millihertz + 500) / 1_000;
    let _ = if millihertz < 1_000 {
        write!(line, "0.{:02}HZ", (millihertz + 5) / 10)
    } else if millihertz < 10_000 {
        let tenths = (millihertz + 50) / 100;
        write!(line, "{}.{}HZ", tenths / 10, tenths % 10)
    } else if hertz < 1_000 {
        write!(line, "{hertz}HZ")
    } else if hertz < 10_000 {
        let tenths = (hertz + 50) / 100;
        write!(line, "{}.{}KHZ", tenths / 10, tenths % 10)
    } else {
        write!(line, "{}KHZ", (hertz + 500) / 1_000)
    };
}

impl App for EntropicApp {
    /// Nothing computed at start: the picture's lane is prepared at the
    /// first tick, as at every change.
    fn start(&mut self, _: &Blank) {}

    /// Keeps the setting the panel picked during a freeze and the input
    /// submenu as it was left (journal/D-049); the values came through the
    /// parameter model. The picture, the envelope and `RANDOM` stay the
    /// live one's.
    fn adopt(&mut self, edited: &dyn core::any::Any) {
        if let Some(edited) = edited.downcast_ref::<Self>() {
            self.selected = edited.selected;
            self.assign_menu = edited.assign_menu;
        }
    }

    fn id(&self) -> AppId {
        AppId::Entropic
    }

    fn param_specs(&self) -> &'static [ParamSpec] {
        &PARAM_SPECS
    }

    /// Whether the algorithm picked takes setting `index`: what its first
    /// page shows; the filter's and the output's always.
    fn param_active(&self, index: usize) -> bool {
        Setting::ALL
            .get(index)
            .is_some_and(|&setting| self.shown().position(setting).is_some())
    }

    fn get(&self, index: usize) -> Option<ParamValue> {
        let setting = *Setting::ALL.get(index)?;
        let value = self.values[index];
        Some(if setting.names().is_some() {
            ParamValue::Choice(u8::try_from(value).unwrap_or(0))
        } else {
            ParamValue::Number(value)
        })
    }

    fn set(&mut self, index: usize, value: ParamValue) -> Result<ParamValue, Refused> {
        let spec = PARAM_SPECS.get(index).ok_or(Refused::NoSuch)?;
        match spec.check(value)? {
            ParamValue::Number(number) => self.values[index] = number,
            ParamValue::Choice(choice) => self.values[index] = i32::from(choice),
            ParamValue::Toggle(_) => {}
        }
        self.get(index).ok_or(Refused::NoSuch)
    }

    fn observables(&self) -> &'static [ParamSpec] {
        &OBSERVABLES
    }

    fn observe(&self, index: usize, assigned: &Assignments<'_>) -> Option<ParamValue> {
        let value = match index {
            0 => {
                let lowest = if self.algo() == Program::Color {
                    LOWEST_CUTOFF_HZ
                } else {
                    LOWEST_FREQUENCY_HZ
                };
                let millihertz = millihertz(lowest, i32::from(self.lane(assigned).frequency));
                i32::try_from(millihertz).unwrap_or(i32::MAX)
            }
            1 => {
                let cutoff = millihertz(LOWEST_CUTOFF_HZ, self.played(Setting::Cutoff, assigned));
                i32::try_from(cutoff).unwrap_or(i32::MAX)
            }
            2 => self.random.level,
            _ => return None,
        };
        Some(ParamValue::Number(value))
    }

    fn assign_sweep(&self, index: usize) -> Option<(MilliVolts, MilliVolts)> {
        sweep(*Setting::ALL.get(index)?)
    }

    fn output_ports(&self) -> &'static [Port] {
        &PORTS
    }

    fn input_ports(&self) -> &'static [InputPort] {
        &INPUTS
    }

    fn set_routed(&mut self, routed: [bool; CV_CHANNELS]) {
        self.routed = routed[0];
    }

    fn update(&mut self, input: &InputSnapshot, assigned: &mut AssignmentsMut<'_>) -> Params {
        EntropicApp::update(self, input, assigned)
    }

    fn render(
        &self,
        frame: &mut FrameBuffer,
        context: &TickContext,
        assigned: &Assignments<'_>,
        _cache: &mut RenderCache,
    ) {
        EntropicApp::render(self, frame, context, assigned);
    }
}

impl Default for EntropicApp {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests;
