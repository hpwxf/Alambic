//! What a panic leaves in the image (`xtask::panic_check`, journal/D-018):
//! the formatting of its message and the build machine's paths, checked on
//! synthetic `llvm-nm` text and section bytes, with no firmware build.

use xtask::applet_size::parse_nm;
use xtask::panic_check::{LoadedSection, check_host_paths, check_panic_formatting};
use xtask::size_check::CheckStatus;

/// What the image held with `teensy4-panic`'s `log` feature: the handler
/// formats `PanicInfo`, which keeps every panic's message and location.
const WITH_LOGGED_PANIC: &str = "\
00069000 00000108 T __rustc::rust_begin_unwind
00069200 00000146 t <&core::panic::panic_info::PanicInfo as core::fmt::Display>::fmt
00069400 00000198 t <core::fmt::Formatter>::debug_tuple_field1_finish
00069600 00000230 t teensy4_panic::sos
";

/// A handler that formats only the panic's location.
const WITH_LOCATION_ONLY: &str = "\
00069000 00000108 T __rustc::rust_begin_unwind
00069200 00000120 t <core::panic::location::Location as core::fmt::Display>::fmt
";

#[test]
fn a_panic_handler_that_formats_its_location_fails() {
    let item = check_panic_formatting(&parse_nm(WITH_LOCATION_ONLY));
    assert_eq!(item.status, CheckStatus::Fail, "{}", item.detail);
}

/// The same image with a handler that only blinks: the integer formatting
/// the USB log uses stays.
const WITH_SILENT_PANIC: &str = "\
00069000 00000108 T __rustc::rust_begin_unwind
00069600 00000230 t teensy4_panic::sos
00070000 00000418 t <core::fmt::Formatter>::pad_integral
00070300 00000234 t <u32 as core::fmt::Display>::fmt
";

#[test]
fn a_panic_that_only_blinks_passes() {
    let item = check_panic_formatting(&parse_nm(WITH_SILENT_PANIC));
    assert_eq!(item.id, "panic-formatting");
    assert_eq!(item.status, CheckStatus::Pass, "{}", item.detail);
}

#[test]
fn a_panic_handler_that_formats_its_message_fails() {
    let item = check_panic_formatting(&parse_nm(WITH_LOGGED_PANIC));
    assert_eq!(item.status, CheckStatus::Fail);
    assert!(
        item.detail
            .contains("<&core::panic::panic_info::PanicInfo as core::fmt::Display>::fmt"),
        "the formatter named: {}",
        item.detail
    );
    assert!(item.detail.contains("D-018"), "{}", item.detail);
}

/// The build machine's directories, as `xtask` reads them: the home
/// directory, the workspace (here under it), and the toolchain's remapped
/// prefix.
const PREFIXES: [&str; 3] = ["/home/builder", "/home/builder/src/Alambic", "/rustc/"];

#[test]
fn relative_paths_and_text_pass() {
    let rodata = b"settings saved (crates/oc-firmware/src/main.rs\0SH1106";
    let item = check_host_paths(
        &[LoadedSection {
            name: ".rodata",
            bytes: rodata,
        }],
        &PREFIXES,
    );
    assert_eq!(item.id, "host-paths");
    assert_eq!(item.status, CheckStatus::Pass, "{}", item.detail);
}

#[test]
fn a_path_of_the_build_machine_fails_and_is_named() {
    // Strings are packed without separators: the path follows other text.
    let rodata = b"attempt to add with overflow/home/builder/.cargo/registry/src/index/usb-device-0.3.2/src/bus.rsindex out of bounds";
    let text = b"\x00\x01/rustc/0123abcd/library/core/src/num/mod.rs\xff";
    let item = check_host_paths(
        &[
            LoadedSection {
                name: ".text",
                bytes: text,
            },
            LoadedSection {
                name: ".rodata",
                bytes: rodata,
            },
        ],
        &PREFIXES,
    );
    assert_eq!(item.status, CheckStatus::Fail);
    assert!(item.detail.starts_with("2 paths"), "{}", item.detail);
    assert!(
        item.detail.contains(
            "/home/builder/.cargo/registry/src/index/usb-device-0.3.2/src/bus.rs in .rodata"
        ),
        "the path named, cut at its end: {}",
        item.detail
    );
}

#[test]
fn a_path_is_cut_at_its_source_file_not_at_a_directory() {
    let rodata = b"/home/builder/crate.rs/src/lib.rsSH1106";
    let item = check_host_paths(
        &[LoadedSection {
            name: ".rodata",
            bytes: rodata,
        }],
        &PREFIXES,
    );
    assert!(
        item.detail
            .starts_with("1 path of the build machine in the image (/home/builder/crate.rs/src/lib.rs in .rodata)"),
        "{}",
        item.detail
    );
}

#[test]
fn a_prefix_inside_a_path_found_is_the_same_path() {
    let rodata = b"/home/builder/x/rustc/y.rs";
    let item = check_host_paths(
        &[LoadedSection {
            name: ".rodata",
            bytes: rodata,
        }],
        &["/home/builder", "/rustc/"],
    );
    assert!(item.detail.starts_with("1 path "), "{}", item.detail);
}

#[test]
fn a_prefix_too_short_matches_nothing() {
    // An unset or one-letter home directory must not match ordinary text.
    let item = check_host_paths(
        &[LoadedSection {
            name: ".rodata",
            bytes: b"/16/8/4/anything.rs",
        }],
        &["", "/", "/1"],
    );
    assert_eq!(item.status, CheckStatus::Pass, "{}", item.detail);
}
