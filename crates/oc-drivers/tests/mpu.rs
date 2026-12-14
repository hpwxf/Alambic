//! The MPU's regions and the attributes they give the module's memories
//! (`oc_drivers::mpu`, journal/D-new-caches), checked on the host: the
//! register words against Teensyduino's `configure_cache`, and the
//! addresses the firmware touches against the region that holds them.

use oc_drivers::mpu::{Access, Memory, REGIONS, region_at};

/// Each region's `RASR` word, as Teensyduino's macros build it for the same
/// memory (`startup.c`, `configure_cache`), the OCRAM at its 512 KiB, the
/// flash not executable.
#[test]
fn the_words_are_teensyduinos() {
    let rasr: Vec<u32> = REGIONS.iter().map(oc_drivers::mpu::Region::rasr).collect();
    assert_eq!(
        rasr,
        [
            0x1000_003F, // background: no access, XN, 4 GiB
            0x0708_0025, // ITCM: not cached, read-only, 512 KiB
            0x0702_0021, // boot ROM: write-through, read-only, 128 KiB
            0x1308_0025, // DTCM: not cached, read-write, XN, 512 KiB
            0x130B_0025, // OCRAM: write-back write-allocate, read-write, XN, 512 KiB
            0x1310_0033, // peripherals: device, read-write, XN, 64 MiB
            0x170B_002F, // flash: as Teensyduino's, but XN: nothing runs from it here
        ]
    );
}

#[test]
fn each_region_is_aligned_on_its_size_and_numbered_in_order() {
    for (number, region) in REGIONS.iter().enumerate() {
        let size = 1_u64 << region.size_log2;
        assert_eq!(
            u64::from(region.base) % size,
            0,
            "{} not aligned",
            region.name
        );
        let number = u32::try_from(number).unwrap();
        assert_eq!(
            region.rbar(number),
            region.base | 1 << 4 | number,
            "{}",
            region.name
        );
    }
}

/// What the firmware reads and writes, and how: the stack and the statics
/// never cached, the OCRAM cached, the peripherals as devices.
#[test]
fn the_firmwares_memories_get_their_attributes() {
    let at = |address: u32| region_at(address).unwrap_or_else(|| panic!("{address:#x}"));
    // `.text` in ITCM: executed, never written.
    let itcm = at(0x0000_1000);
    assert_eq!(
        (itcm.memory, itcm.access, itcm.execute),
        (Memory::NonCacheable, Access::ReadOnly, true)
    );
    // The ROM's API tree and flash driver, called by `flash_store.rs`.
    let rom = at(0x0020_001C);
    assert_eq!((rom.access, rom.execute), (Access::ReadOnly, true));
    // The stack, the vectors, `.data`, `.bss`: the DMA's ring and the USB's
    // buffers among them, which must never be cached (journal/D-038).
    for address in [0x2000_0000, 0x2000_4000, 0x2000_d550, 0x2007_FFFF] {
        let dtcm = at(address);
        assert_eq!(
            (dtcm.memory, dtcm.access, dtcm.execute),
            (Memory::NonCacheable, Access::ReadWrite, false)
        );
    }
    // `.rodata`, the arena, the patch buffers.
    for address in [0x2020_0000, 0x2020_bdc0, 0x2027_FFFF] {
        let ocram = at(address);
        assert_eq!(
            (ocram.memory, ocram.access, ocram.execute),
            (Memory::WriteBackAllocate, Access::ReadWrite, false)
        );
    }
    // LPSPI4, the USB controller, the eDMA, a fast GPIO.
    for address in [0x403A_0000, 0x402E_0000, 0x400E_8000, 0x4200_0000] {
        let device = at(address);
        assert_eq!(
            (device.memory, device.execute),
            (Memory::Device, false),
            "{address:#x}"
        );
    }
    // The image and the reserved sectors, written only by the ROM.
    let flash = at(0x601F_0000);
    assert_eq!(
        (flash.memory, flash.access, flash.execute),
        (Memory::WriteBackAllocate, Access::ReadOnly, false)
    );
}

/// What the module does not have is left to the background, which no
/// access, speculative or not, may reach.
#[test]
fn the_rest_is_the_backgrounds() {
    for address in [
        0x2028_0000,
        0x3000_0000,
        0x6100_0000,
        0x7000_0000,
        0x8000_0000,
    ] {
        let region = region_at(address).unwrap_or_else(|| panic!("{address:#x}"));
        assert_eq!(
            (region.name, region.access),
            ("background", Access::None),
            "{address:#x}"
        );
    }
}
