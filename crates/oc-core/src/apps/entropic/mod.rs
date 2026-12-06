//! The `ENTROPIC` applet (journal/D-061): a noise in the manner of a noise
//! plethora, its DSP in [`dsp`], reaching the outputs as a generator
//! ([`generator`], journal/D-044).
//!
//! One lane on one port, `OUT` (A at start): an algorithm (`ALGO`) picked
//! among twelve ([`Program::ALL`]), then a multimode filter. The ten of the
//! bank take a frequency (a pitch, a clock rate or a density, 10 Hz to
//! 10 kHz) and a shape, the grit a density, the colour a slope (`SLOPE`,
//! brown to violet, named where a colour is) and a sample-and-hold rate
//! (`RATE`, 20 Hz to 20 kHz, `OFF` at the top): the first page shows the
//! algorithm and, under it, only the settings it takes. The second page is
//! the filter, `OFF` at start, or low-, band- or high-pass, its cutoff from
//! 20 Hz to 20 kHz, its resonance up to a whistle; the third the level. Three rows at most a page, so that the picture under them is
//! tall (revision of 2026-12-06 of journal/D-061).
//!
//! The left encoder walks the settings shown, the right one changes the
//! selected one, and its click opens its input submenu (journal/D-036).
//! Frequencies, density and cutoff follow their input at one volt per
//! octave; at start, `CV1` raises `CUTOFF` and `CV2` `FREQ`.
//!
//! Under the settings, the lane is drawn as it sounds: its spectrum in
//! bands half an octave apart, and the distribution of its levels beside it
//! ([`view`]). The applet runs a copy of the lane for the picture, at a
//! fixed rate, a few dozen samples a tick.

pub mod dsp;
pub mod generator;
pub mod view;

use core::fmt::Write as _;

use self::dsp::analysis::PREVIEW_RATE_HZ;
use self::dsp::{
    Analysis, COURSE, Entropic, LOWEST_CUTOFF_HZ, LOWEST_FREQUENCY_HZ, Lane, LaneCoefficients,
    LaneVoice, Mode, Program, UNITS_PER_OCTAVE,
};
use crate::acceleration::Turn;
use crate::apps::common::amount::{self, write_percent};
use crate::apps::common::level::{LEVEL_RATE, LEVEL_SPEC, level_text};
use crate::apps::fresh::{self, Blank, Unstarted};
use crate::apps::param::{ParamSpec, ParamValue, Refused, Unit};
use crate::apps::sound::Params;
use crate::apps::{App, AppId, InputSnapshot, Port, TickContext};
use crate::fixed;
use crate::fmt::TextBuf;
use crate::framebuffer::{FrameBuffer, ROW_HEIGHT, WIDTH_I32};
use crate::gfx::controls::{LIST_LEFT, SCROLL_WIDTH, TITLE_LEFT, row_highlight, scroll_bar};
use crate::gfx::{Ink, Point};
use crate::modulation::editor::Param;
use crate::modulation::pool::{AssignMenu, Assignments, AssignmentsMut};
use crate::modulation::{Assign, AssignLine, Rate, Source};
use crate::platform::{Button, CV_CHANNELS, CvChannel, MilliVolts};
use crate::text::fonts::FONT_5X8;
use crate::text::{self, Alignment, TextStyle};

use self::view::{BINS, View};

/// One setting of the applet, in the order of the screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Setting {
    /// The algorithm, one of [`Program::ALL`].
    Algo,
    /// A bank program's frequency.
    Frequency,
    /// A bank program's shape, its second dimension.
    Shape,
    /// The grit's density.
    Density,
    /// The colour's slope, in tenths of a decibel per octave.
    Slope,
    /// The colour's sample-and-hold rate, `OFF` at the top.
    Rate,
    /// The filter's mode, one of [`Mode::ALL`].
    Filter,
    /// The filter's cutoff.
    Cutoff,
    /// The filter's resonance.
    Resonance,
    /// The peak level.
    Level,
}

impl Setting {
    /// Every setting, top to bottom.
    pub const ALL: [Self; 10] = [
        Self::Algo,
        Self::Frequency,
        Self::Shape,
        Self::Density,
        Self::Slope,
        Self::Rate,
        Self::Filter,
        Self::Cutoff,
        Self::Resonance,
        Self::Level,
    ];

    /// Its name, on screen and for the probe and the patch file.
    #[must_use]
    pub const fn label(self) -> &'static str {
        PARAM_SPECS[self as usize].name
    }

    /// Where this setting's input is kept, its rank among the assignable
    /// parameters (journal/D-045): every number; neither the algorithm nor
    /// the filter's mode, which are names.
    const fn input_slot(self) -> Option<usize> {
        let slot = match self {
            Self::Algo | Self::Filter => return None,
            Self::Frequency => 0,
            Self::Shape => 1,
            Self::Density => 2,
            Self::Slope => 3,
            Self::Rate => 4,
            Self::Cutoff => 5,
            Self::Resonance => 6,
            Self::Level => 7,
        };
        Some(slot)
    }

    /// How an input moves it; `None` for a name.
    const fn rate(self) -> Option<Rate> {
        match self {
            Self::Algo | Self::Filter => None,
            Self::Frequency | Self::Density | Self::Rate | Self::Cutoff => Some(OCTAVE_RATE),
            Self::Slope => Some(SLOPE_RATE),
            Self::Shape | Self::Resonance => Some(amount::RATE),
            Self::Level => Some(LEVEL_RATE),
        }
    }

    /// The names it picks from, if it is a name.
    const fn names(self) -> Option<&'static [&'static str]> {
        match self {
            Self::Algo => Some(&ALGO_NAMES),
            Self::Filter => Some(&FILTER_NAMES),
            _ => None,
        }
    }
}

/// How an input moves a frequency, a density or a cutoff: one volt an
/// octave, a hundredth of an octave its unit.
// A hundred, a thousand: `From` is not `const`.
#[allow(clippy::cast_lossless)]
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

/// How an input moves the slope: 3 dB an octave a volt, white at 0 V, brown
/// to violet over -2 to +2 V.
const SLOPE_RATE: Rate = Rate::new((-STEEPEST, STEEPEST), 0, (30, 1_000));

/// `RATE` at the top of its course: no sample and hold.
// A thousand.
#[allow(clippy::cast_lossless)]
const RATE_OFF: i32 = COURSE as i32;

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

/// The names of [`Mode::ALL`], in its order.
const FILTER_NAMES: [&str; Mode::ALL.len()] = [
    Mode::ALL[0].name(),
    Mode::ALL[1].name(),
    Mode::ALL[2].name(),
    Mode::ALL[3].name(),
];

/// A frequency or a cutoff named `name`, in hundredths of an octave, a
/// detent a tenth of one, that takes an input.
// A thousand at most.
#[allow(clippy::cast_lossless)]
const fn octaves(name: &'static str) -> ParamSpec {
    ParamSpec::number(name, (0, COURSE as i32), 10, 2, Unit::Octaves).assignable()
}

/// What `ENTROPIC` is set by (journal/D-043), in the order of the screen:
/// one per [`Setting`]. Frequencies and cutoffs in hundredths of an octave
/// above their lowest, read as octaves; amounts in thousandths, read as
/// percent; names by their index; the level in millivolts, read as volts.
pub const PARAM_SPECS: [ParamSpec; 10] = [
    ParamSpec::choice("ALGO", &ALGO_NAMES),
    octaves("FREQ"),
    amount::spec("SHAPE"),
    octaves("DENSITY"),
    ParamSpec::number("SLOPE", (-STEEPEST, STEEPEST), 5, 1, Unit::None).assignable(),
    octaves("RATE"),
    ParamSpec::choice("FILTER", &FILTER_NAMES),
    octaves("CUTOFF"),
    amount::spec("RESO"),
    LEVEL_SPEC,
];

/// What the lane plays once its inputs moved its settings: its frequency
/// (the grit's density, the colour's rate) and its cutoff, in hertz.
pub const OBSERVABLES: [ParamSpec; 2] = [
    ParamSpec::number("FREQ NOW", (0, 20_000_000), 1, 3, Unit::Hertz),
    ParamSpec::number("CUTOFF NOW", (0, 20_000_000), 1, 3, Unit::Hertz),
];

/// What each setting takes at start: the first version's fixed inputs on
/// its generator, each added at one volt per octave (journal/D-061).
const DEFAULT_ASSIGNS: [(usize, Assign); 2] =
    [(5, jack(CvChannel::One)), (0, jack(CvChannel::Two))];

/// `channel` added to a setting.
const fn jack(channel: CvChannel) -> Assign {
    Assign {
        input: Some(Source::Jack(channel)),
        ..Assign::NONE
    }
}

/// The panel's value of each setting at start: a cluster at 160 Hz, half
/// detuned, unfiltered, 1.5 V; when picked, the grit at 1.3 kHz, the colour
/// white and not held; the filter, once on, nearly open with a little
/// resonance.
const DEFAULTS: [i32; 10] = [0, 400, 500, 700, 0, RATE_OFF, 0, 900, 200, 1_500];

/// The first page's rows, by kind of algorithm: `ALGO` and what it takes.
const BANK_ROWS: [Setting; 3] = [Setting::Algo, Setting::Frequency, Setting::Shape];
const GRIT_ROWS: [Setting; 2] = [Setting::Algo, Setting::Density];
const COLOR_ROWS: [Setting; 3] = [Setting::Algo, Setting::Slope, Setting::Rate];

/// The filter's page and the level's.
const FILTER_ROWS: [Setting; 3] = [Setting::Filter, Setting::Cutoff, Setting::Resonance];
const LEVEL_ROWS: [Setting; 1] = [Setting::Level];

/// Pages of settings: the algorithm, the filter, the level.
const PAGES: usize = 3;

/// The most rows a page has: the picture takes the rest of the screen.
pub const PAGE_ROWS: usize = 3;

/// Right edge of a setting's value, left of the input's name.
const VALUE_RIGHT: i32 = 98;

/// The lane, on A at start; a route may turn it off, which stops computing
/// it (journal/D-046). Rendered at the audio rate: nothing another
/// instance's assignment could read (journal/D-048).
const PORTS: [Port; 1] = [Port::audio("OUT")];

/// A noise through a filter, and its picture.
#[derive(Debug, Clone)]
pub struct EntropicApp {
    /// The setting the right encoder changes.
    selected: Setting,
    /// The panel's value of each setting, in [`Setting::ALL`]'s order,
    /// names by their index.
    values: [i32; 10],
    /// The submenu of a setting's input; the inputs themselves are the
    /// host's (journal/D-056).
    assign_menu: AssignMenu,
    /// Whether the lane reaches a jack: otherwise it is neither prepared
    /// nor rendered.
    routed: bool,
    /// The lane, played again for the picture.
    preview: Preview,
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
    /// A cluster through a low-pass nearly open; the first version's
    /// inputs on its cutoff and its frequency.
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
    /// at the ends; a selection the algorithm no longer shows (its setting
    /// changed through the probe) starts again from `ALGO`.
    fn walk(&mut self, detents: i32) {
        let shown = self.shown();
        let at = shown.position(self.selected).unwrap_or(0);
        let to = i32::try_from(at)
            .unwrap_or(0)
            .saturating_add(detents)
            .max(0);
        self.selected = shown.at(usize::try_from(to).unwrap_or(0));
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

    /// The rows of `page`: the algorithm and what it takes, the filter, the
    /// level.
    #[must_use]
    pub fn rows(&self, page: usize) -> &'static [Setting] {
        match page {
            0 => match self.algo() {
                Program::Grit => &GRIT_ROWS,
                Program::Color => &COLOR_ROWS,
                _ => &BANK_ROWS,
            },
            1 => &FILTER_ROWS,
            _ => &LEVEL_ROWS,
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
    /// settings moved by their inputs.
    #[must_use]
    pub fn entropic(&self, assigned: &Assignments<'_>) -> Entropic {
        Entropic {
            lane: self.routed.then(|| self.lane(assigned)),
            amplitude: self.played(Setting::Level, assigned),
        }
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

    /// The lane as it plays, routed or not: the grit takes `DENSITY` for
    /// its frequency, the colour `RATE`, and its `SLOPE` for its shape.
    #[must_use]
    pub fn lane(&self, assigned: &Assignments<'_>) -> Lane {
        let played = |setting| u16::try_from(self.played(setting, assigned)).unwrap_or(0);
        let program = self.algo();
        let (frequency, shape) = match program {
            Program::Grit => (played(Setting::Density), 0),
            Program::Color => (
                played(Setting::Rate),
                slope_shape(self.played(Setting::Slope, assigned)),
            ),
            _ => (played(Setting::Frequency), played(Setting::Shape)),
        };
        Lane {
            program,
            frequency,
            shape,
            mode: usize::try_from(self.value(Setting::Filter))
                .ok()
                .and_then(|index| Mode::ALL.get(index))
                .copied()
                .unwrap_or(Mode::LowPass),
            cutoff: played(Setting::Cutoff),
            resonance: played(Setting::Resonance),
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
    /// is open. Off the first page, the title names the algorithm the
    /// picture shows.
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
        if page != 0 {
            text::draw(frame, self.algo().name(), Point::new(last - 1, 0), right);
        }
        let rows = i32::try_from(PAGE_ROWS).unwrap_or(3);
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
            text::draw(frame, setting.label(), Point::new(LIST_LEFT + 1, top), lit);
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

/// The frequency `position` hundredths of an octave above `lowest_hz`, in
/// millihertz: what the voice computes in `f32`, here in 16.16 for the
/// screen and the probe.
#[must_use]
pub fn millihertz(lowest_hz: u16, position: i32) -> u32 {
    let position = i64::from(position.clamp(0, i32::from(COURSE)));
    let octaves = position * i64::from(fixed::ONE) / i64::from(UNITS_PER_OCTAVE);
    let millihertz = i64::from(lowest_hz) * 1_000 * fixed::exp2(octaves) / i64::from(fixed::ONE);
    u32::try_from(millihertz).unwrap_or(u32::MAX)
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
        Setting::Rate if value >= RATE_OFF => {
            let _ = write!(line, "OFF");
        }
        Setting::Cutoff | Setting::Rate => {
            write_hertz(&mut line, millihertz(LOWEST_CUTOFF_HZ, value));
        }
        Setting::Slope => write_slope(&mut line, value),
        Setting::Level => return level_text(value),
        _ => write_percent(&mut line, value),
    }
    line
}

/// A slope in tenths of a decibel per octave as the screen shows it: the
/// colour's name where it has one, `-4.5DB` otherwise.
fn write_slope<const N: usize>(line: &mut TextBuf<N>, slope: i32) {
    if let Some((_, name)) = NAMED_SLOPES.iter().find(|(named, _)| *named == slope) {
        let _ = write!(line, "{name}");
        return;
    }
    let sign = if slope < 0 { '-' } else { '+' };
    let tenths = slope.unsigned_abs();
    let _ = write!(line, "{sign}{}.{}DB", tenths / 10, tenths % 10);
}

/// A frequency in millihertz as the screen shows it: `160HZ`, `1.3KHZ`,
/// `20KHZ`.
fn write_hertz<const N: usize>(line: &mut TextBuf<N>, millihertz: u32) {
    let hertz = (millihertz + 500) / 1_000;
    let _ = if hertz < 1_000 {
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
    /// parameter model. The picture stays the live one's.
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

    /// Whether the algorithm picked takes setting `index`: `FREQ` and
    /// `SHAPE` a program of the bank, `DENSITY` the grit, `SLOPE` and
    /// `RATE` the colour.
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
        let millihertz = match index {
            0 => {
                let lowest = if self.algo() == Program::Color {
                    LOWEST_CUTOFF_HZ
                } else {
                    LOWEST_FREQUENCY_HZ
                };
                millihertz(lowest, i32::from(self.lane(assigned).frequency))
            }
            1 => millihertz(LOWEST_CUTOFF_HZ, self.played(Setting::Cutoff, assigned)),
            _ => return None,
        };
        Some(ParamValue::Number(
            i32::try_from(millihertz).unwrap_or(i32::MAX),
        ))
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

    fn set_routed(&mut self, routed: [bool; CV_CHANNELS]) {
        self.routed = routed[0];
    }

    fn update(&mut self, input: &InputSnapshot, assigned: &mut AssignmentsMut<'_>) -> Params {
        EntropicApp::update(self, input, assigned)
    }

    fn render(&self, frame: &mut FrameBuffer, context: &TickContext, assigned: &Assignments<'_>) {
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
