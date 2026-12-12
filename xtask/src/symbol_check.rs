//! Checks over the image's symbols, from the same `llvm-nm` text as
//! `xtask::applet_size` (journal/D-038).
//!
//! `core`'s formatting of floating-point numbers (Grisu, Dragon4, their
//! tables) costs about 11 KiB of ITCM, and nothing on the module prints a
//! float: it is reached only by accident, most often through the message of
//! a panic that formats an `f32` (`f32::clamp`'s `min > max` assertion,
//! whose bounds are not constants). The panic path is never meant to run,
//! but its formatting is linked all the same; this check names it so that
//! the byte count does not have to.
//!
//! It also names who uses it. A panic message does not call the formatter:
//! it puts its address in a `fmt::Arguments`, which the code builds in two
//! halves (`movw` then `movt` into one register, the Thumb bit set). So the
//! callers are read from `llvm-objdump`'s text, the same as `stack_check`'s
//! (`--disassemble --demangle --no-show-raw-insn`): the functions outside
//! `core` that load the address of an `<f32 as core::fmt::…>::fmt` (or
//! `f64`'s) or call it. An address read from a literal pool or a table in
//! data is not seen; the row then says that no caller was found.

use std::collections::{BTreeMap, BTreeSet};

use crate::applet_size::Symbol;
use crate::size_check::{CheckItem, CheckStatus};
use crate::stack_check::{branch_target, function_header, immediate, instruction};

/// What the names of `core`'s floating-point formatting hold: the entry
/// points (`core::fmt::float::float_to_decimal_common_exact::<f32>`, …) and
/// the algorithms behind them (`core::num::…::flt2dec::strategy::grisu::…`).
const FLOAT_FORMATTING: [&str; 2] = ["core::fmt::float::", "::flt2dec::"];

/// How many of the largest offending functions the row names.
const NAMED: usize = 3;

/// What the names of the formatters a caller reaches begin with: the
/// implementations of `core::fmt`'s traits for `f32` and `f64`.
const FORMATTERS: [&str; 2] = ["<f32 as core::fmt::", "<f64 as core::fmt::"];

/// What the names of `core`'s functions begin with, which use the
/// formatters among themselves and are not the cause.
const CORE: [&str; 2] = ["core::", "<core::"];

/// A function outside `core` that uses a float formatter.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct FormatterReference {
    /// The function that loads the formatter's address or calls it.
    pub caller: String,
    /// The formatter, `<f32 as core::fmt::Debug>::fmt` for instance.
    pub formatter: String,
}

/// The functions outside `core` that load the address of a float formatter
/// or call it, from `llvm-objdump --disassemble --demangle
/// --no-show-raw-insn` output (see the module's documentation), sorted.
#[must_use]
pub fn formatter_references(disassembly: &str) -> Vec<FormatterReference> {
    let formatters: BTreeMap<u64, &str> = disassembly
        .lines()
        .filter_map(function_header)
        .filter(|(_, name)| FORMATTERS.iter().any(|prefix| name.starts_with(prefix)))
        .collect();
    let mut found = BTreeSet::new();
    let mut caller: Option<&str> = None;
    // The low half each register was last given by a `movw`.
    let mut low_halves: BTreeMap<&str, u64> = BTreeMap::new();
    for line in disassembly.lines() {
        if let Some((_, name)) = function_header(line) {
            caller = (!CORE.iter().any(|prefix| name.starts_with(prefix))).then_some(name);
            low_halves.clear();
            continue;
        }
        let Some(name) = caller else {
            continue;
        };
        let Some((mnemonic, operands)) = instruction(line) else {
            continue;
        };
        let target = match mnemonic {
            "movw" | "movt" => {
                let Some((register, value)) = operands.split_once(',') else {
                    continue;
                };
                let Some(value) = value.trim().strip_prefix('#').and_then(immediate) else {
                    continue;
                };
                let register = register.trim();
                if mnemonic == "movw" {
                    low_halves.insert(register, value);
                    continue;
                }
                let Some(low) = low_halves.remove(register) else {
                    continue;
                };
                // A function's address has its Thumb bit set.
                (value << 16 | low) & !1
            }
            "bl" | "blx" | "b" | "b.w" => {
                let Some(target) = branch_target(operands) else {
                    continue;
                };
                target
            }
            _ => continue,
        };
        if let Some(formatter) = formatters.get(&target) {
            found.insert(FormatterReference {
                caller: name.to_owned(),
                formatter: (*formatter).to_owned(),
            });
        }
    }
    found.into_iter().collect()
}

/// The checklist row for the functions `symbols` of the image: fails when
/// any of them formats a floating-point number, naming the functions
/// outside `core` that use a formatter (`references`, from
/// [`formatter_references`]).
#[must_use]
pub fn check_float_formatting(symbols: &[Symbol], references: &[FormatterReference]) -> CheckItem {
    let mut found: Vec<&Symbol> = symbols
        .iter()
        .filter(|symbol| {
            FLOAT_FORMATTING
                .iter()
                .any(|mark| symbol.name.contains(mark))
        })
        .collect();
    if found.is_empty() {
        return CheckItem {
            id: "float-formatting",
            status: CheckStatus::Pass,
            detail: "no float formatting from `core` in the image".to_owned(),
        };
    }
    found.sort_by(|a, b| b.size.cmp(&a.size).then_with(|| a.name.cmp(&b.name)));
    let bytes: u64 = found.iter().map(|symbol| symbol.size).sum();
    let largest = found
        .iter()
        .take(NAMED)
        .map(|symbol| symbol.name.as_str())
        .collect::<Vec<_>>()
        .join(", ");
    let callers = if references.is_empty() {
        "no caller found in the code (an address read from data)".to_owned()
    } else {
        let callers = references
            .iter()
            .map(|reference| format!("{} ({})", reference.caller, reference.formatter))
            .collect::<Vec<_>>()
            .join(", ");
        format!("used by {callers}")
    };
    CheckItem {
        id: "float-formatting",
        status: CheckStatus::Fail,
        detail: format!(
            "{} functions, {bytes} B of float formatting from `core` ({largest}); {callers}: an `f32` formatted, most often in a panic message such as `f32::clamp`'s; bound with `oc_dsp::approx::hold` (journal/D-038, D-039)",
            found.len(),
        ),
    }
}
