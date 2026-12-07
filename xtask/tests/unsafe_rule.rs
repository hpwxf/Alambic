//! Keeps `unsafe` where `AGENTS.md` says it is (journal/D-017, R7).
//!
//! The compiler already forbids `unsafe` in the pure crates and denies it in
//! the firmware's; what it cannot see is a new module opening its own
//! `#![allow(unsafe_code)]`. This test lists the files whose code uses the
//! keyword and fails when the list changes, so that a new one comes with its
//! entry in `AGENTS.md` ("`unsafe` is confined to …") and its journal entry.
//! Comments are ignored: prose may name the rule. This file, whose own tests
//! spell the keyword, is left out.

#![allow(
    clippy::unwrap_used,
    reason = "a test's panic is its failure report, helpers included"
)]

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

/// Every file allowed to use `unsafe`, from the workspace's root, with why.
const ALLOWED: &[&str] = &[
    // The boot ROM's flash driver (journal/D-028).
    "crates/oc-firmware/src/flash_store.rs",
    // A fuse read and the hand-over to the bootloader (journal/D-029).
    "crates/oc-firmware/src/reboot.rs",
    // The CV inputs converted by PIT, XBAR and ADC_ETC (journal/D-055).
    "crates/oc-firmware/src/adc_chain.rs",
    // The arena's `static` in OCRAM made a slice (journal/D-062).
    "crates/oc-firmware/src/arena.rs",
    // The DAC's DMA, its ring, the interrupt handlers (journal/D-033).
    "crates/oc-realtime/src/irq.rs",
    // The defensive C ABI for VCV Rack, and its tests (journal/D-015).
    "crates/oc-vcv-ffi/src/lib.rs",
    "crates/oc-vcv-ffi/tests/abi.rs",
    // The browser simulator's exports, `no_mangle` only (journal/D-064).
    "crates/oc-websim/src/abi.rs",
];

fn workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

/// Every `.rs` file under `crates/` and `xtask/`, relative to the workspace.
fn sources() -> Vec<String> {
    let root = workspace();
    let mut pending = vec![root.join("crates"), root.join("xtask")];
    let mut sources = Vec::new();
    while let Some(dir) = pending.pop() {
        for entry in fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            let name = path.file_name().unwrap().to_string_lossy();
            if path.is_dir() {
                if name != "target" {
                    pending.push(path);
                }
            } else if path.extension().is_some_and(|ext| ext == "rs") {
                let relative = path.strip_prefix(&root).unwrap();
                sources.push(relative.to_string_lossy().replace('\\', "/"));
            }
        }
    }
    sources
}

/// Whether the code (not the comments) of `line` uses the `unsafe` keyword;
/// `unsafe_code`, the lint's name, is not the keyword.
fn uses_unsafe(line: &str) -> bool {
    let code = line.split("//").next().unwrap_or_default();
    code.split(|character: char| !(character.is_ascii_alphanumeric() || character == '_'))
        .any(|token| token == "unsafe")
}

#[test]
fn the_matcher_reads_code_not_comments() {
    assert!(uses_unsafe("    let x = unsafe { read(p) };"));
    assert!(uses_unsafe("#[unsafe(no_mangle)]"));
    assert!(!uses_unsafe("#![deny(unsafe_code)]"));
    assert!(!uses_unsafe("// SAFETY: nothing unsafe here"));
}

#[test]
fn unsafe_stays_in_the_listed_files() {
    let root = workspace();
    let found: BTreeSet<String> = sources()
        .into_iter()
        .filter(|file| file != "xtask/tests/unsafe_rule.rs")
        .filter(|file| {
            fs::read_to_string(root.join(file))
                .unwrap()
                .lines()
                .any(uses_unsafe)
        })
        .collect();
    let allowed: BTreeSet<String> = ALLOWED.iter().map(ToString::to_string).collect();
    assert_eq!(
        found, allowed,
        "the files using `unsafe` changed: a new one needs a module of its own, its line in AGENTS.md and here, \
         and its journal entry"
    );
}
