//! What the DTCM holds, from the image's sections and symbols: the stack,
//! the vectors, the largest statics in address order, and the gaps between
//! them.
//!
//! The ITCM and the DTCM share the 512 KiB of `FlexRAM` (journal/D-038):
//! every bank the DTCM needs is one the code cannot have. The map says what
//! a bank is spent on, the gaps that alignment leaves included (a
//! 4 KiB-aligned static can leave nearly 4 KiB unused before it), so that a
//! move out of the DTCM is chosen on the figures, and its effect seen.
//!
//! # `llvm-nm` contract
//!
//! The same text as `xtask::applet_size` reads:
//!
//! ```text
//! llvm-nm --print-size --demangle --defined-only -t d <elf>
//! ```
//!
//! One symbol a line: its address and its size in decimal, its type letter,
//! then its demangled name, which may hold spaces. Only initialised and
//! zeroed data count (`d`, `D`, `b`, `B`).

use std::fmt::Write as _;

use crate::size_check::{
    CheckItem, CheckStatus, DTCM_SECTIONS, FLEXRAM_BANK_SIZE, Section, dtcm_used,
};
use crate::validate::DTCM;

/// A static smaller than this counts only in the total of the small ones.
pub const LARGE_STATIC: u64 = 256;

/// A gap at least this large is named in the printed map; the smaller ones,
/// a few bytes of alignment each, are only added up.
pub const NAMED_GAP: u64 = 256;

/// One static of the image.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataSymbol {
    /// Its address.
    pub address: u64,
    /// Its size, in bytes.
    pub size: u64,
    /// Its demangled name.
    pub name: String,
}

/// The statics of `llvm-nm`'s output (see the module's contract), sized and
/// in address order.
#[must_use]
pub fn parse_nm_data(text: &str) -> Vec<DataSymbol> {
    let mut symbols: Vec<DataSymbol> = text
        .lines()
        .filter_map(|line| {
            let mut fields = line.trim_start().splitn(4, ' ');
            let address = fields.next()?.parse().ok()?;
            let size = fields.next()?.parse().ok()?;
            let kind = fields.next()?;
            let name = fields.next()?.trim();
            (matches!(kind, "d" | "D" | "b" | "B") && size > 0).then(|| DataSymbol {
                address,
                size,
                name: name.to_owned(),
            })
        })
        .collect();
    symbols.sort_by_key(|symbol| symbol.address);
    symbols
}

/// A piece of the DTCM the map names: a section held whole (the stack, the
/// vectors) or a large static.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Piece {
    /// Its address.
    pub address: u64,
    /// Its size, in bytes.
    pub size: u64,
    /// The section's name or the static's.
    pub name: String,
    /// The output section it lies in.
    pub section: &'static str,
}

/// Bytes unused between two pieces or statics.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Gap {
    /// Where it starts.
    pub address: u64,
    /// How many.
    pub bytes: u64,
    /// The piece or static that follows the gap, or `"the end"`.
    pub before: String,
}

/// The statics under [`LARGE_STATIC`], added up.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Small {
    /// How many.
    pub count: usize,
    /// Their sizes added up.
    pub bytes: u64,
}

/// The DTCM, from its base to the end of its last section.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DtcmMap {
    /// Bytes from the base to the end, gaps included.
    pub used: u64,
    /// The sections held whole and the large statics, in address order.
    pub large: Vec<Piece>,
    /// The small statics.
    pub small: Small,
    /// Every gap, in address order.
    pub gaps: Vec<Gap>,
}

/// Maps the DTCM from the image's `sections` and its data `symbols`
/// ([`parse_nm_data`]). Every byte from the base to the end is in a piece, a
/// small static or a gap; a symbol that overlaps the one before it (an
/// alias) counts once.
#[must_use]
pub fn dtcm_map(sections: &[Section], symbols: &[DataSymbol]) -> DtcmMap {
    let base = u64::from(DTCM.start);
    let in_dtcm = |section: &&Section| {
        section.addr >= base && section.addr < u64::from(DTCM.end) && section.size > 0
    };
    let placed: Vec<&Section> = DTCM_SECTIONS
        .iter()
        .filter_map(|name| sections.iter().find(|section| section.name == *name))
        .filter(in_dtcm)
        .collect();

    let mut pieces: Vec<Piece> = Vec::new();
    for section in &placed {
        let Some(name) = DTCM_SECTIONS
            .iter()
            .copied()
            .find(|name| *name == section.name)
        else {
            continue;
        };
        if is_statics(name) {
            let end = section.addr + section.size;
            pieces.extend(
                symbols
                    .iter()
                    .filter(|symbol| symbol.address >= section.addr && symbol.address < end)
                    .map(|symbol| Piece {
                        address: symbol.address,
                        size: symbol.size,
                        name: symbol.name.clone(),
                        section: name,
                    }),
            );
        } else {
            pieces.push(Piece {
                address: section.addr,
                size: section.size,
                name: name.to_owned(),
                section: name,
            });
        }
    }
    pieces.sort_by_key(|piece| piece.address);

    let mut map = DtcmMap::default();
    let mut cursor = base;
    for mut piece in pieces {
        let end = piece.address + piece.size;
        if end <= cursor {
            continue;
        }
        if piece.address > cursor {
            map.gaps.push(Gap {
                address: cursor,
                bytes: piece.address - cursor,
                before: piece.name.clone(),
            });
        }
        // An overlap with the static before counts from where it ends.
        piece.size = end - piece.address.max(cursor);
        cursor = end;
        if is_statics(piece.section) && piece.size < LARGE_STATIC {
            map.small.count += 1;
            map.small.bytes += piece.size;
        } else {
            map.large.push(piece);
        }
    }
    // The end `dtcm-banks` counts to, so that the map and the row agree.
    let end = base + dtcm_used(sections);
    if end > cursor {
        map.gaps.push(Gap {
            address: cursor,
            bytes: end - cursor,
            before: "the end".to_owned(),
        });
    }
    map.used = end.max(cursor) - base;
    map
}

/// The `bss-order` row: no gap of [`NAMED_GAP`] or more inside `.bss`.
///
/// The linker script sorts `.bss`'s statics by decreasing alignment
/// (`oc-firmware`'s `build.rs`, journal/D-038), so that a 4 KiB-aligned
/// static comes first and the others follow it with a few bytes between
/// them at most. A large gap inside `.bss` means the sort no longer
/// applies, `imxrt-rt`'s script having changed under it, and the DTCM's end
/// can then jump by up to 4 KiB at the next static that grows. The gap
/// before `.bss`, which its own alignment leaves, is not `.bss`'s: only the
/// part of a gap that lies inside `.bss` counts. Warns when there is no
/// `.bss` to check.
#[must_use]
pub fn check_bss_order(sections: &[Section], map: &DtcmMap) -> CheckItem {
    let Some(bss) = sections.iter().find(|section| section.name == ".bss") else {
        return CheckItem {
            id: "bss-order",
            status: CheckStatus::Warn,
            detail: "no .bss in the image: nothing checked".to_owned(),
        };
    };
    let bss_end = bss.addr + bss.size;
    let inside: Vec<String> = map
        .gaps
        .iter()
        .filter_map(|gap| {
            let start = gap.address.max(bss.addr);
            let end = (gap.address + gap.bytes).min(bss_end);
            let bytes = end.saturating_sub(start);
            (bytes >= NAMED_GAP).then(|| format!("{bytes} B before {}", gap.before))
        })
        .collect();
    if inside.is_empty() {
        CheckItem {
            id: "bss-order",
            status: CheckStatus::Pass,
            detail: format!(
                ".bss's statics sorted by alignment: no gap of {NAMED_GAP} B or more between them"
            ),
        }
    } else {
        CheckItem {
            id: "bss-order",
            status: CheckStatus::Fail,
            detail: format!(
                "{} inside .bss: its statics are no longer sorted by alignment \
                 (oc-firmware's build.rs, journal/D-038)",
                inside.join(", ")
            ),
        }
    }
}

/// Whether the section `name` holds statics, mapped one by one, rather
/// than being mapped whole.
fn is_statics(name: &str) -> bool {
    matches!(name, ".data" | ".bss")
}

/// Renders the map: one line a piece, then the small statics and the gaps.
#[must_use]
pub fn format_map(map: &DtcmMap) -> String {
    let banks = map.used.div_ceil(FLEXRAM_BANK_SIZE);
    let mut text = format!(
        "the DTCM, {} B in {banks} banks of {} KiB: what holds it, in address order \
         (statics of {LARGE_STATIC} B or more):",
        map.used,
        FLEXRAM_BANK_SIZE / 1024
    );
    let width = map
        .large
        .iter()
        .map(|piece| piece.name.len())
        .max()
        .unwrap_or(0)
        .max(40);
    for piece in &map.large {
        let _ = write!(text, "\n  {:<width$} {:>8} B", piece.name, piece.size);
        // A section held whole is named already.
        if is_statics(piece.section) {
            let _ = write!(text, "  {}", piece.section);
        }
    }
    let _ = write!(
        text,
        "\n  {:<width$} {:>8} B",
        format!("{} smaller statics", map.small.count),
        map.small.bytes
    );
    let gaps: u64 = map.gaps.iter().map(|gap| gap.bytes).sum();
    let named: Vec<String> = map
        .gaps
        .iter()
        .filter(|gap| gap.bytes >= NAMED_GAP)
        .map(|gap| format!("{} B before {}", gap.bytes, gap.before))
        .collect();
    let _ = write!(
        text,
        "\n  {:<width$} {gaps:>8} B",
        "gaps (alignment, unnamed data)"
    );
    if !named.is_empty() {
        let _ = write!(text, "  {}", named.join(", "));
    }
    text
}
