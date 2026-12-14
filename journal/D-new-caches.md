# D-new-caches — The caches turned on, behind the MPU of Teensyduino

| | |
|---|---|
| **Identifier** | D-new-caches |
| **Date** | 2026-12-14 |
| **Author** | Pascal Havé |
| **Status** | adopted |
| **Commits** | ADR, `oc_drivers::mpu` (the regions, tested on the host), `oc-firmware`'s `caches.rs`, the flash's lines dropped after a write in `flash_store.rs` |
| **Relations** | the memory budget and the DMA's buffers in DTCM of D-038; the DAC's DMA and ring of D-033; the flash driver of D-028 and the patches of D-060; the `unsafe` modules of D-003; the persistent panic of issue #64 (D-018) |

## 1. Context

Mapping the DTCM (D-038's revision of the same day) led to reading the caches' state on the module:
`SCB::icache_enabled()` and `dcache_enabled()` are false. Nothing turns them on: neither the RT1062's boot ROM,
`imxrt-rt`, `teensy4-bsp` nor the firmware. D-038 had written the OCRAM "cached"; every access to it went to the bus.
Code and stack sit in the TCMs, which the caches never hold, so the cost falls on what lies in the OCRAM: `.rodata`
(fonts, tables, the applets' constants), the arena, the patch buffers.

A trial on the module (`9a5aaee` and two experiment builds, the same patch: `RECORDER`, `ACIDITY`, `NOTES`,
`CONTOUR`; `cargo probe stats`, 30 s windows, mean / max in µs):

| | caches off | caches on, default map | MPU, then caches |
|---|---|---|---|
| `tick` | 66.9 / 285 | 53.8 / 229 | 53.8 / 230 |
| `update` | 44.1 / 53.4 | 35.1 / 39.4 | 35.2 / 39.5 |
| `render` | 221.5 / 223.7 | 178.0 / 181.8 | 179.0 / 182.4 |
| `audio` | 4.01 / 5.58 | 4.00 / 5.61 | 4.03 / 5.67 |
| settings and patch loaded at start-up | 18 548 | 13 447 | 13 358 |

Both cached builds started, logged, served the probe (five `save` / `load` / `save` round trips, identical files),
captured the screen and restarted into the bootloader; the last ran 300 s without a fault (300 002 ticks,
14 285 810 audio interrupts, 47 619 a second). No flash write was tried: only the panel triggers one.

**What the data cache asks for**, from NXP's AN12042 (*Using the i.MXRT L1 Cache*, Rev. 1, 12/2017), read whole:

* the caches are 32 KiB each, the data cache 4-way, the instruction cache 2-way, with lines of 32 B; the TCMs "bypass
  the L1 cache" (§2.1);
* by default the OCRAM and the `FlexSPI` window are Normal, cacheable, write-back, write-allocate; the TCMs are not
  cached (§2.3.2, table 2), so turning the data cache on with no MPU caches both (option B below);
* the core reads ahead into Normal memory at any time, never into Device or Strongly-ordered memory, and fetches
  instructions ahead never from an execute-never region (§2.5); "if prefetching happens on invalid address, it will
  generate bus fault", so the MPU must give every address a correct type, the unused space Device memory in NXP's
  example (§5);
* a buffer a DMA reads must be cleaned from the cache before the transfer, one it writes invalidated after, aligned on
  32 B; non-cacheable buffers are recommended (§4.1, §4.3, §6);
* the cache is invalidated before it is turned on (§3.1, §6);
* the flash is erased and programmed by `FlexSPI`'s IP commands, not through AHB: "A cache invalid operation is needed
  before CPU read the FlexSPI memory map after any erase and program completed" (§6);
* `TEX`, `C`, `B`: Strongly-ordered 000/0/0, Normal non-cacheable 001/0/0, write-through 000/1/0, write-back
  write-allocate 001/1/1 (§2.3.1, table 1); the region's size is 2^(SIZE+1) bytes, its base a multiple of it, the
  highest-numbered region wins (§2.4, §4.3.2).

**What the firmwares of this module do**, read in their sources. Teensyduino, on which Phazerville runs, configures the
MPU in `configure_cache` (`teensy4/startup.c`) before it turns both caches on: a background region of 4 GiB,
Strongly-ordered with no access (its comment links Arm's article on reads outside any region), the TCMs not cached,
the ROM write-through and read-only, the OCRAM and the flash write-back write-allocate, the peripherals as Device
(`TEX` 010, Device not shared, where AN12042's table lists the shared Device 000/0/1), a NULL and a stack trap. Its
emulated EEPROM reads the flash through the cached window and, after each erase or program, drops the cache's lines
over the range (`arm_dcache_delete`) and resets the `FlexSPI` to empty its AHB buffer (`teensy4/eeprom.c`).
Phazerville keeps its settings and its ADC's DMA buffer in the cached OCRAM, the buffer aligned on a line and
invalidated before each read (`OC_ADC.cpp`); it turns the caches off only before jumping into another firmware slot
(`util/cachedisable.h`). Squares-and-Circles' base firmware is not published; its engines, loaded at run time, do no
cache maintenance of their own.

Sources read:

* NXP, [AN12042, *Using the i.MXRT L1 Cache*](https://www.nxp.com/docs/en/application-note/AN12042.pdf), Rev. 1,
  12/2017: the sections cited above.
* [Teensyduino's core as Phazerville builds it](https://github.com/djphazer/teensy_cores/tree/02938e88cf6c7371f3eef35b558c304cd5e7d3c2):
  `teensy4/startup.c` (`configure_cache`), `teensy4/eeprom.c`.
* [Phazerville](https://github.com/djphazer/O_C-Phazerville): `software/src/OC_ADC.cpp`,
  `software/src/util/cachedisable.h`, `software/platformio.ini`.
* [Squares-and-Circles](https://github.com/eh2k/squares-and-circles): the engines and `lib/udynlink`.

Not read, cited by the above: Arm's *Cortex-M7 Processor Technical Reference Manual* and *User Guide* (AN12042's
references), the ARMv7-M Architecture Reference Manual (DDI 0403E, which Teensyduino's macros cite) and Arm's article
on reads outside any MPU region; their pages could not be fetched as text.

## 2. Options considered

* **A** — the caches off, as found.
* **B** — both caches on, the default memory map's attributes.
* **C** — Teensyduino's MPU, then both caches; the flash's lines dropped after each change.
* **D** — as C, the flash's window not cached.

Within C: the space the module does not have as Device memory (AN12042's example) or as no access (Teensyduino's);
the flash executable (Teensyduino's) or not; the table written in the firmware or kept as data in `oc-drivers`.

## 3. Decision

**C.**

* `oc_drivers::mpu::REGIONS`, in priority order: a background of 4 GiB with no access, the ITCM not cached and
  read-only, the boot ROM write-through and read-only, the DTCM not cached and not executable, the OCRAM (512 KiB)
  write-back write-allocate and not executable, the peripherals as devices, the flash (16 MiB) write-back
  write-allocate, read-only and not executable. Teensyduino's table less its NULL and stack traps (`.text` starts at 0, the stack at
  the DTCM's base), `FlexSPI2` and SEMC (absent or unused here); the OCRAM at its own 512 KiB rather than 1 MiB.
* `oc-firmware`'s `caches.rs`, a module allowed `unsafe` (D-003), writes the regions at the start of `boot`, turns
  the MPU on, then the instruction cache and the data cache (which `cortex-m` invalidates first). The boot log says
  so: `caches: MPU 7 regions (ctrl 0x1), icache true, dcache true`.
* `flash_store.rs` drops the data cache's lines over each erased sector and programmed page, after the ROM's
  `clear_cache`.
* D-038's rule becomes load-bearing: what a DMA reads or writes stays in the DTCM.

## 4. Why

* **C rather than A.** The loop takes a fifth less time and the start-up's load of the patches a quarter less; the
  audio interrupt, which reads the DTCM, is unchanged, its maximum too, with `RECORDER` walking the arena and the
  screen drawn meanwhile.
* **C rather than B.** The same speed, measured, and no read ahead anywhere the module has no memory, which AN12042
  asks for (§5). Teensyduino and Phazerville, which run on this module with their caches on, do it this way.
* **A background with no access rather than NXP's unused space as Device.** Both keep the core from reading ahead
  there (AN12042 §2.5); no access also faults on a stray access instead of reaching an empty bus. Teensyduino's
  choice, proven on this module.
* **C rather than D.** The firmware reads the flash through the ROM's `read`, not its window, so the window's cache
  hardly matters; but whether the ROM reads it through its window is not documented. Dropping the lines after a change
  makes the question moot, as AN12042 (§6) asks and Teensyduino does, at the cost of a few µs a page.
* **The flash not executable rather than executable, as Teensyduino has it.** Nothing runs from it once `boot` has
  started: `Reset` and `__pre_init` lie there, `main` never returns, Teensyduino runs its code from the flash, this
  firmware from the ITCM. Execute-never keeps the core from fetching instructions ahead there (AN12042 §2.5) while
  the ROM erases or programs it, which D-028 asks: nothing may read the flash meanwhile.
* **The table in `oc-drivers` rather than in the firmware.** It is data, tested on the host: Teensyduino's words, the
  alignment of each region, the attributes at each address the firmware uses, the background everywhere else.

## 5. What would change our mind

* A flash write that fails or reads back stale with the caches on (TESTING 9.3o, 9.5): the window not cached (D), or
  the `FlexSPI` reset after a write, as Teensyduino.
* A buffer a DMA must reach in the OCRAM: clean and invalidate around each transfer, the buffer aligned on 32 B, or a
  region of the MPU not cached for it.
* A record meant to survive a reset in the OCRAM (issue #64): it must be cleaned from the cache before the reset.
* A fault or a hang the trial did not show (a read the background forbids): the boot log and the SOS say where; an
  address the firmware needs gets a region.
* The audio interrupt reading the OCRAM on its hot path: its maximum to watch, a miss costing more than an uncached
  read.

## Revisions

<a id="r0"></a>

### R0 — 2026-12-14: initial decision

Measured on experiment builds of the line, then adopted with the code; the flash writes stay to try on the module.
