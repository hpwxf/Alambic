//! The patch file (journal/D-050) against the module's real server over a
//! mock engine: saved, written as TOML, read back, the module changed, the
//! file loaded, and the module saved again as it was.

#![expect(
    clippy::unwrap_used,
    reason = "a test's panic is its failure report, helpers included"
)]

use std::io::{self, Read, Write};

use oc_core::testing::{MockEngine, mock_engine};
use oc_probe::apps::{PortNames, edit_text, find_app, parse_input_field, parse_value};
use oc_probe::client::{Client, ProbeError};
use oc_probe::patch::{self, Patch, StatePatch};
use oc_protocol::server::{Identity, Server};
use oc_protocol::{Assign, InputSource, ParamKind, ParamValue, Request, Target, decode};

/// How the cable fails a setting written, once [`Loopback::fault`] is set.
#[derive(Clone, Copy, Debug)]
enum Fault {
    /// The port fails as the request is written.
    Unplugged,
    /// The request is lost: no answer comes.
    Silent,
}

/// The module end of the cable, as in `tests/client.rs`.
struct Loopback {
    server: Server,
    engine: MockEngine,
    /// What happens to each `SetParam` from now on; every other request
    /// goes through.
    fault: Option<Fault>,
}

impl Write for Loopback {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        // The client writes one whole frame at a time, its zero last.
        let mut frame = bytes.strip_suffix(&[0]).unwrap_or(bytes).to_vec();
        let set_param = matches!(decode(&mut frame), Ok(Request::SetParam { .. }));
        match self.fault.filter(|_| set_param) {
            Some(Fault::Unplugged) => return Err(io::ErrorKind::BrokenPipe.into()),
            Some(Fault::Silent) => return Ok(bytes.len()),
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
        }),
        engine: mock_engine(0),
        fault: None,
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

    let text = saved.to_toml().unwrap();
    assert!(text.contains("[[slot]]") && text.contains("app = \"MELODY\""));
    assert_eq!(Patch::from_toml(&text).unwrap(), saved);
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
    assert_ne!(patch::save(&mut client).unwrap(), saved);

    let skipped = patch::load(&mut client, &saved).unwrap();
    assert!(skipped.is_empty(), "{skipped:?}");
    assert_eq!(patch::save(&mut client).unwrap(), saved);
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
    assert!(Patch::from_toml("format = 2\nfocus = 1\n").is_err());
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
    assert!(
        skipped.iter().any(|line| line.contains("LENGTH")),
        "{skipped:?}"
    );
}

#[test]
fn a_port_failing_while_settings_load_fails_the_load() {
    for fault in [Fault::Unplugged, Fault::Silent] {
        let mut client = patched();
        let saved = patch::save(&mut client).unwrap();
        let mut port = client.into_inner();
        port.fault = Some(fault);
        let mut client = Client::new(port);
        let outcome = patch::load(&mut client, &saved);
        assert!(
            match fault {
                Fault::Unplugged => matches!(outcome, Err(ProbeError::Io(_))),
                Fault::Silent => matches!(outcome, Err(ProbeError::Timeout)),
            },
            "{fault:?}: {outcome:?}"
        );
    }
}

#[test]
fn a_file_naming_a_slot_twice_is_refused() {
    let text = "format = 1\nfocus = 1\n\n\
                [[slot]]\nslot = 2\napp = \"MELODY\"\n\n\
                [[slot]]\nslot = 2\napp = \"RATCHET\"\n";
    let error = Patch::from_toml(text).unwrap_err();
    assert!(error.contains("slot 2"), "{error}");

    // Built otherwise, the second is passed over.
    let mut client = patched();
    let mut saved = patch::save(&mut client).unwrap();
    let mut twice = saved.slots[1].clone();
    twice.slot = saved.slots[0].slot;
    saved.slots.push(twice);
    let skipped = patch::load(&mut client, &saved).unwrap();
    assert!(
        skipped.iter().any(|line| line.contains("named twice")),
        "{skipped:?}"
    );
    assert_eq!(
        patch::save(&mut client).unwrap().slots[0].app,
        "MELODY",
        "the first kept"
    );
}

#[test]
#[ignore = "prints an example file"]
fn print_an_example() {
    let mut client = patched();
    println!("{}", patch::save(&mut client).unwrap().to_toml().unwrap());
}
