//! Keeps `unsafe` where `AGENTS.md` says it is (journal/D-017, R7).
//!
//! The compiler already forbids `unsafe` in the pure crates and denies it in
//! the firmware's; what it cannot see is a new module opening its own
//! `#![expect(unsafe_code)]`. This test lists the files whose code uses the
//! keyword and fails when the list changes, so that a new one comes with its
//! entry in `AGENTS.md` ("`unsafe` is confined to …") and its journal entry.
//! Comments are ignored: prose may name the rule. So are string and character
//! literals, read by a lexer that knows all of them (`tests/common/mod.rs`):
//! `if c == '"' { unsafe { … } }` is caught. This file is read like any
//! other: its own tests spell the keyword in literals only.
//!
//! The check is textual and reads the `.rs` files git knows. Beyond it, and
//! so the review's: `unsafe` in the expansion of another crate's macro
//! (which `deny(unsafe_code)` does not see either), and code `include!`d
//! from a file that is not `.rs` or from build output. None is used today;
//! the firmware's crates refuse `include!` and `#[path]` outright
//! (`pin_rule.rs`).

#![expect(
    clippy::unwrap_used,
    reason = "a test's panic is its failure report, helpers included"
)]

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

mod common;

use common::Kind;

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

/// Whether the code of `source` (not its comments, strings or character
/// literals) uses the `unsafe` keyword; `unsafe_code`, the lint's name, is
/// not the keyword, nor is the raw identifier `r#unsafe`.
fn uses_unsafe(source: &str) -> bool {
    common::tokens(source)
        .iter()
        .any(|token| token.is_ident("unsafe"))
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
fn the_matcher_lexes_literals_and_nested_comments() {
    assert!(uses_unsafe(r#"if c == '"' { unsafe { read(p) } }"#));
    assert!(uses_unsafe(r##"let s = r#"a " b"#; unsafe { read(p) }"##));
    assert!(uses_unsafe("/* a /* b */ c */ unsafe { read(p) }"));
    assert!(!uses_unsafe("/* a /* b */ unsafe */ let x = 1;"));
    assert!(!uses_unsafe("let s = \"one\nunsafe two\";"));
    assert!(uses_unsafe(r"let q = '\''; unsafe { read(p) }"));
    assert!(uses_unsafe(r"let q = '\\'; unsafe { read(p) }"));
    assert!(uses_unsafe(r"let q = '\u{22}'; unsafe { read(p) }"));
    assert!(uses_unsafe(r#"let q = b'"'; unsafe { read(p) }"#));
    assert!(uses_unsafe(r#"let s = b"\""; unsafe { read(p) }"#));
    assert!(uses_unsafe(r##"let s = br#"""#; unsafe { read(p) }"##));
    assert!(uses_unsafe(r##"let s = cr#"""#; unsafe { read(p) }"##));
    assert!(uses_unsafe(
        r###"let s = r##"a "# b"##; unsafe { read(p) }"###
    ));
    assert!(!uses_unsafe(r###"let s = r##"a "# unsafe"##;"###));
    assert!(!uses_unsafe(r#"let s = r"unsafe";"#));
    // A lifetime or a label is not a character literal: what follows is code.
    assert!(uses_unsafe(
        r"fn f<'a>(x: &'a str) -> &'a str { unsafe { g(x) } }"
    ));
    assert!(uses_unsafe(
        "'outer: loop { unsafe { read(p) }; break 'outer; }"
    ));
    assert!(uses_unsafe(
        r#"fn f<'a, 'b>(c: char) { if c == '"' { unsafe { g() } } }"#
    ));
    // A raw identifier is not the keyword; `r` alone is an identifier.
    assert!(!uses_unsafe("let r#unsafe = 1;"));
    assert!(uses_unsafe("let r = 1; unsafe { read(p) }"));
    // Doc comments are comments, of both kinds.
    assert!(!uses_unsafe(
        "/// unsafe\n//! unsafe\n/** unsafe */ fn f() {}"
    ));
}

#[test]
fn the_lexer_keeps_lines_and_empties_literals() {
    let seen: Vec<(Kind, String, usize)> =
        common::tokens("a /* one\n two */ b \"x\ny\" c\n'z' 'life d")
            .into_iter()
            .map(|token| (token.kind, token.text, token.line))
            .collect();
    let expected = [
        (Kind::Ident, "a", 1),
        (Kind::Ident, "b", 2),
        (Kind::Literal, "", 2),
        (Kind::Ident, "c", 3),
        (Kind::Literal, "", 4),
        (Kind::Lifetime, "'life", 4),
        (Kind::Ident, "d", 4),
    ]
    .map(|(kind, text, line)| (kind, text.to_owned(), line));
    assert_eq!(seen, expected);
}

#[test]
fn unsafe_stays_in_the_listed_files() {
    let root = workspace();
    let found: BTreeSet<String> = sources()
        .into_iter()
        .filter(|file| uses_unsafe(&fs::read_to_string(root.join(file)).unwrap()))
        .collect();
    let allowed: BTreeSet<String> = ALLOWED.iter().map(ToString::to_string).collect();
    assert_eq!(
        found, allowed,
        "the files using `unsafe` changed: a new one needs a module of its own, its line in AGENTS.md and here, \
         and its journal entry"
    );
}
