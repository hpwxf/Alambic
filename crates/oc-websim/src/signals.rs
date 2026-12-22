//! What every source of the patch carries, tick by tick, for the page's
//! live map (journal/D-064): the level of each slot's output ports, of
//! each cell, of each input jack and of the clock, and how many times each
//! rose since the page last read them.
//!
//! The page draws its view about sixty times a second; a trigger lasts a
//! few milliseconds. The levels alone would miss most triggers, so each
//! source also counts its rises, above [`INTERNAL_TRIGGER_MV`] as an input
//! reads a trigger, and the count is reset when read.

use oc_core::apps::{INTERNAL_TRIGGER_MV, InputSource, MAX_INSTANCES, MAX_OUTPUT_PORTS};
use oc_core::platform::{CV_CHANNELS, MilliVolts, TRIGGER_CHANNELS};
use oc_core::shared::cell::CELLS;
#[cfg(test)]
use oc_core::shared::cell::CellId;

/// Where the slots' output ports start, slot by slot, [`MAX_OUTPUT_PORTS`]
/// each.
const LANES_AT: usize = 0;
/// Where the cells start, `G1` first.
const CELLS_AT: usize = LANES_AT + MAX_INSTANCES * MAX_OUTPUT_PORTS;
/// Where the trigger jacks start, `TR1` first.
const TRIGGERS_AT: usize = CELLS_AT + CELLS;
/// Where the CV jacks start, `CV1` first.
const CVS_AT: usize = TRIGGERS_AT + TRIGGER_CHANNELS;
/// The clock: high in the first half of each beat, while it runs.
const CLOCK_AT: usize = CVS_AT + CV_CHANNELS;
/// The clock's reset, `RST`.
const RESET_AT: usize = CLOCK_AT + 1;
/// How many sources are watched.
pub const SOURCES: usize = RESET_AT + 1;

/// The length of the block the page reads, in `i32`: each source's level
/// (mV; a trigger jack, the clock and its reset 0 or 5 000), then how many
/// times each rose since the last read.
pub const SIGNALS_LEN: usize = 2 * SOURCES;

/// The level a high trigger jack, the clock on its beat or its reset is
/// given, as an applet writes a gate.
const HIGH_MV: MilliVolts = 5_000;

/// A source's place in the block.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SourceIndex(usize);

impl SourceIndex {
    /// Where `source` is watched, `None` for `OFF` or past the last slot,
    /// port or cell. The clock at any ratio is watched at its beat: the
    /// page shows the beat, not every pulse of a ratio.
    #[must_use]
    pub fn of(source: InputSource) -> Option<Self> {
        let index = match source {
            InputSource::Lane { slot, port } => {
                let (slot, port) = (usize::from(slot), usize::from(port));
                (slot < MAX_INSTANCES && port < MAX_OUTPUT_PORTS)
                    .then(|| LANES_AT + slot * MAX_OUTPUT_PORTS + port)?
            }
            InputSource::Cell(cell) => (cell.index() < CELLS).then(|| CELLS_AT + cell.index())?,
            InputSource::Jack(jack) => {
                let jack = usize::from(jack);
                (jack < TRIGGER_CHANNELS).then_some(TRIGGERS_AT + jack)?
            }
            InputSource::Clock(_) => CLOCK_AT,
            InputSource::ClockReset => RESET_AT,
            InputSource::Off => return None,
        };
        Some(Self(index))
    }

    /// Where CV jack `jack` is watched, from 0, `None` past the last: an
    /// [`InputSource::Jack`] names a jack of its input's kind, which the
    /// source alone does not say.
    #[must_use]
    pub fn cv(jack: usize) -> Option<Self> {
        (jack < CV_CHANNELS).then_some(Self(CVS_AT + jack))
    }

    /// Its place in the block.
    #[must_use]
    pub const fn get(self) -> usize {
        self.0
    }
}

/// What one tick shows of every source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reading {
    /// Each slot's output ports, as they published them.
    pub lanes: [[MilliVolts; MAX_OUTPUT_PORTS]; MAX_INSTANCES],
    /// Each cell's level.
    pub cells: [MilliVolts; CELLS],
    /// Each trigger jack.
    pub triggers: [bool; TRIGGER_CHANNELS],
    /// Each CV jack.
    pub cvs: [MilliVolts; CV_CHANNELS],
    /// Whether the clock is in the first half of a beat.
    pub on_beat: bool,
    /// Whether `RST` is high.
    pub reset: bool,
}

/// The sources watched across ticks.
#[derive(Debug, Clone)]
pub struct Signals {
    levels: [MilliVolts; SOURCES],
    rises: [i32; SOURCES],
}

impl Default for Signals {
    fn default() -> Self {
        Self::new()
    }
}

impl Signals {
    /// Nothing seen yet.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            levels: [0; SOURCES],
            rises: [0; SOURCES],
        }
    }

    /// Takes one tick's reading, counting each source that rose.
    pub fn observe(&mut self, reading: &Reading) {
        let gate = |high: bool| if high { HIGH_MV } else { 0 };
        let lanes = reading.lanes.iter().flatten().copied();
        let levels = lanes
            .chain(reading.cells)
            .chain(reading.triggers.map(gate))
            .chain(reading.cvs)
            .chain([gate(reading.on_beat), gate(reading.reset)]);
        for ((level, rises), now) in self.levels.iter_mut().zip(&mut self.rises).zip(levels) {
            let was_high = *level >= INTERNAL_TRIGGER_MV;
            if now >= INTERNAL_TRIGGER_MV && !was_high {
                *rises = rises.saturating_add(1);
            }
            *level = now;
        }
    }

    /// The block the page reads, [`SIGNALS_LEN`] `i32`; the rises start
    /// again from zero.
    pub fn read(&mut self) -> [i32; SIGNALS_LEN] {
        let mut block = [0; SIGNALS_LEN];
        block[..SOURCES].copy_from_slice(&self.levels);
        block[SOURCES..].copy_from_slice(&self.rises);
        self.rises = [0; SOURCES];
        block
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Cell `cell`'s place.
    fn cell(cell: CellId) -> Option<SourceIndex> {
        SourceIndex::of(InputSource::Cell(cell))
    }

    fn quiet() -> Reading {
        Reading {
            lanes: [[0; MAX_OUTPUT_PORTS]; MAX_INSTANCES],
            cells: [0; CELLS],
            triggers: [false; TRIGGER_CHANNELS],
            cvs: [0; CV_CHANNELS],
            on_beat: false,
            reset: false,
        }
    }

    #[test]
    fn each_rise_is_counted_once_until_read() {
        let mut signals = Signals::new();
        let lane = SourceIndex::of(InputSource::Lane { slot: 1, port: 2 }).unwrap();
        let mut reading = quiet();
        for _ in 0..3 {
            reading.lanes[1][2] = 5_000;
            signals.observe(&reading);
            signals.observe(&reading);
            reading.lanes[1][2] = 0;
            signals.observe(&reading);
        }
        reading.lanes[1][2] = 4_000;
        signals.observe(&reading);
        let block = signals.read();
        assert_eq!(block[lane.get()], 4_000, "the level of the last tick");
        assert_eq!(block[SOURCES + lane.get()], 4, "four rises");
        let block = signals.read();
        assert_eq!(
            block[SOURCES + lane.get()],
            0,
            "counted again from the read"
        );
    }

    #[test]
    fn a_level_below_a_trigger_never_rises() {
        let mut signals = Signals::new();
        let mut reading = quiet();
        let g3 = cell(CellId::new(2).unwrap()).unwrap();
        reading.cells[2] = INTERNAL_TRIGGER_MV - 1;
        signals.observe(&reading);
        reading.cells[2] = -5_000;
        signals.observe(&reading);
        let block = signals.read();
        assert_eq!(block[g3.get()], -5_000);
        assert_eq!(block[SOURCES + g3.get()], 0);
    }

    #[test]
    fn every_source_has_a_place_of_its_own() {
        let mut places = Vec::new();
        for slot in 0..MAX_INSTANCES {
            for port in 0..MAX_OUTPUT_PORTS {
                let lane = InputSource::lane(slot, port).unwrap();
                places.push(SourceIndex::of(lane).unwrap().get());
            }
        }
        places.extend(CellId::ALL.map(|id| cell(id).unwrap().get()));
        places.extend((0..TRIGGER_CHANNELS).map(|jack| {
            let jack = u8::try_from(jack).unwrap();
            SourceIndex::of(InputSource::Jack(jack)).unwrap().get()
        }));
        places.extend((0..CV_CHANNELS).map(|jack| SourceIndex::cv(jack).unwrap().get()));
        places.push(SourceIndex::of(InputSource::ClockReset).unwrap().get());
        places.push(CLOCK_AT);
        places.sort_unstable();
        assert_eq!(places, (0..SOURCES).collect::<Vec<_>>());
        assert_eq!(SourceIndex::of(InputSource::Off), None);
        assert_eq!(SourceIndex::cv(CV_CHANNELS), None);
    }
}
