//! The module's patch in a file (journal/D-050): which applet runs in each
//! slot, where its ports go, its settings, its CV inputs and what it keeps
//! beside them, then the module's clock and cells
//! (journal/D-074), read through the probe and written back the
//! same way.
//!
//! Everything is keyed by name and written as the probe writes it (`"16"`,
//! `"MAJOR"`, `"1:THRU"`, `"x0.50"`), so that a person can read and edit the
//! file and a setting added to an applet does not shift the others. The
//! calibration and the system settings are never part of it.

use std::collections::BTreeMap;
use std::fmt::{self, Write as _};
use std::io::{Read, Write};

use oc_core::apps::AppId;
use oc_core::apps::melody::sequence::{MAX_STEPS, Steps};
use oc_core::formats::v0_8::Shaping;
use oc_core::modulation::Assign;
use oc_core::modulation::ops::MAX_OPS;
use oc_core::shared::cell::{CellId, CellKind, CellLine};
use oc_protocol::{CellSettings, ClockSettings, Error, Target};
use serde::{Deserialize, Serialize};

use crate::apps::{
    PortNames, edit_text, find_app, fixed, input_source_text, op_text, parse_input_field,
    parse_input_source, parse_op, parse_output, parse_value, source_text,
};
use crate::client::{AppEntry, CellEntry, Client, InstanceEntry, ProbeError, SpecEntry};
use crate::shared::{
    Field, cell_fields, cell_named, clock_fields, rank, set_cell_fields, set_clock_fields,
};

/// The version of the file's layout, raised on a change a reader of the
/// last one would misread.
pub const FORMAT: u32 = 3;

/// The layout before, in which an input had a scale, a shift and two bounds
/// in place of its operations: still read ([`AssignPatch::shaping`],
/// journal/D-050).
#[cfg(feature = "file")]
const FORMAT_SHAPED: u32 = 2;

/// The layout before that one, in which a port always set its parameter to
/// the level it carried, whatever the other fields of its input said: still
/// read, and brought up to [`FORMAT`] ([`Patch::from_toml`], journal/D-050).
#[cfg(feature = "file")]
const FORMAT_PORTS_SET: u32 = 1;

/// The applets' slots, as the file numbers them, from 1.
const SLOTS: u8 = 4;

/// The jacks an output port goes to, by their index.
const OUTPUT_NAMES: [&str; 4] = ["A", "B", "C", "D"];

/// The name of the applet whose own state this file writes as steps.
const MELODY: &str = "MELODY";

/// The whole patch.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Patch {
    /// The file's layout, [`FORMAT`].
    pub format: u32,
    /// The slot shown, from 1.
    pub focus: u8,
    /// The module's clock, each setting by the name its page gives it; one
    /// left out, or the whole, is as the module starts.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub clock: BTreeMap<String, String>,
    /// Each of the module's cells in use; the others are free. `[[global]]`
    /// was their tables' name before (journal/D-050, R9),
    /// still read.
    #[serde(
        rename = "cells",
        alias = "global",
        default,
        skip_serializing_if = "Vec::is_empty"
    )]
    pub cells: Vec<CellPatch>,
    /// Each slot that runs an applet; the others are empty.
    #[serde(rename = "slot", default)]
    pub slots: Vec<SlotPatch>,
    /// What to say on loading of the tables of the file this tool does not
    /// know, most likely misspelt.
    #[serde(skip)]
    pub unknown: Vec<String>,
}

/// The tables and the values at the top of the file.
#[cfg(feature = "file")]
const TOP: [&str; 6] = ["format", "focus", "clock", "cells", "global", "slot"];

/// Those of a slot.
#[cfg(feature = "file")]
const IN_SLOT: [&str; 7] = [
    "slot", "app", "outputs", "inputs", "params", "assigns", "state",
];

/// One of the module's cells.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CellPatch {
    /// Which one, `G1` to `G12`.
    pub cell: String,
    /// Its settings, each by the name its page gives it, `KIND` among them;
    /// one left out is as a free cell keeps it.
    #[serde(flatten)]
    pub settings: BTreeMap<String, String>,
}

/// One slot and its applet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SlotPatch {
    /// The slot, from 1.
    pub slot: u8,
    /// The applet's name, as the app menu lists it.
    pub app: String,
    /// Each output port's jack, `A` to `D` or `OFF`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub outputs: BTreeMap<String, String>,
    /// What each input port reads: a jack, an applet's port, `OFF`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub inputs: BTreeMap<String, String>,
    /// Each parameter's value, as typed.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub params: BTreeMap<String, String>,
    /// Each assignable parameter's CV input; one left out has none.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub assigns: BTreeMap<String, AssignPatch>,
    /// What the applet keeps beside its parameters, if anything.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<StatePatch>,
}

/// A parameter's CV input.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AssignPatch {
    /// `--`, `CV1` to `CV4`, or an applet's port, `1:NOTE`.
    pub input: String,
    /// `SET`, `ADD` or `MULT`; `effect` in the layouts before.
    #[serde(alias = "effect")]
    pub mode: String,
    /// What its signal goes through, in order: `MULT 0.50`, `ADD +1.00`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ops: Vec<String>,
    /// The gain of the layouts before, `x1.00`, never written.
    #[serde(default, skip_serializing)]
    pub scale: Option<String>,
    /// Their offset, `+0.00V`.
    #[serde(default, skip_serializing)]
    pub shift: Option<String>,
    /// Their lower bound, `-10.0`.
    #[serde(default, skip_serializing)]
    pub min: Option<String>,
    /// Their upper bound, `+10.0`.
    #[serde(default, skip_serializing)]
    pub max: Option<String>,
}

impl AssignPatch {
    /// What the layouts before shaped the signal with, if anything of it is
    /// there.
    fn shaping(&self) -> Result<Option<Shaping>, String> {
        let fields = [&self.scale, &self.shift, &self.min, &self.max];
        if fields.iter().all(|field| field.is_none()) {
            return Ok(None);
        }
        let read = |name: &str, field: &Option<String>, neutral: i32, decimals: u8| {
            let Some(text) = field else {
                return Ok(neutral);
            };
            fixed(text.trim_matches(['x', 'X', 'v', 'V']), decimals)
                .ok_or_else(|| format!("{name}: {text} does not read"))
        };
        let neutral = Shaping::NONE;
        Ok(Some(Shaping {
            scale_percent: read("scale", &self.scale, neutral.scale_percent, 2)?,
            shift_mv: read("shift", &self.shift, neutral.shift_mv, 3)?,
            min_mv: read("min", &self.min, neutral.min_mv, 3)?,
            max_mv: read("max", &self.max, neutral.max_mv, 3)?,
        }))
    }
}

/// An applet's own state: `MELODY`'s steps, readable; any other's bytes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum StatePatch {
    /// `MELODY`'s steps: each one's place in the window, play rank and tie
    /// rank, as many as its loop can hold.
    Steps {
        /// Places, 0 to the window's top.
        places: Vec<u16>,
        /// Play ranks, against `DENSITY`.
        plays: Vec<u8>,
        /// Tie ranks, against `LEGATO`.
        ties: Vec<u8>,
    },
    /// Another applet's state, as the module serialised it.
    Bytes {
        /// In hexadecimal.
        hex: String,
    },
}

impl Patch {
    /// The patch of a module where nothing runs.
    #[must_use]
    pub const fn empty() -> Self {
        Self {
            format: FORMAT,
            focus: 1,
            clock: BTreeMap::new(),
            cells: Vec::new(),
            slots: Vec::new(),
            unknown: Vec::new(),
        }
    }

    /// The patch as TOML.
    ///
    /// # Errors
    ///
    /// What the TOML writer could not write.
    #[cfg(feature = "file")]
    pub fn to_toml(&self) -> Result<String, String> {
        toml::to_string(self).map_err(|error| error.to_string())
    }

    /// A patch read from TOML, brought up to [`FORMAT`] from the layout
    /// before.
    ///
    /// # Errors
    ///
    /// What does not read as a patch, a layout this tool does not know, or
    /// a slot named twice: which of the two the file meant cannot be told.
    #[cfg(feature = "file")]
    pub fn from_toml(text: &str) -> Result<Self, String> {
        let mut patch: Self = toml::from_str(text).map_err(|error| error.to_string())?;
        match patch.format {
            FORMAT | FORMAT_SHAPED => patch.format = FORMAT,
            FORMAT_PORTS_SET => patch.set_by_ports(),
            other => {
                return Err(format!(
                    "format {other} is not this tool's ({FORMAT_PORTS_SET} to {FORMAT})"
                ));
            }
        }
        patch.check()?;
        // Read again for the names alone: kept by `serde`, what it does not
        // know would cost every other error its line.
        let table: toml::Table = toml::from_str(text).map_err(|error| error.to_string())?;
        let unknown = |table: &toml::Table, known: &[&str]| -> Vec<String> {
            let names = table.keys().filter(|name| !known.contains(&name.as_str()));
            names.map(|name| format!("no table {name}")).collect()
        };
        patch.unknown = unknown(&table, &TOP);
        let slots = table.get("slot").and_then(toml::Value::as_array);
        let slots = slots
            .into_iter()
            .flatten()
            .filter_map(toml::Value::as_table);
        for (slot, table) in patch.slots.iter().zip(slots) {
            let said = unknown(table, &IN_SLOT).into_iter();
            let said = said.map(|what| format!("slot {}: {what}", slot.slot));
            patch.unknown.extend(said);
        }
        Ok(patch)
    }

    /// Brings a patch of [`FORMAT_PORTS_SET`] up to [`FORMAT`]: each input
    /// on an applet's port written as what it did, the level set as it
    /// came.
    #[cfg(feature = "file")]
    fn set_by_ports(&mut self) {
        let neutral = Assign::starting(oc_core::modulation::Source::lane(0, 0));
        let inputs = self
            .slots
            .iter_mut()
            .flat_map(|slot| slot.assigns.values_mut());
        for fields in inputs {
            // A port alone is named with its slot, `1:NOTE`.
            if fields.input.contains(':') {
                let input = std::mem::take(&mut fields.input);
                *fields = AssignPatch {
                    input,
                    ..assign_patch(&neutral, &PortNames::default())
                };
            }
        }
        self.format = FORMAT;
    }

    /// Whether the module could take the patch as it is meant.
    ///
    /// # Errors
    ///
    /// A slot or a cell named twice: which of the two entries is meant cannot
    /// be told, and loading both would give the first slot's settings to the
    /// second's applet.
    pub fn check(&self) -> Result<(), String> {
        let twice = self.slots.iter().enumerate().find_map(|(at, slot)| {
            self.slots[..at]
                .iter()
                .any(|earlier| earlier.slot == slot.slot)
                .then_some(slot.slot)
        });
        if let Some(slot) = twice {
            return Err(format!("slot {slot} is named twice"));
        }
        let twice = self.cells.iter().enumerate().find(|(at, cell)| {
            let named = |cell: &CellPatch| cell.cell.trim().to_ascii_lowercase();
            let same = |earlier: &CellPatch| named(earlier) == named(cell);
            self.cells[..*at].iter().any(same)
        });
        match twice {
            Some((_, cell)) => Err(format!("cell {} is named twice", cell.cell)),
            None => Ok(()),
        }
    }
}

/// Why a patch did not load.
#[derive(Debug)]
pub enum LoadError {
    /// The patch itself, [`Patch::check`]: nothing was sent.
    Patch(String),
    /// The port failed or did not answer, or the module refused something
    /// other than a value: going on, a late reply would be taken for the
    /// next request's.
    Probe(crate::client::ProbeError),
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Patch(why) => f.write_str(why),
            Self::Probe(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for LoadError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Patch(_) => None,
            Self::Probe(error) => Some(error),
        }
    }
}

impl From<ProbeError> for LoadError {
    fn from(error: ProbeError) -> Self {
        Self::Probe(error)
    }
}

/// Reads the patch off the module.
///
/// # Errors
///
/// What the module or the port refused.
pub fn save<T: Read + Write>(client: &mut Client<T>) -> crate::client::Result<Patch> {
    save_with(client, true)
}

/// The same without the applets' own state (`MELODY`'s steps), for a
/// reader of the links alone: a request a slot the fewer.
///
/// # Errors
///
/// What the module or the port refused.
pub fn save_without_state<T: Read + Write>(client: &mut Client<T>) -> crate::client::Result<Patch> {
    save_with(client, false)
}

/// The patch, with each applet's own state when `state`.
fn save_with<T: Read + Write>(client: &mut Client<T>, state: bool) -> crate::client::Result<Patch> {
    let apps = client.apps()?;
    let instances = client.instances()?;
    let ports = PortNames::of(&instances);
    let shared = client.shared()?;
    let table = |fields: Vec<Field>| -> BTreeMap<String, String> {
        let pairs = fields.into_iter();
        pairs
            .map(|field| (field.name.to_owned(), field.text))
            .collect()
    };
    let used = |cell: &&CellEntry| cell.settings.kind != CellKind::Off;
    let mut patch = Patch {
        clock: table(clock_fields(&shared.clock.settings, &ports)),
        cells: shared
            .cells
            .iter()
            .filter(used)
            .map(|cell| CellPatch {
                cell: CellId::new(usize::from(cell.index))
                    .map_or("", CellId::name)
                    .to_owned(),
                settings: table(cell_fields(&cell.settings, &ports)),
            })
            .collect(),
        ..Patch::empty()
    };
    for instance in &instances {
        if instance.focused {
            patch.focus = instance.position + 1;
        }
        let Some(app) = apps.iter().find(|app| app.index == instance.app) else {
            continue;
        };
        // An empty slot, `-`, is written as no slot at all.
        if app.name == AppId::Nothing.name() {
            continue;
        }
        patch
            .slots
            .push(save_slot(client, app, instance, &ports, state)?);
    }
    Ok(patch)
}

/// One slot of the patch.
fn save_slot<T: Read + Write>(
    client: &mut Client<T>,
    app: &AppEntry,
    instance: &InstanceEntry,
    ports: &PortNames,
    state: bool,
) -> crate::client::Result<SlotPatch> {
    let target = Target::Instance(instance.position);
    let description = client.describe(target)?;
    let mut slot = SlotPatch {
        slot: instance.position + 1,
        app: app.name.clone(),
        outputs: BTreeMap::new(),
        inputs: BTreeMap::new(),
        params: BTreeMap::new(),
        assigns: BTreeMap::new(),
        state: None,
    };
    for (index, port) in description.outputs.iter().enumerate() {
        let jack = instance
            .outputs
            .get(index)
            .copied()
            .flatten()
            .and_then(|jack| OUTPUT_NAMES.get(usize::from(jack)))
            .copied()
            .unwrap_or("OFF");
        slot.outputs.insert(port.name.clone(), jack.to_owned());
    }
    for (index, port) in description.inputs.iter().enumerate() {
        let source = instance
            .inputs
            .get(index)
            .copied()
            .ok_or(ProbeError::Unexpected("a source for every input"))?;
        slot.inputs.insert(
            port.name.clone(),
            input_source_text(source, port.trigger, ports),
        );
    }
    for spec in &description.params {
        if let Some(value) = spec.value {
            slot.params
                .insert(spec.name.clone(), edit_text(spec, value));
        }
        // A parameter without an input is left out: loading gives it none.
        if let Some(input) = spec.input.filter(|input| *input != Assign::NONE) {
            slot.assigns
                .insert(spec.name.clone(), assign_patch(&input, ports));
        }
    }
    if state {
        slot.state = client
            .get_state(target)?
            .map(|bytes| state_patch(&app.name, &bytes));
    }
    Ok(slot)
}

/// An input's fields as the file writes them.
fn assign_patch(assign: &Assign, ports: &PortNames) -> AssignPatch {
    AssignPatch {
        input: assign
            .input
            .map_or_else(|| "--".to_owned(), |source| source_text(source, ports)),
        mode: assign.effect.label().to_owned(),
        ops: assign.ops.iter().map(|op| op_text(Some(op))).collect(),
        ..AssignPatch::default()
    }
}

/// An applet's own state as the file writes it: `MELODY`'s steps readable,
/// any other's bytes in hexadecimal.
fn state_patch(app: &str, bytes: &[u8]) -> StatePatch {
    if app == MELODY
        && let Ok(steps) = postcard::from_bytes::<Steps>(bytes)
    {
        return StatePatch::Steps {
            places: steps.places.to_vec(),
            plays: steps.plays.to_vec(),
            ties: steps.ties.to_vec(),
        };
    }
    StatePatch::Bytes {
        hex: bytes.iter().fold(String::new(), |mut hex, byte| {
            let _ = write!(hex, "{byte:02x}");
            hex
        }),
    }
}

/// The bytes the module reads back for `state`.
fn state_bytes(state: &StatePatch) -> Result<Vec<u8>, String> {
    match state {
        StatePatch::Steps {
            places,
            plays,
            ties,
        } => {
            let array = |name: &str, len: usize| {
                if len == MAX_STEPS {
                    Ok(())
                } else {
                    Err(format!("{name}: {MAX_STEPS} steps, not {len}"))
                }
            };
            array("places", places.len())?;
            array("plays", plays.len())?;
            array("ties", ties.len())?;
            let mut steps = Steps {
                places: [0; MAX_STEPS],
                plays: [0; MAX_STEPS],
                ties: [0; MAX_STEPS],
            };
            steps.places.copy_from_slice(places);
            steps.plays.copy_from_slice(plays);
            steps.ties.copy_from_slice(ties);
            postcard::to_allocvec(&steps).map_err(|error| error.to_string())
        }
        StatePatch::Bytes { hex } => (0..hex.len())
            .step_by(2)
            .map(|at| {
                hex.get(at..at + 2)
                    .and_then(|pair| u8::from_str_radix(pair, 16).ok())
                    .ok_or_else(|| format!("state: {hex} is not hexadecimal"))
            })
            .collect(),
    }
}

/// Writes `patch` onto the module, in place of everything that runs: each
/// slot's applet, every output cut, the clock and the cells once the ports
/// they read are there, then slot by slot the routes, the settings twice
/// round, the inputs and the CV inputs, the applets' own state; the focus
/// last.
///
/// Passed over and said in the list returned, the rest loaded: a table this
/// tool does not know; a setting of the clock or of a cell that does not read
/// or is refused, left as the module starts, the whole cell if it is its kind,
/// and two that contradict each other, the last on the page taken; a slot
/// outside 1 to 4; an applet, a port or a setting the module does not know
/// (a setting since removed); a text that does not read as its value; a
/// value, route, input, CV input or state the module refuses
/// ([`oc_protocol::Error::Refused`]), a value only if refused in the second
/// round too.
///
/// # Errors
///
/// [`LoadError::Patch`] for a slot named twice, before anything is sent;
/// [`LoadError::Probe`] when the port fails or does not answer, or the
/// module refuses anything else (no empty slot's applet in its list
/// included): the load stops there, the module part loaded.
pub fn load<T: Read + Write>(
    client: &mut Client<T>,
    patch: &Patch,
) -> Result<Vec<String>, LoadError> {
    patch.check().map_err(LoadError::Patch)?;
    let mut skipped = patch.unknown.clone();
    let apps = client.apps()?;
    let nothing = find_app(&apps, AppId::Nothing.name())
        .map(|app| app.index)
        .ok_or(ProbeError::Unexpected(
            "an empty slot's applet in the app list",
        ))?;
    // Every slot emptied first, so that the applets below take no output
    // another still holds, then each slot's applet.
    for position in 0..SLOTS {
        client.select_app(nothing, Some(position))?;
    }
    let mut placed = Vec::new();
    for slot in &patch.slots {
        let Some(position) = slot.slot.checked_sub(1).filter(|&at| at < SLOTS) else {
            skipped.push(format!("slot {}: there are slots 1 to {SLOTS}", slot.slot));
            continue;
        };
        let Some(app) = find_app(&apps, &slot.app) else {
            skipped.push(format!("slot {}: no applet {}", slot.slot, slot.app));
            continue;
        };
        client.select_app(app.index, Some(position))?;
        placed.push((position, slot));
    }
    // Every output cut, then routed as the file says: no route is refused
    // for a jack the default placement gave another.
    for &(position, _) in &placed {
        let description = client.describe(Target::Instance(position))?;
        for port in 0..description.outputs.len() {
            client.set_route(position, port_index(port), None)?;
        }
    }
    let ports = PortNames::of(&client.instances()?);
    load_shared(client, patch, &ports, &mut skipped)?;
    for &(position, slot) in &placed {
        load_slot(client, position, slot, &ports, &mut skipped)?;
    }
    if let Some(focus) = patch.focus.checked_sub(1).filter(|&at| at < SLOTS) {
        client.focus(focus)?;
    }
    Ok(skipped)
}

/// The module's clock and its cells, every one: those the file leaves out are
/// put back as the module starts.
fn load_shared<T: Read + Write>(
    client: &mut Client<T>,
    patch: &Patch,
    ports: &PortNames,
    skipped: &mut Vec<String>,
) -> crate::client::Result<()> {
    client.set_clock(ClockSettings::DEFAULT)?;
    for cell in CellId::ALL {
        client.set_cell(port_index(cell.index()), CellSettings::DEFAULT)?;
    }
    set_by_fields(
        "clock",
        ClockSettings::DEFAULT,
        &patch.clock,
        |settings, fields| set_clock_fields(settings, fields.iter().copied(), ports),
        |settings| refusal(client.set_clock(settings)),
        skipped,
    )?;
    for entry in &patch.cells {
        let cell = match cell_named(&entry.cell) {
            Ok(cell) => port_index(cell.index()),
            Err(error) => {
                skipped.push(error);
                continue;
            }
        };
        set_by_fields(
            &entry.cell,
            CellSettings::DEFAULT,
            &entry.settings,
            |settings, fields| set_cell_fields(settings, fields.iter().copied(), ports),
            |settings| refusal(client.set_cell(cell, settings)),
            skipped,
        )?;
    }
    Ok(())
}

/// Sends what `fields` make of `start`, the clock or a cell, named `name`.
/// What does not read or is refused whole is sent again a setting at a time,
/// in the order of its page: one the module cannot take, a link to a port
/// that is gone, is then said by its name and costs itself alone; those that
/// read alone and not together are said as well.
fn set_by_fields<S: Copy>(
    name: &str,
    start: S,
    fields: &BTreeMap<String, String>,
    read: impl Fn(S, &[(&str, &str)]) -> Result<S, String>,
    mut send: impl FnMut(S) -> crate::client::Result<Option<ProbeError>>,
    skipped: &mut Vec<String>,
) -> crate::client::Result<()> {
    let fields = fields.iter();
    let mut fields: Vec<_> = fields.map(|(name, text)| (&**name, &**text)).collect();
    fields.sort_by_key(|(name, _)| rank(name));
    if let Ok(settings) = read(start, &fields)
        && send(settings)?.is_none()
    {
        return Ok(());
    }
    let mut held = start;
    let mut taken = Vec::new();
    for &(field, text) in &fields {
        let failed = match read(held, &[(field, text)]) {
            Ok(next) => match send(next)? {
                None => {
                    held = next;
                    taken.push((field, text));
                    continue;
                }
                Some(error) => format!("{field} <- {text}: {error}"),
            },
            Err(why) => why,
        };
        skipped.push(format!("{name}: {failed}"));
        if field.trim().eq_ignore_ascii_case(CellLine::Kind.label()) {
            // Of no known kind, it has no other setting.
            break;
        }
    }
    if let Err(why) = read(start, &taken) {
        skipped.push(format!("{name}: {why}"));
    }
    Ok(())
}

/// One slot's routes, settings, inputs and state.
fn load_slot<T: Read + Write>(
    client: &mut Client<T>,
    position: u8,
    slot: &SlotPatch,
    ports: &PortNames,
    skipped: &mut Vec<String>,
) -> crate::client::Result<()> {
    let target = Target::Instance(position);
    let description = client.describe(target)?;
    let mut skip = |what: String| skipped.push(format!("slot {}: {what}", slot.slot));
    for (name, jack) in &slot.outputs {
        let Some(port) = description
            .outputs
            .iter()
            .position(|port| &port.name == name)
        else {
            skip(format!("no output {name}"));
            continue;
        };
        match parse_output(jack) {
            Ok(output) => {
                if let Some(error) = refusal(client.set_route(position, port_index(port), output))?
                {
                    skip(format!("{name} -> {jack}: {error}"));
                }
            }
            Err(error) => skip(error),
        }
    }
    for (name, text) in &slot.inputs {
        let Some(port) = description
            .inputs
            .iter()
            .position(|port| &port.name == name)
        else {
            skip(format!("no input {name}"));
            continue;
        };
        let trigger = description.inputs[port].trigger;
        match parse_input_source(text, trigger, ports) {
            Ok(source) => {
                if let Some(error) = refusal(client.set_input(position, port_index(port), source))?
                {
                    skip(format!("{name} <- {text}: {error}"));
                }
            }
            Err(error) => skip(error),
        }
    }
    load_params(client, target, &description.params, &slot.params, &mut skip)?;
    for name in slot.params.keys() {
        if !description.params.iter().any(|spec| &spec.name == name) {
            skip(format!("no setting {name}"));
        }
    }
    for (name, fields) in &slot.assigns {
        let Some(spec) = description.params.iter().find(|spec| &spec.name == name) else {
            skip(format!("no setting {name} for an input"));
            continue;
        };
        match assign_from(fields, ports) {
            Ok(assign) => {
                if let Some(error) = refusal(client.set_assign(target, spec.index, assign))? {
                    skip(format!("{name}'s input: {error}"));
                }
            }
            Err(error) => skip(format!("{name}'s input: {error}")),
        }
    }
    if let Some(state) = &slot.state {
        match state_bytes(state) {
            Ok(bytes) => {
                if let Some(error) = refusal(client.set_state(target, &bytes))? {
                    skip(format!("state: {error}"));
                }
            }
            Err(error) => skip(error),
        }
    }
    Ok(())
}

/// One slot's settings, twice round: a setting may bound another set before
/// it, so the first round lets the applet refuse a value and the second
/// says it skipped; anything but a refusal ends the load ([`refusal`]).
fn load_params<T: Read + Write>(
    client: &mut Client<T>,
    target: Target,
    specs: &[SpecEntry],
    values: &BTreeMap<String, String>,
    skip: &mut impl FnMut(String),
) -> crate::client::Result<()> {
    for last in [false, true] {
        for spec in specs {
            let Some(text) = values.get(&spec.name) else {
                continue;
            };
            let value = match parse_value(spec, text) {
                Ok(value) => value,
                Err(error) => {
                    if last {
                        skip(error);
                    }
                    continue;
                }
            };
            if let Some(error) = refusal(client.set_param(target, spec.index, value))?
                && last
            {
                skip(format!("{} = {text}: {error}", spec.name));
            }
        }
    }
    Ok(())
}

/// The module's refusal of what a request sets, which the load reports and
/// passes over; `None` when it took it. Any other error is returned: a
/// port that fails or a reply that does not come ends the load, as the
/// late reply would be taken for the next request's, and a state cut
/// midway left half assembled.
fn refusal<V>(outcome: crate::client::Result<V>) -> crate::client::Result<Option<ProbeError>> {
    match outcome {
        Ok(_) => Ok(None),
        Err(error @ ProbeError::Refused(Error::Refused(_))) => Ok(Some(error)),
        Err(error) => Err(error),
    }
}

/// A CV input from its fields, the input first ([`Assign::plugged`]).
fn assign_from(fields: &AssignPatch, ports: &PortNames) -> Result<Assign, String> {
    let mut assign = parse_input_field(Assign::NONE, "input", &fields.input, ports)?;
    assign = parse_input_field(assign, "mode", &fields.mode, ports)?;
    if let Some(shaping) = fields.shaping()? {
        if !fields.ops.is_empty() {
            return Err("ops, or scale, shift, min and max, not both".to_owned());
        }
        assign.ops = shaping.ops();
    }
    for op in &fields.ops {
        if let Some(op) = parse_op(op)?
            && !assign.ops.push(op)
        {
            return Err(format!("{MAX_OPS} operations at most"));
        }
    }
    Ok(assign)
}

/// A port's index as the protocol takes it.
fn port_index(port: usize) -> u8 {
    u8::try_from(port).unwrap_or(u8::MAX)
}
