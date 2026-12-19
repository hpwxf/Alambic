//! The patch playing, written down and put back (journal/D-060): every
//! slot's applet, routes, inputs, settings, assignments and own state, as a
//! stream of small values ([`crate::patch`]).
//!
//! The layout, after the format byte, the name and the slot with the focus,
//! for each of the [`MAX_INSTANCES`] slots: the applet's [`NameKey`]; its
//! output ports and their jacks; its input ports and their sources; its
//! settings and their values; its assignments other than [`Assign::NONE`];
//! its own state. A list is its count, then its entries. A patch of
//! [`FORMAT_PORTS_SET`] has the same layout.

use super::{AppHost, AppId, InputSource, MAX_INSTANCES, STATE_MAX, owner_at};
use crate::apps::param::ParamValue;
use crate::modulation::pool::Owner;
use crate::modulation::slots::slot_of;
use crate::modulation::{Assign, Source};
use crate::patch::{
    FORMAT, FORMAT_PORTS_SET, List, Malformed, NameKey, Overflow, PatchName, Reader, Restored,
    Writer, reads,
};
use crate::platform::CvChannel;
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

/// One slot of a patch, read and checked, its lists walked as often as the
/// load needs.
#[derive(Debug, Clone, Copy)]
struct SlotView<'a> {
    app: NameKey,
    outputs: List<'a, OutputEntry>,
    inputs: List<'a, InputEntry>,
    params: List<'a, ParamEntry>,
    assigns: List<'a, AssignEntry>,
    state: &'a [u8],
}

impl<'a> SlotView<'a> {
    /// The next slot of `reader`.
    fn read(reader: &mut Reader<'a>) -> Result<Self, Malformed> {
        Ok(Self {
            app: reader.take()?,
            outputs: reader.take_list()?,
            inputs: reader.take_list()?,
            params: reader.take_list()?,
            assigns: reader.take_list()?,
            state: reader.take_bytes()?,
        })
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

/// `assign` as a patch of `format` means it: in [`FORMAT_PORTS_SET`], a port
/// set its parameter whatever else the assignment held.
const fn as_meant(assign: Assign, format: u8) -> Assign {
    match assign.input {
        Some(Source::Lane { .. }) if format == FORMAT_PORTS_SET => Assign::starting(assign.input),
        _ => assign,
    }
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
        Ok(writer.used())
    }

    /// Writes the slot at `position`.
    fn capture_slot(&self, position: usize, writer: &mut Writer<'_>) -> Result<(), Overflow> {
        let slot = &self.slots[position];
        let app = slot.instance.app();
        writer.put(&NameKey::of(app.name()))?;

        let mut outputs = Counted::start(writer)?;
        for (lane, port) in app.output_ports().iter().enumerate() {
            let entry = OutputEntry {
                port: NameKey::of(port.name),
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
    /// every applet is there to be read, the own states, the focus. A name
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
        let first = SlotView::read(&mut reader)?;
        let mut views = [first; MAX_INSTANCES];
        for view in views.iter_mut().skip(1) {
            *view = SlotView::read(&mut reader)?;
        }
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
            self.assigns.clear(owner_at(position));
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
            skipped += self.restore_assigns(position, view, format);
        }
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

    /// Routes the output ports of the slot at `position`: how many entries
    /// it passed over.
    fn restore_outputs(&mut self, position: usize, view: &SlotView<'_>) -> usize {
        let ports = self.slots[position].instance.app().output_ports();
        let mut skipped = 0;
        for entry in view.outputs.iter() {
            let routed = ports
                .iter()
                .position(|port| NameKey::of(port.name) == entry.port)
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

    /// Gives the settings of the slot at `position` their inputs, as a patch
    /// of `format` means them: how many it passed over.
    fn restore_assigns(&mut self, position: usize, view: &SlotView<'_>, format: u8) -> usize {
        let specs = self.slots[position].instance.app().param_specs();
        let mut skipped = 0;
        for entry in view.assigns.iter() {
            let set = specs
                .iter()
                .position(|spec| NameKey::of(spec.name) == entry.param)
                .filter(|&index| slot_of(specs, index).is_some())
                .is_some_and(|index| {
                    let assign = as_meant(entry.assign, format);
                    self.set_assign(position, index, assign).is_ok()
                });
            if !set {
                skipped += 1;
            }
        }
        skipped
    }
}
