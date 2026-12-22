//! The patch file (journal/D-050) against the module's real server over a
//! mock engine: saved, written as TOML, read back, the module changed, the
//! file loaded, and the module saved again as it was.

#![cfg(feature = "file")]
#![expect(
    clippy::unwrap_used,
    reason = "a test's panic is its failure report, helpers included"
)]

use std::collections::BTreeMap;
use std::io::{self, Read, Write};

use oc_core::shared::cell::{CellId, CellKind};
use oc_core::testing::{MockEngine, mock_engine};
use oc_probe::apps::{PortNames, edit_text, find_app, parse_input_field, parse_value};
use oc_probe::client::{Client, ProbeError};
use oc_probe::patch::{self, AssignPatch, LoadError, Patch, StatePatch};
use oc_protocol::server::{Identity, Server};
use oc_protocol::{
    Assign, CellSettings, ClockSettings, Effect, InputSource, ParamKind, ParamValue, Request,
    Target, decode,
};

/// How the cable fails one request.
#[derive(Clone, Copy, Debug)]
enum Failure {
    /// The port fails as the request is written.
    Unplugged,
    /// The request is lost: no answer comes.
    Silent,
    /// The module answers, but only after the host has given up waiting:
    /// the reply is there for the next read.
    Late,
}

/// The requests a failure may hit, by their kind.
#[derive(Clone, Copy)]
struct Kind {
    name: &'static str,
    of: fn(&Request) -> bool,
}

/// A failure, and the request it hits: the first one of its kind.
#[derive(Clone, Copy)]
struct Fault {
    failure: Failure,
    kind: Kind,
}

/// The module end of the cable, as in `tests/client.rs`.
struct Loopback {
    server: Server,
    engine: MockEngine,
    /// The failure still to come; every other request goes through.
    fault: Option<Fault>,
    /// A reply held back past one read, [`Failure::Late`].
    late: bool,
}

impl Write for Loopback {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        // The client writes one whole frame at a time, its zero last.
        let mut frame = bytes.strip_suffix(&[0]).unwrap_or(bytes).to_vec();
        let hit = decode::<Request>(&mut frame)
            .is_ok_and(|request| self.fault.is_some_and(|fault| (fault.kind.of)(&request)));
        match self.fault.filter(|_| hit).map(|fault| fault.failure) {
            Some(Failure::Unplugged) => {
                self.fault = None;
                return Err(io::ErrorKind::BrokenPipe.into());
            }
            Some(Failure::Silent) => {
                self.fault = None;
                return Ok(bytes.len());
            }
            Some(Failure::Late) => {
                self.fault = None;
                self.late = true;
            }
            None => {}
        }
        self.server.receive(bytes, &mut self.engine);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Read for Loopback {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        if std::mem::take(&mut self.late) {
            return Err(io::ErrorKind::TimedOut.into());
        }
        for _ in 0..1_000 {
            let waiting = self.server.outgoing().peek(out.len());
            if !waiting.is_empty() {
                let count = waiting.len();
                out[..count].copy_from_slice(waiting);
                self.server.outgoing().consume(count);
                // As the firmware does each time it sends: a request held
                // back for room is served now (journal/D-029).
                self.server.serve_waiting(&mut self.engine);
                return Ok(count);
            }
            self.engine.clock().advance(1_000);
            let report = self.engine.tick();
            self.server.after_tick(&report, &mut self.engine);
        }
        Err(io::ErrorKind::TimedOut.into())
    }
}

fn session() -> Client<Loopback> {
    let mut client = Client::new(Loopback {
        server: Server::new(Identity {
            firmware: "0.7.0",
            build: "abc1234",
            can_reboot: false,
            can_store: false,
        }),
        engine: mock_engine(0),
        fault: None,
        late: false,
    });
    client.hello().unwrap();
    client
}

/// The index of applet `name`.
fn app(client: &mut Client<Loopback>, name: &str) -> u8 {
    let apps = client.apps().unwrap();
    find_app(&apps, name).unwrap().index
}

/// The index of parameter `name` of the instance at `position`.
fn param(client: &mut Client<Loopback>, position: u8, name: &str) -> u8 {
    let description = client.describe(Target::Instance(position)).unwrap();
    description
        .params
        .iter()
        .find(|spec| spec.name == name)
        .unwrap()
        .index
}

/// MELODY, RATCHET and SUPERSAW, set away from their defaults, routed into
/// one another.
fn patched() -> Client<Loopback> {
    let mut client = session();
    let (melody, ratchet, supersaw) = (
        app(&mut client, "melody"),
        app(&mut client, "ratchet"),
        app(&mut client, "supersaw"),
    );
    client.select_app(melody, Some(0)).unwrap();
    client.select_app(ratchet, Some(1)).unwrap();
    client.select_app(supersaw, Some(2)).unwrap();
    let length = param(&mut client, 0, "LENGTH");
    client
        .set_param(
            Target::Instance(0),
            length,
            oc_protocol::ParamValue::Number(12),
        )
        .unwrap();
    let count = param(&mut client, 1, "COUNT");
    client
        .set_param(
            Target::Instance(1),
            count,
            oc_protocol::ParamValue::Number(3),
        )
        .unwrap();
    // MELODY's CLOCK on RATCHET's THRU, its RESET on nothing; CH2 cut.
    client
        .set_input(0, 0, InputSource::Lane { slot: 1, port: 0 })
        .unwrap();
    client.set_input(0, 1, InputSource::Off).unwrap();
    client.set_route(0, 2, None).unwrap();
    // SUPERSAW's NOTE assigned MELODY's NOTE.
    let ports = PortNames::of(&client.instances().unwrap());
    let note = param(&mut client, 2, "NOTE");
    let assign = parse_input_field(Assign::NONE, "input", "1:note", &ports).unwrap();
    client
        .set_assign(Target::Instance(2), note, assign)
        .unwrap();
    client.focus(2).unwrap();
    // The clock on TR4, reset by RATCHET's BRST; G1 a number, G3 an envelope
    // of that port, G4 the CV it opens.
    let burst = InputSource::Lane { slot: 1, port: 1 };
    let clock = ClockSettings {
        source: InputSource::Jack(3),
        bpm: 97,
        reset: burst,
        ..ClockSettings::DEFAULT
    };
    client.set_clock(clock).unwrap();
    let cell = |kind| CellSettings {
        kind,
        ..CellSettings::DEFAULT
    };
    let number = CellSettings {
        number: 12,
        ..cell(CellKind::Number)
    };
    let envelope = CellSettings {
        input: burst,
        hold_ms: 1_234,
        ..cell(CellKind::Env)
    };
    let opened = CellSettings {
        signal: InputSource::Jack(1),
        input: InputSource::Cell(CellId::ALL[2]),
        ..cell(CellKind::Vca)
    };
    for (index, settings) in [(0, number), (2, envelope), (3, opened)] {
        client.set_cell(index, settings).unwrap();
    }
    client
}

#[test]
fn a_patch_saved_reads_back_as_toml() {
    let mut client = patched();
    let saved = patch::save(&mut client).unwrap();
    assert_eq!(saved.focus, 3);
    assert_eq!(
        saved
            .slots
            .iter()
            .map(|slot| (slot.slot, slot.app.as_str()))
            .collect::<Vec<_>>(),
        [(1, "MELODY"), (2, "RATCHET"), (3, "SUPERSAW")]
    );
    let melody = &saved.slots[0];
    assert_eq!(melody.params["LENGTH"], "12");
    assert_eq!(melody.inputs["CLOCK"], "2:THRU");
    assert_eq!(melody.inputs["RESET"], "OFF");
    assert_eq!(melody.outputs["CH2"], "OFF");
    assert!(
        matches!(&melody.state, Some(StatePatch::Steps { places, .. }) if places.len() == 32),
        "MELODY's steps, readable"
    );
    assert_eq!(saved.slots[2].assigns["NOTE"].input, "1:NOTE");

    assert_eq!(saved.clock["SOURCE"], "TR4");
    assert_eq!(saved.clock["RESET"], "2:BRST");
    let cells: Vec<_> = saved.cells.iter().map(|cell| cell.cell.as_str()).collect();
    assert_eq!(cells, ["G1", "G3", "G4"], "those in use");
    assert_eq!(saved.cells[1].settings["HOLD"], "1234MS");
    assert_eq!(saved.cells[2].settings["IN"], "G3");

    let text = saved.to_toml().unwrap();
    assert!(text.contains("[clock]") && text.contains("[[cells]]") && !text.contains("global"));
    assert!(text.contains("[[slot]]") && text.contains("app = \"MELODY\""));
    assert_eq!(Patch::from_toml(&text).unwrap(), saved);
}

#[test]
fn the_cells_past_the_eighth_go_to_a_file_and_back() {
    let mut client = patched();
    let number = CellSettings {
        kind: CellKind::Number,
        number: 5,
        ..CellSettings::DEFAULT
    };
    let level = CellSettings {
        kind: CellKind::Volts,
        volts_mv: -1_500,
        ..CellSettings::DEFAULT
    };
    client.set_cell(9, number).unwrap();
    client.set_cell(11, level).unwrap();
    let saved = patch::save(&mut client).unwrap();
    let cells: Vec<_> = saved.cells.iter().map(|cell| cell.cell.as_str()).collect();
    assert_eq!(cells, ["G1", "G3", "G4", "G10", "G12"]);
    let text = saved.to_toml().unwrap();
    assert!(text.contains("cell = \"G12\""), "{text}");

    client.set_cell(11, CellSettings::DEFAULT).unwrap();
    assert_ne!(patch::save(&mut client).unwrap(), saved);
    let read = Patch::from_toml(&text).unwrap();
    let skipped = patch::load(&mut client, &read).unwrap();
    assert!(skipped.is_empty(), "{skipped:?}");
    assert_eq!(patch::save(&mut client).unwrap(), saved);
}

#[test]
fn a_patch_loaded_brings_the_module_back_as_it_was() {
    let mut client = patched();
    let saved = patch::save(&mut client).unwrap();

    // Everything changed: other applets, MELODY's steps redrawn.
    let tone = app(&mut client, "tone");
    let nothing = app(&mut client, "-");
    client.act(Target::Instance(0), 0).unwrap();
    client.select_app(tone, Some(1)).unwrap();
    client.select_app(nothing, Some(2)).unwrap();
    client.focus(0).unwrap();
    client.set_clock(ClockSettings::DEFAULT).unwrap();
    let playing = CellSettings {
        kind: CellKind::Lfo,
        ..CellSettings::DEFAULT
    };
    for cell in [0, 7] {
        client.set_cell(cell, playing).unwrap();
    }
    assert_ne!(patch::save(&mut client).unwrap(), saved);

    let skipped = patch::load(&mut client, &saved).unwrap();
    assert!(skipped.is_empty(), "{skipped:?}");
    assert_eq!(patch::save(&mut client).unwrap(), saved);

    // A file without them, one written before: as the module starts.
    let older = Patch {
        clock: BTreeMap::new(),
        cells: Vec::new(),
        ..saved
    };
    let text = older.to_toml().unwrap();
    assert!(!text.contains("clock") && !text.contains("global"));
    let read = Patch::from_toml(&text).unwrap();
    assert_eq!(
        patch::load(&mut client, &read).unwrap(),
        Vec::<String>::new()
    );
    let shared = client.shared().unwrap();
    assert_eq!(shared.clock.settings, ClockSettings::DEFAULT);
    assert!(
        shared
            .cells
            .iter()
            .all(|cell| cell.settings == CellSettings::DEFAULT)
    );
}

#[test]
fn what_a_file_gets_wrong_of_a_shared_source_is_said_and_left_alone() {
    let mut client = patched();
    let mut saved = patch::save(&mut client).unwrap();
    saved.clock.insert("BPM".to_owned(), "9999".to_owned());
    saved.cells[0].cell = "G13".to_owned();
    let set = |cell: &mut patch::CellPatch, name: &str, text: &str| {
        cell.settings.insert(name.to_owned(), text.to_owned());
    };
    set(&mut saved.cells[1], "KIND", "SLEW");
    set(&mut saved.cells[2], "SOURCE", "3:OUT1");
    let before = client.shared().unwrap();
    let skipped = patch::load(&mut client, &saved).unwrap();
    // Each by the setting it is, and nothing else: a cell of no known kind
    // has none.
    let starts = ["clock: BPM <- 9999: ", "G13: ", "G3: KIND", "G4: SOURCE"];
    assert_eq!(skipped.len(), starts.len(), "{skipped:?}");
    for (line, start) in skipped.iter().zip(starts) {
        assert!(line.starts_with(start), "{line}");
    }
    let shared = client.shared().unwrap();
    let clock = ClockSettings {
        bpm: ClockSettings::DEFAULT.bpm,
        ..before.clock.settings
    };
    assert_eq!(shared.clock.settings, clock, "the rest of it loaded");
    let mut cells = [CellSettings::DEFAULT; 12];
    cells[3] = CellSettings {
        signal: CellSettings::DEFAULT.signal,
        ..before.cells[3].settings
    };
    assert_eq!(
        shared
            .cells
            .iter()
            .map(|cell| cell.settings)
            .collect::<Vec<_>>(),
        cells
    );
    // Twice the same: which is meant cannot be told.
    let text = "format = 2\nfocus = 1\n[[global]]\ncell = \"G1\"\n[[global]]\ncell = \"g1\"\n";
    let refused = Patch::from_toml(text).unwrap_err();
    assert!(refused.contains("twice"), "{refused}");
    let spaced = text.replace("\"g1\"", "\" g1 \"");
    assert!(Patch::from_toml(&spaced).unwrap_err().contains("twice"));
}

#[test]
fn a_link_to_a_port_that_is_gone_costs_itself_alone() {
    let mut client = patched();
    let mut saved = patch::save(&mut client).unwrap();
    let gone = || "4:#1".to_owned();
    saved.clock.insert("RESET".to_owned(), gone());
    let envelope = [
        ("KIND", "ENV"),
        ("MODE", "GATE"),
        ("IN", "4:#1"),
        ("RELEASE", "8765MS"),
    ];
    saved.cells[1].settings = envelope
        .map(|(name, text)| (name.to_owned(), text.to_owned()))
        .into();
    let before = client.shared().unwrap();
    let skipped = patch::load(&mut client, &saved).unwrap();
    assert_eq!(skipped.len(), 2, "{skipped:?}");
    assert!(
        skipped[0].starts_with("clock: RESET <- 4:#1: "),
        "{skipped:?}"
    );
    assert!(skipped[1].starts_with("G3: IN <- 4:#1: "), "{skipped:?}");
    let shared = client.shared().unwrap();
    let clock = ClockSettings {
        reset: InputSource::Off,
        ..before.clock.settings
    };
    assert_eq!(shared.clock.settings, clock);
    let held = shared.cells[2].settings;
    assert_eq!((held.kind, held.gated), (CellKind::Env, true));
    // As the module starts, like the input of an applet that is refused.
    let start = CellSettings::DEFAULT.input;
    assert_eq!((held.input, held.release_ms), (start, 8_765));
}

#[test]
fn settings_that_contradict_each_other_are_said() {
    let text = "format = 2\nfocus = 1\n[[global]]\ncell = \"G1\"\nKIND = \"LFO\"\n\
                RATE = \"2.5HZ\"\nSYNC = \"CLK\"\n";
    let said = |text: &str| {
        let read = Patch::from_toml(text).unwrap();
        patch::load(&mut patched(), &read).unwrap()
    };
    let contradiction = "G1: RATE: 2.5HZ is hertz, SYNC CLK takes a ratio";
    assert_eq!(said(text), [contradiction]);
    // Whatever else is wrong with the cell.
    let skipped = said(&format!("{text}SHAPE = \"ZIG\"\n"));
    assert_eq!(skipped.len(), 2, "{skipped:?}");
    assert!(skipped[0].starts_with("G1: SHAPE: one of"), "{skipped:?}");
    assert_eq!(skipped[1], contradiction);
    let twice = "format = 2\nfocus = 1\n[[global]]\ncell = \"G1\"\nKIND = \"ENV\"\n\
                 HOLD = \"80MS\"\nhold = \"90MS\"\nDECAY = \"20S\"\n";
    let skipped = said(twice);
    assert_eq!(skipped.len(), 2, "{skipped:?}");
    assert!(skipped[0].starts_with("G1: DECAY <- 20S: "), "{skipped:?}");
    assert_eq!(skipped[1], "G1: hold: given twice");
    // A kind that does not read is one line, whatever surrounds its name.
    let spaced = "format = 2\nfocus = 1\n[[global]]\ncell = \"G1\"\n\" KIND \" = \"SLEW\"\n\
                  HOLD = \"80MS\"\nDECAY = \"90MS\"\n";
    assert_eq!(said(spaced).len(), 1);
}

#[test]
fn the_cells_tables_of_before_their_name_still_read() {
    // `[[global]]` was their name before `[[cells]]` (journal/D-050,
    // R9): a file written then reads the same, unsaid.
    let cells = "format = 2\nfocus = 1\n[[cells]]\ncell = \"G1\"\nKIND = \"NUM\"\nVALUE = \"16\"\n";
    let global = cells.replace("[[cells]]", "[[global]]");
    let read = Patch::from_toml(&global).unwrap();
    assert_eq!(read, Patch::from_toml(cells).unwrap());
    assert_eq!(read.cells.len(), 1);
    assert!(read.unknown.is_empty(), "{:?}", read.unknown);
}

#[test]
fn a_table_this_tool_does_not_know_is_said() {
    let text = "format = 2\nfocus = 1\n[clok]\nBPM = \"97\"\n[[globals]]\ncell = \"G1\"\n";
    let read = Patch::from_toml(text).unwrap();
    let skipped = patch::load(&mut patched(), &read).unwrap();
    assert_eq!(skipped, ["no table clok", "no table globals"]);
    let text = "format = 2\nfocus = 1\n[[slot]]\nslot = 2\napp = \"RATCHET\"\n\
                [slot.parms]\nCOUNT = \"3\"\n";
    let read = Patch::from_toml(text).unwrap();
    let skipped = patch::load(&mut patched(), &read).unwrap();
    assert_eq!(skipped, ["slot 2: no table parms"]);
}

#[test]
fn every_input_sets_at_first_as_on_the_module() {
    let mut client = patched();
    let ports = PortNames::of(&client.instances().unwrap());
    // G1 a number, G3 a level, G2 free.
    for input in ["cv2", "1:#1", "g1", "g3", "g2"] {
        let assign = parse_input_field(Assign::NONE, "input", input, &ports).unwrap();
        assert_eq!(assign, Assign::starting(assign.input), "{input}");
        assert_eq!(assign.effect, Effect::Set, "{input}");
        // Taken away, it leaves nothing, an effect picked by hand included.
        let added = parse_input_field(assign, "mode", "add", &ports).unwrap();
        let gone = parse_input_field(added, "input", "--", &ports).unwrap();
        assert_eq!(gone, Assign::NONE, "{input}");
    }
    // One picked by hand stays, from an input to another.
    let added = parse_input_field(Assign::starting(Assign::NONE.input), "input", "g1", &ports);
    let added = parse_input_field(added.unwrap(), "mode", "add", &ports).unwrap();
    let moved = parse_input_field(added, "input", "g3", &ports).unwrap();
    assert_eq!(moved.effect, Effect::Add);
}

#[test]
fn what_the_module_does_not_know_is_passed_over() {
    let mut client = patched();
    let mut saved = patch::save(&mut client).unwrap();
    saved.slots[0]
        .params
        .insert("WOBBLE".to_owned(), "3".to_owned());
    saved.slots[1].app = "THEREMIN".to_owned();
    let skipped = patch::load(&mut client, &saved).unwrap();
    assert!(
        skipped.iter().any(|line| line.contains("WOBBLE")),
        "{skipped:?}"
    );
    assert!(
        skipped.iter().any(|line| line.contains("THEREMIN")),
        "{skipped:?}"
    );
    assert_eq!(
        patch::save(&mut client).unwrap().slots[0].params["LENGTH"],
        "12",
        "the rest loaded"
    );
}

#[test]
fn a_file_of_another_layout_is_refused() {
    assert!(Patch::from_toml("format = 4\nfocus = 1\n").is_err());
    assert!(Patch::from_toml("format = 0\nfocus = 1\n").is_err());
}

#[test]
fn an_old_file_shapes_as_before() {
    // In format 1 a port set its parameter, whatever the fields beside it
    // said; a jack was shaped by them, as both were in format 2.
    let shaped = [
        "mult 0.50".to_owned(),
        "add +1.00".to_owned(),
        "min -2.00".to_owned(),
        "max +2.00".to_owned(),
    ]
    .map(|op| op.to_uppercase());
    for (format, port) in [(1, ("SET", &[][..])), (2, ("ADD", &shaped[..]))] {
        let assigns = assigns_of_old_file(format);
        let fields = |name: &str| {
            let assign = &assigns[name];
            let ops = assign.ops.clone();
            (assign.input.clone(), assign.mode.clone(), ops)
        };
        let (mode, ops) = port;
        assert_eq!(
            fields("NOTE"),
            ("2:NOTE".to_owned(), mode.to_owned(), ops.to_vec())
        );
        assert_eq!(
            fields("DETUNE"),
            ("CV3".to_owned(), "MULT".to_owned(), shaped.to_vec())
        );
    }
}

/// The inputs of `SUPERSAW` once a file of `format`, 1 or 2, is loaded: the
/// same shaping on a port and on a jack.
fn assigns_of_old_file(format: u32) -> BTreeMap<String, AssignPatch> {
    let text = "focus = 1\n\n\
                [[slot]]\nslot = 1\napp = \"SUPERSAW\"\n\n\
                [slot.assigns.NOTE]\ninput = \"2:NOTE\"\nscale = \"x0.50\"\n\
                shift = \"+1.00V\"\nmin = \"-2.0\"\nmax = \"+2.0\"\neffect = \"ADD\"\n\n\
                [slot.assigns.DETUNE]\ninput = \"CV3\"\nscale = \"x0.50\"\n\
                shift = \"+1.00V\"\nmin = \"-2.0\"\nmax = \"+2.0\"\neffect = \"MUL\"\n\n\
                [[slot]]\nslot = 2\napp = \"MELODY\"\n";
    let read = Patch::from_toml(&format!("format = {format}\n{text}")).unwrap();
    assert_eq!(read.format, patch::FORMAT, "brought up to date");
    let mut client = session();
    let skipped = patch::load(&mut client, &read).unwrap();
    assert!(skipped.is_empty(), "{skipped:?}");
    patch::save(&mut client).unwrap().slots.remove(0).assigns
}

#[test]
fn a_files_operations_load_in_their_order() {
    let load = |fields: &str| {
        let text = format!(
            "format = 3\nfocus = 1\n\n[[slot]]\nslot = 1\napp = \"SUPERSAW\"\n\n\
             [slot.assigns.DETUNE]\ninput = \"CV3\"\nmode = \"ADD\"\n{fields}\n"
        );
        let mut client = session();
        let skipped = patch::load(&mut client, &Patch::from_toml(&text).unwrap()).unwrap();
        (skipped, patch::save(&mut client).unwrap())
    };
    let (skipped, saved) = load(r#"ops = ["max 5", "mult -0.5", "ADD +1.00V"]"#);
    assert_eq!(skipped, Vec::<String>::new());
    let text = saved.to_toml().unwrap();
    let ops = ["MAX +5.00", "MULT -0.50", "ADD +1.00"];
    assert_eq!(saved.slots[0].assigns["DETUNE"].ops, ops);
    assert_eq!(Patch::from_toml(&text).unwrap(), saved);
    assert!(!text.contains("scale"), "nothing of the layouts before");
    // Said and passed over, the rest loaded.
    for wrong in [
        r#"ops = ["gain 2"]"#,
        r#"ops = ["add 1", "add 1", "add 1", "add 1", "add 1"]"#,
        "ops = [\"add 1\"]\nscale = \"x0.50\"",
        "scale = \"half\"",
    ] {
        let (skipped, saved) = load(wrong);
        assert_eq!(skipped.len(), 1, "{wrong}: {skipped:?}");
        assert!(!saved.slots[0].assigns.contains_key("DETUNE"), "{wrong}");
    }
}

#[test]
fn a_port_comes_back_with_its_shaping_and_its_effect() {
    let mut client = patched();
    let ports = PortNames::of(&client.instances().unwrap());
    let note = param(&mut client, 2, "NOTE");
    // Added, neutral otherwise: the effect a port does not take by default.
    for (field, text) in [("mode", "add"), ("op1", "add -1"), ("op2", "mult 0.5")] {
        let held = client
            .describe(Target::Instance(2))
            .unwrap()
            .params
            .iter()
            .find(|spec| spec.index == note)
            .and_then(|spec| spec.input)
            .unwrap();
        let assign = parse_input_field(held, field, text, &ports).unwrap();
        client
            .set_assign(Target::Instance(2), note, assign)
            .unwrap();
        let saved = patch::save(&mut client).unwrap();
        assert_eq!(saved.slots[2].assigns["NOTE"].mode, "ADD", "{field}");
        assert_eq!(
            patch::load(&mut client, &saved).unwrap(),
            Vec::<String>::new()
        );
        assert_eq!(patch::save(&mut client).unwrap(), saved, "{field}");
    }
}

#[test]
fn every_choice_edited_reads_back_as_itself() {
    // `save` writes a choice by `edit_text`; `load` and `cargo probe set`
    // read it by `parse_value`: `C#` must not come back as `C`.
    let mut client = session();
    let mut checked = 0;
    for app in client.apps().unwrap() {
        let description = client.describe(app.index).unwrap();
        for spec in &description.params {
            let ParamKind::Choice { count } = spec.kind else {
                continue;
            };
            for index in 0..count {
                let value = ParamValue::Choice(index);
                let text = edit_text(spec, value);
                assert_eq!(
                    parse_value(spec, &text),
                    Ok(value),
                    "{} {} {text}",
                    app.name,
                    spec.name
                );
                checked += 1;
            }
        }
    }
    assert!(checked > 0, "no choice met");
}

#[test]
fn a_sharp_root_comes_back_through_a_patch() {
    let mut client = session();
    let melody = app(&mut client, "melody");
    client.select_app(melody, Some(0)).unwrap();
    let mut saved = patch::save(&mut client).unwrap();
    saved.slots[0]
        .params
        .insert("ROOT".to_owned(), "C#".to_owned());
    let skipped = patch::load(&mut client, &saved).unwrap();
    assert!(skipped.is_empty(), "{skipped:?}");
    assert_eq!(
        patch::save(&mut client).unwrap().slots[0].params["ROOT"],
        "C#"
    );
}

#[test]
fn a_setting_the_module_refuses_is_said_skipped() {
    let mut client = patched();
    let mut saved = patch::save(&mut client).unwrap();
    // Past `MELODY`'s 32 steps: refused both rounds.
    saved.slots[0]
        .params
        .insert("LENGTH".to_owned(), "99".to_owned());
    let skipped = patch::load(&mut client, &saved).unwrap();
    assert_eq!(
        skipped
            .iter()
            .filter(|line| line.contains("LENGTH"))
            .count(),
        1,
        "said once: {skipped:?}"
    );
}

/// The requests `load_slot` sends, each failed on its first: a route's
/// first that is not a cut, the cuts being sent before.
const LOADED: [Kind; 5] = [
    Kind {
        name: "SetParam",
        of: |request| matches!(request, Request::SetParam { .. }),
    },
    Kind {
        name: "SetRoute",
        of: |request| {
            matches!(
                request,
                Request::SetRoute {
                    output: Some(_),
                    ..
                }
            )
        },
    },
    Kind {
        name: "SetInput",
        of: |request| matches!(request, Request::SetInput { .. }),
    },
    Kind {
        name: "SetAssign",
        of: |request| matches!(request, Request::SetAssign { .. }),
    },
    Kind {
        name: "SetState",
        of: |request| matches!(request, Request::SetState { .. }),
    },
];

#[test]
fn a_port_failing_while_a_patch_loads_fails_the_load() {
    let cases = LOADED.iter().flat_map(|&kind| {
        [Failure::Unplugged, Failure::Silent, Failure::Late].map(|failure| Fault { failure, kind })
    });
    let mut wrong = Vec::new();
    for fault in cases {
        let name = fault.kind.name;
        let mut client = patched();
        let saved = patch::save(&mut client).unwrap();
        let mut port = client.into_inner();
        port.fault = Some(fault);
        let mut client = Client::new(port);
        // A late reply taken for the next request's would mis-pair every
        // answer after it: the load stops at the timeout instead.
        let outcome = patch::load(&mut client, &saved);
        let stopped = match fault.failure {
            Failure::Unplugged => matches!(outcome, Err(LoadError::Probe(ProbeError::Io(_)))),
            Failure::Silent | Failure::Late => {
                matches!(outcome, Err(LoadError::Probe(ProbeError::Timeout)))
            }
        };
        if !stopped {
            wrong.push(format!("{name} {:?}: {outcome:?}", fault.failure));
        }
        assert!(client.into_inner().fault.is_none(), "{name} never sent");
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn a_file_naming_a_slot_twice_is_refused() {
    let text = "format = 2\nfocus = 1\n\n\
                [[slot]]\nslot = 2\napp = \"MELODY\"\n\n\
                [[slot]]\nslot = 2\napp = \"RATCHET\"\n";
    let error = Patch::from_toml(text).unwrap_err();
    assert!(error.contains("slot 2"), "{error}");

    // Built otherwise, refused the same way, before the module is touched.
    let mut client = patched();
    let mut saved = patch::save(&mut client).unwrap();
    let mut twice = saved.slots[1].clone();
    twice.slot = saved.slots[0].slot;
    saved.slots.push(twice);
    let before = patch::save(&mut client).unwrap();
    let error = patch::load(&mut client, &saved).unwrap_err().to_string();
    assert!(error.contains("slot 1 is named twice"), "{error}");
    assert_eq!(patch::save(&mut client).unwrap(), before, "nothing loaded");
}

#[test]
#[ignore = "prints an example file"]
fn print_an_example() {
    let mut client = patched();
    println!("{}", patch::save(&mut client).unwrap().to_toml().unwrap());
}

/// `RECORDER` has six inputs, the most an applet reads so far.
#[test]
fn every_input_of_an_applet_is_saved_and_loaded() {
    let mut client = session();
    let recorder = app(&mut client, "RECORDER");
    client.select_app(recorder, Some(0)).unwrap();
    let plugged = |client: &mut Client<Loopback>| -> Vec<String> {
        let saved = patch::save(client).unwrap();
        let inputs = &saved.slots[0].inputs;
        ["CLOCK", "REC", "PLAY", "RESET", "IN1", "IN2"]
            .map(|name| inputs[name].clone())
            .to_vec()
    };
    let at_first = ["TR1", "TR2", "TR3", "TR4", "CV1", "CV2"];
    assert_eq!(plugged(&mut client), at_first);

    client.set_input(0, 4, InputSource::Jack(2)).unwrap();
    client.set_input(0, 5, InputSource::Off).unwrap();
    let saved = patch::save(&mut client).unwrap();
    for (port, jack) in [(4, 0), (5, 1)] {
        client.set_input(0, port, InputSource::Jack(jack)).unwrap();
    }
    assert_eq!(plugged(&mut client), at_first);
    assert_eq!(patch::load(&mut client, &saved).unwrap(), [""; 0]);
    assert_eq!(
        plugged(&mut client),
        ["TR1", "TR2", "TR3", "TR4", "CV3", "OFF"]
    );
}
