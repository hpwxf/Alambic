//! Checks over the image's symbols, from the same `llvm-nm` text as
//! `xtask::applet_size` (journal/D-038).
//!
//! `core`'s formatting of floating-point numbers (Grisu, Dragon4, their
//! tables) costs about 11 KiB of ITCM, and nothing on the module prints a
//! float: it is reached only by accident. A panic's message once brought it
//! (`f32::clamp`'s `min > max` assertion, whose bounds are not constants);
//! since the panic handler no longer formats its message (journal/D-018),
//! only an `f32` the firmware formats itself, in a log line or for the
//! probe, does. This check names it so that the byte count does not have
//! to.
//!
//! It also names who uses it. A panic message does not call the formatter:
//! it puts its address in a `fmt::Arguments`, which the code builds in two
//! halves (`movw` then `movt` into one register, the Thumb bit set). So the
//! callers are read from `llvm-objdump`'s text, the same as `stack_check`'s
//! (`--disassemble --demangle --no-show-raw-insn`): the functions that load
//! the address of an `<f32 as core::fmt::…>::fmt` (or `f64`'s) or call it.
//! When that function is `core`'s own, a generic such as `f32::clamp` kept
//! out of line, the functions outside `core` that call it are named through
//! it, one level up; a `core` function no one outside calls is named
//! itself. An address read from a literal pool, from data or through a
//! vtable (`&dyn Debug`, a derived `Debug` holding an `f32`) is not seen;
//! the row then says that no caller was found.
//!
//! `Debug` formatting is checked too: nothing on the module shows it, yet a
//! `{:?}` in a log line of the firmware brings the type's derived `Debug`,
//! those of its fields and `core`'s builders behind them (`PadAdapter`,
//! `Formatter::debug_tuple`…), about 1 KiB of ITCM for a handful of log
//! lines. The firmware logs words instead (`word()`); `Display`'s padding
//! (`Formatter::pad`, `pad_integral`), which `write!` into a `TextBuf`
//! needs, is not counted.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::{Display, Formatter};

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

/// What the names of `core`'s functions begin with: a reference from one of
/// them is followed one level up, to the callers outside `core`.
const CORE: [&str; 2] = ["core::", "<core::"];

/// A function that uses a float formatter.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct FormatterReference {
    /// The function that loads the formatter's address or calls it, or
    /// that calls the `core` function that does.
    pub caller: String,
    /// The formatter, `<f32 as core::fmt::Debug>::fmt` for instance.
    pub formatter: String,
    /// The `core` function between them, if any: `f32::clamp` kept out of
    /// line, for instance.
    pub through: Option<String>,
}

impl Display for FormatterReference {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} ({}", self.caller, self.formatter)?;
        if let Some(through) = &self.through {
            write!(f, " via {through}")?;
        }
        write!(f, ")")
    }
}

/// One function of the disassembly and the addresses it references: those
/// it calls or tail-calls, and those it builds by a `movw` / `movt` pair.
#[derive(Debug)]
struct Referrer<'a> {
    /// Its demangled name.
    name: &'a str,
    /// The addresses it references, the Thumb bit cleared.
    targets: BTreeSet<u64>,
}

/// Every function of `disassembly` by its start address, with what it
/// references.
fn referrers(disassembly: &str) -> BTreeMap<u64, Referrer<'_>> {
    let mut functions = BTreeMap::new();
    let mut current: Option<(u64, Referrer<'_>)> = None;
    // The low half each register was last given by a `movw`.
    let mut low_halves: BTreeMap<&str, u64> = BTreeMap::new();
    for line in disassembly.lines() {
        if let Some((address, name)) = function_header(line) {
            if let Some((start, function)) = current.take() {
                functions.insert(start, function);
            }
            current = Some((
                address,
                Referrer {
                    name,
                    targets: BTreeSet::new(),
                },
            ));
            low_halves.clear();
            continue;
        }
        let Some((_, function)) = current.as_mut() else {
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
        function.targets.insert(target);
    }
    if let Some((start, function)) = current {
        functions.insert(start, function);
    }
    functions
}

/// Whether `name` is part of the formatting itself, whose references among
/// its own functions are not a cause.
fn is_formatting(name: &str) -> bool {
    FORMATTERS.iter().any(|prefix| name.starts_with(prefix))
        || FLOAT_FORMATTING.iter().any(|mark| name.contains(mark))
}

/// The functions that use a float formatter, from `llvm-objdump
/// --disassemble --demangle --no-show-raw-insn` output (see the module's
/// documentation), sorted.
#[must_use]
pub fn formatter_references(disassembly: &str) -> Vec<FormatterReference> {
    let functions = referrers(disassembly);
    let formatters: BTreeMap<u64, &str> = functions
        .iter()
        .filter(|(_, function)| {
            FORMATTERS
                .iter()
                .any(|prefix| function.name.starts_with(prefix))
        })
        .map(|(&address, function)| (address, function.name))
        .collect();
    let is_core = |name: &str| CORE.iter().any(|prefix| name.starts_with(prefix));
    let mut found = BTreeSet::new();
    // The `core` functions that reference a formatter, by address.
    let mut core_users: BTreeMap<u64, (&str, &str)> = BTreeMap::new();
    for (&address, function) in &functions {
        if is_formatting(function.name) {
            continue;
        }
        for formatter in function.targets.iter().filter_map(|t| formatters.get(t)) {
            if is_core(function.name) {
                core_users.insert(address, (function.name, formatter));
            } else {
                found.insert(FormatterReference {
                    caller: function.name.to_owned(),
                    formatter: (*formatter).to_owned(),
                    through: None,
                });
            }
        }
    }
    for (address, (core_function, formatter)) in &core_users {
        let mut called = false;
        for function in functions.values() {
            if is_core(function.name) || !function.targets.contains(address) {
                continue;
            }
            called = true;
            found.insert(FormatterReference {
                caller: function.name.to_owned(),
                formatter: (*formatter).to_owned(),
                through: Some((*core_function).to_owned()),
            });
        }
        if !called {
            found.insert(FormatterReference {
                caller: (*core_function).to_owned(),
                formatter: (*formatter).to_owned(),
                through: None,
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
        "no caller found in the code (an address read from data or a vtable)".to_owned()
    } else {
        let callers = references
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join(", ");
        format!("used by {callers}")
    };
    CheckItem {
        id: "float-formatting",
        status: CheckStatus::Fail,
        detail: format!(
            "{} functions, {bytes} B of float formatting from `core` ({largest}); {callers}: an `f32` formatted by the firmware, in a log line or for the probe: never format one, and bound with `oc_dsp::approx::hold` where an `f32::clamp` would panic (journal/D-018, D-038, D-039)",
            found.len(),
        ),
    }
}

/// What the names of the functions only `Debug` formatting brings hold: a
/// type's `Debug` and `core`'s builders behind it.
const DEBUG_FORMATTING: [&str; 3] = [
    " as core::fmt::Debug>::fmt",
    "core::fmt::builders::",
    "core::fmt::Formatter>::debug_",
];

/// The checklist row for the functions `symbols` of the image: fails when
/// any of them formats with `Debug`, naming the largest.
#[must_use]
pub fn check_debug_formatting(symbols: &[Symbol]) -> CheckItem {
    let mut found: Vec<&Symbol> = symbols
        .iter()
        .filter(|symbol| {
            DEBUG_FORMATTING
                .iter()
                .any(|mark| symbol.name.contains(mark))
        })
        .collect();
    if found.is_empty() {
        return CheckItem {
            id: "debug-formatting",
            status: CheckStatus::Pass,
            detail: "no `Debug` formatting in the image".to_owned(),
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
    CheckItem {
        id: "debug-formatting",
        status: CheckStatus::Fail,
        detail: format!(
            "{} functions, {bytes} B of `Debug` formatting ({largest}): a `{{:?}}` in the firmware, a log line most likely: log a word instead (`word()`), nothing on the module shows `Debug` (journal/D-038)",
            found.len(),
        ),
    }
}
