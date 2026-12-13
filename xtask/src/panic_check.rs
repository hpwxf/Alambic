//! What a panic leaves in the image (journal/D-018).
//!
//! The panic handler blinks an SOS and nothing serves the USB afterwards, so
//! a panic's message never leaves the module. A handler that formats it all
//! the same (`teensy4-panic`'s `log` feature) keeps what every panic site
//! hands it: `core`'s `Debug` machinery, each message, and each site's
//! `Location`, whose file is the absolute path of a dependency's source on
//! the machine that built the image: about 12 KiB of code and 20 KiB of
//! constants, and the builder's home directory in every image.
//!
//! Two rows guard it. `panic-formatting` reads the image's symbols, the same
//! `llvm-nm` text as `xtask::applet_size`: it fails when `PanicInfo` or its
//! message has a formatter, the one way into all of the above. `host-paths`
//! reads the bytes the image loads: it fails when they hold one of the build
//! machine's directories, whatever brought it in.

use std::collections::BTreeSet;

use crate::applet_size::Symbol;
use crate::size_check::{CheckItem, CheckStatus};

/// What the names of the formatters of a panic's information hold:
/// `<&core::panic::panic_info::PanicInfo as core::fmt::Display>::fmt`, its
/// message's and its location's.
const PANIC_FORMATTERS: [&str; 3] = [
    "PanicInfo as core::fmt::",
    "PanicMessage as core::fmt::",
    "panic::location::Location as core::fmt::",
];

/// The shortest prefix searched for: a shorter one, a home directory such as
/// `/u`, would match ordinary text (`/16/8/4`).
const SHORTEST_PREFIX: usize = 3;

/// How many of the paths found the row names.
const NAMED: usize = 3;

/// The end of a Rust source file's name, where a path found in packed
/// strings is cut: string constants sit end to end, without separators.
const SOURCE_END: &str = ".rs";

/// The bytes of one section the image loads.
#[derive(Debug, Clone, Copy)]
pub struct LoadedSection<'a> {
    /// Its name, `.rodata` for instance.
    pub name: &'a str,
    /// Its contents.
    pub bytes: &'a [u8],
}

/// The checklist row for the functions `symbols` of the image: fails when
/// any of them formats a panic's information.
#[must_use]
pub fn check_panic_formatting(symbols: &[Symbol]) -> CheckItem {
    let found: BTreeSet<&str> = symbols
        .iter()
        .filter(|symbol| {
            PANIC_FORMATTERS
                .iter()
                .any(|mark| symbol.name.contains(mark))
        })
        .map(|symbol| symbol.name.as_str())
        .collect();
    if found.is_empty() {
        return CheckItem {
            id: "panic-formatting",
            status: CheckStatus::Pass,
            detail: "the panic handler does not format its message".to_owned(),
        };
    }
    let names = found.into_iter().collect::<Vec<_>>().join(", ");
    CheckItem {
        id: "panic-formatting",
        status: CheckStatus::Fail,
        detail: format!(
            "{names}: the panic handler formats its message, which nothing sends after a panic, and keeps every panic's text, location and `Debug` machinery (`teensy4-panic`'s `log` feature, journal/D-018)"
        ),
    }
}

/// One path of the build machine found in a loaded section.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct HostPath<'a> {
    /// The section it lies in.
    section: &'a str,
    /// Its offset in that section.
    offset: usize,
    /// The path, cut after its `.rs` when it has one.
    text: String,
}

/// The path that starts at `start` in `bytes`: printable ASCII up to the
/// first `.rs` not followed by `/`, or up to the first byte that is not.
fn path_at(bytes: &[u8], start: usize) -> String {
    let rest = &bytes[start..];
    let printable = rest
        .iter()
        .position(|byte| !byte.is_ascii_graphic())
        .unwrap_or(rest.len());
    let run = String::from_utf8_lossy(&rest[..printable]);
    let mut from = 0;
    while let Some(found) = run[from..].find(SOURCE_END) {
        let end = from + found + SOURCE_END.len();
        if !run[end..].starts_with('/') {
            return run[..end].to_owned();
        }
        from = end;
    }
    run.into_owned()
}

/// The paths of `sections` that begin with one of `prefixes`, each found
/// once even when several prefixes match it.
fn host_paths<'a>(sections: &[LoadedSection<'a>], prefixes: &[&str]) -> Vec<HostPath<'a>> {
    let mut found = BTreeSet::new();
    for section in sections {
        let mut starts = BTreeSet::new();
        for prefix in prefixes
            .iter()
            .filter(|prefix| prefix.len() >= SHORTEST_PREFIX)
        {
            starts.extend(
                section
                    .bytes
                    .windows(prefix.len())
                    .enumerate()
                    .filter(|(_, window)| *window == prefix.as_bytes())
                    .map(|(offset, _)| offset),
            );
        }
        // A longer prefix inside a path already found is the same path.
        let mut covered = 0;
        for offset in starts {
            if offset < covered {
                continue;
            }
            let text = path_at(section.bytes, offset);
            covered = offset + text.len();
            found.insert(HostPath {
                section: section.name,
                offset,
                text,
            });
        }
    }
    found.into_iter().collect()
}

/// The checklist row for the bytes the image loads, `sections`: fails when
/// they hold a path beginning with one of `prefixes`, the build machine's
/// directories (its home, the workspace, the toolchain's).
#[must_use]
pub fn check_host_paths(sections: &[LoadedSection<'_>], prefixes: &[&str]) -> CheckItem {
    let found = host_paths(sections, prefixes);
    if found.is_empty() {
        return CheckItem {
            id: "host-paths",
            status: CheckStatus::Pass,
            detail: "no path of the build machine in the image".to_owned(),
        };
    }
    let named = found
        .iter()
        .take(NAMED)
        .map(|path| format!("{} in {}", path.text, path.section))
        .collect::<Vec<_>>()
        .join(", ");
    CheckItem {
        id: "host-paths",
        status: CheckStatus::Fail,
        detail: format!(
            "{} of the build machine in the image ({named}): most often a panic's location kept by a handler that formats it (journal/D-018)",
            if found.len() == 1 {
                "1 path".to_owned()
            } else {
                format!("{} paths", found.len())
            }
        ),
    }
}
