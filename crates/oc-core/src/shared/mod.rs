//! The shared sources (journal/D-new-shared-sources): what belongs to the
//! module rather than to an applet, and any input can read. The clock,
//! `CLK`, and its reset, `RST`, read by a trigger input
//! ([`crate::apps::InputSource`]); the cells, `G1` to `G8`, read by any input
//! or assignment ([`crate::modulation::Source`]).
//!
//! The host keeps them and moves them on before the applets, so that what
//! they give reaches every applet within the tick; what they read of an
//! applet's port is as the last tick left it.

use self::cell::{CELLS, CellId};
use crate::apps::InputSource;

pub mod cell;
pub mod clock;
pub mod page;

/// A shared source with settings of its own, which a page shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SharedId {
    /// The clock, read as `CLK` or `RST`.
    Clock,
    /// A cell, read by its name.
    Cell(CellId),
}

impl SharedId {
    /// How many there are.
    pub const COUNT: usize = 1 + CELLS;

    /// Every one, the clock first, then the cells in order.
    pub const ALL: [Self; Self::COUNT] = {
        let mut all = [Self::Clock; Self::COUNT];
        let mut cell = 0;
        while cell < CELLS {
            all[1 + cell] = Self::Cell(CellId::ALL[cell]);
            cell += 1;
        }
        all
    };

    /// The one at `index`, the clock first, `None` past the last.
    #[must_use]
    pub fn new(index: usize) -> Option<Self> {
        Self::ALL.get(index).copied()
    }

    /// Its name, wherever it is listed.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Clock => "CLK",
            Self::Cell(cell) => cell.name(),
        }
    }

    /// The shared source `input` reads, `None` for a jack, a port or
    /// nothing.
    #[must_use]
    pub const fn of(input: InputSource) -> Option<Self> {
        match input {
            InputSource::Clock(_) | InputSource::ClockReset => Some(Self::Clock),
            InputSource::Global(cell) => Some(Self::Cell(cell)),
            InputSource::Jack(_) | InputSource::Lane { .. } | InputSource::Off => None,
        }
    }
}
