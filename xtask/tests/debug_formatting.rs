//! The image's symbols checked for `Debug` formatting
//! (`xtask::symbol_check`, journal/D-038): synthetic `llvm-nm` text in the
//! tool's layout, with no firmware build.

use xtask::applet_size::parse_nm;
use xtask::size_check::CheckStatus;
use xtask::symbol_check::check_debug_formatting;

/// What the image held when its boot log wrote `settings: {outcome:?}`:
/// the derived `Debug`, the `u8`'s, and the builders behind them.
const WITH_DEBUG: &str = "\
00037000 00000140 t <oc_core::settings::LoadOutcome as core::fmt::Debug>::fmt
00037200 00000140 t <&u8 as core::fmt::Debug>::fmt
00037400 00000198 t <core::fmt::Formatter>::debug_tuple_field1_finish
00037600 00000372 t <core::fmt::builders::PadAdapter as core::fmt::Write>::write_str
00070000 00000418 t <core::fmt::Formatter>::pad_integral
00005ac2 00000700 t oc_firmware::settings_in_static
";

/// The same image with words in its log: `Display`'s padding stays, and
/// the interrupt vector named `DebugMonitor` is no formatting.
const WITHOUT: &str = "\
00070000 00000418 t <core::fmt::Formatter>::pad_integral
00070500 00000320 t <core::fmt::Formatter>::pad
00070300 00000200 t core::fmt::num::imp::<impl core::fmt::Display for u32>::fmt
000144bc 00000000 T DebugMonitor
00005ac2 00000646 t oc_firmware::settings_in_static
";

#[test]
fn an_image_without_debug_formatting_passes() {
    let item = check_debug_formatting(&parse_nm(WITHOUT));
    assert_eq!(item.id, "debug-formatting");
    assert_eq!(item.status, CheckStatus::Pass, "{}", item.detail);
}

#[test]
fn debug_formatting_fails_and_is_named() {
    let item = check_debug_formatting(&parse_nm(WITH_DEBUG));
    assert_eq!(item.status, CheckStatus::Fail);
    assert!(
        item.detail.starts_with("4 functions, 850 B"),
        "{}",
        item.detail
    );
    assert!(
        item.detail
            .contains("<core::fmt::builders::PadAdapter as core::fmt::Write>::write_str"),
        "the largest named: {}",
        item.detail
    );
    assert!(
        !item.detail.contains("pad_integral"),
        "`Display` shares it: {}",
        item.detail
    );
}
