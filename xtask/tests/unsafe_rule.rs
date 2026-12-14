//! Keeps `unsafe` where `AGENTS.md` says it is (journal/D-017, R7).
//!
//! The compiler already forbids `unsafe` in the pure crates and denies it in
//! the firmware's; what it cannot see is a new module opening its own
//! `#![expect(unsafe_code)]`. This test lists the files whose code uses the
//! keyword and fails when the list changes, so that a new one comes with its
//! entry in `AGENTS.md` ("`unsafe` is confined to …") and its journal entry.
//! Comments are ignored: prose may name the rule. This file, whose own tests
//! spell the keyword, is left out.
//!
//! The check is textual: `unsafe` brought by an external macro, or by a file
//! `include!`d from build output, is beyond it; the compiler's
//! `deny(unsafe_code)` still sees those.

#![expect(
    clippy::unwrap_used,
    reason = "a test's panic is its failure report, helpers included"
)]

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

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
    // The MPU's regions written before the caches (journal/D-new-caches).
    "crates/oc-firmware/src/caches.rs",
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

/// Every `.rs` file git tracks or would add, relative to the workspace: a
/// new directory is covered as soon as it exists.
fn sources() -> Vec<String> {
    let output = Command::new("git")
        .args([
            "ls-files",
            "-z",
            "--cached",
            "--others",
            "--exclude-standard",
            "*.rs",
        ])
        .current_dir(workspace())
        .output()
        .unwrap();
    assert!(output.status.success(), "git ls-files failed");
    String::from_utf8(output.stdout)
        .unwrap()
        .split('\0')
        .filter(|file| !file.is_empty())
        .map(str::to_owned)
        .collect()
}

/// The code of `line`: string literals emptied, then cut at a `//` comment,
/// so that neither `"http://…"` nor prose hides or fakes the keyword.
fn code_of(line: &str) -> String {
    let mut code = String::new();
    let mut chars = line.chars().peekable();
    let mut in_string = false;
    while let Some(character) = chars.next() {
        if in_string {
            match character {
                '\\' => {
                    chars.next();
                }
                '"' => {
                    in_string = false;
                    code.push('"');
                }
                _ => {}
            }
        } else if character == '"' {
            in_string = true;
            code.push('"');
        } else if character == '/' && chars.peek() == Some(&'/') {
            break;
        } else {
            code.push(character);
        }
    }
    code
}

/// Whether the code (not the comments, nor the strings) of `line` uses the
/// `unsafe` keyword; `unsafe_code`, the lint's name, is not the keyword.
fn uses_unsafe(line: &str) -> bool {
    code_of(line)
        .split(|character: char| !(character.is_ascii_alphanumeric() || character == '_'))
        .any(|token| token == "unsafe")
}

#[test]
fn the_matcher_reads_code_not_comments() {
    assert!(uses_unsafe("    let x = unsafe { read(p) };"));
    assert!(uses_unsafe("#[unsafe(no_mangle)]"));
    assert!(!uses_unsafe("#![deny(unsafe_code)]"));
    assert!(!uses_unsafe("// SAFETY: nothing unsafe here"));
    assert!(uses_unsafe(r#"let u = "http://x"; unsafe { read(p) };"#));
    assert!(!uses_unsafe(r#"let note = "no unsafe here";"#));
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
