# Memory layout of the Teensy 4.0 firmware

## Where the layout comes from

There is **no `memory.x` in this crate, on purpose.**

This crate's `build.rs` drives `imxrt-rt::RuntimeBuilder`, which generates a
complete linker script named `t4link.x` into `OUT_DIR`. `teensy4-bsp` is used
*without* its `rt` feature, whose build script would fix the bank split
below; the configuration is the BSP's, copied, so the split is ours to change
(`FLEXRAM_BANKS` in `build.rs`, journal/D-038). That script defines the memory regions *and* the
i.MX RT boot sections (FlexSPI Configuration Block, Image Vector Table, boot
data). Adding a hand-written `memory.x` would either be ignored or silently
conflict with the generated regions, so the layout is documented here instead
of being duplicated.

The linker is pointed at the generated script from `.cargo/config.toml`:

```toml
[target.thumbv7em-none-eabihf]
rustflags = ["-C", "link-arg=-Tt4link.x"]
```

## Layout produced for the Teensy 4.0

Board-level figures (flash, RAM totals, CPU) match the
[PJRC Teensy technical specifications](https://www.pjrc.com/teensy/techspecs.html).
FlexRAM bank split and section placement below come from `build.rs`
and `imxrt-rt`, not from that page alone.

FlexRAM on the i.MX RT1062 is 512 KiB of configurable banks. `build.rs` splits
it as 10 banks ITCM / 6 banks DTCM / 0 banks OCRAM (the BSP's 6 / 10 until the
module's patches outgrew it, then 8 / 8 until `CONTOUR` left it under its
16 KiB of free ITCM, journal/D-038), and uses the dedicated 512 KiB OCRAM for the heap and
uninitialised data.

| Section         | Address       | Memory | Size    | Contents                                     |
|-----------------|---------------|--------|---------|----------------------------------------------|
| `.boot`         | `0x6000_0000` | FlexSPI flash | 8 KiB   | FCB (`FCFB` magic), IVT, boot data     |
| `.text`         | `0x0000_0000` | ITCM   | 320 KiB | code, executed at zero wait state            |
| `.stack`        | `0x2000_0000` | DTCM   | 16 KiB  | main stack, **lowest** DTCM addresses        |
| `.vector_table` | `0x2000_4000` | DTCM   | 1 KiB   | relocated interrupt vector table             |
| `.data`/`.bss`  | above         | DTCM   | 192 KiB | mutable statics, `.bss`'s sorted by alignment (`build.rs`); `cargo xtask size` maps them (journal/D-038) |
| `.rodata`       | `0x2020_0000` | OCRAM  | —       | constants                                    |
| `.uninit`       | after `.rodata` | OCRAM | 263 KiB | the applets' arena (256 KiB, journal/D-062) and the patch buffers (journal/D-038), in `arena.rs`, each written once by the firmware |
| `.heap`         | after `.uninit` | OCRAM | 16 KiB  | heap (currently unused, no allocator)        |

Total flash budget is **1984 KiB**, the size of the Teensy 4.0 application
partition; `cargo xtask flash` refuses images that exceed it, and any loadable
segment that reaches **`0x601F_0000`**. The top 64 KiB from there are not the
image's:

| Range | Use |
|---|---|
| `0x601F_0000`–`0x601F_3FFF` | the module's settings: four 4 KiB sectors in rotation (`board::SETTINGS_FLASH_OFFSET`, `flash_store.rs`, journal/D-028) |
| `0x601F_4000`–`0x601F_EFFF` | the module's patches: eleven 4 KiB sectors in rotation, the rest of Teensyduino's EEPROM emulation (`board::PATCH_FLASH_OFFSET`, journal/D-060) |
| `0x601F_F000`–`0x601F_FFFF` | the Teensy restore program; never written |

The settings and the patches are erased and programmed through the boot
ROM's `FlexSPI` NOR driver, which is safe while the firmware runs because `.text` executes from
ITCM and nothing else reads the flash meanwhile.

Keeping `.text` in ITCM is therefore load-bearing, not only a speed choice.
The memory budget (what is used, how to measure what an applet costs, what to
change when ITCM runs short, where a large test buffer goes, why DMA buffers
stay in DTCM) is recorded in journal/D-038.

Run `cargo xtask size` for the current figures. That command prints a selective
section table (runtime sections only — DWARF is omitted on purpose) and runs an
automated layout checklist; it exits non-zero if any hard placement invariant
fails. Its budgets come from the bank split the image applies (the
`__flexram_config` symbol), not from the table above, and it warns when less
than 16 KiB of ITCM is left. The flash *loadable* size is reported separately by
`cargo xtask flash --dry-run`, not by the naive `llvm-size` total.

## The MPU and the caches

`caches.rs` writes the MPU's regions at the start of `boot`, then turns on
the instruction and data caches (journal/D-new-caches). The regions are
`oc_drivers::mpu::REGIONS`, tested on the host; a higher number wins:

| # | Region | Base | Size | Memory | Access |
|---|---|---|---|---|---|
| 0 | background | `0x0000_0000` | 4 GiB | strongly ordered | none, not executable |
| 1 | ITCM | `0x0000_0000` | 512 KiB | not cached | read-only |
| 2 | boot ROM | `0x0020_0000` | 128 KiB | write-through | read-only |
| 3 | DTCM | `0x2000_0000` | 512 KiB | not cached | read-write, not executable |
| 4 | OCRAM | `0x2020_0000` | 512 KiB | write-back, write-allocate | read-write, not executable |
| 5 | peripherals | `0x4000_0000` | 64 MiB | device | read-write, not executable |
| 6 | flash | `0x6000_0000` | 16 MiB | write-back, write-allocate | read-only, not executable |

The caches never hold the TCMs: the stack, `.data`, `.bss` and the code are
unaffected. What a DMA touches stays in the DTCM. After each erase or
program, `flash_store.rs` drops the data cache's lines over what changed.

## Stack overflow protection

The plan called for [`flip-link`](https://github.com/knurling-rs/flip-link).
It is **not** used, because it requires a `MEMORY { RAM : ... }` region and
aborts with `MEMORY.RAM not found after scanning linker scripts` against the
ITCM/DTCM/OCRAM regions generated by `imxrt-rt`.

It is also unnecessary here: `flip-link`'s only guarantee is that the stack
sits *below* static data so that an overflow hits unmapped memory instead of
silently corrupting statics. `imxrt-rt` already places `.stack` at
`0x2000_0000`, the very bottom of DTCM, with `.vector_table`, `.data` and
`.bss` above it. The stack grows downwards out of DTCM and immediately faults.
The property is checked automatically by `cargo xtask size` (checklist item
`stack-below-vector-table`): `.stack` must remain at the DTCM base and end at or
before `.vector_table`, with no overlap.

Stack size is 16 KiB and can be overridden at build time through the
`TEENSY4_STACK_SIZE` environment variable, which this crate's `build.rs`
honours (`stack_size_env_override`).

Faulting on overflow is not the same as fitting: the main loop and every
interrupt share this one stack, and nothing else watches how deep it gets.
`cargo xtask size` estimates it (checklist item `stack-depth`, journal/D-038):
each function's frame read from its prologue in the disassembly, the direct
calls followed, the deepest path from `main` plus that of every handler in
the vector table, each with its exception frame. It fails past `.stack` and
warns under 2 KiB of room, and prints the deepest path. A call through a
pointer from this workspace's crates counts as a call to the deepest of the
applets' `App` methods, which it prints too: the applets are reached through
`&dyn App`. Other calls through a pointer (the logger, the storage's wakers)
are not followed, which is what the margin is for.
The engine and the probe's server live in statics (`ENGINE`, `PROBE` in
`src/main.rs`) rather than on this stack.
