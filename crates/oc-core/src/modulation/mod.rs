//! Modulating a parameter by a CV input (journal/D-035, D-036): which
//! input, the operations its signal goes through ([`ops`]), what it does to
//! the panel's value (`SET`, `ADD`, `MULT`), and the range seen lately. The
//! page that edits it is [`editor`]; the state an applet keeps of its inputs,
//! [`slots`].
//!
//! The input is a [`Source`]: a CV jack, a port of an instance that
//! carries a level (journal/D-048), or a cell of the module
//! (journal/D-new-shared-sources), read off the [`Bus`] its applet is
//! given with each tick, without the converters. Each is shaped and applied
//! by its effect, [`Effect::Set`] until another is picked: the parameter
//! takes the value its input carries. A cell that gives a whole number is
//! shaped in whole units, then applied in the parameter's own unit
//! ([`NumberRate`]).
//!
//! What a parameter means stays with its applet: the signal that sweeps it
//! end to end when it follows its input, by which a number is put in its unit
//! ([`NumberRate`]), how an effect applies to its value (see [`multiplied`]
//! for `MULT`), and how it shows.

pub mod editor;
pub mod ops;
pub mod pool;
pub mod slots;

use core::fmt::Write as _;

use ops::Ops;
use serde::{Deserialize, Serialize};

use crate::acceleration::Turn;
use crate::apps::param::Refused;
use crate::apps::{App, Bus, InputSnapshot, MAX_INSTANCES};
use crate::fmt::TextBuf;
use crate::framebuffer::FrameBuffer;
use crate::gfx::{self, Point};
use crate::platform::{CV_CHANNELS, CvChannel, MilliVolts};
use crate::shared::cell::{CELLS, CellId};
use crate::text::{self, Alignment, TextStyle};

/// What an input does to the value its parameter has on the panel
/// (journal/D-035).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Effect {
    /// The parameter follows the input, from a fixed value at 0 V.
    Set,
    /// The input is added to the panel's value.
    Add,
    /// The panel's value is multiplied by the input over [`UNIT_MV`].
    Mul,
}

/// The input that leaves a value unchanged under [`Effect::Mul`]: 5 V, the
/// top of a unipolar envelope or LFO.
pub const UNIT_MV: MilliVolts = 5_000;

/// `value * millivolts / UNIT_MV`, rounded to the nearest: [`Effect::Mul`]
/// on a value in whole units.
#[must_use]
pub fn multiplied(value: i64, millivolts: MilliVolts) -> i64 {
    let product = value * i64::from(millivolts);
    let unit = i64::from(UNIT_MV);
    (product + product.signum() * unit / 2) / unit
}

/// How an input moves a setting that takes one, in the setting's own
/// units: its bounds, its value at 0 V under `SET`, and how many units a
/// number of millivolts makes. `MELODY` and `ACIDITY` describe their settings
/// by it (journal/D-047, D-051).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rate {
    bounds: (i32, i32),
    /// Its value at 0 V under `SET`.
    zero: i32,
    /// Units per millivolts, as a fraction.
    ratio: (i32, i32),
}

impl Rate {
    /// `bounds`, `zero` at 0 V under `SET`, `ratio.0` units every
    /// `ratio.1` millivolts.
    #[must_use]
    pub const fn new(bounds: (i32, i32), zero: i32, ratio: (i32, i32)) -> Self {
        Self {
            bounds,
            zero,
            ratio,
        }
    }

    /// Its least and its most.
    #[must_use]
    pub const fn bounds(self) -> (i32, i32) {
        self.bounds
    }

    /// Its value at 0 V under `SET`.
    #[must_use]
    pub const fn zero(self) -> i32 {
        self.zero
    }

    /// `millivolts` as units, rounded to the nearest.
    fn units(self, millivolts: MilliVolts) -> i64 {
        let (units, per) = (i64::from(self.ratio.0), i64::from(self.ratio.1));
        let product = i64::from(millivolts) * units;
        (product + product.signum() * per / 2) / per
    }

    /// `base` moved by `millivolts` under `effect`, within its bounds.
    #[must_use]
    pub fn apply(self, base: i32, millivolts: MilliVolts, effect: Effect) -> i32 {
        let moved = match effect {
            Effect::Set => i64::from(self.zero) + self.units(millivolts),
            Effect::Add => i64::from(base) + self.units(millivolts),
            Effect::Mul => multiplied(i64::from(base), millivolts),
        };
        let bounded = moved.clamp(i64::from(self.bounds.0), i64::from(self.bounds.1));
        i32::try_from(bounded).unwrap_or(self.zero)
    }

    /// The signal that sweeps it from its least to its most under `SET`.
    #[must_use]
    pub const fn sweep(self) -> (MilliVolts, MilliVolts) {
        let (units, per) = self.ratio;
        (
            (self.bounds.0 - self.zero) * per / units,
            (self.bounds.1 - self.zero) * per / units,
        )
    }

    /// Where `value` sits in its bounds, in thousandths.
    #[must_use]
    pub fn permille(self, value: i32) -> i32 {
        let (low, high) = self.bounds;
        let span = i64::from((high - low).max(1));
        let at = (i64::from(value) - i64::from(low)) * 1_000 / span;
        i32::try_from(at.clamp(0, 1_000)).unwrap_or(0)
    }
}

/// How a whole number moves a parameter that counts in whole numbers: the
/// signal its applet takes for it, so that the applet, which only knows
/// signals, lands on the number itself (journal/D-new-shared-sources).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NumberRate {
    /// The values at the ends of `sweep`
    /// ([`App::number_bounds`](crate::apps::App::number_bounds)).
    pub bounds: (i32, i32),
    /// The signal that gives them when the parameter follows its input
    /// ([`App::assign_sweep`](crate::apps::App::assign_sweep)).
    pub sweep: (MilliVolts, MilliVolts),
}

impl NumberRate {
    /// How a number moves the parameter of `app` whose slot is `slot`, `None`
    /// for one that takes none.
    fn of(app: &dyn App, slot: usize) -> Option<Self> {
        let index = slots::param_at(app.param_specs(), slot)?;
        Some(Self {
            bounds: app.number_bounds(index)?,
            sweep: app.assign_sweep(index)?,
        })
    }

    /// The signal that applies `number` under `effect`: the value itself, so
    /// many more, or as many times the panel's.
    #[must_use]
    pub fn millivolts(self, number: i32, effect: Effect) -> MilliVolts {
        let span = i64::from((self.bounds.1 - self.bounds.0).max(1));
        let width = i64::from(self.sweep.1 - self.sweep.0);
        let of_units = |units: i32| {
            let product = i64::from(units) * width;
            MilliVolts::try_from((product + product.signum() * span / 2) / span).unwrap_or(0)
        };
        match effect {
            Effect::Set => self.sweep.0 + of_units(number - self.bounds.0),
            Effect::Add => of_units(number),
            Effect::Mul => number.saturating_mul(UNIT_MV),
        }
    }
}

/// Bound of a shaped signal either side of 0 V.
const ASSIGN_RANGE_MV: MilliVolts = 10_000;

/// The values from `-range` to `range` by `step`: what a fast turn's steps
/// scale by (journal/D-059).
const fn values_within(range: i32, step: i32) -> u32 {
    (2 * range / step + 1).unsigned_abs()
}

/// How long a slice of the readings window lasts: the range seen covers the
/// last one to two of them, so it follows a signal that changes (a new
/// waveform, a smaller swing) within twice this, and still holds a whole
/// cycle of an LFO down to a quarter of a hertz.
pub const WINDOW_MICROS: u32 = 2_000_000;

/// The lowest and highest reading lately: the slice under way and the one
/// before, each [`WINDOW_MICROS`] long.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Window {
    current: Option<(MilliVolts, MilliVolts)>,
    previous: Option<(MilliVolts, MilliVolts)>,
    /// Time since the slice under way began.
    age_micros: u32,
}

impl Window {
    const fn new() -> Self {
        Self {
            current: None,
            previous: None,
            age_micros: 0,
        }
    }

    /// Adds `reading`, `elapsed` after the last one; a slice that has lasted
    /// its time becomes the previous one, the oldest is forgotten.
    fn add(&mut self, reading: MilliVolts, elapsed: u32) {
        self.age_micros = self.age_micros.saturating_add(elapsed);
        if self.age_micros >= WINDOW_MICROS {
            self.previous = self.current.take();
            self.age_micros = 0;
        }
        self.current = Some(widened(self.current, (reading, reading)));
    }

    /// The range over both slices.
    fn range(&self) -> Option<(MilliVolts, MilliVolts)> {
        match (self.current, self.previous) {
            (Some(current), previous) => Some(widened(previous, current)),
            (None, previous) => previous,
        }
    }
}

/// `range` widened to take `other` in.
fn widened(
    range: Option<(MilliVolts, MilliVolts)>,
    other: (MilliVolts, MilliVolts),
) -> (MilliVolts, MilliVolts) {
    range.map_or(other, |(low, high)| (low.min(other.0), high.max(other.1)))
}

/// Radius of the mark of a setting that can take an input and has none.
const INPUT_MARK_RADIUS: i32 = 2;

/// `name` in the two characters left beside a setting's value, for a port
/// that adds or multiplies (`+1:NO`): its first two letters, or its first
/// and the digit it ends by, which tells `OUT1` from `OUT2`.
fn brief_name(name: &str) -> TextBuf<2> {
    let mut brief = TextBuf::new();
    let mut symbols = name.chars();
    let first = symbols.next();
    let digit = symbols.clone().last().filter(char::is_ascii_digit);
    for symbol in first.into_iter().chain(digit.or_else(|| symbols.next())) {
        let _ = brief.write_char(symbol);
    }
    brief
}

/// Draws, at the right of a setting's row from `top` up to `right`, what its
/// input is (journal/D-036): its name and effect (`+CV1`), for a port its
/// slot and `port_name` (`=1:NOTE`, `+1:NO`, journal/D-048),
/// or, for a setting that could take one and has none, a small ring, as a
/// jack would show, so that the settings an input can move stand out at a
/// glance. In `style`'s ink, so it reads on a highlighted row as on the
/// others.
pub fn draw_input(
    frame: &mut FrameBuffer,
    assign: &Assign,
    port_name: Option<&str>,
    right: i32,
    top: i32,
    style: TextStyle,
) {
    if assign.input.is_some() {
        let mut name = TextBuf::<8>::new();
        assign.write(&mut name, port_name);
        text::draw(
            frame,
            name.as_str(),
            Point::new(right, top),
            style.aligned(Alignment::Right),
        );
    } else {
        let centre = Point::new(right - INPUT_MARK_RADIUS - 1, top + 3);
        gfx::circle(frame, centre, INPUT_MARK_RADIUS, style.color);
    }
}

/// What an assignment reads (journal/D-048): a CV jack, port `port` of
/// the instance in slot `slot`, the reader's own included, which must carry
/// a level ([`PortSignal::Cv`](crate::apps::PortSignal::Cv)), else it reads
/// 0 V, or a cell of the module (journal/D-new-shared-sources). A patch holds
/// them: a new one goes last.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Source {
    /// A CV input, `CV1` to `CV4`.
    Jack(CvChannel),
    /// An output port of an instance, by its slot (0 for the first) and its
    /// rank among the instance's output ports.
    Lane {
        /// The instance's slot, from 0.
        slot: u8,
        /// The port's rank among the instance's output ports, from 0.
        port: u8,
    },
    /// A cell of the module, `G1` to `G8`.
    Global(CellId),
}

impl Source {
    /// Port `port` of the instance in slot `slot`, `None` past the last slot
    /// or the last lane.
    #[must_use]
    pub fn lane(slot: usize, port: usize) -> Option<Self> {
        (slot < MAX_INSTANCES && port < CV_CHANNELS).then(|| Self::Lane {
            slot: u8::try_from(slot).unwrap_or(0),
            port: u8::try_from(port).unwrap_or(0),
        })
    }

    /// Whether the module has it: a port of a slot and a lane it has, offered
    /// or not, or a cell it has. One read off a patch or a message may be
    /// past the last.
    #[must_use]
    pub fn is_known(self) -> bool {
        match self {
            Self::Jack(_) => true,
            Self::Lane { slot, port } => Self::lane(usize::from(slot), usize::from(port)).is_some(),
            Self::Global(cell) => cell.is_known(),
        }
    }

    /// What it reads now, before any shaping: the jack's level in `cv`, the
    /// level the port published on `bus`, or the cell's; 0 V for a cell that
    /// gives a number ([`Assign::number`]).
    #[must_use]
    pub fn read(self, cv: &[MilliVolts; CV_CHANNELS], bus: &Bus) -> MilliVolts {
        match self {
            Self::Jack(channel) => cv[channel.index()],
            Self::Lane { slot, port } => bus.level(usize::from(slot), usize::from(port)),
            Self::Global(cell) => bus.cell(cell).level(),
        }
    }

    /// The name after its own of what it reads on `bus`: the port's, `None`
    /// for one that is no more, or what the cell does.
    #[must_use]
    pub fn port_name(self, bus: &Bus) -> Option<&'static str> {
        match self {
            Self::Jack(_) => None,
            Self::Lane { slot, port } => bus
                .port(usize::from(slot), usize::from(port))
                .map(|port| port.name()),
            Self::Global(cell) => Some(bus.cell(cell).kind.offer()),
        }
    }

    /// Writes its name: `CV1`; the slot from 1 and `port_name`, the name of
    /// the port it reads (`1:NOTE`), `1:--` without one, a port that is no
    /// more; or the cell and what it does, if `port_name` says it (`G1:LFO`,
    /// `G1`).
    pub fn write_name<const N: usize>(self, out: &mut TextBuf<N>, port_name: Option<&str>) {
        let _ = match self {
            Self::Jack(channel) => write!(out, "CV{}", channel.index() + 1),
            Self::Lane { slot, .. } => {
                let name = port_name.unwrap_or("--");
                write!(out, "{}:{name}", u32::from(slot) + 1)
            }
            Self::Global(cell) => match port_name {
                Some(name) => write!(out, "{cell}:{name}"),
                None => write!(out, "{cell}"),
            },
        };
    }
}

impl From<CvChannel> for Source {
    fn from(channel: CvChannel) -> Self {
        Self::Jack(channel)
    }
}

/// The most inputs a parameter can be offered: none, the four jacks, every
/// lane of every instance, and every cell.
const MAX_INPUTS: usize = 1 + CV_CHANNELS + MAX_INSTANCES * CV_CHANNELS + CELLS;

/// The inputs a parameter can take on `bus`, in the order the right encoder
/// turns them: none, `CV1` to `CV4`, the cells in use, those that give a
/// number only if it takes `numbers`, then the ports the instances offer,
/// slot by slot, and last the first free cell, to be made from here; and how
/// many.
fn inputs(bus: &Bus, numbers: bool) -> ([Option<Source>; MAX_INPUTS], usize) {
    let mut inputs = [None; MAX_INPUTS];
    let mut count = 1;
    let mut offer = |source| {
        if let Some(place) = inputs.get_mut(count) {
            *place = Some(source);
            count += 1;
        }
    };
    CvChannel::ALL
        .into_iter()
        .map(Source::Jack)
        .for_each(&mut offer);
    bus.cells_in_use(numbers)
        .map(Source::Global)
        .for_each(&mut offer);
    bus.sources().for_each(&mut offer);
    bus.free_cell()
        .map(Source::Global)
        .into_iter()
        .for_each(&mut offer);
    (inputs, count)
}

/// The effects, in the order the right encoder turns them.
const EFFECTS: [Effect; 3] = [Effect::Set, Effect::Add, Effect::Mul];

impl Effect {
    /// Its name on the page, and in a host's texts.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Set => "SET",
            Self::Add => "ADD",
            Self::Mul => "MULT",
        }
    }
}

/// The input a parameter takes and how its signal is shaped (journal/D-035):
/// its operations in order, within ±10 V, then the effect.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Assign {
    /// The input, `None` for the panel's value alone.
    pub input: Option<Source>,
    /// What the shaped signal does to the panel's value.
    pub effect: Effect,
    /// What the signal goes through first.
    pub ops: Ops,
}

impl Assign {
    /// No input: the signal as it comes, to set the parameter.
    pub const NONE: Self = Self {
        input: None,
        effect: Effect::Set,
        ops: Ops::NONE,
    };

    /// `millivolts` as the parameter receives it: through the operations,
    /// within ±10 V.
    #[must_use]
    pub fn shape(&self, millivolts: MilliVolts) -> MilliVolts {
        self.ops
            .level(millivolts)
            .clamp(-ASSIGN_RANGE_MV, ASSIGN_RANGE_MV)
    }

    /// What its input reads now, unshaped, `None` without an input.
    #[must_use]
    pub fn raw(&self, input: &InputSnapshot) -> Option<MilliVolts> {
        self.input.map(|source| source.read(&input.cv, &input.bus))
    }

    /// The number the cell it reads gives on `bus`, through the operations,
    /// `None` when it reads anything else.
    #[must_use]
    pub fn number(&self, bus: &Bus) -> Option<i32> {
        let Some(Source::Global(cell)) = self.input else {
            return None;
        };
        Some(self.ops.number(bus.cell(cell).number()?))
    }

    /// `raw`, what its input reads, shaped, and the effect; `None` without
    /// an input.
    #[must_use]
    pub fn reading(&self, raw: MilliVolts) -> Option<(MilliVolts, Effect)> {
        self.input.map(|_| (self.shape(raw), self.effect))
    }

    /// `self` reading `input` instead, everything set by hand kept, the
    /// effect too. An input taken away with no operation to keep takes its
    /// effect with it, [`Self::NONE`], and so takes no room in the pool.
    #[must_use]
    pub fn plugged(self, input: Option<Source>) -> Self {
        let plugged = Self { input, ..self };
        let unused = Self {
            effect: Self::NONE.effect,
            ..plugged
        };
        if unused == Self::NONE {
            Self::NONE
        } else {
            plugged
        }
    }

    /// `input` as it comes when it is picked: it sets the parameter, through
    /// no operation.
    #[must_use]
    pub const fn starting(input: Option<Source>) -> Self {
        Self {
            input,
            ..Self::NONE
        }
    }

    /// How the main screen names it, as an operation on the panel's value:
    /// `=CV2`, `+CV2` or `*CV2`; a port by its slot and `port_name`, its
    /// name, whole when it sets, in the room of the value it replaces
    /// (`=1:NOTE`), in two characters beside the value otherwise (`+1:NO`;
    /// journal/D-048); a cell by its own name alone (`+G1`).
    pub fn write(&self, out: &mut TextBuf<8>, port_name: Option<&str>) {
        let Some(source) = self.input else {
            return;
        };
        let symbol = match self.effect {
            Effect::Set => '=',
            Effect::Add => '+',
            Effect::Mul => '*',
        };
        let _ = write!(out, "{symbol}");
        if let Source::Global(cell) = source {
            let _ = write!(out, "{cell}");
            return;
        }
        let brief = port_name.filter(|_| !self.sets()).map(brief_name);
        let name = brief.as_ref().map(TextBuf::as_str).or(port_name);
        source.write_name(out, name);
    }

    /// `self` if the page could have set it: every operation's value within
    /// the range the right encoder stops at on one sort of input or the other
    /// (an operation is kept when its input goes from a number to volts; what
    /// comes out is bounded anyway), no blank line between two of them. A value set from afar (journal/D-045) behaves as one turned by
    /// hand, as [`ParamSpec::check`](crate::apps::param::ParamSpec::check)
    /// has it for a parameter; it need not fall on a detent.
    ///
    /// # Errors
    ///
    /// [`Refused::OutOfRange`] for a value outside its range.
    pub fn check(mut self) -> Result<Self, Refused> {
        self.ops.close_up();
        if self.ops.in_range() {
            Ok(self)
        } else {
            Err(Refused::OutOfRange)
        }
    }

    /// Whether the parameter follows its input, the panel's value unused:
    /// an input under [`Effect::Set`].
    #[must_use]
    pub const fn sets(&self) -> bool {
        self.input.is_some() && matches!(self.effect, Effect::Set)
    }

    /// Turns `line` by `turn`, each stopping at its ends, an operation's value
    /// accelerated by its number of values (journal/D-059); the input, through
    /// those `bus` offers a parameter that takes `numbers` or not, the effect
    /// and the kind of an operation step a name a detent.
    fn turn(&mut self, line: AssignLine, turn: Turn, bus: &Bus, numbers: bool) {
        let units = numbers && self.number(bus).is_some();
        match line {
            AssignLine::Input => {
                let (inputs, count) = inputs(bus, numbers);
                let next = step_through(&inputs[..count], self.input, turn.detents());
                *self = self.plugged(next);
            }
            AssignLine::Mode => {
                self.effect = step_through(&EFFECTS, self.effect, turn.detents());
            }
            AssignLine::Op(at) => self.ops.turn_kind(at.into(), turn.detents(), units),
            AssignLine::Value(at) => self.ops.turn_value(at.into(), turn, units),
        }
    }
}

/// The value `turns` places from `current` in `values`, stopping at both
/// ends.
fn step_through<T: Copy + PartialEq>(values: &[T], current: T, turns: i32) -> T {
    let last = i32::try_from(values.len()).unwrap_or(1) - 1;
    let index = values
        .iter()
        .position(|&value| value == current)
        .unwrap_or(0);
    let next = (i32::try_from(index).unwrap_or(0) + turns).clamp(0, last);
    values[usize::try_from(next).unwrap_or(0)]
}

/// Where the cursor is on the page of an assignment: the input, what it does,
/// then a line an operation (journal/D-035).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssignLine {
    /// Which input.
    Input,
    /// What the signal does to the panel's value.
    Mode,
    /// What the operation of this line does, from 0.
    Op(u8),
    /// The value of the operation of this line.
    Value(u8),
}

impl AssignLine {
    /// The lines above the operations.
    const HEAD: usize = 2;

    /// The line at `row`, from the top.
    fn at(row: usize) -> Self {
        match row.checked_sub(Self::HEAD) {
            Some(op) => Self::Op(u8::try_from(op).unwrap_or(0)),
            None if row == 0 => Self::Input,
            None => Self::Mode,
        }
    }

    /// Its row, from the top.
    fn row(self) -> usize {
        match self {
            Self::Input => 0,
            Self::Mode => 1,
            Self::Op(op) | Self::Value(op) => Self::HEAD + usize::from(op),
        }
    }
}

/// Writes `millivolts` as signed volts with `decimals` (1 or 2) digits after
/// the point, truncated: `+1.23`, `-0.5`.
pub(crate) fn write_volts<const N: usize>(
    out: &mut TextBuf<N>,
    millivolts: MilliVolts,
    decimals: u32,
) {
    let sign = if millivolts < 0 { '-' } else { '+' };
    let magnitude = millivolts.unsigned_abs();
    let _ = if decimals >= 2 {
        write!(
            out,
            "{sign}{}.{:02}",
            magnitude / 1_000,
            magnitude % 1_000 / 10
        )
    } else {
        write!(
            out,
            "{sign}{}.{}",
            magnitude / 1_000,
            magnitude % 1_000 / 100
        )
    };
}
