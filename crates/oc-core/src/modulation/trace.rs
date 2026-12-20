//! The signal of the input whose page is open, over the last seconds
//! (journal/D-035): its lowest and highest reading per column of the screen.
//!
//! An input is read on every tick and drawn once a frame. The page's state,
//! in its applet, gathers the readings of the column under way
//! ([`Readings`]), so that a pulse shorter than a frame shows all the same;
//! the drawing puts them in the columns it keeps, a [`Trace`], in the render
//! cache (journal/D-071). Both hold the signal as it comes: what the
//! operations make of it is computed at the drawing, so that the whole trace
//! follows an operation being turned.

use super::pool::Owner;
use super::{ASSIGN_RANGE_MV, Assign, Source};
use crate::platform::MilliVolts;

/// The columns of a trace.
pub const COLUMNS: usize = 52;

/// The time a column covers: a trace goes back four seconds, a whole cycle
/// of an LFO down to a quarter of a hertz.
pub const COLUMN_MICROS: u32 = 77_000;

/// The columns of a stretch, about eight seconds: the scale counts the levels
/// of the stretch under way and of the one before, so that a signal slower
/// than the trace does not change it all along.
const STRETCH: usize = 2 * COLUMNS;

const _: () = assert!(
    STRETCH * COLUMN_MICROS as usize >= 8_000_000,
    "a signal of eight seconds a cycle holds its scale"
);

/// The lowest and the highest of some levels, or of none. Small, for a trace
/// holds many: in 16 bits, the ±10 V an input is worth.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Swing {
    low: i16,
    high: i16,
}

impl Swing {
    /// Of no level: [`Self::with`] gives the other back.
    pub const NONE: Self = Self {
        low: i16::MAX,
        high: i16::MIN,
    };

    /// One level alone.
    #[must_use]
    pub fn at(level: MilliVolts) -> Self {
        let level = level.clamp(-ASSIGN_RANGE_MV, ASSIGN_RANGE_MV);
        let level = i16::try_from(level).unwrap_or(0);
        Self {
            low: level,
            high: level,
        }
    }

    /// Widened to take `other` in.
    #[must_use]
    pub fn with(self, other: Self) -> Self {
        Self {
            low: self.low.min(other.low),
            high: self.high.max(other.high),
        }
    }

    /// The lowest and the highest, `None` of no level.
    #[must_use]
    pub fn ends(self) -> Option<(MilliVolts, MilliVolts)> {
        (self.low <= self.high).then(|| (self.low.into(), self.high.into()))
    }

    /// Once through `assign`'s operations. Each keeps the order of the levels
    /// or turns it over, so the ends stay the ends, whatever lies between.
    #[must_use]
    pub fn shaped(self, assign: &Assign) -> Self {
        self.ends().map_or(Self::NONE, |(low, high)| {
            Self::at(assign.shape(low)).with(Self::at(assign.shape(high)))
        })
    }
}

/// What an input read during the column under way and the one before, which
/// the drawing may not have seen whole.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Readings {
    /// The rank of the column under way, from 0 when the input was picked.
    rank: usize,
    /// Time since it began.
    age_micros: u32,
    current: Swing,
    previous: Swing,
}

impl Readings {
    /// Nothing read yet.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            rank: 0,
            age_micros: 0,
            current: Swing::NONE,
            previous: Swing::NONE,
        }
    }

    /// Adds `reading`, `elapsed` after the last one.
    pub fn add(&mut self, reading: MilliVolts, elapsed: u32) {
        self.age_micros = self.age_micros.saturating_add(elapsed);
        while self.age_micros >= COLUMN_MICROS {
            self.age_micros -= COLUMN_MICROS;
            self.previous = self.current;
            self.current = Swing::NONE;
            self.rank = self.rank.wrapping_add(1);
        }
        self.current = self.current.with(Swing::at(reading));
    }
}

impl Default for Readings {
    fn default() -> Self {
        Self::new()
    }
}

/// The input a trace holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Traced {
    /// The instance whose parameter takes it.
    pub owner: Owner,
    /// That parameter's slot.
    pub slot: usize,
    /// What it reads: changed while another screen is drawn, the columns
    /// before are another signal's.
    pub source: Option<Source>,
}

/// The last [`COLUMNS`] columns of one input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Trace {
    /// Whose, `None` before the first.
    of: Option<Traced>,
    /// The rank of the newest column.
    rank: usize,
    /// Each at its rank modulo [`COLUMNS`], [`Swing::NONE`] for one nothing
    /// was read in, or that no drawing saw.
    columns: [Swing; COLUMNS],
    /// What was read in the [`STRETCH`] under way, then in the one before.
    stretches: [Swing; 2],
}

impl Trace {
    /// Nothing yet.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            of: None,
            rank: 0,
            columns: [Swing::NONE; COLUMNS],
            stretches: [Swing::NONE; 2],
        }
    }

    /// Takes in `readings`, the input of `of`'s. What it held stays only if
    /// it is the same input's: another parameter's or another source's goes,
    /// and so does what the page read before it was last opened, its ranks
    /// past the one under way.
    pub fn follow(&mut self, of: Traced, readings: &Readings) {
        if self.of != Some(of) || readings.rank < self.rank {
            self.of = Some(of);
            self.columns.fill(Swing::NONE);
            self.stretches = [Swing::NONE; 2];
            self.rank = readings.rank;
        }
        let [under_way, _] = self.stretches;
        match readings.rank / STRETCH - self.rank / STRETCH {
            0 => {}
            1 => self.stretches = [Swing::NONE, under_way],
            _ => self.stretches = [Swing::NONE; 2],
        }
        let [under_way, _] = &mut self.stretches;
        *under_way = under_way.with(readings.previous).with(readings.current);
        let gone = (readings.rank - self.rank).min(COLUMNS);
        for back in 0..gone {
            self.columns[(readings.rank - back) % COLUMNS] = Swing::NONE;
        }
        self.rank = readings.rank;
        if let Some(before) = readings.rank.checked_sub(1) {
            self.columns[before % COLUMNS] = readings.previous;
        }
        self.columns[readings.rank % COLUMNS] = readings.current;
    }

    /// The columns, from the oldest.
    pub fn columns(&self) -> impl Iterator<Item = Swing> + '_ {
        let oldest = self.rank % COLUMNS + 1;
        (oldest..oldest + COLUMNS).map(|at| self.columns[at % COLUMNS])
    }

    /// The lowest and highest reading of all its columns.
    #[must_use]
    pub fn swing(&self) -> Swing {
        self.columns
            .iter()
            .fold(Swing::NONE, |all, &column| all.with(column))
    }

    /// What the scale makes room for: the levels of the columns, and those of
    /// the eight to sixteen seconds up to now.
    #[must_use]
    pub fn reach(&self) -> Swing {
        let [under_way, before] = self.stretches;
        under_way.with(before)
    }
}

impl Default for Trace {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    extern crate std;
    use std::vec::Vec;

    use super::{COLUMN_MICROS, COLUMNS, Readings, STRETCH, Swing, Trace, Traced};
    use crate::modulation::Assign;
    use crate::modulation::ops::{Op, OpKind, Ops};
    use crate::modulation::pool::Owner;

    const FIRST: Traced = Traced {
        owner: Owner::EDITED,
        slot: 0,
        source: None,
    };
    const SECOND: Traced = Traced { slot: 1, ..FIRST };

    /// `readings` after `columns` whole columns at `level`, drawn in `trace`
    /// as often as they change.
    fn hold(readings: &mut Readings, trace: &mut Trace, level: i32, columns: usize) {
        for _ in 0..columns {
            readings.add(level, COLUMN_MICROS);
            trace.follow(FIRST, readings);
        }
    }

    fn levels(trace: &Trace) -> Vec<Option<i32>> {
        trace
            .columns()
            .map(|column| column.ends().map(|(_, high)| high))
            .collect()
    }

    #[test]
    fn the_newest_column_is_the_last_and_the_oldest_goes() {
        let (mut readings, mut trace) = (Readings::new(), Trace::new());
        hold(&mut readings, &mut trace, 1, 3);
        hold(&mut readings, &mut trace, 2, 1);
        let columns = levels(&trace);
        assert_eq!(columns.len(), COLUMNS);
        assert_eq!(columns[COLUMNS - 4..], [Some(1), Some(1), Some(1), Some(2)]);
        assert!(columns[..COLUMNS - 4].iter().all(Option::is_none));
        hold(&mut readings, &mut trace, 3, COLUMNS - 1);
        assert_eq!(trace.swing().ends(), Some((2, 3)));
        hold(&mut readings, &mut trace, 3, 1);
        assert_eq!(trace.swing().ends(), Some((3, 3)));
    }

    #[test]
    fn a_column_drawn_late_is_whole() {
        let (mut readings, mut trace) = (Readings::new(), Trace::new());
        readings.add(100, 1_000);
        trace.follow(FIRST, &readings);
        // Between two frames: the end of a column, and the next one's start.
        readings.add(900, 1_000);
        readings.add(500, COLUMN_MICROS);
        trace.follow(FIRST, &readings);
        let columns: Vec<_> = trace.columns().collect();
        assert_eq!(columns[COLUMNS - 2].ends(), Some((100, 900)));
        assert_eq!(columns[COLUMNS - 1], Swing::at(500));
        assert_eq!(trace.reach().ends(), Some((100, 900)));
    }

    #[test]
    fn the_columns_no_drawing_saw_are_empty() {
        let (mut readings, mut trace) = (Readings::new(), Trace::new());
        hold(&mut readings, &mut trace, 1, COLUMNS);
        for _ in 0..5 {
            readings.add(2, COLUMN_MICROS);
        }
        trace.follow(FIRST, &readings);
        let columns = levels(&trace);
        assert_eq!(columns[COLUMNS - 6], Some(1));
        assert_eq!(columns[COLUMNS - 5..COLUMNS - 2], [None; 3]);
        assert_eq!(columns[COLUMNS - 2..], [Some(2); 2]);
        for _ in 0..3 * COLUMNS {
            readings.add(4, COLUMN_MICROS);
        }
        trace.follow(FIRST, &readings);
        assert_eq!(trace.swing(), Swing::at(4), "nothing of before");
    }

    #[test]
    fn the_reach_outlasts_the_columns_then_lets_go() {
        let (mut readings, mut trace) = (Readings::new(), Trace::new());
        hold(&mut readings, &mut trace, -5, 1);
        hold(&mut readings, &mut trace, 2, STRETCH);
        assert_eq!(trace.swing(), Swing::at(2));
        assert_eq!(trace.reach().ends(), Some((-5, 2)), "a stretch at least");
        hold(&mut readings, &mut trace, 2, STRETCH);
        assert_eq!(trace.reach(), Swing::at(2), "two at most");
        // Never less than the columns, wherever the stretches begin.
        for level in 0..3 * STRETCH {
            let level = i32::try_from(level * 7 % 1_000).unwrap();
            hold(&mut readings, &mut trace, level, 1);
            assert_eq!(trace.reach().with(trace.swing()), trace.reach());
        }
        // Two stretches no drawing saw.
        for _ in 0..2 * STRETCH {
            readings.add(4, COLUMN_MICROS);
        }
        trace.follow(FIRST, &readings);
        assert_eq!(trace.reach(), Swing::at(4));
        // Another input.
        let mut other = Readings::new();
        other.add(7, 1_000);
        trace.follow(SECOND, &other);
        assert_eq!(trace.reach(), Swing::at(7));
    }

    #[test]
    fn another_input_starts_from_nothing() {
        let (mut readings, mut trace) = (Readings::new(), Trace::new());
        hold(&mut readings, &mut trace, 1, 10);
        // Another parameter's page, further on than this one.
        let mut other = Readings::new();
        for _ in 0..20 {
            other.add(2, COLUMN_MICROS);
        }
        trace.follow(SECOND, &other);
        assert_eq!(trace.swing(), Swing::at(2));
        trace.follow(FIRST, &readings);
        assert_eq!(trace.swing(), Swing::at(1));
        // The same page opened again, or reading another input.
        let mut again = Readings::new();
        again.add(7, 1_000);
        trace.follow(FIRST, &again);
        assert_eq!(trace.swing(), Swing::at(7));
        assert_eq!(trace.reach(), Swing::at(7), "the scale anew too");
        assert_eq!(levels(&trace).iter().flatten().count(), 1);
    }

    #[test]
    fn a_swing_turned_over_keeps_its_ends_in_order() {
        let turned = Assign {
            ops: Ops::of(&[Op::new(OpKind::Mult, -100), Op::new(OpKind::Max, 100)]),
            ..Assign::NONE
        };
        let swing = Swing::at(-3_000).with(Swing::at(2_000));
        assert_eq!(swing.ends(), Some((-3_000, 2_000)));
        assert_eq!(swing.shaped(&turned).ends(), Some((-2_000, 1_000)));
        assert_eq!(Swing::NONE.shaped(&turned), Swing::NONE);
        assert_eq!(Swing::NONE.ends(), None);
    }
}
