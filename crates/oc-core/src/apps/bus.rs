//! What the instances publish to one another (journal/D-048): the level each
//! output port carries, whether or not its route sends it
//! to a jack, for an assignment or an input port to read as it would a
//! jack, without the converters.
//!
//! The host updates the slots in the order of their links, so a reader sees
//! the level a slot already updated publishes on this tick, and the last
//! tick's of the others, its own included: a cycle is cut there
//! (journal/D-048, revision of 2026-12-05, [`super::order`]). Only a port
//! that carries a level ([`PortSignal::Cv`]) is offered; an audio port, or
//! a port past the last or past the [`CV_CHANNELS`] lanes, reads 0 V.
//!
//! The module's cells are on it too (journal/D-new-shared-sources), as they
//! were computed before the applets on this tick.

use super::{MAX_INSTANCES, Port, PortSignal};
use crate::modulation::Source;
use crate::platform::{CV_CHANNELS, MilliVolts};
use crate::shared::cell::{CELLS, CellId, CellKind, CellReading};

/// The levels and the ports of every slot, and the module's cells, as an
/// instance sees them when its turn comes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bus {
    /// The level each lane of each slot published: on this tick for a
    /// slot already updated, on the last for the others.
    levels: [[MilliVolts; CV_CHANNELS]; MAX_INSTANCES],
    /// The output ports of each slot's instance.
    ports: [&'static [Port]; MAX_INSTANCES],
    /// What each cell gives.
    pub(crate) cells: [CellReading; CELLS],
}

impl Bus {
    /// Nothing published, no port: what an applet run outside a host sees.
    pub const EMPTY: Self = Self {
        levels: [[0; CV_CHANNELS]; MAX_INSTANCES],
        ports: [&[]; MAX_INSTANCES],
        cells: [CellReading::FREE; CELLS],
    };

    /// `levels` on the `ports` of each slot, every cell free.
    #[must_use]
    pub const fn new(
        levels: [[MilliVolts; CV_CHANNELS]; MAX_INSTANCES],
        ports: [&'static [Port]; MAX_INSTANCES],
    ) -> Self {
        Self {
            levels,
            ports,
            cells: Self::EMPTY.cells,
        }
    }

    /// The same with `cells` on it.
    #[must_use]
    pub const fn with_cells(self, cells: [CellReading; CELLS]) -> Self {
        Self { cells, ..self }
    }

    /// What `cell` gives, nothing past the last.
    #[must_use]
    pub fn cell(&self, cell: CellId) -> CellReading {
        self.cells
            .get(cell.index())
            .copied()
            .unwrap_or(CellReading::FREE)
    }

    /// The cells an input is offered, in order: those that give a level, and
    /// those that give a number to one that takes `numbers`. Free ones are
    /// not: the first is offered on its own ([`Self::free_cell`]).
    pub fn cells_in_use(&self, numbers: bool) -> impl Iterator<Item = CellId> + '_ {
        CellId::ALL.into_iter().filter(move |&cell| {
            let reading = self.cell(cell);
            reading.is_level() || (numbers && reading.number().is_some())
        })
    }

    /// The first free cell, for an input to be plugged into before it is
    /// made.
    #[must_use]
    pub fn free_cell(&self) -> Option<CellId> {
        CellId::ALL
            .into_iter()
            .find(|&cell| self.cell(cell).kind == CellKind::Off)
    }

    /// Whether port `port` of slot `slot` can be read: it carries a level
    /// and has a lane to publish it on. A port past the lanes is refused
    /// here, so an assignment cannot take one only to read 0 V from it.
    #[must_use]
    pub fn offers(&self, slot: usize, port: usize) -> bool {
        port < CV_CHANNELS
            && self
                .port(slot, port)
                .is_some_and(|port| port.signal() == PortSignal::Cv)
    }

    /// The level port `port` of slot `slot` published, 0 V for one it does
    /// not offer or past the [`CV_CHANNELS`] lanes a slot publishes: a port
    /// list longer than the lanes must not stop the module.
    #[must_use]
    pub fn level(&self, slot: usize, port: usize) -> MilliVolts {
        if !self.offers(slot, port) {
            return 0;
        }
        self.levels
            .get(slot)
            .and_then(|lanes| lanes.get(port))
            .copied()
            .unwrap_or(0)
    }

    /// Port `port` of slot `slot`, offered or not, if there is one.
    #[must_use]
    pub fn port(&self, slot: usize, port: usize) -> Option<Port> {
        self.ports.get(slot)?.get(port).copied()
    }

    /// Every port it offers, slot by slot, in their order.
    pub fn sources(&self) -> impl Iterator<Item = Source> + '_ {
        (0..MAX_INSTANCES).flat_map(move |slot| {
            (0..CV_CHANNELS)
                .filter(move |&port| self.offers(slot, port))
                .filter_map(move |port| Source::lane(slot, port))
        })
    }
}

impl Default for Bus {
    fn default() -> Self {
        Self::EMPTY
    }
}

#[cfg(test)]
mod tests {
    use super::Bus;
    use crate::apps::{MAX_INSTANCES, PORTS_A_TO_D, Port};
    use crate::modulation::Source;

    const AUDIO: [Port; 1] = [Port::audio("OUT")];

    fn bus() -> Bus {
        let mut levels = [[0; 4]; MAX_INSTANCES];
        levels[0] = [100, 200, 300, 400];
        levels[1] = [9, 9, 9, 9];
        levels[2] = [5, 6, 7, 8];
        Bus::new(levels, [&PORTS_A_TO_D, &AUDIO, &PORTS_A_TO_D[..2], &[]])
    }

    #[test]
    fn a_cv_port_reads_its_level() {
        assert_eq!(bus().level(0, 2), 300);
        assert_eq!(bus().level(2, 1), 6);
    }

    #[test]
    fn an_audio_port_and_a_missing_port_read_nothing() {
        let bus = bus();
        assert_eq!(bus.level(1, 0), 0, "audio");
        assert_eq!(bus.level(2, 2), 0, "past the last port");
        assert_eq!(bus.level(0, 9), 0, "past the last lane");
        assert_eq!(bus.level(3, 0), 0, "an empty slot");
        assert_eq!(Bus::EMPTY.level(0, 0), 0);
    }

    #[test]
    fn a_port_past_the_published_lanes_reads_nothing() {
        // More ports than lanes: the fifth has no level to read.
        const FIVE: [Port; 5] = [
            Port::cv("A"),
            Port::cv("B"),
            Port::cv("C"),
            Port::cv("D"),
            Port::cv("E"),
        ];
        let bus = Bus::new([[1; 4]; MAX_INSTANCES], [&FIVE; MAX_INSTANCES]);
        assert_eq!(bus.level(0, 3), 1);
        assert!(!bus.offers(0, 4), "no lane, nothing offered");
        assert_eq!(bus.level(0, 4), 0);
    }

    #[test]
    fn the_sources_are_the_instances_cv_ports_in_order() {
        let first = (0..4).filter_map(|port| Source::lane(0, port));
        let third = (0..2).filter_map(|port| Source::lane(2, port));
        assert!(
            bus().sources().eq(first.chain(third)),
            "slot 0's four ports, then slot 2's two; slot 1's carries sound"
        );
    }
}
