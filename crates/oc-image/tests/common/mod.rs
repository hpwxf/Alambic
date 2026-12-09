//! Intel HEX files written in memory, and flash contents with a boot header,
//! shared by the tests that read a HEX alone and those that check an ELF
//! against its HEX.

#![allow(
    dead_code,
    unreachable_pub,
    reason = "each test file uses part of this module: an expectation would fail in some of them"
)]

use std::fmt::Write as _;

use oc_image::boot::IVT_OFFSET;
use oc_image::flash::ERASED;
use oc_image::validate::{FCB_TAG, FLEXSPI_BASE};

/// Where the boot data sit in [`boot_flash`], as `imxrt-rt` puts them.
pub const BOOT_DATA_OFFSET: usize = IVT_OFFSET + 0x20;

/// One record, checksum included.
pub fn record(kind: u8, address: u16, data: &[u8]) -> String {
    let mut bytes = vec![u8::try_from(data.len()).unwrap()];
    bytes.extend(address.to_be_bytes());
    bytes.push(kind);
    bytes.extend(data);
    let sum = bytes.iter().fold(0_u8, |sum, &byte| sum.wrapping_add(byte));
    bytes.push(sum.wrapping_neg());
    let mut line = String::from(":");
    for byte in bytes {
        write!(line, "{byte:02X}").unwrap();
    }
    line + "\n"
}

/// The data records of `data` at bus address `start`, 16 bytes a record,
/// with the extended linear address records they need.
pub fn data_records(start: u32, data: &[u8]) -> String {
    let mut out = String::new();
    let mut upper = None;
    for (index, chunk) in data.chunks(16).enumerate() {
        let address = start + u32::try_from(index * 16).unwrap();
        let high = u16::try_from(address >> 16).unwrap();
        if upper != Some(high) {
            out += &record(0x04, 0, &high.to_be_bytes());
            upper = Some(high);
        }
        out += &record(0x00, u16::try_from(address & 0xFFFF).unwrap(), chunk);
    }
    out
}

/// A whole file holding `flash` from [`FLEXSPI_BASE`].
pub fn hex_file(flash: &[u8]) -> String {
    data_records(FLEXSPI_BASE, flash) + &record(0x01, 0, &[])
}

/// Flash contents with a boot header as this firmware's: FCB, IVT pointing
/// at the vector table (`entry`) and at boot data claiming `size` bytes.
pub fn boot_flash(version: u8, entry: u32, size: u32) -> Vec<u8> {
    let mut flash = vec![ERASED; IVT_OFFSET + 0x1010];
    flash[..4].copy_from_slice(&FCB_TAG);
    let ivt_address = FLEXSPI_BASE + u32::try_from(IVT_OFFSET).unwrap();
    let boot_data = FLEXSPI_BASE + u32::try_from(BOOT_DATA_OFFSET).unwrap();
    let mut ivt = vec![0xD1, 0x00, 0x20, version];
    for word in [entry, 0, 0, boot_data, ivt_address, 0, 0] {
        ivt.extend(word.to_le_bytes());
    }
    flash[IVT_OFFSET..IVT_OFFSET + 32].copy_from_slice(&ivt);
    for (at, word) in [FLEXSPI_BASE, size, 0].into_iter().enumerate() {
        let offset = BOOT_DATA_OFFSET + at * 4;
        flash[offset..offset + 4].copy_from_slice(&word.to_le_bytes());
    }
    // The vector table, in flash: initial stack pointer, reset handler.
    let table = (entry - FLEXSPI_BASE) as usize;
    flash[table..table + 4].copy_from_slice(&0x2000_4000_u32.to_le_bytes());
    flash[table + 4..table + 8].copy_from_slice(&0x6000_1031_u32.to_le_bytes());
    flash
}
