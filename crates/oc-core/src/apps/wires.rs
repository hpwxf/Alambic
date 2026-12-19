//! The links of one slot to the others (journal/D-048, revision R5): what
//! the others and the module's shared sources read of its ports, and what it
//! reads of the others', through an input port or an assignment. What the
//! page `REPLACE` lists before the menu replaces the slot's applet, and what
//! it unplugs when asked ([`crate::replace`]).

use super::{AppHost, InputKind, InputSource, MAX_INSTANCES, Rest, owner_at};
use crate::modulation::Source;
use crate::modulation::slots::slot_of;
use crate::shared::SharedId;
use crate::shared::cell::CellId;
use crate::shared::page::ClockLine;

/// One end of a link, on the instance it belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    /// Output port `n`, which the other end reads.
    Port(usize),
    /// Input port `n`, which reads the other end.
    Input(usize),
    /// Parameter `n`, whose assignment reads the other end.
    Param(usize),
    /// The setting of a shared source that reads the other end, by its name.
    Setting(&'static str),
}

/// Who is at the other end of a slot's link.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Other {
    /// The instance in this slot.
    Slot(usize),
    /// A shared source of the module (journal/D-new-shared-sources).
    Shared(SharedId),
}

impl End {
    /// Whether it is an output port: a link whose own end is one goes out
    /// of the slot.
    #[must_use]
    pub const fn is_port(self) -> bool {
        matches!(self, Self::Port(_))
    }

    /// Its name on `other` of `host`, `--` for one the instance does not
    /// have: a link left by an applet with more ports reads a port that no
    /// longer exists (journal/D-048).
    #[must_use]
    pub fn name(self, host: &AppHost, other: Other) -> &'static str {
        let app = match other {
            Other::Slot(position) => host.at(position),
            Other::Shared(_) => None,
        };
        let Some(app) = app else {
            return match self {
                Self::Setting(name) => name,
                _ => "--",
            };
        };
        let name = match self {
            Self::Setting(name) => Some(name),
            Self::Port(index) => app.output_ports().get(index).map(|port| port.name),
            Self::Input(index) => app.input_ports().get(index).map(|port| port.name),
            Self::Param(index) => app.param_specs().get(index).map(|spec| spec.name),
        };
        name.unwrap_or("--")
    }
}

/// A link between a slot and another, or a shared source: one reads a port
/// of the other.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Wire {
    /// The other instance, or the shared source.
    pub other: Other,
    /// The slot's own end: an output port the other reads, or an input
    /// port or a parameter that reads the other.
    pub own: End,
    /// The other's end.
    pub theirs: End,
}

/// The links of a slot ([`AppHost::wires`]), found one at a time.
///
/// Every candidate is looked at in turn rather than through chained
/// iterators: the page `REPLACE` walks the links four ways, and each would
/// hold a copy of the whole chain, 7 KiB of the module's ITCM in all.
#[derive(Debug, Clone)]
pub struct Wires<'a> {
    host: &'a AppHost,
    /// The slot whose links they are.
    position: usize,
    /// The other looked at: a slot, then the module's shared sources past the
    /// last.
    other: usize,
    /// Whether what `position` reads of the other is looked at, after what
    /// the other reads of it.
    own: bool,
    /// The candidate looked at next among what the reader can read with.
    at: usize,
}

impl Iterator for Wires<'_> {
    type Item = Wire;

    #[inline(never)]
    fn next(&mut self) -> Option<Wire> {
        while self.position < MAX_INSTANCES && self.other < MAX_INSTANCES + SharedId::COUNT {
            let shared = self
                .other
                .checked_sub(MAX_INSTANCES)
                .and_then(SharedId::new);
            let (reader, source) = if self.own {
                (self.position, self.other)
            } else {
                (self.other, self.position)
            };
            let read = match shared {
                // What it reads of a shared source stays when its applet goes.
                Some(_) if self.own => None,
                Some(source) => self.host.shared_reads(source, self.at),
                // A link to itself goes with the applet.
                None if self.other == self.position => None,
                None => self.host.reads(reader, self.at),
            };
            let Some((end, from)) = read else {
                self.at = 0;
                self.other += usize::from(self.own);
                self.own = !self.own;
                continue;
            };
            self.at += 1;
            if let Some((slot, port)) = from
                && usize::from(slot) == source
            {
                let port = End::Port(usize::from(port));
                let (own, theirs) = if self.own { (end, port) } else { (port, end) };
                let other = shared.map_or(Other::Slot(self.other), Other::Shared);
                return Some(Wire { other, own, theirs });
            }
        }
        None
    }
}

/// What a reader may read with, and the slot and port it then reads, if one.
type Read = (End, Option<(u8, u8)>);

impl AppHost {
    /// Every link of the slot at `position` to another: slot by slot, what
    /// the other reads of it, then what it reads of the other; through the
    /// input ports first, a trigger port at `OFF` that follows another
    /// lane listed with the source it follows, then the assignments; last,
    /// what the module's clock and its cells read of it. Computed, not kept: the links
    /// change with every route and assignment.
    #[must_use]
    pub const fn wires(&self, position: usize) -> Wires<'_> {
        Wires {
            host: self,
            position,
            other: 0,
            own: false,
            at: 0,
        }
    }

    /// The `at`th setting the shared source `id` can read a port with,
    /// `None` past the last.
    fn shared_reads(&self, id: SharedId, at: usize) -> Option<Read> {
        let (source, label) = match id {
            SharedId::Clock => {
                let settings = self.clock().settings();
                match at {
                    0 => (Some(settings.source), ClockLine::Source.label()),
                    1 => (Some(settings.reset), ClockLine::Reset.label()),
                    _ => return None,
                }
            }
            SharedId::Cell(cell) => {
                let settings = self.cells().settings(cell);
                // A line its kind has not reads nothing.
                let line = *settings.lines().get(at)?;
                (settings.source(line), line.label())
            }
        };
        let from = source.and_then(InputSource::lane_read);
        Some((End::Setting(label), from))
    }

    /// The `at`th of the input ports then the parameters of the instance at
    /// `reader`, `None` past the last.
    fn reads(&self, reader: usize, at: usize) -> Option<Read> {
        let slot = &self.slots[reader];
        let app = slot.instance.app();
        let ports = app.input_ports();
        if let Some(spec) = ports.get(at) {
            let inputs = slot.inputs;
            let source = inputs.source(spec.kind, spec.lane);
            // A trigger port at `OFF` that follows another lane reads that
            // lane's source (journal/D-046).
            let source = match (source, spec.kind, inputs.rest(spec.lane)) {
                (Some(InputSource::Off), InputKind::Trigger, Rest::Follows(lane)) => {
                    inputs.source(spec.kind, usize::from(lane))
                }
                _ => source,
            };
            return Some((End::Input(at), source.and_then(InputSource::lane_read)));
        }
        let index = at - ports.len();
        let specs = app.param_specs();
        specs.get(index)?;
        let input =
            slot_of(specs, index).and_then(|rank| self.assigns.get(owner_at(reader), rank).input);
        let from = match input {
            Some(Source::Lane { slot, port }) => Some((slot, port)),
            Some(Source::Jack(_) | Source::Global(_)) | None => None,
        };
        Some((End::Param(index), from))
    }

    /// Unplugs every link the others have to the ports of the slot at
    /// `position`: their input ports reading one go to `OFF`, their
    /// assignments reading one go back to none; the module's clock goes back
    /// to its own tempo, or to no reset, a cell to no trigger or no source.
    /// What the slot reads itself, its own ports included, is not this call's:
    /// replacing its applet drops it.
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
        let unplugged = |source: &mut InputSource| {
            if matches!(source, InputSource::Lane { slot, .. } if usize::from(*slot) == position) {
                *source = InputSource::Off;
            }
        };
        let mut clock = *self.clock().settings();
        unplugged(&mut clock.source);
        unplugged(&mut clock.reset);
        if clock != *self.clock().settings() {
            let _ = self.set_clock(clock);
        }
        for cell in CellId::ALL {
            let mut settings = *self.cells().settings(cell);
            unplugged(&mut settings.input);
            unplugged(&mut settings.reset);
            unplugged(&mut settings.signal);
            if settings != *self.cells().settings(cell) {
                let _ = self.set_cell(cell, settings);
            }
        }
    }
}
