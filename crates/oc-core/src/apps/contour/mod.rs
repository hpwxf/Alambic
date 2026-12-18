//! The `CONTOUR` applet (journal/D-066): a multi-model envelope generator
//! and two-quadrant CV modulator.
//!
//! Nine envelope models (`ADSR`, `AD`, `DADSR`, `VACTROL`, `DUCK`, `BOUNCE`,
//! `CYCLE`, `STEP`, `DOUBLE`), held by `GATE` (`MODE GATE`) or triggered by
//! its rising edges for a length free in milliseconds (`MODE SPAN`) or a
//! division of a clock (`MODE SYNC`: `CLOCK`, falling back to `GATE` when
//! `CLOCK` is `OFF`); under both, times are absolute or fractions of that
//! length (`TIME ABS` / `REL`).
//!
//! Four CV outputs (`PortSignal::Cv`, all readable by internal routing,
//! journal/D-048): `ENV` (0 to `LEVEL`, up to 5 V), `INV` (`LEVEL - ENV`),
//! `MOD` (two-quadrant CV VCA `IN × ENV / 5 V`), and `EOC` (5 ms, +5 V
//! end-of-cycle trigger).
//!
//! Three fixed pages of at most four rows: the model and its first settings on
//! page 1, the remaining model settings plus `SHAPE` and `LEVEL` on page 2,
//! and triggering (`MODE`, `SPAN` or `DIV`, `TIME`, `RETRIG`) on page 3. Under the
//! settings, the bottom `128 × 24` pixels show the envelope's full silhouette,
//! highlight the selected segment, and track the live playhead alongside
//! `GATE`, `ENV` and `EOC` indicators.
//!
//! Panel: the left encoder walks the settings shown, the right one changes
//! the selected one, the right switch opens its CV input submenu
//! (journal/D-036), and holding the left switch fires a manual gate/trigger.

pub mod engine;
pub mod preview;
pub mod view;

use core::fmt::Write as _;

use self::engine::{COUNT_INF, Config, Contour, FULL_SCALE_MV, MAX_TIME_US, MIN_TIME_US};
pub use self::engine::{Model, Outputs, Phase, Retrig, TrigMode};
use self::preview::{Highlight, Silhouette, sample};

use crate::acceleration::Turn;
use crate::apps::common::amount::{self, write_percent};
use crate::apps::common::level::{LEVEL_STEP_MV, level_text};
use crate::apps::common::note::text_end;
use crate::apps::fresh::{self, Blank, Unstarted};
use crate::apps::param::{ParamSpec, ParamValue, Refused, Unit};
use crate::apps::sound::Params;
use crate::apps::{
    App, AppId, InputKind, InputPort, InputSnapshot, InputSource, Port, Sourced, TickContext,
};
use crate::calibration::{CV_OUT_MAX_MV, CV_OUT_MIN_MV};
use crate::fixed;
use crate::fmt::TextBuf;
use crate::framebuffer::{FrameBuffer, ROW_HEIGHT, WIDTH_I32};
use crate::gfx::controls::{LIST_LEFT, SCROLL_WIDTH, TITLE_LEFT, row_highlight, scroll_bar};
use crate::gfx::{Ink, Point};
use crate::modulation::editor::Param;
use crate::modulation::pool::{AssignMenu, Assignments, AssignmentsMut};
use crate::modulation::{Assign, AssignLine, Rate};
use crate::platform::{Button, CV_CHANNELS, MilliVolts, TRIGGER_CHANNELS};
use crate::render_cache::RenderCache;
use crate::tempo::Tempo;
use crate::text::fonts::FONT_5X8;
use crate::text::{self, Alignment, TextStyle};
use crate::walk::Walk;

use self::view::COLUMNS;

/// Time range in hundredths of an octave above 1 ms: 13.3 octaves reaches 10 s.
pub const TIME_COURSE: i32 = 1_330;

/// Hundredths of an octave per octave (1 V/oct).
const UNITS_PER_OCTAVE: i32 = 100;

/// Curve range either side of linear, in percent (`-100` log to `+100` exp).
pub const MAX_CURVE: i32 = 100;

/// Maximum count setting (`1..=16`, `17` = `INF` for `CYCLE`).
pub const MAX_COUNT: i32 = COUNT_INF as i32;

/// Clock divisions for `SPAN` under `MODE SYNC`, shortest first: `(multiplier, divisor)`.
pub const DIVISIONS: [(u32, u32); 12] = [
    (1, 16),
    (1, 8),
    (1, 4),
    (1, 3),
    (1, 2),
    (2, 3),
    (3, 4),
    (1, 1),
    (3, 2),
    (2, 1),
    (4, 1),
    (8, 1),
];

/// Screen and parameter-choice names of [`DIVISIONS`].
pub const DIVISION_NAMES: [&str; DIVISIONS.len()] = [
    "/16", "/8", "/4", "/3", "/2", "X2/3", "X3/4", "/1", "X1.5", "X2", "X4", "X8",
];

/// Default synced division index: `/2`.
const DEFAULT_DIVISION: i32 = 4;

/// Model names, in [`Model::ALL`] order.
const MODEL_NAMES: [&str; Model::ALL.len()] = [
    Model::ALL[0].name(),
    Model::ALL[1].name(),
    Model::ALL[2].name(),
    Model::ALL[3].name(),
    Model::ALL[4].name(),
    Model::ALL[5].name(),
    Model::ALL[6].name(),
    Model::ALL[7].name(),
    Model::ALL[8].name(),
];

/// `MODE` names: the gate's own length, a triggered gate of a free length
/// (`SPAN`), or of a division of the clock (`SYNC`).
const MODE_NAMES: [&str; 3] = ["GATE", "SPAN", "SYNC"];

/// `MODE` under which the gate sets the length.
const MODE_GATE: i32 = 0;

/// `MODE` under which the length is a division of the clock.
const MODE_SYNC: i32 = 2;

/// `TIME` names: times in milliseconds, or fractions of `SPAN`.
const TIME_NAMES: [&str; 2] = ["ABS", "REL"];

/// Time position read as 100 % of `SPAN` under `TIME REL` (about 1 s under
/// `TIME ABS`).
const RELATIVE_UNITY: i32 = 1_000;

/// Retrigger mode names.
const RETRIG_NAMES: [&str; Retrig::ALL.len()] = [
    Retrig::ALL[0].name(),
    Retrig::ALL[1].name(),
    Retrig::ALL[2].name(),
];

/// Phase observable names.
const PHASE_NAMES: [&str; 10] = [
    Phase::Idle.name(),
    Phase::Delay.name(),
    Phase::Attack.name(),
    Phase::Hold.name(),
    Phase::Decay.name(),
    Phase::Sustain.name(),
    Phase::Release.name(),
    Phase::Surge.name(),
    Phase::Bounce.name(),
    Phase::Cycle.name(),
];

/// One setting of `CONTOUR`, in the order of [`PARAM_SPECS`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Setting {
    /// Active envelope model ([`Model::ALL`]).
    Model,
    /// Attack time (`1 ms` – `10 s`).
    Attack,
    /// Decay time (`1 ms` – `10 s`).
    Decay,
    /// Sustain level (`0` – `100 %`).
    Sustain,
    /// Release / recovery time (`1 ms` – `10 s`).
    Release,
    /// Pre-attack delay (`OFF`, `1 ms` – `10 s`).
    Delay,
    /// Peak hold duration (`OFF`, `1 ms` – `10 s`).
    Hold,
    /// Vactrol strike intensity (`0` – `100 %`).
    Strike,
    /// Vactrol slow-tail ring (`0` – `100 %`).
    Ring,
    /// Ducking depth (`0` – `100 %`).
    Depth,
    /// Bounce gravity (`0` – `100 %`, `50 %` even).
    Gravity,
    /// Bounce / cycle / step count (`1..=16`, `17` = `INF` on `CYCLE`).
    Count,
    /// Level where `DOUBLE`'s attack breaks off (`0` – `100 %`).
    Break,
    /// `DOUBLE`'s second rise, from `BREAK` to full (`1 ms` – `10 s`).
    Surge,
    /// Segment curve (`-100 %` log to `+100 %` exp).
    Shape,
    /// Peak output level (`0.0` – `5.0 V`).
    Level,
    /// How the length is set: `GATE`, `SPAN` or `SYNC`.
    Mode,
    /// Triggered gate duration under `MODE SPAN` (`1 ms` – `10 s`).
    Span,
    /// Times in milliseconds (`ABS`) or as fractions of `SPAN` (`REL`),
    /// under `MODE SPAN` and `SYNC`.
    Time,
    /// Retrigger behaviour (`CONT`, `RESET`, `OFF`).
    Retrig,
    /// Clock division for `SPAN` under `MODE SYNC`.
    Division,
}

impl Setting {
    /// Every setting, in the order of [`PARAM_SPECS`].
    pub const ALL: [Self; 21] = [
        Self::Model,
        Self::Attack,
        Self::Decay,
        Self::Sustain,
        Self::Release,
        Self::Delay,
        Self::Hold,
        Self::Strike,
        Self::Ring,
        Self::Depth,
        Self::Gravity,
        Self::Count,
        Self::Break,
        Self::Surge,
        Self::Shape,
        Self::Level,
        Self::Mode,
        Self::Span,
        Self::Time,
        Self::Retrig,
        Self::Division,
    ];

    /// Screen, probe and patch-file label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        PARAM_SPECS[self as usize].name
    }

    /// Rank among the 16 assignable settings (`0..16`, matching `slot_of`),
    /// `None` for non-assignable choices.
    const fn input_slot(self) -> Option<usize> {
        let slot = match self {
            Self::Model | Self::Mode | Self::Time | Self::Retrig | Self::Division => {
                return None;
            }
            Self::Attack => 0,
            Self::Decay => 1,
            Self::Sustain => 2,
            Self::Release => 3,
            Self::Delay => 4,
            Self::Hold => 5,
            Self::Strike => 6,
            Self::Ring => 7,
            Self::Depth => 8,
            Self::Gravity => 9,
            Self::Count => 10,
            Self::Break => 11,
            Self::Surge => 12,
            Self::Shape => 13,
            Self::Level => 14,
            Self::Span => 15,
        };
        Some(slot)
    }

    /// How a CV input scales this setting; `None` for choices.
    const fn rate(self) -> Option<Rate> {
        match self {
            Self::Model | Self::Mode | Self::Time | Self::Retrig | Self::Division => None,
            Self::Attack
            | Self::Decay
            | Self::Release
            | Self::Delay
            | Self::Hold
            | Self::Surge
            | Self::Span => Some(TIME_RATE),
            Self::Sustain
            | Self::Strike
            | Self::Ring
            | Self::Depth
            | Self::Gravity
            | Self::Break => Some(amount::RATE),
            Self::Count => Some(COUNT_RATE),
            Self::Shape => Some(SHAPE_RATE),
            Self::Level => Some(ENV_LEVEL_RATE),
        }
    }

    /// Choice names when this setting is a choice.
    const fn names(self) -> Option<&'static [&'static str]> {
        match self {
            Self::Model => Some(&MODEL_NAMES),
            Self::Mode => Some(&MODE_NAMES),
            Self::Time => Some(&TIME_NAMES),
            Self::Retrig => Some(&RETRIG_NAMES),
            Self::Division => Some(&DIVISION_NAMES),
            _ => None,
        }
    }

    /// Which part of the contour silhouette to highlight when this setting is selected.
    const fn highlight(self) -> Highlight {
        match self {
            Self::Delay => Highlight::Delay,
            Self::Attack | Self::Strike => Highlight::Attack,
            Self::Hold => Highlight::Hold,
            Self::Decay => Highlight::Decay,
            Self::Sustain | Self::Span => Highlight::Sustain,
            Self::Release => Highlight::Release,
            Self::Break | Self::Surge => Highlight::Surge,
            Self::Shape | Self::Level | Self::Ring | Self::Depth | Self::Gravity | Self::Count => {
                Highlight::All
            }
            Self::Model | Self::Mode | Self::Time | Self::Retrig | Self::Division => {
                Highlight::None
            }
        }
    }
}

/// Time modulation: 1 V/oct across `0..=TIME_COURSE`.
const TIME_RATE: Rate = Rate::new((0, TIME_COURSE), 0, (UNITS_PER_OCTAVE, 1_000));

/// Count modulation: ~3 steps per volt over `0..5 V`.
const COUNT_RATE: Rate = Rate::new((1, MAX_COUNT), 1, (16, 5_000));

/// Curve modulation: 40 % per volt (`-2.5 V` = `-100 %`, `+2.5 V` = `+100 %`).
const SHAPE_RATE: Rate = Rate::new((-MAX_CURVE, MAX_CURVE), 0, (40, 1_000));

/// Envelope peak level modulation: 1 V/V across `0..=5.0 V`.
const ENV_LEVEL_RATE: Rate = Rate::new((0, FULL_SCALE_MV), 0, (1, 1));

/// Helper for a 1 ms – 10 s assignable time parameter.
const fn time_spec(name: &'static str) -> ParamSpec {
    ParamSpec::number(name, (0, TIME_COURSE), 10, 2, Unit::Octaves).assignable()
}

/// Parameter model of `CONTOUR` (journal/D-043, D-066): 16 assignable numbers
/// (matching `modulation::pool::MAX_SLOTS`) plus 5 choices.
pub const PARAM_SPECS: [ParamSpec; 21] = [
    ParamSpec::choice("MODEL", &MODEL_NAMES),
    time_spec("ATTACK"),
    time_spec("DECAY"),
    amount::spec("SUSTAIN"),
    time_spec("RELEASE"),
    time_spec("DELAY"),
    time_spec("HOLD"),
    amount::spec("STRIKE"),
    amount::spec("RING"),
    amount::spec("DEPTH"),
    amount::spec("GRAVITY"),
    ParamSpec::number("COUNT", (1, MAX_COUNT), 1, 0, Unit::None).assignable(),
    amount::spec("BREAK"),
    time_spec("SURGE"),
    ParamSpec::number("SHAPE", (-MAX_CURVE, MAX_CURVE), 5, 0, Unit::Percent).assignable(),
    ParamSpec::number("LEVEL", (0, FULL_SCALE_MV), LEVEL_STEP_MV, 3, Unit::Volts).assignable(),
    ParamSpec::choice("MODE", &MODE_NAMES),
    time_spec("SPAN"),
    ParamSpec::choice("TIME", &TIME_NAMES),
    ParamSpec::choice("RETRIG", &RETRIG_NAMES),
    ParamSpec::choice("DIV", &DIVISION_NAMES),
];

/// Live read-only values exposed to the probe.
pub const OBSERVABLES: [ParamSpec; 3] = [
    ParamSpec::number("ENV NOW", (0, FULL_SCALE_MV), 1, 3, Unit::Volts),
    ParamSpec::number("MOD NOW", (CV_OUT_MIN_MV, CV_OUT_MAX_MV), 1, 3, Unit::Volts),
    ParamSpec::choice("PHASE", &PHASE_NAMES),
];

/// Default panel values at start: ADSR (`10 ms` / `200 ms` / `60 %` / `300 ms`),
/// slight exponential curve (`+40 %`), `5.0 V`, `MODE GATE`, `200 ms` span, `TIME ABS`,
/// `CONT` retrigger, `/2` division.
const DEFAULTS: [i32; 21] = [
    0,     // MODEL: ADSR
    330,   // ATTACK: ~10 ms
    760,   // DECAY: ~200 ms
    600,   // SUSTAIN: 60 %
    820,   // RELEASE: ~300 ms
    560,   // DELAY: ~50 ms
    0,     // HOLD: OFF
    700,   // STRIKE: 70 %
    600,   // RING: 60 %
    800,   // DEPTH: 80 %
    750,   // GRAVITY: 75 %
    4,     // COUNT: 4
    450,   // BREAK: 45 %
    750,   // SURGE: ~180 ms
    40,    // SHAPE: +40 %
    5_000, // LEVEL: 5.0 V
    0,     // MODE: GATE
    760,   // SPAN: ~200 ms
    0,     // TIME: ABS
    0,     // RETRIG: CONT
    DEFAULT_DIVISION,
];

/// Page 1 rows per model: `MODEL` plus its first three settings.
const ADSR_P1: [Setting; 4] = [
    Setting::Model,
    Setting::Attack,
    Setting::Decay,
    Setting::Sustain,
];
const AD_P1: [Setting; 4] = [
    Setting::Model,
    Setting::Attack,
    Setting::Hold,
    Setting::Decay,
];
const DADSR_P1: [Setting; 4] = [
    Setting::Model,
    Setting::Delay,
    Setting::Attack,
    Setting::Decay,
];
const VACTROL_P1: [Setting; 4] = [
    Setting::Model,
    Setting::Strike,
    Setting::Decay,
    Setting::Ring,
];
const DUCK_P1: [Setting; 4] = [
    Setting::Model,
    Setting::Depth,
    Setting::Attack,
    Setting::Release,
];
const BOUNCE_P1: [Setting; 4] = [
    Setting::Model,
    Setting::Decay,
    Setting::Gravity,
    Setting::Count,
];
const CYCLE_P1: [Setting; 4] = [
    Setting::Model,
    Setting::Attack,
    Setting::Decay,
    Setting::Count,
];
const STEP_P1: [Setting; 4] = [
    Setting::Model,
    Setting::Attack,
    Setting::Hold,
    Setting::Decay,
];
const DOUBLE_P1: [Setting; 4] = [
    Setting::Model,
    Setting::Attack,
    Setting::Break,
    Setting::Surge,
];

/// Page 2 rows per model: remaining model settings plus `SHAPE` and `LEVEL`.
const ADSR_P2: [Setting; 3] = [Setting::Release, Setting::Shape, Setting::Level];
const COMMON_P2: [Setting; 2] = [Setting::Shape, Setting::Level];
const DADSR_P2: [Setting; 4] = [
    Setting::Sustain,
    Setting::Release,
    Setting::Shape,
    Setting::Level,
];
const STEP_P2: [Setting; 3] = [Setting::Count, Setting::Shape, Setting::Level];
const DOUBLE_P2: [Setting; 3] = [Setting::Decay, Setting::Shape, Setting::Level];

/// Page 3 rows: common triggering controls.
const TRIG_P3: [Setting; 4] = [Setting::Mode, Setting::Span, Setting::Time, Setting::Retrig];

/// Pages of settings.
const PAGES: usize = 3;

/// Maximum rows per page.
pub const PAGE_ROWS: usize = 4;

/// Right edge of a setting's value, left of the input assignment column.
const VALUE_RIGHT: i32 = 98;

/// Left edge of the tempo readout in the title bar under `MODE SYNC`.
const RATE_LEFT: i32 = 52;

/// The widest value `SHAPE` shows.
const SHAPE_WIDEST: &str = "-100%";

/// Left edge of the curve drawn beside `SHAPE`: centred between where its
/// label ends and where its widest value begins, fixed whatever the value.
const SHAPE_ICON_LEFT: i32 = {
    let label_end = text_end(LIST_LEFT + 1, "SHAPE");
    let value_left = VALUE_RIGHT - text_end(0, SHAPE_WIDEST) + 1;
    (label_end + value_left - view::SHAPE_ICON_WIDTH) / 2
};

// The curve clears its label and the widest value by a pixel at least.
const _: () = assert!(
    text_end(LIST_LEFT + 1, "SHAPE") < SHAPE_ICON_LEFT
        && SHAPE_ICON_LEFT + view::SHAPE_ICON_WIDTH < VALUE_RIGHT - text_end(0, SHAPE_WIDEST)
);

/// Four CV output ports: all readable by internal routing (journal/D-048).
const PORTS: [Port; 4] = [
    Port::cv("ENV"),
    Port::cv("INV"),
    Port::cv("MOD"),
    Port::cv("EOC"),
];

/// The trigger lane `CLOCK` reads.
const CLOCK_LANE: usize = 1;

/// The CV lane `IN` reads.
const IN_LANE: usize = 0;

/// Three input ports: `GATE` on `TR1`, `CLOCK` and `IN` `OFF` at start.
const INPUTS: [InputPort; 3] = [
    InputPort::new("GATE", InputKind::Trigger, 0),
    InputPort::new("CLOCK", InputKind::Trigger, CLOCK_LANE).reading(InputSource::Off),
    InputPort::new("IN", InputKind::Cv, IN_LANE).reading(InputSource::Off),
];

/// Settings currently shown across the three pages, kept without heap allocation.
#[derive(Debug, Clone, Copy, Default)]
struct Shown {
    settings: [Option<Setting>; Setting::ALL.len()],
    len: usize,
}

impl Shown {
    fn push(&mut self, setting: Setting) {
        if let Some(slot) = self.settings.get_mut(self.len) {
            *slot = Some(setting);
            self.len += 1;
        }
    }

    fn position(&self, setting: Setting) -> Option<usize> {
        self.settings[..self.len]
            .iter()
            .position(|&shown| shown == Some(setting))
    }

    fn at(&self, index: usize) -> Setting {
        self.settings
            .get(index.min(self.len.saturating_sub(1)))
            .copied()
            .flatten()
            .unwrap_or(Setting::Model)
    }
}

/// Multi-model envelope generator and two-quadrant CV modulator (`CONTOUR`).
#[derive(Debug, Clone)]
pub struct ContourApp {
    selected: Setting,
    values: [i32; Setting::ALL.len()],
    assign_menu: AssignMenu,
    contour: Contour,
    tempo: Tempo,
    /// Which input lanes read something: unless `CLOCK` (trigger lane 1)
    /// does, `GATE` drives `Tempo`; unless `IN` (CV lane 0) does, `MOD`
    /// carries the gate played.
    sourced: Sourced,
    /// Previous level of the active clock source for rising-edge detection.
    prev_clock: bool,
    /// Last effective `GATE` level (input or manual left-encoder press), for the screen lamp.
    gate_high: bool,
    /// Last computed four CV outputs, for observables and the screen bargraph.
    outputs: Outputs,
    /// Last config prepared on `update`, reused by `render` for the silhouette.
    last_config: Config,
}

impl ContourApp {
    /// A fresh `CONTOUR` applet at its default `ADSR` settings.
    #[must_use]
    pub fn new() -> Self {
        fresh::blank(Self::blank).start()
    }

    /// Constant initial state, started only through [`fresh`] (journal/D-057).
    pub const fn blank(token: Blank) -> Unstarted<Self> {
        Unstarted::new(
            Self {
                selected: Setting::Model,
                values: DEFAULTS,
                assign_menu: AssignMenu::new(),
                contour: Contour::new(),
                tempo: Tempo::with_max_period(MAX_TIME_US),
                sourced: Sourced {
                    cv: [false; CV_CHANNELS],
                    triggers: [false; TRIGGER_CHANNELS],
                },
                prev_clock: false,
                gate_high: false,
                outputs: Outputs {
                    env_mv: 0,
                    inv_mv: FULL_SCALE_MV,
                    mod_mv: 0,
                    eoc_mv: 0,
                    gate_mv: 0,
                },
                last_config: Config {
                    model: Model::Adsr,
                    attack_us: 10_000,
                    decay_us: 200_000,
                    sustain: 600,
                    release_us: 300_000,
                    delay_us: 50_000,
                    hold_us: 0,
                    strike: 700,
                    ring: 600,
                    depth: 800,
                    gravity: 750,
                    count: 4,
                    break_level: 450,
                    surge_us: 180_000,
                    curve: 40,
                    level_mv: FULL_SCALE_MV,
                    trig_mode: TrigMode::Gate,
                    span_us: 200_000,
                    retrig: Retrig::Continue,
                },
            },
            token,
        )
    }

    /// Active envelope model.
    #[must_use]
    pub fn model(&self) -> Model {
        usize::try_from(self.value(Setting::Model))
            .ok()
            .map_or(Model::Adsr, Model::from_index)
    }

    /// Selected setting on the panel.
    #[must_use]
    pub const fn selected(&self) -> Setting {
        self.selected
    }

    /// Current page index (`0..3`).
    #[must_use]
    pub fn page(&self) -> usize {
        (0..PAGES)
            .find(|&page| self.rows(page).contains(&self.selected))
            .unwrap_or(0)
    }

    /// Panel value of `setting` (choices by index).
    #[must_use]
    pub const fn value(&self, setting: Setting) -> i32 {
        self.values[setting as usize]
    }

    /// Whether `MODE` is `SYNC`: `SPAN` a division of the clock.
    #[must_use]
    pub const fn synced(&self) -> bool {
        self.value(Setting::Mode) == MODE_SYNC
    }

    /// Whether a trigger opens a gate of its own length (`MODE SPAN` or
    /// `SYNC`), rather than the gate setting it.
    #[must_use]
    pub const fn triggered(&self) -> bool {
        self.value(Setting::Mode) != MODE_GATE
    }

    /// Whether a trigger opens a gate of its own length now: under `MODE
    /// SPAN`, or under `SYNC` once the clock's rate is measured. Until then
    /// `SYNC` plays as `GATE`, with neither `DIV` nor a hidden `SPAN`.
    #[must_use]
    pub fn spanned(&self) -> bool {
        match self.value(Setting::Mode) {
            MODE_GATE => false,
            MODE_SYNC => self.tempo.period_micros().is_some(),
            _ => true,
        }
    }

    /// Whether times are fractions of `SPAN`: `TIME REL` while a trigger
    /// opens a gate of its own length ([`Self::spanned`]).
    #[must_use]
    pub fn relative(&self) -> bool {
        self.spanned() && self.value(Setting::Time) != 0
    }

    /// Active phase of the running envelope.
    #[must_use]
    pub const fn phase(&self) -> Phase {
        self.contour.phase()
    }

    /// Last emitted four CV levels.
    #[must_use]
    pub const fn outputs(&self) -> Outputs {
        self.outputs
    }

    /// Measured clock tempo (from `CLOCK` when routed, else from `GATE`).
    #[must_use]
    pub const fn tempo(&self) -> &Tempo {
        &self.tempo
    }

    /// Input assigned to `setting`, `None` for choices.
    #[must_use]
    pub fn assign(&self, setting: Setting, assigned: &Assignments<'_>) -> Option<Assign> {
        setting.input_slot().map(|slot| assigned.assign(slot))
    }

    /// Open field of the CV assignment submenu, if open.
    #[must_use]
    pub const fn assigning(&self) -> Option<AssignLine> {
        self.assign_menu.line()
    }

    /// Panel value of `setting` moved by its CV input, if assigned.
    #[must_use]
    pub fn played(&self, setting: Setting, assigned: &Assignments<'_>) -> i32 {
        let panel = self.value(setting);
        let moved = match (
            setting.rate(),
            setting.input_slot().and_then(|slot| assigned.reading(slot)),
        ) {
            (Some(rate), Some((millivolts, effect))) => rate.apply(panel, millivolts, effect),
            _ => panel,
        };
        if setting == Setting::Count {
            let (low, high) = count_bounds(self.model());
            moved.clamp(low, high)
        } else {
            moved
        }
    }

    /// Rows displayed on `page`.
    #[must_use]
    pub fn rows(&self, page: usize) -> &'static [Setting] {
        match page {
            0 => match self.model() {
                Model::Adsr => &ADSR_P1,
                Model::Ad => &AD_P1,
                Model::Dadsr => &DADSR_P1,
                Model::Vactrol => &VACTROL_P1,
                Model::Duck => &DUCK_P1,
                Model::Bounce => &BOUNCE_P1,
                Model::Cycle => &CYCLE_P1,
                Model::Step => &STEP_P1,
                Model::Double => &DOUBLE_P1,
            },
            1 => match self.model() {
                Model::Adsr => &ADSR_P2,
                Model::Dadsr => &DADSR_P2,
                Model::Step => &STEP_P2,
                Model::Double => &DOUBLE_P2,
                _ => &COMMON_P2,
            },
            _ => &TRIG_P3,
        }
    }

    /// Consumes one tick and publishes the four CV levels (`ENV`, `INV`, `MOD`, `EOC`).
    pub fn update(&mut self, input: &InputSnapshot, assigned: &mut AssignmentsMut<'_>) -> Params {
        self.follow_panel(input, assigned);
        let assigned = &assigned.as_ref();
        self.assign_menu.read(input, assigned);

        let [gate_in, clock_in, ..] = input.triggers;
        // The debounced level: a contact's bounce must not retrigger.
        let manual_gate = !self.assign_menu.is_open() && input.buttons.held(Button::LeftEncoder);
        let gate_high = gate_in || manual_gate;
        self.gate_high = gate_high;

        // Track tempo from `CLOCK` when routed, falling back to `GATE`.
        let clock_signal = if self.sourced.triggers[CLOCK_LANE] {
            clock_in
        } else {
            gate_in
        };
        let clock_rising = clock_signal && !self.prev_clock;
        self.prev_clock = clock_signal;
        self.tempo.advance(input.elapsed_micros);
        if clock_rising {
            self.tempo.edge();
        }

        let config = self.config(assigned);
        self.last_config = config;
        let mod_in_mv = input.cv[IN_LANE];
        let mut outputs = self
            .contour
            .step(&config, gate_high, mod_in_mv, input.elapsed_micros);
        // `IN` reading nothing would make `MOD` a constant 0 V: it carries
        // the gate played instead, a trigger made a gate under `SPAN` or `SYNC`.
        if !self.sourced.cv[IN_LANE] {
            outputs.mod_mv = outputs.gate_mv;
        }
        self.outputs = outputs;

        Params::levels([
            outputs.env_mv,
            outputs.inv_mv,
            outputs.mod_mv,
            outputs.eoc_mv,
        ])
    }

    /// Builds the physical [`Config`] from the current panel values, tempo and CV assignments.
    #[must_use]
    pub fn config(&self, assigned: &Assignments<'_>) -> Config {
        let model = self.model();
        let amount =
            |setting| u16::try_from(self.played(setting, assigned).clamp(0, 1_000)).unwrap_or(0);
        let span_us = self.effective_span_us(assigned);
        let relative = self.relative();
        let time = |setting| {
            let position = self.played(setting, assigned);
            if relative {
                relative_micros(position, span_us)
            } else {
                time_micros(position)
            }
        };
        let optional_time = |setting| {
            if self.played(setting, assigned) <= 0 {
                0
            } else {
                time(setting)
            }
        };

        Config {
            model,
            attack_us: time(Setting::Attack),
            decay_us: time(Setting::Decay),
            sustain: amount(Setting::Sustain),
            release_us: time(Setting::Release),
            delay_us: optional_time(Setting::Delay),
            hold_us: optional_time(Setting::Hold),
            strike: amount(Setting::Strike),
            ring: amount(Setting::Ring),
            depth: amount(Setting::Depth),
            gravity: amount(Setting::Gravity),
            count: u8::try_from(self.played(Setting::Count, assigned)).unwrap_or(4),
            break_level: amount(Setting::Break),
            surge_us: time(Setting::Surge),
            curve: i16::try_from(
                self.played(Setting::Shape, assigned)
                    .clamp(-MAX_CURVE, MAX_CURVE),
            )
            .unwrap_or(0),
            level_mv: self
                .played(Setting::Level, assigned)
                .clamp(0, FULL_SCALE_MV),
            trig_mode: if self.spanned() {
                TrigMode::Trig
            } else {
                TrigMode::Gate
            },
            span_us,
            retrig: usize::try_from(self.value(Setting::Retrig))
                .ok()
                .map_or(Retrig::Continue, Retrig::from_index),
        }
    }

    /// Effective `SPAN` duration in microseconds: synced division of `Tempo`
    /// under `MODE SYNC` once a clock is measured, otherwise the free `SPAN`
    /// time; a CV assigned to `SPAN` still modulates either.
    fn effective_span_us(&self, assigned: &Assignments<'_>) -> u32 {
        let base_pos = if self.synced()
            && let Some(period) = self.tempo.period_micros()
        {
            let index = usize::try_from(self.value(Setting::Division))
                .unwrap_or(0)
                .min(DIVISIONS.len() - 1);
            let (mul, div) = DIVISIONS[index];
            let synced_us = u64::from(period) * u64::from(mul) / u64::from(div.max(1));
            let clamped_us =
                u32::try_from(synced_us.clamp(u64::from(MIN_TIME_US), u64::from(MAX_TIME_US)))
                    .unwrap_or(MAX_TIME_US);
            // If no CV is assigned to SPAN, return the exact synced microseconds directly.
            if Setting::Span
                .input_slot()
                .and_then(|slot| assigned.reading(slot))
                .is_none()
            {
                return clamped_us;
            }
            micros_to_position(clamped_us)
        } else {
            self.value(Setting::Span)
        };

        let modulated = match Setting::Span
            .input_slot()
            .and_then(|slot| assigned.reading(slot))
        {
            Some((mv, effect)) => TIME_RATE.apply(base_pos, mv, effect),
            None => base_pos,
        };
        time_micros(modulated)
    }

    /// Current silhouette of the active model, ready to draw or inspect in tests.
    #[must_use]
    pub fn silhouette(&self) -> Silhouette<COLUMNS> {
        sample::<COLUMNS>(
            &self.last_config,
            Some(&self.contour),
            self.selected.highlight(),
        )
    }

    /// Handles encoders and switches: submenu when open, else setting navigation and editing.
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
        // An inactive row keeps its value until its mode brings it back.
        if !self.panel_active(setting) {
            return;
        }
        if setting == Setting::Span && self.synced() {
            let detents = i32::from(input.controls.delta(1));
            let last = i32::try_from(DIVISIONS.len() - 1).unwrap_or(0);
            let idx = Setting::Division as usize;
            self.values[idx] = (self.values[idx] + detents).clamp(0, last);
        } else if let Some(names) = setting.names() {
            let detents = i32::from(input.controls.delta(1));
            let last = i32::try_from(names.len() - 1).unwrap_or(0);
            let idx = setting as usize;
            self.values[idx] = (self.values[idx] + detents).clamp(0, last);
        } else {
            let turn = input.turn(1);
            if !turn.is_still() {
                self.change(setting, turn);
            }
        }
    }

    /// Whether the panel edits `setting` now: `SPAN`'s row under `MODE GATE`,
    /// and `TIME` there too, show what they would set and keep it.
    fn panel_active(&self, setting: Setting) -> bool {
        match setting {
            Setting::Span | Setting::Time => self.triggered(),
            _ => true,
        }
    }

    /// Walks the visible settings, stopping at both ends: the list spans
    /// pages (journal/D-069).
    fn walk(&mut self, detents: i32) {
        let shown = self.shown();
        let at = shown.position(self.selected).unwrap_or(0);
        // Every page holds a row whatever the settings: paged, stopping.
        self.selected = shown.at(Walk::paged(shown.len, PAGES).moved(at, detents));
    }

    /// Collects all settings shown for the current model across all three pages.
    fn shown(&self) -> Shown {
        let mut shown = Shown::default();
        for page in 0..PAGES {
            for &setting in self.rows(page) {
                shown.push(setting);
            }
        }
        shown
    }

    /// Applies an accelerated turn to numeric setting `setting`, respecting model-specific bounds.
    fn change(&mut self, setting: Setting, turn: Turn) {
        let index = setting as usize;
        let next = PARAM_SPECS[index].turned(self.values[index], turn);
        self.values[index] = if setting == Setting::Count {
            let (low, high) = count_bounds(self.model());
            next.clamp(low, high)
        } else {
            next
        };
    }

    /// Draws the title bar, settings page, envelope silhouette and optional CV submenu.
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

        text::draw(frame, AppId::Contour.name(), Point::new(TITLE_LEFT, 0), lit);
        if self.synced()
            && let Some(rate) = self.tempo.bpm()
        {
            let mut bpm = TextBuf::<16>::new();
            let _ = write!(bpm, "{rate} BPM");
            text::draw(frame, bpm.as_str(), Point::new(RATE_LEFT, 0), lit);
        }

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
            // A setting that follows its input shows its input instead; an
            // inactive one says so, whatever its input.
            if !self.panel_active(setting)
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
                // The curve played, its input included, as the engine bends it.
                let shape = self
                    .played(Setting::Shape, assigned)
                    .clamp(-MAX_CURVE, MAX_CURVE);
                view::shape_icon(
                    frame,
                    SHAPE_ICON_LEFT,
                    top,
                    i16::try_from(shape).unwrap_or(0),
                );
            }
            if setting == self.selected {
                row_highlight(frame, top, ROW_HEIGHT, Ink::Invert);
            }
        }

        let silhouette = self.silhouette();
        view::draw(
            frame,
            &silhouette,
            self.gate_high,
            self.outputs.env_mv,
            self.contour.eoc_high(),
        );

        if self.assign_menu.is_open() {
            self.render_submenu(frame, assigned);
        }
    }

    /// Writes the time at `position`: in milliseconds, or under
    /// [`Self::relative`] as a percentage of `SPAN`.
    fn write_duration<const N: usize>(&self, line: &mut TextBuf<N>, position: i32) {
        if self.relative() {
            write_fraction(line, position, self.last_config.span_us);
        } else {
            write_time(line, time_micros(position));
        }
    }

    /// Formats `value` of `setting` for the main screen or submenu.
    fn value_text(&self, setting: Setting, value: i32) -> TextBuf<16> {
        let mut line = TextBuf::<16>::new();
        if setting == Setting::Span && !self.triggered() {
            // Under `MODE GATE` the gate sets the length.
            let _ = write!(line, "-");
            return line;
        }
        if setting == Setting::Span && self.synced() {
            let index = usize::try_from(self.value(Setting::Division))
                .unwrap_or(0)
                .min(DIVISION_NAMES.len() - 1);
            let _ = write!(line, "{}", DIVISION_NAMES[index]);
            return line;
        }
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
            Setting::Span => write_time(&mut line, time_micros(value)),
            Setting::Attack | Setting::Decay | Setting::Release | Setting::Surge => {
                self.write_duration(&mut line, value);
            }
            Setting::Delay | Setting::Hold => {
                if value <= 0 {
                    let _ = write!(line, "OFF");
                } else {
                    self.write_duration(&mut line, value);
                }
            }
            Setting::Count => {
                let (low, high) = count_bounds(self.model());
                let clamped = value.clamp(low, high);
                if self.model() == Model::Cycle && clamped >= MAX_COUNT {
                    let _ = write!(line, "INF");
                } else {
                    let _ = write!(line, "{clamped}");
                }
            }
            Setting::Shape => write_shape(&mut line, value),
            Setting::Level => return level_text(value),
            _ => write_percent(&mut line, value),
        }
        line
    }

    /// Renders the CV assignment submenu for the selected setting.
    fn render_submenu(&self, frame: &mut FrameBuffer, assigned: &Assignments<'_>) {
        let setting = self.selected;
        let played = self.played(setting, assigned);
        let permille = |value| setting.rate().map_or(0, |rate: Rate| rate.permille(value));
        let now = if setting == Setting::Span && self.synced() {
            let mut text = TextBuf::<16>::new();
            write_time(&mut text, self.effective_span_us(assigned));
            text
        } else {
            self.value_text(setting, played)
        };
        let param = Param {
            name: setting.label(),
            now: now.as_str(),
            zero_permille: if setting == Setting::Shape { 500 } else { 0 },
            panel_permille: permille(self.value(setting)),
            now_permille: permille(played),
        };
        self.assign_menu.render(frame, &param, assigned);
    }
}

/// Valid `COUNT` range for `model`.
#[must_use]
pub const fn count_bounds(model: Model) -> (i32, i32) {
    match model {
        Model::Step => (2, 16),
        Model::Cycle => (1, MAX_COUNT),
        _ => (1, 16),
    }
}

/// CV voltage range sweeping `setting` end to end; `None` for choices.
#[must_use]
pub fn sweep(setting: Setting) -> Option<(MilliVolts, MilliVolts)> {
    setting.rate().map(Rate::sweep)
}

/// Converts a time position (`0..=TIME_COURSE`, hundredths of an octave above 1 ms)
/// to microseconds (`1_000..=10_000_000`).
#[must_use]
pub fn time_micros(position: i32) -> u32 {
    let pos = i64::from(position.clamp(0, TIME_COURSE));
    let octaves = pos * i64::from(fixed::ONE) / i64::from(UNITS_PER_OCTAVE);
    let micros = i64::from(MIN_TIME_US) * fixed::exp2(octaves) / i64::from(fixed::ONE);
    u32::try_from(micros.clamp(i64::from(MIN_TIME_US), i64::from(MAX_TIME_US)))
        .unwrap_or(MAX_TIME_US)
}

/// Same as [`time_micros`], returning `0` (`OFF`) at position `0`.
#[must_use]
pub fn optional_time_micros(position: i32) -> u32 {
    if position <= 0 {
        0
    } else {
        time_micros(position)
    }
}

/// Converts a duration in microseconds back to its time position (`0..=TIME_COURSE`).
fn micros_to_position(micros: u32) -> i32 {
    let clamped = micros.clamp(MIN_TIME_US, MAX_TIME_US);
    let ratio = i64::from(clamped) * i64::from(fixed::ONE) / i64::from(MIN_TIME_US);
    let octaves = fixed::log2(ratio).unwrap_or(0);
    let pos = octaves * i64::from(UNITS_PER_OCTAVE) / i64::from(fixed::ONE);
    i32::try_from(pos.clamp(0, i64::from(TIME_COURSE))).unwrap_or(0)
}

/// The time at `position` under `TIME REL`: `span_us × 2^((position −
/// RELATIVE_UNITY) / 100)`, 1 V/oct as under `TIME ABS`, clamped to 1 ms –
/// 10 s.
#[must_use]
pub fn relative_micros(position: i32, span_us: u32) -> u32 {
    let octaves = i64::from(position.clamp(0, TIME_COURSE) - RELATIVE_UNITY)
        * i64::from(fixed::ONE)
        / i64::from(UNITS_PER_OCTAVE);
    let micros = i64::from(span_us) * fixed::exp2(octaves) / i64::from(fixed::ONE);
    u32::try_from(micros.clamp(i64::from(MIN_TIME_US), i64::from(MAX_TIME_US)))
        .unwrap_or(MAX_TIME_US)
}

/// Formats the fraction of `span_us` that `position` plays under `TIME REL`,
/// after the 1 ms – 10 s bounds: tenths of a percent below 10 % (`4.5%`),
/// whole percents above (`50%`).
fn write_fraction<const N: usize>(line: &mut TextBuf<N>, position: i32, span_us: u32) {
    let span_us = span_us.max(1);
    let played = relative_micros(position, span_us);
    // Thousandths of `SPAN`, rounded.
    let permille = (u64::from(played) * 1_000 + u64::from(span_us) / 2) / u64::from(span_us);
    let _ = if permille < 100 {
        write!(line, "{}.{}%", permille / 10, permille % 10)
    } else {
        write!(line, "{}%", (permille + 5) / 10)
    };
}

/// Formats a time in microseconds as `10MS` or `1.2S`.
fn write_time<const N: usize>(line: &mut TextBuf<N>, micros: u32) {
    let millis = (micros + 500) / 1_000;
    let _ = if millis < 1_000 {
        write!(line, "{millis}MS")
    } else {
        let tenths = (millis + 50) / 100;
        write!(line, "{}.{}S", tenths / 10, tenths % 10)
    };
}

/// Formats `SHAPE` (`-100..=+100`): `LIN` at 0, signed percent otherwise.
fn write_shape<const N: usize>(line: &mut TextBuf<N>, curve: i32) {
    let curve = curve.clamp(-MAX_CURVE, MAX_CURVE);
    let _ = match curve.cmp(&0) {
        core::cmp::Ordering::Equal => write!(line, "LIN"),
        core::cmp::Ordering::Greater => write!(line, "+{curve}%"),
        core::cmp::Ordering::Less => write!(line, "{curve}%"),
    };
}

impl App for ContourApp {
    fn start(&mut self, _: &Blank) {}

    fn adopt(&mut self, edited: &dyn core::any::Any) {
        if let Some(edited) = edited.downcast_ref::<Self>() {
            self.selected = edited.selected;
            self.assign_menu = edited.assign_menu;
        }
    }

    fn id(&self) -> AppId {
        AppId::Contour
    }

    fn param_specs(&self) -> &'static [ParamSpec] {
        &PARAM_SPECS
    }

    fn param_active(&self, index: usize) -> bool {
        let Some(&setting) = Setting::ALL.get(index) else {
            return false;
        };
        let mode = self.value(Setting::Mode);
        match setting {
            Setting::Span => mode != MODE_GATE && mode != MODE_SYNC,
            Setting::Division => mode == MODE_SYNC,
            // The row's CV input moves the face shown: the span under `SPAN`,
            // the synced span (by octaves) under `SYNC`, whose `SPAN` value
            // does not play.
            Setting::Time => self.spanned(),
            _ => self.shown().position(setting).is_some(),
        }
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
        let setting = Setting::ALL[index];
        match spec.check(value)? {
            ParamValue::Number(number) => {
                self.values[index] = if setting == Setting::Count {
                    let (low, high) = count_bounds(self.model());
                    number.clamp(low, high)
                } else {
                    number
                };
            }
            ParamValue::Choice(choice) => self.values[index] = i32::from(choice),
            ParamValue::Toggle(_) => {}
        }
        // Keep selection valid if `MODEL` was changed remotely through the probe.
        if self.shown().position(self.selected).is_none() {
            self.selected = Setting::Model;
        }
        self.get(index).ok_or(Refused::NoSuch)
    }

    fn observables(&self) -> &'static [ParamSpec] {
        &OBSERVABLES
    }

    fn observe(&self, index: usize, _assigned: &Assignments<'_>) -> Option<ParamValue> {
        match index {
            0 => Some(ParamValue::Number(self.outputs.env_mv)),
            1 => Some(ParamValue::Number(self.outputs.mod_mv)),
            2 => {
                let idx = match self.contour.phase() {
                    Phase::Idle => 0,
                    Phase::Delay => 1,
                    Phase::Attack => 2,
                    Phase::Hold => 3,
                    Phase::Decay => 4,
                    Phase::Sustain => 5,
                    Phase::Release => 6,
                    Phase::Surge => 7,
                    Phase::Bounce => 8,
                    Phase::Cycle => 9,
                };
                Some(ParamValue::Choice(idx))
            }
            _ => None,
        }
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

    fn set_sourced(&mut self, sourced: Sourced) {
        self.sourced = sourced;
    }

    fn update(&mut self, input: &InputSnapshot, assigned: &mut AssignmentsMut<'_>) -> Params {
        ContourApp::update(self, input, assigned)
    }

    fn render(
        &self,
        frame: &mut FrameBuffer,
        context: &TickContext,
        assigned: &Assignments<'_>,
        _cache: &mut RenderCache,
    ) {
        ContourApp::render(self, frame, context, assigned);
    }
}

impl Default for ContourApp {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::buttons::ButtonReader;
    use crate::modulation::slots::slot_of;
    use crate::testing::Standalone;

    #[test]
    fn every_assignable_setting_matches_its_slot_rank() {
        for (index, &setting) in Setting::ALL.iter().enumerate() {
            assert_eq!(
                setting.input_slot(),
                slot_of(&PARAM_SPECS, index),
                "slot mismatch for {setting:?}"
            );
        }
        let total = PARAM_SPECS.iter().filter(|spec| spec.assignable).count();
        assert_eq!(total, crate::modulation::pool::MAX_SLOTS);
    }

    /// Ticks `app` once per raw level of the left encoder's switch in
    /// `presses`, through the debouncer the engine runs.
    fn press_left(app: &mut Standalone<ContourApp>, presses: &[bool]) {
        let mut reader = ButtonReader::new();
        let mut input = InputSnapshot {
            elapsed_micros: 1_000,
            ..InputSnapshot::default()
        };
        for &down in presses {
            input.controls.button_down[Button::LeftEncoder.index()] = down;
            input.buttons = reader.update(&input.controls);
            app.update(&input);
        }
    }

    #[test]
    fn shape_shows_its_curve_between_its_label_and_its_value() {
        let mut app = Standalone::new(ContourApp::new());
        app.selected = Setting::Shape;
        let row = (1..)
            .zip(app.rows(app.page()))
            .find_map(|(row, &setting)| (setting == Setting::Shape).then_some(row))
            .expect("SHAPE is on its page");
        let top = row * ROW_HEIGHT;
        let mut frame = FrameBuffer::new();
        app.render(&mut frame, &crate::apps::TickContext::default());
        let columns = SHAPE_ICON_LEFT..SHAPE_ICON_LEFT + view::SHAPE_ICON_WIDTH;
        // The row is highlighted (inverted): the icon shows as unlit pixels.
        let drawn = columns
            .clone()
            .filter(|&x| (top..top + ROW_HEIGHT - 1).any(|y| !frame.pixel(x, y)))
            .count();
        assert_eq!(
            usize::try_from(view::SHAPE_ICON_WIDTH).unwrap(),
            drawn,
            "every column of the icon is drawn"
        );
    }

    #[test]
    fn manual_left_encoder_triggers_envelope() {
        let mut app = Standalone::new(ContourApp::new());
        press_left(&mut app, &[true; 15]);
        assert!(app.outputs().env_mv > 4_000);
        assert_ne!(app.phase(), Phase::Idle);
    }

    #[test]
    fn a_contact_bounce_fires_no_manual_gate() {
        let mut app = Standalone::new(ContourApp::new());
        let mut presses = [false; 20];
        presses[0] = true;
        presses[2] = true;
        press_left(&mut app, &presses);
        assert_eq!(app.phase(), Phase::Idle);
        assert_eq!(app.outputs().env_mv, 0);
    }

    /// `app` with `setting` set to the choice `index`.
    fn choose(app: &mut Standalone<ContourApp>, setting: Setting, index: u8) {
        app.set(setting as usize, ParamValue::Choice(index))
            .expect("a choice in range");
    }

    /// `app` with `setting` set to the number `value`.
    fn number(app: &mut Standalone<ContourApp>, setting: Setting, value: i32) {
        app.set(setting as usize, ParamValue::Number(value))
            .expect("a value in range");
    }

    /// Whether `setting` acts now, as the probe asks.
    fn active(app: &Standalone<ContourApp>, setting: Setting) -> bool {
        app.param_active(setting as usize)
    }

    #[test]
    fn it_starts_in_mode_gate_with_absolute_times_and_a_200_ms_span() {
        // Each default stands at its setting's rank in `DEFAULTS`: named
        // here setting by setting, so that a value moved to another rank
        // fails (the guide's "At start").
        let app = ContourApp::new();
        let expected = [
            (Setting::Model, 0),
            (Setting::Attack, 330),
            (Setting::Decay, 760),
            (Setting::Sustain, 600),
            (Setting::Release, 820),
            (Setting::Delay, 560),
            (Setting::Hold, 0),
            (Setting::Strike, 700),
            (Setting::Ring, 600),
            (Setting::Depth, 800),
            (Setting::Gravity, 750),
            (Setting::Count, 4),
            (Setting::Break, 450),
            (Setting::Surge, 750),
            (Setting::Shape, 40),
            (Setting::Level, 5_000),
            (Setting::Mode, MODE_GATE),
            (Setting::Span, 760),
            (Setting::Time, 0),
            (Setting::Retrig, 0),
            (Setting::Division, DEFAULT_DIVISION),
        ];
        assert_eq!(expected.len(), Setting::ALL.len());
        for (setting, value) in expected {
            assert_eq!(app.value(setting), value, "{}", setting.label());
        }
        assert_eq!(app.value(Setting::Mode), MODE_GATE);
        assert_eq!(app.value(Setting::Time), 0, "TIME ABS");
        assert!(!app.relative());
        assert_eq!(app.value(Setting::Retrig), 0, "RETRIG CONT");
        assert_eq!(app.value(Setting::Division), DEFAULT_DIVISION);
        assert_eq!(
            time_micros(app.value(Setting::Span)) / 1_000,
            194,
            "about 200 ms"
        );
    }

    #[test]
    fn mode_has_three_states_and_the_row_below_shows_the_one_in_use() {
        let mut app = Standalone::new(ContourApp::new());
        // GATE: the gate sets the length; nothing below acts.
        assert_eq!(
            app.value_text(Setting::Span, app.value(Setting::Span))
                .as_str(),
            "-"
        );
        for setting in [Setting::Span, Setting::Division, Setting::Time] {
            assert!(!active(&app, setting), "{setting:?} inactive under GATE");
        }
        // The panel leaves the inactive row alone.
        app.selected = Setting::Span;
        let before = (app.value(Setting::Span), app.value(Setting::Division));
        let mut input = InputSnapshot {
            elapsed_micros: 1_000,
            ..InputSnapshot::default()
        };
        input.controls.encoder_delta = [0, 3];
        app.update(&input);
        assert_eq!(
            (app.value(Setting::Span), app.value(Setting::Division)),
            before
        );

        // SPAN: a free length in milliseconds.
        choose(&mut app, Setting::Mode, 1);
        assert!(active(&app, Setting::Span) && active(&app, Setting::Time));
        assert!(!active(&app, Setting::Division));
        assert!(
            app.value_text(Setting::Span, app.value(Setting::Span))
                .as_str()
                .ends_with("MS")
        );

        // SYNC: a division of the clock; `TIME` waits for its rate.
        choose(&mut app, Setting::Mode, 2);
        assert!(active(&app, Setting::Division) && !active(&app, Setting::Time));
        assert!(!active(&app, Setting::Span));
        assert_eq!(
            app.value_text(Setting::Span, app.value(Setting::Span))
                .as_str(),
            "/2"
        );
    }

    #[test]
    fn relative_times_are_fractions_of_span() {
        let mut app = Standalone::new(ContourApp::new());
        choose(&mut app, Setting::Mode, 1);
        // SPAN 2^8 ms: away from 1 s, where `ABS` and `REL` read alike.
        number(&mut app, Setting::Span, 800);
        number(&mut app, Setting::Attack, 900);
        let absolute = app.config(&app.assigned());
        assert_eq!(absolute.attack_us, time_micros(900), "ABS: 2^9 ms");

        choose(&mut app, Setting::Time, 1);
        assert!(app.value_text(Setting::Attack, 900).as_str().ends_with('%'));
        let relative = app.config(&app.assigned());
        let half = relative.span_us / 2;
        assert!(
            relative.attack_us.abs_diff(half) <= half / 100,
            "REL: 900 is half of SPAN ({} us), got {} us",
            relative.span_us,
            relative.attack_us
        );
        assert!(relative.attack_us < absolute.attack_us / 3);
        // Halve SPAN: the attack follows.
        number(&mut app, Setting::Span, 700);
        let shorter = app.config(&app.assigned());
        assert!(shorter.attack_us.abs_diff(relative.attack_us / 2) <= relative.attack_us / 100);

        // Under GATE, TIME is inactive: times are absolute again.
        choose(&mut app, Setting::Mode, 0);
        assert_eq!(app.config(&app.assigned()).attack_us, time_micros(900));
    }

    #[test]
    fn under_sync_relative_times_follow_the_clock() {
        let mut app = Standalone::new(ContourApp::new());
        choose(&mut app, Setting::Mode, 2);
        choose(&mut app, Setting::Time, 1);
        // `/1`: SPAN is one clock period.
        choose(&mut app, Setting::Division, 7);
        number(&mut app, Setting::Attack, 1_000);
        let mut input = InputSnapshot {
            elapsed_micros: 1_000,
            ..InputSnapshot::default()
        };
        for tick in 0..201 {
            input.triggers[0] = tick % 100 == 0;
            app.update(&input);
        }
        let config = app.config(&app.assigned());
        assert_eq!(config.span_us, 100_000);
        assert!(
            config.attack_us.abs_diff(100_000) <= 1_000,
            "100 % of a 100 ms period, got {} us",
            config.attack_us
        );
    }

    /// `app` after `ticks` of 1 ms with a rising edge on `GATE` every
    /// `every` ticks, from the first.
    fn clocked(app: &mut Standalone<ContourApp>, every: u32, ticks: u32) {
        let mut input = InputSnapshot {
            elapsed_micros: 1_000,
            ..InputSnapshot::default()
        };
        for tick in 0..ticks {
            input.triggers[0] = tick % every == 0;
            app.update(&input);
        }
    }

    #[test]
    fn sync_plays_as_gate_until_the_clock_is_measured() {
        let mut app = Standalone::new(ContourApp::new());
        choose(&mut app, Setting::Mode, 2);
        choose(&mut app, Setting::Time, 1);
        // One edge: no rate yet, neither `DIV` nor the free `SPAN`.
        clocked(&mut app, 1_000, 1);
        let config = app.config(&app.assigned());
        assert_eq!(config.trig_mode, TrigMode::Gate);
        assert!(!app.relative(), "times absolute until it locks");
        assert_eq!(config.attack_us, time_micros(app.value(Setting::Attack)));
        assert!(!active(&app, Setting::Time));
        assert_eq!(
            app.value_text(Setting::Span, app.value(Setting::Span))
                .as_str(),
            "/2",
            "the row still shows the division, ready"
        );
        // The rate measured, whatever the mode was meanwhile.
        clocked(&mut app, 100, 201);
        assert_eq!(app.config(&app.assigned()).trig_mode, TrigMode::Trig);
        assert!(app.relative() && active(&app, Setting::Time));
    }

    #[test]
    fn the_tempo_is_measured_under_gate_too_and_up_to_10_s() {
        let mut app = Standalone::new(ContourApp::new());
        // Edges 5 s apart (12 BPM), `MODE GATE` meanwhile.
        clocked(&mut app, 5_000, 10_001);
        assert_eq!(app.tempo().period_micros(), Some(5_000_000));
        choose(&mut app, Setting::Mode, 2);
        choose(&mut app, Setting::Division, 7);
        let config = app.config(&app.assigned());
        assert_eq!(config.trig_mode, TrigMode::Trig);
        assert_eq!(config.span_us, 5_000_000, "/1 of 5 s");
    }

    #[test]
    fn a_relative_time_shows_what_plays_within_the_bounds() {
        let mut app = Standalone::new(ContourApp::new());
        choose(&mut app, Setting::Mode, 1);
        choose(&mut app, Setting::Time, 1);
        // SPAN about 5 ms: `ATTACK` 330 is 1 % of it, but plays 1 ms.
        number(&mut app, Setting::Span, 232);
        number(&mut app, Setting::Attack, 330);
        clocked(&mut app, 1_000, 1);
        assert_eq!(app.config(&app.assigned()).attack_us, 1_000);
        assert_eq!(app.value_text(Setting::Attack, 330).as_str(), "20%");
        // Within the bounds, the fraction itself.
        number(&mut app, Setting::Span, 1_000);
        clocked(&mut app, 1_000, 1);
        assert_eq!(app.value_text(Setting::Attack, 900).as_str(), "50%");
    }

    #[test]
    fn synced_span_follows_clock_period_and_falls_back_to_gate() {
        let mut app = Standalone::new(ContourApp::new());
        // `MODE SYNC`.
        app.set(Setting::Mode as usize, ParamValue::Choice(2))
            .unwrap();
        // Division `/2` (index 4) on a 100 ms clock => 50 ms span.
        app.set(Setting::Division as usize, ParamValue::Choice(4))
            .unwrap();

        let mut input = InputSnapshot {
            elapsed_micros: 1_000,
            ..InputSnapshot::default()
        };
        // Feed two rising edges on GATE 100 ms apart (CLOCK is OFF, so GATE feeds Tempo).
        for tick in 0..220 {
            input.triggers[0] = tick == 0 || tick == 100 || tick == 200;
            app.update(&input);
        }
        assert_eq!(app.tempo().period_micros(), Some(100_000));
        let span = app.effective_span_us(&app.assigned());
        assert_eq!(span, 50_000);
    }
}
