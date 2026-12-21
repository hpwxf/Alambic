//! The module's cells, `G1` to `G12` (journal/D-074): a number,
//! a level or a function set once, which any assignment or input port reads.
//!
//! A cell is its [`CellSettings`], what it does, and what it gives now, a
//! [`CellReading`] on the bus the applets read. The settings of every kind are
//! kept side by side: turning a cell from one kind to another and back loses
//! nothing. [`CellLine`] names each of them, for the page that turns them.
//!
//! The host computes the cells once a tick, after the clock and before the
//! applets, `G1` first: a cell reads those before it as of this tick, itself,
//! those after it and the applets' ports as of the last one.

use core::fmt::{self, Write as _};
use core::ops::Deref;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use super::clock::{PulseReader, Ratio, SharedClock};
use crate::acceleration::Turn;
use crate::apps::param::{ParamSpec, Unit};
use crate::apps::{INTERNAL_TRIGGER_MV, InputKind, InputSnapshot, InputSource, delayed};
use crate::audio::wave::{ONE, Waveform};
use crate::fmt::TextBuf;
use crate::modulation::ops::MOST_NUMBER;
use crate::patch::record::{self, Record};
use crate::patch::{Malformed, Overflow, Reader, Writer};
use crate::platform::MilliVolts;
use crate::walk::Walk;

/// How many cells the module has. A patch lists those it sets by their
/// number, so that one of fewer reads with the others free, and one of more
/// has those past the last passed over (journal/D-074).
pub const CELLS: usize = 12;

/// The top of an envelope and of a unipolar LFO, half the span of a bipolar
/// one: what `MULT` takes for one.
pub const TOP_MV: MilliVolts = 5_000;

/// A cycle of an LFO, in what a rate in millihertz times microseconds counts.
const CYCLE: u64 = 1_000_000_000;

/// One of the module's cells.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CellId(u8);

impl CellId {
    /// Every cell, in order.
    pub const ALL: [Self; CELLS] = {
        let mut all = [Self(0); CELLS];
        let mut index = 0;
        while index < CELLS {
            #[expect(clippy::cast_possible_truncation, reason = "a dozen cells")]
            {
                all[index] = Self(index as u8);
            }
            index += 1;
        }
        all
    };

    /// Cell `index`, from 0; `None` past the last.
    #[must_use]
    pub fn new(index: usize) -> Option<Self> {
        Self::ALL.get(index).copied()
    }

    /// Its index, from 0.
    #[must_use]
    pub const fn index(self) -> usize {
        self.0 as usize
    }

    /// Whether the module has it: one read off a patch or a message may be
    /// past the last.
    #[must_use]
    pub const fn is_known(self) -> bool {
        self.index() < CELLS
    }

    /// Its name on the screen.
    #[must_use]
    pub const fn name(self) -> &'static str {
        const NAMES: [&str; CELLS] = [
            "G1", "G2", "G3", "G4", "G5", "G6", "G7", "G8", "G9", "G10", "G11", "G12",
        ];
        if self.is_known() {
            NAMES[self.index()]
        } else {
            "G-"
        }
    }
}

impl fmt::Display for CellId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// What a cell does. A patch and the protocol hold the number given here,
/// which never changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum CellKind {
    /// Nothing: a free cell.
    #[default]
    Off = 0,
    /// A whole number, applied in the setting's own unit.
    Number = 1,
    /// A level.
    Volts = 2,
    /// A wave, at its own rate or the clock's.
    Lfo = 3,
    /// An envelope, started by a trigger or held by a gate.
    Env = 4,
    /// A level read elsewhere, held: taken on a trigger, or followed as long
    /// as a gate is high.
    Sample = 5,
    /// A level read elsewhere times another, or let through by a gate.
    Vca = 6,
}

impl CellKind {
    /// Every kind, in the order the encoder turns them: a number on one side
    /// of `OFF`, what gives a level on the other. A setting that reads a cell
    /// as it is made would otherwise be set to its number, 0, for the time of
    /// a detent, on the way to every other kind.
    pub const ALL: [Self; 7] = [
        Self::Number,
        Self::Off,
        Self::Volts,
        Self::Lfo,
        Self::Env,
        Self::Sample,
        Self::Vca,
    ];

    /// Its name on the screen.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Off => "OFF",
            Self::Number => "NUM",
            Self::Volts => "VOLT",
            Self::Lfo => "LFO",
            Self::Env => "ENV",
            Self::Sample => "S&H",
            Self::Vca => "VCA",
        }
    }

    /// How an input that reads a cell of this kind names it after its own
    /// name (`G1:NUM`): a free one is to be made.
    #[must_use]
    pub const fn offer(self) -> &'static str {
        match self {
            Self::Off => "NEW",
            kind => kind.name(),
        }
    }
}

/// The shape of an LFO, numbered as [`CellKind`] is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum LfoShape {
    /// A sine, from its middle up.
    #[default]
    Sine = 0,
    /// A triangle, from its bottom up.
    Triangle = 1,
    /// A ramp from the bottom to the top.
    Saw = 2,
    /// The top for half the cycle, then the bottom.
    Square = 3,
    /// A level drawn at each cycle and held.
    Random = 4,
}

impl LfoShape {
    /// Every shape, in the order the encoder turns them.
    pub const ALL: [Self; 5] = [
        Self::Sine,
        Self::Triangle,
        Self::Saw,
        Self::Square,
        Self::Random,
    ];

    /// Its name on the screen.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Sine => "SIN",
            Self::Triangle => "TRI",
            Self::Saw => "SAW",
            Self::Square => "SQR",
            Self::Random => "RND",
        }
    }

    /// Its value at `phase`, in `-ONE..=ONE`, `held` for the one drawn.
    fn at(self, phase: u32, held: i32) -> i32 {
        match self {
            Self::Sine => Waveform::Sine.at(phase),
            // The waveforms start at zero: a quarter and a half cycle back,
            // these start from the bottom, where a beat is.
            Self::Triangle => Waveform::Triangle.at(phase.wrapping_sub(1 << 30)),
            Self::Saw => Waveform::Saw.at(phase.wrapping_sub(1 << 31)),
            Self::Square => Waveform::Square.at(phase),
            Self::Random => held,
        }
    }
}

/// When `S&H` takes its level, numbered as [`CellKind`] is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum Taking {
    /// On each edge of its trigger.
    #[default]
    Sample = 0,
    /// As long as its gate is high.
    Track = 1,
}

impl Taking {
    /// Both, in the order the encoder turns them.
    pub const ALL: [Self; 2] = [Self::Sample, Self::Track];
}

/// What a cell does, the settings of every kind side by side.
///
/// A patch and the protocol hold its fields in the order they are declared
/// ([`crate::patch::record`]): a new one goes last.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CellSettings {
    /// Which kind it is now.
    pub kind: CellKind,
    /// `NUM`: the number.
    pub number: i16,
    /// `VOLT`: the level, in millivolts.
    pub volts_mv: i16,
    /// `LFO`: its shape.
    pub shape: LfoShape,
    /// `LFO`: whether its cycle is a ratio of the clock's beat rather than
    /// its own rate.
    pub synced: bool,
    /// `LFO`: its own rate, in millihertz.
    pub rate_mhz: u32,
    /// `LFO`: its cycles a beat when synced.
    pub ratio: Ratio,
    /// `LFO`: what starts its cycle again, on its own rate.
    pub reset: InputSource,
    /// `LFO`: whether it goes either side of 0 V rather than up from it.
    pub bipolar: bool,
    /// `ENV`: whether a gate holds it rather than a trigger starting it.
    pub gated: bool,
    /// `ENV`, `S&H`: the trigger or the gate. `VCA`: what opens it.
    pub input: InputSource,
    /// `ENV`: its rise, in milliseconds.
    pub attack_ms: u16,
    /// `ENV`, from a trigger: how long it stays at the top, in milliseconds.
    pub hold_ms: u16,
    /// `ENV`: its fall from the top, in milliseconds.
    pub decay_ms: u16,
    /// `ENV`, from a gate: where it stays while the gate is high, in percent.
    pub sustain: u8,
    /// `ENV`, from a gate: its fall once the gate is low, in milliseconds.
    pub release_ms: u16,
    /// `S&H`, `VCA`: the level it holds or lets through, read as a CV input
    /// reads it.
    pub signal: InputSource,
    /// `S&H`: when it takes its level.
    pub taking: Taking,
}

impl Record for CellSettings {
    fn write_fields(&self, fields: &mut Writer<'_>) -> Result<(), Overflow> {
        fields.put(&(self.kind as u8))?;
        fields.put(&self.number)?;
        fields.put(&self.volts_mv)?;
        fields.put(&(self.shape as u8))?;
        fields.put(&self.synced)?;
        fields.put(&self.rate_mhz)?;
        fields.put(&self.ratio)?;
        fields.put(&self.reset)?;
        fields.put(&self.bipolar)?;
        fields.put(&self.gated)?;
        fields.put(&self.input)?;
        fields.put(&self.attack_ms)?;
        fields.put(&self.hold_ms)?;
        fields.put(&self.decay_ms)?;
        fields.put(&self.sustain)?;
        fields.put(&self.release_ms)?;
        fields.put(&self.signal)?;
        fields.put(&(self.taking as u8))
    }

    fn read_fields(fields: &mut Reader<'_>) -> Result<Self, Malformed> {
        let default = Self::DEFAULT;
        Ok(Self {
            kind: fields.take_one_of(&CellKind::ALL, |kind| kind as u8, default.kind)?,
            number: fields.take_or(default.number)?,
            volts_mv: fields.take_or(default.volts_mv)?,
            shape: fields.take_one_of(&LfoShape::ALL, |shape| shape as u8, default.shape)?,
            synced: fields.take_or(default.synced)?,
            rate_mhz: fields.take_or(default.rate_mhz)?,
            ratio: fields.take_or(default.ratio)?,
            reset: fields.take_or(default.reset)?,
            bipolar: fields.take_or(default.bipolar)?,
            gated: fields.take_or(default.gated)?,
            input: fields.take_or(default.input)?,
            attack_ms: fields.take_or(default.attack_ms)?,
            hold_ms: fields.take_or(default.hold_ms)?,
            decay_ms: fields.take_or(default.decay_ms)?,
            sustain: fields.take_or(default.sustain)?,
            release_ms: fields.take_or(default.release_ms)?,
            signal: fields.take_or(default.signal)?,
            taking: fields.take_one_of(&Taking::ALL, |taking| taking as u8, default.taking)?,
        })
    }
}

impl Serialize for CellSettings {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        record::serialize(self, serializer)
    }
}

impl<'de> Deserialize<'de> for CellSettings {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        record::deserialize(deserializer)
    }
}

impl CellSettings {
    /// A free cell; made one kind or another, it starts from these.
    pub const DEFAULT: Self = Self {
        kind: CellKind::Off,
        number: 0,
        volts_mv: 0,
        shape: LfoShape::Sine,
        synced: false,
        rate_mhz: 1_000,
        ratio: Ratio::ONE,
        reset: InputSource::Off,
        bipolar: false,
        gated: false,
        input: InputSource::Jack(0),
        attack_ms: 0,
        hold_ms: 50,
        decay_ms: 200,
        sustain: 100,
        release_ms: 200,
        signal: InputSource::Jack(0),
        taking: Taking::Sample,
    };

    /// The settings its kind has now, its kind first, top to bottom; one that
    /// reads the clock is followed by the ratio it reads it at.
    #[must_use]
    pub const fn lines(&self) -> CellLines {
        use CellLine as Line;
        let lines: &[Line] = match self.kind {
            CellKind::Off => &[Line::Kind],
            CellKind::Number => &[Line::Kind, Line::Number],
            CellKind::Volts => &[Line::Kind, Line::Volts],
            // The clock it follows has its own reset.
            CellKind::Lfo if self.synced => {
                &[Line::Kind, Line::Shape, Line::Span, Line::Sync, Line::Rate]
            }
            CellKind::Lfo => &[
                Line::Kind,
                Line::Shape,
                Line::Span,
                Line::Sync,
                Line::Rate,
                Line::Reset,
            ],
            CellKind::Env if self.gated => &[
                Line::Kind,
                Line::Mode,
                Line::In,
                Line::Attack,
                Line::Decay,
                Line::Sustain,
                Line::Release,
            ],
            CellKind::Env => &[
                Line::Kind,
                Line::Mode,
                Line::In,
                Line::Attack,
                Line::Hold,
                Line::Decay,
            ],
            CellKind::Sample => &[Line::Kind, Line::Mode, Line::Source, Line::In],
            CellKind::Vca => &[Line::Kind, Line::Source, Line::In],
        };
        let mut shown = CellLines {
            list: [Line::Kind; MAX_LINES],
            count: 0,
        };
        let mut at = 0;
        while at < lines.len() {
            shown.push(lines[at]);
            if let Some(InputSource::Clock(_)) = self.source(lines[at]) {
                shown.push(Line::Ratio);
            }
            at += 1;
        }
        shown
    }

    /// What it gives whatever happens, for a kind that only holds a value.
    const fn fixed(&self) -> Option<i32> {
        match self.kind {
            CellKind::Off => Some(0),
            CellKind::Number => Some(self.number as i32),
            CellKind::Volts => Some(self.volts_mv as i32),
            CellKind::Lfo | CellKind::Env | CellKind::Sample | CellKind::Vca => None,
        }
    }

    /// Its trigger: an LFO's reset, the input of the others.
    const fn trigger(&self) -> InputSource {
        match self.kind {
            CellKind::Lfo => self.reset,
            _ => self.input,
        }
    }

    /// The setting that says the most of it, which the list of the sources
    /// shows and turns; `None` for a free cell.
    #[must_use]
    pub const fn main_line(&self) -> Option<CellLine> {
        match self.kind {
            CellKind::Off => None,
            CellKind::Number => Some(CellLine::Number),
            CellKind::Volts => Some(CellLine::Volts),
            CellKind::Lfo => Some(CellLine::Rate),
            CellKind::Env if self.gated => Some(CellLine::Release),
            CellKind::Env => Some(CellLine::Hold),
            CellKind::Sample | CellKind::Vca => Some(CellLine::Source),
        }
    }

    /// What `line` reads, for one that reads a source.
    #[must_use]
    pub const fn source(&self, line: CellLine) -> Option<InputSource> {
        match line {
            CellLine::In => Some(self.input),
            CellLine::Reset => Some(self.reset),
            CellLine::Source => Some(self.signal),
            _ => None,
        }
    }

    /// Plugs `line` into `source`, for one that reads a source.
    pub const fn plug(&mut self, line: CellLine, source: InputSource) {
        match line {
            CellLine::In => self.input = source,
            CellLine::Reset => self.reset = source,
            CellLine::Source => self.signal = source,
            _ => {}
        }
    }

    /// Whether every value is one its line turns through: a patch or a probe
    /// may hold another firmware's.
    #[must_use]
    pub fn in_range(&self) -> bool {
        let within = |value: i32, (least, most): (i32, i32)| (least..=most).contains(&value);
        within(i32::from(self.number), NUMBER_BOUNDS)
            && within(i32::from(self.volts_mv), VOLTS_BOUNDS)
            && within(i32::from(self.sustain), SUSTAIN_BOUNDS)
            && within(
                i32::try_from(self.rate_mhz).unwrap_or(i32::MAX),
                RATE_BOUNDS,
            )
            && [self.attack_ms, self.hold_ms, self.decay_ms, self.release_ms]
                .into_iter()
                .all(|time| within(i32::from(time), TIME_BOUNDS))
            && self.ratio.is_known()
    }

    /// The value of `line` as a number: its place among the names of one
    /// that picks a name, 0 for one that reads a source.
    fn value(&self, line: CellLine) -> i32 {
        match line {
            CellLine::Kind => place_of(&CellKind::ALL, self.kind),
            CellLine::Number => i32::from(self.number),
            CellLine::Volts => i32::from(self.volts_mv),
            CellLine::Shape => place_of(&LfoShape::ALL, self.shape),
            CellLine::Sync => i32::from(self.synced),
            CellLine::Rate => i32::try_from(self.rate_mhz).unwrap_or(i32::MAX),
            CellLine::Span => i32::from(self.bipolar),
            CellLine::Mode if self.kind == CellKind::Sample => {
                i32::from(self.taking == Taking::Track)
            }
            CellLine::Mode => i32::from(self.gated),
            CellLine::Attack => i32::from(self.attack_ms),
            CellLine::Hold => i32::from(self.hold_ms),
            CellLine::Decay => i32::from(self.decay_ms),
            CellLine::Sustain => i32::from(self.sustain),
            CellLine::Release => i32::from(self.release_ms),
            CellLine::Reset | CellLine::In | CellLine::Source | CellLine::Ratio => 0,
        }
    }

    /// Turns `line` by `turn`, stopping at its ends: the names one a detent,
    /// the numbers accelerated by how many values they have
    /// (journal/D-059). A line that reads a source stays: what it can read
    /// is the host's to say.
    pub fn turn(&mut self, line: CellLine, turn: Turn) {
        let value = self.value(line);
        let detents = turn.detents();
        match line {
            CellLine::Kind => self.kind = stepped(&CellKind::ALL, value, detents),
            CellLine::Shape => self.shape = stepped(&LfoShape::ALL, value, detents),
            CellLine::Sync => self.synced = detents > 0,
            CellLine::Span => self.bipolar = detents > 0,
            CellLine::Mode if self.kind == CellKind::Sample => {
                self.taking = if detents > 0 {
                    Taking::Track
                } else {
                    Taking::Sample
                };
            }
            CellLine::Mode => self.gated = detents > 0,
            CellLine::Rate if self.synced => self.ratio = self.ratio.stepped(detents),
            CellLine::Ratio => {
                let source = match self.kind {
                    CellKind::Lfo => &mut self.reset,
                    _ => &mut self.input,
                };
                if let InputSource::Clock(ratio) = source {
                    *ratio = ratio.stepped(detents);
                }
            }
            CellLine::Rate => {
                let turned = turned_by_tenths(value, RATE_BOUNDS, turn);
                self.rate_mhz = u32::try_from(turned).unwrap_or(self.rate_mhz);
            }
            CellLine::Number => {
                // As fast as it is large: a number of steps is a few tens, a
                // decay a few thousands of milliseconds.
                let pace = NUMBER_PACE.max(2 * value.unsigned_abs());
                let (least, most) = NUMBER_BOUNDS;
                let turned = value.saturating_add(turn.over(pace)).clamp(least, most);
                self.number = i16::try_from(turned).unwrap_or(self.number);
            }
            CellLine::Volts => {
                let turned = VOLTS.turned(value, turn);
                self.volts_mv = i16::try_from(turned).unwrap_or(self.volts_mv);
            }
            CellLine::Sustain => {
                let turned = SUSTAIN.turned(value, turn);
                self.sustain = u8::try_from(turned).unwrap_or(self.sustain);
            }
            CellLine::Attack | CellLine::Hold | CellLine::Decay | CellLine::Release => {
                let turned = turned_by_tenths(value, TIME_BOUNDS, turn);
                let time = match line {
                    CellLine::Attack => &mut self.attack_ms,
                    CellLine::Hold => &mut self.hold_ms,
                    CellLine::Decay => &mut self.decay_ms,
                    _ => &mut self.release_ms,
                };
                *time = u16::try_from(turned).unwrap_or(*time);
            }
            CellLine::Reset | CellLine::In | CellLine::Source => {}
        }
    }

    /// Writes the value of `line` as the screen shows it; nothing for one
    /// that reads a source, whose name is the host's to give.
    pub fn write(&self, line: CellLine, out: &mut TextBuf<16>) {
        let value = self.value(line);
        let _ = match line {
            CellLine::Kind => out.write_str(self.kind.name()),
            CellLine::Number => write!(out, "{value}"),
            CellLine::Volts => {
                crate::modulation::write_volts(out, value, 2);
                out.write_str("V")
            }
            CellLine::Shape => out.write_str(self.shape.name()),
            CellLine::Sync => out.write_str(if self.synced { "CLK" } else { "FREE" }),
            CellLine::Rate if self.synced => write!(out, "{}", self.ratio),
            CellLine::Rate => write_rate(out, self.rate_mhz),
            CellLine::Ratio => match self.trigger() {
                InputSource::Clock(ratio) => write!(out, "{ratio}"),
                _ => Ok(()),
            },
            CellLine::Span => out.write_str(if self.bipolar { "+-5V" } else { "0-5V" }),
            CellLine::Mode if self.kind == CellKind::Sample => out.write_str(match self.taking {
                Taking::Sample => "SAMPLE",
                Taking::Track => "TRACK",
            }),
            CellLine::Mode => out.write_str(if self.gated { "GATE" } else { "TRIG" }),
            CellLine::Sustain => write!(out, "{value}%"),
            CellLine::Attack | CellLine::Hold | CellLine::Decay | CellLine::Release => {
                if value < 1_000 {
                    write!(out, "{value}MS")
                } else {
                    write!(out, "{}.{}S", value / 1_000, value % 1_000 / 100)
                }
            }
            CellLine::Reset | CellLine::In | CellLine::Source => Ok(()),
        };
    }
}

impl Default for CellSettings {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// The most settings a kind has, a clock's ratio included.
const MAX_LINES: usize = 8;

/// The settings a cell shows ([`CellSettings::lines`]).
#[derive(Debug, Clone, Copy)]
pub struct CellLines {
    list: [CellLine; MAX_LINES],
    count: usize,
}

impl CellLines {
    const fn push(&mut self, line: CellLine) {
        if self.count < MAX_LINES {
            self.list[self.count] = line;
            self.count += 1;
        }
    }
}

impl Deref for CellLines {
    type Target = [CellLine];

    fn deref(&self) -> &[CellLine] {
        &self.list[..self.count]
    }
}

/// One setting of a cell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CellLine {
    /// What the cell does.
    Kind,
    /// `NUM`'s number.
    Number,
    /// `VOLT`'s level.
    Volts,
    /// `LFO`'s shape.
    Shape,
    /// `LFO`: its own rate, or the clock's beat.
    Sync,
    /// `LFO`'s rate, or its cycles a beat.
    Rate,
    /// `LFO`: what starts its cycle again.
    Reset,
    /// `LFO`: up from 0 V, or either side of it.
    Span,
    /// `ENV`: from a trigger, or held by a gate. `S&H`: taken on a trigger, or
    /// followed as long as a gate is high.
    Mode,
    /// The level `S&H` holds, or `VCA` lets through.
    Source,
    /// The trigger or the gate of `ENV` and `S&H`, what opens `VCA`.
    In,
    /// How fast the trigger above reads the clock.
    Ratio,
    /// `ENV`'s rise.
    Attack,
    /// `ENV`'s stay at the top.
    Hold,
    /// `ENV`'s fall from the top.
    Decay,
    /// `ENV`'s level while its gate is high.
    Sustain,
    /// `ENV`'s fall once its gate is low.
    Release,
}

impl CellLine {
    /// Its name on the page.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Kind => "KIND",
            Self::Number => "VALUE",
            Self::Volts => "LEVEL",
            Self::Shape => "SHAPE",
            Self::Sync => "SYNC",
            Self::Rate => "RATE",
            Self::Reset => "RESET",
            Self::Span => "SPAN",
            Self::Mode => "MODE",
            Self::Source => "SOURCE",
            Self::In => "IN",
            Self::Ratio => "RATIO",
            Self::Attack => "ATTACK",
            Self::Hold => "HOLD",
            Self::Decay => "DECAY",
            Self::Sustain => "SUSTAIN",
            Self::Release => "RELEASE",
        }
    }

    /// What one that reads a source reads: a level as a CV input does, or a
    /// trigger.
    pub(crate) const fn reads(self) -> InputKind {
        match self {
            Self::Source => InputKind::Cv,
            _ => InputKind::Trigger,
        }
    }
}

/// The numbers `NUM` takes.
const NUMBER_BOUNDS: (i32, i32) = (-MOST_NUMBER, MOST_NUMBER);

/// The levels `VOLT` takes, in millivolts.
const VOLTS_BOUNDS: (i32, i32) = (-10_000, 10_000);

/// The levels `SUSTAIN` takes, in percent.
const SUSTAIN_BOUNDS: (i32, i32) = (0, 100);

/// The rates an LFO goes at, in millihertz: a cycle in 100 seconds, up to one
/// in ten ticks of the module.
const RATE_BOUNDS: (i32, i32) = (10, 100_000);

/// The times of an envelope, in milliseconds: up to `CONTOUR`'s longest.
const TIME_BOUNDS: (i32, i32) = (0, 10_000);

/// How many values a number near zero turns like it had, for the gain of an
/// encoder turned fast ([`Turn::over`]).
const NUMBER_PACE: u32 = 64;

/// How the right encoder turns `VOLT`'s level.
const VOLTS: ParamSpec = ParamSpec::number("LEVEL", VOLTS_BOUNDS, 50, 3, Unit::Volts);

/// How the right encoder turns `SUSTAIN`.
const SUSTAIN: ParamSpec = ParamSpec::number("SUSTAIN", SUSTAIN_BOUNDS, 1, 0, Unit::Percent);

/// Where `value` is in `values`.
fn place_of<T: Copy + PartialEq>(values: &[T], value: T) -> i32 {
    let place = values.iter().position(|known| *known == value);
    i32::try_from(place.unwrap_or(0)).unwrap_or(0)
}

/// The value `detents` from the one at `place` in `values`, stopping at the
/// ends.
fn stepped<T: Copy>(values: &[T], place: i32, detents: i32) -> T {
    let place = usize::try_from(place).unwrap_or(0);
    values[Walk::stopping(values.len()).moved(place, detents)]
}

/// The steps from one power of ten to the next: 10, 11, 12 up to 99.
const STEPS_A_DECADE: u32 = 90;

/// The `step`th value of a scale with two significant digits: 0 to 9 by one,
/// 10 to 99 by one, 100 to 990 by ten, 1000 to 9900 by a hundred. From 10 up,
/// a time or a rate turned along it moves by a tenth of itself at most for a
/// step, and it always lands on a round value.
const fn value_at(step: u32) -> u32 {
    if step < 10 {
        return step;
    }
    let mut value = 10 + (step - 10) % STEPS_A_DECADE;
    let mut decades = (step - 10) / STEPS_A_DECADE;
    while decades > 0 {
        value *= 10;
        decades -= 1;
    }
    value
}

/// The step of [`value_at`] at `value` or just under.
const fn step_of(value: u32) -> u32 {
    let mut digits = value;
    let mut steps = 0;
    while digits >= 100 {
        digits /= 10;
        steps += STEPS_A_DECADE;
    }
    steps + digits
}

/// `value` turned by `turn` along [`value_at`], within `bounds`.
fn turned_by_tenths(value: i32, bounds: (i32, i32), turn: Turn) -> i32 {
    let [least, most, at] = [bounds.0, bounds.1, value].map(|value| step_of(value.unsigned_abs()));
    let turned = at.saturating_add_signed(turn.over(most - least + 1));
    i32::try_from(value_at(turned.clamp(least, most))).unwrap_or(value)
}

/// Writes a rate in hertz, its two digits and what places them: `0.050HZ`,
/// `0.12HZ`, `1.2HZ`, `40HZ`.
fn write_rate(out: &mut TextBuf<16>, millihertz: u32) -> fmt::Result {
    let (whole, part) = (millihertz / 1_000, millihertz % 1_000);
    match millihertz {
        0..100 => write!(out, "0.{part:03}HZ"),
        100..1_000 => write!(out, "0.{:02}HZ", part / 10),
        1_000..10_000 => write!(out, "{whole}.{}HZ", part / 100),
        _ => write!(out, "{whole}HZ"),
    }
}

/// What a cell gives now, on the bus the applets read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CellReading {
    /// What it does.
    pub kind: CellKind,
    /// Its number, or its level in millivolts.
    value: i32,
    /// Whether its envelope has just started again, still high.
    again: bool,
}

impl CellReading {
    /// A free cell's.
    pub const FREE: Self = Self {
        kind: CellKind::Off,
        value: 0,
        again: false,
    };

    /// Its number, if it gives one.
    #[must_use]
    pub const fn number(self) -> Option<i32> {
        match self.kind {
            CellKind::Number => Some(self.value),
            _ => None,
        }
    }

    /// Its level, 0 V for a free cell or one that gives a number.
    #[must_use]
    pub const fn level(self) -> MilliVolts {
        match self.kind {
            CellKind::Off | CellKind::Number => 0,
            _ => self.value,
        }
    }

    /// Whether it is high, read as a trigger: from
    /// [`INTERNAL_TRIGGER_MV`], but on the tick its envelope starts again
    /// before it has fallen. Its level does not dip then, and whoever waits
    /// for an edge would hear nothing of the triggers that follow.
    pub(crate) const fn is_high(self) -> bool {
        self.level() >= INTERNAL_TRIGGER_MV && !self.again
    }

    /// Whether it gives a level: what a trigger or a CV input can read.
    #[must_use]
    pub const fn is_level(self) -> bool {
        !matches!(self.kind, CellKind::Off | CellKind::Number)
    }
}

/// Where an envelope is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    Idle,
    Attack,
    Hold,
    Decay,
    Sustain,
    Release,
}

/// What a cell's function is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Function {
    /// The pulses its trigger has given, when it reads the clock.
    pulses: PulseReader,
    /// Its trigger on the last tick.
    high: bool,
    /// Where an LFO is in its cycle.
    phase: u32,
    /// What `RND` drew for this cycle, in `-ONE..=ONE`.
    held: i32,
    /// Where an envelope is.
    stage: Stage,
    /// How long it has been there, in microseconds.
    stage_micros: u32,
    /// The level its attack or its release left from.
    from: MilliVolts,
    level: MilliVolts,
    /// Whether an envelope has just started again, still high.
    again: bool,
    /// Its trigger on its last ticks, as [`delayed`] keeps it, `None` before
    /// the first.
    past: Option<u64>,
}

impl Function {
    /// At rest. Its trigger counts as high, so that one already up when the
    /// cell is set is not taken for an edge.
    const IDLE: Self = Self {
        pulses: PulseReader::IDLE,
        high: true,
        phase: 0,
        held: 0,
        stage: Stage::Idle,
        stage_micros: 0,
        from: 0,
        level: 0,
        again: false,
        past: None,
    };

    /// The level of `LFO` after `elapsed`, `drawn` the value `RND` takes
    /// should a cycle begin.
    fn wave(
        &mut self,
        settings: &CellSettings,
        clock: &SharedClock,
        reset: bool,
        elapsed: u32,
        drawn: i32,
    ) -> MilliVolts {
        let before = self.phase;
        let begins = if settings.synced {
            self.phase = clock.phase(settings.ratio).unwrap_or(0);
            self.phase < before
        } else if reset {
            self.phase = 0;
            true
        } else {
            let travelled = u64::from(settings.rate_mhz) * u64::from(elapsed);
            let step = ((travelled % CYCLE) << 32) / CYCLE;
            let (phase, wrapped) = before.overflowing_add(u32::try_from(step).unwrap_or(0));
            self.phase = phase;
            wrapped || travelled >= CYCLE
        };
        if begins || self.held == 0 {
            self.held = drawn;
        }
        let value = settings.shape.at(self.phase, self.held);
        if settings.bipolar {
            value * TOP_MV / ONE
        } else {
            (value + ONE) * TOP_MV / (2 * ONE)
        }
    }

    /// How long the stage under way lasts, `None` for one that only its
    /// trigger ends.
    fn lasts(&self, settings: &CellSettings) -> Option<u32> {
        let micros = |millis: u16| u32::from(millis) * 1_000;
        Some(match self.stage {
            Stage::Idle => return None,
            Stage::Sustain if settings.gated => return None,
            Stage::Attack => micros(settings.attack_ms),
            // The top is reached for a tick at least, so that a trigger is
            // never lost in an envelope of no length.
            Stage::Hold => micros(settings.hold_ms).max(1),
            Stage::Decay => micros(settings.decay_ms),
            Stage::Sustain => 0,
            Stage::Release => micros(settings.release_ms),
        })
    }

    /// The stage after the one under way.
    const fn next(&self, gated: bool) -> Stage {
        match (self.stage, gated) {
            (Stage::Attack, false) => Stage::Hold,
            (Stage::Attack | Stage::Hold, _) => Stage::Decay,
            (Stage::Decay, true) => Stage::Sustain,
            (Stage::Sustain, _) => Stage::Release,
            (Stage::Idle | Stage::Decay | Stage::Release, _) => Stage::Idle,
        }
    }

    /// Goes to `stage` from where the level is.
    const fn enter(&mut self, stage: Stage) {
        self.stage = stage;
        self.stage_micros = 0;
        self.from = self.level;
    }

    /// The level of `ENV` after `elapsed`, its trigger `high` or not.
    fn envelope(
        &mut self,
        settings: &CellSettings,
        high: bool,
        rose: bool,
        elapsed: u32,
    ) -> MilliVolts {
        let held = matches!(self.stage, Stage::Attack | Stage::Decay | Stage::Sustain);
        if rose {
            // From where it is: an envelope started again does not click.
            self.enter(Stage::Attack);
        } else if settings.gated && !high && held {
            self.enter(Stage::Release);
        } else {
            self.stage_micros = self.stage_micros.saturating_add(elapsed);
        }
        while let Some(length) = self.lasts(settings)
            && self.stage_micros >= length
        {
            self.stage_micros -= length;
            self.stage = self.next(settings.gated);
        }
        let floor = if settings.gated {
            TOP_MV * i32::from(settings.sustain) / 100
        } else {
            0
        };
        // How far the stage has come, over 2^12, then what is left of a fall
        // that slows down, squared.
        let done = self.lasts(settings).map_or(0, |length| {
            u64::from(self.stage_micros) * 4_096 / u64::from(length.max(1))
        });
        let done = i32::try_from(done).unwrap_or(4_096);
        let left = 4_096 - done;
        let falling = |height: MilliVolts| height * (left * left / 4_096) / 4_096;
        match self.stage {
            Stage::Idle => 0,
            Stage::Attack => self.from + (TOP_MV - self.from) * done / 4_096,
            Stage::Hold => TOP_MV,
            Stage::Decay => floor + falling(TOP_MV - floor),
            Stage::Sustain => floor,
            Stage::Release => falling(self.from),
        }
    }
}

/// `signal` times what `input` gives, 5 V being one: a trigger or the clock
/// opens it whole or shuts it, the level of a port or of a cell scales it, one
/// under 0 V shutting it.
fn scaled(
    signal: MilliVolts,
    input: InputSource,
    high: bool,
    snapshot: &InputSnapshot,
) -> MilliVolts {
    let by = match input {
        InputSource::Lane { .. } | InputSource::Cell(_) => input.level(snapshot).max(0),
        _ if high => TOP_MV,
        _ => 0,
    };
    let (least, most) = VOLTS_BOUNDS;
    (signal.clamp(least, most) * by.min(most) / TOP_MV).clamp(least, most)
}

/// One cell: what it does, and where its function is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Cell {
    settings: CellSettings,
    function: Function,
}

/// The module's cells.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cells {
    cells: [Cell; CELLS],
    /// The state of the xorshift generator `RND` draws from, seeded the same
    /// at start so that a run replays.
    seed: u32,
}

/// What [`Cells`] draws from at start.
const SEED: u32 = 0x9E37_79B9;

impl Cells {
    /// Every cell free.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            cells: [Cell {
                settings: CellSettings::DEFAULT,
                function: Function::IDLE,
            }; CELLS],
            seed: SEED,
        }
    }

    /// The settings of `id`, a free cell's past the last.
    #[must_use]
    pub fn settings(&self, id: CellId) -> &CellSettings {
        self.cells
            .get(id.index())
            .map_or(&CellSettings::DEFAULT, |cell| &cell.settings)
    }

    /// Gives `id` its settings. A change of kind, of mode or of trigger
    /// starts its function afresh, any other bends it as it plays; what an
    /// `S&H` holds is no function's, and stays until it takes another.
    pub fn set(&mut self, id: CellId, settings: CellSettings) {
        let Some(cell) = self.cells.get_mut(id.index()) else {
            return;
        };
        let played = |settings: &CellSettings| {
            (
                settings.kind,
                settings.gated,
                settings.input,
                settings.reset,
            )
        };
        if played(&settings) != played(&cell.settings) {
            let holds = settings.kind == CellKind::Sample && cell.settings.kind == settings.kind;
            let level = if holds { cell.function.level } else { 0 };
            cell.function = Function {
                level,
                ..Function::IDLE
            };
        }
        cell.settings = settings;
    }

    /// What `id` gives now.
    #[must_use]
    pub fn reading(&self, id: CellId) -> CellReading {
        self.cells
            .get(id.index())
            .map_or(CellReading::FREE, Cell::reading)
    }

    /// What each cell gives now.
    #[must_use]
    pub fn readings(&self) -> [CellReading; CELLS] {
        core::array::from_fn(|index| self.cells[index].reading())
    }

    /// Lets the tick `input` describes pass, cell after cell, each one's new
    /// reading put on `input`'s bus for the next.
    ///
    /// `delay` is how many ticks late the applets hear their triggers, which
    /// an `S&H` waits too: less the one it already reads a port or a later
    /// cell late by, so that it takes its level as they hear the same trigger.
    /// Without a delay, that tick stays.
    pub(crate) fn advance(&mut self, input: &mut InputSnapshot, clock: &SharedClock, delay: u8) {
        for (index, cell) in self.cells.iter_mut().enumerate() {
            if cell.settings.kind == CellKind::Off {
                continue;
            }
            let late = match cell.settings.input {
                InputSource::Lane { .. } => true,
                InputSource::Cell(read) => read.index() >= index,
                _ => false,
            };
            let delay = delay.saturating_sub(u8::from(late));
            self.seed = xorshift(self.seed);
            cell.advance(input, clock, delay, self.seed);
            input.bus.cells[index] = cell.reading();
        }
    }
}

impl Default for Cells {
    fn default() -> Self {
        Self::new()
    }
}

impl Cell {
    fn reading(&self) -> CellReading {
        CellReading {
            kind: self.settings.kind,
            value: self.settings.fixed().unwrap_or(self.function.level),
            again: self.function.again,
        }
    }

    /// Computes its level for the tick `input` describes, `random` a draw of
    /// its own.
    fn advance(&mut self, input: &InputSnapshot, clock: &SharedClock, delay: u8, random: u32) {
        let settings = &self.settings;
        let function = &mut self.function;
        let now = settings.trigger().pulse(input, clock, &mut function.pulses);
        let mut high = now;
        if settings.kind == CellKind::Sample {
            // The level it takes was converted after its edge (journal/D-053).
            // Before the first tick, its trigger is taken to have been as it
            // is.
            let past = function.past.get_or_insert(if now { u64::MAX } else { 0 });
            high = delayed(past, now, delay);
        }
        let rose = high && !function.high;
        function.high = high;
        function.again =
            rose && settings.kind == CellKind::Env && function.level >= INTERNAL_TRIGGER_MV;
        function.level = match settings.kind {
            CellKind::Lfo => {
                let drawn = draw(random);
                function.wave(settings, clock, rose, input.elapsed_micros, drawn)
            }
            CellKind::Env => function.envelope(settings, high, rose, input.elapsed_micros),
            CellKind::Sample => {
                let takes = match settings.taking {
                    Taking::Sample => rose,
                    // At once: a level that falls with its gate would else be
                    // the one held.
                    Taking::Track => now,
                };
                if takes {
                    settings.signal.level(input)
                } else {
                    function.level
                }
            }
            CellKind::Vca => scaled(settings.signal.level(input), settings.input, high, input),
            CellKind::Off | CellKind::Number | CellKind::Volts => return,
        };
    }
}

/// The next state of a xorshift generator.
const fn xorshift(seed: u32) -> u32 {
    let mut x = seed;
    x ^= x << 13;
    x ^= x >> 17;
    x ^ (x << 5)
}

/// `random` as a value in `-ONE..=ONE`, never 0, which says none was drawn.
fn draw(random: u32) -> i32 {
    let span = 2 * ONE.unsigned_abs() + 1;
    let value = (random % span).cast_signed() - ONE;
    if value == 0 { 1 } else { value }
}
