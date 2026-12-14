//! The browser simulator's demos (journal/D-064): a patch captured on the
//! module by `cargo probe save`, turned into a patches image the page
//! boots with.
//!
//! The patch file is loaded the way `cargo probe load` loads it on the
//! module: through the module's own server (`oc_protocol::server`), here
//! over the simulator instead of a USB port, so a demo plays what the
//! module played. It is then saved in the first patch slot, the one the
//! simulator loads at start, and checked: a simulator started on the image
//! must save the same patch again.

use std::fs;
use std::io::{self, Read, Write};
use std::path::Path;

use anyhow::{Context, Result, bail};
use oc_core::patch::store::Started;
use oc_core::patch::{PatchName, PatchOutcome, PatchRequest, PatchSlot};
use oc_probe::client::Client;
use oc_probe::patch::{self, Patch};
use oc_protocol::server::{Identity, Server};
use oc_sim::Simulator;

/// The demos' directory, under `web/sim/` and `dist/web/sim/`.
pub(crate) const DEMOS_DIR: &str = "demos";

/// The page's list of demos, with each one's inputs and routes.
const INDEX: &str = "index.json";

/// The slot a demo's patch is saved in.
const SLOT: usize = 0;

/// Ticks a request may take to be answered, past which the build fails
/// rather than wait.
const PATIENCE_TICKS: u32 = 2_000;

/// The module end of an in-memory cable: the server over a simulator, as
/// the firmware serves its USB port (`crates/oc-probe/tests/patch.rs`).
struct Loopback {
    server: Server,
    simulator: Simulator,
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
fn session(simulator: Simulator) -> Result<Client<Loopback>> {
    let mut client = Client::new(Loopback {
        server: Server::new(Identity {
            firmware: env!("CARGO_PKG_VERSION"),
            build: "demo",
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

/// The name a demo's patch takes on the module's patch page: its file's
/// stem, `acid-jam` as `ACID JAM`.
fn patch_name(stem: &str) -> PatchName {
    PatchName::from_text(&stem.replace(['-', '_'], " "))
}

/// The patches image of the patch in `text`, saved under `name`.
pub(crate) fn image(text: &str, name: PatchName) -> Result<Vec<u8>> {
    let wanted = Patch::from_toml(text).map_err(anyhow::Error::msg)?;
    let mut simulator = Simulator::new();
    simulator.skip_splash();
    let mut client = session(simulator)?;
    let skipped = patch::load(&mut client, &wanted)?;
    if !skipped.is_empty() {
        bail!("the simulator passed over: {}", skipped.join("; "));
    }
    let loaded = patch::save(&mut client)?;

    let mut simulator = client.into_inner().simulator;
    simulator.request_patch(PatchRequest::Save(PatchSlot::ALL[SLOT], name));
    simulator.step_many(2);
    let image = simulator.patches_image().to_vec();

    let mut fresh = Simulator::new();
    let started = fresh
        .keep_patches_image(Some(&image))
        .map_err(|error| anyhow::anyhow!("{error:?}"))?;
    if started != Started::Loaded(PatchSlot::ALL[SLOT], PatchOutcome::Loaded) {
        bail!("a simulator started on the image did not load the demo: {started:?}");
    }
    fresh.skip_splash();
    let again = patch::save(&mut session(fresh)?)?;
    if again != loaded {
        bail!("the patch saved from the image differs from the one loaded");
    }
    Ok(image)
}

/// Builds every `web/sim/demos/*.toml` into `out` as `<stem>.patches`, and
/// copies the list and the patch files beside them.
pub(crate) fn build(from: &Path, out: &Path) -> Result<usize> {
    let index = fs::read_to_string(from.join(INDEX))
        .with_context(|| format!("cannot read {}", from.join(INDEX).display()))?;
    fs::create_dir_all(out).with_context(|| format!("cannot create {}", out.display()))?;
    fs::write(out.join(INDEX), &index)?;
    let mut built = 0;
    let mut entries: Vec<_> = fs::read_dir(from)?.collect::<io::Result<_>>()?;
    entries.sort_by_key(fs::DirEntry::file_name);
    for entry in entries {
        let path = entry.path();
        if path.extension().is_none_or(|extension| extension != "toml") {
            continue;
        }
        let Some(stem) = path.file_stem().and_then(|stem| stem.to_str()) else {
            continue;
        };
        if !index.contains(&format!("\"{stem}\"")) {
            bail!("{} is not listed in {INDEX}", path.display());
        }
        let text = fs::read_to_string(&path)?;
        let image = image(&text, patch_name(stem)).with_context(|| format!("demo {stem}"))?;
        fs::write(out.join(format!("{stem}.patches")), image)?;
        fs::write(out.join(format!("{stem}.toml")), text)?;
        built += 1;
    }
    Ok(built)
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{DEMOS_DIR, image, patch_name};

    #[test]
    fn a_demo_is_named_after_its_file() {
        assert_eq!(patch_name("acid-jam").as_str(), "ACID JAM");
    }

    /// Every demo the page offers loads whole on the simulator and comes
    /// back from its image.
    #[test]
    fn every_demo_builds() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../web/sim")
            .join(DEMOS_DIR);
        let mut count = 0;
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path
                .extension()
                .is_some_and(|extension| extension == "toml")
            {
                let text = std::fs::read_to_string(&path).unwrap();
                image(&text, patch_name("demo")).unwrap();
                count += 1;
            }
        }
        assert!(count > 0, "no demo found");
    }
}
