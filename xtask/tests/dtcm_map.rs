//! What the DTCM holds and how many `FlexRAM` banks it needs
//! (`xtask::size_check::check_dtcm_banks`, `xtask::dtcm_map`,
//! journal/D-038): checked on synthetic `llvm-size` sections and `llvm-nm`
//! text shaped like `master`'s image at `237849c`, with no firmware build.

use xtask::dtcm_map::{DataSymbol, check_bss_order, dtcm_map, format_map, parse_nm_data};
use xtask::size_check::{CheckStatus, FlexRamSplit, Section, check_dtcm_banks};

/// The split `master` applies: 10 ITCM / 6 DTCM (`__flexram_config`).
const SPLIT_10_6: u32 = 0xffff_faaa;

/// One line of `llvm-nm --print-size --demangle --defined-only -t d`.
fn nm_line(address: u64, size: u64, kind: char, name: &str) -> String {
    format!("{address:010} {size:010} {kind} {name}\n")
}

fn section(name: &str, addr: u64, size: u64) -> Section {
    Section {
        name: name.to_owned(),
        size,
        addr,
    }
}

/// `master`'s DTCM sections: the stack, the vectors, `.data`, and a `.bss`
/// aligned on 4 KiB by `imxrt-usbd`'s endpoint state.
fn master_sections() -> Vec<Section> {
    vec![
        section(".stack", 0x2000_0000, 0x4000),
        section(".vector_table", 0x2000_4000, 0x2b8),
        section(".data", 0x2000_42b8, 0x2820),
        section(".bss", 0x2000_7000, 0x9204),
        section(".rodata", 0x2020_0000, 0xbdb0),
    ]
}

/// `master`'s statics in the DTCM, and a function and a constant that are
/// not, which the map must leave out.
fn master_nm() -> String {
    [
        nm_line(0x0000_1000, 120, 'T', "oc_firmware::run"),
        nm_line(0x2020_0000, 4288, 'r', "<oc_core::apps::AppHost>::EMPTY"),
        nm_line(0x2000_42b8, 5960, 'd', "oc_firmware::PROBE"),
        nm_line(
            0x2000_5a00,
            392,
            'd',
            "imxrt_hal::chip::selection::drivers::dma::DMA",
        ),
        nm_line(0x2000_5b88, 4, 'd', "log::LOGGER"),
        nm_line(0x2000_5b90, 2096, 'd', "oc_realtime::STATE"),
        nm_line(0x2000_63c0, 1816, 'd', "oc_realtime::MAILBOX"),
        nm_line(0x2000_7000, 7201, 'b', "oc_firmware::PATCH_BUFFERS"),
        nm_line(0x2000_8c28, 7328, 'b', "oc_firmware::ENGINE"),
        nm_line(0x2000_a8c8, 804, 'b', "oc_firmware::PATCHES"),
        nm_line(0x2000_abec, 1056, 'b', "oc_firmware::SETTINGS"),
        nm_line(0x2000_c000, 8192, 'b', "oc_firmware::usb::ENDPOINT_STATE"),
        nm_line(0x2000_e000, 4097, 'b', "oc_firmware::usb::ENDPOINT_MEMORY"),
        nm_line(0x2000_f058, 4112, 'b', "oc_firmware::usb_log::QUEUE"),
        nm_line(0x2001_0100, 256, 'b', "oc_realtime::irq::RING"),
        // An alias inside `ENGINE`, which must count once.
        nm_line(0x2000_8c28, 512, 'b', "oc_firmware::ENGINE_ALIAS"),
        // A zeroed static outside `.bss`, in OCRAM's `.uninit`.
        nm_line(0x2020_bdb0, 7200, 'b', "oc_firmware::arena::PATCH_BUFFERS"),
    ]
    .concat()
}

#[test]
fn only_data_and_bss_symbols_are_read() {
    let symbols = parse_nm_data(&master_nm());
    assert_eq!(symbols.len(), 15, "{symbols:?}");
    assert_eq!(
        symbols[0],
        DataSymbol {
            address: 0x2000_42b8,
            size: 5960,
            name: "oc_firmware::PROBE".to_owned(),
        }
    );
}

/// 66 052 B is 516 B more than two banks: the DTCM needs three, so the
/// ITCM can never have more than thirteen.
#[test]
fn the_banks_row_says_how_far_the_dtcm_is_past_a_boundary() {
    let item = check_dtcm_banks(&master_sections(), &FlexRamSplit::from_config(SPLIT_10_6));
    assert_eq!(item.id, "dtcm-banks");
    assert_eq!(item.status, CheckStatus::Pass, "{}", item.detail);
    for expected in ["66052 B", "3 of the 6 banks", "516 B over 2", "13"] {
        assert!(
            item.detail.contains(expected),
            "{expected:?} in {}",
            item.detail
        );
    }
}

#[test]
fn a_dtcm_on_a_bank_boundary_is_not_past_it() {
    let sections = vec![
        section(".stack", 0x2000_0000, 0x4000),
        section(".vector_table", 0x2000_4000, 0x400),
        section(".bss", 0x2000_4400, 0x10000 - 0x4400),
    ];
    let item = check_dtcm_banks(&sections, &FlexRamSplit::from_config(SPLIT_10_6));
    assert_eq!(item.status, CheckStatus::Pass, "{}", item.detail);
    assert!(item.detail.contains("2 of the 6 banks"), "{}", item.detail);
    assert!(item.detail.contains("on the boundary"), "{}", item.detail);
    assert!(!item.detail.contains("over 1"), "{}", item.detail);
}

/// More DTCM than the split gives: the image does not start, as
/// `dtcm-budget` says too.
#[test]
fn a_dtcm_larger_than_its_banks_fails() {
    let sections = vec![
        section(".stack", 0x2000_0000, 0x4000),
        section(".bss", 0x2000_4000, 0x30000),
    ];
    let item = check_dtcm_banks(&sections, &FlexRamSplit::from_config(SPLIT_10_6));
    assert_eq!(item.status, CheckStatus::Fail, "{}", item.detail);
}

#[test]
fn the_map_lists_the_large_statics_in_address_order() {
    let map = dtcm_map(&master_sections(), &parse_nm_data(&master_nm()));
    assert_eq!(map.used, 66_052);
    let names: Vec<&str> = map.large.iter().map(|piece| piece.name.as_str()).collect();
    assert_eq!(
        names,
        [
            ".stack",
            ".vector_table",
            "oc_firmware::PROBE",
            "imxrt_hal::chip::selection::drivers::dma::DMA",
            "oc_realtime::STATE",
            "oc_realtime::MAILBOX",
            "oc_firmware::PATCH_BUFFERS",
            "oc_firmware::ENGINE",
            "oc_firmware::PATCHES",
            "oc_firmware::SETTINGS",
            "oc_firmware::usb::ENDPOINT_STATE",
            "oc_firmware::usb::ENDPOINT_MEMORY",
            "oc_firmware::usb_log::QUEUE",
            "oc_realtime::irq::RING",
        ]
    );
    assert_eq!(
        map.small.bytes, 4,
        "log::LOGGER, the alias and the static in OCRAM not counted"
    );
    assert_eq!(map.small.count, 1);
    let engine = map
        .large
        .iter()
        .find(|piece| piece.name == "oc_firmware::ENGINE");
    assert_eq!(engine.map(|piece| piece.size), Some(7328));
}

/// The two gaps of the issue: the end of `.data` to the 4 KiB-aligned
/// `.bss`, and `SETTINGS`'s end to the endpoint state's 4 KiB alignment.
#[test]
fn the_map_finds_the_gaps_and_what_follows_them() {
    let map = dtcm_map(&master_sections(), &parse_nm_data(&master_nm()));
    let large: Vec<(u64, &str)> = map
        .gaps
        .iter()
        .filter(|gap| gap.bytes >= 1024)
        .map(|gap| (gap.bytes, gap.before.as_str()))
        .collect();
    assert_eq!(
        large,
        [
            (0x2000_7000 - 0x2000_6ad8, "oc_firmware::PATCH_BUFFERS"),
            (
                0x2000_c000 - 0x2000_b00c,
                "oc_firmware::usb::ENDPOINT_STATE"
            ),
        ]
    );
    // Every byte from the base to the end is a piece, a small static or a gap.
    let pieces: u64 = map.large.iter().map(|piece| piece.size).sum();
    let gaps: u64 = map.gaps.iter().map(|gap| gap.bytes).sum();
    assert_eq!(pieces + map.small.bytes + gaps, map.used);
}

#[test]
fn the_printed_map_names_the_gaps() {
    let text = format_map(&dtcm_map(&master_sections(), &parse_nm_data(&master_nm())));
    assert!(text.contains("oc_firmware::ENGINE"), "{text}");
    assert!(text.contains(".bss"), "{text}");
    assert!(
        text.contains("4084 B before oc_firmware::usb::ENDPOINT_STATE"),
        "{text}"
    );
}

/// `master`'s `.bss` in link order: the endpoint state's 4 KiB alignment
/// leaves 4 084 B before it, inside `.bss`. The row fails and names it.
#[test]
fn a_gap_inside_bss_fails_the_order_row() {
    let sections = master_sections();
    let item = check_bss_order(
        &sections,
        &dtcm_map(&sections, &parse_nm_data(&master_nm())),
    );
    assert_eq!(item.id, "bss-order");
    assert_eq!(item.status, CheckStatus::Fail, "{}", item.detail);
    assert!(
        item.detail
            .contains("4084 B before oc_firmware::usb::ENDPOINT_STATE"),
        "{}",
        item.detail
    );
}

/// The same statics sorted by decreasing alignment, as the linker script
/// asks: the endpoint state first, nothing but a few bytes between the
/// others. The gap before `.bss` itself is not `.bss`'s.
#[test]
fn bss_sorted_by_alignment_passes() {
    let sections = vec![
        section(".stack", 0x2000_0000, 0x4000),
        section(".vector_table", 0x2000_4000, 0x2b8),
        section(".data", 0x2000_42b8, 0x2820),
        section(".bss", 0x2000_7000, 0x5db4),
    ];
    let nm = [
        nm_line(0x2000_42b8, 5960, 'd', "oc_firmware::PROBE"),
        nm_line(0x2000_7000, 8192, 'b', "oc_firmware::usb::ENDPOINT_STATE"),
        nm_line(0x2000_9000, 256, 'b', "oc_realtime::irq::RING"),
        nm_line(0x2000_9100, 7328, 'b', "oc_firmware::ENGINE"),
        nm_line(0x2000_ada0, 4097, 'b', "oc_firmware::usb::ENDPOINT_MEMORY"),
        nm_line(0x2000_bda4, 4112, 'b', "oc_firmware::usb_log::QUEUE"),
    ]
    .concat();
    let item = check_bss_order(&sections, &dtcm_map(&sections, &parse_nm_data(&nm)));
    assert_eq!(item.status, CheckStatus::Pass, "{}", item.detail);
}

/// A gap that starts before `.bss` and runs into it: only its part inside
/// `.bss` counts, here 512 B of symbol-less data at its start.
#[test]
fn a_gap_running_into_bss_counts_its_part_inside() {
    let sections = vec![
        section(".stack", 0x2000_0000, 0x4000),
        section(".data", 0x2000_4000, 0x100),
        section(".bss", 0x2000_5000, 0x1200),
    ];
    let nm = nm_line(0x2000_5200, 0x1000, 'b', "oc_firmware::ENGINE");
    let item = check_bss_order(&sections, &dtcm_map(&sections, &parse_nm_data(&nm)));
    assert_eq!(item.status, CheckStatus::Fail, "{}", item.detail);
    assert!(
        item.detail.contains("512 B before oc_firmware::ENGINE"),
        "{}",
        item.detail
    );
}

#[test]
fn an_image_without_bss_warns() {
    let sections = vec![section(".stack", 0x2000_0000, 0x4000)];
    let item = check_bss_order(&sections, &dtcm_map(&sections, &[]));
    assert_eq!(item.status, CheckStatus::Warn, "{}", item.detail);
}
