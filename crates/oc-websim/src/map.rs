//! The patch the simulator runs, drawn as a Mermaid flowchart for the page
//! (journal/D-064).
//!
//! The patch is read as `cargo probe save` reads a module's: the probe's
//! client asks the module's own server, here over the simulator in memory.
//! Every request it makes only reads, and the server answers a read as it
//! receives it, so the session never ticks the simulator: drawing the map
//! leaves the time, the sound and the patch as they were. A request left
//! unanswered fails the map rather than wait.
//!
//! After the map's own comments, which name the source of each edge as the
//! patch file does (`%% source e3 1:TRG2`), one more comment per source
//! gives its place in [`crate::signals`]' block (`%% signal 1:TRG2 14`),
//! so that the page lights each edge with what it carries, and the clock's
//! beat, whichever ratio its edges carry (`%% beat 69`). The map is told
//! which of the applets' inputs read a trigger, as their descriptions say,
//! for the page's rhythm grid (`%% trigger e3`).

use std::io::{self, Read, Write};

use std::collections::BTreeSet;
use std::fmt::Write as _;

use oc_core::apps::InputSource;
use oc_core::shared::clock::Ratio;
use oc_probe::apps::{PortNames, parse_input_source, parse_jack};
use oc_probe::client::Client;
use oc_probe::patch;
use oc_protocol::Target;
use oc_protocol::server::{Identity, Server};
use oc_sim::Simulator;

use crate::signals::SourceIndex;

/// The flowchart of the patch `simulator` runs, or `None` when its server
/// does not answer, which would be a bug.
pub fn patch_map(simulator: &mut Simulator) -> Option<String> {
    let mut client = session(simulator)?;
    // The applets' own state is no link: a request a slot the fewer.
    let patch = patch::save_without_state(&mut client).ok()?;
    let instances = client.instances().ok()?;
    let mut triggers = BTreeSet::new();
    for instance in &instances {
        let description = client.describe(Target::Instance(instance.position)).ok()?;
        for input in description.inputs.into_iter().filter(|input| input.trigger) {
            triggers.insert((instance.position + 1, input.name));
        }
    }
    let ports = PortNames::of(&instances);
    let mut map = oc_probe::map::mermaid_with(&patch, |slot, name| {
        triggers.contains(&(slot, name.to_owned()))
    });
    let sources: BTreeSet<String> = map
        .lines()
        .filter_map(|line| line.trim().strip_prefix("%% source e"))
        .filter_map(|rest| rest.split_once(' ').map(|(_, source)| source.to_owned()))
        .collect();
    for source in sources {
        if let Some(index) = signal_of(&source, &ports) {
            let _ = writeln!(map, "  %% signal {source} {}", index.get());
        }
    }
    if let Some(beat) = SourceIndex::of(InputSource::Clock(Ratio::ONE)) {
        let _ = writeln!(map, "  %% beat {}", beat.get());
    }
    Some(map)
}

/// A probe session with `simulator`, past its hello, over a cable that
/// never ticks; `None` when the server does not answer the hello.
pub(crate) fn session(simulator: &mut Simulator) -> Option<Client<Cable<'_>>> {
    let mut client = Client::new(Cable {
        server: Server::new(Identity {
            firmware: env!("CARGO_PKG_VERSION"),
            build: "websim",
            can_reboot: false,
            // A flash request would wait for a tick: none is made here.
            can_store: false,
        }),
        simulator,
    });
    client.hello().ok()?;
    Some(client)
}

/// Where the signal the patch file names `source` is watched: a CV jack,
/// or what a trigger input may read, which takes in every other source.
fn signal_of(source: &str, ports: &PortNames) -> Option<SourceIndex> {
    if let Ok(jack) = parse_jack(source, false) {
        return SourceIndex::cv(usize::from(jack));
    }
    SourceIndex::of(parse_input_source(source, true, ports).ok()?)
}

/// The module end of a cable in memory that never ticks: the server over
/// the simulator, answering what it has answered already.
pub(crate) struct Cable<'a> {
    server: Server,
    simulator: &'a mut Simulator,
}

impl Write for Cable<'_> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.server.receive(bytes, self.simulator.engine_mut());
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Read for Cable<'_> {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        let waiting = self.server.outgoing().peek(out.len());
        if waiting.is_empty() {
            return Err(io::ErrorKind::TimedOut.into());
        }
        let count = waiting.len();
        out[..count].copy_from_slice(waiting);
        self.server.outgoing().consume(count);
        // As the firmware does each time it sends: a request held back for
        // room is served now.
        self.server.serve_waiting(self.simulator.engine_mut());
        Ok(count)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use oc_core::apps::InputSource;
    use oc_core::shared::clock::Ratio;
    use oc_probe::patch::{Patch, SlotPatch};

    use super::*;

    #[test]
    fn the_map_shows_what_the_simulator_runs_and_leaves_it_untouched() {
        let mut simulator = Simulator::new();
        let mut outputs = BTreeMap::new();
        outputs.insert("OUT".to_owned(), "B".to_owned());
        let mut inputs = BTreeMap::new();
        inputs.insert("TRIG".to_owned(), "CLKx2".to_owned());
        let wanted = Patch {
            slots: vec![SlotPatch {
                slot: 2,
                app: "MORTAR".to_owned(),
                outputs,
                inputs,
                params: BTreeMap::new(),
                assigns: BTreeMap::new(),
                state: None,
            }],
            ..Patch::empty()
        };
        let mut client = Client::new(Cable {
            server: Server::new(Identity {
                firmware: "test",
                build: "test",
                can_reboot: false,
                can_store: false,
            }),
            simulator: &mut simulator,
        });
        client.hello().expect("the server answers a hello at once");
        let skipped = patch::load(&mut client, &wanted).expect("the patch loads");
        assert!(skipped.is_empty(), "{skipped:?}");
        drop(client);

        let ticks = simulator.tick_count();
        let map = patch_map(&mut simulator).expect("every read is answered at once");
        assert_eq!(
            simulator.tick_count(),
            ticks,
            "the map ticked the simulator"
        );
        let lines: Vec<&str> = map.lines().map(str::trim).collect();
        for line in [
            r#"S2("@2 MORTAR")"#,
            // `ACC` reads `TR2` as `MORTAR` starts.
            r#"TR2 e0@-->|"ACC"| S2"#,
            r#"CLK e1@-->|"x2 → TRIG"| S2"#,
            r#"S2 e2@==>|"OUT"| OUT_B"#,
            "%% source e0 TR2",
            "%% source e1 CLKx2",
            "%% source e2 2:OUT",
            // Slot 2's first port after slot 1's twelve; the jacks after
            // the 48 ports and the 12 cells; the clock after the jacks.
            "%% signal 2:OUT 12",
            "%% signal TR2 61",
        ] {
            assert!(lines.contains(&line), "no `{line}` in:\n{map}");
        }
        // The clock at its own ratio.
        let twice = Ratio::times(2).expect("the clock gives x2");
        let place = SourceIndex::of(InputSource::Clock(twice)).unwrap().get();
        let line = format!("%% signal CLKx2 {place}");
        assert!(lines.contains(&line.as_str()), "no `{line}` in:\n{map}");
        // `TRIG` reads a trigger, as `MORTAR`'s description says; the beat
        // is the clock at x1, whatever ratio the edges read.
        assert!(lines.contains(&"%% trigger e1"), "{map}");
        let beat = SourceIndex::of(InputSource::Clock(Ratio::ONE))
            .unwrap()
            .get();
        let line = format!("%% beat {beat}");
        assert!(lines.contains(&line.as_str()), "no `{line}` in:\n{map}");
    }
}
