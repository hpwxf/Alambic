//! The links of one slot to the others (journal/D-048, revision
//! R5): what the others read of its ports, and what it reads of
//! theirs, through an input port or an assignment. What the page `REPLACE`
//! lists before the menu replaces the slot's applet, and what it unplugs
//! when asked ([`crate::replace`]).

use super::{AppHost, InputKind, InputSource, MAX_INSTANCES, Rest, owner_at};
use crate::modulation::Source;
use crate::modulation::slots::slot_of;

/// One end of a link, on the instance it belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    /// Output port `n`, which the other end reads.
    Port(usize),
    /// Input port `n`, which reads the other end.
    Input(usize),
    /// Parameter `n`, whose assignment reads the other end.
    Param(usize),
}

impl End {
    /// Whether it is an output port: a link whose own end is one goes out
    /// of the slot.
    #[must_use]
    pub const fn is_port(self) -> bool {
        matches!(self, Self::Port(_))
    }

    /// Its name on the instance in `position` of `host`, `--` for one the
    /// instance does not have: a link left by an applet with more ports
    /// reads a port that no longer exists (journal/D-048).
    #[must_use]
    pub fn name(self, host: &AppHost, position: usize) -> &'static str {
        let Some(app) = host.at(position) else {
            return "--";
        };
        let name = match self {
            Self::Port(index) => app.output_ports().get(index).map(|port| port.name),
            Self::Input(index) => app.input_ports().get(index).map(|port| port.name),
            Self::Param(index) => app.param_specs().get(index).map(|spec| spec.name),
        };
        name.unwrap_or("--")
    }
}

/// A link between a slot and another: one reads a port of the other.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Wire {
    /// The other instance's slot.
    pub other: usize,
    /// The slot's own end: an output port the other reads, or an input
    /// port or a parameter that reads the other.
    pub own: End,
    /// The other's end.
    pub theirs: End,
}

impl AppHost {
    /// Every link of the slot at `position` to another: slot by slot, what
    /// the other reads of it, then what it reads of the other; through the
    /// input ports first, a trigger port at `OFF` that follows another
    /// lane listed with the source it follows, then the assignments. Computed, not kept: the
    /// links change with every route and assignment.
    pub fn wires(&self, position: usize) -> impl Iterator<Item = Wire> + '_ {
        (0..MAX_INSTANCES)
            .filter(move |&other| other != position && position < MAX_INSTANCES)
            .flat_map(move |other| {
                let feeds = self.reads(other, position).map(move |(theirs, port)| Wire {
                    other,
                    own: End::Port(port),
                    theirs,
                });
                let reads = self.reads(position, other).map(move |(own, port)| Wire {
                    other,
                    own,
                    theirs: End::Port(port),
                });
                feeds.chain(reads)
            })
    }

    /// What the instance at `reader` reads of the ports of the one at
    /// `source`: its end, and the port's rank.
    fn reads(&self, reader: usize, source: usize) -> impl Iterator<Item = (End, usize)> + '_ {
        let slot = &self.slots[reader];
        let app = slot.instance.app();
        let inputs = slot.inputs;
        let read = move |from: Option<(u8, u8)>| {
            from.filter(|&(slot, _)| usize::from(slot) == source)
                .map(|(_, port)| usize::from(port))
        };
        let ports = app
            .input_ports()
            .iter()
            .enumerate()
            .filter_map(move |(index, spec)| {
                // A trigger port at `OFF` that follows another lane reads
                // that lane's source (journal/D-046).
                let source = match (inputs.source(spec.kind, spec.lane)?, spec.kind) {
                    (InputSource::Off, InputKind::Trigger) => match inputs.rest(spec.lane) {
                        Rest::Follows(lane) => inputs.source(spec.kind, usize::from(lane))?,
                        Rest::Low | Rest::High => InputSource::Off,
                    },
                    (source, _) => source,
                };
                let from = match source {
                    InputSource::Lane { slot, port } => Some((slot, port)),
                    InputSource::Jack(_) | InputSource::Off => None,
                };
                read(from).map(|port| (End::Input(index), port))
            });
        let specs = app.param_specs();
        let owner = owner_at(reader);
        let params = (0..specs.len()).filter_map(move |index| {
            let from = match self.assigns.get(owner, slot_of(specs, index)?).input? {
                Source::Lane { slot, port } => Some((slot, port)),
                Source::Jack(_) => None,
            };
            read(from).map(|port| (End::Param(index), port))
        });
        ports.chain(params)
    }

    /// Unplugs every link the others have to the ports of the slot at
    /// `position`: their input ports reading one go to `OFF`, their
    /// assignments reading one go back to none. What the slot reads itself,
    /// its own ports included, is not this call's: replacing its applet
    /// drops it.
    pub fn unplug(&mut self, position: usize) {
        for other in (0..MAX_INSTANCES).filter(|&other| other != position) {
            let ports = self.slots[other].instance.app().input_ports();
            for (index, spec) in ports.iter().enumerate() {
                let inputs = self.slots[other].inputs;
                if let Some(InputSource::Lane { slot, .. }) = inputs.source(spec.kind, spec.lane)
                    && usize::from(slot) == position
                {
                    let _ = self.set_input(other, index, InputSource::Off);
                }
            }
        }
        self.assigns.unplug(position);
    }
}
