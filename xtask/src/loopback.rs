//! A probe session with a simulator in memory: the module's own server
//! (`oc_protocol::server`) over the simulator instead of a USB port, so a
//! tool reads or writes the simulator's patch as `cargo probe` does the
//! module's (journal/D-050, D-064). The demos load their patches through
//! it, the export of a patches image reads them back.

use std::io::{self, Read, Write};

use anyhow::{Context, Result};
use oc_probe::client::Client;
use oc_protocol::server::{Identity, Server};
use oc_sim::Simulator;

/// Ticks a request may take to be answered, past which the tool fails
/// rather than wait.
const PATIENCE_TICKS: u32 = 2_000;

/// The module end of an in-memory cable: the server over a simulator, as
/// the firmware serves its USB port (`crates/oc-probe/tests/patch.rs`).
pub(crate) struct Loopback {
    server: Server,
    /// The simulator the session talks to, given back by
    /// [`Client::into_inner`].
    pub(crate) simulator: Simulator,
}

impl Write for Loopback {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.server.receive(bytes, self.simulator.engine_mut());
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Read for Loopback {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        for _ in 0..PATIENCE_TICKS {
            let waiting = self.server.outgoing().peek(out.len());
            if !waiting.is_empty() {
                let count = waiting.len();
                out[..count].copy_from_slice(waiting);
                self.server.outgoing().consume(count);
                // As the firmware does each time it sends: a request held
                // back for room is served now (journal/D-029).
                self.server.serve_waiting(self.simulator.engine_mut());
                return Ok(count);
            }
            let report = self.simulator.step();
            self.server.after_tick(&report, self.simulator.engine_mut());
            // As the firmware's loop serves the port after the flash: a
            // write the host waits for is answered once the step served it.
            self.server.serve_waiting(self.simulator.engine_mut());
        }
        Err(io::ErrorKind::TimedOut.into())
    }
}

/// A probe session with `simulator`, past its hello.
pub(crate) fn session(simulator: Simulator) -> Result<Client<Loopback>> {
    let mut client = Client::new(Loopback {
        server: Server::new(Identity {
            firmware: env!("CARGO_PKG_VERSION"),
            build: "xtask",
            can_reboot: false,
            // The simulator serves the flash requests between its ticks.
            can_store: true,
        }),
        simulator,
    });
    client
        .hello()
        .context("the simulator's server did not answer")?;
    Ok(client)
}
