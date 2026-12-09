//! The flash contents laid out from an ELF's loadable segments.
//!
//! Synthetic images are built in memory, as in `xtask/tests/validate_image.rs`,
//! with the HEX file `llvm-objcopy -O ihex` would make from them: each
//! loadable segment's bytes at its load address. `elf_and_hex` is what
//! `cargo xtask hex` and `cargo xtask flash` run on the real firmware.

#![expect(
    clippy::unwrap_used,
    reason = "a test's panic is its failure report, helpers included"
)]

mod common;

use common::{boot_flash, data_records, record};
use oc_image::flash::{ERASED, Format, elf_and_hex, flash_image};
use oc_image::validate::{FCB_TAG, FLEXSPI_BASE, RESERVED_FLASH_START, Rejection, validate_image};

const PT_LOAD: u32 = 1;
const ELF_HEADER: usize = 52;
const PROGRAM_HEADER: usize = 32;

/// One `PT_LOAD` segment: its physical address and its bytes.
struct Load {
    paddr: u32,
    data: Vec<u8>,
}

fn load(paddr: u32, data: &[u8]) -> Load {
    Load {
        paddr,
        data: data.to_vec(),
    }
}

/// A minimal ARM executable holding `loads`, with no section headers (the
/// gate only warns that it cannot find the vector table).
fn elf(loads: &[Load]) -> Vec<u8> {
    let phoff = ELF_HEADER;
    let mut offset = phoff + loads.len() * PROGRAM_HEADER;
    let mut bytes = vec![0; offset];
    bytes[..7].copy_from_slice(&[0x7F, b'E', b'L', b'F', 1, 1, 1]);
    put16(&mut bytes, 16, 2); // ET_EXEC
    put16(&mut bytes, 18, 0x28); // EM_ARM
    put32(&mut bytes, 20, 1);
    put32(&mut bytes, 24, 1); // e_entry
    put32(&mut bytes, 28, u32::try_from(phoff).unwrap());
    put32(&mut bytes, 36, 0x0500_0400); // EABI5, hard float
    put16(&mut bytes, 40, 52);
    put16(&mut bytes, 42, 32);
    put16(&mut bytes, 44, u16::try_from(loads.len()).unwrap());
    put16(&mut bytes, 46, 40);

    for (index, segment) in loads.iter().enumerate() {
        let header = phoff + index * PROGRAM_HEADER;
        let size = u32::try_from(segment.data.len()).unwrap();
        put32(&mut bytes, header, PT_LOAD);
        put32(&mut bytes, header + 4, u32::try_from(offset).unwrap());
        put32(&mut bytes, header + 8, segment.paddr);
        put32(&mut bytes, header + 12, segment.paddr);
        put32(&mut bytes, header + 16, size);
        put32(&mut bytes, header + 20, size);
        bytes.extend(&segment.data);
        offset += segment.data.len();
    }
    bytes
}

fn put16(bytes: &mut [u8], at: usize, value: u16) {
    bytes[at..at + 2].copy_from_slice(&value.to_le_bytes());
}

fn put32(bytes: &mut [u8], at: usize, value: u32) {
    bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
}

fn fcb() -> Vec<u8> {
    let mut block = FCB_TAG.to_vec();
    block.extend([1, 2, 3, 4]);
    block
}

#[test]
fn segments_land_at_their_load_address_with_erased_gaps() {
    let image = flash_image(&elf(&[
        load(FLEXSPI_BASE + 0x100, &[0xAB; 3]),
        load(FLEXSPI_BASE, &fcb()),
    ]))
    .expect("a valid image");
    let bytes = image.bytes();
    assert_eq!(bytes.len(), 0x103);
    assert_eq!(&bytes[..8], fcb().as_slice());
    assert!(bytes[8..0x100].iter().all(|&byte| byte == ERASED));
    assert_eq!(&bytes[0x100..], &[0xAB; 3]);
    assert_eq!(image.format, Format::Elf);
}

#[test]
fn a_segment_without_bytes_writes_nothing() {
    let image = flash_image(&elf(&[load(FLEXSPI_BASE, &fcb()), load(0x2000_0000, &[])]))
        .expect("a .bss-like segment is fine");
    assert_eq!(image.bytes(), fcb().as_slice());
}

#[test]
fn a_segment_loading_outside_the_flash_is_refused() {
    let error = flash_image(&elf(&[
        load(FLEXSPI_BASE, &fcb()),
        load(0x2000_0000, &[1, 2, 3]),
    ]))
    .expect_err("RAM-only bytes would never be written");
    assert!(
        error
            .iter()
            .any(|rejection| rejection.message.contains("outside the application flash")),
        "{error:?}"
    );
}

#[test]
fn overlapping_segments_are_refused() {
    let error = flash_image(&elf(&[
        load(FLEXSPI_BASE, &fcb()),
        load(FLEXSPI_BASE + 4, &[0; 4]),
    ]))
    .expect_err("two segments writing the same bytes");
    assert!(
        error
            .iter()
            .any(|rejection| rejection.message.contains("overlap")),
        "{error:?}"
    );
}

#[test]
fn the_gate_still_runs_first() {
    let error = flash_image(&elf(&[load(RESERVED_FLASH_START - 2, &[0; 4])]))
        .expect_err("no FCB, and the settings overwritten");
    assert!(
        error
            .iter()
            .any(|rejection| rejection.message.contains("reserved flash")),
        "{error:?}"
    );
}

/// The HEX file `llvm-objcopy -O ihex` makes from `loads`: the bytes of
/// each segment that has any, at its load address.
fn objcopy(loads: &[Load]) -> String {
    let mut file = String::new();
    for segment in loads.iter().filter(|segment| !segment.data.is_empty()) {
        file += &data_records(segment.paddr, &segment.data);
    }
    file + &record(0x01, 0, &[])
}

/// Flash contents the boot ROM would start: FCB, IVT, boot data and a
/// vector table.
fn bootable() -> Vec<u8> {
    boot_flash(0x40, FLEXSPI_BASE + 0x2000, 0x2010)
}

fn messages(rejections: &[Rejection]) -> String {
    rejections
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join("\n")
}

/// What [`elf_and_hex`] says of the ELF holding `loads` and its HEX, after
/// checking that the gate of `validate_image` alone lets the ELF through:
/// the cases below are those only the whole gate catches.
fn refused_past_the_gate(elf_bytes: &[u8], hex: &str) -> String {
    if let Err(rejections) = validate_image(elf_bytes) {
        panic!(
            "validate_image already refuses it: {}",
            messages(&rejections)
        );
    }
    messages(&elf_and_hex(elf_bytes, hex.as_bytes()).expect_err("the whole gate refuses it"))
}

#[test]
fn an_elf_and_its_hex_that_agree_pass() {
    let loads = [load(FLEXSPI_BASE, &bootable())];
    let checked = elf_and_hex(&elf(&loads), objcopy(&loads).as_bytes()).expect("a valid pair");
    assert_eq!(checked.elf.format, Format::Elf);
    assert_eq!(checked.hex.format, Format::Hex);
    assert_eq!(checked.elf.bytes(), bootable().as_slice());
    assert_eq!(checked.hex.bytes(), checked.elf.bytes());
}

#[test]
fn a_hex_holding_other_bytes_than_its_elf_is_refused() {
    let loads = [load(FLEXSPI_BASE, &bootable())];
    let mut other = bootable();
    other[0x2008] ^= 0xFF;
    let message = refused_past_the_gate(&elf(&loads), &objcopy(&[load(FLEXSPI_BASE, &other)]));
    assert!(
        message.contains("differ") && message.contains("0x60002008"),
        "{message}"
    );
}

#[test]
fn a_hex_shorter_than_its_elf_is_refused() {
    let loads = [
        load(FLEXSPI_BASE, &bootable()),
        load(FLEXSPI_BASE + 0x3000, &[0xAB; 4]),
    ];
    let message = refused_past_the_gate(&elf(&loads), &objcopy(&loads[..1]));
    assert!(message.contains("differ"), "{message}");
}

#[test]
fn a_hex_failing_its_own_checks_is_refused_and_named() {
    let loads = [load(FLEXSPI_BASE, &bootable())];
    let truncated = data_records(FLEXSPI_BASE, &bootable());
    let message = refused_past_the_gate(&elf(&loads), &truncated);
    assert!(
        message.contains("HEX") && message.contains("no end record"),
        "{message}"
    );
}

#[test]
fn a_segment_loading_in_itcm_is_refused() {
    // Code that runs from ITCM keeps its load address in flash; one at its
    // run address would have the loader write the IVT's page.
    let loads = [
        load(FLEXSPI_BASE, &bootable()),
        load(0x0000_1000, &[1, 2, 3, 4]),
    ];
    let message = refused_past_the_gate(&elf(&loads), &objcopy(&loads));
    assert!(
        message.contains("loads at 0x00001000, outside the application flash"),
        "{message}"
    );
}

#[test]
fn a_segment_over_the_fcb_is_refused() {
    let loads = [
        load(FLEXSPI_BASE, &bootable()),
        load(FLEXSPI_BASE + 4, &[0; 4]),
    ];
    let message = refused_past_the_gate(&elf(&loads), &objcopy(&loads));
    assert!(
        message.contains("overlap in flash at 0x60000004"),
        "{message}"
    );
}

#[test]
fn a_segment_starting_below_the_flash_is_refused() {
    let loads = [
        load(FLEXSPI_BASE, &bootable()),
        load(FLEXSPI_BASE - 0x10, &[0; 0x14]),
    ];
    let message = refused_past_the_gate(&elf(&loads), &objcopy(&loads));
    assert!(
        message.contains("loads at 0x5ffffff0, outside the application flash"),
        "{message}"
    );
}

#[test]
fn a_segment_past_the_end_of_the_file_is_refused() {
    let loads = [
        load(FLEXSPI_BASE, &bootable()),
        load(FLEXSPI_BASE + 0x3000, &[0xAB; 4]),
    ];
    let mut bytes = elf(&loads);
    // The second program header's `p_filesz`, past the file's last byte.
    put32(&mut bytes, ELF_HEADER + PROGRAM_HEADER + 16, 0x100);
    let message = refused_past_the_gate(&bytes, &objcopy(&loads));
    assert!(
        message.contains("extends past the end of the file"),
        "{message}"
    );
}
