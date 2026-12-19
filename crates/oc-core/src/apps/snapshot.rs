//! The patch playing, written down and put back (journal/D-060): every
//! slot's applet, routes, inputs, settings, assignments and own state, then
//! the module's clock and cells, as a stream of small values
//! ([`crate::patch`]).
//!
//! The layout, after the format byte, the name and the slot with the focus,
//! for each of the [`MAX_INSTANCES`] slots: the applet's [`NameKey`]; its
//! output ports and their jacks; its input ports and their sources; its
//! settings and their values; its assignments other than [`Assign::NONE`];
//! its own state. A list is its count, then its entries.
//!
//! Then the settings of the clock, and a list of the cells other than as they
//! start, each its number and its settings (journal/D-new-shared-sources). A
//! patch of [`FORMAT_PORTS_SET`] ends with the slots, and until [`FORMAT`] an
//! assignment held another shaping ([`ShapedEntry`]).

use super::{AppHost, AppId, InputSource, MAX_INSTANCES, STATE_MAX};
use crate::apps::param::ParamValue;
use crate::modulation::ops::Shaping;
use crate::modulation::pool::Owner;
use crate::modulation::slots::slot_of;
use crate::modulation::{Assign, Effect, Source};
use crate::patch::record::{self, Record as _};
use crate::patch::{
    FORMAT, FORMAT_PORTS_SET, List, Malformed, NameKey, Overflow, PatchName, Reader, Restored,
    Writer, reads,
};
use crate::platform::CvChannel;
use crate::shared::cell::{CellId, CellLine, CellSettings};
use crate::shared::clock::ClockSettings;
use serde::{Deserialize, Serialize};

/// An output port and the jack it goes to.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
struct OutputEntry {
    port: NameKey,
    jack: Option<CvChannel>,
}

/// An input port and what it reads.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
struct InputEntry {
    port: NameKey,
    source: InputSource,
}

/// A setting and its value.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
struct ParamEntry {
    param: NameKey,
    value: ParamValue,
}

/// A setting and the input it takes.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
struct AssignEntry {
    param: NameKey,
    assign: Assign,
}

/// A setting and the input it takes, before its signal went through
/// operations.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
struct ShapedEntry {
    param: NameKey,
    input: Option<Source>,
    effect: Effect,
    shaping: Shaping,
}

/// The assignments of a slot, in the layout of their patch's format.
#[derive(Debug, Clone, Copy)]
enum AssignList<'a> {
    /// [`FORMAT`]'s.
    Now(List<'a, AssignEntry>),
    /// As in [`FORMAT_SHAPED`], and whether a port in it always set its
    /// parameter to the level it carried, whatever else the assignment held
    /// ([`FORMAT_PORTS_SET`]).
    Shaped(List<'a, ShapedEntry>, bool),
}

impl<'a> AssignList<'a> {
    /// The next list of `reader`, of a patch of `format`.
    fn read(reader: &mut Reader<'a>, format: u8) -> Result<Self, Malformed> {
        Ok(if format == FORMAT {
            Self::Now(reader.take_list()?)
        } else {
            Self::Shaped(reader.take_list()?, format == FORMAT_PORTS_SET)
        })
    }

    /// Gives each to `take`, as it is meant now.
    fn for_each(&self, mut take: impl FnMut(AssignEntry)) {
        match self {
            Self::Now(list) => list.iter().for_each(take),
            Self::Shaped(list, ports_set) => list.iter().for_each(|entry| {
                let bare = Assign::starting(entry.input);
                let assign = match entry.input {
                    Some(Source::Lane { .. }) if *ports_set => bare,
                    _ => Assign {
                        effect: entry.effect,
                        ops: entry.shaping.ops(),
                        ..bare
                    },
                };
                take(AssignEntry {
                    param: entry.param,
                    assign,
                });
            }),
        }
    }
}

/// One slot of a patch, read and checked, its lists walked as often as the
/// load needs.
#[derive(Debug, Clone, Copy)]
struct SlotView<'a> {
    app: NameKey,
    outputs: List<'a, OutputEntry>,
    inputs: List<'a, InputEntry>,
    params: List<'a, ParamEntry>,
    assigns: AssignList<'a>,
    state: &'a [u8],
}

impl<'a> SlotView<'a> {
    /// The next slot of `reader`, of a patch of `format`.
    fn read(reader: &mut Reader<'a>, format: u8) -> Result<Self, Malformed> {
        Ok(Self {
            app: reader.take()?,
            outputs: reader.take_list()?,
            inputs: reader.take_list()?,
            params: reader.take_list()?,
            assigns: AssignList::read(reader, format)?,
            state: reader.take_bytes()?,
        })
    }
}

/// The module's clock and cells of a patch, their records found but not read.
#[derive(Debug, Clone, Copy)]
struct SharedView<'a> {
    /// The clock's, `None` for a patch that ends with the slots.
    clock: Option<&'a [u8]>,
    cells: Reader<'a>,
    count: u8,
}

impl<'a> SharedView<'a> {
    /// What is left of `reader` after the slots.
    fn read(reader: &mut Reader<'a>) -> Result<Self, Malformed> {
        if reader.is_empty() {
            return Ok(Self {
                clock: None,
                cells: *reader,
                count: 0,
            });
        }
        let clock = Some(reader.take_bytes()?);
        let count = reader.take()?;
        let cells = *reader;
        for _ in 0..count {
            Self::next_cell(reader)?;
        }
        Ok(Self {
            clock,
            cells,
            count,
        })
    }

    /// The next cell of `reader` and its record.
    fn next_cell(reader: &mut Reader<'a>) -> Result<(CellId, &'a [u8]), Malformed> {
        Ok((reader.take()?, reader.take_bytes()?))
    }

    /// Each cell and its record.
    fn cells(&self) -> impl Iterator<Item = (CellId, &'a [u8])> + use<'a> {
        let mut reader = self.cells;
        (0..self.count).filter_map(move |_| Self::next_cell(&mut reader).ok())
    }
}

/// Counts the entries a list writes into the byte kept for them.
struct Counted {
    at: usize,
    count: u8,
}

impl Counted {
    /// A list starting at the writer's end.
    fn start(writer: &mut Writer<'_>) -> Result<Self, Overflow> {
        Ok(Self {
            at: writer.reserve_count()?,
            count: 0,
        })
    }

    /// Writes `entry` and counts it.
    fn put<T: serde::Serialize>(
        &mut self,
        writer: &mut Writer<'_>,
        entry: &T,
    ) -> Result<(), Overflow> {
        self.count = self.count.checked_add(1).ok_or(Overflow)?;
        writer.put(entry)
    }

    /// Writes the count.
    fn finish(self, writer: &mut Writer<'_>) {
        writer.fill_count(self.at, self.count);
    }
}

/// The kind of applet whose name has the key `key`.
fn app_of(key: NameKey) -> Option<AppId> {
    AppId::ALL
        .into_iter()
        .find(|id| NameKey::of(id.name()) == key)
}

impl AppHost {
    /// Writes the patch playing, named `name`, into `out`: how many bytes
    /// it took. The live applets, not the copy a freeze edits.
    ///
    /// # Errors
    ///
    /// [`Overflow`] when it does not fit `out`.
    pub fn capture(&self, name: &PatchName, out: &mut [u8]) -> Result<usize, Overflow> {
        let mut writer = Writer::new(out);
        writer.put(&FORMAT)?;
        writer.put(name)?;
        writer.put(&u8::try_from(self.focus).map_err(|_| Overflow)?)?;
        for position in 0..MAX_INSTANCES {
            self.capture_slot(position, &mut writer)?;
        }
        self.capture_shared(&mut writer)?;
        Ok(writer.used())
    }

    /// Writes the module's clock and the cells that are not as they start.
    fn capture_shared(&self, writer: &mut Writer<'_>) -> Result<(), Overflow> {
        record::put(writer, self.clock().settings())?;
        let mut cells = Counted::start(writer)?;
        for cell in CellId::ALL {
            let settings = self.cells().settings(cell);
            if *settings != CellSettings::DEFAULT {
                cells.put(writer, &cell)?;
                record::put(writer, settings)?;
            }
        }
        cells.finish(writer);
        Ok(())
    }

    /// Writes the slot at `position`.
    fn capture_slot(&self, position: usize, writer: &mut Writer<'_>) -> Result<(), Overflow> {
        let slot = &self.slots[position];
        let app = slot.instance.app();
        writer.put(&NameKey::of(app.name()))?;

        let mut outputs = Counted::start(writer)?;
        for (lane, port) in app.output_ports().iter().enumerate() {
            let entry = OutputEntry {
                port: NameKey::of(port.name()),
                jack: slot.route.output(lane),
            };
            outputs.put(writer, &entry)?;
        }
        outputs.finish(writer);

        let mut inputs = Counted::start(writer)?;
        for port in app.input_ports() {
            if let Some(source) = slot.inputs.source(port.kind, port.lane) {
                let entry = InputEntry {
                    port: NameKey::of(port.name),
                    source,
                };
                inputs.put(writer, &entry)?;
            }
        }
        inputs.finish(writer);

        let specs = app.param_specs();
        let mut params = Counted::start(writer)?;
        for (index, spec) in specs.iter().enumerate() {
            if let Some(value) = app.get(index) {
                let entry = ParamEntry {
                    param: NameKey::of(spec.name),
                    value,
                };
                params.put(writer, &entry)?;
            }
        }
        params.finish(writer);

        let mut assigns = Counted::start(writer)?;
        for (index, spec) in specs.iter().enumerate() {
            if let Some(assign) = self.assign(position, index)
                && assign != Assign::NONE
            {
                let entry = AssignEntry {
                    param: NameKey::of(spec.name),
                    assign,
                };
                assigns.put(writer, &entry)?;
            }
        }
        assigns.finish(writer);

        let mut state = [0_u8; STATE_MAX];
        let len = app.save_state(&mut state).unwrap_or(0);
        writer.put_bytes(state.get(..len).ok_or(Overflow)?)
    }

    /// Puts the module back as it starts without a patch: every slot
    /// empty, the focus on the first, a freeze dropped (journal/D-060,
    /// revisions of 2026-12-05 and 2026-12-06). The stored patches are not
    /// touched.
    pub fn reset_patch(&mut self) {
        self.edited = None;
        self.assigns.clear(Owner::EDITED);
        self.long_right = false;
        self.apply_on_release = false;
        for position in 0..MAX_INSTANCES {
            self.select_at(position, AppId::Nothing);
        }
        self.focus = 0;
        self.reset_shared();
    }

    /// Puts the patch in `bytes` in the place of the one playing, in the
    /// order the probe's file loads (journal/D-050): every applet first,
    /// every output freed and then routed, the settings twice round for
    /// the bounds one sets for another, the inputs and assignments once
    /// every applet is there to be read, the own states, the focus. The
    /// clock and the cells come last where the file sets them before the
    /// routes, which changes nothing: each is restored as it was saved,
    /// whatever the others hold. A name
    /// this firmware no longer knows is passed over and counted. The
    /// calibration and the module's settings are not a patch's.
    ///
    /// # Errors
    ///
    /// [`Malformed`] for bytes that are not a patch of a format this firmware
    /// [`reads`]; nothing has changed then.
    pub fn restore(&mut self, bytes: &[u8]) -> Result<Restored, Malformed> {
        let mut reader = Reader::new(bytes);
        let format = reader.take::<u8>()?;
        if !reads(format) {
            return Err(Malformed);
        }
        let _name: PatchName = reader.take()?;
        let focus = usize::from(reader.take::<u8>()?);
        // Every slot read and checked before anything changes.
        let first = SlotView::read(&mut reader, format)?;
        let mut views = [first; MAX_INSTANCES];
        for view in views.iter_mut().skip(1) {
            *view = SlotView::read(&mut reader, format)?;
        }
        // Nothing is left of a patch of `FORMAT_PORTS_SET`.
        let shared = SharedView::read(&mut reader)?;
        let mut skipped = 0;

        // A freeze edits an applet about to go.
        self.edited = None;
        self.assigns.clear(Owner::EDITED);
        self.long_right = false;
        self.apply_on_release = false;

        for (position, view) in views.iter().enumerate() {
            let id = app_of(view.app).unwrap_or_else(|| {
                skipped += 1;
                AppId::Nothing
            });
            // A fresh applet even of the same kind: nothing of the one
            // playing is kept.
            self.select_at(position, AppId::Nothing);
            self.select_at(position, id);
        }
        self.reset_shared();
        for position in 0..MAX_INSTANCES {
            let ports = self.slots[position].instance.app().output_ports().len();
            for port in 0..ports {
                let _ = self.set_route(position, port, None);
            }
        }
        for (position, view) in views.iter().enumerate() {
            skipped += self.restore_outputs(position, view);
        }
        for round in 0..2 {
            for (position, view) in views.iter().enumerate() {
                let refused = self.restore_params(position, view);
                if round == 1 {
                    skipped += refused;
                }
            }
        }
        for (position, view) in views.iter().enumerate() {
            skipped += self.restore_inputs(position, view);
            skipped += self.restore_assigns(position, view);
        }
        skipped += self.restore_shared(&shared);
        for (position, view) in views.iter().enumerate() {
            if !view.state.is_empty()
                && self.slots[position]
                    .instance
                    .app_mut()
                    .load_state(view.state)
                    .is_err()
            {
                skipped += 1;
            }
        }
        if !self.set_focus(focus) {
            self.focus = 0;
        }
        Ok(Restored { skipped })
    }

    /// Sets the module's clock and cells: how many it passed over, or links
    /// it let go of.
    fn restore_shared(&mut self, view: &SharedView<'_>) -> usize {
        let mut skipped = 0;
        if let Some(record) = view.clock {
            skipped +=
                ClockSettings::from_record(record).map_or(1, |clock| self.restore_clock(clock));
        }
        for (cell, record) in view.cells() {
            skipped += CellSettings::from_record(record)
                .map_or(1, |settings| self.restore_cell(cell, settings));
        }
        skipped
    }

    /// Sets the clock to `settings`, a source no module has unplugged.
    fn restore_clock(&mut self, mut settings: ClockSettings) -> usize {
        let mut lost = 0;
        for source in [&mut settings.source, &mut settings.reset] {
            if source.is_clock() || !self.may_hold(CellLine::In, *source) {
                *source = InputSource::Off;
                lost += 1;
            }
        }
        if !settings.in_range() {
            return lost + 1;
        }
        self.clock.set(settings);
        lost
    }

    /// Sets `cell` to `settings`, a source no module has unplugged, which
    /// only counts if its kind reads it.
    fn restore_cell(&mut self, cell: CellId, mut settings: CellSettings) -> usize {
        let mut lost = 0;
        let lines = settings.lines();
        for (line, source) in [
            (CellLine::In, &mut settings.input),
            (CellLine::Reset, &mut settings.reset),
            (CellLine::Source, &mut settings.signal),
        ] {
            if !self.may_hold(line, *source) {
                lost += usize::from(lines.contains(&line));
                *source = InputSource::Off;
            }
        }
        if !cell.is_known() || !settings.in_range() {
            return lost + 1;
        }
        self.cells.set(cell, settings);
        lost
    }

    /// Whether setting `line` of a shared source may hold `source`: one it
    /// could be given, or a port that is gone, or carries sound since: the
    /// link stays and reads 0 V, as an assignment's does (journal/D-048).
    fn may_hold(&self, line: CellLine, source: InputSource) -> bool {
        match source {
            InputSource::Lane { slot, port } => {
                InputSource::lane(usize::from(slot), usize::from(port)).is_some()
            }
            source => self.may_read(line, source),
        }
    }

    /// Routes the output ports of the slot at `position`: how many entries
    /// it passed over.
    fn restore_outputs(&mut self, position: usize, view: &SlotView<'_>) -> usize {
        let ports = self.slots[position].instance.app().output_ports();
        let mut skipped = 0;
        for entry in view.outputs.iter() {
            let routed = ports
                .iter()
                .position(|port| NameKey::of(port.name()) == entry.port)
                .is_some_and(|port| self.set_route(position, port, entry.jack).is_ok());
            if !routed {
                skipped += 1;
            }
        }
        skipped
    }

    /// Sets the settings of the slot at `position`: how many it passed over.
    fn restore_params(&mut self, position: usize, view: &SlotView<'_>) -> usize {
        let app = self.slots[position].instance.app_mut();
        let specs = app.param_specs();
        let mut skipped = 0;
        for entry in view.params.iter() {
            let set = specs
                .iter()
                .position(|spec| NameKey::of(spec.name) == entry.param)
                .is_some_and(|index| app.set(index, entry.value).is_ok());
            if !set {
                skipped += 1;
            }
        }
        skipped
    }

    /// Plugs the input ports of the slot at `position`: how many entries it
    /// passed over.
    fn restore_inputs(&mut self, position: usize, view: &SlotView<'_>) -> usize {
        let ports = self.slots[position].instance.app().input_ports();
        let mut skipped = 0;
        for entry in view.inputs.iter() {
            let plugged = ports
                .iter()
                .position(|port| NameKey::of(port.name) == entry.port)
                .is_some_and(|port| self.set_input(position, port, entry.source).is_ok());
            if !plugged {
                skipped += 1;
            }
        }
        skipped
    }

    /// Gives the settings of the slot at `position` their inputs: how many it
    /// passed over.
    fn restore_assigns(&mut self, position: usize, view: &SlotView<'_>) -> usize {
        let specs = self.slots[position].instance.app().param_specs();
        let mut skipped = 0;
        view.assigns.for_each(|entry| {
            let set = specs
                .iter()
                .position(|spec| NameKey::of(spec.name) == entry.param)
                .filter(|&index| slot_of(specs, index).is_some())
                .is_some_and(|index| self.set_assign(position, index, entry.assign).is_ok());
            if !set {
                skipped += 1;
            }
        });
        skipped
    }
}
