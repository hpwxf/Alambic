//! The regions the Cortex-M7's MPU gives the i.MX RT1062's memories before
//! the caches are turned on (journal/D-new-caches).
//!
//! The data cache is safe only where nothing but the processor reads and
//! writes the memory it holds: the DMA's buffers stay in the DTCM, which
//! the cache never holds (journal/D-038), and the flash, which the boot ROM
//! programs behind the cache's back, is read-only to the processor, so that
//! no dirty line of it can be lost when the firmware drops the lines a
//! write changed (`flash_store.rs`). Without an MPU the core also reads
//! ahead into any "Normal" address, peopled or not; the background region
//! forbids every address that no other region names.
//!
//! The rules are NXP's AN12042, *Using the i.MXRT L1 Cache*: the TCMs never
//! cached (§2.1), every address given a type so that the core reads ahead
//! only where memory is (§2.5, §5), the encodings of table 1 (§2.3.1). The
//! table follows Teensyduino's `configure_cache` (`teensy4/startup.c`),
//! which Phazerville runs on this module, less what does not apply here:
//! its NULL trap (`.text` starts at 0), its stack trap (the stack sits at
//! the DTCM's base, below which an overflow faults already), `FlexSPI2` and
//! SEMC (absent or unused on the Teensy 4.0); the OCRAM at its 512 KiB; the
//! flash not executable.
//!
//! Only data here: `oc-firmware`'s `caches.rs` writes it to the registers.

/// How the core may buffer and cache a region (the `TEX`, `C` and `B` bits).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Memory {
    /// Every access in order and to the bus; for the background.
    StronglyOrdered,
    /// A peripheral's registers: never cached, never read ahead.
    Device,
    /// Normal memory, never cached: the TCMs, which the cache bypasses.
    NonCacheable,
    /// Cached for reads, written through: the boot ROM.
    WriteThrough,
    /// Cached, written back, a line allocated on a write: the OCRAM and the
    /// flash.
    WriteBackAllocate,
}

impl Memory {
    /// The `TEX`, `C` and `B` bits of `RASR`.
    const fn bits(self) -> u32 {
        match self {
            Self::StronglyOrdered => 0,
            Self::Device => 2 << 19,
            Self::NonCacheable => 1 << 19,
            Self::WriteThrough => 1 << 17,
            Self::WriteBackAllocate => (1 << 19) | (1 << 17) | (1 << 16),
        }
    }
}

/// What the processor may do there (the `AP` bits, privileged and not
/// alike: the firmware runs privileged throughout).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Access {
    /// Nothing: a fault on an access, and no speculative read.
    None,
    /// Read only.
    ReadOnly,
    /// Read and write.
    ReadWrite,
}

impl Access {
    /// The `AP` bits of `RASR`.
    const fn bits(self) -> u32 {
        match self {
            Self::None => 0,
            Self::ReadOnly => 7 << 24,
            Self::ReadWrite => 3 << 24,
        }
    }
}

/// One region of the MPU.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Region {
    /// What it covers, for the boot log and the tests.
    pub name: &'static str,
    /// Its first address, a multiple of its size.
    pub base: u32,
    /// Its size, as a power of two: from 5 (32 B) to 32 (4 GiB).
    pub size_log2: u32,
    /// How it is cached.
    pub memory: Memory,
    /// What the processor may do there.
    pub access: Access,
    /// Whether code may run from it.
    pub execute: bool,
}

impl Region {
    /// `RBAR` for this region as region `number`: the base, `VALID`, the
    /// number. A higher number wins where two regions overlap.
    #[must_use]
    pub const fn rbar(&self, number: u32) -> u32 {
        self.base | (1 << 4) | number
    }

    /// `RASR`: the attributes, the size (`SIZE` is the power of two less
    /// one) and `ENABLE`.
    #[must_use]
    pub const fn rasr(&self) -> u32 {
        let execute_never = if self.execute { 0 } else { 1 << 28 };
        execute_never | self.access.bits() | self.memory.bits() | ((self.size_log2 - 1) << 1) | 1
    }

    /// Whether `address` lies in it.
    #[must_use]
    pub const fn contains(&self, address: u32) -> bool {
        let offset = address.wrapping_sub(self.base) as u64;
        address >= self.base && offset < (1_u64 << self.size_log2)
    }
}

/// The regions in priority order: region `n` is `REGIONS[n]`, the last one
/// containing an address applies.
pub const REGIONS: [Region; 7] = [
    Region {
        name: "background",
        base: 0,
        size_log2: 32,
        memory: Memory::StronglyOrdered,
        access: Access::None,
        execute: false,
    },
    Region {
        name: "ITCM",
        base: 0x0000_0000,
        size_log2: 19,
        memory: Memory::NonCacheable,
        access: Access::ReadOnly,
        execute: true,
    },
    Region {
        name: "boot ROM",
        base: 0x0020_0000,
        size_log2: 17,
        memory: Memory::WriteThrough,
        access: Access::ReadOnly,
        execute: true,
    },
    Region {
        name: "DTCM",
        base: 0x2000_0000,
        size_log2: 19,
        memory: Memory::NonCacheable,
        access: Access::ReadWrite,
        execute: false,
    },
    Region {
        name: "OCRAM",
        base: 0x2020_0000,
        size_log2: 19,
        memory: Memory::WriteBackAllocate,
        access: Access::ReadWrite,
        execute: false,
    },
    Region {
        name: "peripherals",
        base: 0x4000_0000,
        size_log2: 26,
        memory: Memory::Device,
        access: Access::ReadWrite,
        execute: false,
    },
    Region {
        name: "flash",
        base: FLASH_WINDOW,
        size_log2: 24,
        memory: Memory::WriteBackAllocate,
        access: Access::ReadOnly,
        // Teensyduino runs code from it; nothing does here once `boot` has
        // started, and execute-never keeps the core from fetching ahead
        // into it while the ROM erases or programs it (journal/D-028).
        execute: false,
    },
];

/// The region that applies at `address`: the highest-numbered one holding
/// it. The background holds every address, so `None` only for an empty
/// table.
#[must_use]
pub fn region_at(address: u32) -> Option<&'static Region> {
    REGIONS.iter().rev().find(|region| region.contains(address))
}

/// The base of the `FlexSPI` flash's window on the bus: what an offset
/// given to the boot ROM's flash driver is relative to.
pub const FLASH_WINDOW: u32 = 0x6000_0000;
