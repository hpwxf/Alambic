//! The `SUPERSAW` applet (journal/D-037): seven detuned band-limited
//! sawtooths around one pitch, the applet's own DSP ([`dsp`]), reaching the
//! outputs as a generator ([`generator`], journal/D-044).
//!
//! A and B carry all seven voices, or the left and right halves with
//! `STEREO ON`; C a sawtooth an octave below; D rests at 0 V. The left
//! encoder picks a setting, the right one changes it. `SHAPE` blends each
//! voice from a sawtooth into a pulse, `WIDTH` sets that pulse's width, a
//! square at 50 % (journal/D-037, revisions of 2026-11-19), both as
//! `ACIDITY`'s ([`crate::apps::common::shape`]). The oscillator
//! computes in `f32` (journal/D-039). The waveform's settings are on the
//! first page, `LEVEL` and `STEREO` on the second, a scroll bar left of
//! them showing which.
//!
//! Every setting but `STEREO` can take an input, chosen in the submenu the
//! right encoder's click opens (journal/D-036, [`Assign`]): it sets the
//! setting, adds to the panel's value or multiplies it. `NOTE` takes `CV1`
//! at start, added at one volt per octave; the others take none, so that an
//! unplugged input, which reads a few millivolts of noise on the module,
//! moves nothing (journal/D-037, revision of 2026-11-18).

pub mod dsp;
pub mod generator;

use crate::apps::fresh::{self, Blank, Unstarted};
use core::fmt::Write as _;

use self::dsp::{FULL, OFFSETS, Part, SQUARE_WIDTH, Supersaw, detune_curve, voice_gains};
use self::generator::SupersawParams;
use crate::acceleration::Turn;
use crate::apps::common::amount::{self, write_percent};
use crate::apps::common::level::{LEVEL_RATE, LEVEL_SPEC, MAX_LEVEL_MV, level_text};
use crate::apps::common::note::{
    self, NOTE_SPEC, NOTE_SWEEP, PitchColumns, draw_pitch, frequency_from, note_name,
    pitch_permille, write_pitch,
};
use crate::apps::common::shape::{self, SHAPE_RATE, SHAPE_SPEC, WIDTH_RATE, WIDTH_SPEC};
use crate::apps::param::{ParamSpec, ParamValue, Refused, Unit};
use crate::apps::sound::Params;
use crate::apps::{App, AppId, InputSnapshot, Port, TickContext};
use crate::audio::MilliHertz;
use crate::fmt::TextBuf;
use crate::framebuffer::{FrameBuffer, ROW_HEIGHT, WIDTH_I32};
use crate::gfx::controls::{LIST_LEFT, SCROLL_WIDTH, TITLE_LEFT, row_highlight, scroll_bar};
use crate::gfx::{self, Ink, Point};
use crate::modulation::editor::Param;
use crate::modulation::pool::{AssignMenu, Assignments, AssignmentsMut};
use crate::modulation::{Assign, AssignLine, Effect, Rate, Source};
use crate::platform::{Button, CV_CHANNELS, CvChannel, MilliVolts};
use crate::text::fonts::FONT_5X8;
use crate::text::{self, Alignment, TextStyle};

/// The note at start, A2: a supersaw is a bass or a pad more than a lead.
pub const DEFAULT_NOTE: u8 = 45;

/// The detune and the mix at start, half their course.
pub const DEFAULT_AMOUNT: u16 = FULL / 2;

/// The level at start.
pub const DEFAULT_LEVEL_MV: MilliVolts = 1_000;

/// What `SUPERSAW` is set by (journal/D-043), in the order of the screen:
/// one per [`Setting`]. Amounts are in thousandths, read as percent with
/// one decimal; the level in millivolts, read as volts. Every setting but
/// `STEREO` is one of [`crate::apps::common`]'s.
pub const PARAM_SPECS: [ParamSpec; 7] = [
    NOTE_SPEC,
    amount::spec("DETUNE"),
    amount::spec("MIX"),
    SHAPE_SPEC,
    WIDTH_SPEC,
    LEVEL_SPEC,
    ParamSpec::toggle("STEREO"),
];

/// What `SUPERSAW` plays once its inputs moved its settings: the pitch, and
/// each setting that takes an input.
pub const OBSERVABLES: [ParamSpec; 6] = [
    ParamSpec::number("FREQ", (0, 20_000_000), 1, 3, Unit::Hertz),
    played_spec("DETUNE NOW"),
    played_spec("MIX NOW"),
    played_spec("SHAPE NOW"),
    played_spec("WIDTH NOW"),
    ParamSpec::number("LEVEL NOW", (0, MAX_LEVEL_MV), 1, 3, Unit::Volts),
];

/// An amount played, in thousandths.
#[allow(clippy::cast_possible_wrap)]
// A thousand at most.
const fn played_spec(name: &'static str) -> ParamSpec {
    ParamSpec::number(name, (0, FULL as i32), 1, 1, Unit::Percent)
}

/// One setting of the applet, in the order of the screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Setting {
    /// The note, C1 to C8.
    Note,
    /// The spread of the side voices.
    Detune,
    /// The side voices against the centre.
    Mix,
    /// Each voice's waveform, from a sawtooth to a pulse.
    Shape,
    /// The pulse's width, 5 to 50 % of the period.
    Width,
    /// The peak level of one sawtooth.
    Level,
    /// A and B as one mono output twice, or left and right.
    Stereo,
}

impl Setting {
    /// Every setting, top to bottom.
    pub const ALL: [Self; 7] = [
        Self::Note,
        Self::Detune,
        Self::Mix,
        Self::Shape,
        Self::Width,
        Self::Level,
        Self::Stereo,
    ];

    /// The label on screen.
    #[must_use]
    pub const fn label(self) -> &'static str {
        PARAM_SPECS[self as usize].name
    }

    /// Where this setting's input is kept, `None` for `STEREO`, which takes
    /// none.
    const fn input_slot(self) -> Option<usize> {
        match self {
            Self::Note => Some(0),
            Self::Detune => Some(1),
            Self::Mix => Some(2),
            Self::Shape => Some(3),
            Self::Width => Some(4),
            Self::Level => Some(5),
            Self::Stereo => None,
        }
    }

    /// How an input moves it, `NOTE` aside (its pitch is
    /// [`frequency_from`]'s); `None` for `STEREO`.
    const fn rate(self) -> Option<Rate> {
        match self {
            Self::Note | Self::Stereo => None,
            Self::Detune | Self::Mix => Some(amount::RATE),
            Self::Shape => Some(SHAPE_RATE),
            Self::Width => Some(WIDTH_RATE),
            Self::Level => Some(LEVEL_RATE),
        }
    }
}

/// The range of the signal that sweeps `setting` over all its values when
/// it follows its input (journal/D-036), from the signal that gives its
/// least value to the one that gives its most; `None` for `STEREO`.
/// [`crate::modulation::usable_range`] derives from it the ranges of the
/// other effects.
#[must_use]
pub fn sweep(setting: Setting) -> Option<(MilliVolts, MilliVolts)> {
    match setting {
        // C1 to C8 at one volt per octave, C4 at 0 V.
        Setting::Note => Some(NOTE_SWEEP),
        setting => setting.rate().map(Rate::sweep),
    }
}

/// What the settings take at start, by slot: `CV1` added to the note, the
/// V/oct an oscillator is patched by; nothing for the others.
const DEFAULT_ASSIGNS: [(usize, Assign); 1] = [(
    0,
    Assign {
        input: Some(Source::Jack(CvChannel::One)),
        ..Assign::NONE
    },
)];

/// Right edge of a setting's value, left of the input's name; of the
/// title's note too, over `NOTE`'s value.
const VALUE_RIGHT: i32 = 98;

/// The title's pitch: the note over `NOTE`'s value, the cents over the
/// inputs' column.
const PITCH: PitchColumns = PitchColumns {
    note_right: VALUE_RIGHT,
    cents_right: WIDTH_I32 - 2,
};

const _: () = assert!(PITCH.fit_after(note::text_end(TITLE_LEFT, AppId::Supersaw.name())));

/// Settings shown per page: the waveform's on the first, `LEVEL` and
/// `STEREO` on the second.
const PAGE_ROWS: usize = 5;

/// Pages of settings.
const PAGES: usize = Setting::ALL.len().div_ceil(PAGE_ROWS);

/// Top row of the voice spread drawing, a row below the settings.
const SPREAD_TOP: i32 = 6 * ROW_HEIGHT;

/// Height of the tallest voice in the drawing.
const SPREAD_HEIGHT: i32 = 2 * ROW_HEIGHT - 1;

/// Pixels from the centre to the widest voice at full detune.
const SPREAD_HALF_WIDTH: i64 = 60;

/// Seven detuned sawtooths.
#[derive(Debug, Clone)]
pub struct SupersawApp {
    selected: usize,
    note: u8,
    detune: u16,
    mix: u16,
    shape: u16,
    width: u16,
    level: MilliVolts,
    stereo: bool,
    /// Whether each of A, B and `SUB` reaches a jack: a part nobody hears
    /// is not prepared (journal/D-046).
    routed: [bool; 3],
    /// The submenu of a setting's input; the inputs themselves are the
    /// host's (journal/D-056).
    assign_menu: AssignMenu,
}

impl SupersawApp {
    /// A2, half detuned, half mixed, 1 V, mono; `CV1` on the note.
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
                note: DEFAULT_NOTE,
                detune: DEFAULT_AMOUNT,
                mix: DEFAULT_AMOUNT,
                shape: 0,
                width: SQUARE_WIDTH,
                level: DEFAULT_LEVEL_MV,
                stereo: false,
                routed: [true; 3],
                assign_menu: AssignMenu::new(),
            },
            token,
        )
    }

    /// Consumes one snapshot and returns what the outputs carry.
    pub fn update(&mut self, input: &InputSnapshot, assigned: &mut AssignmentsMut<'_>) -> Params {
        self.follow_panel(input, assigned);
        let assigned = &assigned.as_ref();
        self.assign_menu.read(input, assigned);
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
        let turn = input.turn(1);
        if !turn.is_still() {
            self.change(self.selected(), turn);
        }
    }

    /// Turns `setting` by `turn` (journal/D-059).
    fn change(&mut self, setting: Setting, turn: Turn) {
        let index = setting as usize;
        let turned = match App::get(self, index) {
            Some(ParamValue::Number(value)) => {
                ParamValue::Number(PARAM_SPECS[index].turned(value, turn))
            }
            // Any detent flips it.
            Some(ParamValue::Toggle(on)) => ParamValue::Toggle(!on),
            _ => return,
        };
        let _ = App::set(self, index, turned);
    }

    /// What the outputs carry.
    #[must_use]
    pub fn params(&self, assigned: &Assignments<'_>) -> Params {
        let (a, b) = if self.stereo {
            (Part::Left, Part::Right)
        } else {
            (Part::Mono, Part::Mono)
        };
        Params::supersaw(SupersawParams {
            saw: Supersaw {
                frequency: self.frequency(assigned),
                detune: self.played_detune(assigned),
                mix: self.played_mix(assigned),
                shape: self.played_shape(assigned),
                width: self.played_width(assigned),
                amplitude: self.played_level(assigned),
            },
            // D rests at 0 V; a part routed nowhere is not prepared.
            parts: [
                self.routed[0].then_some(a),
                self.routed[1].then_some(b),
                self.routed[2].then_some(Part::Sub),
                None,
            ],
        })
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

    /// The note set on the panel, as a MIDI number.
    #[must_use]
    pub const fn note(&self) -> u8 {
        self.note
    }

    /// The detune set on the panel, in thousandths.
    #[must_use]
    pub const fn detune(&self) -> u16 {
        self.detune
    }

    /// The mix set on the panel, in thousandths.
    #[must_use]
    pub const fn mix(&self) -> u16 {
        self.mix
    }

    /// The shape set on the panel, in thousandths: 0 a sawtooth, all a
    /// square.
    #[must_use]
    pub const fn shape(&self) -> u16 {
        self.shape
    }

    /// The peak level of one sawtooth.
    #[must_use]
    pub const fn level(&self) -> MilliVolts {
        self.level
    }

    /// Whether A and B are left and right.
    #[must_use]
    pub const fn stereo(&self) -> bool {
        self.stereo
    }

    /// The input `setting` takes, `None` for `STEREO`.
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

    /// The shaped signal of `setting`'s input and its effect, `None` without
    /// an input.
    fn reading(setting: Setting, assigned: &Assignments<'_>) -> Option<(MilliVolts, Effect)> {
        setting.input_slot().and_then(|slot| assigned.reading(slot))
    }

    /// The pitch played: the note and its input.
    #[must_use]
    pub fn frequency(&self, assigned: &Assignments<'_>) -> MilliHertz {
        Self::reading(Setting::Note, assigned)
            .map_or(note::frequency(self.note, 0), |(millivolts, effect)| {
                frequency_from(self.note, millivolts, effect)
            })
    }

    /// The panel's value of `setting`, as the parameter model reads it;
    /// `STEREO` as 0 or 1.
    fn value(&self, setting: Setting) -> i32 {
        match App::get(self, setting as usize) {
            Some(ParamValue::Number(value)) => value,
            Some(ParamValue::Toggle(on)) => i32::from(on),
            _ => 0,
        }
    }

    /// The panel's value of `setting` moved by its input at its rate, if it
    /// has one.
    fn played(&self, setting: Setting, assigned: &Assignments<'_>) -> i32 {
        let panel = self.value(setting);
        match (setting.rate(), Self::reading(setting, assigned)) {
            (Some(rate), Some((millivolts, effect))) => rate.apply(panel, millivolts, effect),
            _ => panel,
        }
    }

    /// An amount or a width played, in thousandths.
    fn played_amount(&self, setting: Setting, assigned: &Assignments<'_>) -> u16 {
        u16::try_from(self.played(setting, assigned)).unwrap_or(0)
    }

    /// The detune played: the panel's and its input.
    #[must_use]
    pub fn played_detune(&self, assigned: &Assignments<'_>) -> u16 {
        self.played_amount(Setting::Detune, assigned)
    }

    /// The pulse width set on the panel, in thousandths of the period.
    #[must_use]
    pub const fn width(&self) -> u16 {
        self.width
    }

    /// The pulse width played: the panel's and its input.
    #[must_use]
    pub fn played_width(&self, assigned: &Assignments<'_>) -> u16 {
        self.played_amount(Setting::Width, assigned)
    }

    /// The shape played: the panel's and its input.
    #[must_use]
    pub fn played_shape(&self, assigned: &Assignments<'_>) -> u16 {
        self.played_amount(Setting::Shape, assigned)
    }

    /// The mix played: the panel's and its input.
    #[must_use]
    pub fn played_mix(&self, assigned: &Assignments<'_>) -> u16 {
        self.played_amount(Setting::Mix, assigned)
    }

    /// The level played: the panel's and its input.
    #[must_use]
    pub fn played_level(&self, assigned: &Assignments<'_>) -> MilliVolts {
        self.played(Setting::Level, assigned)
    }

    /// Draws the pitch, the settings and their inputs, the one being
    /// changed, and the seven voices: where each sits in pitch and how loud;
    /// the selected setting's input submenu over them while it is open.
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
            AppId::Supersaw.name(),
            Point::new(TITLE_LEFT, 0),
            lit,
        );
        draw_pitch(frame, self.frequency(assigned), PITCH);

        let rows = i32::try_from(PAGE_ROWS).unwrap_or(4);
        // Left of the settings, under the title.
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
            let assign = self.assign(setting, assigned);
            let slot = setting.input_slot();
            // A setting that follows its input has no use for the panel's
            // value: its input stands in its place.
            if !assign.is_some_and(|assign| assign.sets()) {
                let value = value_text(setting, self.value(setting));
                text::draw(frame, value.as_str(), Point::new(VALUE_RIGHT, top), right);
            }
            if let Some(slot) = slot {
                assigned.draw_input(frame, slot, last - 1, top, lit);
            }
            if setting == Setting::Shape {
                shape::draw(
                    frame,
                    top,
                    self.played_shape(assigned),
                    self.played_width(assigned),
                );
            }
            if setting == self.selected() {
                row_highlight(frame, top, ROW_HEIGHT, Ink::Invert);
            }
        }
        self.draw_spread(frame, assigned);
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
            (
                write_pitch(self.frequency(assigned)),
                pitch_permille(note::frequency(self.note, 0)),
                pitch_permille(self.frequency(assigned)),
            )
        } else {
            let played = self.played(setting, assigned);
            let permille = |value| setting.rate().map_or(0, |rate: Rate| rate.permille(value));
            (
                value_text(setting, played),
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

    /// One bar per voice, at its offset from the fundamental as played, as
    /// tall as its gain.
    fn draw_spread(&self, frame: &mut FrameBuffer, assigned: &Assignments<'_>) {
        let spread = detune_curve(self.played_detune(assigned));
        let gains = voice_gains(self.played_mix(assigned));
        let middle = WIDTH_I32 / 2;
        let base = SPREAD_TOP + SPREAD_HEIGHT;
        gfx::dotted_hline(frame, 0, base, WIDTH_I32, 2, Ink::Lit);
        for (offset, gain) in OFFSETS.iter().zip(gains) {
            // The widest offset, the lowest voice's, reaches the half width
            // at full detune.
            let reach = offset * spread * SPREAD_HALF_WIDTH / (-OFFSETS[0] * (1 << 16));
            let x = middle + i32::try_from(reach).unwrap_or(0);
            let height = i64::from(SPREAD_HEIGHT) * gain / (1 << 15);
            let height = i32::try_from(height).unwrap_or(0).max(1);
            gfx::vline(frame, x, base - height, height, Ink::Lit);
        }
    }
}

/// The bank's two sides, all seven voices on each with `STEREO OFF`, and its
/// sub-octave, on A to C by default; a route may turn one off to free the
/// jack (journal/D-046). Named by what they carry, not by the jack.
const PORTS: [Port; 3] = [
    Port::audio("L/MONO"),
    Port::audio("R/MONO"),
    Port::audio("SUB"),
];

impl App for SupersawApp {
    /// Nothing computed at start: the constant is the applet.
    fn start(&mut self, _: &Blank) {}

    /// Keeps the setting the panel picked during a freeze and the input
    /// submenu as it was left (journal/D-049); the values came through the
    /// parameter model.
    fn adopt(&mut self, edited: &dyn core::any::Any) {
        if let Some(edited) = edited.downcast_ref::<Self>() {
            self.selected = edited.selected;
            self.assign_menu = edited.assign_menu;
        }
    }

    fn id(&self) -> AppId {
        AppId::Supersaw
    }

    fn param_specs(&self) -> &'static [ParamSpec] {
        &PARAM_SPECS
    }

    fn get(&self, index: usize) -> Option<ParamValue> {
        let value = match Setting::ALL.get(index)? {
            Setting::Note => ParamValue::Number(i32::from(self.note)),
            Setting::Detune => ParamValue::Number(i32::from(self.detune)),
            Setting::Mix => ParamValue::Number(i32::from(self.mix)),
            Setting::Shape => ParamValue::Number(i32::from(self.shape)),
            Setting::Width => ParamValue::Number(i32::from(self.width)),
            Setting::Level => ParamValue::Number(self.level),
            Setting::Stereo => ParamValue::Toggle(self.stereo),
        };
        Some(value)
    }

    fn set(&mut self, index: usize, value: ParamValue) -> Result<ParamValue, Refused> {
        let spec = PARAM_SPECS.get(index).ok_or(Refused::NoSuch)?;
        let value = spec.check(value)?;
        let amount = |number: i32| u16::try_from(number).unwrap_or(0);
        match (Setting::ALL[index], value) {
            (Setting::Note, ParamValue::Number(note)) => {
                self.note = u8::try_from(note).unwrap_or(DEFAULT_NOTE);
            }
            (Setting::Detune, ParamValue::Number(number)) => self.detune = amount(number),
            (Setting::Mix, ParamValue::Number(number)) => self.mix = amount(number),
            (Setting::Shape, ParamValue::Number(number)) => self.shape = amount(number),
            (Setting::Width, ParamValue::Number(number)) => self.width = amount(number),
            (Setting::Level, ParamValue::Number(level)) => self.level = level,
            (Setting::Stereo, ParamValue::Toggle(on)) => self.stereo = on,
            _ => {}
        }
        self.get(index).ok_or(Refused::NoSuch)
    }

    fn observables(&self) -> &'static [ParamSpec] {
        &OBSERVABLES
    }

    fn observe(&self, index: usize, assigned: &Assignments<'_>) -> Option<ParamValue> {
        let number = match index {
            0 => i32::try_from(self.frequency(assigned)).unwrap_or(i32::MAX),
            1 => i32::from(self.played_detune(assigned)),
            2 => i32::from(self.played_mix(assigned)),
            3 => i32::from(self.played_shape(assigned)),
            4 => i32::from(self.played_width(assigned)),
            5 => self.played_level(assigned),
            _ => return None,
        };
        Some(ParamValue::Number(number))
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
        self.routed = [routed[0], routed[1], routed[2]];
    }

    fn update(&mut self, input: &InputSnapshot, assigned: &mut AssignmentsMut<'_>) -> Params {
        SupersawApp::update(self, input, assigned)
    }

    fn render(&self, frame: &mut FrameBuffer, context: &TickContext, assigned: &Assignments<'_>) {
        SupersawApp::render(self, frame, context, assigned);
    }
}

impl Default for SupersawApp {
    fn default() -> Self {
        Self::new()
    }
}

/// `value` of `setting` on screen, as the panel sets it, or as played in the
/// submenu: what its input makes of it shows in the submenu, the header and
/// the voices, as in `RATCHET`.
fn value_text(setting: Setting, value: i32) -> TextBuf<16> {
    let mut line = TextBuf::<16>::new();
    match setting {
        Setting::Note => {
            let note = u8::try_from(value).unwrap_or(DEFAULT_NOTE);
            let _ = write!(line, "{}", note_name(note).as_str());
        }
        Setting::Detune | Setting::Mix | Setting::Shape | Setting::Width => {
            write_percent(&mut line, value);
        }
        Setting::Level => return level_text(value),
        Setting::Stereo => {
            let _ = write!(line, "{}", if value != 0 { "ON" } else { "OFF" });
        }
    }
    line
}

#[cfg(test)]
mod tests {
    use super::dsp::{FULL, NARROWEST_WIDTH, Part, SQUARE_WIDTH};
    use super::{
        DEFAULT_AMOUNT, DEFAULT_LEVEL_MV, DEFAULT_NOTE, Setting, SupersawApp, VALUE_RIGHT, sweep,
    };
    use crate::apps::common::amount::STEP as AMOUNT_STEP;
    use crate::apps::common::level::MAX_LEVEL_MV;
    use crate::apps::common::shape::{ICON_LEFT, ICON_WIDTH};
    use crate::apps::{InputSnapshot, TickContext};
    use crate::framebuffer::{FrameBuffer, ROW_HEIGHT, WIDTH_I32};
    use crate::modulation::{Assign, Effect, Source};
    use crate::platform::CvChannel;
    use crate::testing::Standalone;

    fn turn(left: i8, right: i8) -> InputSnapshot {
        let mut input = InputSnapshot::default();
        input.controls.encoder_delta = [left, right];
        input
    }

    #[test]
    fn a_settings_slot_is_its_rank_among_the_assignable_parameters() {
        use crate::modulation::slots::slot_of;
        for setting in Setting::ALL {
            assert_eq!(
                setting.input_slot(),
                slot_of(&super::PARAM_SPECS, setting as usize),
                "{setting:?}: the host and the probe name it by that rank"
            );
        }
    }
    #[test]
    fn it_starts_mono_on_a2() {
        let mut app = Standalone::new(SupersawApp::new());
        let params = app.update(&InputSnapshot::default());
        assert_eq!(app.note(), DEFAULT_NOTE);
        assert_eq!(params.as_supersaw().unwrap().saw.frequency, 110_000);
        assert_eq!(
            params.as_supersaw().unwrap().parts,
            [Some(Part::Mono), Some(Part::Mono), Some(Part::Sub), None]
        );
    }

    #[test]
    fn the_left_encoder_picks_and_the_right_one_changes() {
        let mut app = Standalone::new(SupersawApp::new());
        app.update(&turn(1, 3));
        assert_eq!(app.selected(), Setting::Detune);
        assert_eq!(app.detune(), DEFAULT_AMOUNT + 3 * AMOUNT_STEP);
        app.update(&turn(5, 1));
        assert_eq!(app.selected(), Setting::Stereo);
        let params = app.update(&InputSnapshot::default());
        assert!(app.stereo());
        assert_eq!(params.as_supersaw().unwrap().parts[0], Some(Part::Left));
        assert_eq!(params.as_supersaw().unwrap().parts[1], Some(Part::Right));
        app.update(&turn(-10, 0));
        assert_eq!(app.selected(), Setting::Note);
    }

    #[test]
    fn the_waveform_is_on_the_first_page_level_and_stereo_on_the_second() {
        let mut app = Standalone::new(SupersawApp::new());
        assert_eq!(app.page(), 0);
        let expected = [
            (Setting::Detune, 0),
            (Setting::Mix, 0),
            (Setting::Shape, 0),
            (Setting::Width, 0),
            (Setting::Level, 1),
            (Setting::Stereo, 1),
        ];
        for (setting, page) in expected {
            app.update(&turn(1, 0));
            assert_eq!((app.selected(), app.page()), (setting, page));
        }
    }

    #[test]
    fn width_starts_square_and_stays_within_its_course() {
        let mut app = Standalone::new(SupersawApp::new());
        assert_eq!(
            app.params(&app.assigned()).as_supersaw().unwrap().saw.width,
            SQUARE_WIDTH
        );
        app.update(&turn(4, -20));
        assert_eq!(app.selected(), Setting::Width);
        assert_eq!(app.width(), 300, "a percent a detent");
        app.update(&turn(0, -100));
        assert_eq!(app.width(), NARROWEST_WIDTH);
        app.update(&turn(0, 100));
        assert_eq!(app.width(), SQUARE_WIDTH);
        assert!(app.assign(Setting::Width as usize).is_some());
        assert_eq!(sweep(Setting::Width), Some((0, 5_000)));
    }

    #[test]
    fn shape_starts_as_a_sawtooth_and_takes_an_input() {
        let mut app = Standalone::new(SupersawApp::new());
        assert_eq!(
            app.params(&app.assigned()).as_supersaw().unwrap().saw.shape,
            0
        );
        app.update(&turn(3, 25));
        assert_eq!(app.selected(), Setting::Shape);
        assert_eq!(app.shape(), 25 * AMOUNT_STEP);
        assert_eq!(
            app.params(&app.assigned()).as_supersaw().unwrap().saw.shape,
            250
        );
        assert_eq!(sweep(Setting::Shape), Some((0, 5_000)));
        assert!(app.assign(Setting::Shape as usize).is_some());
        // Beyond the square, it stays a square.
        app.update(&turn(0, 100));
        assert_eq!(app.shape(), FULL);
    }

    #[test]
    fn only_the_note_takes_an_input_at_start() {
        let mut app = Standalone::new(SupersawApp::new());
        let input = InputSnapshot {
            cv: [1_000, 500, -500, 2_000],
            ..InputSnapshot::default()
        };
        let params = app.update(&input);
        assert_eq!(
            params.as_supersaw().unwrap().saw.frequency,
            220_000,
            "one volt, one octave"
        );
        assert_eq!(params.as_supersaw().unwrap().saw.detune, DEFAULT_AMOUNT);
        assert_eq!(params.as_supersaw().unwrap().saw.mix, DEFAULT_AMOUNT);
        assert_eq!(
            params.as_supersaw().unwrap().saw.amplitude,
            DEFAULT_LEVEL_MV
        );
        assert!(app.assign(Setting::Stereo as usize).is_none());
    }

    #[test]
    fn the_amounts_and_the_level_take_common_rates() {
        assert_eq!(sweep(Setting::Note), Some((-3_000, 4_000)), "C1 to C8");
        assert_eq!(sweep(Setting::Stereo), None);
        for setting in [Setting::Detune, Setting::Mix, Setting::Level] {
            assert_eq!(sweep(setting), Some((0, 5_000)));
        }
        // CV2 adds to the mix and multiplies the level, a VCA.
        let mut app = Standalone::new(SupersawApp::new());
        app.set_assign(
            Setting::Mix as usize,
            Assign {
                input: Some(Source::Jack(CvChannel::Two)),
                effect: Effect::Add,
                ..Assign::NONE
            },
        )
        .unwrap();
        app.set_assign(
            Setting::Level as usize,
            Assign {
                input: Some(Source::Jack(CvChannel::Three)),
                effect: Effect::Mul,
                ..Assign::NONE
            },
        )
        .unwrap();
        app.update(&InputSnapshot {
            cv: [0, 1_000, 2_500, 0],
            ..InputSnapshot::default()
        });
        assert_eq!(
            app.played_mix(&app.assigned()),
            DEFAULT_AMOUNT + 200,
            "20 % a volt"
        );
        assert_eq!(app.played_level(&app.assigned()), DEFAULT_LEVEL_MV / 2);
        assert_eq!(app.level(), DEFAULT_LEVEL_MV);
        app.update(&InputSnapshot::default());
        assert!(app.played_level(&app.assigned()) <= MAX_LEVEL_MV);
    }

    /// The screen with `SHAPE` selected at `shape`.
    fn shape_screen(shape: u16) -> FrameBuffer {
        let mut app = Standalone::new(SupersawApp::new());
        app.update(&turn(3, 0));
        app.shape = shape;
        let mut frame = FrameBuffer::new();
        app.render(&mut frame, &TickContext::default());
        frame
    }

    #[test]
    fn shape_shows_its_waveform() {
        let (saw, square) = (shape_screen(0), shape_screen(FULL));
        let top = 4 * ROW_HEIGHT;
        let icon = |x: i32, y: i32| {
            (ICON_LEFT..ICON_LEFT + ICON_WIDTH).contains(&x) && y < top + ROW_HEIGHT - 1
        };
        let mut changed = 0;
        for y in top..top + ROW_HEIGHT {
            for x in 0..WIDTH_I32 {
                if icon(x, y) {
                    changed += usize::from(saw.pixel(x, y) != square.pixel(x, y));
                } else if x < VALUE_RIGHT - 30 {
                    // The label and the gap: nothing else moves.
                    assert_eq!(saw.pixel(x, y), square.pixel(x, y), "at {x}, {y}");
                }
            }
        }
        assert!(changed > 0, "the waveform must change with the shape");
    }
}
