//! The host's client against the module's real server, joined by an
//! in-memory port over a mock engine: the whole protocol, both sides, with
//! no hardware.

#![expect(
    clippy::unwrap_used,
    reason = "a test's panic is its failure report, helpers included"
)]

use std::cell::Cell;
use std::io::{self, Read, Write};
use std::rc::Rc;

use oc_core::platform::{CvChannel, Display as _};
use oc_core::profile::Stage;
use oc_core::testing::{MockEngine, mock_engine};
use oc_probe::client::{Client, ProbeError};
use oc_probe::render;
use oc_protocol::Error;
use oc_protocol::server::{Identity, Server};

/// The module end of the cable: what the host writes goes to the server,
/// what the server queues comes back; the engine ticks while the host waits.
struct Loopback {
    server: Server,
    engine: MockEngine,
    /// Reads that time out before any byte comes back, as a slow module's
    /// would: what the server queued waits for a later read. Shared, so a
    /// test sets it while the client holds the port.
    late_reads: Rc<Cell<usize>>,
    /// Writes cut short: half the frame reaches the module, then the port
    /// fails.
    cut_writes: Rc<Cell<usize>>,
    /// Whether the write after a cut one fails.
    failing: bool,
}

impl Loopback {
    fn new(can_reboot: bool) -> Self {
        Self {
            server: Server::new(Identity {
                firmware: "0.3.0",
                build: "abc1234",
                can_reboot,
                can_store: false,
            }),
            engine: mock_engine(0),
            late_reads: Rc::default(),
            cut_writes: Rc::default(),
            failing: false,
        }
    }
}

impl Write for Loopback {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if core::mem::take(&mut self.failing) {
            return Err(io::ErrorKind::TimedOut.into());
        }
        let bytes = if self.cut_writes.get() > 0 {
            self.cut_writes.set(self.cut_writes.get() - 1);
            self.failing = true;
            &bytes[..bytes.len() / 2]
        } else {
            bytes
        };
        self.server.receive(bytes, &mut self.engine);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Read for Loopback {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        if self.late_reads.get() > 0 {
            self.late_reads.set(self.late_reads.get() - 1);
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
    let mut client = Client::new(Loopback::new(true));
    let info = client.hello().unwrap();
    assert_eq!(
        (info.firmware.as_str(), info.build.as_str()),
        ("0.3.0", "abc1234")
    );
    client
}

#[test]
fn the_profile_comes_back_and_prints() {
    let mut client = session();
    // Waiting for a sample lets the engine tick.
    client.stream(3).unwrap();
    let _ = client.next_sample().unwrap();
    client.stream(0).unwrap();
    let profile = client.profile().unwrap();
    assert!(profile.stage(Stage::Tick).count() >= 3);
    let table = render::profile_table(&profile);
    assert!(table.contains("period"), "{table}");
    // The columns line up whatever the stage's name: every row's note starts
    // where the header's does. Section titles carry no numbers.
    let header = table.lines().next().unwrap();
    let notes = header.find("  what").unwrap();
    let rows: Vec<&str> = table
        .lines()
        .take_while(|line| !line.is_empty())
        .filter(|line| line.starts_with("  "))
        .collect();
    assert!(rows.len() >= 2, "{table}");
    assert!(
        rows.iter()
            .all(|row| row.get(notes..notes + 2) == Some("  ") && row.as_bytes()[notes - 1] != b' '),
        "{table}"
    );
    client.clear_profile().unwrap();
}

#[test]
fn a_stream_gives_samples_until_stopped() {
    let mut client = session();
    client.stream(5).unwrap();
    let first = client.next_sample().unwrap();
    let second = client.next_sample().unwrap();
    assert_eq!(second.tick - first.tick, 5);
    client.stream(0).unwrap();
    // Answers still come through, whatever samples were in flight.
    client.clear_profile().unwrap();
}

#[test]
fn a_forced_output_shows_in_the_samples() {
    let mut client = session();
    client.force_output(CvChannel::Three, Some(-2_000)).unwrap();
    client.stream(1).unwrap();
    let _ = client.next_sample().unwrap();
    let sample = client.next_sample().unwrap();
    assert_eq!(sample.cv_out[2], -2_000);
    assert!(render::sample_line(&sample).contains("-2000"));
}

#[test]
fn the_screen_comes_back_whole() {
    let mut client = session();
    let screen = client.screen().unwrap();
    let text = render::screen_text(&screen);
    assert_eq!(text.lines().count(), 32);
    let mut png = Vec::new();
    render::screen_png(&screen, 2, &mut png).unwrap();
    assert_eq!(&png[1..4], b"PNG");
}

#[test]
fn the_screen_matches_the_module_frame() {
    let mut client = session();
    let screen = client.screen().unwrap();
    let mut engine = client.into_inner().engine;
    assert_eq!(&screen, engine.parts_mut().4.frame_mut().as_bytes());
}

#[test]
fn refusals_are_errors() {
    let mut client = Client::new(Loopback::new(false));
    assert!(matches!(
        client.profile(),
        Err(ProbeError::Refused(Error::NoSession))
    ));
    client.hello().unwrap();
    assert!(matches!(
        client.reboot_to_loader(),
        Err(ProbeError::Refused(Error::Unsupported))
    ));
    // The session goes on after a refusal.
    client.force_output(CvChannel::One, Some(1)).unwrap();
}

#[test]
fn an_applet_is_found_described_and_set_by_name() {
    use oc_core::apps::ratchet::RatchetApp;
    use oc_probe::apps;
    use oc_protocol::ParamValue;

    let mut client = session();
    let list = client.apps().unwrap();
    assert_eq!(list.len(), oc_core::apps::AppId::ALL.len());
    assert!(
        list[0].running,
        "the tests' engine runs the diagnostic applet"
    );
    let ratchet = apps::find_app(&list, "ratchet").unwrap().clone();
    // Described before it runs, from a fresh one; set once it runs
    // (journal/D-046).
    let description = client.describe(ratchet.index).unwrap();
    client.select_app(ratchet.index, None).unwrap();
    let mode = apps::find_spec(&description.params, "mode").unwrap();
    assert_eq!(mode.choices, ["FIRST", "SPAN"]);
    let text = apps::description_text(&ratchet, &description, &apps::PortNames::default());
    assert!(text.contains("COUNT"), "{text}");
    assert!(text.contains("actions: BURST"), "{text}");

    let shape = apps::find_spec(&description.params, "shape")
        .unwrap()
        .clone();
    let value = apps::parse_value(&shape, "-1.5").unwrap();
    assert_eq!(
        client.set_param(ratchet.index, shape.index, value).unwrap(),
        ParamValue::Number(-15)
    );
    assert_eq!(
        client
            .into_inner()
            .engine
            .app::<RatchetApp>()
            .settings()
            .curve_tenths,
        -15
    );
}

#[test]
fn an_input_is_described_and_set_by_its_fields() {
    use oc_core::apps::supersaw::{Setting, SupersawApp};
    use oc_probe::apps;

    let mut client = session();
    let list = client.apps().unwrap();
    let supersaw = apps::find_app(&list, "supersaw").unwrap().clone();
    client.select_app(supersaw.index, None).unwrap();
    let description = client.describe(supersaw.index).unwrap();
    let detune = apps::find_spec(&description.params, "detune").unwrap();
    let input = detune.input.expect("DETUNE takes an input");
    assert_eq!(apps::input_text(&input, &apps::PortNames::default()), "--");
    let mut assign = input;
    for (field, text) in [
        ("input", "cv2"),
        ("mode", "mult"),
        ("op1", "mult 0.5"),
        ("op2", "ADD -0.25V"),
        ("op4", "max=5"),
    ] {
        assign = apps::parse_input_field(assign, field, text, &apps::PortNames::default()).unwrap();
    }
    let applied = client
        .set_assign(supersaw.index, detune.index, assign)
        .unwrap();
    // The line left blank before the last is closed up by the module.
    assert_eq!(applied.ops.lines(), 4);
    assign.ops.close_up();
    let text = "CV2 MULT mult=0.50 add=-0.25 max=+5.00";
    assert_eq!(
        apps::input_text(&applied, &apps::PortNames::default()),
        text
    );
    let description = client.describe(supersaw.index).unwrap();
    assert!(
        apps::description_text(&supersaw, &description, &apps::PortNames::default())
            .contains(&format!("CV {text}")),
        "the description shows it"
    );
    assert_eq!(
        client.get_assign(supersaw.index, detune.index).unwrap(),
        assign
    );
    assert!(apps::parse_input_field(assign, "input", "cv5", &apps::PortNames::default()).is_err());
    for (field, text) in [
        ("gain", "1"),
        ("op5", "add 1"),
        ("op1", "gain 1"),
        ("op1", "add"),
    ] {
        let read = apps::parse_input_field(assign, field, text, &apps::PortNames::default());
        assert!(read.is_err(), "{field}={text}");
    }
    assert!(matches!(
        client.set_assign(
            supersaw.index,
            detune.index,
            apps::parse_input_field(assign, "op1", "mult 3", &apps::PortNames::default()).unwrap()
        ),
        Err(ProbeError::Refused(Error::Refused(
            oc_protocol::Refused::OutOfRange
        )))
    ));
    let module = client.into_inner();
    assert_eq!(
        module
            .engine
            .app::<SupersawApp>()
            .assign(Setting::Detune, &module.engine.assigned::<SupersawApp>()),
        Some(assign)
    );
}

#[test]
fn an_applet_selected_from_afar_runs() {
    let mut client = session();
    let list = client.apps().unwrap();
    let tone = oc_probe::apps::find_app(&list, "tone").unwrap().index;
    client.select_app(tone, None).unwrap();
    let list = client.apps().unwrap();
    assert!(list[usize::from(tone)].running);
    assert!(matches!(
        client.describe(99),
        Err(ProbeError::Refused(Error::NoSuchApp))
    ));
}

#[test]
fn a_late_answer_is_not_taken_for_the_next_one() {
    use oc_protocol::{ParamValue, Target};

    // Replies are matched by their order: one that comes after its request
    // timed out must not answer the next request (issue #83).
    let loopback = Loopback::new(true);
    let late_reads = Rc::clone(&loopback.late_reads);
    let mut client = Client::new(loopback);
    client.hello().unwrap();
    let list = client.apps().unwrap();
    let ratchet = oc_probe::apps::find_app(&list, "ratchet").unwrap().index;
    client.select_app(ratchet, None).unwrap();
    let description = client.describe(ratchet).unwrap();
    let shape = oc_probe::apps::find_spec(&description.params, "shape")
        .unwrap()
        .index;
    let count = oc_probe::apps::find_spec(&description.params, "count")
        .unwrap()
        .index;
    client
        .set_param(ratchet, shape, ParamValue::Number(-15))
        .unwrap();
    let wanted = client.get_param(ratchet, count).unwrap();
    assert_ne!(wanted, ParamValue::Number(-15), "the two values differ");

    late_reads.set(1);
    assert!(matches!(
        client.get_param(ratchet, shape),
        Err(ProbeError::Timeout)
    ));
    assert_eq!(
        client.get_param(Target::App(ratchet), count).unwrap(),
        wanted,
        "COUNT's own value, not SHAPE's late one"
    );
    client.clear_profile().unwrap();
}

#[test]
fn a_late_hello_is_not_taken_for_the_next_answer() {
    let loopback = Loopback::new(true);
    loopback.late_reads.set(1);
    let mut client = Client::new(loopback);
    assert!(matches!(client.hello(), Err(ProbeError::Timeout)));
    client.hello().unwrap();
    // Both hellos' answers are behind: the next request gets its own.
    client.clear_profile().unwrap();
    client.force_output(CvChannel::One, Some(1)).unwrap();
}

#[test]
fn a_request_cut_short_neither_swallows_the_resync_nor_acts() {
    // A frame cut by a failed write has no end: the resync's hello must
    // not be read as its rest (issue #83, review).
    let loopback = Loopback::new(true);
    let cut_writes = Rc::clone(&loopback.cut_writes);
    let mut client = Client::new(loopback);
    client.hello().unwrap();
    cut_writes.set(1);
    assert!(matches!(
        client.force_output(CvChannel::One, Some(1_000)),
        Err(ProbeError::Timeout)
    ));
    for _ in 0..3 {
        client.clear_profile().unwrap();
    }
    assert_eq!(
        client.into_inner().engine.forced_outputs()[0],
        None,
        "the cut request did nothing"
    );
}
