//! The browser simulator's demos (journal/D-064): a patch file, captured on
//! the module by `cargo probe save` or composed for the page, turned into a
//! patches image the page boots with.
//!
//! The patch file is loaded the way `cargo probe load` loads it on the module:
//! through the module's own server (`oc_protocol::server`), here over the
//! simulator instead of a USB port, so a demo plays what the module plays from
//! the same file. It is then saved in the first patch slot, the one the
//! simulator loads at start, and checked: a simulator started on the image
//! must save the same patch again.

use std::fs;
use std::io;
use std::path::Path;

use anyhow::{Context, Result, bail};
use oc_core::patch::store::Started;
use oc_core::patch::{PatchName, PatchOutcome, PatchRequest, PatchSlot};
use oc_core::splash;
use oc_probe::patch::{self, Patch};
use oc_sim::Simulator;

use crate::loopback::session;

/// The demos' directory, under `web/sim/` and `dist/web/sim/`.
pub(crate) const DEMOS_DIR: &str = "demos";

/// The page's list of demos, with each one's inputs and routes.
const INDEX: &str = "index.json";

/// The slot a demo's patch is saved in.
const SLOT: usize = 0;

/// The name a demo's patch takes on the module's patch page: its file's
/// stem, `acid-jam` as `ACID JAM`.
fn patch_name(stem: &str) -> PatchName {
    PatchName::from_text(&stem.replace(['-', '_'], " "))
}

/// The patches image of the patch in `text`, saved under `name`.
///
/// The simulators stay in their boot splash, which holds the applets still:
/// playing, one that redraws its steps (`CHANGE`) would no longer have those
/// of the file, nor the same ones from one reading to the next.
pub(crate) fn image(text: &str, name: PatchName) -> Result<Vec<u8>> {
    let wanted = Patch::from_toml(text).map_err(anyhow::Error::msg)?;
    let mut client = session(Simulator::new())?;
    let skipped = patch::load(&mut client, &wanted)?;
    if !skipped.is_empty() {
        bail!("the simulator passed over: {}", skipped.join("; "));
    }
    let loaded = patch::save(&mut client)?;

    let mut simulator = client.into_inner().simulator;
    simulator.request_patch(PatchRequest::Save(PatchSlot::ALL[SLOT], name));
    simulator.step_many(2);
    if simulator.tick_count() >= u64::from(splash::DURATION_MICROS / 1_000) {
        bail!("the boot splash ended before the patch was read and stored");
    }
    let image = simulator.patches_image().to_vec();

    let mut fresh = Simulator::new();
    let started = fresh
        .keep_patches_image(Some(&image))
        .map_err(|error| anyhow::anyhow!("{error:?}"))?;
    if started != Started::Loaded(PatchSlot::ALL[SLOT], PatchOutcome::Loaded) {
        bail!("a simulator started on the image did not load the demo: {started:?}");
    }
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
    use std::path::{Path, PathBuf};

    use oc_probe::patch::{self, Patch};
    use oc_sim::Simulator;

    use super::{DEMOS_DIR, image, patch_name, session};

    /// The page's demos, in the repository.
    fn demos() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../web/sim")
            .join(DEMOS_DIR)
    }

    #[test]
    fn a_demo_is_named_after_its_file() {
        assert_eq!(patch_name("acid-jam").as_str(), "ACID JAM");
    }

    /// Every demo the page offers loads whole on the simulator and comes
    /// back from its image.
    #[test]
    fn every_demo_builds() {
        let mut count = 0;
        for entry in std::fs::read_dir(demos()).unwrap() {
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

    /// A patch that redraws its steps as it plays builds all the same, and
    /// the image holds the steps of the file: `NOTES` redrawing every step
    /// it plays, its steps saved as the probe saves them.
    #[test]
    fn a_demo_that_never_repeats_builds_as_its_file_has_it() {
        let restless = Patch::from_toml(
            "format = 3\nfocus = 1\n\n[[slot]]\nslot = 1\napp = \"NOTES\"\n\n\
             [slot.inputs]\nCLOCK = \"CLKx4\"\n\n[slot.params]\nCHANGE = \"100\"\n",
        )
        .unwrap();
        let mut client = session(Simulator::new()).unwrap();
        let skipped = patch::load(&mut client, &restless).unwrap();
        assert_eq!(skipped, Vec::<String>::new(), "loaded whole");
        let wanted = patch::save(&mut client).unwrap();
        assert!(wanted.slots[0].state.is_some(), "NOTES saves its steps");
        let image = image(&wanted.to_toml().unwrap(), patch_name("restless")).unwrap();
        let mut simulator = Simulator::new();
        simulator.keep_patches_image(Some(&image)).unwrap();
        let built = patch::save(&mut session(simulator).unwrap()).unwrap();
        assert_eq!(built.slots[0].params.get("CHANGE"), Some(&"100".into()));
        assert_eq!(built.slots[0].state, wanted.slots[0].state);
    }
}
