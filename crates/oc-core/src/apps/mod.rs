//! The applets the module can run, the ones running, and which has the
//! focus.
//!
//! [`MAX_INSTANCES`] applets always run, the same kind more than once if
//! need be, each in a slot of [`AppHost`] with the outputs its route gives
//! it; an empty slot runs [`nothing`] (journal/D-046). Every one is updated on every tick; only the
//! one with the focus reads the panel and draws. A slot holds an
//! [`Instance`], an enum of the applets this image composes, so a slot
//! costs the size of the largest, a few hundred bytes. Putting another app
//! in a slot starts it afresh: the residency of D-021, which kept every
//! applet's state across a glance elsewhere, gave way to running several;
//! saving the patch will bring a state back.
//!
//! This module also carries the contract every applet is written against —
//! the [`App`] trait, [`InputSnapshot`] and [`TickContext`] — so that one
//! applet never has to import another just to describe what it is fed, and
//! nothing outside [`AppHost`] has to name an applet to run it
//! (journal/D-043). Each applet itself lives in its own submodule
//! ([`diagnostic`], [`scope`], [`gfx_demo`], [`ratchet`], [`tone`],
//! [`supersaw`], [`melody`]).
//!
//! An applet's `update` returns what the outputs carry as [`Params`]: the
//! CV applets hold levels, `TONE` asks for tones and `SUPERSAW` for parts of
//! its bank, each through the generator of its kind that [`sound`] composes
//! and a backend renders ([`crate::playback`]) (journal/D-033, D-044).

pub mod acidity;
pub mod bus;
pub mod catalyst;
pub mod common;
pub mod contour;
pub mod diagnostic;
pub mod entropic;
pub mod fresh;
pub mod gfx_demo;
pub mod melody;
pub mod mortar;
pub mod notes;
pub mod nothing;
pub mod order;
pub mod param;
mod port;
pub mod ratchet;
pub mod recorder;
pub mod scope;
mod snapshot;
pub mod sound;
pub mod supersaw;
pub mod tone;
pub mod weave;
mod wires;

use core::any::Any;

use serde::{Deserialize, Serialize};

use crate::acceleration::{Gain, Turn};
use crate::apps::acidity::AcidityApp;
pub use crate::apps::bus::Bus;
use crate::apps::catalyst::CatalystApp;
use crate::apps::contour::ContourApp;
use crate::apps::diagnostic::DiagnosticApp;
use crate::apps::entropic::EntropicApp;
use crate::apps::gfx_demo::GfxDemoApp;
use crate::apps::melody::MelodyApp;
use crate::apps::mortar::MortarApp;
use crate::apps::notes::NotesApp;
use crate::apps::nothing::NothingApp;
use crate::apps::order::{Link, Links};
use crate::apps::param::{Kind, ParamSpec, ParamValue, Refused};
pub use crate::apps::port::{Port, PortLevels, PortSignal};
use crate::apps::ratchet::RatchetApp;
use crate::apps::recorder::RecorderApp;
use crate::apps::scope::ScopeApp;
use crate::apps::sound::{Params, Sound};
use crate::apps::supersaw::SupersawApp;
use crate::apps::tone::ToneApp;
use crate::apps::weave::WeaveApp;
pub use crate::apps::wires::{End, Other, Wire};
use crate::arena::Memory;
use crate::audio::{Route, Routed};
use crate::buttons::ButtonEvents;
use crate::framebuffer::FrameBuffer;
use crate::gfx::pictogram::Pictogram;
use crate::modulation::editor::Param;
use crate::modulation::pool::{AssignMenu, AssignPool, Assignments, AssignmentsMut, Owner};
use crate::modulation::slots::slot_of;
use crate::modulation::{Assign, Source};
use crate::platform::{
    BUTTONS, CV_CHANNELS, ControlEvents, CvChannel, ENCODERS, MilliVolts, TRIGGER_CHANNELS,
};
use crate::render_cache::RenderCache;
use crate::shared::cell::{CellId, CellLine, CellSettings, Cells};
use crate::shared::clock::{ClockSettings, PulseReader, Ratio, SharedClock};

/// The most bytes an applet's own state takes ([`App::save_state`],
/// journal/D-050).
pub const STATE_MAX: usize = 256;

/// How many slots there are, each running an applet, [`AppId::Nothing`]
/// when empty, that takes some of the outputs (journal/D-046): four, one
/// per output at most.
pub const MAX_INSTANCES: usize = 4;

/// The most input ports an applet reads: one per lane of its
/// [`InputSnapshot`], its triggers and its CVs.
pub const MAX_INPUT_PORTS: usize = TRIGGER_CHANNELS + CV_CHANNELS;

/// The most output ports an applet has, whatever the jacks: a port no jack
/// is left for is read by the inputs of the module all the same
/// (journal/D-048). Only those routed to a jack, four at most, are played.
pub const MAX_OUTPUT_PORTS: usize = 12;

/// The jack each output port of an instance goes to, if any
/// (journal/D-046).
pub type PortRoute = Route<MAX_OUTPUT_PORTS>;

const _: () = assert!(MAX_OUTPUT_PORTS >= CV_CHANNELS, "a port per lane");

/// Four ports named after the jacks they go to by default, each a level: an
/// applet that writes every output.
pub const PORTS_A_TO_D: [Port; CV_CHANNELS] =
    [Port::cv("A"), Port::cv("B"), Port::cv("C"), Port::cv("D")];

/// What kind of jack an input port reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputKind {
    /// A CV input, `CV1` to `CV4`.
    Cv,
    /// A trigger input, `TR1` to `TR4`.
    Trigger,
}

impl InputKind {
    /// The pictogram the routing page shows beside an input reading it, on
    /// the module and in the browser page alike.
    #[must_use]
    pub const fn pictogram(self) -> Pictogram {
        match self {
            Self::Cv => Pictogram::CV,
            Self::Trigger => Pictogram::TRIGGER,
        }
    }
}

/// One input an applet reads by itself (not through a CV assignment): a
/// lane of its [`InputSnapshot`], which its input map plugs into a jack of
/// that kind (journal/D-046).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InputPort {
    /// The name its routing page shows.
    pub name: &'static str,
    /// The jacks it can read.
    pub kind: InputKind,
    /// The lane it reads: `cv[lane]` or `triggers[lane]`.
    pub lane: usize,
    /// What it reads in a new instance: the jack of its lane's rank, unless
    /// it says otherwise (revision of 2026-12-04 of journal/D-046).
    pub default: InputSource,
    /// What a trigger port reads when routed to [`InputSource::Off`]: a
    /// jack's normalling. A CV port at `OFF` reads 0 V whatever this says.
    pub rest: Rest,
}

/// What a trigger lane routed to [`InputSource::Off`] reads (revision of
/// 2026-12-04 of journal/D-046): low, as every port did before; high, a
/// gate that keeps a VCA open; or the source of another lane, a jack
/// normalled to another, so that rerouting that one carries this one along.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rest {
    /// Low.
    Low,
    /// High.
    High,
    /// What trigger lane `n` is routed to; low if that is `OFF` too.
    Follows(u8),
}

impl InputPort {
    /// A port named `name` reading lane `lane` of `kind`, on the jack of
    /// that rank at first, low when routed nowhere.
    #[must_use]
    pub const fn new(name: &'static str, kind: InputKind, lane: usize) -> Self {
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a lane is below `CV_CHANNELS`, far below `u8::MAX`"
        )]
        let jack = lane as u8;
        Self {
            name,
            kind,
            lane,
            default: InputSource::Jack(jack),
            rest: Rest::Low,
        }
    }

    /// The same port reading `source` in a new instance.
    #[must_use]
    pub const fn reading(self, source: InputSource) -> Self {
        Self {
            default: source,
            ..self
        }
    }

    /// The same port reading `rest` when routed nowhere.
    #[must_use]
    pub const fn resting(self, rest: Rest) -> Self {
        Self { rest, ..self }
    }
}

/// The level from which a trigger input that reads a port of another
/// instance is high: 1 V, below any gate or trigger an applet writes (5 V),
/// about where the module's input transistors switch (journal/D-048).
pub const INTERNAL_TRIGGER_MV: MilliVolts = 1_000;

/// What an input port reads (journal/D-046, D-048): a jack of its kind, by
/// its index (0 for `CV1` or `TR1`), output port `port` of the instance in
/// slot `slot`, its own included, which must carry a level, the module's
/// clock or its reset for a trigger input, one of its cells
/// (journal/D-new-shared-sources), or nothing: `OFF`, so that a port the
/// patch does not use (a `RESET`) leaves every jack to the others. A patch
/// holds them: a new one goes last.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum InputSource {
    /// A jack of the port's kind, from 0.
    Jack(u8),
    /// An output port of an instance, by its slot and rank, from 0.
    Lane {
        /// The instance's slot, from 0.
        slot: u8,
        /// The port's rank among the instance's output ports.
        port: u8,
    },
    /// Nothing: a CV input at 0 V, a trigger input low.
    Off,
    /// The module's clock, at a ratio: a trigger input's only.
    Clock(Ratio),
    /// `RST`, high just after the module's clock starts from its first beat:
    /// a trigger input's only.
    ClockReset,
    /// A cell of the module: its level, 0 V for one that gives none.
    Global(CellId),
}

impl InputSource {
    /// Jack `jack`, `None` past the last.
    #[must_use]
    pub fn jack(jack: usize) -> Option<Self> {
        (jack < CV_CHANNELS)
            .then(|| u8::try_from(jack).ok().map(Self::Jack))
            .flatten()
    }

    /// Port `port` of the instance in slot `slot`, `None` past the last slot
    /// or the last port one may have.
    #[must_use]
    pub fn lane(slot: usize, port: usize) -> Option<Self> {
        (slot < MAX_INSTANCES && port < MAX_OUTPUT_PORTS).then(|| Self::Lane {
            slot: u8::try_from(slot).unwrap_or(0),
            port: u8::try_from(port).unwrap_or(0),
        })
    }

    /// The level it carries on `input`: a CV jack's, what the port
    /// published on its bus, or the cell's, 0 V for one not offered, or for
    /// the clock, which only a trigger input reads.
    pub(crate) fn level(self, input: &InputSnapshot) -> MilliVolts {
        match self {
            Self::Jack(jack) => input.cv.get(usize::from(jack)).copied().unwrap_or(0),
            Self::Lane { slot, port } => input.bus.level(usize::from(slot), usize::from(port)),
            Self::Global(cell) => input.bus.cell(cell).level(),
            Self::Off | Self::Clock(_) | Self::ClockReset => 0,
        }
    }

    /// Whether it is high on `input`: a trigger jack's state, or a port's or
    /// a cell's level from [`INTERNAL_TRIGGER_MV`], a cell's low for a tick as
    /// it starts again ([`CellReading::is_high`]). The clock's pulses are its
    /// readers' to count ([`PulseReader`]).
    pub(crate) fn high(self, input: &InputSnapshot) -> bool {
        match self {
            Self::Jack(jack) => input
                .triggers
                .get(usize::from(jack))
                .copied()
                .unwrap_or(false),
            Self::Lane { .. } => self.level(input) >= INTERNAL_TRIGGER_MV,
            Self::Global(cell) => input.bus.cell(cell).is_high(),
            Self::Off | Self::Clock(_) | Self::ClockReset => false,
        }
    }

    /// Whether it is high on `input`, the clock's pulses included, `pulses`
    /// counting those of `clock` it has given.
    pub(crate) fn pulse(
        self,
        input: &InputSnapshot,
        clock: &SharedClock,
        pulses: &mut PulseReader,
    ) -> bool {
        if let Self::Clock(ratio) = self {
            return pulses.read(clock, ratio);
        }
        *pulses = PulseReader::IDLE;
        match self {
            Self::ClockReset => clock.reset_is_high(),
            source => source.high(input),
        }
    }

    /// The slot and the port it reads, if it reads one.
    const fn lane_read(self) -> Option<(u8, u8)> {
        match self {
            Self::Lane { slot, port } => Some((slot, port)),
            Self::Jack(_) | Self::Off | Self::Clock(_) | Self::ClockReset | Self::Global(_) => None,
        }
    }

    /// Whether it is one the module's clock gives.
    #[must_use]
    pub const fn is_clock(self) -> bool {
        matches!(self, Self::Clock(_) | Self::ClockReset)
    }
}

/// The longest the trigger inputs may be delayed, in ticks: every bit of a
/// `u64` past the current tick's, so that the longest delay in time
/// ([`crate::settings::MAX_TRIGGER_DELAY_MICROS`]) still fits at 2 kHz
/// (journal/D-053, D-055).
pub const MAX_TRIGGER_DELAY: u8 = 63;

/// The levels a trigger lane of an instance had on its last ticks, bit `n`
/// for `n` ticks ago, which the delayed lane reads from (journal/D-053).
/// It moves on every tick whatever the delay, so that a delay changed while
/// playing reads the past at once.
type TriggerHistory = [u64; TRIGGER_CHANNELS];

/// What each trigger lane of an instance has given of the module's clock
/// (journal/D-new-shared-sources).
type Pulses = [PulseReader; TRIGGER_CHANNELS];

/// Pushes this tick's trigger levels of `seen` into `history`, then
/// replaces each by its level `delay` ticks ago. The level is delayed, not
/// the edges alone, so that a pulse shorter than a tick, captured
/// (journal/D-019), comes out as it went in, and a delay longer than the
/// clock's period keeps every edge.
fn delay_triggers(history: &mut TriggerHistory, seen: &mut InputSnapshot, delay: u8) {
    for (high, past) in seen.triggers.iter_mut().zip(history) {
        *high = delayed(past, *high, delay);
    }
}

/// Pushes `high`, a trigger on this tick, into `past`, bit `n` of which is
/// what it was `n` ticks ago, and gives what it was `delay` ticks ago.
pub(crate) fn delayed(past: &mut u64, high: bool, delay: u8) -> bool {
    *past = (*past << 1) | u64::from(high);
    (*past >> delay.min(MAX_TRIGGER_DELAY)) & 1 != 0
}

/// Which of an instance's input lanes read something
/// ([`InputRoute::sourced`]): a lane that reads nothing stays at its rest
/// for good, which an applet may take as a mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Sourced {
    /// The CV lanes; one that reads nothing reads 0 V.
    pub cv: [bool; CV_CHANNELS],
    /// The trigger lanes, one routed nowhere sourced by the lane it follows.
    pub triggers: [bool; TRIGGER_CHANNELS],
}

/// What each lane of an instance's [`InputSnapshot`] reads: a jack, every
/// lane its own unless a port says otherwise (journal/D-046), an output
/// port of an instance (journal/D-048), or nothing; and what each trigger
/// lane reads then, its port's rest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InputRoute {
    cv: [InputSource; CV_CHANNELS],
    triggers: [InputSource; TRIGGER_CHANNELS],
    rests: [Rest; TRIGGER_CHANNELS],
}

/// Every lane on the jack of its rank.
const OWN_JACKS: [InputSource; CV_CHANNELS] = [
    InputSource::Jack(0),
    InputSource::Jack(1),
    InputSource::Jack(2),
    InputSource::Jack(3),
];

impl InputRoute {
    /// Every lane reads the jack of its rank, low when routed nowhere.
    pub const IDENTITY: Self = Self {
        cv: OWN_JACKS,
        triggers: OWN_JACKS,
        rests: [Rest::Low; TRIGGER_CHANNELS],
    };

    /// The map a new instance with input ports `ports` starts with: each
    /// port on its default source and with its rest, every other lane on
    /// the jack of its rank.
    #[must_use]
    pub fn for_ports(ports: &[InputPort]) -> Self {
        let mut route = Self::IDENTITY;
        for port in ports {
            route.set(port.kind, port.lane, port.default);
            if port.kind == InputKind::Trigger
                && let Some(rest) = route.rests.get_mut(port.lane)
            {
                *rest = port.rest;
            }
        }
        route
    }

    /// What trigger lane `lane` reads when routed nowhere.
    #[must_use]
    pub fn rest(&self, lane: usize) -> Rest {
        self.rests.get(lane).copied().unwrap_or(Rest::Low)
    }

    /// Whether each trigger lane is high on `input`, `pulses` counting what
    /// each has given of `clock`.
    fn triggers_high(
        &self,
        input: &InputSnapshot,
        clock: &SharedClock,
        pulses: &mut Pulses,
    ) -> [bool; TRIGGER_CHANNELS] {
        let read: [bool; TRIGGER_CHANNELS] =
            core::array::from_fn(|lane| self.triggers[lane].pulse(input, clock, &mut pulses[lane]));
        core::array::from_fn(|lane| match (self.triggers[lane], self.rests[lane]) {
            (InputSource::Off, Rest::High) => true,
            (InputSource::Off, Rest::Follows(other)) => {
                read.get(usize::from(other)).copied().unwrap_or(false)
            }
            _ => read[lane],
        })
    }

    /// What lane `lane` of `kind` reads.
    #[must_use]
    pub fn source(&self, kind: InputKind, lane: usize) -> Option<InputSource> {
        match kind {
            InputKind::Cv => self.cv.get(lane).copied(),
            InputKind::Trigger => self.triggers.get(lane).copied(),
        }
    }

    /// The jack lane `lane` of `kind` reads, as its index; `None` for an
    /// instance's port, a shared source, or nothing.
    #[must_use]
    pub fn jack(&self, kind: InputKind, lane: usize) -> Option<usize> {
        match self.source(kind, lane)? {
            InputSource::Jack(jack) => Some(usize::from(jack)),
            InputSource::Lane { .. }
            | InputSource::Off
            | InputSource::Clock(_)
            | InputSource::ClockReset
            | InputSource::Global(_) => None,
        }
    }

    /// Plugs lane `lane` of `kind` into `source`; `false`, and nothing
    /// changes, for a lane, a jack, a port or a cell past the last, a ratio
    /// the clock does not give, or the clock on a CV lane. Whether the port may
    /// be read is the caller's to check.
    pub fn set(&mut self, kind: InputKind, lane: usize, source: InputSource) -> bool {
        let valid = match source {
            InputSource::Jack(jack) => usize::from(jack) < CV_CHANNELS,
            InputSource::Lane { slot, port } => {
                InputSource::lane(usize::from(slot), usize::from(port)).is_some()
            }
            InputSource::Off => true,
            InputSource::Clock(ratio) => kind == InputKind::Trigger && ratio.is_known(),
            InputSource::ClockReset => kind == InputKind::Trigger,
            InputSource::Global(cell) => cell.is_known(),
        };
        let lanes = match kind {
            InputKind::Cv => &mut self.cv,
            InputKind::Trigger => &mut self.triggers,
        };
        match lanes.get_mut(lane) {
            Some(plugged) if valid => {
                *plugged = source;
                true
            }
            _ => false,
        }
    }

    /// Which lanes read something: a jack or a port, or, for a trigger
    /// lane routed nowhere, the source of the lane it follows. A trigger
    /// lane that reads nothing only ever reads its rest, which no edge will
    /// ever leave; a CV lane that reads nothing reads 0 V.
    #[must_use]
    pub fn sourced(&self) -> Sourced {
        Sourced {
            cv: self.cv.map(|source| source != InputSource::Off),
            triggers: core::array::from_fn(|lane| match (self.triggers[lane], self.rests[lane]) {
                (InputSource::Off, Rest::Follows(other)) => self
                    .triggers
                    .get(usize::from(other))
                    .is_some_and(|followed| *followed != InputSource::Off),
                (source, _) => source != InputSource::Off,
            }),
        }
    }

    /// The slots whose ports its lanes read, one per lane that reads one:
    /// what orders the host's updates (journal/D-048, revision of
    /// 2026-12-05).
    pub fn slots_read(&self) -> impl Iterator<Item = usize> + '_ {
        self.cv
            .iter()
            .chain(&self.triggers)
            .filter_map(|source| match source {
                InputSource::Lane { slot, .. } => Some(usize::from(*slot)),
                InputSource::Jack(_)
                | InputSource::Off
                | InputSource::Clock(_)
                | InputSource::ClockReset
                | InputSource::Global(_) => None,
            })
    }

    /// `seen`, the module's inputs with the bus as the instance finds it,
    /// becomes what an instance with this map reads, `pulses` counting what
    /// each of its trigger lanes has given of `clock`.
    fn apply(&self, seen: &mut InputSnapshot, clock: &SharedClock, pulses: &mut Pulses) {
        if *self == Self::IDENTITY {
            *pulses = [PulseReader::IDLE; TRIGGER_CHANNELS];
            return;
        }
        let triggers = self.triggers_high(seen, clock, pulses);
        seen.cv = self.cv.map(|source| source.level(seen));
        seen.triggers = triggers;
    }
}

/// Everything the applet observes during one tick.
#[derive(Debug, Clone, Copy)]
pub struct InputSnapshot {
    /// Calibrated level of each CV input.
    pub cv: [MilliVolts; CV_CHANNELS],
    /// Raw level of each trigger input.
    pub triggers: [bool; TRIGGER_CHANNELS],
    /// Raw encoder and button activity.
    pub controls: ControlEvents,
    /// The pace each encoder turned at, as the engine measured it: what
    /// [`Self::turn`] gives with the detents (journal/D-059).
    pub gains: [Gain; ENCODERS],
    /// Button actions, debounced and arbitrated against the menu chord.
    pub buttons: ButtonEvents,
    /// Microseconds since the previous tick.
    pub elapsed_micros: u32,
    /// What the instances published, on this tick for those already
    /// updated, on the last for the others and for itself, for an input that
    /// reads one of their ports (journal/D-048, revision of 2026-12-05).
    pub bus: Bus,
}

impl InputSnapshot {
    /// Drops every control, keeping the signal inputs and the elapsed time.
    ///
    /// The engine calls this while the app menu owns the front panel, so the
    /// running applet keeps tracking its inputs and driving its outputs without
    /// also reacting to the keys and detents aimed at the menu.
    pub const fn silence_controls(&mut self) {
        self.controls = ControlEvents {
            encoder_delta: [0; ENCODERS],
            button_down: [false; BUTTONS],
        };
        self.gains = [Gain::ONE; ENCODERS];
        self.buttons.silence();
    }

    /// The detents `encoder` travelled during this tick with the pace they
    /// were turned at: what sets a value, which [`Turn::over`] scales by its
    /// number of values (journal/D-059). A line or a name is picked by the
    /// detents alone.
    #[must_use]
    pub fn turn(&self, encoder: usize) -> Turn {
        let gain = self.gains.get(encoder).copied().unwrap_or(Gain::ONE);
        Turn::new(i32::from(self.controls.delta(encoder)), gain)
    }
}

impl Default for InputSnapshot {
    fn default() -> Self {
        Self {
            cv: [0; CV_CHANNELS],
            triggers: [false; TRIGGER_CHANNELS],
            controls: ControlEvents::default(),
            gains: [Gain::ONE; ENCODERS],
            buttons: ButtonEvents::default(),
            elapsed_micros: 0,
            bus: Bus::EMPTY,
        }
    }
}

/// What the applet displays but does not decide itself.
#[derive(Debug, Clone, Copy, Default)]
pub struct TickContext {
    /// Number of ticks executed since boot.
    pub tick_count: u64,
    /// Duration of the previous tick, in microseconds.
    pub duration_micros: u32,
    /// The levels its first ports, one per jack, reached the outputs at on
    /// this tick: its own, unless something else holds an output; 0 V for a
    /// port its route sends nowhere (journal/D-046).
    pub cv_out: [MilliVolts; CV_CHANNELS],
    /// Whether a host probe holds any output (journal/D-029), so the screen
    /// can say its levels are not the applet's.
    pub outputs_forced: bool,
}

/// What every applet is to the engine (journal/D-043).
///
/// The engine runs up to [`MAX_INSTANCES`] applets side by side
/// (journal/D-046) and reaches each only through this trait, so a new applet changes [`AppHost`] and [`AppId`], the list of what
/// this image composes, and nothing else in the core. The screen is the
/// applet's own: on 128 x 64 pixels each one lays itself out by hand.
///
/// `Any` is a supertrait so that a test or the simulator can look at the
/// concrete applet behind a `&dyn App` ([`AppHost::find`]); the engine itself
/// never does.
pub trait App: Any {
    /// The applet's place in the image's list. Nothing persists it: a
    /// patch finds its applets by the hash of their names (journal/D-060).
    fn id(&self) -> AppId;

    /// Name shown in the app menu.
    fn name(&self) -> &'static str {
        self.id().name()
    }

    /// Runs one tick: what the outputs carry. `assigned` is the instance's
    /// part of the host's pool of CV assignments, its inputs already read
    /// for this tick (journal/D-056).
    fn update(&mut self, input: &InputSnapshot, assigned: &mut AssignmentsMut<'_>) -> Params;

    /// Draws the applet's screen, its CV assignments as `assigned` holds
    /// them; what its drawing hands on from one frame to the next in the
    /// render `cache` (journal/D-071), its own part taken there, if any.
    fn render(
        &self,
        frame: &mut FrameBuffer,
        context: &TickContext,
        assigned: &Assignments<'_>,
        cache: &mut RenderCache,
    );

    /// Works toward the next frame, a step a call, in the render `cache`:
    /// whether the frame is ready to draw. From the tick a frame is due, the
    /// host calls it once a tick until it is, at most
    /// [`MAX_PREPARE_TICKS`](crate::engine::MAX_PREPARE_TICKS) times, then
    /// draws, so that no tick does a frame's whole work (journal/D-071).
    /// [`Self::render`] must draw a whole frame however far it got. Ready
    /// by default.
    fn prepare(&self, _assigned: &Assignments<'_>, _cache: &mut RenderCache) -> bool {
        true
    }

    /// The submenu of its inputs, `None` for an applet none of whose
    /// parameters takes one. While it is open, the host draws its page in
    /// place of the applet's screen, which it neither prepares nor draws
    /// (journal/D-036).
    fn assign_menu(&self) -> Option<&AssignMenu> {
        None
    }

    /// What that page shows of the parameter selected, its CV assignments as
    /// `assigned` holds them; `None` for one that takes no input. Never
    /// `None` while the submenu is open: the panel would turn a page the
    /// screen does not show (`every_setting_has_a_page_that_follows_its_input`,
    /// `tests/input_page.rs`).
    fn input_param(&self, _assigned: &Assignments<'_>) -> Option<Param> {
        None
    }

    /// Whether the applet borrows the arena (journal/D-062): the host then
    /// calls [`Self::update_with_memory`] and [`Self::render_with_memory`]
    /// in place of [`Self::update`] and [`Self::render`]. None does by
    /// default.
    fn uses_memory(&self) -> bool {
        false
    }

    /// Runs one tick as [`Self::update`] does, the arena lent or refused:
    /// for an applet that [uses it](Self::uses_memory). [`Self::update`]
    /// by default.
    fn update_with_memory(
        &mut self,
        input: &InputSnapshot,
        assigned: &mut AssignmentsMut<'_>,
        _memory: Memory<'_>,
    ) -> Params {
        self.update(input, assigned)
    }

    /// Draws the screen as [`Self::render`] does, the arena to read when the
    /// applet holds its lease. [`Self::render`] by default.
    fn render_with_memory(
        &self,
        frame: &mut FrameBuffer,
        context: &TickContext,
        assigned: &Assignments<'_>,
        _memory: Option<&[i16]>,
        cache: &mut RenderCache,
    ) {
        self.render(frame, context, assigned, cache);
    }

    /// The outputs it writes. Every output by default, each a level. A
    /// [`PortSignal::Cv`] port publishes a level whether or not its route
    /// sends it anywhere: an input may read it (journal/D-048).
    ///
    /// Up to [`CV_CHANNELS`](crate::platform::CV_CHANNELS) ports are the
    /// lanes of the sound it publishes, in their order: port `i` is lane
    /// `i`, and a lane past the last port is never heard (journal/D-046).
    /// With more, up to [`MAX_OUTPUT_PORTS`], every port is a level that
    /// [`Self::level`] gives, whatever the sound it publishes: the host plays
    /// those its route sends to a jack. `the_ports_of_every_applet_fit`
    /// checks both.
    fn output_ports(&self) -> &'static [Port] {
        &PORTS_A_TO_D
    }

    /// The level its [`PortSignal::Cv`] port `port` carries after this
    /// tick's update, for a lane whose sound renders that level at the audio
    /// rate (`ACIDITY`'s `ENV`, journal/D-051): the parameters it publishes
    /// hold none, and putting it there would prepare the sound again every
    /// tick (journal/D-040); and for every port of an applet that has more
    /// than a sound has lanes ([`Self::output_ports`]). `None` by default:
    /// the level the parameters hold ([`held_level`](Params::held_level)).
    fn level(&self, _port: usize) -> Option<MilliVolts> {
        None
    }

    /// The inputs it reads by itself, which its routing page can plug into
    /// other jacks: none by default. Its CV assignments do not go through
    /// them: an assignment names the jack it reads (journal/D-046).
    fn input_ports(&self) -> &'static [InputPort] {
        &[]
    }

    /// Which of its ports reach a jack now, told whenever its route
    /// changes: an applet may stop preparing an audio lane nobody hears
    /// (`SUPERSAW`'s `SUB`), never a level an input may read. Ignored by
    /// default; the lane then plays into nothing (journal/D-046).
    fn set_routed(&mut self, _routed: [bool; MAX_OUTPUT_PORTS]) {}

    /// Which of its input lanes read something now
    /// ([`InputRoute::sourced`]), told whenever its input map changes: a
    /// lane that reads nothing stays at its rest for good, which an applet
    /// may take as a mode (`ACIDITY`'s VCA held open when nothing can
    /// strike, journal/D-051; `CONTOUR`'s `MOD` carrying its gate when `IN`
    /// reads nothing). Ignored by default.
    fn set_sourced(&mut self, _sourced: Sourced) {}

    /// The parameters it is set by, in a fixed order: an index into this
    /// list names one in [`get`](Self::get) and [`set`](Self::set)
    /// ([`param`]).
    fn param_specs(&self) -> &'static [ParamSpec] {
        &[]
    }

    /// How the screen labels parameter `index` now, which another setting
    /// may change (`RATCHET`'s `FIRST` reads `SPAN` in `MODE SPAN`); its
    /// [`ParamSpec::name`] stays the one to find it by.
    fn param_label(&self, index: usize) -> &'static str {
        self.param_specs().get(index).map_or("", |spec| spec.name)
    }

    /// Whether parameter `index` acts now. One face of a setting with two
    /// is inactive while the other shows on the screen (`RATCHET`'s
    /// `DIVISION` with `SYNC OFF`, its `FIRST` with `SYNC ON`, its `COUNT`
    /// in `GATE`): it keeps its value and can still be set, ready for when
    /// the other setting brings it back.
    fn param_active(&self, _index: usize) -> bool {
        true
    }

    /// The value of parameter `index` as the panel set it, before any CV
    /// input moves it; `None` past the last.
    fn get(&self, _index: usize) -> Option<ParamValue> {
        None
    }

    /// Sets parameter `index` as a detent would, within the same bounds:
    /// what it applied, which another setting may have narrowed.
    ///
    /// It may move other parameters too, as the detent would: the other face
    /// of the same setting (`RATCHET`'s `GATE` off puts `COUNT` at its
    /// last), or a bound that depends on it (`MODE` narrowing `FIRST`). A
    /// host that shows them reads them back after a set.
    ///
    /// # Errors
    ///
    /// Why the value was not taken: no such parameter, a value of another
    /// kind, or one outside its range ([`ParamSpec::check`]).
    fn set(&mut self, _index: usize, _value: ParamValue) -> Result<ParamValue, Refused> {
        Err(Refused::NoSuch)
    }

    /// The values it can be read for but not set: what it plays once its
    /// inputs moved its parameters, what it measured, what it counted.
    fn observables(&self) -> &'static [ParamSpec] {
        &[]
    }

    /// Observable `index` now, its CV assignments as `assigned` holds them;
    /// `None` past the last, or while unknown (a tempo before its second
    /// edge).
    fn observe(&self, _index: usize, _assigned: &Assignments<'_>) -> Option<ParamValue> {
        None
    }

    /// What it can be asked to do, by name.
    fn actions(&self) -> &'static [&'static str] {
        &[]
    }

    /// Does action `index`, its CV assignments as `assigned` holds them.
    ///
    /// # Errors
    ///
    /// [`Refused::NoSuch`] past the last action.
    fn act(&mut self, _index: usize, _assigned: &Assignments<'_>) -> Result<(), Refused> {
        Err(Refused::NoSuch)
    }

    /// What a fresh applet computes once in place, from the constant its
    /// `blank` gives (`MELODY` draws its sequence): an empty body for an
    /// applet with nothing to compute, but every applet writes one. Only
    /// [`fresh`] holds the token it takes, and starts every applet it makes,
    /// so that none runs unstarted (journal/D-057).
    fn start(&mut self, token: &fresh::Blank);

    /// The signal that sweeps parameter `index` end to end when it follows
    /// its input (journal/D-036), by which a cell's number is converted
    /// ([`Self::number_bounds`]); `None` for one that takes no input.
    fn assign_sweep(&self, _index: usize) -> Option<(MilliVolts, MilliVolts)> {
        None
    }

    /// The values the ends of [`Self::assign_sweep`] give parameter `index`,
    /// for one that counts in whole numbers: what a cell's number is
    /// converted by (journal/D-new-shared-sources). `None` for any other, and
    /// for one that does not follow its input in proportion, which no number
    /// is offered to. By default, the bounds of a number without decimals.
    fn number_bounds(&self, index: usize) -> Option<(i32, i32)> {
        match self.param_specs().get(index)? {
            ParamSpec {
                kind:
                    Kind::Number {
                        min,
                        max,
                        decimals: 0,
                        ..
                    },
                assignable: true,
                ..
            } => Some((*min, *max)),
            _ => None,
        }
    }

    /// Writes into `out` what the applet keeps beside its parameters and
    /// would lose in a fresh instance (`MELODY`'s steps), serialised by
    /// `postcard`: how many bytes, `None` for an applet with no such state
    /// or one that does not fit [`STATE_MAX`] (journal/D-050).
    fn save_state(&self, _out: &mut [u8]) -> Option<usize> {
        None
    }

    /// Reads back what [`Self::save_state`] wrote, bounded as the panel
    /// would bound it.
    ///
    /// # Errors
    ///
    /// [`Refused::NoSuch`] for an applet with no such state,
    /// [`Refused::OutOfRange`] for bytes it cannot read.
    fn load_state(&mut self, _bytes: &[u8]) -> Result<(), Refused> {
        Err(Refused::NoSuch)
    }
}

/// What the panel shows of an applet: its screen, or the page of one of its
/// inputs. The one place that chooses, for the host and for
/// [`Standalone`](crate::testing::Standalone).
impl dyn App {
    /// Draws the page of the input the panel has open, the applet's own
    /// screen otherwise ([`App::render_with_memory`]).
    pub fn draw(
        &self,
        frame: &mut FrameBuffer,
        context: &TickContext,
        assigned: &Assignments<'_>,
        memory: Option<&[i16]>,
        cache: &mut RenderCache,
    ) {
        if let Some(menu) = self.open_menu()
            && let Some(param) = self.input_param(assigned)
        {
            menu.render(frame, &param, assigned, cache);
        } else {
            self.render_with_memory(frame, context, assigned, memory, cache);
        }
    }

    /// Works toward what [`Self::draw`] draws next, whether it is ready
    /// ([`App::prepare`]): the page of an input has nothing to prepare, and
    /// the render cache is then its own.
    pub fn make_ready(&self, assigned: &Assignments<'_>, cache: &mut RenderCache) -> bool {
        self.open_menu().is_some() || self.prepare(assigned, cache)
    }

    /// The submenu of its inputs while it is open.
    fn open_menu(&self) -> Option<&AssignMenu> {
        self.assign_menu().filter(|menu| menu.is_open())
    }
}

/// One of the applets the module can run.
///
/// The list of what this image composes, in the order the menu lists them
/// within each category. The index of each variant numbers it for the
/// probe, which reads the list from the module (journal/D-050); nothing
/// persists it: a patch finds its applets by the hash of their names, and
/// the settings keep no startup applet since their format 5
/// (journal/D-060).
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
pub enum AppId {
    /// The I/O diagnostic screen: every input shown, every output driven
    /// in a known way. The module does not start on it: without a patch,
    /// every slot is empty (journal/D-060).
    #[default]
    Diagnostic,
    /// A scrolling view of `CV1`, buffered to every output.
    Scope,
    /// The graphics primitives on show (journal/D-030).
    Gfx,
    /// Rising edges on `TR1` copied to A and burst onto B (journal/D-032).
    Ratchet,
    /// A test tone in four waveforms on A to D (journal/D-033).
    Tone,
    /// Seven detuned sawtooths on A and B, a sub-octave on C
    /// (journal/D-037).
    Supersaw,
    /// An empty slot: no port, no setting (journal/D-046, revision of
    /// 2026-11-25), named `-` (journal/D-054). First in the menu, which
    /// sorts by category, and puts it in a slot to empty it.
    Nothing,
    /// A looping melody of random but controllable notes on A, a chord of
    /// two tones on B and C, a gate on D (journal/D-047).
    Melody,
    /// A TB-303 style voice: a sawtooth or a pulse through a resonant diode
    /// ladder, an envelope, an accent and a slide, on A, its envelope on B
    /// (journal/D-051).
    Acidity,
    /// `MELODY`'s pitches alone, clocked from outside, a gate echoed in the
    /// tick its note changes (journal/D-058).
    Notes,
    /// A noise in the manner of a noise plethora: one of seventeen algorithms
    /// through a resonant filter (journal/D-061).
    Entropic,
    /// Up to two CVs or gates recorded into the arena and played back,
    /// free or on a clock (journal/D-062).
    Recorder,
    /// Multi-model envelope generator and two-quadrant CV modulator
    /// (journal/D-066).
    Contour,
    /// Four trigger lanes derived from one pattern, with accents, in the
    /// style of the Multi Repetitor (journal/D-068).
    Catalyst,
    /// A percussion voice, its instrument picked (a kick in nine models)
    /// (journal/D-072).
    Mortar,
    /// `MELODY`'s rhythm alone, its durations shared over groups of clock
    /// periods, in four voices, three derived from the first: the trigger,
    /// the gate and the accent of each, for `NOTES` or any applet to read
    /// (journal/D-058, D-073).
    Weave,
}

impl AppId {
    /// Every app, in the order of their indices, the probe's numbering; the
    /// menu groups them by [`Category`], each column in this order.
    pub const ALL: [Self; 16] = [
        Self::Diagnostic,
        Self::Scope,
        Self::Gfx,
        Self::Ratchet,
        Self::Tone,
        Self::Supersaw,
        Self::Nothing,
        Self::Melody,
        Self::Acidity,
        Self::Notes,
        Self::Entropic,
        Self::Recorder,
        Self::Contour,
        Self::Catalyst,
        Self::Mortar,
        Self::Weave,
    ];

    /// Zero-based index of this app.
    #[must_use]
    pub const fn index(self) -> usize {
        self as usize
    }

    /// The app with the given index, or `None` when out of range.
    #[must_use]
    pub const fn from_index(index: usize) -> Option<Self> {
        if index < Self::ALL.len() {
            Some(Self::ALL[index])
        } else {
            None
        }
    }

    /// Name shown in the app menu.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Diagnostic => "DIAGNOSTIC",
            Self::Scope => "SCOPE",
            Self::Gfx => "GFX DEMO",
            Self::Ratchet => "RATCHET",
            Self::Tone => "TONE",
            Self::Supersaw => "SUPERSAW",
            Self::Nothing => "-",
            Self::Melody => "MELODY",
            Self::Acidity => "ACIDITY",
            Self::Weave => "WEAVE",
            Self::Notes => "NOTES",
            Self::Entropic => "ENTROPIC",
            Self::Recorder => "RECORDER",
            Self::Contour => "CONTOUR",
            Self::Catalyst => "CATALYST",
            Self::Mortar => "MORTAR",
        }
    }

    /// What it does, in a few words: the app menu shows it on its bottom
    /// row for the app highlighted (journal/D-021, revision R7),
    /// in a line of the small font, which a test keeps it within.
    #[must_use]
    pub const fn summary(self) -> &'static str {
        match self {
            Self::Diagnostic => "CHECKS EVERY INPUT, OUTPUT",
            Self::Scope => "CV1 TRACED ON SCREEN",
            Self::Gfx => "THE DRAWING PRIMITIVES",
            Self::Ratchet => "BURSTS OF TRIGGERS",
            Self::Tone => "TEST TONE, FOUR WAVES",
            Self::Supersaw => "SEVEN DETUNED SAWS",
            Self::Nothing => "EMPTIES THE SLOT",
            Self::Melody => "A RANDOM LOOPING MELODY",
            Self::Acidity => "TB-303 STYLE BASS VOICE",
            Self::Weave => "A RHYTHM IN FOUR VOICES",
            Self::Notes => "PITCHES ON A CLOCK",
            Self::Entropic => "NOISES, FILTERED",
            Self::Recorder => "CV/GATE RECORDER, LOOPS",
            Self::Contour => "ENVELOPES, CV SHAPER",
            Self::Catalyst => "4 TRIGGER LANES, ACCENTS",
            Self::Mortar => "A PERCUSSION VOICE",
        }
    }

    /// The column of the app menu it is listed under.
    #[must_use]
    pub const fn category(self) -> Category {
        match self {
            Self::Diagnostic | Self::Scope | Self::Gfx => Category::Tools,
            Self::Ratchet | Self::Catalyst | Self::Weave => Category::Triggers,
            Self::Tone | Self::Supersaw | Self::Acidity | Self::Entropic | Self::Mortar => {
                Category::Sound
            }
            Self::Melody | Self::Notes | Self::Recorder => Category::Sequence,
            Self::Contour => Category::Modulation,
            Self::Nothing => Category::Empty,
        }
    }
}

/// A group of the app menu, which lists the categories on the left and the
/// apps of the highlighted one on the right.
///
/// A property of the app, not of the menu, so that an app added to the image
/// says where it goes where it is declared.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Category {
    /// An empty slot, `-`, alone and first (journal/D-054).
    Empty,
    /// What helps look at the module and its signals, the boot applet
    /// first.
    Tools,
    /// Applets that read and write triggers.
    Triggers,
    /// Oscillators.
    Sound,
    /// Applets that play notes in turn on a clock.
    Sequence,
    /// Envelopes, LFOs and CV shapers (journal/D-066).
    Modulation,
}

impl Category {
    /// Every category, in the order the menu lists them.
    pub const ALL: [Self; 6] = [
        Self::Empty,
        Self::Tools,
        Self::Triggers,
        Self::Sound,
        Self::Sequence,
        Self::Modulation,
    ];

    /// Zero-based index of this category.
    #[must_use]
    pub const fn index(self) -> usize {
        self as usize
    }

    /// Name shown in the left column of the app menu.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Tools => "TOOLS",
            Self::Triggers => "TRIGGERS",
            Self::Sound => "SOUND",
            Self::Sequence => "SEQUENCE",
            Self::Modulation => "MODULATION",
            Self::Empty => "-",
        }
    }
}

/// One applet in a slot, of whichever kind this image composes: what the
/// pool stores, the size of the largest (journal/D-046).
// No heap to box the larger applets into: the size of the largest is the
// cost of a slot, a few hundred bytes.
#[derive(Debug, Clone)]
pub enum Instance {
    /// See [`AppId::Diagnostic`].
    Diagnostic(DiagnosticApp),
    /// See [`AppId::Scope`].
    Scope(ScopeApp),
    /// See [`AppId::Gfx`].
    Gfx(GfxDemoApp),
    /// See [`AppId::Ratchet`].
    Ratchet(RatchetApp),
    /// See [`AppId::Tone`].
    Tone(ToneApp),
    /// See [`AppId::Supersaw`].
    Supersaw(SupersawApp),
    /// See [`AppId::Nothing`].
    Nothing(NothingApp),
    /// See [`AppId::Melody`].
    Melody(MelodyApp),
    /// See [`AppId::Acidity`].
    Acidity(AcidityApp),
    /// See [`AppId::Weave`].
    Weave(WeaveApp),
    /// See [`AppId::Notes`].
    Notes(NotesApp),
    /// See [`AppId::Entropic`].
    Entropic(EntropicApp),
    /// See [`AppId::Recorder`].
    Recorder(RecorderApp),
    /// See [`AppId::Contour`].
    Contour(ContourApp),
    /// See [`AppId::Catalyst`].
    Catalyst(CatalystApp),
    /// See [`AppId::Mortar`].
    Mortar(MortarApp),
}

impl Instance {
    /// The applet, through the trait the engine runs it by.
    // One copy: inlined in a loop over the slots, the six arms repeat.
    #[inline(never)]
    #[must_use]
    pub fn app(&self) -> &dyn App {
        match self {
            Self::Diagnostic(app) => app,
            Self::Scope(app) => app,
            Self::Gfx(app) => app,
            Self::Ratchet(app) => app,
            Self::Tone(app) => app,
            Self::Supersaw(app) => app,
            Self::Nothing(app) => app,
            Self::Melody(app) => app,
            Self::Acidity(app) => app,
            Self::Weave(app) => app,
            Self::Notes(app) => app,
            Self::Entropic(app) => app,
            Self::Recorder(app) => app,
            Self::Contour(app) => app,
            Self::Catalyst(app) => app,
            Self::Mortar(app) => app,
        }
    }

    /// The applet, to change it.
    #[inline(never)]
    pub fn app_mut(&mut self) -> &mut dyn App {
        match self {
            Self::Diagnostic(app) => app,
            Self::Scope(app) => app,
            Self::Gfx(app) => app,
            Self::Ratchet(app) => app,
            Self::Tone(app) => app,
            Self::Supersaw(app) => app,
            Self::Nothing(app) => app,
            Self::Melody(app) => app,
            Self::Acidity(app) => app,
            Self::Weave(app) => app,
            Self::Notes(app) => app,
            Self::Entropic(app) => app,
            Self::Recorder(app) => app,
            Self::Contour(app) => app,
            Self::Catalyst(app) => app,
            Self::Mortar(app) => app,
        }
    }
}

/// An instance and where its ports go.
#[derive(Debug, Clone)]
struct Slot {
    instance: Instance,
    route: PortRoute,
    inputs: InputRoute,
    pulses: Pulses,
    history: TriggerHistory,
}

impl Slot {
    /// An empty slot: `NOTHING`, going nowhere. A constant, so that a pool
    /// of them is laid out in place rather than built a slot at a time on
    /// the stack (journal/D-038).
    const EMPTY: Self = Self {
        instance: Instance::NOTHING,
        route: PortRoute::OFF,
        inputs: InputRoute::IDENTITY,
        pulses: [PulseReader::IDLE; TRIGGER_CHANNELS],
        history: [0; TRIGGER_CHANNELS],
    };

    /// Tells the applet which of its ports its route sends somewhere.
    fn tell_route(&mut self) {
        let route = self.route;
        let routed = core::array::from_fn(|port| route.output(port).is_some());
        self.instance.app_mut().set_routed(routed);
    }

    /// Tells the applet which of its lanes, CV and trigger, its input map plugs.
    fn tell_inputs(&mut self) {
        let sourced = self.inputs.sourced();
        self.instance.app_mut().set_sourced(sourced);
    }
}

/// The applets running, one in each of the [`MAX_INSTANCES`] slots, the
/// same kind more than once if need be, and the one the panel and the
/// screen belong to (journal/D-046).
///
/// Every slot always holds an applet: one nobody uses holds
/// [`AppId::Nothing`], which has no port and takes no output (revision of
/// 2026-11-25). A slot's place on the panel, left to right, is its
/// *position*, the same as where it is stored: replacing the applet in one
/// leaves the others where they are, their voices keeping their state.
/// Every instance runs on every tick and keeps its outputs; only the one
/// with the focus reads the panel and draws.
#[derive(Debug, Clone)]
pub struct AppHost {
    slots: [Slot; MAX_INSTANCES],
    /// Position of the instance with the focus.
    focus: usize,
    /// The level each port of each slot published, for the others to read
    /// (journal/D-048): on the last tick between ticks, and during one, on
    /// this tick for the slots already updated.
    levels: [PortLevels; MAX_INSTANCES],
    /// How many ticks late every instance sees its trigger inputs, whatever
    /// they read: a global setting (journal/D-053).
    trigger_delay: u8,
    /// The CV assignments of every instance (journal/D-056).
    assigns: AssignPool,
    /// The slot that holds the arena's lease, until its instance is
    /// replaced (journal/D-062).
    lease: Option<usize>,
    /// The module's clock, which any trigger input may read
    /// (journal/D-new-shared-sources).
    clock: SharedClock,
    /// The module's cells, which any input or assignment may read.
    cells: Cells,
}

impl AppHost {
    /// Every slot empty, the focus on the first: a constant, laid out in
    /// place, for an engine built where no applet may be chosen yet
    /// ([`crate::engine::Engine::without_apps`]).
    pub const EMPTY: Self = Self {
        slots: [Slot::EMPTY; MAX_INSTANCES],
        focus: 0,
        levels: [PortLevels::REST; MAX_INSTANCES],
        trigger_delay: 0,
        assigns: AssignPool::new(),
        lease: None,
        clock: SharedClock::new(),
        cells: Cells::new(),
    };

    /// Every slot empty, as the module starts without a patch (journal/D-060,
    /// revision of 2026-12-06).
    #[must_use]
    pub const fn new() -> Self {
        Self::EMPTY
    }

    /// How many ticks late every instance sees its trigger inputs.
    #[must_use]
    pub const fn trigger_delay(&self) -> u8 {
        self.trigger_delay
    }

    /// Delays every instance's trigger inputs by `ticks`, at most
    /// [`MAX_TRIGGER_DELAY`] (journal/D-053): a jack and a port of another
    /// instance alike, so that a clock sounds the same whether a cable or
    /// an internal route brings it.
    pub fn set_trigger_delay(&mut self, ticks: u8) {
        self.trigger_delay = ticks.min(MAX_TRIGGER_DELAY);
    }

    /// The kind of applet with the focus.
    #[must_use]
    pub fn current(&self) -> AppId {
        self.focused().id()
    }

    /// Whether each slot runs an applet, left to right, rather than
    /// [`AppId::Nothing`].
    #[must_use]
    pub fn occupied(&self) -> [bool; MAX_INSTANCES] {
        core::array::from_fn(|position| self.slots[position].instance.app().id() != AppId::Nothing)
    }

    /// The position, left to right, of the instance with the focus.
    #[must_use]
    pub const fn focus(&self) -> usize {
        self.focus
    }

    /// Gives the panel and the screen to the instance at `position`;
    /// `false`, and nothing changes, past the last slot.
    pub const fn set_focus(&mut self, position: usize) -> bool {
        if position < MAX_INSTANCES {
            self.focus = position;
            true
        } else {
            false
        }
    }

    /// Moves the focus to the next slot, `forward` to the right, from the
    /// last round to the first and back; empty slots too.
    pub const fn step_focus(&mut self, forward: bool) {
        self.focus = if forward {
            (self.focus + 1) % MAX_INSTANCES
        } else {
            (self.focus + MAX_INSTANCES - 1) % MAX_INSTANCES
        };
    }

    /// The slot of the instance with the focus: where its lanes sit in the
    /// patch, its position.
    #[must_use]
    pub const fn focused_slot(&self) -> usize {
        self.focus
    }

    /// The instance at `position`, if there is such a slot.
    #[must_use]
    pub fn at(&self, position: usize) -> Option<&dyn App> {
        self.slots.get(position).map(|slot| slot.instance.app())
    }

    /// The instance at `position`, to change it.
    pub fn at_mut(&mut self, position: usize) -> Option<&mut dyn App> {
        self.slots
            .get_mut(position)
            .map(|slot| slot.instance.app_mut())
    }

    /// The route of the instance at `position`, if there is such a slot.
    #[must_use]
    pub fn route_at(&self, position: usize) -> Option<PortRoute> {
        self.slots.get(position).map(|slot| slot.route)
    }

    /// The instance with the focus.
    #[must_use]
    pub fn focused(&self) -> &dyn App {
        self.slots[self.focus].instance.app()
    }

    /// The instance with the focus, to change it.
    pub fn focused_mut(&mut self) -> &mut dyn App {
        self.slots[self.focus].instance.app_mut()
    }

    /// Where the ports of the instance with the focus go.
    #[must_use]
    pub fn route(&self) -> PortRoute {
        self.slots[self.focus].route
    }

    /// The first instance of kind `id`, left to right, if one runs.
    #[must_use]
    pub fn get(&self, id: AppId) -> Option<&dyn App> {
        self.slots
            .iter()
            .map(|slot| slot.instance.app())
            .find(|app| app.id() == id)
    }

    /// The position of the first instance of kind `id`, left to right, if
    /// one runs.
    #[must_use]
    pub fn position_of(&self, id: AppId) -> Option<usize> {
        self.slots
            .iter()
            .position(|slot| slot.instance.app().id() == id)
    }

    /// Every slot's ports and the levels they published on the last tick
    /// (journal/D-048), and what the cells give, what a reader outside the
    /// tick sees.
    #[must_use]
    pub fn bus(&self) -> Bus {
        Bus::new(self.levels, self.ports()).with_cells(self.cells.readings())
    }

    /// Whether port `port` of slot `slot` can be read, as [`Bus::offers`]
    /// says: without a bus, whose every level would be copied to the stack.
    #[must_use]
    pub fn offers(&self, slot: usize, port: usize) -> bool {
        self.at(slot)
            .is_some_and(|app| bus::offered(app.output_ports(), port))
    }

    /// The output ports of every slot's instance.
    fn ports(&self) -> [&'static [Port]; MAX_INSTANCES] {
        core::array::from_fn(|index| self.slots[index].instance.app().output_ports())
    }

    /// The first instance of kind `id`, to change it.
    pub fn get_mut(&mut self, id: AppId) -> Option<&mut dyn App> {
        self.slots
            .iter_mut()
            .map(|slot| slot.instance.app_mut())
            .find(|app| app.id() == id)
    }

    /// The first instance of type `T`, left to right, if one runs.
    ///
    /// For tests and the simulator, which look at an applet's own state; the
    /// engine never needs the concrete type.
    #[must_use]
    pub fn find<T: App>(&self) -> Option<&T> {
        self.slots.iter().find_map(|slot| {
            let app: &dyn Any = slot.instance.app();
            app.downcast_ref::<T>()
        })
    }

    /// Puts a fresh applet of kind `id` in the place of the one with the
    /// focus ([`Self::select_at`]).
    pub fn select(&mut self, id: AppId) {
        self.select_at(self.focus, id);
    }

    /// Puts a fresh applet of kind `id` in the slot at `position`, unless it
    /// already is of that kind: idempotent. The old one's outputs are freed
    /// first; the new one's ports take the free outputs in order, one left
    /// without, or that starts so ([`Port::unrouted`]), going nowhere until
    /// routed. [`AppId::Nothing`] empties the slot. `false`, and nothing changes, past the last slot.
    pub fn select_at(&mut self, position: usize, id: AppId) -> bool {
        let Some(slot) = self.slots.get(position) else {
            return false;
        };
        if slot.instance.app().id() == id {
            return true;
        }
        // Written into the slot rather than built beside it and moved in:
        // an instance and a slot as temporaries cost this frame as much
        // again (issue #38). Going nowhere first, the slot's outputs are
        // free for its new ports.
        // The lease goes with the instance, and what it held with it.
        if self.lease == Some(position) {
            self.lease = None;
        }
        let slot = &mut self.slots[position];
        slot.route = PortRoute::OFF;
        slot.history = [0; TRIGGER_CHANNELS];
        slot.pulses = [PulseReader::IDLE; TRIGGER_CHANNELS];
        slot.instance.restart(id);
        slot.inputs = InputRoute::for_ports(slot.instance.app().input_ports());
        slot.tell_inputs();
        let ports = slot.instance.app().output_ports();
        let route = self.free_route(ports);
        let slot = &mut self.slots[position];
        slot.route = route;
        slot.tell_route();
        self.levels[position] = PortLevels::REST;
        // The old instance's assignments go with it; the new one starts
        // without any (journal/D-056).
        let app = self.slots[position].instance.app();
        self.assigns.start(owner_at(position), app);
        true
    }

    /// Sends port `port` of the instance at `position` to `output`, or
    /// nowhere: the route it now has.
    ///
    /// # Errors
    ///
    /// [`Refused::NoSuch`] for no such instance or port,
    /// [`Refused::Taken`] for an output another port already reaches, of
    /// this instance or another: outputs are never shared.
    pub fn set_route(
        &mut self,
        position: usize,
        port: usize,
        output: Option<CvChannel>,
    ) -> Result<PortRoute, Refused> {
        let slot = position;
        let ports = self
            .at(position)
            .ok_or(Refused::NoSuch)?
            .output_ports()
            .len();
        if port >= ports {
            return Err(Refused::NoSuch);
        }
        if let Some(output) = output
            && self
                .holder(output)
                .is_some_and(|holder| holder != (slot, port))
        {
            return Err(Refused::Taken);
        }
        let held = &mut self.slots[slot];
        held.route.set(port, output);
        held.tell_route();
        Ok(held.route)
    }

    /// The input map of the instance at `position`, if any.
    #[must_use]
    pub fn inputs_at(&self, position: usize) -> Option<InputRoute> {
        self.slots.get(position).map(|slot| slot.inputs)
    }

    /// The CV assignments of the instance at `position` (journal/D-056),
    /// if there is such a slot.
    #[must_use]
    pub fn assignments(&self, position: usize) -> Option<Assignments<'_>> {
        Owner::instance(position).map(|owner| self.assigns.view(owner))
    }

    /// How many entries of the pool of assignments are taken, of
    /// [`POOL_ENTRIES`](crate::modulation::pool::POOL_ENTRIES).
    #[must_use]
    pub fn assigns_used(&self) -> usize {
        self.assigns.used()
    }

    /// The input parameter `index` of the instance at `position` takes,
    /// `None` for no such instance or a parameter that takes none.
    #[must_use]
    pub fn assign(&self, position: usize, index: usize) -> Option<Assign> {
        let app = self.at(position)?;
        let slot = slot_of(app.param_specs(), index)?;
        Some(self.assignments(position)?.assign(slot))
    }

    /// Gives parameter `index` of the instance at `position` the input
    /// `assign`, as the submenu could have: what it applied. A port no
    /// submenu could ever offer is refused, so that a patch's restore
    /// counts it as passed over: one past the last slot or the last port one
    /// may have ([`Source::lane`]), or a cell past the last. One the submenu offered
    /// once and no longer does (a port that carries sound, past the
    /// applet's last, of an empty slot) is taken, and reads 0 V until a
    /// level is there, as an assignment left by its port stays
    /// (journal/D-048).
    ///
    /// # Errors
    ///
    /// [`Refused::NoSuch`] for no such instance, a parameter that takes no
    /// input, or a port no submenu could offer; [`Refused::OutOfRange`] for
    /// a value the submenu stops short of ([`Assign::check`]),
    /// [`Refused::Full`] for an assignment the pool has no room for.
    pub fn set_assign(
        &mut self,
        position: usize,
        index: usize,
        assign: Assign,
    ) -> Result<Assign, Refused> {
        let app = self.at(position).ok_or(Refused::NoSuch)?;
        let slot = slot_of(app.param_specs(), index).ok_or(Refused::NoSuch)?;
        let owner = Owner::instance(position).ok_or(Refused::NoSuch)?;
        let assign = assign.check()?;
        if !assign.input.is_none_or(Source::is_known) {
            return Err(Refused::NoSuch);
        }
        self.assigns
            .set(owner, slot, assign)
            .map_err(|_| Refused::Full)?;
        Ok(assign)
    }

    /// Does action `index` of the instance at `position`.
    ///
    /// # Errors
    ///
    /// [`Refused::NoSuch`] for no such instance or action.
    pub fn act(&mut self, position: usize, index: usize) -> Result<(), Refused> {
        let owner = Owner::instance(position).ok_or(Refused::NoSuch)?;
        let slot = self.slots.get_mut(position).ok_or(Refused::NoSuch)?;
        slot.instance
            .app_mut()
            .act(index, &self.assigns.view(owner))
    }

    /// Observable `index` of the instance at `position` now.
    #[must_use]
    pub fn observe(&self, position: usize, index: usize) -> Option<ParamValue> {
        self.at(position)?
            .observe(index, &self.assignments(position)?)
    }

    /// Plugs input port `port` of the instance at `position` into `source`,
    /// a jack of its kind, a port that carries a level, its own or another
    /// instance's (journal/D-048), or a shared source: the map it now has. Jacks are shared: any
    /// instance may read any jack, and any port.
    ///
    /// # Errors
    ///
    /// [`Refused::NoSuch`] for no such instance, port or jack, or a port it
    /// may not read: one that carries sound, one past the last.
    pub fn set_input(
        &mut self,
        position: usize,
        port: usize,
        source: InputSource,
    ) -> Result<InputRoute, Refused> {
        if let InputSource::Lane { slot, port } = source
            && !self.offers(usize::from(slot), usize::from(port))
        {
            return Err(Refused::NoSuch);
        }
        let held = self.slots.get_mut(position).ok_or(Refused::NoSuch)?;
        let port = *held
            .instance
            .app()
            .input_ports()
            .get(port)
            .ok_or(Refused::NoSuch)?;
        if !held.inputs.set(port.kind, port.lane, source) {
            return Err(Refused::NoSuch);
        }
        held.tell_inputs();
        Ok(held.inputs)
    }

    /// The module's clock (journal/D-new-shared-sources).
    #[must_use]
    pub const fn clock(&self) -> &SharedClock {
        &self.clock
    }

    /// Gives the module's clock its settings. A port it already reads is
    /// kept, its applet gone or not (`KEEP` on the page `REPLACE`,
    /// journal/D-048): its other settings must still turn.
    ///
    /// # Errors
    ///
    /// [`Refused::NoSuch`] for a source or a reset it cannot newly read, a
    /// jack or a port past the last, a port that carries sound, the clock
    /// itself;
    /// [`Refused::OutOfRange`] for a tempo or a count of pulses it cannot
    /// take. Nothing has changed then.
    pub fn set_clock(&mut self, settings: ClockSettings) -> Result<(), Refused> {
        let before = *self.clock.settings();
        for (source, held) in [
            (settings.source, before.source),
            (settings.reset, before.reset),
        ] {
            // One it already reads stays, its port gone or not: its other
            // settings must still turn.
            if source != held && (source.is_clock() || !self.may_trigger(source)) {
                return Err(Refused::NoSuch);
            }
        }
        if !settings.in_range() {
            return Err(Refused::OutOfRange);
        }
        self.clock.set(settings);
        Ok(())
    }

    /// Whether a shared source may take `source` as its trigger: a jack, a
    /// port that carries a level, the clock at a ratio it gives, or a cell.
    fn may_trigger(&self, source: InputSource) -> bool {
        match source {
            InputSource::Off | InputSource::ClockReset => true,
            InputSource::Jack(jack) => usize::from(jack) < TRIGGER_CHANNELS,
            InputSource::Lane { slot, port } => self.offers(usize::from(slot), usize::from(port)),
            InputSource::Clock(ratio) => ratio.is_known(),
            InputSource::Global(cell) => cell.is_known(),
        }
    }

    /// Whether setting `line` of a cell may read `source`: as a trigger, or,
    /// for a level, a CV jack, a port that carries one, or a cell.
    fn may_read(&self, line: CellLine, source: InputSource) -> bool {
        match (line.reads(), source) {
            (InputKind::Cv, InputSource::Jack(jack)) => usize::from(jack) < CV_CHANNELS,
            (InputKind::Cv, source) if source.is_clock() => false,
            _ => self.may_trigger(source),
        }
    }

    /// The module's cells (journal/D-new-shared-sources).
    #[must_use]
    pub const fn cells(&self) -> &Cells {
        &self.cells
    }

    /// Gives `cell` its settings.
    ///
    /// # Errors
    ///
    /// [`Refused::NoSuch`] for a cell past the last, or a trigger or a level
    /// it cannot read, a jack or a port past the last, a port that carries
    /// sound, the clock for a level;
    /// [`Refused::OutOfRange`] for a value its line does not turn through.
    /// Nothing has changed then.
    pub fn set_cell(&mut self, cell: CellId, settings: CellSettings) -> Result<(), Refused> {
        let before = *self.cells.settings(cell);
        if !cell.is_known() {
            return Err(Refused::NoSuch);
        }
        for (line, source, held) in [
            (CellLine::In, settings.input, before.input),
            (CellLine::Reset, settings.reset, before.reset),
            (CellLine::Source, settings.signal, before.signal),
        ] {
            if source != held && !self.may_read(line, source) {
                return Err(Refused::NoSuch);
            }
        }
        if !settings.in_range() {
            return Err(Refused::OutOfRange);
        }
        self.cells.set(cell, settings);
        Ok(())
    }

    /// The cell the submenu of the instance with the focus has just asked to
    /// open, once: the engine shows its page.
    pub(crate) const fn take_cell_asked(&mut self) -> Option<CellId> {
        self.assigns.take_cell_asked()
    }

    /// Puts the shared sources back as they start without a patch: the clock
    /// internal, at 120 beats per minute, from its first beat, every cell
    /// free.
    fn reset_shared(&mut self) {
        self.clock.set(ClockSettings::DEFAULT);
        self.clock.restart();
        self.cells = Cells::new();
    }

    /// The slot and port that reach `output`, if any.
    fn holder(&self, output: CvChannel) -> Option<(usize, usize)> {
        for (slot, held) in self.slots.iter().enumerate() {
            for port in 0..MAX_OUTPUT_PORTS {
                if held.route.output(port) == Some(output) {
                    return Some((slot, port));
                }
            }
        }
        None
    }

    /// A route for `ports` over the outputs no instance reaches, in order,
    /// but those that start routed nowhere ([`Port::unrouted`]).
    fn free_route(&self, ports: &[Port]) -> PortRoute {
        let mut taken = [false; CV_CHANNELS];
        for held in &self.slots {
            for port in 0..MAX_OUTPUT_PORTS {
                if let Some(output) = held.route.output(port) {
                    taken[output.index()] = true;
                }
            }
        }
        let mut free = CvChannel::ALL
            .into_iter()
            .filter(|output| !taken[output.index()]);
        let mut route = PortRoute::OFF;
        for (rank, port) in ports.iter().enumerate() {
            if port.starts_routed() {
                route.set(rank, free.next());
            }
        }
        route
    }

    /// How each slot reads the instances' ports, through its input ports or
    /// its assignments.
    fn links(&self) -> Links {
        let mut links = Links::NONE;
        for (reader, slot) in self.slots.iter().enumerate() {
            for source in slot.inputs.slots_read() {
                links.add(reader, source, Link::Input);
            }
            for source in self.assigns.slots_read(owner_at(reader)) {
                links.add(reader, source, Link::Assign);
            }
        }
        links
    }

    /// Runs one tick of every instance: what each slot plays on the jacks its
    /// ports go to, and where. Only the one with the focus sees the panel. The slots
    /// go in the order of their links, each reading the levels of a slot
    /// already updated as they are on this tick, the others' and its own as
    /// on the last (journal/D-048, revision of 2026-12-05).
    pub fn update(&mut self, input: &InputSnapshot) -> [Routed<Sound>; MAX_INSTANCES] {
        self.update_with_memory(input, &mut [])
    }

    /// [`Self::update`] with the arena `memory` to lend: to the first
    /// instance that [asks](App::uses_memory), and to it alone until it is
    /// replaced; any other that asks is refused ([`Memory::Busy`],
    /// journal/D-062).
    pub fn update_with_memory(
        &mut self,
        input: &InputSnapshot,
        memory: &mut [i16],
    ) -> [Routed<Sound>; MAX_INSTANCES] {
        let mut input = *input;
        let mut quiet = input;
        quiet.silence_controls();
        let focused = self.focused_slot();
        let outputs = self.ports();
        let order = self.links().order();
        let delay = self.trigger_delay;
        let mut parts = [Routed::OFF; MAX_INSTANCES];
        let pool = &mut self.assigns;
        let levels = &mut self.levels;
        let lease = &mut self.lease;
        // Before the applets, so that its pulses reach them within the tick:
        // what it reads of their ports is the last tick's.
        input.bus = Bus::new(*levels, outputs).with_cells(self.cells.readings());
        self.clock.advance(&input);
        let clock = &self.clock;
        self.cells.advance(&mut input, clock, delay);
        let cells = input.bus.cells;
        for index in order {
            let slot = &mut self.slots[index];
            let mut seen = if index == focused { input } else { quiet };
            seen.bus = Bus::new(*levels, outputs).with_cells(cells);
            // An assignment names the jack it reads, not the input map
            // (journal/D-046): the pool reads the jacks as they come.
            let jacks = seen;
            slot.inputs.apply(&mut seen, clock, &mut slot.pulses);
            delay_triggers(&mut slot.history, &mut seen, delay);
            let app = slot.instance.app_mut();
            let assigned = &mut pool.read_view(owner_at(index), &jacks, app);
            let params = if app.uses_memory() {
                let granted = *lease.get_or_insert(index) == index;
                let lent = if granted {
                    Memory::Granted(&mut *memory)
                } else {
                    Memory::Busy
                };
                app.update_with_memory(&seen, assigned, lent)
            } else {
                app.update(&seen, assigned)
            };
            levels[index] = published(app, &params, outputs[index]);
            parts[index] = heard(&params, &levels[index], outputs[index].len(), &slot.route);
        }
        parts
    }

    /// Draws the screen of the instance with the focus: the arena `memory` to
    /// read if it holds the lease (journal/D-062), the render `cache` to use
    /// (journal/D-071).
    pub fn render(
        &self,
        frame: &mut FrameBuffer,
        context: &TickContext,
        memory: &[i16],
        cache: &mut RenderCache,
    ) {
        let lent = (self.lease == Some(self.focus)).then_some(memory);
        let assigned = self.assigns.view(owner_at(self.focus));
        self.focused().draw(frame, context, &assigned, lent, cache);
    }

    /// Works toward the next frame of the instance with the focus: whether it
    /// is ready to draw.
    pub fn prepare(&self, cache: &mut RenderCache) -> bool {
        self.focused()
            .make_ready(&self.assigns.view(owner_at(self.focus)), cache)
    }

    /// The slot that holds the arena's lease, if any (journal/D-062).
    #[must_use]
    pub const fn lease(&self) -> Option<usize> {
        self.lease
    }
}

/// The owner of the pool's entries for the instance at `index`, below
/// [`MAX_INSTANCES`].
fn owner_at(index: usize) -> Owner {
    debug_assert!(index < MAX_INSTANCES, "no slot {index}");
    Owner::instance(index).unwrap_or(Owner::FIRST)
}

/// The level each [`PortSignal::Cv`] port among `ports` carries, as `app`
/// gives it ([`App::level`]) or as the `params` it published hold it, 0 V
/// for the others: what the instances read of it.
fn published(app: &dyn App, params: &Params, ports: &[Port]) -> PortLevels {
    PortLevels::of(|index| match ports.get(index) {
        Some(port) if port.signal() == PortSignal::Cv => app
            .level(index)
            .or_else(|| params.held_level(index))
            .unwrap_or(0),
        _ => 0,
    })
}

/// What the audio side plays of an instance: `params` and `levels`, what it
/// published, and the `route` of its `ports` (journal/D-046).
///
/// With a port per lane at most, its sound, a level no jack gets left out
/// ([`Params::heard_along`]). With more, the level of each port routed to a
/// jack, on the lane of that jack's rank: four at most, as there are jacks.
/// Either way a level that reaches no jack changes nothing here, so that the
/// sound is not prepared again for it (journal/D-040); what makes a sound is
/// kept, heard or not.
fn heard(params: &Params, levels: &PortLevels, ports: usize, route: &PortRoute) -> Routed<Sound> {
    if ports <= CV_CHANNELS {
        let mut lanes = Route::OFF;
        for lane in 0..CV_CHANNELS {
            lanes.set(lane, route.output(lane));
        }
        return Routed {
            params: params.heard_along(&lanes),
            route: lanes,
        };
    }
    let mut played = [0; CV_CHANNELS];
    let mut lanes = Route::OFF;
    for (port, level) in levels.to_array().into_iter().enumerate() {
        if let Some(jack) = route.output(port) {
            played[jack.index()] = level;
            lanes.set(jack.index(), Some(jack));
        }
    }
    Routed {
        params: Params::levels(played),
        route: lanes,
    }
}

impl Default for AppHost {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::diagnostic::DiagnosticApp;
    use super::param::Refused;
    use super::scope::ScopeApp;
    use super::{
        App, AppHost, AppId, InputSnapshot, Instance, MAX_INPUT_PORTS, MAX_INSTANCES,
        MAX_OUTPUT_PORTS, Port, PortLevels, PortRoute, PortSignal, heard,
    };
    use crate::apps::sound::Params;
    use crate::audio::Route;
    use crate::audio::basic::Channel;
    use crate::platform::{CV_CHANNELS, CvChannel, MilliVolts};

    fn snapshot(cv1: MilliVolts, cv2: MilliVolts) -> InputSnapshot {
        let mut input = InputSnapshot {
            elapsed_micros: 1_000,
            ..InputSnapshot::default()
        };
        input.cv[0] = cv1;
        input.cv[1] = cv2;
        input
    }

    #[test]
    fn a_port_routed_nowhere_reads_its_rest() {
        use super::{
            InputKind, InputPort, InputRoute, InputSource, PulseReader, Rest, SharedClock,
        };
        use crate::platform::TRIGGER_CHANNELS;
        let ports = [
            InputPort::new("GATE", InputKind::Trigger, 0).resting(Rest::High),
            InputPort::new("STRIKE", InputKind::Trigger, 3)
                .reading(InputSource::Off)
                .resting(Rest::Follows(0)),
            InputPort::new("RESET", InputKind::Trigger, 1).reading(InputSource::Off),
        ];
        let mut route = InputRoute::for_ports(&ports);
        let mut input = snapshot(0, 0);
        input.triggers = [true, true, false, false];
        let triggers = |route: &InputRoute, input: &InputSnapshot| {
            let mut seen = *input;
            let mut pulses = [PulseReader::IDLE; TRIGGER_CHANNELS];
            route.apply(&mut seen, &SharedClock::new(), &mut pulses);
            seen.triggers
        };
        assert_eq!(
            triggers(&route, &input),
            [true, false, false, true],
            "GATE on TR1, RESET off and low, STRIKE following GATE's TR1"
        );
        // STRIKE follows GATE wherever it goes; GATE at OFF reads high, but
        // STRIKE follows its source, which is nothing.
        route.set(InputKind::Trigger, 0, InputSource::Jack(2));
        assert!(!triggers(&route, &input)[3]);
        input.triggers[2] = true;
        assert!(triggers(&route, &input)[3]);
        route.set(InputKind::Trigger, 0, InputSource::Off);
        let seen = triggers(&route, &input);
        assert!(seen[0] && !seen[3]);
    }

    #[test]
    fn a_lane_is_sourced_by_its_own_source_or_the_one_it_follows() {
        use super::{InputKind, InputPort, InputRoute, InputSource, Rest};
        let ports = [
            InputPort::new("GATE", InputKind::Trigger, 0).resting(Rest::High),
            InputPort::new("STRIKE", InputKind::Trigger, 3)
                .reading(InputSource::Off)
                .resting(Rest::Follows(0)),
            InputPort::new("RESET", InputKind::Trigger, 1).reading(InputSource::Off),
        ];
        let mut route = InputRoute::for_ports(&ports);
        assert_eq!(
            route.sourced().triggers,
            [true, false, true, true],
            "STRIKE on TR1"
        );
        route.set(InputKind::Trigger, 0, InputSource::Off);
        assert_eq!(
            route.sourced().triggers,
            [false, false, true, false],
            "GATE reads nothing, and STRIKE follows it"
        );
        route.set(InputKind::Trigger, 3, InputSource::Jack(2));
        assert_eq!(route.sourced().triggers, [false, false, true, true]);
    }

    #[test]
    fn no_applet_starts_with_an_input() {
        for id in AppId::ALL {
            let mut host = AppHost::new();
            assert!(host.select_at(0, id));
            assert_eq!(host.assigns_used(), 0, "{id:?}");
        }
    }

    #[test]
    fn a_new_instance_frees_the_inputs_of_the_old() {
        use crate::modulation::{Assign, Source};
        let mut host = AppHost::new();
        assert!(host.select_at(1, AppId::Supersaw));
        let cv2 = Assign {
            input: Some(Source::Jack(CvChannel::Two)),
            ..Assign::NONE
        };
        host.set_assign(1, 1, cv2).unwrap();
        assert_eq!(host.assigns_used(), 1);
        assert!(host.select_at(1, AppId::Ratchet));
        assert_eq!(host.assigns_used(), 0, "SUPERSAW's went with it");
        assert_eq!(host.assign(1, 0), Some(Assign::NONE));
        assert_eq!(
            host.set_assign(1, 1, cv2),
            Err(Refused::NoSuch),
            "RATCHET's GATE takes no input"
        );
    }

    #[test]
    fn an_input_no_submenu_could_offer_is_refused() {
        use crate::modulation::{Assign, Source};
        let mut host = AppHost::new();
        assert!(host.select_at(0, AppId::Supersaw));
        assert!(host.select_at(1, AppId::Melody));
        assert!(host.select_at(2, AppId::Tone));
        let assignable = |host: &AppHost, position: usize| {
            host.at(position)
                .unwrap()
                .param_specs()
                .iter()
                .position(|spec| spec.assignable)
                .unwrap()
        };
        let reading = |slot, port| Assign {
            input: Some(Source::Lane { slot, port }),
            ..Assign::NONE
        };
        let supersaw = assignable(&host, 0);
        let past_the_ports = u8::try_from(MAX_OUTPUT_PORTS).unwrap();
        // What the submenu offered once, or a port that has gone since:
        // kept, reading 0 V until a level is there (journal/D-048).
        for (slot, port, why) in [
            (1, 0, "MELODY's NOTE"),
            (2, 0, "TONE's port carries sound"),
            (1, 4, "past MELODY's last, one an applet may have"),
            (3, 0, "an empty slot"),
        ] {
            assert_eq!(
                host.set_assign(0, supersaw, reading(slot, port)),
                Ok(reading(slot, port)),
                "{why}"
            );
        }
        for (slot, port, why) in [
            (1, past_the_ports, "past the last port any instance has"),
            (4, 0, "past the last slot"),
            (u8::MAX, u8::MAX, "far past"),
        ] {
            assert_eq!(
                host.set_assign(0, supersaw, reading(slot, port)),
                Err(Refused::NoSuch),
                "{why}"
            );
        }
        let melody = assignable(&host, 1);
        assert_eq!(
            host.set_assign(1, melody, reading(1, 0)),
            Ok(reading(1, 0)),
            "its own port, read a tick late"
        );
        assert_eq!(
            host.assign(0, supersaw).unwrap().input,
            Some(Source::Lane { slot: 3, port: 0 }),
            "a refusal changes nothing"
        );
    }

    #[test]
    fn an_assignment_the_pool_has_no_room_for_is_refused() {
        use crate::modulation::pool::POOL_ENTRIES;
        use crate::modulation::{Assign, Source};
        let mut host = AppHost::new();
        for position in 0..MAX_INSTANCES {
            assert!(host.select_at(position, AppId::Acidity));
        }
        let cv3 = Assign {
            input: Some(Source::Jack(CvChannel::Three)),
            ..Assign::NONE
        };
        let mut refused = None;
        'fill: for position in 0..MAX_INSTANCES {
            for index in 0..super::acidity::PARAM_SPECS.len() {
                match host.set_assign(position, index, cv3) {
                    Ok(_) | Err(Refused::NoSuch) => {}
                    Err(other) => {
                        refused = Some(other);
                        break 'fill;
                    }
                }
            }
        }
        assert_eq!(refused, Some(Refused::Full));
        assert_eq!(host.assigns_used(), POOL_ENTRIES);
    }

    #[test]
    fn ports_that_say_nothing_keep_the_jack_of_their_rank() {
        use super::{InputKind, InputPort, InputRoute};
        let ports = [
            InputPort::new("CLOCK", InputKind::Trigger, 0),
            InputPort::new("IN", InputKind::Cv, 0),
        ];
        assert_eq!(InputRoute::for_ports(&ports), InputRoute::IDENTITY);
    }

    #[test]
    fn app_indices_are_dense_and_ordered() {
        for (expected, id) in AppId::ALL.into_iter().enumerate() {
            assert_eq!(id.index(), expected);
            assert_eq!(AppId::from_index(expected), Some(id));
        }
        assert_eq!(AppId::from_index(AppId::ALL.len()), None);
    }

    #[test]
    fn weave_follows_catalyst_in_triggers() {
        let triggers = AppId::ALL
            .into_iter()
            .filter(|id| id.category() == super::Category::Triggers);
        assert!(
            triggers.eq([AppId::Ratchet, AppId::Catalyst, AppId::Weave]),
            "the menu's order"
        );
        assert_eq!(AppId::Weave.name(), "WEAVE");
    }

    #[test]
    fn every_app_has_a_name_that_fits_the_screen() {
        for id in AppId::ALL {
            assert_ne!(id.name(), "");
            assert!(
                id.name().len() <= 24,
                "{} would overflow a menu row",
                id.name()
            );
        }
    }

    #[test]
    fn the_ports_of_every_applet_fit() {
        // A sound has a lane per jack: with more ports than that, every one
        // must be a level the applet itself gives, or it is never heard.
        for id in AppId::ALL {
            let instance = Instance::new(id);
            let app = instance.app();
            let ports = app.output_ports();
            assert!(ports.len() <= MAX_OUTPUT_PORTS, "{}", id.name());
            if ports.len() > CV_CHANNELS {
                for (index, port) in ports.iter().enumerate() {
                    let name = port.name();
                    assert_eq!(port.signal(), PortSignal::Cv, "{}: {name}", id.name());
                    assert!(app.level(index).is_some(), "{}: {name}", id.name());
                }
            }
        }
    }

    #[test]
    fn a_port_past_the_lanes_is_heard_on_its_jack() {
        let levels = PortLevels::of(|port| 100 * (i32::try_from(port).unwrap() + 1));
        let mut route = PortRoute::OFF;
        route.set(7, Some(CvChannel::One));
        route.set(2, Some(CvChannel::Four));
        let played = heard(&Params::REST, &levels, MAX_OUTPUT_PORTS, &route);
        assert_eq!(played.params, Params::levels([800, 0, 0, 300]));
        let outputs = [0, 1, 2, 3].map(|lane| played.route.output(lane));
        let [one, _, _, four] = CvChannel::ALL.map(Some);
        assert_eq!(outputs, [one, None, None, four]);
    }

    /// `DIAGNOSTIC` mirrors each input: `CV2` moves its second port alone.
    /// `ENTROPIC` draws `RAND` at its own rate, more than once a second.
    #[test]
    fn a_level_no_jack_gets_prepares_no_sound() {
        let played = |host: &mut AppHost, cv2| host.update(&snapshot(1_000, cv2))[0];
        let mut host = AppHost::new();
        host.select(AppId::Diagnostic);
        assert_ne!(played(&mut host, 0), played(&mut host, 2_000), "on B");
        host.set_route(0, 1, None).unwrap();
        assert_eq!(played(&mut host, 0), played(&mut host, 2_000), "nowhere");
        assert_eq!(host.bus().level(0, 1), 2_000, "still there to be read");

        host.select(AppId::Entropic);
        let drawn = |host: &mut AppHost| {
            let mut second = snapshot(0, 0);
            second.elapsed_micros = 1_000_000;
            (host.update(&second)[0], host.bus().level(0, 1))
        };
        for routed in [true, false] {
            let jack = routed.then_some(CvChannel::Two);
            host.set_route(0, 1, jack).unwrap();
            let (first, second) = (drawn(&mut host), drawn(&mut host));
            assert_ne!(first.1, second.1, "a new level each time");
            assert_eq!(first.0 != second.0, routed);
        }
    }

    #[test]
    fn no_applet_has_more_input_ports_than_lanes() {
        // The probe's list of what each reads has that many places.
        for id in AppId::ALL {
            let ports = Instance::new(id).app().input_ports().len();
            assert!(ports <= MAX_INPUT_PORTS, "{}: {ports}", id.name());
        }
    }

    #[test]
    fn every_cv_port_of_every_applet_has_a_level() {
        // A port declared a level that neither the applet nor its
        // parameters give would be offered, and read 0 V without a word.
        for id in AppId::ALL {
            let mut host = AppHost::new();
            assert!(host.select_at(0, id), "{}", id.name());
            let params = host.update(&snapshot(0, 0))[0].params;
            let app = host.at(0).unwrap();
            for (lane, port) in app.output_ports().iter().enumerate() {
                let level = app.level(lane).or_else(|| params.held_level(lane));
                assert_eq!(
                    level.is_some(),
                    port.signal() == PortSignal::Cv,
                    "{}: {}",
                    id.name(),
                    port.name()
                );
            }
        }
    }

    #[test]
    fn every_instance_is_the_applet_that_names_it() {
        for id in AppId::ALL {
            let instance = Instance::new(id);
            assert_eq!(instance.app().id(), id);
            assert_eq!(instance.app().name(), id.name());
        }
    }

    #[test]
    fn a_fresh_host_has_every_slot_empty() {
        let mut host = AppHost::new();
        assert_eq!(host.current(), AppId::Nothing);
        assert_eq!(host.focus(), 0);
        assert_eq!(host.occupied(), [false; MAX_INSTANCES]);
        for position in 0..MAX_INSTANCES {
            assert_eq!(host.at(position).map(App::id), Some(AppId::Nothing));
            assert!(host.route_at(position).unwrap().is_off());
        }
        assert!(host.get(AppId::Diagnostic).is_none(), "only what runs");

        host.select(AppId::Diagnostic);
        assert_eq!(host.route(), Route::IDENTITY, "every output its own");
    }

    #[test]
    fn the_running_app_decides_what_the_outputs_carry() {
        let mut host = AppHost::new();
        host.select(AppId::Diagnostic);
        let diagnostic = host.update(&snapshot(1_000, 2_000))[0].params;
        assert_eq!(
            diagnostic.as_basic().unwrap().channels[1],
            Channel::Level(2_000),
            "the diagnostic applet mirrors channel by channel"
        );

        host.select(AppId::Scope);
        let scope = host.update(&snapshot(1_000, 2_000))[0].params;
        assert_eq!(
            scope,
            Params::levels([1_000; CV_CHANNELS]),
            "the scope buffers CV1 to every output, which no output mode can do"
        );
    }

    #[test]
    fn selecting_the_same_kind_keeps_it_another_starts_afresh() {
        let mut host = AppHost::new();
        host.select(AppId::Scope);
        host.update(&snapshot(1_000, 0));
        host.select(AppId::Scope);
        assert_eq!(
            host.find::<ScopeApp>().unwrap().level(),
            1_000,
            "idempotent"
        );

        host.select(AppId::Diagnostic);
        host.select(AppId::Scope);
        assert_eq!(
            host.find::<ScopeApp>().unwrap().level(),
            0,
            "a new instance, not the one left (journal/D-046)"
        );
        assert!(host.find::<DiagnosticApp>().is_none());
    }

    #[test]
    fn an_app_put_in_an_empty_slot_takes_the_free_outputs() {
        let mut host = AppHost::new();
        host.select(AppId::Ratchet);
        assert_eq!(host.route(), Route::first(2), "A and B");
        assert!(host.select_at(1, AppId::Ratchet));
        let mut second = PortRoute::OFF;
        second.set(0, Some(CvChannel::Three));
        second.set(1, Some(CvChannel::Four));
        assert_eq!(host.route_at(1), Some(second), "C and D");
        assert_eq!(host.focus(), 0, "the focus stays where it was");
        for position in 2..MAX_INSTANCES {
            assert!(host.select_at(position, AppId::Tone));
            assert!(host.route_at(position).unwrap().is_off(), "no output left");
        }
        assert!(!host.select_at(MAX_INSTANCES, AppId::Tone), "no such slot");
    }

    #[test]
    fn catalyst_starts_with_one_lane_on_the_jacks() {
        let held = |host: &AppHost, slot: usize| {
            let ports = host.at(slot).unwrap().output_ports();
            let route = host.route_at(slot).unwrap();
            CvChannel::ALL.map(|jack| {
                let holder = (0..ports.len()).find(|&port| route.output(port) == Some(jack));
                holder.map(|port| ports[port].name())
            })
        };
        let mut host = AppHost::new();
        host.select(AppId::Catalyst);
        assert_eq!(held(&host, 0), [Some("TRG1"), Some("ACC1"), None, None]);
        // C and D are left to the next applet, and a busy jack passed over.
        assert!(host.select_at(1, AppId::Ratchet));
        assert_eq!(held(&host, 1), [None, None, Some("THRU"), Some("BRST")]);
        host.select(AppId::Tone);
        host.set_route(0, 0, None).unwrap();
        assert!(host.select_at(2, AppId::Catalyst));
        let one = held(&host, 2);
        assert_eq!(one, [Some("TRG1"), None, None, None], "{one:?}");
    }

    #[test]
    fn a_port_that_starts_nowhere_leaves_its_jack_to_the_next() {
        let ports = [
            Port::cv("A").unrouted(),
            Port::cv("B"),
            Port::cv("C").unrouted(),
            Port::cv("D"),
        ];
        let route = AppHost::new().free_route(&ports);
        let outputs = [0, 1, 2, 3].map(|port| route.output(port));
        let [one, two, ..] = CvChannel::ALL.map(Some);
        assert_eq!(outputs, [None, one, None, two]);
    }

    #[test]
    fn a_jack_a_late_port_holds_is_no_one_elses() {
        let mut host = AppHost::new();
        host.select(AppId::Weave);
        for port in 0..CV_CHANNELS {
            host.set_route(0, port, None).unwrap();
        }
        // The last of its twelve ports, past the lanes of a sound.
        let last = MAX_OUTPUT_PORTS - 1;
        host.set_route(0, last, Some(CvChannel::Two)).unwrap();
        assert!(host.select_at(1, AppId::Diagnostic));
        let outputs = [0, 1, 2, 3].map(|port| host.route_at(1).unwrap().output(port));
        let [one, _, three, four] = CvChannel::ALL.map(Some);
        assert_eq!(outputs, [one, three, four, None], "B passed over");
        assert_eq!(
            host.set_route(1, 3, Some(CvChannel::Two)),
            Err(Refused::Taken)
        );
        assert_eq!(
            host.set_route(0, 0, Some(CvChannel::Two)),
            Err(Refused::Taken),
            "its own ports no more than another's"
        );
    }

    #[test]
    fn every_instance_runs_and_only_the_focused_one_sees_the_panel() {
        let mut host = AppHost::new();
        host.select(AppId::Scope);
        host.select_at(1, AppId::Diagnostic);
        assert!(host.set_focus(1));
        let mut input = snapshot(1_500, 0);
        input.controls.encoder_delta = [3, 0];
        let parts = host.update(&input);
        assert_eq!(
            parts[0].params,
            Params::levels([1_500; CV_CHANNELS]),
            "the scope runs without the focus"
        );
        assert!(
            parts[1].route.is_off(),
            "the scope holds every output: none left for the second"
        );
        assert!(host.set_focus(0));
        assert_eq!(host.current(), AppId::Scope);
        assert!(!host.set_focus(MAX_INSTANCES));
    }

    #[test]
    fn the_focus_steps_through_every_slot_round_the_ends() {
        let mut host = AppHost::new();
        host.step_focus(false);
        assert_eq!(
            host.focus(),
            MAX_INSTANCES - 1,
            "left of the first: the last"
        );
        assert_eq!(host.current(), AppId::Nothing, "empty slots too");
        host.step_focus(true);
        assert_eq!(host.focus(), 0);
    }

    #[test]
    fn an_output_is_never_shared() {
        let mut host = AppHost::new();
        host.select(AppId::Ratchet);
        host.select_at(1, AppId::Ratchet);
        assert_eq!(
            host.set_route(1, 0, Some(CvChannel::One)),
            Err(Refused::Taken),
            "A belongs to the first"
        );
        assert_eq!(
            host.set_route(1, 2, None),
            Err(Refused::NoSuch),
            "two ports"
        );
        assert_eq!(
            host.set_route(2, 0, None),
            Err(Refused::NoSuch),
            "NOTHING has no port"
        );
        assert!(host.set_route(0, 1, None).is_ok(), "the first frees B");
        let route = host.set_route(1, 0, Some(CvChannel::Two)).unwrap();
        assert_eq!(route.output(0), Some(CvChannel::Two));
        assert_eq!(
            host.set_route(1, 0, Some(CvChannel::Two)),
            Ok(route),
            "a port may keep its own output"
        );
    }

    #[test]
    fn nothing_frees_the_outputs_and_leaves_the_others_in_place() {
        let mut host = AppHost::new();
        host.select(AppId::Ratchet);
        host.select_at(1, AppId::Tone);
        assert_eq!(host.route_at(1).unwrap().output(0), Some(CvChannel::Three));
        assert!(host.select_at(0, AppId::Nothing));
        assert!(host.route().is_off(), "an empty slot holds no output");
        assert_eq!(
            host.at(1).map(App::id),
            Some(AppId::Tone),
            "TONE stays in its slot"
        );
        host.select(AppId::Ratchet);
        assert_eq!(
            host.route(),
            Route::first(2),
            "A and B again: C and D stay TONE's"
        );
    }

    #[test]
    fn a_port_routed_nowhere_is_not_prepared() {
        let mut host = AppHost::new();
        host.select(AppId::Supersaw);
        let parts = |host: &mut AppHost| {
            host.update(&snapshot(0, 0))[0]
                .params
                .as_supersaw()
                .unwrap()
                .parts
        };
        assert!(parts(&mut host)[2].is_some(), "SUB on C");
        host.set_route(0, 2, None).unwrap();
        assert!(parts(&mut host)[2].is_none(), "SUB off: not prepared");
        host.select_at(1, AppId::Ratchet);
        let route = host.route_at(1).unwrap();
        assert_eq!(
            (route.output(0), route.output(1)),
            (Some(CvChannel::Three), Some(CvChannel::Four)),
            "RATCHET takes the jacks SUPERSAW left"
        );
    }
}
