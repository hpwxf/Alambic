//! The operations an input goes through before it reaches its parameter
//! (journal/D-035): up to [`MAX_OPS`], each applied to what the one before
//! it gives, in the order of the page's lines.
//!
//! A value is kept in hundredths of what its signal counts in: volts, or the
//! whole units of a cell that gives a number (journal/D-new-shared-sources).
//! An operation therefore means the same whichever its input gives.

use core::fmt::Write as _;

use serde::{Deserialize, Serialize};

use super::{step_through, values_within, write_volts};
use crate::acceleration::Turn;
use crate::fmt::TextBuf;
use crate::platform::MilliVolts;

/// The most operations an input goes through.
pub const MAX_OPS: usize = 4;

/// Bound of a value in volts, either side of 0 V, in hundredths.
const VOLTS: i32 = 1_000;

/// The largest number a cell gives, either side of 0, and the largest one
/// that comes out of the operations: past every parameter that counts in
/// whole units, and small enough for what applies it to stay within an `i32`
/// ([`super::NumberRate`]).
pub(crate) const MOST_NUMBER: i32 = 9_999;

/// Bound of a value in whole units, either side of 0, in hundredths: a
/// cell's own.
const UNITS: i32 = MOST_NUMBER * 100;

/// Bound of a factor, either side of 0, in hundredths.
const FACTOR: i32 = 200;

/// What an operation does to the signal. A patch holds them: a new one goes
/// last.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum OpKind {
    /// Adds its value.
    Add,
    /// Multiplies by its value.
    Mult,
    /// Keeps the signal from going under its value.
    Min,
    /// Keeps the signal from going over its value.
    Max,
}

impl OpKind {
    /// Every kind, in the order the right encoder turns them.
    pub const ALL: [Self; 4] = [Self::Add, Self::Mult, Self::Min, Self::Max];

    /// Its name on the page, and in a host's texts.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Add => "ADD",
            Self::Mult => "MULT",
            Self::Min => "MIN",
            Self::Max => "MAX",
        }
    }

    /// How far its value goes either side of 0, and what a detent changes,
    /// in hundredths, for a signal that counts in whole `units` or in volts.
    const fn travel(self, units: bool) -> (i32, i32) {
        match (self, units) {
            (Self::Mult, _) => (FACTOR, 5),
            (_, true) => (UNITS, 100),
            (Self::Add, false) => (VOLTS, 5),
            (Self::Min | Self::Max, false) => (VOLTS, 10),
        }
    }
}

/// One operation and its value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Op {
    /// What it does.
    pub kind: OpKind,
    /// Its value, in hundredths: volts or whole units, or a factor.
    pub hundredths: i32,
}

impl Op {
    /// `kind` by `hundredths`.
    #[must_use]
    pub const fn new(kind: OpKind, hundredths: i32) -> Self {
        Self { kind, hundredths }
    }

    /// `kind` as it comes when it is picked: it changes nothing yet, a bound
    /// at the end of what an input gives.
    #[must_use]
    pub const fn starting(kind: OpKind, units: bool) -> Self {
        let (range, _) = kind.travel(units);
        let hundredths = match kind {
            OpKind::Add => 0,
            OpKind::Mult => 100,
            OpKind::Min => -range,
            OpKind::Max => range,
        };
        Self { kind, hundredths }
    }

    /// `signal` once through it, `per` of its unit making a hundredth.
    const fn run(self, signal: i32, per: i32) -> i32 {
        let value = self.hundredths.saturating_mul(per);
        match self.kind {
            OpKind::Add => signal.saturating_add(value),
            OpKind::Mult => signal.saturating_mul(self.hundredths) / 100,
            OpKind::Min if signal < value => value,
            OpKind::Max if signal > value => value,
            OpKind::Min | OpKind::Max => signal,
        }
    }

    /// Whether the page could have set it, for an input of either sort: an
    /// assignment keeps its operations when its input goes from a number to
    /// volts, so a value in whole units is let through whatever it reads now.
    const fn in_range(self) -> bool {
        let (range, _) = self.kind.travel(true);
        self.hundredths >= -range && self.hundredths <= range
    }

    /// Turns its value by `turn`, onto the detents and between its ends: from
    /// between two of them, the first step is to the next one that way.
    fn turn(&mut self, turn: Turn, units: bool) {
        let (range, step) = self.kind.travel(units);
        let steps = turn.over(values_within(range, step));
        let behind = if steps > 0 {
            self.hundredths.div_euclid(step)
        } else {
            -(-self.hundredths).div_euclid(step)
        };
        self.hundredths = ((behind + steps) * step).clamp(-range, range);
    }

    /// Its value as the page writes it: a factor (`x0.50`), volts (`+1.00V`),
    /// or whole `units` (`+3`).
    #[must_use]
    pub fn value(self, units: bool) -> TextBuf<16> {
        let mut out = TextBuf::<16>::new();
        let (hundredths, magnitude) = (self.hundredths, self.hundredths.unsigned_abs());
        let _ = match self.kind {
            OpKind::Mult => {
                let sign = if hundredths < 0 { "-" } else { "" };
                write!(out, "x{sign}{}.{:02}", magnitude / 100, magnitude % 100)
            }
            _ if units && hundredths % 100 == 0 => write!(out, "{:+}", hundredths / 100),
            _ => {
                write_volts(&mut out, hundredths * 10, 2);
                write!(out, "{}", if units { "" } else { "V" })
            }
        };
        out
    }
}

/// What the lines of operations hold, in order: `None` for a line left blank
/// while it is turned, closed up once it is left.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ops([Option<Op>; MAX_OPS]);

impl Ops {
    /// No operation: the signal as it comes.
    pub const NONE: Self = Self([None; MAX_OPS]);

    /// `ops` in order, those past the [`MAX_OPS`]th left out.
    #[must_use]
    pub fn of(ops: &[Op]) -> Self {
        let mut chain = Self::NONE;
        for (line, op) in chain.0.iter_mut().zip(ops) {
            *line = Some(*op);
        }
        chain
    }

    /// The operations, in the order they are applied.
    pub fn iter(&self) -> impl Iterator<Item = Op> + '_ {
        self.0.iter().copied().flatten()
    }

    /// The operation of line `line`, `None` for a blank one.
    #[must_use]
    pub fn get(&self, line: usize) -> Option<Op> {
        self.0.get(line).copied().flatten()
    }

    /// Puts `op` on line `line`, or blanks it.
    pub fn set(&mut self, line: usize, op: Option<Op>) {
        if let Some(place) = self.0.get_mut(line) {
            *place = op;
        }
    }

    /// Adds `op` after the others; `false` when there is no line left.
    pub fn push(&mut self, op: Op) -> bool {
        let line = self.taken();
        self.set(line, Some(op));
        line < MAX_OPS
    }

    /// The lines up to the last operation.
    fn taken(&self) -> usize {
        self.0
            .iter()
            .rposition(Option::is_some)
            .map_or(0, |at| at + 1)
    }

    /// The lines the page shows: the operations', and a blank one to add the
    /// next while there is room.
    #[must_use]
    pub fn lines(&self) -> usize {
        (self.taken() + 1).min(MAX_OPS)
    }

    /// Closes up the lines left blank between two operations.
    pub fn close_up(&mut self) {
        let mut closed = Self::NONE;
        for (line, op) in closed.0.iter_mut().zip(self.iter()) {
            *line = Some(op);
        }
        *self = closed;
    }

    /// Whether the page could have set them all.
    pub(super) fn in_range(&self) -> bool {
        self.iter().all(Op::in_range)
    }

    /// `millivolts` through the operations, not bounded.
    pub(super) fn level(&self, millivolts: MilliVolts) -> MilliVolts {
        self.iter()
            .fold(millivolts, |signal, op| op.run(signal, 10))
    }

    /// `number` through the operations, in hundredths, then rounded, and no
    /// larger than a cell's.
    pub(super) fn number(&self, number: i32) -> i32 {
        let signal = self
            .iter()
            .fold(number.saturating_mul(100), |signal, op| op.run(signal, 1));
        (signal.saturating_add(signal.signum() * 50) / 100).clamp(-MOST_NUMBER, MOST_NUMBER)
    }

    /// Turns the kind of line `line` by `turns`, from blank through
    /// [`OpKind::ALL`], stopping at both ends; another kind comes as it
    /// starts.
    pub(super) fn turn_kind(&mut self, line: usize, turns: i32, units: bool) {
        const KINDS: [Option<OpKind>; 1 + OpKind::ALL.len()] = [
            None,
            Some(OpKind::Add),
            Some(OpKind::Mult),
            Some(OpKind::Min),
            Some(OpKind::Max),
        ];
        let before = self.get(line).map(|op| op.kind);
        let kind = step_through(&KINDS, before, turns);
        if kind != before {
            self.set(line, kind.map(|kind| Op::starting(kind, units)));
        }
    }

    /// Turns the value of line `line`.
    pub(super) fn turn_value(&mut self, line: usize, turn: Turn, units: bool) {
        if let Some(op) = self.0.get_mut(line).and_then(Option::as_mut) {
            op.turn(turn, units);
        }
    }
}

/// The shaping a signal had before it went through [`Ops`]:
/// `clamp(signal × scale + shift, min, max)`. A patch and a file saved then
/// still hold it (journal/D-060, D-050).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Shaping {
    /// The gain, in percent; negative inverts.
    pub scale_percent: i32,
    /// Added after the gain.
    pub shift_mv: MilliVolts,
    /// The lower bound; −10 V bounded nothing.
    pub min_mv: MilliVolts,
    /// The upper bound; 10 V bounded nothing.
    pub max_mv: MilliVolts,
}

impl Shaping {
    /// The signal as it comes.
    pub const NONE: Self = Self {
        scale_percent: 100,
        shift_mv: 0,
        min_mv: -10 * VOLTS,
        max_mv: 10 * VOLTS,
    };

    /// The operations that do the same: only those that change anything, to
    /// the hundredth of a volt the page counts in.
    #[must_use]
    pub fn ops(self) -> Ops {
        // Saturating: what a patch or a file holds is checked after.
        let volts =
            |millivolts: MilliVolts| millivolts.saturating_add(millivolts.signum() * 5) / 10;
        let mut ops = Ops::NONE;
        for (neutral, op) in [
            (
                self.scale_percent == Self::NONE.scale_percent,
                Op::new(OpKind::Mult, self.scale_percent),
            ),
            (
                self.shift_mv == Self::NONE.shift_mv,
                Op::new(OpKind::Add, volts(self.shift_mv)),
            ),
            (
                self.min_mv <= Self::NONE.min_mv,
                Op::new(OpKind::Min, volts(self.min_mv)),
            ),
            (
                self.max_mv >= Self::NONE.max_mv,
                Op::new(OpKind::Max, volts(self.max_mv)),
            ),
        ] {
            if !neutral {
                ops.push(op);
            }
        }
        ops
    }
}
