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
//!   the modules `ral::iomuxc*` and `ral::gpio`, the `GDIR` register, the
//!   `SW_MUX_CTL_PAD_*`, `SW_PAD_CTL_PAD_*` and `*_SELECT_INPUT` registers,
//!   and any integer literal that is an address in their blocks;
//! * a GPIO line by its offset in a port, `without_pin(port, offset)`
//!   (`imxrt-hal`'s `gpio::Output`, `gpio::Input`, `adc`), unless the
//!   offset is a path into the board crate (`board::LED_GPIO2_OFFSET`, as
//!   `boot_led.rs` does): a literal, a local or a sum would hide a pin.
//!
//! What a textual rule cannot see, and the review of a lot touching these
//! crates must (`docs/agents/review.md`, "The hardware part"): a register
//! address computed at run time and cast to a pointer, which needs
//! `unsafe` and so one of the modules `unsafe_rule.rs` lists; a pad reached
//! inside a function of another crate (the BSP's or `imxrt-hal`'s, given a
//! port or a peripheral but no pin); a macro of another crate that expands
//! to any of the above.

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

/// Whether `tokens`, an argument, is a path into the board crate:
/// `board::NAME`, `oc_board::NAME`, `crate::board::NAME` or
/// `::oc_board::NAME`, nothing else.
fn is_board_path(tokens: &[Token]) -> bool {
    let mut rest = tokens;
    if rest.first().is_some_and(|token| token.is_ident("crate")) {
        rest = &rest[1..];
    }
    if let [first, second, after @ ..] = rest
        && first.is_punct(':')
        && second.is_punct(':')
    {
        rest = after;
    }
    let Some((head, mut tail)) = rest.split_first() else {
        return false;
    };
    if !(head.is_ident("board") || head.is_ident("oc_board")) || tail.is_empty() {
        return false;
    }
    while let [first, second, segment, after @ ..] = tail {
        if !(first.is_punct(':') && second.is_punct(':') && segment.kind == Kind::Ident) {
            return false;
        }
        tail = after;
    }
    tail.is_empty()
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
/// second and last argument, is a path into the board crate.
fn without_pin_from_board(tokens: &[Token]) -> bool {
    tokens.get(1).is_some_and(|token| token.is_punct('('))
        && call_arguments(&tokens[1..]).is_some_and(
            |arguments| matches!(arguments.as_slice(), [_, offset] if is_board_path(offset)),
        )
}

/// Whether the `ral` at `tokens[0]` opens a path to the GPIO or IOMUXC
/// registers' module.
fn names_pad_registers(tokens: &[Token]) -> bool {
    matches!(tokens, [_, first, second, module, ..]
        if first.is_punct(':')
            && second.is_punct(':')
            && (module.is_ident("gpio") || module.text.starts_with("iomuxc")))
}

/// Every way the code of `source` reaches a pad without the board's table:
/// its line, the token and why.
fn pad_uses(source: &str) -> Vec<(usize, String, &'static str)> {
    let tokens = common::tokens(source);
    let mut uses = Vec::new();
    for (index, token) in tokens.iter().enumerate() {
        let after = &tokens[index..];
        let why = match token.kind {
            Kind::Ident if token.is_ident("without_pin") => (!without_pin_from_board(after))
                .then_some("a GPIO line by an offset that is not a `board::` constant"),
            Kind::Ident if token.is_ident("ral") || token.is_ident("imxrt_ral") => {
                names_pad_registers(after).then_some("the registers that drive pads")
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

/// The tokens of `source` that reach a pad, for the matcher's tests.
fn flagged(source: &str) -> Vec<String> {
    pad_uses(source)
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
    assert!(flags(
        "use teensy4_bsp::ral as r; let g = r::gpio::GPIO2::instance();"
    ));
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
}

#[test]
fn only_board_rs_names_a_teensy_pin() {
    let sources = firmware_sources();
    let board = |path: &&PathBuf| path.ends_with(BOARD);
    assert!(
        sources.iter().any(|path| board(&path)),
        "{BOARD} not found: the firmware source layout changed"
    );

    let mut violations = Vec::new();
    for path in sources.iter().filter(|path| !board(path)) {
        let text = fs::read_to_string(path)
            .unwrap_or_else(|error| panic!("cannot read {}: {error}", path.display()));
        for (line, token, why) in pad_uses(&text) {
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
