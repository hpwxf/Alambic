//! The `ENTROPIC` applet (journal/D-061): noises in the manner of a noise
//! plethora, its DSP in [`dsp`], reaching the outputs as a generator
//! ([`generator`], journal/D-044).
//!
//! Three lanes, each an output port the routing page sends to a jack or
//! nowhere (journal/D-046): `NOISE` plays one of ten programs
//! ([`Program::BANK`]), set by a frequency (a pitch, a clock rate or a
//! density, 10 Hz to 10 kHz) and a shape (the program's second dimension);
//! `GRIT` plays impulses of random sign and level at a density; `COLOR` a
//! white, pink, brown, blue or violet noise. `NOISE` and `GRIT` go each
//! through its own filter, low-, band- or high-pass, its cutoff from 20 Hz
//! to 20 kHz, its resonance up to a whistle; one `LEVEL` sets all three.
//! A second generator like `NOISE` was dropped (revision of 2026-12-06 of
//! journal/D-061): a second instance of the applet gives one.
//!
//! The left encoder picks a setting, the pages following the lanes; the
//! right one changes it, and its click opens the setting's input submenu
//! (journal/D-036). Every frequency, density and cutoff follows its input
//! at one volt per octave; at start, `CV1` raises `CUTOFF` and `CV2`
//! `FREQ`, as the first version's fixed inputs did.
//!
//! Under the settings, the lane of the page is drawn as it sounds: its
//! spectrum in bands half an octave apart, and the distribution of its
//! levels beside it ([`view`]). The applet runs a copy of that lane for the
//! picture, at a fixed rate, a few dozen samples a tick.

pub mod dsp;
pub mod generator;
pub mod view;

use core::fmt::Write as _;

use self::dsp::analysis::PREVIEW_RATE_HZ;
use self::dsp::{
    Analysis, COURSE, Entropic, LANES, LOWEST_CUTOFF_HZ, LOWEST_FREQUENCY_HZ, Lane,
    LaneCoefficients, LaneVoice, Mode, Program, UNITS_PER_OCTAVE,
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

/// What a setting sets on its lane.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Knob {
    /// The program, one of [`Program::BANK`].
    Program,
    /// The frequency, or the grit's density.
    Frequency,
    /// The program's second dimension.
    Shape,
    /// The filter's mode, one of [`Mode::FILTERS`].
    Filter,
    /// The filter's cutoff.
    Cutoff,
    /// The filter's resonance.
    Resonance,
    /// The noise's colour, one of [`Program::COLORS`].
    Color,
    /// The level of every lane.
    Level,
}

/// The lanes, in the order of the outputs: the generator, the grit, the
/// colour.
const NOISE: usize = 0;
const GRIT: usize = 1;
const COLOR: usize = 2;

/// One setting of the applet, in the order of the screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Setting {
    /// `NOISE`'s program.
    Program,
    /// `NOISE`'s frequency.
    Frequency,
    /// `NOISE`'s shape.
    Shape,
    /// `NOISE`'s filter.
    Filter,
    /// `NOISE`'s cutoff.
    Cutoff,
    /// `NOISE`'s resonance.
    Resonance,
    /// `GRIT`'s density.
    Density,
    /// `GRIT`'s filter.
    GritFilter,
    /// `GRIT`'s cutoff.
    GritCutoff,
    /// `GRIT`'s resonance.
    GritResonance,
    /// `COLOR`'s noise.
    Color,
    /// The level of every lane.
    Level,
}

impl Setting {
    /// Every setting, top to bottom.
    pub const ALL: [Self; 12] = [
        Self::Program,
        Self::Frequency,
        Self::Shape,
        Self::Filter,
        Self::Cutoff,
        Self::Resonance,
        Self::Density,
        Self::GritFilter,
        Self::GritCutoff,
        Self::GritResonance,
        Self::Color,
        Self::Level,
    ];

    /// The lane it sets, and what it sets there; `LEVEL` is `COLOR`'s page.
    #[must_use]
    pub const fn knob(self) -> (usize, Knob) {
        match self {
            Self::Program => (NOISE, Knob::Program),
            Self::Frequency => (NOISE, Knob::Frequency),
            Self::Shape => (NOISE, Knob::Shape),
            Self::Filter => (NOISE, Knob::Filter),
            Self::Cutoff => (NOISE, Knob::Cutoff),
            Self::Resonance => (NOISE, Knob::Resonance),
            Self::Density => (GRIT, Knob::Frequency),
            Self::GritFilter => (GRIT, Knob::Filter),
            Self::GritCutoff => (GRIT, Knob::Cutoff),
            Self::GritResonance => (GRIT, Knob::Resonance),
            Self::Color => (COLOR, Knob::Color),
            Self::Level => (COLOR, Knob::Level),
        }
    }

    /// Its parameter's name, the grit's with its initial first
    /// (`G CUTOFF`): what the probe and the patch file name it by, unique.
    #[must_use]
    pub const fn label(self) -> &'static str {
        PARAM_SPECS[self as usize].name
    }

    /// The name on screen: the parameter's without the grit's initial,
    /// the title naming the lane (`CUTOFF` under `GRIT`), so that the
    /// filter's pages read alike.
    #[must_use]
    pub fn screen_label(self) -> &'static str {
        let name = self.label();
        name.strip_prefix("G ").unwrap_or(name)
    }

    /// Where this setting's input is kept, its rank among the assignable
    /// parameters (journal/D-045): every number; no program, filter or
    /// colour, which are names.
    const fn input_slot(self) -> Option<usize> {
        let slot = match self {
            Self::Program | Self::Filter | Self::GritFilter | Self::Color => return None,
            Self::Frequency => 0,
            Self::Shape => 1,
            Self::Cutoff => 2,
            Self::Resonance => 3,
            Self::Density => 4,
            Self::GritCutoff => 5,
            Self::GritResonance => 6,
            Self::Level => 7,
        };
        Some(slot)
    }

    /// How an input moves it; `None` for a name.
    const fn rate(self) -> Option<Rate> {
        if self.input_slot().is_none() {
            return None;
        }
        Some(match self.knob().1 {
            Knob::Frequency | Knob::Cutoff => OCTAVE_RATE,
            Knob::Level => LEVEL_RATE,
            _ => amount::RATE,
        })
    }

    /// The names it picks from, if it is a name.
    const fn names(self) -> Option<&'static [&'static str]> {
        match self.knob().1 {
            Knob::Program => Some(&PROGRAM_NAMES),
            Knob::Filter => Some(&FILTER_NAMES),
            Knob::Color => Some(&COLOR_NAMES),
            _ => None,
        }
    }
}

/// How an input moves a frequency, a density or a cutoff: one volt an
/// octave, a hundredth of an octave its unit.
// A hundred, a thousand: `From` is not `const`.
#[allow(clippy::cast_lossless)]
const OCTAVE_RATE: Rate = Rate::new((0, COURSE as i32), 0, (UNITS_PER_OCTAVE as i32, 1_000));

/// The names of [`Program::BANK`], in its order.
const PROGRAM_NAMES: [&str; Program::BANK.len()] = {
    let mut names = [""; Program::BANK.len()];
    let mut index = 0;
    while index < names.len() {
        names[index] = Program::BANK[index].name();
        index += 1;
    }
    names
};

/// The names of [`Mode::FILTERS`], in its order.
const FILTER_NAMES: [&str; Mode::FILTERS.len()] = [
    Mode::FILTERS[0].name(),
    Mode::FILTERS[1].name(),
    Mode::FILTERS[2].name(),
];

/// The names of [`Program::COLORS`], in its order.
const COLOR_NAMES: [&str; Program::COLORS.len()] = {
    let mut names = [""; Program::COLORS.len()];
    let mut index = 0;
    while index < names.len() {
        names[index] = Program::COLORS[index].name();
        index += 1;
    }
    names
};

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
/// The grit's filter takes its initial: the probe and the patch file name a
/// setting by its name, unique in the applet.
pub const PARAM_SPECS: [ParamSpec; 12] = [
    ParamSpec::choice("PROG", &PROGRAM_NAMES),
    octaves("FREQ"),
    amount::spec("SHAPE"),
    ParamSpec::choice("FILTER", &FILTER_NAMES),
    octaves("CUTOFF"),
    amount::spec("RESO"),
    octaves("DENSITY"),
    ParamSpec::choice("G FILTER", &FILTER_NAMES),
    octaves("G CUTOFF"),
    amount::spec("G RESO"),
    ParamSpec::choice("COLOR", &COLOR_NAMES),
    LEVEL_SPEC,
];

/// What each lane plays once its inputs moved its settings: its frequency
/// (or density) and its cutoff, in hertz.
pub const OBSERVABLES: [ParamSpec; 4] = [
    ParamSpec::number("FREQ NOW", (0, 20_000_000), 1, 3, Unit::Hertz),
    ParamSpec::number("CUTOFF NOW", (0, 20_000_000), 1, 3, Unit::Hertz),
    ParamSpec::number("DENSITY NOW", (0, 20_000_000), 1, 3, Unit::Hertz),
    ParamSpec::number("G CUTOFF NOW", (0, 20_000_000), 1, 3, Unit::Hertz),
];

/// What each setting takes at start: the first version's fixed inputs on
/// its first generator, each added at one volt per octave (journal/D-061).
const DEFAULT_ASSIGNS: [(usize, Assign); 2] =
    [(2, jack(CvChannel::One)), (0, jack(CvChannel::Two))];

/// `channel` added to a setting.
const fn jack(channel: CvChannel) -> Assign {
    Assign {
        input: Some(Source::Jack(channel)),
        ..Assign::NONE
    }
}

/// The panel's value of each setting at start: a cluster at 160 Hz on
/// `NOISE`, the grit at 1.3 kHz, each filter nearly open with a little
/// resonance; white on `COLOR`, 1.5 V.
const DEFAULTS: [i32; 12] = [
    0, 400, 500, 0, 900, 200, // NOISE
    700, 0, 900, 200, // GRIT
    0, 1_500, // COLOR, LEVEL
];

/// The pages: the generator's source, then its filter, the grit's on one
/// page, the colour and the level on the last. Each a range of
/// [`Setting::ALL`].
const PAGES: [(usize, usize); 4] = [(0, 3), (3, 6), (6, 10), (10, 12)];

/// The most rows a page has.
const PAGE_ROWS: i32 = 4;

/// Right edge of a setting's value, left of the input's name.
const VALUE_RIGHT: i32 = 98;

/// The three lanes, on A to C by default, D left free; a route may turn
/// any off, which stops computing it (journal/D-046). All rendered at the
/// audio rate: nothing another instance's assignment could read
/// (journal/D-048).
const PORTS: [Port; LANES] = [
    Port::audio("NOISE"),
    Port::audio("GRIT"),
    Port::audio("COLOR"),
];

/// A generator, a grit and a coloured noise, and the picture of the lane on
/// the page.
#[derive(Debug, Clone)]
pub struct EntropicApp {
    selected: usize,
    /// The panel's value of each setting, in [`Setting::ALL`]'s order,
    /// names by their index.
    values: [i32; 12],
    /// The submenu of a setting's input; the inputs themselves are the
    /// host's (journal/D-056).
    assign_menu: AssignMenu,
    /// Which lanes reach a jack: the others are neither prepared nor
    /// rendered.
    routed: [bool; LANES],
    /// The lane on the page, played again for the picture.
    preview: Preview,
}

/// A copy of the lane on the page, at [`PREVIEW_RATE_HZ`], and what it
/// shows.
#[derive(Debug, Clone)]
struct Preview {
    /// The lane it plays, and its index, once it has played one.
    shown: Option<(usize, Lane)>,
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

    /// Plays [`PREVIEW_SAMPLES`] of `lane`, lane `index`, into the picture:
    /// a lane changed is prepared again, another lane starts the picture
    /// afresh.
    fn follow(&mut self, index: usize, lane: Lane) {
        if self.shown.map(|(shown, _)| shown) != Some(index) {
            self.analysis.clear();
        }
        if self.shown != Some((index, lane)) {
            self.coefficients = lane.coefficients(PREVIEW_RATE_HZ);
            self.voice.apply(&self.coefficients);
            self.shown = Some((index, lane));
        }
        for _ in 0..PREVIEW_SAMPLES {
            let sample = self.voice.next(&self.coefficients);
            self.analysis.feed(sample);
        }
        self.analysis.settle();
    }
}

impl EntropicApp {
    /// A cluster, the grit and a white noise, each filter nearly open; the
    /// first version's inputs on the generator.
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
                routed: [true; LANES],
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
        let lane = self.page_lane();
        self.preview.follow(lane, self.lane(lane, assigned));
        self.params(assigned)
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
        let setting = self.selected();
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

    /// What the voice plays: every lane routed somewhere, its settings moved
    /// by their inputs.
    #[must_use]
    pub fn entropic(&self, assigned: &Assignments<'_>) -> Entropic {
        let mut lanes = [None; LANES];
        for (index, (lane, routed)) in lanes.iter_mut().zip(self.routed).enumerate() {
            if routed {
                *lane = Some(self.lane(index, assigned));
            }
        }
        Entropic {
            lanes,
            amplitude: self.played(Setting::Level, assigned),
        }
    }

    /// Lane `index` as it plays, routed or not.
    #[must_use]
    pub fn lane(&self, index: usize, assigned: &Assignments<'_>) -> Lane {
        let played = |setting| u16::try_from(self.played(setting, assigned)).unwrap_or(0);
        let pick = |setting| usize::try_from(self.value(setting)).unwrap_or(0);
        let filter = |setting| {
            Mode::FILTERS
                .get(pick(setting))
                .copied()
                .unwrap_or(Mode::LowPass)
        };
        match index {
            NOISE => Lane {
                program: Program::BANK
                    .get(pick(Setting::Program))
                    .copied()
                    .unwrap_or(Program::Cluster),
                frequency: played(Setting::Frequency),
                shape: played(Setting::Shape),
                mode: filter(Setting::Filter),
                cutoff: played(Setting::Cutoff),
                resonance: played(Setting::Resonance),
            },
            GRIT => Lane {
                program: Program::Grit,
                frequency: played(Setting::Density),
                shape: 0,
                mode: filter(Setting::GritFilter),
                cutoff: played(Setting::GritCutoff),
                resonance: played(Setting::GritResonance),
            },
            _ => Lane {
                program: Program::COLORS
                    .get(pick(Setting::Color))
                    .copied()
                    .unwrap_or(Program::White),
                frequency: 0,
                shape: 0,
                mode: Mode::Off,
                cutoff: COURSE,
                resonance: 0,
            },
        }
    }

    /// The setting the right encoder changes.
    #[must_use]
    pub const fn selected(&self) -> Setting {
        Setting::ALL[self.selected]
    }

    /// The page of settings on screen, from 0: the selected setting's.
    #[must_use]
    pub fn page(&self) -> usize {
        PAGES
            .iter()
            .position(|&(first, end)| (first..end).contains(&self.selected))
            .unwrap_or(0)
    }

    /// The lane the page sets, which the picture shows.
    #[must_use]
    pub const fn page_lane(&self) -> usize {
        self.selected().knob().0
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

    /// The picture of the lane on the page.
    #[must_use]
    pub fn view(&self) -> View<'_> {
        View::new(&self.preview.analysis)
    }

    /// Draws the title and the lane on the page, a page of settings and
    /// their inputs, the picture of the lane; the selected setting's input
    /// submenu over them while it is open.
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
        // The lane the page sets and the picture shows.
        let lane = PORTS[self.page_lane()].name;
        text::draw(frame, lane, Point::new(last - 1, 0), right);

        let page = self.page();
        let (first, end) = PAGES[page];
        scroll_bar(
            frame,
            0,
            ROW_HEIGHT,
            SCROLL_WIDTH,
            PAGE_ROWS * ROW_HEIGHT,
            page,
            PAGES.len(),
        );
        for (row, &setting) in (1..).zip(&Setting::ALL[first..end]) {
            let top = row * ROW_HEIGHT;
            let label = setting.screen_label();
            text::draw(frame, label, Point::new(LIST_LEFT + 1, top), lit);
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
            if setting == self.selected() {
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
        let setting = self.selected();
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

    /// What `setting` plays now, in millihertz: a frequency, a density or a
    /// cutoff.
    fn played_millihertz(&self, setting: Setting, assigned: &Assignments<'_>) -> u32 {
        let lowest = match setting.knob().1 {
            Knob::Cutoff => LOWEST_CUTOFF_HZ,
            _ => LOWEST_FREQUENCY_HZ,
        };
        millihertz(lowest, self.played(setting, assigned))
    }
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
    match setting.knob().1 {
        Knob::Frequency => write_hertz(&mut line, millihertz(LOWEST_FREQUENCY_HZ, value)),
        Knob::Cutoff => write_hertz(&mut line, millihertz(LOWEST_CUTOFF_HZ, value)),
        Knob::Level => return level_text(value),
        _ => write_percent(&mut line, value),
    }
    line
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
        let setting = [
            Setting::Frequency,
            Setting::Cutoff,
            Setting::Density,
            Setting::GritCutoff,
        ]
        .get(index)
        .copied()?;
        let millihertz = self.played_millihertz(setting, assigned);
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
        self.routed = [routed[NOISE], routed[GRIT], routed[COLOR]];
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
