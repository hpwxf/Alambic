//! Enforces the applet layout rule (journal/D-063).
//!
//! Every applet is a directory, `crates/oc-core/src/apps/<name>/`, holding
//! its `mod.rs` and its user guide, `README.md`. The guides used to be
//! written when someone thought of it, and seven applets had none; a test
//! turns the rule into a build failure, like the pin rule (journal/D-007).
//!
//! An applet is a module of `oc_core::apps` with a type that implements
//! `App`, found by its `impl App for` line, the same definition
//! `cargo xtask size` uses (journal/D-052).

use std::fs;
use std::path::{Path, PathBuf};

/// The applets still without a guide. Each guide written removes its
/// applet from this list; the list only shrinks, and a listed applet that
/// has a guide fails the test so the list cannot go stale.
const WITHOUT_GUIDE: [&str; 7] = [
    "diagnostic",
    "gfx_demo",
    "nothing",
    "ratchet",
    "recorder",
    "scope",
    "tone",
];

/// The applets' parent directory, from the workspace's root.
const APPS: &str = "crates/oc-core/src/apps";

/// A source file of `oc_core::apps` and where it sits under it.
#[derive(Debug)]
struct Source {
    /// The file's path, relative to [`APPS`].
    relative: PathBuf,
    /// Its text.
    text: String,
}

fn apps_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(APPS)
}

fn sources() -> Vec<Source> {
    let root = apps_dir();
    let mut sources = Vec::new();
    let mut pending = vec![root.clone()];
    while let Some(dir) = pending.pop() {
        let entries = fs::read_dir(&dir)
            .unwrap_or_else(|error| panic!("cannot read {}: {error}", dir.display()));
        for entry in entries {
            let path = entry.expect("readable directory entry").path();
            if path.is_dir() {
                pending.push(path);
            } else if path.extension().is_some_and(|ext| ext == "rs") {
                let text = fs::read_to_string(&path)
                    .unwrap_or_else(|error| panic!("cannot read {}: {error}", path.display()));
                let relative = path
                    .strip_prefix(&root)
                    .expect("a source under the applets' directory")
                    .to_path_buf();
                sources.push(Source { relative, text });
            }
        }
    }
    sources.sort_by(|a, b| a.relative.cmp(&b.relative));
    sources
}

/// Whether `text` implements `App` for one of its types.
fn implements_app(text: &str) -> bool {
    text.lines()
        .any(|line| line.trim_start().starts_with("impl App for "))
}

/// An applet found in the sources: its module, and whether it is a file
/// directly under `apps/` rather than a directory.
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Applet {
    /// The module's name, `tone` for `oc_core::apps::tone`.
    module: String,
    /// The file that implements `App`, relative to [`APPS`].
    file: PathBuf,
}

fn applets() -> Vec<Applet> {
    let mut applets: Vec<Applet> = sources()
        .into_iter()
        .filter(|source| implements_app(&source.text))
        .map(|source| {
            let first = source
                .relative
                .components()
                .next()
                .expect("a file has a first component")
                .as_os_str()
                .to_string_lossy();
            let module = first.strip_suffix(".rs").unwrap_or(&first).to_owned();
            Applet {
                module,
                file: source.relative,
            }
        })
        .collect();
    applets.sort();
    applets.dedup_by(|a, b| a.module == b.module);
    applets
}

#[test]
fn the_applets_are_found() {
    let found = applets();
    assert!(
        found.len() >= 13,
        "only {} applets found under {APPS}: is `impl App for` still how an applet is written?",
        found.len()
    );
}

#[test]
fn every_applet_is_a_directory_with_its_guide() {
    let root = apps_dir();
    let mut faults = Vec::new();
    for applet in applets() {
        let dir = root.join(&applet.module);
        if applet.file.components().count() == 1 {
            faults.push(format!(
                "`{}` is a single file: move it to `{}/mod.rs`",
                applet.file.display(),
                applet.module
            ));
            continue;
        }
        if !dir.join("mod.rs").is_file() {
            faults.push(format!("`{}/` has no `mod.rs`", applet.module));
        }
        let has_guide = dir.join("README.md").is_file();
        let listed = WITHOUT_GUIDE.contains(&applet.module.as_str());
        match (has_guide, listed) {
            (false, false) => faults.push(format!(
                "`{}/` has no `README.md`: write its user guide (journal/D-063)",
                applet.module
            )),
            (true, true) => faults.push(format!(
                "`{}/README.md` exists: remove `{}` from `WITHOUT_GUIDE`",
                applet.module, applet.module
            )),
            _ => {}
        }
    }
    assert!(
        faults.is_empty(),
        "applet layout rule broken:\n{}",
        faults.join("\n")
    );
}

#[test]
fn the_list_names_applets_only() {
    let modules: Vec<String> = applets().into_iter().map(|applet| applet.module).collect();
    let strays: Vec<&str> = WITHOUT_GUIDE
        .iter()
        .copied()
        .filter(|name| !modules.iter().any(|module| module == name))
        .collect();
    assert!(
        strays.is_empty(),
        "`WITHOUT_GUIDE` names modules that are not applets: {strays:?}"
    );
}
