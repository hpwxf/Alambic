//! The `ACID` applet (journal/D-051): one voice in the manner of the
//! TB-303, its DSP in [`dsp`], reaching the outputs as a generator
//! ([`generator`], journal/D-044).
//!
//! `TR1` gates the notes (`GATE`), `TR2` accents them (`ACC`), `TR3` makes
//! them slide (`SLIDE`); the routing page may plug other triggers or the
//! ports of another instance in (journal/D-046, D-048). A rising gate
//! strikes a note: the envelopes start again, and `ACC` high then (or in
//! the next millisecond) accents it. A gate held from one note to the next
//! ties them: no new strike; with `LEGATO ON` the pitch then slides to the
//! new note, as the TB-303's does, and `SLIDE` high slides it whatever the
//! gate. A dropped gate lets the VCA fall silent.
//!
//! The sound comes out on `OUT` (A by default), the filter envelope, accent
//! included, on `ENV` (B). The left encoder picks a setting, the right one
//! changes it; every setting but `LEGATO` takes an input, chosen in the
//! submenu its click opens (journal/D-036). `NOTE` takes `CV1` at start,
//! added at one volt per octave, as `SUPERSAW`'s; `CUTOFF` follows its input
//! at one volt per octave too, so that a pitch tracks it.

pub mod dsp;
pub mod generator;

use core::fmt::Write as _;

use self::dsp::{
    Acid, FULL, HIGHEST_CUTOFF_HZ, LONGEST_DECAY_MS, LONGEST_SLIDE_MS, LOWEST_CUTOFF_HZ,
    NARROWEST_WIDTH, Note, SHORTEST_DECAY_MS, SHORTEST_SLIDE_MS, SQUARE_WIDTH,
};
use crate::apps::param::{ParamSpec, ParamValue, Refused, Unit};
use crate::apps::sound::Params;
use crate::apps::tone::{
    self, HIGHEST_NOTE, LOWEST_NOTE, frequency_from, note_name, pitch_permille,
};
use crate::apps::{App, AppId, InputKind, InputPort, InputSnapshot, Port, TickContext};
use crate::audio::MilliHertz;
use crate::fixed;
use crate::fmt::{TextBuf, write_volts};
use crate::framebuffer::{FrameBuffer, ROW_HEIGHT, WIDTH_I32};
use crate::gfx::controls::{LIST_LEFT, SCROLL_WIDTH, TITLE_LEFT, row_highlight, scroll_bar};
use crate::gfx::{self, Ink, Point};
use crate::modulation::editor::Param;
use crate::modulation::slots::Modulations;
use crate::modulation::{Assign, AssignLine, Rate, Source};
use crate::platform::{Button, CvChannel, MilliVolts};
use crate::text::fonts::FONT_5X8;
use crate::text::{self, Alignment, TextStyle};

/// The note at start, C2: a bass line.
pub const DEFAULT_NOTE: u8 = 36;

/// The highest peak level of the sawtooth into the filter.
pub const MAX_LEVEL_MV: MilliVolts = 3_000;

/// What one detent changes an amount by: one percent.
pub const AMOUNT_STEP: i32 = 10;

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
    Wave,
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
}

impl Setting {
    /// Every setting, top to bottom.
    pub const ALL: [Self; 12] = [
        Self::Note,
        Self::Wave,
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
    ];

    /// The label on screen.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Note => "NOTE",
            Self::Wave => "WAVE",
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
        }
    }

    /// Where this setting's input is kept, its rank among the assignable
    /// parameters (journal/D-045): every setting before `LEGATO`, which
    /// takes none.
    const fn input_slot(self) -> Option<usize> {
        match self {
            Self::Legato => None,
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
            // 20 % a volt, as `SUPERSAW`'s amounts.
            Self::Wave | Self::Resonance | Self::EnvMod | Self::Accent | Self::Drive => {
                Rate::new((0, FULL as i32), 0, (1, 5))
            }
            // Its course from 5 to 50 % over 5 V, as `SUPERSAW`'s.
            Self::Width => Rate::new(
                (NARROWEST_WIDTH as i32, SQUARE_WIDTH as i32),
                NARROWEST_WIDTH as i32,
                (9, 100),
            ),
            // 0 to 3 V over 5 V.
            Self::Level => Rate::new((0, MAX_LEVEL_MV), 0, (3, 5)),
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
        Setting::Note => Some(tone::NOTE_SWEEP),
        setting => setting.rate().map(Rate::sweep),
    }
}

/// An amount from 0 to 100 %, in thousandths, that takes an input.
#[allow(clippy::cast_possible_wrap)]
// A thousand at most.
const fn amount_spec(name: &'static str) -> ParamSpec {
    ParamSpec::number(name, (0, FULL as i32), AMOUNT_STEP, 1, Unit::Percent).assignable()
}

/// What `ACID` is set by (journal/D-043), in the order of the screen: one
/// per [`Setting`]. Amounts are in thousandths, read as percent with one
/// decimal; the cutoff too, on its course in octaves; times in
/// milliseconds; the level in millivolts, read as volts.
#[allow(clippy::cast_possible_wrap)]
// Every bound here is in the thousands at most.
pub const PARAM_SPECS: [ParamSpec; 12] = [
    ParamSpec::number(
        "NOTE",
        (LOWEST_NOTE as i32, HIGHEST_NOTE as i32),
        1,
        0,
        Unit::Note,
    )
    .assignable(),
    amount_spec("WAVE"),
    ParamSpec::number(
        "WIDTH",
        (NARROWEST_WIDTH as i32, SQUARE_WIDTH as i32),
        AMOUNT_STEP,
        1,
        Unit::Percent,
    )
    .assignable(),
    ParamSpec::number("LEVEL", (0, MAX_LEVEL_MV), 100, 3, Unit::Volts).assignable(),
    amount_spec("CUTOFF"),
    amount_spec("RESO"),
    amount_spec("ENV MOD"),
    ParamSpec::number(
        "DECAY",
        (SHORTEST_DECAY_MS as i32, LONGEST_DECAY_MS as i32),
        20,
        0,
        Unit::Milliseconds,
    )
    .assignable(),
    amount_spec("ACCENT"),
    ParamSpec::number(
        "SLIDE",
        (SHORTEST_SLIDE_MS as i32, LONGEST_SLIDE_MS as i32),
        5,
        0,
        Unit::Milliseconds,
    )
    .assignable(),
    amount_spec("DRIVE"),
    ParamSpec::toggle("LEGATO"),
];

/// What `ACID` plays once its inputs moved its settings, and the note under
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
const DEFAULT_ASSIGNS: [Assign; 11] = [
    Assign {
        input: Some(Source::Jack(CvChannel::One)),
        ..Assign::NONE
    },
    Assign::NONE,
    Assign::NONE,
    Assign::NONE,
    Assign::NONE,
    Assign::NONE,
    Assign::NONE,
    Assign::NONE,
    Assign::NONE,
    Assign::NONE,
    Assign::NONE,
];

/// The panel's value of each setting at start, `NOTE` to `DRIVE`, then
/// `LEGATO` as 1: C2, a sawtooth, 1.5 V, a cutoff near 400 Hz, some
/// resonance and envelope, half an accent, the TB-303's 60 ms slide.
const DEFAULTS: [i32; 12] = [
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
];

/// Right edge of a setting's value, left of the input's name.
const VALUE_RIGHT: i32 = 98;

/// Settings shown per page: the oscillator's, the filter's, the playing's.
const PAGE_ROWS: usize = 4;

/// Pages of settings.
const PAGES: usize = Setting::ALL.len().div_ceil(PAGE_ROWS);

/// Top row of the lamps under the settings.
const LAMPS_TOP: i32 = 6 * ROW_HEIGHT;

/// The sound and its filter envelope, on A and B by default; a route may
/// turn either off to free the jack (journal/D-046). Both are rendered at
/// the audio rate: nothing another instance's assignment could read
/// (journal/D-048).
const PORTS: [Port; 2] = [Port::audio("OUT"), Port::audio("ENV")];

/// `TR1` gates the notes, `TR2` accents them, `TR3` slides them.
const INPUTS: [InputPort; 3] = [
    InputPort {
        name: "GATE",
        kind: InputKind::Trigger,
        lane: 0,
    },
    InputPort {
        name: "ACC",
        kind: InputKind::Trigger,
        lane: 1,
    },
    InputPort {
        name: "SLIDE",
        kind: InputKind::Trigger,
        lane: 2,
    },
];

/// One TB-303 style voice.
#[derive(Debug, Clone)]
pub struct AcidApp {
    selected: usize,
    /// The panel's value of each setting, in [`Setting::ALL`]'s order,
    /// `LEGATO` as 0 or 1.
    values: [i32; 12],
    /// The input of each setting that takes one, and the submenu.
    inputs: Modulations<11>,
    /// The note under way, as the voice takes it.
    note: Note,
    /// How long the gate has been high, saturating.
    held_micros: u32,
}

impl AcidApp {
    /// C2, a sawtooth through a resonant filter; `CV1` on the note, no note
    /// struck.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            selected: 0,
            values: DEFAULTS,
            inputs: Modulations::new(DEFAULT_ASSIGNS),
            note: Note {
                strike: 0,
                gate: false,
                glide: false,
                accented: false,
            },
            held_micros: 0,
        }
    }

    /// Consumes one snapshot and returns what the outputs carry.
    pub fn update(&mut self, input: &InputSnapshot) -> Params {
        self.follow_panel(input);
        self.inputs.read(input);
        self.follow_note(input);
        self.params()
    }

    /// The submenu follows the panel while it is open; otherwise the left
    /// encoder picks a setting, the right one changes it, and its click
    /// opens the setting's submenu.
    fn follow_panel(&mut self, input: &InputSnapshot) {
        if self.inputs.follow(input, sweep(self.selected())) {
            return;
        }
        let pick = i32::try_from(self.selected).unwrap_or(0) + i32::from(input.controls.delta(0));
        let last = i32::try_from(Setting::ALL.len() - 1).unwrap_or(0);
        self.selected = usize::try_from(pick.clamp(0, last)).unwrap_or(0);
        if let (true, Some(slot)) = (
            input.buttons.tapped(Button::RightEncoder),
            self.selected().input_slot(),
        ) {
            self.inputs.open(slot);
        }
        let turn = input.controls.delta(1);
        if turn != 0 {
            self.change(self.selected(), i32::from(turn));
        }
    }

    /// Turns `setting` by `detents`.
    fn change(&mut self, setting: Setting, detents: i32) {
        let index = setting as usize;
        if setting == Setting::Legato {
            // Any detent flips it.
            self.values[index] = 1 - self.values[index];
            return;
        }
        if let ParamValue::Number(value) = self.get(index).unwrap_or(ParamValue::Number(0))
            && let Some((low, high, step)) = number_bounds(index)
        {
            self.values[index] = (value + detents * step).clamp(low, high);
        }
    }

    /// Follows the gate, the accent and the slide: a rising gate strikes a
    /// note, accented if `ACC` is high then or within [`SETTLE_MICROS`]; the
    /// pitch slides while `SLIDE` is high, or with `LEGATO ON` once the gate
    /// has been high that long.
    fn follow_note(&mut self, input: &InputSnapshot) {
        let [gate, accent, slide, _] = input.triggers;
        if gate && !self.note.gate {
            self.note.strike = self.note.strike.wrapping_add(1);
            self.note.accented = accent;
            self.held_micros = 0;
        } else if gate {
            self.held_micros = self.held_micros.saturating_add(input.elapsed_micros);
            if self.held_micros < SETTLE_MICROS {
                self.note.accented |= accent;
            }
        }
        self.note.gate = gate;
        self.note.glide = slide || (self.legato() && gate && self.held_micros >= SETTLE_MICROS);
    }

    /// What the outputs carry.
    #[must_use]
    pub fn params(&self) -> Params {
        let amount = |setting| u16::try_from(self.played(setting)).unwrap_or(0);
        Params::acid(Acid {
            frequency: self.frequency(),
            wave: amount(Setting::Wave),
            width: amount(Setting::Width),
            cutoff: amount(Setting::Cutoff),
            resonance: amount(Setting::Resonance),
            env_mod: amount(Setting::EnvMod),
            decay_ms: amount(Setting::Decay),
            accent: amount(Setting::Accent),
            slide_ms: amount(Setting::Slide),
            drive: amount(Setting::Drive),
            amplitude: self.played(Setting::Level),
            note: self.note,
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

    /// The panel's value of `setting`, `LEGATO` as 0 or 1.
    #[must_use]
    pub const fn value(&self, setting: Setting) -> i32 {
        self.values[setting as usize]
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
    pub fn assign(&self, setting: Setting) -> Option<&Assign> {
        setting.input_slot().map(|slot| self.inputs.assign(slot))
    }

    /// The field picked in the selected setting's input submenu, `None`
    /// while it is closed.
    #[must_use]
    pub const fn assigning(&self) -> Option<AssignLine> {
        self.inputs.line()
    }

    /// The panel's value of `setting` moved by its input, if it has one.
    #[must_use]
    pub fn played(&self, setting: Setting) -> i32 {
        let panel = self.value(setting);
        match (
            setting.rate(),
            setting
                .input_slot()
                .and_then(|slot| self.inputs.reading(slot)),
        ) {
            (Some(rate), Some((millivolts, effect))) => rate.apply(panel, millivolts, effect),
            _ => panel,
        }
    }

    /// The pitch played: the note and its input.
    #[must_use]
    pub fn frequency(&self) -> MilliHertz {
        let note = u8::try_from(self.value(Setting::Note)).unwrap_or(DEFAULT_NOTE);
        Setting::Note
            .input_slot()
            .and_then(|slot| self.inputs.reading(slot))
            .map_or(tone::frequency(note, 0), |(millivolts, effect)| {
                frequency_from(note, millivolts, effect)
            })
    }

    /// Draws the title, a page of settings and their inputs, and the lamps
    /// of the note under way; the selected setting's input submenu over
    /// them while it is open.
    pub fn render(&self, frame: &mut FrameBuffer, _context: &TickContext) {
        frame.clear();
        let lit = TextStyle::lit(&FONT_5X8);
        let right = lit.aligned(Alignment::Right);
        let last = WIDTH_I32 - 1;
        text::draw(frame, "ACID", Point::new(TITLE_LEFT, 0), lit);
        let hertz = tone::write_hertz(self.frequency());
        text::draw(frame, hertz.as_str(), Point::new(last, 0), right);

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
            text::draw(frame, setting.label(), Point::new(LIST_LEFT + 1, top), lit);
            // A setting that follows its input has no use for the panel's
            // value: its input stands in its place.
            if !self.assign(setting).is_some_and(Assign::sets) {
                let value = self.value_text(setting, self.value(setting));
                text::draw(frame, value.as_str(), Point::new(VALUE_RIGHT, top), right);
            }
            if let Some(slot) = setting.input_slot() {
                self.inputs.draw_input(frame, slot, last - 1, top, lit);
            }
            if setting == self.selected() {
                row_highlight(frame, top, ROW_HEIGHT, Ink::Invert);
            }
        }
        self.draw_lamps(frame);
        if self.inputs.is_open() {
            self.render_submenu(frame);
        }
    }

    /// The gate, the accent and the slide of the note under way, each a
    /// label and a round filled while it holds.
    fn draw_lamps(&self, frame: &mut FrameBuffer) {
        let lit = TextStyle::lit(&FONT_5X8);
        let lamps = [
            ("GATE", self.note.gate, 4),
            ("ACC", self.note.accented && self.note.gate, 48),
            ("SLIDE", self.note.glide, 86),
        ];
        for (label, on, left) in lamps {
            text::draw(frame, label, Point::new(left, LAMPS_TOP), lit);
            let end = left + FONT_5X8.width_of(label);
            let centre = Point::new(end + 4, LAMPS_TOP + 3);
            if on {
                gfx::fill_circle(frame, centre, 2, Ink::Lit);
            } else {
                gfx::circle(frame, centre, 2, Ink::Lit);
            }
        }
    }

    /// The selected setting's input submenu over the main screen: the
    /// setting, the value played now and where both sit in its course
    /// (journal/D-036).
    fn render_submenu(&self, frame: &mut FrameBuffer) {
        let setting = self.selected();
        let (now, panel, played) = if setting == Setting::Note {
            let note = u8::try_from(self.value(Setting::Note)).unwrap_or(DEFAULT_NOTE);
            (
                tone::write_hertz(self.frequency()),
                pitch_permille(tone::frequency(note, 0)),
                pitch_permille(self.frequency()),
            )
        } else {
            let played = self.played(setting);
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
        self.inputs.render(frame, &param);
    }

    /// `value` of `setting` as the screen shows it.
    fn value_text(&self, setting: Setting, value: i32) -> TextBuf<16> {
        let mut line = TextBuf::<16>::new();
        match setting {
            Setting::Note => {
                let note = note_name(u8::try_from(value).unwrap_or(DEFAULT_NOTE));
                let _ = write!(line, "{}", note.as_str());
            }
            Setting::Level => {
                let _ = write_volts(&mut line, value, 1);
                let _ = write!(line, " V");
                // A peak is never negative: drop the sign.
                let mut shown = TextBuf::<16>::new();
                let _ = write!(shown, "{}", line.as_str().trim_start_matches('+'));
                return shown;
            }
            Setting::Cutoff => write_cutoff(&mut line, cutoff_hertz(value)),
            Setting::Decay | Setting::Slide => {
                let _ = write!(line, "{value} MS");
            }
            Setting::Legato => {
                let _ = write!(line, "{}", if self.legato() { "ON" } else { "OFF" });
            }
            Setting::Wave
            | Setting::Width
            | Setting::Resonance
            | Setting::EnvMod
            | Setting::Accent
            | Setting::Drive => {
                let _ = write!(line, "{}%", (value + 5) / 10);
            }
        }
        line
    }
}

/// The bounds and the detent of number parameter `index`.
fn number_bounds(index: usize) -> Option<(i32, i32, i32)> {
    match PARAM_SPECS.get(index)?.kind {
        crate::apps::param::Kind::Number { min, max, step, .. } => Some((min, max, step)),
        _ => None,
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

impl App for AcidApp {
    /// Keeps the setting the panel picked during a freeze and the input
    /// submenu as it was left (journal/D-049); the values came through the
    /// parameter model. The note under way stays the live one's.
    fn adopt(&mut self, edited: &dyn core::any::Any) {
        if let Some(edited) = edited.downcast_ref::<Self>() {
            self.selected = edited.selected;
            self.inputs = edited.inputs;
        }
    }

    fn id(&self) -> AppId {
        AppId::Acid
    }

    fn param_specs(&self) -> &'static [ParamSpec] {
        &PARAM_SPECS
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

    fn observe(&self, index: usize) -> Option<ParamValue> {
        let value = match index {
            0 => ParamValue::Number(i32::try_from(self.frequency()).unwrap_or(i32::MAX)),
            1 => ParamValue::Number(
                i32::try_from(cutoff_hertz(self.played(Setting::Cutoff))).unwrap_or(0),
            ),
            2 => ParamValue::Toggle(self.note.gate),
            3 => ParamValue::Toggle(self.note.accented),
            4 => ParamValue::Toggle(self.note.glide),
            _ => return None,
        };
        Some(value)
    }

    fn assigns(&self) -> &[Assign] {
        self.inputs.as_slice()
    }

    fn assigns_mut(&mut self) -> &mut [Assign] {
        self.inputs.as_mut_slice()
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

    fn update(&mut self, input: &InputSnapshot) -> Params {
        AcidApp::update(self, input)
    }

    fn render(&self, frame: &mut FrameBuffer, context: &TickContext) {
        AcidApp::render(self, frame, context);
    }
}

impl Default for AcidApp {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests;
