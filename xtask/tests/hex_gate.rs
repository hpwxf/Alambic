//! Pins the wiring of the pre-flash gate in the command line (journal/D-016).
//!
//! `oc_image::flash::elf_and_hex` is tested on synthetic images in
//! `oc-image`; nothing there would fail if `cargo xtask hex` or `cargo xtask
//! flash` stopped calling it. Both go through `write_gated_hex`, which the
//! binary keeps private, so this reads the sources, as `pin_rule.rs` does.

use std::fs;
use std::path::Path;

fn source(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("src").join(name);
    fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("cannot read {}: {error}", path.display()))
}

/// The text of `source` from `start` to the first `end` after it.
fn between<'a>(source: &'a str, start: &str, end: &str) -> &'a str {
    let from = source
        .find(start)
        .unwrap_or_else(|| panic!("`{start}` not found"));
    let rest = &source[from..];
    let to = rest
        .find(end)
        .unwrap_or_else(|| panic!("`{end}` not found after `{start}`"));
    &rest[..to]
}

/// Comments left out, so that a call commented out does not count.
fn code(text: &str) -> String {
    text.lines()
        .map(|line| line.split("//").next().unwrap_or_default())
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn the_hex_command_writes_the_gated_hex() {
    let main = source("main.rs");
    let arm = code(between(&main, "Command::Hex(args) =>", "Command::Flash("));
    assert!(arm.contains("flash::write_gated_hex(&artifact)"), "{arm}");
    assert!(
        !arm.contains("objcopy"),
        "the HEX is written only through the gate: {arm}"
    );
}

#[test]
fn the_flash_command_hands_the_loader_only_the_gated_bytes() {
    let flash = source("flash.rs");
    let body = code(between(&flash, "pub(crate) fn flash(", "\n}\n"));
    let gate = body
        .find("write_gated_hex(&artifact)")
        .unwrap_or(usize::MAX);
    let copy = body
        .find("private_copy(&gated.bytes)")
        .unwrap_or(usize::MAX);
    let loader = body
        .find("invoke_loader(&loader, &private)")
        .unwrap_or(usize::MAX);
    assert!(gate < copy && copy < loader, "{body}");
    assert!(!body.contains("objcopy"), "{body}");
}

#[test]
fn the_gated_hex_runs_the_whole_gate() {
    let flash = source("flash.rs");
    let body = code(between(&flash, "pub(crate) fn write_gated_hex(", "\n}\n"));
    let removed = body.find("remove_file(&hex)").unwrap_or(usize::MAX);
    let written = body.find("objcopy_ihex(").unwrap_or(usize::MAX);
    let checked = body
        .find("elf_and_hex(&bytes, &hex_bytes)")
        .unwrap_or(usize::MAX);
    assert!(removed < written && written < checked, "{body}");
}
