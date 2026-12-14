//! Sets `OC_BUILD_ID`, the build identifier shown under the version on the
//! splash screen (journal/D-025), and generates the linker script `t4link.x`,
//! `.bss` sorted by alignment.
//!
//! The runtime used to be configured by `teensy4-bsp`'s `rt` feature, whose
//! build script fixes the `FlexRAM` bank split. Configuring it here makes the
//! split ours: giving ITCM more banks when code runs short is a change to
//! `FLEXRAM_BANKS` (journal/D-038, option B, taken on 2026-12-05), checked by
//! `cargo xtask size`, which reads the split back from the image.

use imxrt_rt::{Family, FlexRamBanks, Memory, RuntimeBuilder};

/// Application flash of the Teensy 4.0: 2 MiB less the 64 KiB reserved at the
/// top (settings, patches, restore program; see `MEMORY.md`).
const FLASH_SIZE: usize = 1984 * 1024;

/// The 16 banks of 32 KiB, split 10 / 6 since `CONTOUR` left 8 / 8 under
/// its 16 KiB of free ITCM (journal/D-038, R16): 320 KiB of ITCM for code, 192 KiB of
/// DTCM for the stack, the vectors, `.data` and `.bss` (the DMA ring among
/// them, which must stay in DTCM, journal/D-033). The dedicated OCRAM is not
/// part of it.
const FLEXRAM_BANKS: FlexRamBanks = FlexRamBanks {
    ocram: 0,
    itcm: 10,
    dtcm: 6,
};

fn main() {
    oc_buildinfo::emit();

    // `.text` in ITCM is load-bearing, not only fast: the settings are written
    // to flash through the boot ROM while the firmware runs, which is safe only
    // because no code executes from flash meanwhile (journal/D-028).
    RuntimeBuilder::from_flexspi(Family::Imxrt1060, FLASH_SIZE)
        .flexram_banks(FLEXRAM_BANKS)
        .text(Memory::Itcm)
        .rodata(Memory::Ocram)
        .data(Memory::Dtcm)
        .bss(Memory::Dtcm)
        .vectors(Memory::Dtcm)
        .stack(Memory::Dtcm)
        .stack_size(16 * 1024)
        .stack_size_env_override("TEENSY4_STACK_SIZE")
        .heap(Memory::Ocram)
        .heap_size(16 * 1024)
        .heap_size_env_override("TEENSY4_HEAP_SIZE")
        .uninit(Memory::Ocram)
        .linker_script_name("t4link.x")
        .build()
        .expect("cannot generate the linker script t4link.x");

    sort_bss_by_alignment();
}

/// The input sections `imxrt-rt` 0.1.8's script gathers into `.bss`, in
/// the order the linker meets them.
const BSS_INPUTS: &str = "*(.bss .bss.*);";

/// The same, sorted by decreasing alignment (`SORT_BY_ALIGNMENT`, which
/// LLD and GNU ld both read).
const BSS_INPUTS_SORTED: &str = "*(SORT_BY_ALIGNMENT(.bss .bss.*));";

/// Sorts `.bss`'s statics by decreasing alignment in the generated script
/// (journal/D-038, D-004).
///
/// In link order, a 4 KiB-aligned static (`imxrt-usbd`'s endpoint state)
/// left up to 4 KiB unused before it, and the DTCM's end jumped by 4 KiB
/// whenever a static before it grew past the gap. Sorted, it comes first
/// and the others follow it with a few bytes between them. LLD's
/// `--sort-section=alignment` would sort every section, `.text` included,
/// which cost the loop about 1 µs on the module; this sorts `.bss` alone.
///
/// The script is `imxrt-rt`'s, regenerated on every run of this script, so
/// the edit applies each time. A version of `imxrt-rt` whose script no
/// longer holds the pattern stops the build here; one that kept the pattern
/// but placed `.bss` otherwise would fail `cargo xtask size` (`bss-order`).
fn sort_bss_by_alignment() {
    let out_dir = std::env::var_os("OUT_DIR").expect("cargo sets OUT_DIR for a build script");
    let script = std::path::Path::new(&out_dir).join("t4link.x");
    let text = std::fs::read_to_string(&script).expect("imxrt-rt has just written t4link.x");
    assert_eq!(
        text.matches(BSS_INPUTS).count(),
        1,
        "t4link.x no longer gathers .bss as `{BSS_INPUTS}`: imxrt-rt's script changed, \
         see sort_bss_by_alignment in crates/oc-firmware/build.rs (journal/D-038)"
    );
    std::fs::write(&script, text.replacen(BSS_INPUTS, BSS_INPUTS_SORTED, 1))
        .expect("t4link.x is writable in OUT_DIR");
}
