//! Enforces the firmware's pin-naming rule (journal/D-007).
//!
//! `crates/oc-board/src/lib.rs` is the only firmware source allowed to name a
//! Teensy pin, because a wrong pin direction is the one way this
//! firmware could damage hardware. The rule used to live in documentation
//! only and drifted; this test makes it a build failure instead. It runs on
//! the host, so a plain `cargo test` covers the cross-compiled crate's
//! sources too.
//!
//! Outside that file, the code (read by the lexer of `tests/common/mod.rs`:
//! comments, strings and character literals ignored, so prose about wiring
//! may mention pins) may not reach a pad by any of the means the chip's
//! crates offer:
//!
//! * a `teensy4-bsp` pin token: `P13` (the pad type) or `p13` (the field of
//!   the BSP's pin set, or of `imxrt-iomuxc`'s pad groups);
//! * a pad of `imxrt-iomuxc` by its own name: a `GPIO_B0_03` type or its
//!   `GPIO_…_ADDR` constants, a pad group such as `gpio_b0`, and the
//!   functions that turn the multiplexer into pads (`into_pads`,
//!   `from_pads`);
//! * the registers that set a pad's function, its electrical configuration
//!   or a port's direction: the `IOMUXC*` and `GPIO1`..`GPIO9` instances,
//!   the modules `ral::iomuxc*` and `ral::gpio` (written so, or imported
//!   from `ral::{…}`), the `GDIR` register, the `SW_MUX_CTL_PAD_*`,
//!   `SW_PAD_CTL_PAD_*` and `*_SELECT_INPUT` registers, and any integer
//!   literal that is an address in their blocks;
//! * a GPIO line by its offset in a port, `without_pin(port, offset)`
//!   (`imxrt-hal`'s `gpio::Output`, `gpio::Input`, `adc`), unless the
//!   offset is `board::NAME` or `oc_board::NAME`, `NAME` a port offset the
//!   board's file declares (`const LED_GPIO2_OFFSET`, which `boot_led.rs`
//!   uses), and the port is `gpio<N>`, `N` that offset's port (`gpio2`):
//!   a literal, a local, a sum or another constant would hide a pin, and
//!   another port would put the offset on another pad;
//! * a `board` other than oc-board, declared (`mod board`, `struct board`,
//!   `trait board`), renamed to (`x as board`) or imported from another
//!   crate (`use x::board`), which would make `board::NAME` any value; the
//!   bindings allowed are `oc_board as board`, `oc_board::{self as board}`,
//!   and the imports from the same crate (`use crate::board`,
//!   `use super::{board, …}`), checked where they lead; and for the same
//!   reason any other `oc_board` (`mod oc_board`, `x as oc_board`,
//!   `use x::oc_board`);
//! * code from a file the rule does not read: the `include` macro, called
//!   or imported under any name, and `path = …` in an attribute, in
//!   `cfg_attr` too.
//!
//! A raw identifier is read by its name: `r#p13` is `p13`.
//!
//! What a textual rule cannot see, and the review of a lot touching these
//! crates must (`docs/agents/review.md`, "The hardware part"): a register
//! address that is not written as one literal (a sum of constants, a value
//! read at run time) and cast to a pointer, which needs `unsafe` and so one
//! of the modules `unsafe_rule.rs` lists; the `ral` modules under an alias
//! (`use ral as r; r::gpio`), whose instances are still refused by name; a
//! module named `board` brought by a glob or by `board::{self}`, or a
//! generic parameter so named (which `non_camel_case_types` refuses); a
//! port rebound under another's name (`let gpio2 = gpio1;`); a pad
//! reached inside a function of another crate (the BSP's or `imxrt-hal`'s,
//! given a port or a peripheral but no pin); a macro of another crate that
//! expands to any of the above.

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use common::{Kind, Token};

/// The single file allowed to name a pin, from the workspace's root.
const BOARD: &str = "crates/oc-board/src/lib.rs";

/// The crates the firmware image is built from that talk to the chip: the
/// firmware, its board and its real-time path (journal/D-038, revision of
/// 2026-11-26).
const FIRMWARE_CRATES: [&str; 3] = ["oc-firmware", "oc-board", "oc-realtime"];

/// The i.MX RT1062's register blocks that drive a pad, first and last
/// address: `IOMUXC_SNVS_GPR` to `IOMUXC_GPR`, `GPIO5`, `GPIO1` to `GPIO4`,
/// `IOMUXC`, and `GPIO6` to `GPIO9` (the reference manual's memory map, as
/// `imxrt-ral` 0.6 declares it).
const PAD_BLOCKS: [(u64, u64); 5] = [
    (0x400A_4000, 0x400A_FFFF),
    (0x400C_0000, 0x400C_3FFF),
    (0x401B_8000, 0x401C_7FFF),
    (0x401F_8000, 0x401F_BFFF),
    (0x4200_0000, 0x4200_FFFF),
];

/// `imxrt-iomuxc`'s pad groups, which are also `Pads`' fields.
const PAD_GROUPS: [&str; 9] = [
    "gpio_emc",
    "gpio_ad_b0",
    "gpio_ad_b1",
    "gpio_b0",
    "gpio_b1",
    "gpio_sd_b0",
    "gpio_sd_b1",
    "gpio_spi_b0",
    "gpio_spi_b1",
];

fn firmware_sources() -> Vec<PathBuf> {
    let workspace = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut sources = Vec::new();
    let mut pending: Vec<PathBuf> = FIRMWARE_CRATES
        .iter()
        .map(|name| workspace.join("crates").join(name).join("src"))
        .collect();
    while let Some(dir) = pending.pop() {
        let entries = fs::read_dir(&dir)
            .unwrap_or_else(|error| panic!("cannot read {}: {error}", dir.display()));
        for entry in entries {
            let path = entry.expect("readable directory entry").path();
            if path.is_dir() {
                pending.push(path);
            } else if path.extension().is_some_and(|ext| ext == "rs") {
                sources.push(path);
            }
        }
    }
    sources.sort();
    sources
}

/// Whether `token` is a BSP pin name such as `P13` or `p13`.
fn is_pin_token(token: &str) -> bool {
    let mut chars = token.chars();
    matches!(chars.next(), Some('p' | 'P'))
        && token.len() > 1
        && chars.all(|character| character.is_ascii_digit())
}

/// Why the identifier `name` reaches a pad, if it does.
fn pad_identifier(name: &str) -> Option<&'static str> {
    let gpio_instance = name
        .strip_prefix("GPIO")
        .is_some_and(|rest| !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit()));
    if is_pin_token(name) {
        Some("a Teensy pin")
    } else if name.starts_with("GPIO_") || PAD_GROUPS.contains(&name) {
        Some("a pad by its chip name")
    } else if name == "into_pads" || name == "from_pads" {
        Some("every pad at once")
    } else if name.starts_with("IOMUXC") || gpio_instance {
        Some("a register block that drives pads")
    } else if name == "GDIR"
        || name.starts_with("SW_MUX_CTL_PAD_")
        || name.starts_with("SW_PAD_CTL_PAD_")
        || name.ends_with("_SELECT_INPUT")
    {
        Some("a register that sets a pad's function or direction")
    } else {
        None
    }
}

/// The value of an integer literal such as `0x401B_C000` or `3u32`.
fn integer_value(literal: &str) -> Option<u64> {
    let digits: String = literal.chars().filter(|&c| c != '_').collect();
    let (radix, body) = match digits.get(..2) {
        Some("0x") => (16, &digits[2..]),
        Some("0o") => (8, &digits[2..]),
        Some("0b") => (2, &digits[2..]),
        _ => (10, digits.as_str()),
    };
    let end = body
        .find(|c: char| !c.is_digit(radix))
        .unwrap_or(body.len());
    u64::from_str_radix(&body[..end], radix).ok()
}

/// Whether `name` reads as a line's offset in a GPIO port,
/// `<SIGNAL>_GPIO<N>_OFFSET`, unlike the board's other constants (a flash
/// offset, a clock).
fn is_port_offset_name(name: &str) -> bool {
    name.strip_suffix("_OFFSET")
        .and_then(|rest| rest.rsplit_once("_GPIO"))
        .is_some_and(|(signal, port)| {
            !signal.is_empty() && !port.is_empty() && port.chars().all(|c| c.is_ascii_digit())
        })
}

/// The port a port offset's name places its line in: `2` in
/// `LED_GPIO2_OFFSET`.
fn offset_port(name: &str) -> Option<&str> {
    name.strip_suffix("_OFFSET")
        .and_then(|rest| rest.rsplit_once("_GPIO"))
        .map(|(_, port)| port)
}

/// The port offsets the board's file declares, `const <SIGNAL>_GPIO<N>_OFFSET`.
fn board_offsets(board: &str) -> Vec<String> {
    common::names(board)
        .windows(2)
        .filter(|pair| pair[0].is_ident("const") && is_port_offset_name(&pair[1].text))
        .map(|pair| pair[1].text.clone())
        .collect()
}

/// The offset's name if `tokens`, an argument, is `board::NAME` or
/// `oc_board::NAME` with `NAME` one of `offsets`, nothing else.
fn board_offset<'a>(tokens: &'a [Token], offsets: &[String]) -> Option<&'a str> {
    match tokens {
        [head, first, second, name]
            if (head.is_ident("board") || head.is_ident("oc_board"))
                && first.is_punct(':')
                && second.is_punct(':')
                && offsets.contains(&name.text) =>
        {
            Some(&name.text)
        }
        _ => None,
    }
}

/// Whether `tokens`, an argument, is port `port` by the name the firmware
/// gives a port it takes from the BSP, `gpio<port>`: `gpio2` for `2`,
/// nothing else.
fn names_port(tokens: &[Token], port: &str) -> bool {
    matches!(tokens, [name] if name.kind == Kind::Ident && name.text == format!("gpio{port}"))
}

/// Whether the `board` at `tokens[index]`, renamed to by `as`, binds
/// oc-board: `oc_board as board` or `oc_board::{self as board}`.
fn renames_oc_board(tokens: &[Token], index: usize) -> bool {
    let before = |back: usize| index.checked_sub(back).map(|at| &tokens[at]);
    if before(2).is_some_and(|t| t.is_ident("oc_board")) {
        return true;
    }
    if !before(2).is_some_and(|t| t.is_ident("self")) {
        return false;
    }
    // `self as board` in a group: the group must be `oc_board::{`.
    let mut depth = 0_usize;
    for at in (0..index).rev() {
        if tokens[at].is_punct('}') {
            depth += 1;
        } else if tokens[at].is_punct('{') {
            if depth == 0 {
                return matches!(at.checked_sub(3).map(|start| &tokens[start..at]),
                    Some([owner, first, second])
                        if owner.is_ident("oc_board") && first.is_punct(':') && second.is_punct(':'));
            }
            depth -= 1;
        }
    }
    false
}

/// If the token at `tokens[index]` is in a `use` declaration, the index of
/// its path's first segment: `x` in `use x::{y, board};`, `oc_board` in
/// `use ::oc_board;`. A `{` that does not follow `::` opens a block, a
/// struct or a pattern, and a `;` ends a statement: neither is in a `use`.
fn use_root(tokens: &[Token], index: usize) -> Option<usize> {
    let mut depth = 0_usize;
    for at in (0..index).rev() {
        let token = &tokens[at];
        if token.is_punct('}') {
            depth += 1;
        } else if token.is_punct('{') {
            if depth > 0 {
                depth -= 1;
            } else if !(at >= 2 && tokens[at - 1].is_punct(':') && tokens[at - 2].is_punct(':')) {
                return None;
            }
        } else if depth == 0 && token.is_punct(';') {
            return None;
        } else if depth == 0 && token.is_ident("use") {
            return (at + 1..=index).find(|&root| !tokens[root].is_punct(':'));
        }
    }
    None
}

/// Whether the identifier at `tokens[index]` is declared as a module, a
/// type or a trait, or renamed to: each would make `board::NAME` its own
/// items.
fn is_declared(tokens: &[Token], index: usize) -> bool {
    const DECLARERS: [&str; 7] = ["mod", "as", "struct", "enum", "union", "trait", "type"];
    index
        .checked_sub(1)
        .is_some_and(|at| DECLARERS.iter().any(|&word| tokens[at].is_ident(word)))
}

/// If the identifier at `tokens[index]` is the last segment of a path a
/// `use` imports (`use x::board;`, `use x::{y, board};`), the index of
/// that path's first segment. Anywhere else (a path's head, a field, a
/// parameter, a local) it is imported by no `use`.
fn imported_from(tokens: &[Token], index: usize) -> Option<usize> {
    let after = tokens.get(index + 1)?;
    let last = after.is_punct(';') || after.is_punct(',') || after.is_punct('}');
    last.then(|| use_root(tokens, index)).flatten()
}

/// Whether `root`, a path's first segment, leads to a binding of the same
/// crate, which the rule checks where it is made: `crate`, `self`, `super`.
fn is_local_root(root: &Token) -> bool {
    root.is_ident("crate") || root.is_ident("self") || root.is_ident("super")
}

/// Whether the `board` at `tokens[index]` binds a name that may not be
/// oc-board: declared (`mod board`, `struct board`), renamed to other than
/// from oc-board (`x as board`), or imported from another crate
/// (`use x::board`); `use crate::board`, `use super::board` and their
/// groups lead to a binding checked where it is made.
fn binds_another_board(tokens: &[Token], index: usize) -> bool {
    if is_declared(tokens, index) {
        return !renames_oc_board(tokens, index);
    }
    imported_from(tokens, index).is_some_and(|root| !is_local_root(&tokens[root]))
}

/// Whether the `oc_board` at `tokens[index]` binds a name that may not be
/// oc-board: declared or renamed to, or imported from another crate; `use
/// oc_board;` is the crate itself.
fn binds_another_oc_board(tokens: &[Token], index: usize) -> bool {
    is_declared(tokens, index)
        || imported_from(tokens, index)
            .is_some_and(|root| root != index && !is_local_root(&tokens[root]))
}

/// Whether the token at `tokens[index]` is inside an attribute, `#[…]` or
/// `#![…]`, within its parentheses (`cfg_attr(…)`) too.
fn in_attribute(tokens: &[Token], index: usize) -> bool {
    let mut depth = 0_usize;
    for at in (0..index).rev() {
        let token = &tokens[at];
        if token.is_punct(')') || token.is_punct(']') || token.is_punct('}') {
            depth += 1;
        } else if token.is_punct('(') || token.is_punct('[') || token.is_punct('{') {
            if depth > 0 {
                depth -= 1;
            } else if token.is_punct('[') {
                let hash = |back: usize| {
                    at.checked_sub(back)
                        .is_some_and(|i| tokens[i].is_punct('#'))
                };
                let bang = at.checked_sub(1).is_some_and(|i| tokens[i].is_punct('!'));
                return hash(1) || (bang && hash(2));
            } else if token.is_punct('{') {
                return false;
            }
        } else if depth == 0 && token.is_punct(';') {
            return false;
        }
    }
    false
}

/// The arguments of the call whose `(` is `tokens[0]`, split at its
/// top-level commas, a trailing comma's empty one dropped; `None` if the
/// call is not closed.
fn call_arguments(tokens: &[Token]) -> Option<Vec<&[Token]>> {
    let mut arguments = Vec::new();
    let mut depth = 0_usize;
    let mut start = 1;
    for (index, token) in tokens.iter().enumerate() {
        if token.is_punct('(') || token.is_punct('[') || token.is_punct('{') {
            depth += 1;
        } else if token.is_punct(')') || token.is_punct(']') || token.is_punct('}') {
            depth = depth.checked_sub(1)?;
            if depth == 0 {
                let last = &tokens[start..index];
                if !last.is_empty() {
                    arguments.push(last);
                }
                return Some(arguments);
            }
        } else if depth == 1 && token.is_punct(',') {
            arguments.push(&tokens[start..index]);
            start = index + 1;
        }
    }
    None
}

/// Whether the `without_pin` at `tokens[0]` is a call whose offset, its
/// second and last argument, is one of the board's port `offsets`, and
/// whose port, its first, is named after that offset's port.
fn without_pin_from_board(tokens: &[Token], offsets: &[String]) -> bool {
    tokens.get(1).is_some_and(|token| token.is_punct('('))
        && call_arguments(&tokens[1..]).is_some_and(|arguments| {
            matches!(arguments.as_slice(), [port, offset]
                if board_offset(offset, offsets)
                    .and_then(offset_port)
                    .is_some_and(|number| names_port(port, number)))
        })
}

/// Whether `module` is the GPIO or IOMUXC registers' module of `ral`.
fn is_pad_module(module: &Token) -> bool {
    module.is_ident("gpio") || (module.kind == Kind::Ident && module.text.starts_with("iomuxc"))
}

/// Whether the `ral` at `tokens[0]` opens a path to the GPIO or IOMUXC
/// registers' module, directly or in a `ral::{…}` group.
fn names_pad_registers(tokens: &[Token]) -> bool {
    match tokens {
        [_, first, second, module, ..]
            if first.is_punct(':') && second.is_punct(':') && is_pad_module(module) =>
        {
            true
        }
        [_, first, second, open, group @ ..]
            if first.is_punct(':') && second.is_punct(':') && open.is_punct('{') =>
        {
            let mut depth = 0_usize;
            for token in group {
                if token.is_punct('{') {
                    depth += 1;
                } else if token.is_punct('}') {
                    let Some(outer) = depth.checked_sub(1) else {
                        return false;
                    };
                    depth = outer;
                } else if depth == 0 && is_pad_module(token) {
                    return true;
                }
            }
            false
        }
        _ => false,
    }
}

/// Every way the code of `source` reaches a pad without the board's table,
/// whose port offsets are `offsets`: its line, the token and why.
fn pad_uses(source: &str, offsets: &[String]) -> Vec<(usize, String, &'static str)> {
    let tokens = common::names(source);
    let mut uses = Vec::new();
    for (index, token) in tokens.iter().enumerate() {
        let after = &tokens[index..];
        let next_is = |ahead: usize, character: char| {
            tokens
                .get(index + ahead)
                .is_some_and(|token| token.is_punct(character))
        };
        let why = match token.kind {
            Kind::Ident if token.is_ident("without_pin") => {
                (!without_pin_from_board(after, offsets))
                    .then_some("a GPIO line by an offset that is not a port offset of the board's")
            }
            Kind::Ident if token.is_ident("ral") || token.is_ident("imxrt_ral") => {
                names_pad_registers(after).then_some("the registers that drive pads")
            }
            Kind::Ident if token.is_ident("board") => binds_another_board(&tokens, index)
                .then_some("a module named `board` that may not be oc-board"),
            Kind::Ident if token.is_ident("oc_board") => binds_another_oc_board(&tokens, index)
                .then_some("a module named `oc_board` that may not be oc-board"),
            // The macro, called or imported under another name.
            Kind::Ident
                if token.is_ident("include")
                    && (next_is(1, '!') || use_root(&tokens, index).is_some()) =>
            {
                Some("code from a file the rule does not read")
            }
            // `path = …` in an attribute, `#[path]` or within `cfg_attr`.
            Kind::Ident
                if token.is_ident("path") && next_is(1, '=') && in_attribute(&tokens, index) =>
            {
                Some("code from a file the rule does not read")
            }
            Kind::Ident => pad_identifier(&token.text),
            Kind::Number => integer_value(&token.text)
                .filter(|value| {
                    PAD_BLOCKS
                        .iter()
                        .any(|&(first, last)| (first..=last).contains(value))
                })
                .map(|_| "an address in a register block that drives pads"),
            _ => None,
        };
        if let Some(why) = why {
            uses.push((token.line, token.text.clone(), why));
        }
    }
    uses
}

/// The tokens of `source` that reach a pad, for the matcher's tests, with
/// the board's port offset of today.
fn flagged(source: &str) -> Vec<String> {
    pad_uses(source, &["LED_GPIO2_OFFSET".to_owned()])
        .into_iter()
        .map(|(_, token, _)| token)
        .collect()
}

#[test]
fn the_token_matcher_recognises_pin_names_only() {
    assert_eq!(flagged("let x = pins.p13;"), ["p13"]);
    assert_eq!(flagged("use teensy4_bsp::pins::common::P0;"), ["P0"]);
    assert_eq!(
        flagged("// pin 13 is the LED, P13 in the BSP"),
        Vec::<String>::new()
    );
    assert_eq!(
        flagged("let pins = board::split(pins); let p = 1; u32;"),
        Vec::<String>::new()
    );
    assert_eq!(
        flagged("Pullup22k ResolutionBits::Res12"),
        Vec::<String>::new()
    );
    assert_eq!(flagged("let s = \"p13\"; /* P13 */"), Vec::<String>::new());
    assert_eq!(flagged("let c = '\"'; let x = pins.p13;"), ["p13"]);
}

#[test]
fn the_matcher_sees_pads_driven_without_a_pin_name() {
    let flags = |source: &str| !flagged(source).is_empty();
    // An offset in a port, other than a path into the board crate.
    assert!(flags("let led = gpio::Output::without_pin(gpio2, 3);"));
    assert!(flags("let led = gpio::Output::without_pin(gpio2, 0x3);"));
    assert!(flags(
        "let n = 3; let led = gpio::Input::without_pin(gpio2, n);"
    ));
    assert!(flags(
        "gpio::Output::without_pin(gpio2, board::LED_GPIO2_OFFSET + 1);"
    ));
    assert!(flags(
        "let make = gpio::Output::without_pin; make(gpio2, 3);"
    ));
    assert!(flags("gpio::Output::without_pin(\n    gpio2,\n    3,\n);"));
    // The registers, by instance, module, register or address.
    assert!(flags(
        "ral::modify_reg!(ral::gpio, gpio, GDIR, |gdir| gdir | 1 << 3);"
    ));
    assert!(flags("let mux = ral::iomuxc::IOMUXC::instance();"));
    assert!(flags("use teensy4_bsp::ral::{gpio, iomuxc};"));
    assert!(flags("use imxrt_ral::{self, gpio::GPIO2};"));
    // Under an alias the module is not seen, its instance is.
    assert_eq!(
        flagged("use teensy4_bsp::ral as r; let g = r::gpio::GPIO2::instance();"),
        ["GPIO2"]
    );
    assert!(flags("let gpr = IOMUXC_GPR::instance();"));
    assert!(flags(
        "write_reg!(r::iomuxc, mux, SW_MUX_CTL_PAD_GPIO_B0_03, 5);"
    ));
    assert!(flags("let gdir = 0x401B_C004 as *mut u32;"));
    assert!(flags("let mux = 0x401f_8150usize as *mut u32;"));
    // A pad by its chip name, or every pad at once.
    assert!(flags(
        "type Led = imxrt_iomuxc::imxrt1060::gpio_b0::GPIO_B0_03;"
    ));
    assert!(flags("let pads = hal::iomuxc::into_pads(iomuxc);"));
    // An offset that is not a port offset the board's file declares, or a
    // `board` that may not be oc-board.
    assert!(flags(
        "gpio::Output::without_pin(gpio2, board::AUDIO_RATE_HZ);"
    ));
    assert!(flags(
        "gpio::Output::without_pin(gpio2, board::SETTINGS_FLASH_OFFSET);"
    ));
    assert!(flags(
        "gpio::Output::without_pin(gpio1, board::TRIG_GPIO1_OFFSET);"
    ));
    assert!(flags(
        "mod board { pub const LED_GPIO2_OFFSET: u32 = 3; } \
         gpio::Output::without_pin(gpio1, board::LED_GPIO2_OFFSET);"
    ));
    assert!(flags("use local::offsets as board;"));
    assert!(flags("use teensy4_bsp::board;"));
    assert!(flags("use other::{self as board};"));
    assert!(flags("use oc_board::{x::{self as board}};"));
    // Code from a file the rule does not read.
    assert!(flags("include!(\"../../pins.in\");"));
    assert!(flags("#[path = \"../../other.rs\"]\nmod other;"));
    assert!(flags("use core::include as inc; inc!(\"x.in\");"));
    assert!(flags("#[cfg_attr(all(), path = \"x.rs\")] mod x;"));
}

#[test]
fn the_matcher_checks_the_port_of_a_board_offset() {
    let flags = |source: &str| !flagged(source).is_empty();
    // The LED's offset in another port is another pad: pin 0, a panel line.
    assert!(flags(
        "gpio::Output::without_pin(gpio1, board::LED_GPIO2_OFFSET);"
    ));
    assert!(flags(
        "gpio::Output::without_pin(gpio12, board::LED_GPIO2_OFFSET);"
    ));
    assert!(flags(
        "gpio::Output::without_pin(port, board::LED_GPIO2_OFFSET);"
    ));
    assert!(flags(
        "gpio::Output::without_pin(ports.gpio2, board::LED_GPIO2_OFFSET);"
    ));
    assert!(flags(
        "let led2 = gpio1; gpio::Output::without_pin(led2, board::LED_GPIO2_OFFSET);"
    ));
}

#[test]
fn the_matcher_reads_raw_identifiers_by_name() {
    let flags = |source: &str| !flagged(source).is_empty();
    assert!(flags("let led = pins.r#p13;"));
    assert!(flags("gpio::Output::r#without_pin(gpio2, 3);"));
    assert!(flags("let g = r#GPIO2::instance();"));
    assert!(flags("r#include!(\"x.in\");"));
}

#[test]
fn the_matcher_refuses_another_oc_board() {
    let flags = |source: &str| !flagged(source).is_empty();
    assert!(flags(
        "mod oc_board { pub const LED_GPIO2_OFFSET: u32 = 0; } \
         gpio::Output::without_pin(gpio2, oc_board::LED_GPIO2_OFFSET);"
    ));
    assert!(flags("use other as oc_board;"));
    assert!(flags("use other::oc_board;"));
    assert!(flags("use other::{x, oc_board};"));
    // A type or a trait named `board` makes `board::NAME` its own items.
    assert!(flags(
        "struct board; impl board { const LED_GPIO2_OFFSET: u32 = 0; }"
    ));
    assert!(flags("trait board {}"));
    assert!(flags("type board = Other;"));
    assert!(flags("use core::{include as inc};"));
}

#[test]
fn the_matcher_lets_board_offsets_and_other_registers_through() {
    let none = Vec::<String>::new();
    assert_eq!(
        flagged("let led = gpio::Output::without_pin(gpio2, board::LED_GPIO2_OFFSET);"),
        none
    );
    assert_eq!(
        flagged("gpio::Output::without_pin(\n    gpio2,\n    oc_board::LED_GPIO2_OFFSET,\n);"),
        none
    );
    assert_eq!(flagged("iomuxc::gpio::prepare(pin);"), none);
    assert_eq!(
        flagged("ral::write_reg!(ral::adc_etc, etc, TRIG0_COUNTER, 0);"),
        none
    );
    assert_eq!(
        flagged("let flash = 0x6000_0000; let ocram = 0x2020_0000;"),
        none
    );
    assert_eq!(
        flagged("let bsp_board::Resources { gpio2, pins, .. } = r;"),
        none
    );
    // How the firmware's crates bind oc-board today.
    assert_eq!(flagged("use oc_board as board;"), none);
    assert_eq!(
        flagged("use oc_board::{self as board, BusClocks, CORE_CLOCK_HZ};"),
        none
    );
    assert_eq!(flagged("use crate::board;"), none);
    assert_eq!(
        flagged("use crate::board::{PATCH_FLASH_OFFSET, SETTINGS_FLASH_OFFSET};"),
        none
    );
    assert_eq!(flagged("use bsp::board as bsp_board;"), none);
    assert_eq!(flagged("let bytes = include_bytes!(\"x.bin\");"), none);
    // A `board` or a `path` that binds no module and brings no file.
    assert_eq!(flagged("fn f(board: u8) {}"), none);
    assert_eq!(flagged("self.board.reset();"), none);
    assert_eq!(flagged("struct S { board: u8 }"), none);
    assert_eq!(flagged("let path = 1; let x = S { path: 2 };"), none);
    assert_eq!(flagged("use oc_board; extern crate oc_board;"), none);
    assert_eq!(flagged("use ::oc_board;"), none);
    // Imports from the same crate lead to a binding checked where it is made.
    assert_eq!(flagged("use crate::{board, settings};"), none);
    assert_eq!(flagged("use super::board;"), none);
    assert_eq!(flagged("use self::board::LED;"), none);
    // Fields and patterns named `board`, an `include` method, a `path`
    // argument of a macro.
    assert_eq!(flagged("let Ctx { board, pins } = ctx;"), none);
    assert_eq!(flagged("let c = Ctx { board }; let b = { board };"), none);
    assert_eq!(flagged("mask.include(3);"), none);
    assert_eq!(flagged("info!(\"{path}\", path = p);"), none);
}

#[test]
fn the_board_declares_its_port_offsets() {
    assert!(is_port_offset_name("LED_GPIO2_OFFSET"));
    assert!(!is_port_offset_name("SETTINGS_FLASH_OFFSET"));
    assert!(!is_port_offset_name("_GPIO2_OFFSET"));
    assert!(!is_port_offset_name("LED_GPIO_OFFSET"));
    assert_eq!(
        board_offsets("pub const LED_GPIO2_OFFSET: u32 = 3; const CLOCK_HZ: u32 = 1;"),
        ["LED_GPIO2_OFFSET"]
    );
}

#[test]
fn only_board_rs_names_a_teensy_pin() {
    let sources = firmware_sources();
    let board = |path: &&PathBuf| path.ends_with(BOARD);
    assert!(
        sources.iter().any(|path| board(&path)),
        "{BOARD} not found: the firmware source layout changed"
    );

    let read = |path: &Path| {
        fs::read_to_string(path)
            .unwrap_or_else(|error| panic!("cannot read {}: {error}", path.display()))
    };
    let offsets = sources
        .iter()
        .find(|path| board(path))
        .map(|path| board_offsets(&read(path)))
        .expect("the board's file, found above");
    let mut violations = Vec::new();
    for path in sources.iter().filter(|path| !board(path)) {
        let source = read(path);
        common::assert_lexes(path, &source);
        for (line, token, why) in pad_uses(&source, &offsets) {
            violations.push(format!("{}:{line}: `{token}`, {why}", path.display()));
        }
    }

    assert!(
        violations.is_empty(),
        "only {BOARD} may name a Teensy pin or reach a pad \
         (journal/D-007); add a signal group there instead:\n{}",
        violations.join("\n")
    );
}
