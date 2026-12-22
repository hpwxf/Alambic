//! A patch file loaded into the simulator, as `cargo probe load` loads one
//! into a module (journal/D-064, D-050): the text read as the patch file,
//! then sent through the module's own server, over the cable of
//! [`crate::map`] that never ticks. What the simulator runs is replaced;
//! its patch slots and the settings are not.

use oc_probe::patch::{self, Patch};
use oc_sim::Simulator;

use crate::map::session;

/// Why a patch file did not load.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refused {
    /// The text is not a patch file, said in words: nothing changed.
    NotAPatch(String),
    /// The load stopped part-way, said in words: the simulator runs the
    /// part loaded before the stop, its slots emptied first.
    Stopped(String),
}

/// Loads the patch file `text` into `simulator`, and says what it passed
/// over, as `cargo probe load` does: a table it does not know, a slot or an
/// applet the module does not have, a value it refused.
///
/// # Errors
///
/// [`Refused`] when the text is not a patch file, or the load stopped.
pub fn load(simulator: &mut Simulator, text: &str) -> Result<Vec<String>, Refused> {
    let patch = Patch::from_toml(text).map_err(Refused::NotAPatch)?;
    let Some(mut client) = session(simulator) else {
        return Err(Refused::Stopped("the module did not answer".to_owned()));
    };
    patch::load(&mut client, &patch).map_err(|error| Refused::Stopped(error.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::patch_map;

    /// A demo of the page, as its file is.
    fn demo(name: &str) -> String {
        let path = format!(
            "{}/../../web/sim/demos/{name}.toml",
            env!("CARGO_MANIFEST_DIR")
        );
        std::fs::read_to_string(path).expect("the demo's file")
    }

    #[test]
    fn a_demo_file_loads_and_runs() {
        let mut simulator = Simulator::new();
        let skipped = load(&mut simulator, &demo("electro")).expect("the demo loads");
        assert!(skipped.is_empty(), "{skipped:?}");
        let map = patch_map(&mut simulator).expect("the map");
        for applet in ["@1 CATALYST", "@2 NOTES", "@3 MORTAR", "@4 ACIDITY"] {
            assert!(map.contains(applet), "no {applet} in:\n{map}");
        }
        assert!(map.contains("120 BPM"), "{map}");
    }

    #[test]
    fn what_the_module_lacks_is_passed_over_and_said() {
        let mut simulator = Simulator::new();
        let text = "format = 3\nfocus = 1\n\n[[slot]]\nslot = 1\napp = \"MORTAR\"\n\n\
                    [[slot]]\nslot = 2\napp = \"NO SUCH APPLET\"\n\n[nonsense]\nx = 1\n";
        let skipped = load(&mut simulator, text).expect("loads what it can");
        assert!(
            skipped.iter().any(|line| line.contains("NO SUCH APPLET")),
            "{skipped:?}"
        );
        assert!(
            skipped.iter().any(|line| line.contains("nonsense")),
            "{skipped:?}"
        );
        let map = patch_map(&mut simulator).expect("the map");
        assert!(map.contains("@1 MORTAR"), "{map}");
    }

    #[test]
    fn text_that_is_no_patch_changes_nothing() {
        let mut simulator = Simulator::new();
        load(&mut simulator, &demo("groove")).expect("the demo loads");
        let before = patch_map(&mut simulator);
        for text in ["", "this is not toml [", "format = 99\n"] {
            assert!(
                matches!(load(&mut simulator, text), Err(Refused::NotAPatch(_))),
                "{text:?}"
            );
        }
        assert_eq!(patch_map(&mut simulator), before, "the patch is as it was");
    }
}
