//! The `MORTAR` applet (journal/D-072): one percussion voice,
//! its instrument picked by `INSTR` (`KICK` for now) and made by one of its
//! models (`MODEL`), its DSP in [`dsp`], reaching the outputs as a
//! generator ([`generator`], journal/D-044).
//!
//! `TR1`'s rising edge strikes (`TRIG`), `TR2` high then or in the next two
//! milliseconds accents the hit (`ACC`); the routing page may plug other
//! triggers or the ports of another instance in (journal/D-046, D-048). The
//! hit comes out on `OUT` (A by default).
//!
//! The left encoder picks a setting, the right one changes it; every
//! setting but `INSTR` and `MODEL` takes an input, chosen in the submenu its
//! click opens (journal/D-036); none is assigned at start. Under the
//! settings, the hit as it will sound ([`picture`]), and a playhead on the
//! one under way.

pub mod dsp;
pub mod generator;
pub mod picture;

use crate::apps::fresh::{self, Blank, Unstarted};
use crate::render_cache::RenderCache;
use core::fmt::Write as _;

use self::dsp::{
    Hit, LONGEST_BEND_MS, LONGEST_DECAY_MS, MOST_SWEEP, Model, Mortar, SHORTEST_BEND_MS,
    SHORTEST_DECAY_MS,
};
use self::picture::Picture;
use crate::acceleration::Turn;
use crate::apps::common::amount::{self, write_percent};
use crate::apps::common::level::{LEVEL_RATE, LEVEL_SPEC, level_text};
use crate::apps::common::note::{
    self, NOTE_SPEC, NOTE_SWEEP, PitchColumns, draw_pitch, frequency_from, note_name,
    pitch_permille, write_pitch,
};
use crate::apps::param::{Kind, ParamSpec, ParamValue, Refused, Unit};
use crate::apps::sound::Params;
use crate::apps::{App, AppId, InputKind, InputPort, InputSnapshot, Port, TickContext};
use crate::audio::MilliHertz;
use crate::fmt::TextBuf;
use crate::framebuffer::{FrameBuffer, ROW_HEIGHT, WIDTH_I32};
use crate::gfx::controls::{LIST_LEFT, SCROLL_WIDTH, TITLE_LEFT, row_highlight, scroll_bar};
use crate::gfx::{Ink, Point};
use crate::modulation::editor::Param;
use crate::modulation::pool::{AssignMenu, Assignments, AssignmentsMut};
use crate::modulation::{Assign, AssignLine, Rate};
use crate::platform::{Button, MilliVolts};
use crate::text::fonts::FONT_5X8;
use crate::text::{self, Alignment, TextStyle};
use crate::walk::Walk;

/// The note at start, G1 (49 Hz): a kick's.
pub const DEFAULT_NOTE: u8 = 31;

/// How long after a strike `ACC` still accents it: a trigger read a tick
/// late is the same hit's (as `ACIDITY`'s).
pub const SETTLE_MICROS: u32 = 2_000;

/// One setting of the applet, in the order of the screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Setting {
    /// The instrument: `KICK` for now.
    Instrument,
    /// How the instrument is made.
    Model,
    /// The pitch the hit settles on.
    Note,
    /// The peak level.
    Level,
    /// How long the level takes to fall by 60 dB.
    Decay,
    /// How far above the note the hit starts, in semitones.
    Sweep,
    /// The time constant of the pitch's fall.
    Bend,
    /// The model's colour.
    Tone,
    /// The transient.
    Click,
    /// The output's saturation.
    Drive,
    /// What an accent changes.
    Accent,
}

impl Setting {
    /// Every setting, top to bottom.
    pub const ALL: [Self; 11] = [
        Self::Instrument,
        Self::Model,
        Self::Note,
        Self::Level,
        Self::Decay,
        Self::Sweep,
        Self::Bend,
        Self::Tone,
        Self::Click,
        Self::Drive,
        Self::Accent,
    ];

    /// The label on screen.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Instrument => "INSTR",
            Self::Model => "MODEL",
            Self::Note => "NOTE",
            Self::Level => "LEVEL",
            Self::Decay => "DECAY",
            Self::Sweep => "SWEEP",
            Self::Bend => "BEND",
            Self::Tone => "TONE",
            Self::Click => "CLICK",
            Self::Drive => "DRIVE",
            Self::Accent => "ACCENT",
        }
    }

    /// The names it picks among, for a setting that picks a name.
    const fn names(self) -> Option<&'static [&'static str]> {
        match self {
            Self::Instrument => Some(&INSTRUMENT_NAMES),
            Self::Model => Some(&MODEL_NAMES),
            _ => None,
        }
    }

    /// Where this setting's input is kept, its rank among the assignable
    /// parameters (journal/D-045): every setting but the two names.
    const fn input_slot(self) -> Option<usize> {
        match self {
            Self::Instrument | Self::Model => None,
            setting => Some(setting as usize - 2),
        }
    }

    /// How an input moves it, `NOTE` aside (its pitch is
    /// [`frequency_from`]'s); `None` for the names.
    // Every bound here is in the thousands at most; `From` is not `const`.
    const fn rate(self) -> Option<Rate> {
        let rate = match self {
            Self::Instrument | Self::Model | Self::Note => return None,
            Self::Level => LEVEL_RATE,
            Self::Tone | Self::Click | Self::Drive | Self::Accent => amount::RATE,
            // Each its course over 5 V.
            Self::Decay => Rate::new(
                (SHORTEST_DECAY_MS as i32, LONGEST_DECAY_MS as i32),
                SHORTEST_DECAY_MS as i32,
                (199, 250),
            ),
            Self::Sweep => Rate::new((0, MOST_SWEEP as i32), 0, (6, 625)),
            Self::Bend => Rate::new(
                (SHORTEST_BEND_MS as i32, LONGEST_BEND_MS as i32),
                SHORTEST_BEND_MS as i32,
                (199, 5_000),
            ),
        };
        Some(rate)
    }
}

/// The range of the signal that sweeps `setting` over all its values when
/// it follows its input (journal/D-036); `None` for the names.
#[must_use]
pub fn sweep(setting: Setting) -> Option<(MilliVolts, MilliVolts)> {
    match setting {
        // C1 to C8 at one volt per octave, C4 at 0 V.
        Setting::Note => Some(NOTE_SWEEP),
        setting => setting.rate().map(Rate::sweep),
    }
}

/// The instruments, as `INSTR` names them.
const INSTRUMENT_NAMES: [&str; 1] = ["KICK"];

/// The kick's models, as `MODEL` names them, in [`Model::ALL`]'s order.
const MODEL_NAMES: [&str; Model::ALL.len()] = [
    "808", "909", "FM", "ACOUSTIC", "HARD", "BASS", "LAYER", "SIMMONS", "RESONANT",
];

/// What `MORTAR` is set by (journal/D-043), in the order of the screen: one
/// per [`Setting`]. Amounts in thousandths, read as percent with one
/// decimal; times in milliseconds; the sweep in semitones; the level in
/// millivolts, read as volts.
// Every bound here is in the thousands at most.
pub const PARAM_SPECS: [ParamSpec; 11] = [
    ParamSpec::choice("INSTR", &INSTRUMENT_NAMES),
    ParamSpec::choice("MODEL", &MODEL_NAMES),
    NOTE_SPEC,
    LEVEL_SPEC,
    ParamSpec::number(
        "DECAY",
        (SHORTEST_DECAY_MS as i32, LONGEST_DECAY_MS as i32),
        10,
        0,
        Unit::Milliseconds,
    )
    .assignable(),
    ParamSpec::number("SWEEP", (0, MOST_SWEEP as i32), 1, 0, Unit::None).assignable(),
    ParamSpec::number(
        "BEND",
        (SHORTEST_BEND_MS as i32, LONGEST_BEND_MS as i32),
        1,
        0,
        Unit::Milliseconds,
    )
    .assignable(),
    amount::spec("TONE"),
    amount::spec("CLICK"),
    amount::spec("DRIVE"),
    amount::spec("ACCENT"),
];

/// What `MORTAR` plays once its inputs moved its settings, and the hit under
/// way.
pub const OBSERVABLES: [ParamSpec; 2] = [
    ParamSpec::number("FREQ", (0, 20_000_000), 1, 3, Unit::Hertz),
    ParamSpec::toggle("ACCENTED"),
];

/// The panel's value of each setting at start: a kick, `808`, on G1, at
/// 2 V, falling 60 dB in 0.8 s, from seven semitones up, a touch of click,
/// half an accent.
const DEFAULTS: [i32; 11] = [
    0,
    0,
    DEFAULT_NOTE as i32,
    2_000,
    800,
    7,
    25,
    400,
    300,
    0,
    500,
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

const _: () = assert!(PITCH.fit_after(note::text_end(TITLE_LEFT, AppId::Mortar.name())));

/// Settings shown per page.
const PAGE_ROWS: usize = 4;

/// Pages of settings.
const PAGES: usize = Setting::ALL.len().div_ceil(PAGE_ROWS);

/// Where the picture of the hit starts: centred, a pixel under the
/// settings.
const PICTURE_LEFT: i32 = (WIDTH_I32 - picture::WIDTH) / 2;
const PICTURE_TOP: i32 = 5 * ROW_HEIGHT + 1;

/// The hit, on A by default; a route may turn it off to free the jack
/// (journal/D-046). One port: every port takes a free jack at start, and
/// four kicks get one each.
const PORTS: [Port; 1] = [Port::audio("OUT")];

/// `TR1` strikes, `TR2` accents.
const INPUTS: [InputPort; 2] = [
    InputPort::new("TRIG", InputKind::Trigger, 0),
    InputPort::new("ACC", InputKind::Trigger, 1),
];

/// One percussion voice.
#[derive(Debug, Clone)]
pub struct MortarApp {
    selected: usize,
    /// The panel's value of each setting, in [`Setting::ALL`]'s order, a
    /// name as its index.
    values: [i32; 11],
    /// The submenu of a setting's input; the inputs themselves are the
    /// host's (journal/D-056).
    assign_menu: AssignMenu,
    /// The hit under way, as the voice takes it.
    hit: Hit,
    /// Whether `TRIG` was high on the last tick, and how long since the
    /// last strike, saturating.
    triggered: bool,
    since_strike_micros: u32,
    /// The hit as it will sound.
    picture: Picture,
}

impl MortarApp {
    /// A kick, `808`, on G1; nothing assigned, no hit struck.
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
                hit: Hit {
                    strike: 0,
                    accented: false,
                },
                triggered: false,
                since_strike_micros: u32::MAX,
                picture: Picture::new(),
            },
            token,
        )
    }

    /// Consumes one snapshot and returns what the outputs carry.
    pub fn update(&mut self, input: &InputSnapshot, assigned: &mut AssignmentsMut<'_>) -> Params {
        self.follow_panel(input, assigned);
        let assigned = &assigned.as_ref();
        self.assign_menu.read(input, assigned);
        self.follow_hit(input);
        let played = self.mortar(assigned);
        self.picture.follow(&played);
        Params::mortar(played)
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
        self.selected = Walk::paged(Setting::ALL.len(), PAGES)
            .moved(self.selected, i32::from(input.controls.delta(0)));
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

    /// Turns `setting` by `turn`: a number accelerated by its number of
    /// values (journal/D-059), a name a name a detent, stopping at its ends.
    fn change(&mut self, setting: Setting, turn: Turn) {
        let index = setting as usize;
        self.values[index] = match PARAM_SPECS[index].kind {
            Kind::Choice(names) => {
                let last = i32::try_from(names.len()).unwrap_or(1) - 1;
                (self.values[index] + turn.detents()).clamp(0, last)
            }
            _ => PARAM_SPECS[index].turned(self.values[index], turn),
        };
    }

    /// Follows the triggers: a rising `TRIG` strikes, accented if `ACC` is
    /// high then or within [`SETTLE_MICROS`].
    fn follow_hit(&mut self, input: &InputSnapshot) {
        let [trigger, accent, ..] = input.triggers;
        if trigger && !self.triggered {
            // Zero is a fresh applet's, no hit (the voice may have
            // played before a patch was loaded): the count skips it.
            self.hit.strike = self.hit.strike.checked_add(1).unwrap_or(1);
            self.hit.accented = accent;
            self.since_strike_micros = 0;
        } else {
            self.since_strike_micros = self
                .since_strike_micros
                .saturating_add(input.elapsed_micros);
            if self.since_strike_micros < SETTLE_MICROS {
                self.hit.accented |= accent;
            }
        }
        self.triggered = trigger;
    }

    /// What the outputs carry.
    #[must_use]
    pub fn params(&self, assigned: &Assignments<'_>) -> Params {
        Params::mortar(self.mortar(assigned))
    }

    /// What the voice plays: the settings moved by their inputs, and the
    /// hit under way.
    #[must_use]
    pub fn mortar(&self, assigned: &Assignments<'_>) -> Mortar {
        let amount = |setting| u16::try_from(self.played(setting, assigned)).unwrap_or(0);
        Mortar {
            model: self.model(),
            frequency: self.frequency(assigned),
            decay_ms: amount(Setting::Decay),
            sweep: u8::try_from(self.played(Setting::Sweep, assigned)).unwrap_or(0),
            bend_ms: amount(Setting::Bend),
            tone: amount(Setting::Tone),
            click: amount(Setting::Click),
            drive: amount(Setting::Drive),
            accent: amount(Setting::Accent),
            amplitude: self.played(Setting::Level, assigned),
            hit: self.hit,
        }
    }

    /// The model picked.
    #[must_use]
    pub fn model(&self) -> Model {
        usize::try_from(self.value(Setting::Model))
            .ok()
            .and_then(|index| Model::ALL.get(index).copied())
            .unwrap_or_default()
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

    /// The panel's value of `setting`, a name as its index.
    #[must_use]
    pub const fn value(&self, setting: Setting) -> i32 {
        self.values[setting as usize]
    }

    /// The hit under way.
    #[must_use]
    pub const fn hit(&self) -> Hit {
        self.hit
    }

    /// The hit as it will sound.
    #[must_use]
    pub const fn picture(&self) -> &Picture {
        &self.picture
    }

    /// The input `setting` takes, `None` for the names.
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

    /// Draws the title, a page of settings and their inputs, and the hit
    /// as it will sound with the playhead of the one under way; the
    /// selected setting's input submenu over them while it is open.
    pub fn render(&self, frame: &mut FrameBuffer, _: &TickContext, assigned: &Assignments<'_>) {
        frame.clear();
        let lit = TextStyle::lit(&FONT_5X8);
        let right = lit.aligned(Alignment::Right);
        let last = WIDTH_I32 - 1;
        text::draw(frame, AppId::Mortar.name(), Point::new(TITLE_LEFT, 0), lit);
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
            // value: its input stands in its place.
            if !self
                .assign(setting, assigned)
                .is_some_and(|assign| assign.sets())
            {
                let value = Self::value_text(setting, self.value(setting));
                text::draw(frame, value.as_str(), Point::new(VALUE_RIGHT, top), right);
            }
            if let Some(slot) = setting.input_slot() {
                assigned.draw_input(frame, slot, last - 1, top, lit);
            }
            if setting == self.selected() {
                row_highlight(frame, top, ROW_HEIGHT, Ink::Invert);
            }
        }
        let playhead = (self.since_strike_micros < self.picture.window_micros())
            .then_some((self.since_strike_micros, self.hit.accented));
        self.picture
            .draw(frame, PICTURE_LEFT, PICTURE_TOP, playhead);
        if self.assign_menu.is_open() {
            self.render_submenu(frame, assigned);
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
                Self::value_text(setting, played),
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

    /// `value` of `setting` as the screen shows it.
    fn value_text(setting: Setting, value: i32) -> TextBuf<16> {
        let mut line = TextBuf::<16>::new();
        if let Some(names) = setting.names() {
            let name = usize::try_from(value)
                .ok()
                .and_then(|index| names.get(index))
                .unwrap_or(&"?");
            let _ = write!(line, "{name}");
            return line;
        }
        match setting {
            Setting::Note => {
                let note = note_name(u8::try_from(value).unwrap_or(DEFAULT_NOTE));
                let _ = write!(line, "{}", note.as_str());
            }
            Setting::Level => return level_text(value),
            Setting::Decay if value >= 1_000 => {
                let hundredths = (value + 5) / 10;
                let _ = write!(line, "{}.{:02} S", hundredths / 100, hundredths % 100);
            }
            Setting::Decay | Setting::Bend => {
                let _ = write!(line, "{value} MS");
            }
            Setting::Sweep => {
                let _ = write!(line, "{value} ST");
            }
            Setting::Instrument
            | Setting::Model
            | Setting::Tone
            | Setting::Click
            | Setting::Drive
            | Setting::Accent => {
                write_percent(&mut line, value);
            }
        }
        line
    }
}

impl App for MortarApp {
    /// Nothing computed at start: the constant is the applet, and the
    /// picture starts at the first update.
    fn start(&mut self, _: &Blank) {}

    /// Keeps the setting the panel picked during a freeze and the input
    /// submenu as it was left (journal/D-049); the values came through the
    /// parameter model. The hit under way stays the live one's.
    fn adopt(&mut self, edited: &dyn core::any::Any) {
        if let Some(edited) = edited.downcast_ref::<Self>() {
            self.selected = edited.selected;
            self.assign_menu = edited.assign_menu;
        }
    }

    fn id(&self) -> AppId {
        AppId::Mortar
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
        let value = match index {
            0 => ParamValue::Number(i32::try_from(self.frequency(assigned)).unwrap_or(i32::MAX)),
            1 => ParamValue::Toggle(self.hit.accented),
            _ => return None,
        };
        Some(value)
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

    fn update(&mut self, input: &InputSnapshot, assigned: &mut AssignmentsMut<'_>) -> Params {
        MortarApp::update(self, input, assigned)
    }

    fn render(
        &self,
        frame: &mut FrameBuffer,
        context: &TickContext,
        assigned: &Assignments<'_>,
        _cache: &mut RenderCache,
    ) {
        MortarApp::render(self, frame, context, assigned);
    }
}

impl Default for MortarApp {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests;
