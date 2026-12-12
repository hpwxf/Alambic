//! The image's symbols checked for `core`'s float formatting
//! (`xtask::symbol_check`, journal/D-038): synthetic `llvm-nm` text in the
//! tool's layout, with no firmware build.

use xtask::applet_size::parse_nm;
use xtask::size_check::CheckStatus;
use xtask::symbol_check::{check_float_formatting, formatter_references};

/// What the image held after `f32::clamp` entered `ENTROPIC`'s
/// `Source::apply`: its panic message formats both bounds.
const WITH_CLAMP: &str = "\
00085036 00000128 t <f32 as core::fmt::Debug>::fmt
00085164 00003560 t core::fmt::float::float_to_decimal_common_exact::<f32>
00088724 00000452 t core::fmt::float::float_to_decimal_common_shortest::<f32>
00071234 00002160 t core::num::imp::flt2dec::strategy::dragon::mul_pow10
00071300 00002140 t core::num::imp::flt2dec::strategy::dragon::format_shortest
00072000 00002008 t core::num::imp::flt2dec::strategy::grisu::format_shortest_opt
00213060 00000180 t <oc_dsp::entropic::source::Source>::apply
00069000 00000064 T core::panicking::panic_fmt
";

/// The same image without it: the panic machinery stays, the formatting
/// of floats goes.
const WITHOUT: &str = "\
00213060 00000150 t <oc_dsp::entropic::source::Source>::apply
00069000 00000064 T core::panicking::panic_fmt
00070000 00000300 t core::fmt::Formatter::pad_integral
00070300 00000200 t core::fmt::num::imp::<impl core::fmt::Display for u32>::fmt
";

#[test]
fn an_image_without_float_formatting_passes() {
    let item = check_float_formatting(&parse_nm(WITHOUT), &[]);
    assert_eq!(item.id, "float-formatting");
    assert_eq!(item.status, CheckStatus::Pass, "{}", item.detail);
}

#[test]
fn float_formatting_fails_and_is_named() {
    let item = check_float_formatting(&parse_nm(WITH_CLAMP), &formatter_references(DISASSEMBLY));
    assert_eq!(item.status, CheckStatus::Fail);
    assert!(
        item.detail.starts_with("5 functions, 10320 B"),
        "{}",
        item.detail
    );
    assert!(
        item.detail
            .contains("(core::fmt::float::float_to_decimal_common_exact::<f32>, core::num::imp::flt2dec::strategy::dragon::mul_pow10, "),
        "the largest first: {}",
        item.detail
    );
    assert!(item.detail.contains("hold"), "{}", item.detail);
}

/// `ENTROPIC`'s `Source::apply` builds the panic's `fmt::Arguments` with
/// the address of `<f32 as Debug>::fmt` (Thumb bit set) in two halves;
/// `float_to_decimal_common_exact` calls back into `core`, which is not a
/// caller to name; `demo` calls `Display` directly.
const DISASSEMBLY: &str = "\
target/oc-firmware:\tfile format elf32-littlearm

Disassembly of section .text:

00014c2c <<f32 as core::fmt::Debug>::fmt>:
   14c2c:      \tpush\t{r7, lr}
   14c2e:      \tbl\t0x14cac <core::fmt::float::float_to_decimal_common_exact::<f32>>

00014c80 <<f32 as core::fmt::Display>::fmt>:
   14c80:      \tpush\t{r7, lr}
   14c82:      \tbl\t0x14cac <core::fmt::float::float_to_decimal_common_exact::<f32>>

00014cac <core::fmt::float::float_to_decimal_common_exact::<f32>>:
   14cac:      \tpush\t{r4, r5, r6, r7, lr}
   14cae:      \tmovw\tr3, #0x4c2d
   14cb2:      \tmovt\tr3, #0x1
   14cb6:      \tpop\t{r4, r5, r6, r7, pc}

00034124 <<oc_dsp::entropic::source::Source>::apply>:
   34124:      \tpush\t{r4, r5, r6, r7, lr}
   34296:      \tmovw\tr0, #0x4c2d
   3429a:      \tadd\tr1, sp, #0x4
   3429c:      \tmovt\tr0, #0x1
   342c4:      \tbl\t0x11c20 <core::panicking::panic_fmt>

00034400 <oc_core::demo>:
   34400:      \tmovw\tr2, #0x4c2d
   34404:      \tmovt\tr2, #0x2
   34408:      \tbl\t0x14c80 <<f32 as core::fmt::Display>::fmt>
";

#[test]
fn the_callers_are_found_by_address_and_by_call() {
    let found = formatter_references(DISASSEMBLY);
    let pairs: Vec<(&str, &str)> = found
        .iter()
        .map(|found| (found.caller.as_str(), found.formatter.as_str()))
        .collect();
    assert_eq!(
        pairs,
        [
            (
                "<oc_dsp::entropic::source::Source>::apply",
                "<f32 as core::fmt::Debug>::fmt"
            ),
            ("oc_core::demo", "<f32 as core::fmt::Display>::fmt"),
        ],
        "core's own references left out, a different high half not a match"
    );
}

#[test]
fn the_row_names_the_caller() {
    let item = check_float_formatting(&parse_nm(WITH_CLAMP), &formatter_references(DISASSEMBLY));
    assert!(
        item.detail.contains(
            "used by <oc_dsp::entropic::source::Source>::apply (<f32 as core::fmt::Debug>::fmt), oc_core::demo (<f32 as core::fmt::Display>::fmt)"
        ),
        "{}",
        item.detail
    );
}

#[test]
fn a_reference_through_data_only_says_so() {
    let item = check_float_formatting(&parse_nm(WITH_CLAMP), &[]);
    assert!(
        item.detail.contains("no caller found in the code"),
        "{}",
        item.detail
    );
}

/// `f32::clamp` kept out of line: the address is loaded in `core`, the
/// workspace only calls `clamp`; a `core` function no one outside calls
/// is named itself.
const CLAMP_OUT_OF_LINE: &str = "\
00014c2c <<f32 as core::fmt::Debug>::fmt>:
   14c2c:      \tpush\t{r7, lr}

00020000 <core::f32::<impl f32>::clamp>:
   20000:      \tmovw\tr0, #0x4c2d
   20004:      \tmovt\tr0, #0x1
   20008:      \tbl\t0x11c20 <core::panicking::panic_fmt>

00020100 <core::option::expect_failed_with_f32>:
   20100:      \tmovw\tr1, #0x4c2d
   20104:      \tmovt\tr1, #0x1

00034124 <<oc_dsp::entropic::source::Source>::apply>:
   34124:      \tpush\t{r4, r5, r6, r7, lr}
   34128:      \tbl\t0x20000 <core::f32::<impl f32>::clamp>
";

#[test]
fn a_caller_through_core_is_named_with_the_core_function() {
    let found = formatter_references(CLAMP_OUT_OF_LINE);
    let named: Vec<String> = found.iter().map(ToString::to_string).collect();
    assert_eq!(
        named,
        [
            "<oc_dsp::entropic::source::Source>::apply (<f32 as core::fmt::Debug>::fmt via core::f32::<impl f32>::clamp)",
            "core::option::expect_failed_with_f32 (<f32 as core::fmt::Debug>::fmt)",
        ]
    );
}
