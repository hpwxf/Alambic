# D-010 — Shared SPI bus: the DAC and the OLED told apart by their chip selects, the bus owned by the real-time path

| | |
|---|---|
| **Identifier** | D-010 |
| **Date** | 2026-12-06 (last revision, [R4](#r4)) |
| **Author** | Pascal Havé |
| **Status** | adopted (retrospective), revised |
| **Commits** | `ec140ed` (`shared_bus.rs`, `SPI_CLOCK_HZ`), `3f50a42` (512-byte chunks, wait before releasing the chip select); revisions: `f4299a6` ([R1](#r1)), `b293d6a` ([R2](#r2)), `21cdbb6` ([R3](#r3)), `27211a5`, `70e498d` ([R4](#r4)) |
| **Relations** | relies on D-008 (single context, at first); the screen of D-009; revised with D-023 (option C+) and D-033 (the audio path); the blocking bus fixed while D-038 tried the size profiles |

## 1. Context

On the board, the DAC8565 and the OLED share MOSI (pin 11) and SCK (pin 13). Each has its own chip select: pin 10
for the DAC, pin 8 for the OLED. The DAC takes 24-bit words. The OLED takes bursts of commands and data, with a D/C
line toggled inside a selected window. `embedded-hal` 1.0 offers `SpiDevice`, where a device owns its chip select,
and `SpiBus`, the bare bus.

`docs/audio/` § 13 reports that the Squares-and-Circles firmware, on the same module and the same shared bus,
produces audio with no tick from the screen. Sharing the bus is therefore solvable in software; how that firmware
does it is not known (closed source).

Needs that appeared later:

* The screen held the bus for a whole frame (about 1.16 ms) in one tick ([R1](#r1)).
* The audio path (D-033) writes the DAC at the audio rate from an interrupt, while the screen still needs its
  frames: the firmware is no longer single-context ([R2](#r2), [R3](#r3)).
* The DAC is written by DMA at fixed instants ([R4](#r4)).

## 2. Options considered

**Chip selects:**

* **A** — two `SpiDevice` through `embedded-hal-bus`, each on a hardware PCS of LPSPI4. The hardware PCS frames
  transfers its own way, which complicates the DAC's 24-bit words and the OLED's D/C line.
* **B** — a home-made `SharedBus`: a `RefCell` around the bus, borrowed by each driver for one transfer, each chip
  select driven as a GPIO by its driver.
* **B'** — B, but the DAC's chip select on LPSPI4's PCS0, driven by the controller, and the OLED's transactions on
  PCS3, which no pad carries, its chip select still a GPIO ([R2](#r2)).
* **C** — separate buses (I²C for the OLED, as `docs/audio/` § 13 suggests for the O.R.N.8): out of reach on an
  existing board.

**Who drives the bus at run time:**

* both drivers from the cooperative loop, through `SharedBus`;
* a two-context arbitration: a critical section, or a `spi_busy` flag;
* the screen's frame cut into pieces and yielded between two samples: one page per tick ([R1](#r1)), then chunks
  sent by the audio interrupt, which also writes the DAC ([R3](#r3));
* the DAC written by DMA at the timer's instants, the screen's chunks sent by the interrupt that follows each DAC
  burst ([R4](#r4)).

**Clock:**

* one clock for both devices, set by the slower part: 8 MHz;
* one clock per device, the bus switching between them: the DAC at 22 MHz, the OLED at 22 MHz or 8 MHz
  ([R2](#r2)).

**When a blocking driver may release its chip select:**

* after the HAL's `flush` (`imxrt-hal`'s `Lpspi::flush`);
* after the frame-complete flag of its own transaction ([R4](#r4)).

## 3. Decision

**B'.** The DAC8565 and the OLED share LPSPI4 and are told apart by their chip selects:

* the DAC's chip select (pin 10) is LPSPI4's PCS0: the controller frames each 24-bit word ([R2](#r2));
* the OLED's chip select (pin 8) is a GPIO; its transactions run on PCS3, so they never assert the DAC's
  ([R2](#r2)).

**Clocks** ([R2](#r2), [R3](#r3)):

* the DAC at 22 MHz, with at least 45 ns between two of its words (`DBT`);
* the OLED at 22 MHz by default, at 8 MHz with the `oled-spi-8mhz` feature;
* each device's timing computed once and applied with its transactions (`oc_board::bus_clocks`).

**At power-up**, the OLED is initialised over a blocking `SharedBus` handle (`oc_drivers::shared_bus`):

* the handle borrows the `RefCell` for one transfer, and runs a selection before each operation (PCS3, the OLED's
  clock);
* a blocking write goes in chunks of at most 512 bytes;
* the driver releases its chip select only after the last bit, read from the frame-complete flag (`FramedSpi` in
  `oc-firmware`, [R4](#r4)).

**From then on, the real-time path owns the bus** (`oc-realtime`, D-033, [R3](#r3), [R4](#r4)):

* the DMA writes the four channels' words on PCS0 at each period;
* the interrupt that follows each DAC burst sends one chunk of the screen on PCS3, if it fits before the next
  burst (20 bytes at 22 MHz, `oc_board::OLED_CHUNK_BYTES`);
* LPSPI4's frame-complete interrupt releases the OLED's chip select.

The timings and the chunk budget are in `crates/oc-board/src/lib.rs`, the period in `crates/oc-realtime/src/`.

## 4. Why

* **`SharedBus` rather than `SpiDevice`.** `SpiDevice` bundles chip-select management, which these drivers must do
  themselves: the OLED toggles D/C inside a selected window, and the DAC frames its own words.
* **PCS0 for the DAC rather than a GPIO** ([R2](#r2)). The controller frames each 24-bit word: a 3-byte write is one
  24-bit frame. This was the prerequisite of the audio path (D-033).
* **PCS3 for the OLED rather than leaving the controller's PCS as it is** ([R2](#r2)). Otherwise the controller
  asserts PCS0 during the OLED's transactions, and the DAC takes the screen's bytes.
* **22 MHz rather than 8 MHz or 50 MHz for the DAC** ([R2](#r2)). The DAC8565 allows 25 MHz when powered from 2.7
  to 3.6 V (SBAS411C), as on the O&C schematic (`3V3_A`), not 50 MHz. 22 MHz is the nearest allowed rate from
  LPSPI4's 132 MHz.
* **22 MHz rather than 8 MHz for the OLED, 8 MHz kept as a feature** ([R2](#r2)). Phazerville drives the SH1106 at
  24 MHz on this bus. The choice was left to a measurement (`TESTING.md` 9.3d).
* **At least 45 ns between DAC words** ([R3](#r3)). At 22 MHz `imxrt-hal` leaves PCS high for 30 ns, under the
  DAC8565's 40 ns (SYNC high).
* **The bus owned by the real-time path rather than a `RefCell` shared at run time** ([R3](#r3)). With two contexts,
  the `RefCell` could panic on a double borrow, or hold the DAC back for a whole frame.
* **Chunks between DAC bursts rather than a critical section or a busy flag** ([R1](#r1), [R3](#r3)). The DAC never
  waits for more than a chunk.
* **The DAC by DMA rather than from the interrupt** ([R4](#r4)). The jitter and the cost of waiting for the DAC in the
  interrupt (D-033, lot 7c) were the arguments; the DMA fixes the write instant in hardware.
* **The frame-complete flag rather than the HAL's `flush`** ([R4](#r4)). `flush` can return while the last word is
  still shifting out. The OLED's `DISPLAY_ON`, a single byte sent last at initialisation, was lost at
  `opt-level = "z"`: the screen stayed dark.
* **512-byte chunks for blocking writes.** LPSPI rejects a frame above 4,096 bits.

## 5. What would change our mind

* A measurement on a module (`TESTING.md` 9.3d) where the OLED misbehaves at 22 MHz: 8 MHz becomes the default.
* The screen disturbed again while the DAC is written at each period, the OLED's chip select released too late:
  back to the interrupt of lot 7c (`69e9099`), as D-033 records.

## Revisions

<a id="r0"></a>

### R0 — 2026-08-01: initial decision (retrospective, recorded on 2026-11-16)

* Option B: `SharedBus` over a `RefCell`, both chip selects as GPIOs, the DAC's 24-bit framing in software.
* One clock for the bus, 8 MHz: "the slower part sets the rate" (OLED about 10 MHz at most, DAC 50 MHz as then
  believed).
* The `RefCell` was sound because the firmware had one context (D-008): no transaction could interrupt another.
* Completed on 2026-08-02 (`3f50a42`), on bringing up the module: blocking writes in chunks of 512 bytes, and each
  driver waiting for its transfer to end (`flush`) before releasing its chip select.
* What would have changed our mind: an interrupt writing the DAC while the loop pushes the screen (D-023), which
  could make the `RefCell` panic or delay the DAC by a whole frame; an OLED taking more than 8 MHz, or the DAC on
  DMA, which would let each device have its own clock.

<a id="r1"></a>

### R1 — 2026-11-17: one OLED page per tick on the bus (lot 3c2)

* The sharing stays as it was; the OLED's transactions in the loop shrink from a frame (about 1.16 ms) to a page
  (about 145 µs measured, indicative), with D-009 and D-023 (option C+).
* A DAC write no longer waits for a whole frame, except during the boot splash, when the outputs are at rest.

<a id="r2"></a>

### R2 — 2026-11-17: the DAC's chip select in hardware, a selection per handle, 22 MHz (lot 7a)

* Prerequisite of the audio path (D-033).
* `DAC_CS` (pin 10) moves to LPSPI4's PCS0; `Dac8565` takes `ControllerChipSelect`, a chip select with no effect.
  The OLED's chip select stays a GPIO: no PCS of LPSPI4 reaches pin 8.
* Each `SharedBus` handle selects its device before each operation (`SharedBus::with_select`): PCS0 and the DAC's
  clock, or PCS3 and the OLED's.
* The DAC runs at 22 MHz, the OLED at 22 MHz by default and at 8 MHz with `oled-spi-8mhz`.
* The DAC sends only the channels whose code changed.
* The `RefCell` stays sound: the firmware still has one context.

<a id="r3"></a>

### R3 — 2026-11-17: the bus owned by the interrupt (D-033, lot 7c)

* After the OLED's blocking initialisation, the bus goes to the audio interrupt, the only one to use it: no
  `RefCell` is shared at run time.
* The interrupt serialises both devices at each period: the DAC first, then a chunk of the screen, waiting for the
  end of each transfer before touching the OLED's chip select.
* PCS3 and the per-device clock of [R2](#r2) stay; the gap between two DAC words is raised to at least 45 ns.
* The two-context arbitration foreseen in R0 is settled this way.

<a id="r4"></a>

### R4 — 2026-12-06: the DAC by DMA, the blocking bus waits for the last bit (recorded on consolidation)

The text described the interrupt of [R3](#r3); the code had moved on twice without a revision here.

* **The DAC by DMA** (D-033, revision of 2026-11-18, lot 7e, `27211a5`): the DMA writes the four channels at each
  period, changed or not, so the DAC no longer sends only the changed channels ([R2](#r2)). The interrupt that
  follows each DAC burst sends one chunk of the screen, of 20 bytes at 22 MHz. LPSPI4's frame-complete interrupt
  releases the OLED's chip select. Since D-033's revision of 2026-11-26, this path is the crate `oc-realtime`, and
  the board's constants come from `oc-board`.
* **The blocking bus waits for the last bit** (2026-11-22, `70e498d`, found while D-038 tried the size profiles):
  at `opt-level = "z"`, `Lpspi::flush` returned before the last bit, and the OLED's `DISPLAY_ON` was lost. The
  blocking bus is now `FramedSpi`, whose `flush` also waits for the transaction's frame-complete flag.
* `SharedBus` now serves only the OLED's initialisation; the firmware uses the `Dac8565` driver for its word format
  only (`channel_word`).
