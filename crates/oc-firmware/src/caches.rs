//! The MPU's regions, then the instruction and data caches
//! (journal/D-new-caches).
//!
//! Nothing turned the caches on before: neither the boot ROM, `imxrt-rt`,
//! `teensy4-bsp` nor this firmware. With them on, the loop takes about a
//! fifth less time (the OCRAM's constants, the arena), the audio interrupt
//! the same (it reads the DTCM). The regions are `oc_drivers::mpu`'s,
//! tested on the host; this module only writes them, before the first cached
//! access, then the caches.
//!
//! One of the few modules allowed `unsafe` (AGENTS.md): the MPU's registers
//! have no safe writer in `cortex-m`.

#![expect(
    unsafe_code,
    reason = "the MPU's registers written before the caches are on (journal/D-new-caches)"
)]

use cortex_m::peripheral::{CPUID, MPU, SCB};
use oc_drivers::mpu::REGIONS;

/// `MPU_CTRL.ENABLE`, with neither `PRIVDEFENA` (the background region stands
/// for the default map) nor `HFNMIENA`.
const MPU_ENABLE: u32 = 1;

/// What [`enable`] left on, read back for the boot log.
#[derive(Debug, Clone, Copy)]
pub(crate) struct State {
    /// Regions written.
    pub(crate) regions: usize,
    /// `MPU_CTRL` read back.
    pub(crate) mpu_ctrl: u32,
    /// Whether the instruction cache is on.
    pub(crate) icache: bool,
    /// Whether the data cache is on.
    pub(crate) dcache: bool,
}

/// Writes [`REGIONS`], turns the MPU on, then the instruction cache and the
/// data cache, which `cortex-m` invalidates before it turns them on. Called
/// once, at the start of `boot`, before any access to the OCRAM that a stale
/// line could serve.
pub(crate) fn enable(mpu: &mut MPU, scb: &mut SCB, cpuid: &mut CPUID) -> State {
    let implemented = (mpu._type.read() >> 8) & 0xFF;
    cortex_m::asm::dsb();
    // SAFETY: the MPU's registers, written with the core's other masters
    // idle (no DMA runs yet) and with no cached access to undo: the caches
    // are off until the end of this function. `MPU_CTRL` is 0 while the
    // regions are written, so no half-written table ever applies. Every
    // address the firmware uses lies in a region that allows its accesses
    // (`oc-drivers/tests/mpu.rs`), and the PPB, where the MPU's and the
    // SCB's own registers are, is outside the MPU's reach.
    unsafe {
        mpu.ctrl.write(0);
        for (number, region) in (0_u32..).zip(REGIONS.iter()) {
            mpu.rbar.write(region.rbar(number));
            mpu.rasr.write(region.rasr());
        }
        // The regions past the table, of those the hardware has
        // (`MPU_TYPE.DREGION`, 16 here), disabled whatever ran before left
        // in them.
        for number in (0_u32..implemented).skip(REGIONS.len()) {
            mpu.rnr.write(number);
            mpu.rasr.write(0);
        }
        mpu.ctrl.write(MPU_ENABLE);
    }
    cortex_m::asm::dsb();
    cortex_m::asm::isb();
    scb.enable_icache();
    scb.enable_dcache(cpuid);
    State {
        regions: REGIONS.len(),
        mpu_ctrl: mpu.ctrl.read(),
        icache: SCB::icache_enabled(),
        dcache: SCB::dcache_enabled(),
    }
}
