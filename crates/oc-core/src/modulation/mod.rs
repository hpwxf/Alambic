//! Modulating a parameter by a CV input (journal/D-035, D-036): which
//! input, how its signal is shaped (`clamp(cv × scale + shift, min, max)`),
//! what it does to the panel's value (`SET`, `ADD`, `MUL`), and the range
//! seen lately that `CENTER` fits it to. The submenu that edits it is
//! [`editor`]; the state an applet keeps of its inputs, [`slots`].
//!
//! The input is a [`Source`]: a CV jack, a port of an instance that
//! carries a level (journal/D-048), or a cell of the module
//! (journal/D-new-shared-sources), read off the [`Bus`] its applet is
//! given with each tick, without the converters. Each is shaped and
//! applied by its effect; a port picked on an input left as it was takes
//! [`Effect::Set`], so that the parameter takes the value it carries
//! ([`Assign::plugged`]). A cell that gives a whole number is not shaped: it
//! is scaled, then applied in the parameter's own unit ([`NumberRate`]).
//!
//! What a parameter means stays with its applet: the signal that sweeps it
//! end to end when it follows its input (the `sweep` this module takes), how
//! an effect applies to its value (see [`multiplied`] for `MUL`), and how it
//! shows.

pub mod editor;
pub mod pool;
pub mod slots;

use core::fmt::Write as _;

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

/// Bound of `SHIFT`, `MIN` and `MAX` either side of 0 V.
const ASSIGN_RANGE_MV: MilliVolts = 10_000;

/// Bound of `SCALE` either side of 0 %.
const SCALE_RANGE_PERCENT: i32 = 200;

/// `SCALE` per detent.
const SCALE_STEP_PERCENT: i32 = 5;

/// `SHIFT` per detent.
const SHIFT_STEP_MV: MilliVolts = 50;

/// `MIN` and `MAX` per detent.
const BOUND_STEP_MV: MilliVolts = 100;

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

/// The least span of readings `CENTER` works from.
pub const CENTER_MIN_SPAN_MV: MilliVolts = 100;

/// `numerator / denominator` rounded to the nearest multiple of `step`.
fn rounded(numerator: i64, denominator: i64, step: i64) -> i64 {
    let unit = denominator * step;
    let half = unit / 2 * numerator.signum();
    (numerator + half) / unit * step
}

/// The range of the shaped signal that sweeps a parameter over all its
/// values under `effect`: `sweep` itself when the parameter follows it (from
/// the signal that gives its least value to the one that gives its most);
/// the same width centred on 0 V, so around the panel's value, when it is
/// added; 0 to 10 V (x0 to x2, x1 in the middle) when it multiplies.
#[must_use]
pub const fn usable_range(
    sweep: (MilliVolts, MilliVolts),
    effect: Effect,
) -> (MilliVolts, MilliVolts) {
    match effect {
        Effect::Set => sweep,
        Effect::Add => {
            let half = (sweep.1 - sweep.0) / 2;
            (-half, half)
        }
        Effect::Mul => (0, 2 * UNIT_MV),
    }
}

/// Radius of the mark of a setting that can take an input and has none.
const INPUT_MARK_RADIUS: i32 = 2;

/// The most letters of a port's name the main screen writes after `=` and
/// its slot (`=1:NOTE`, journal/D-048): eight characters in all, in the
/// room a setting's value leaves, which an input that sets does not show.
pub const SCREEN_PORT_LETTERS: usize = 5;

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
                .map(|port| port.name),
            Self::Global(cell) => Some(bus.cell(cell).kind.offer()),
        }
    }

    /// Writes its name: `CV1`; the slot from 1 and the first `letters`
    /// of `port_name`, the name of the port it reads (`1:NOTE`, `1:NOT`),
    /// `1:--` without one, a port that is no more; or the cell and what it
    /// does, if `port_name` says it (`G1:LFO`, `G1`).
    pub fn write_name<const N: usize>(
        self,
        out: &mut TextBuf<N>,
        port_name: Option<&str>,
        letters: usize,
    ) {
        let _ = match self {
            Self::Jack(channel) => write!(out, "CV{}", channel.index() + 1),
            Self::Lane { slot, .. } => {
                let name = port_name.unwrap_or("--");
                let name = name.get(..letters).unwrap_or(name);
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

/// The input a parameter takes and how its signal is shaped (journal/D-035):
/// `clamp(cv × scale + shift, min, max)`, then the effect.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Assign {
    /// The input, `None` for the panel's value alone.
    pub input: Option<Source>,
    /// What the shaped signal does to the panel's value.
    pub effect: Effect,
    /// The input's gain, in percent; negative inverts it.
    pub scale_percent: i32,
    /// Added after the gain.
    pub shift_mv: MilliVolts,
    /// The shaped signal's lower bound.
    pub min_mv: MilliVolts,
    /// The shaped signal's upper bound, never below `min_mv`.
    pub max_mv: MilliVolts,
}

impl Assign {
    /// No input: the signal at unity, unshifted, unbounded, added.
    pub const NONE: Self = Self {
        input: None,
        effect: Effect::Add,
        scale_percent: 100,
        shift_mv: 0,
        min_mv: -ASSIGN_RANGE_MV,
        max_mv: ASSIGN_RANGE_MV,
    };

    /// `millivolts` as the parameter receives it: scaled, shifted, bounded.
    #[must_use]
    pub fn shape(&self, millivolts: MilliVolts) -> MilliVolts {
        let shaped =
            i64::from(millivolts) * i64::from(self.scale_percent) / 100 + i64::from(self.shift_mv);
        let bounded = shaped.clamp(i64::from(self.min_mv), i64::from(self.max_mv));
        MilliVolts::try_from(bounded).unwrap_or(0)
    }

    /// What its input reads now, unshaped, `None` without an input.
    #[must_use]
    pub fn raw(&self, input: &InputSnapshot) -> Option<MilliVolts> {
        self.input.map(|source| source.read(&input.cv, &input.bus))
    }

    /// The number the cell it reads gives on `bus`, scaled and rounded,
    /// `None` when it reads anything else.
    #[must_use]
    pub fn number(&self, bus: &Bus) -> Option<i32> {
        let Some(Source::Global(cell)) = self.input else {
            return None;
        };
        let scaled = bus.cell(cell).number()? * self.scale_percent;
        Some((scaled + scaled.signum() * 50) / 100)
    }

    /// `raw`, what its input reads, shaped, and the effect; `None` without
    /// an input.
    #[must_use]
    pub fn reading(&self, raw: MilliVolts) -> Option<(MilliVolts, Effect)> {
        self.input.map(|_| (self.shape(raw), self.effect))
    }

    /// `self` reading `input` instead, with the effect such an input starts
    /// with as long as nothing else was set (journal/D-048): a port sets
    /// the parameter to the value it carries, a jack, or none, adds to the
    /// panel's. An input shaped by hand keeps everything. One with only its
    /// effect picked against that default keeps it as long as no source of
    /// the other sort is walked through, whose own default it then is.
    #[must_use]
    pub fn plugged(self, input: Option<Source>) -> Self {
        if self == Self::starting(self.input) {
            Self::starting(input)
        } else {
            Self { input, ..self }
        }
    }

    /// [`Self::plugged`], where a cell on `bus` that gives a number sets the
    /// parameter, as a port does, if the parameter takes `numbers`.
    #[must_use]
    pub fn plugged_on(self, input: Option<Source>, bus: &Bus, numbers: bool) -> Self {
        self.plugged_where(input, |cell| numbers && bus.cell(cell).number().is_some())
    }

    /// [`Self::plugged`], where a cell that gives a number, as `counts` tells,
    /// sets the parameter: for a host, which has no bus.
    #[must_use]
    pub fn plugged_where(self, input: Option<Source>, counts: impl Fn(CellId) -> bool) -> Self {
        let counted = |assign: Self| {
            let number = matches!(assign.input, Some(Source::Global(cell)) if counts(cell));
            assign.counting(number)
        };
        if self == counted(Self::starting(self.input)) {
            counted(Self::starting(input))
        } else {
            Self { input, ..self }
        }
    }

    /// An assignment as it comes, with the effect its cell calls for: a
    /// number, if it `counts`, sets the parameter, a level adds to it.
    const fn counting(self, counts: bool) -> Self {
        match (self.input, counts) {
            (Some(Source::Global(_)), true) => Self {
                effect: Effect::Set,
                ..self
            },
            _ => self,
        }
    }

    /// The same once its cell has become one that gives a number, if it
    /// `counts`, or has stopped being one, when nothing else was set: the
    /// effect follows, as if the cell had been picked now.
    fn recounted(self, counts: bool) -> Self {
        let starting = Self::starting(self.input);
        if self == starting.counting(!counts) {
            starting.counting(counts)
        } else {
            self
        }
    }

    /// `input` as it comes when it is picked: neither scaled, shifted nor
    /// bounded, a port setting the parameter, a jack or a cell adding to it.
    #[must_use]
    pub const fn starting(input: Option<Source>) -> Self {
        Self {
            input,
            effect: match input {
                Some(Source::Lane { .. }) => Effect::Set,
                Some(Source::Jack(_) | Source::Global(_)) | None => Effect::Add,
            },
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
        source.write_name(out, name, SCREEN_PORT_LETTERS);
    }

    /// The value of `line` as the submenu shows it: the input (`CV1`; for a
    /// port, `1:--`, its name being the caller's to give through
    /// [`Source::write_name`]), the scale as a
    /// factor (`x0.50`), the shift and the bounds in volts, the effect; a
    /// host writes it the same way.
    #[must_use]
    pub fn field(&self, line: AssignLine) -> TextBuf<16> {
        let mut out = TextBuf::<16>::new();
        let _ = match line {
            AssignLine::Input => match self.input {
                Some(source) => {
                    source.write_name(&mut out, None, usize::MAX);
                    Ok(())
                }
                None => write!(out, "--"),
            },
            AssignLine::Scale => {
                let sign = if self.scale_percent < 0 { "-" } else { "" };
                let magnitude = self.scale_percent.unsigned_abs();
                write!(out, "x{sign}{}.{:02}", magnitude / 100, magnitude % 100)
            }
            AssignLine::Shift => {
                write_volts(&mut out, self.shift_mv, 2);
                write!(out, "V")
            }
            AssignLine::Min => {
                write_volts(&mut out, self.min_mv, 1);
                Ok(())
            }
            AssignLine::Max => {
                write_volts(&mut out, self.max_mv, 1);
                Ok(())
            }
            AssignLine::Center => write!(out, "{}", line.label()),
            AssignLine::Effect => write!(
                out,
                "{}",
                match self.effect {
                    Effect::Set => "SET",
                    Effect::Add => "ADD",
                    Effect::Mul => "MUL",
                }
            ),
        };
        out
    }

    /// Sets the scale and shift that carry `seen`, the lowest and highest
    /// reading, onto `target`, the range of the shaped signal the parameter can
    /// use: the middles meet, the spans too as far as the scale's range
    /// allows; both rounded to their steps. Leaves them as they are and
    /// returns `false` when the readings span less than [`CENTER_MIN_SPAN_MV`],
    /// a signal too still to measure.
    pub fn center(
        &mut self,
        seen: (MilliVolts, MilliVolts),
        target: (MilliVolts, MilliVolts),
    ) -> bool {
        let span = i64::from(seen.1) - i64::from(seen.0);
        if span < i64::from(CENTER_MIN_SPAN_MV) {
            return false;
        }
        let wanted = i64::from(target.1) - i64::from(target.0);
        let scale = rounded(wanted * 100, span, i64::from(SCALE_STEP_PERCENT)).clamp(
            i64::from(SCALE_STEP_PERCENT),
            i64::from(SCALE_RANGE_PERCENT),
        );
        // Twice the middles, to stay in whole millivolts.
        let seen_middle = i64::from(seen.0) + i64::from(seen.1);
        let target_middle = i64::from(target.0) + i64::from(target.1);
        let shift = rounded(
            target_middle * 100 - seen_middle * scale,
            200,
            i64::from(SHIFT_STEP_MV),
        )
        .clamp(-i64::from(ASSIGN_RANGE_MV), i64::from(ASSIGN_RANGE_MV));
        self.scale_percent = i32::try_from(scale).unwrap_or(100);
        self.shift_mv = MilliVolts::try_from(shift).unwrap_or(0);
        true
    }

    /// `self` if the submenu could have set it: the scale, the shift and the
    /// bounds within the ranges the right encoder stops at, the lower bound
    /// not above the upper. A value set from afar (journal/D-045) behaves as
    /// one turned by hand, as [`ParamSpec::check`](crate::apps::param::ParamSpec::check)
    /// has it for a parameter; it need not fall on a detent.
    ///
    /// # Errors
    ///
    /// [`Refused::OutOfRange`] for a value outside its range, or bounds the
    /// wrong way round.
    pub const fn check(self) -> Result<Self, Refused> {
        let in_range = self.scale_percent.abs() <= SCALE_RANGE_PERCENT
            && self.shift_mv.abs() <= ASSIGN_RANGE_MV
            && -ASSIGN_RANGE_MV <= self.min_mv
            && self.min_mv <= self.max_mv
            && self.max_mv <= ASSIGN_RANGE_MV;
        if in_range {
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

    /// Turns `line` by `turn`, each value stopping at its ends, the numbers
    /// accelerated by their number of values (journal/D-059); the input,
    /// through those `bus` offers a parameter that takes `numbers` or not,
    /// and the effect step a name a detent.
    fn turn(&mut self, line: AssignLine, turn: Turn, bus: &Bus, numbers: bool) {
        let turns = turn.detents();
        match line {
            AssignLine::Input => {
                let (inputs, count) = inputs(bus, numbers);
                let next = step_through(&inputs[..count], self.input, turns);
                *self = self.plugged_on(next, bus, numbers);
            }
            AssignLine::Effect => self.effect = step_through(&EFFECTS, self.effect, turns),
            AssignLine::Center => {}
            AssignLine::Scale => {
                self.scale_percent = (self.scale_percent
                    + turn.over(values_within(SCALE_RANGE_PERCENT, SCALE_STEP_PERCENT))
                        * SCALE_STEP_PERCENT)
                    .clamp(-SCALE_RANGE_PERCENT, SCALE_RANGE_PERCENT);
            }
            AssignLine::Shift => {
                self.shift_mv = (self.shift_mv
                    + turn.over(values_within(ASSIGN_RANGE_MV, SHIFT_STEP_MV)) * SHIFT_STEP_MV)
                    .clamp(-ASSIGN_RANGE_MV, ASSIGN_RANGE_MV);
            }
            AssignLine::Min => {
                self.min_mv = (self.min_mv
                    + turn.over(values_within(ASSIGN_RANGE_MV, BOUND_STEP_MV)) * BOUND_STEP_MV)
                    .clamp(-ASSIGN_RANGE_MV, self.max_mv);
            }
            AssignLine::Max => {
                self.max_mv = (self.max_mv
                    + turn.over(values_within(ASSIGN_RANGE_MV, BOUND_STEP_MV)) * BOUND_STEP_MV)
                    .clamp(self.min_mv, ASSIGN_RANGE_MV);
            }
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

/// The fields of the input submenu, in the order the left encoder picks
/// them: the input, its scale and shift on the first line, read as a
/// formula, the bounds on the second, the effect and `CENTER` on the third.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssignLine {
    /// Which input.
    Input,
    /// The gain.
    Scale,
    /// The offset.
    Shift,
    /// The lower bound.
    Min,
    /// The upper bound.
    Max,
    /// What the signal does to the panel's value.
    Effect,
    /// An action, not a value: the right encoder's click sets the scale and
    /// shift that carry the readings seen onto the parameter's usable range.
    Center,
}

impl AssignLine {
    /// Every line, top to bottom.
    pub const ALL: [Self; 7] = [
        Self::Input,
        Self::Scale,
        Self::Shift,
        Self::Min,
        Self::Max,
        Self::Effect,
        Self::Center,
    ];

    /// The lines an input has, top to bottom: a number is only scaled and
    /// applied.
    const fn of(number: bool) -> &'static [Self] {
        if number {
            &[Self::Input, Self::Scale, Self::Effect]
        } else {
            &Self::ALL
        }
    }

    const fn label(self) -> &'static str {
        match self {
            Self::Input => "INPUT",
            Self::Scale => "SCALE",
            Self::Shift => "SHIFT",
            Self::Min => "MIN",
            Self::Max => "MAX",
            Self::Effect => "EFFECT",
            Self::Center => "CENTER",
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
