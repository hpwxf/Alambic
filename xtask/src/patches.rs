//! The patches of a patches image as patch files (journal/D-050, D-060):
//! `cargo xtask patches export patches.bin out/` writes the patch of every
//! slot of the image to a TOML file, the one `cargo probe save` writes and
//! `cargo probe load` puts back on the module.
//!
//! The image is what the browser simulator's *Download patches* gives, the
//! native simulator keeps with `--patches`, or a demo's `.patches`: the 44
//! KiB patch flash the module keeps (journal/D-060), as the browser keeps
//! and downloads it (journal/D-064). A simulator is started on the image;
//! its slots are listed and loaded, and each patch read, through the
//! module's own probe server, with the requests `cargo probe` sends the
//! module: an export says what the module would play.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use oc_core::patch::store::Started;
use oc_core::patch::{PatchOutcome, PatchSlot, SlotContent};
use oc_probe::patch;
use oc_protocol::{SlotOp, Stored};
use oc_sim::Simulator;

use crate::loopback::session;

/// What one slot of an image became.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Exported {
    /// Written to this file; `partial` when the simulator passed over a
    /// name or a value it does not know, as the module's `IN PART`.
    Written { path: PathBuf, partial: bool },
    /// A record this firmware cannot read, or did not load: left out, with
    /// what the load said.
    LeftOut(PatchSlot, String),
}

/// The file the patch of `slot`, named `name`, is written to: `03-acid-jam.toml`.
fn file_name(slot: PatchSlot, name: &str) -> String {
    let mut stem = String::new();
    for character in name.trim().chars() {
        if character.is_ascii_alphanumeric() {
            stem.push(character.to_ascii_lowercase());
        } else if !stem.ends_with('-') {
            stem.push('-');
        }
    }
    let stem = stem.trim_matches('-');
    let stem = if stem.is_empty() { "patch" } else { stem };
    format!("{:02}-{stem}.toml", slot.number())
}

/// Writes the patch of every slot of `image` into `out`, one TOML file
/// each, the empty slots left out; says what each slot became.
///
/// The slots are listed and loaded through the probe, as `cargo probe slot`
/// does on the module, and each patch read as `cargo probe save` reads it.
pub(crate) fn export(image: &[u8], out: &Path) -> Result<Vec<Exported>> {
    let mut simulator = Simulator::new();
    let started = simulator.keep_patches_image(Some(image)).map_err(|size| {
        anyhow::anyhow!(
            "{} bytes, not a {}-byte patches image",
            size.actual,
            size.expected
        )
    })?;
    if let Started::Failed(error) = started {
        bail!("its patches cannot be read ({error:?}): not a patches image, or a damaged one");
    }
    simulator.skip_splash();
    let mut client = session(simulator)?;
    let slots = client.slots().context("cannot list the slots")?;
    fs::create_dir_all(out).with_context(|| format!("cannot create {}", out.display()))?;

    let mut exported = Vec::new();
    for (slot, content) in PatchSlot::ALL.into_iter().zip(slots) {
        let name = match content {
            SlotContent::Empty => continue,
            SlotContent::Unreadable => {
                exported.push(Exported::LeftOut(slot, "unreadable".to_owned()));
                continue;
            }
            SlotContent::Patch(name) => name,
        };
        let index = u8::try_from(slot.index()).context("a slot past 255")?;
        let partial = match client
            .slot(SlotOp::Load { slot: index })
            .with_context(|| format!("slot {}: cannot load it", slot.number()))?
        {
            Stored::Patch(PatchOutcome::Loaded) => false,
            Stored::Patch(PatchOutcome::Partial) => true,
            other => {
                exported.push(Exported::LeftOut(slot, format!("{other:?}")));
                continue;
            }
        };
        let patch = patch::save(&mut client)
            .with_context(|| format!("slot {}: cannot read its patch", slot.number()))?;
        let text = patch.to_toml().map_err(anyhow::Error::msg)?;
        let file = out.join(file_name(slot, name.as_str()));
        fs::write(&file, text).with_context(|| format!("cannot write {}", file.display()))?;
        exported.push(Exported::Written {
            path: file,
            partial,
        });
    }
    Ok(exported)
}

/// `cargo xtask patches export`: reads `image`, writes into `out`, says
/// what each slot became.
pub(crate) fn export_command(image: &Path, out: &Path) -> Result<()> {
    let bytes = fs::read(image).with_context(|| format!("cannot read {}", image.display()))?;
    let exported = export(&bytes, out).with_context(|| format!("{}", image.display()))?;
    if exported.is_empty() {
        println!("{}: no patch in it", image.display());
    }
    for each in exported {
        match each {
            Exported::Written { path, partial } => {
                let part = if partial {
                    " (in part: a name or a value this firmware does not know was passed over)"
                } else {
                    ""
                };
                println!("{}{part}", path.display());
            }
            Exported::LeftOut(slot, why) => {
                println!("slot {}: left out ({why})", slot.number());
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;

    use oc_core::patch::{PatchName, PatchSlot};

    use super::{Exported, export, file_name};
    use crate::demos;

    /// A directory of this test's own, emptied first.
    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("oc-patches-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// A line of `NOTES` on the clock: a patch with steps of its own, as
    /// the probe saves them.
    const LINE: &str = "format = 3\nfocus = 1\n\n[[slot]]\nslot = 1\napp = \"NOTES\"\n\n\
                        [slot.inputs]\nCLOCK = \"CLKx4\"\n";

    /// `TONE` alone: a patch with no steps.
    const TONE: &str = "format = 3\nfocus = 1\n\n[[slot]]\nslot = 1\napp = \"TONE\"\n";

    #[test]
    fn a_file_is_named_after_its_slot_and_its_patch() {
        let slot = PatchSlot::ALL[2];
        assert_eq!(file_name(slot, "ACID JAM"), "03-acid-jam.toml");
        assert_eq!(file_name(slot, " A/B  C "), "03-a-b-c.toml");
        assert_eq!(file_name(slot, "   "), "03-patch.toml");
    }

    /// A patch's image gives back a patch file that builds the same image
    /// again: what the export writes is what `cargo probe load` takes.
    #[test]
    fn an_exported_patch_builds_its_image_again() {
        let name = PatchName::from_text("LINE");
        let image = demos::image(LINE, name).unwrap();
        let out = scratch("export");
        let exported = export(&image, &out).unwrap();
        let [Exported::Written { path, partial }] = exported.as_slice() else {
            panic!("one patch expected: {exported:?}");
        };
        assert!(!partial, "loaded whole");
        assert_eq!(path.file_name().unwrap(), "01-line.toml");
        let text = fs::read_to_string(path).unwrap();
        assert_eq!(demos::image(&text, name).unwrap(), image);
        fs::remove_dir_all(&out).unwrap();
    }

    /// The image of `first` in slot 1 and `second` in slot 2, saved last:
    /// the one the simulator loads at start.
    fn two_slots(first: &str, second: &str) -> Vec<u8> {
        use oc_probe::patch::{self as probe_patch, Patch};
        use oc_protocol::{SlotOp, Stored};
        use oc_sim::Simulator;

        let image = demos::image(first, PatchName::from_text("FIRST")).unwrap();
        let mut simulator = Simulator::new();
        simulator.keep_patches_image(Some(&image)).unwrap();
        simulator.skip_splash();
        let mut client = crate::loopback::session(simulator).unwrap();
        let skipped = probe_patch::load(&mut client, &Patch::from_toml(second).unwrap()).unwrap();
        assert_eq!(skipped, Vec::<String>::new(), "loaded whole");
        let saved = client
            .slot(SlotOp::Save {
                slot: 1,
                name: PatchName::from_text("SECOND"),
            })
            .unwrap();
        assert_eq!(saved, Stored::Patch(oc_core::patch::PatchOutcome::Saved));
        client.into_inner().simulator.patches_image().to_vec()
    }

    /// Each file holds its own slot's patch, not the one loaded at start.
    #[test]
    fn each_slot_gives_its_own_patch() {
        let alone = |text: &str, name: &str| {
            let image = demos::image(text, PatchName::from_text("X")).unwrap();
            let out = scratch(name);
            export(&image, &out).unwrap();
            let text = fs::read_to_string(out.join("01-x.toml")).unwrap();
            fs::remove_dir_all(&out).unwrap();
            text
        };
        let out = scratch("two");
        let exported = export(&two_slots(LINE, TONE), &out).unwrap();
        assert_eq!(exported.len(), 2, "{exported:?}");
        assert_eq!(
            fs::read_to_string(out.join("01-first.toml")).unwrap(),
            alone(LINE, "line")
        );
        assert_eq!(
            fs::read_to_string(out.join("02-second.toml")).unwrap(),
            alone(TONE, "tone")
        );
        fs::remove_dir_all(&out).unwrap();
    }

    #[test]
    fn a_damaged_image_is_refused_not_taken_for_empty() {
        let out = scratch("damaged");
        let zeros = vec![0; oc_core::testing::PATCH_MEMORY_FLASH_BYTES];
        let error = export(&zeros, &out).unwrap_err().to_string();
        assert!(error.contains("cannot be read"), "{error}");
        assert!(
            fs::read_dir(&out).unwrap().next().is_none(),
            "nothing written"
        );
        fs::remove_dir_all(&out).unwrap();
    }

    #[test]
    fn an_image_of_the_wrong_size_is_refused() {
        let out = scratch("wrong");
        let error = export(&[0; 100], &out).unwrap_err().to_string();
        assert!(error.contains("not a"), "{error}");
        fs::remove_dir_all(&out).unwrap();
    }

    #[test]
    fn an_empty_image_exports_nothing() {
        let out = scratch("empty");
        let blank = vec![0xFF; oc_core::testing::PATCH_MEMORY_FLASH_BYTES];
        assert_eq!(export(&blank, &out).unwrap(), []);
        fs::remove_dir_all(&out).unwrap();
    }
}
