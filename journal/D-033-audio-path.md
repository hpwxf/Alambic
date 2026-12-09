# D-033 — Audio path: the DAC written by DMA at 47 619 Hz, a hardware chip select, the bus lent to the OLED in chunks

| | |
|---|---|
| **Identifier** | D-033 |
| **Date** | 2026-12-09 (last revision, [R13](#r13)) |
| **Author** | Pascal Havé |
| **Status** | adopted, revised |
| **Commits** | ADR and plan in one commit; implementation in the lots of step 7 (plan: `git show bbc914f:docs/plan/etape-7-chemin-audio.md`); [R7](#r7) to [R11](#r11) with D-040, D-044, D-038; [R12](#r12) recorded on consolidation; [R13](#r13) with its code (issue #81) |
| **Relations** | implements option B of D-023 (leads of 2026-11-17); revises D-008 (an interrupt beside the loop), D-010 (hardware chip select, a clock per peripheral, the bus owned by the interrupt) and D-009 (the screen sent in chunks); keeps D-005 (millivolts at the edges) and D-027 (conversion by the calibration); D-042 sets the coupling of computation and DMA; D-040 prepares the voice in the loop; D-044 the generators; D-046 a voice per instance; D-038 the `oc-realtime` crate at `opt-level = 3` |

## 1. Context

The request (2026-11-17): generate sounds on the module's outputs. The path then wrote the DAC8565's four channels
once per tick of the cooperative 1 kHz loop (D-008, D-023 option C+): four 24-bit words on LPSPI4 at 8 MHz, the
clock the OLED sharing the bus tolerates (D-010), the chip select in GPIO, about 16 µs blocking. At 48 kHz the
period is 20.8 µs: that path holds neither the rate nor the regularity, and an OLED page (about 145 µs) would break
it anyway.

Facts checked for the choice:

* pin 10 (`DAC_CS`) is `GPIO_B0_00`, **`LPSPI4_PCS0`**: the controller can frame each 24-bit DAC word itself; the
  OLED (CS pin 8, D/C pin 6) stays in GPIO;
* `imxrt-hal` 0.6 exposes LPSPI's FIFO (16 words), `set_clock_hz`, transmit DMA and the PIT;
* the DAC8565 takes **50 MHz only between 3.6 and 5.5 V, 25 MHz between 2.7 and 3.6 V** (SBAS411C, SYNC high at
  least 40 ns between words); on the O&C rev 2e schematic DVDD and AVDD are on `3V3_A`: a 25 MHz ceiling. LPSPI4
  runs from 132 MHz: the nearest allowed clock is **22 MHz** (about 4.7 µs for four channels);
* Phazerville asks 24 MHz of the SH1106 on the Teensy 4's LPSPI4;
* the output stage (rev 2e) is an inverting OPA2172, gain −4, a pole at about 72 kHz, DC-coupled: the audio band
  passes;
* Squares-and-Circles runs its DAC at 48 kHz per channel on the Teensy 4; Phazerville writes the four channels from a
  16 666 Hz interrupt that also sends the OLED page by page, without DMA.

Needs and findings that appeared since:

* GPT2's crystal input does not start: 48 kHz is out of reach, the rate is **47 619 Hz** ([R3](#r3));
* the interrupt waiting for the DAC cost 60 % of the processor and left about ±3 µs of jitter on the write instant
  ([R3](#r3)): the DAC moves to DMA ([R4](#r4), [R5](#r5));
* recomputing the voice in the interrupt cost up to 11 µs of 21 when a CV moves ([R7](#r7));
* the real-time path deserved a crate of its own, compiled for speed ([R10](#r10), [R11](#r11));
* the start-up read the flash with the DMA live, and the wait before a save had no bound ([R13](#r13)).

## 2. Options considered

**Rate:** 48 kHz; 32 kHz; 16.7 kHz (the reference firmware); **47 619 Hz**, 21 counts of the 1 MHz PERCLK
([R3](#r3)).

**Outputs:** the four at the audio rate; A and B at the audio rate, C and D at 1 kHz.

**Writing the DAC:**

* from a timer interrupt, words queued in LPSPI's FIFO, hardware chip select (PCS0);
* **DMA triggered by a timer** (DMAMUX gated by the PIT), the interrupt only filling the buffer ([R4](#r4));
* staying in the 1 kHz loop (no audio).

**Timer** ([R2](#r2), [R3](#r3)): the PIT on PERCLK (1 MHz, 48 kHz not a whole number of counts); GPT2 on the 24 MHz
crystal (500 counts, 48 kHz exactly).

**The interrupt that computes the sample** ([R4](#r4), [R5](#r5)): a second PIT channel, offset from the first; the
DMA's end-of-copy interrupt.

**Sharing the bus with the OLED:**

* the audio interrupt owns the bus: each period, the DAC then a chunk of OLED that ends before the next period (the
  reference firmware's way);
* the loop sends the OLED and the interrupt waits for the bus (one sample late by a page);
* the OLED by DMA, interleaved between two samples.

**Clock:** one for the bus; one per peripheral, changed between two transactions.

**Audio computation:** one engine called by both contexts; a control / signal split, the loop passing parameters to a
voice the interrupt runs.

**The flash at start-up** ([R13](#r13)): read before the audio path starts; read after it, the outputs at rest
meanwhile.

**A wait for periods that do not come** ([R13](#r13)): unbounded; bounded, the DMA stopped and the flash written all
the same; bounded, the flash operation given up.

## 3. Decision

**Rate and outputs:** the four outputs at **47 619 Hz** (`AUDIO_RATE_HZ`, PERCLK / 21) ([R3](#r3)). The loop at
1 kHz stays the control context (panel, CV, triggers, applets, drawing); the interrupts do the signal and the bus.

**One period** ([R4](#r4), [R5](#r5); the steps in `crates/oc-realtime/src/lib.rs`):

1. PIT channel 0 triggers DMA channel 0 through the DMAMUX (`ENBL | TRIG | A_ON`). The DMA copies one slot of a ring
   of 8 (in DTCM, D-038) into LPSPI4: for each channel, the 24-bit command on PCS0 then its word. The four channels
   are written every period. The write instant is fixed by the hardware.
2. The DMA's end-of-copy interrupt counts the bursts by their echo, takes what the loop left, computes the next
   sample and writes it two slots ahead (D-042).
3. It waits for the burst's last echo, then, if the rest of the period allows it (timed on the cycle counter), sets
   D/C, lowers the OLED's chip select and queues a chunk of the screen on PCS3.
4. LPSPI4's frame-complete interrupt releases the OLED's chip select before the next burst.

**The DAC and the bus:**

* `DAC_CS` is PCS0, framed by the controller; the OLED's transactions use PCS3, which no pin carries, so that the
  DAC never receives the screen's bytes;
* one clock, **22 MHz**, for the DAC and the OLED ([R1](#r1)); the `oled-spi-8mhz` feature keeps a per-peripheral
  clock, the OLED at 8 MHz;
* at least 6 cycles between two DAC words (`DBT`, 45 ns), above the 40 ns SYNC high of the data sheet ([R2](#r2));
* the end of a transfer is read from the echo received, one word received per word sent ([R3](#r3));
* a screen chunk is either commands or data, never both, and fits a period with a DAC burst
  (`OLED_CHUNK_BYTES`, a `const` assertion in `oc-board`).

**Control and signal apart:**

* an applet publishes **output parameters**, not samples ([R1](#r1), [R8](#r8), D-044);
* the loop prepares each changed slot's `Setup` outside any critical section and leaves it in the mailbox; the
  interrupt only copies it (`Voice::apply`) ([R7](#r7), D-040);
* a `Voice` per instance slot (D-046); the engine renders no voice, each backend plays its own: the firmware in the
  interrupt, Rack at each `process()` (`oc_engine_audio`), the simulator at its rate ([R12](#r12), D-040);
* samples are millivolts, converted to DAC codes by the calibration (D-027).

**The screen:** the loop draws, then hands the frame over (`MailboxDisplay`, the last one wins); the interrupt sends
it in chunks between DAC bursts. `set_contrast` goes the same way.

**Saving to flash:** every call to the boot ROM masks the interrupts, its `init` and reads included.

* At start-up, the settings and the last patch are read before `realtime::start` ([R13](#r13)).
* In the loop, before a flash operation, the loop puts the outputs at rest and stops the DMA (`rest_outputs`); after,
  `resume_outputs` restarts it.
* `rest_outputs` and `resume_outputs` wait for the interrupt's periods for at most a millisecond
  (`WAIT_BUDGET_MICROS`, `oc_drivers::wait`). If they do not come, `rest_outputs` stops the DMA all the same, fills
  the ring with 0 V so that the resume plays rest rather than the last slots again, and the log says that 0 V was not
  confirmed: the DAC may hold the last level sent. The flash operation goes ahead ([R13](#r13)).
* The `settings-stress` test firmware rests the outputs during each batch of its saves ([R13](#r13)).
* Before handing over to the bootloader, `realtime::stop`.

**Measuring:** the profile (D-029) counts `audio` (the interrupt's duration), `audio_period` and `frame`, shown by
`cargo probe stats`.

**Code:** the real-time path is the crate `oc-realtime` ([R11](#r11)), one module per side: `dac.rs`, `screen.rs`,
and `irq.rs`, the path's only `unsafe` (the DMA's programming, the ring, the handlers); the board's constants come
from `oc-board`.

**`TONE`** (the first deliverable): four waveforms on A–D, to hear clicks and check pitch and bus sharing, not to
play; no anti-aliasing. Its settings and inputs are in its guide, `crates/oc-core/src/apps/tone/README.md`
([R9](#r9)).

## 4. Why

* **The four outputs at the audio rate rather than A and B only.** Chosen by the user (2026-11-17).
* **47 619 Hz rather than 48 kHz** ([R3](#r3)). GPT2's crystal input does not start; PERCLK does not divide to
  48 kHz. The voices are built at the actual rate: pitches stay right to 1 ppm.
* **The DAC by DMA rather than from the interrupt** ([R4](#r4)). The write instant is fixed by the hardware: no
  jitter from the loop's critical sections or the interrupt's length. The interrupt no longer waits for the DAC:
  `audio` went from about 60 % of the processor to about 16 % on the module ([R5](#r5)). The trigger was the pitch
  heard around C7 in lot 7d.
* **The DMA's interrupt rather than a second PIT channel** ([R5](#r5)). Each PIT access waits for its 1 MHz domain;
  reading its counter every period cost most of the interrupt. The DMA's interrupt falls right after each burst by
  construction.
* **The interrupt owns the bus rather than the loop sending the OLED.** A sample is never delayed by a page.
* **One 22 MHz clock rather than one per peripheral** ([R1](#r1)). The OLED holds 22 MHz on the module; a page
  takes 49 µs instead of 145 µs. The 8 MHz feature stays the fallback for a module whose ribbon or screen does not.
* **PCS3 rather than the OLED's own chip select as PCS.** The controller asserts the current PCS on every
  transaction; on a pin-carried PCS, the DAC would receive the screen's bytes.
* **Every channel every period rather than only those that change** ([R4](#r4)). A fixed-size DMA cannot skip a
  channel.
* **The echo rather than `BUSY` or the transfer-complete flag** ([R3](#r3)). Those answered while the last DAC word
  was still going out; the OLED, selected too early, took DAC bits for commands.
* **The voice prepared in the loop rather than in the interrupt** ([R7](#r7)). The preparation leaves the critical
  path: the interrupt only copies.
* **Outputs at rest while the flash is written rather than frozen on a sample.** An erase takes tens of
  milliseconds with the interrupts masked.
* **The flash read before the audio path starts rather than after it, the outputs at rest** ([R13](#r13)). A read
  can erase: `sequential-storage` repairs a save cut by a power loss as it reads. Before `realtime::start` no DMA
  runs, and nothing depends on the interrupt confirming a rest. The cost: until the first DAC write, the outputs
  hold the DAC's power-on value, a few milliseconds longer than before, tens after a repair. That value is not
  measured: by the boot's own comment it is zero scale, about +6 V after the inverting stage, and the USB wait
  (about 1 s) already held it before (`TESTING.md` 9.5d).
* **A bounded wait, the DMA stopped all the same, rather than an unbounded one or a flash operation given up**
  ([R13](#r13)). Unbounded, a stopped interrupt hangs the loop, USB included, at the first save. With the DMA
  stopped, the flash is safe to write; only the 0 V at the DAC is unconfirmed, which the log says. Giving up would
  lose the user's save for that.
* **A crate of its own rather than a module of `oc-firmware`** ([R11](#r11)). The per-sample path compiles at
  `opt-level = 3` while the firmware stays at `s` (D-038).

## 5. What would change our mind

* A DAC that does not hold 22 MHz on another module's ribbon: a lower clock, at most 16 µs of bus per period with the
  OLED.
* An interrupt that does not fit its period with a real voice: computation in blocks (D-042).
* A visibly degraded screen: longer chunks, or partial frames (D-009).
* A need to read the CVs at the audio rate: the ADC by DMA (D-023, D-055).
* A DMAMUX that stops triggering (the boot log counts the bursts), or an OLED chip select released too late (the
  screen disturbed in `TONE`): back to the interrupt-driven DAC of lot 7c (`69e9099`).
* `outputs paused without the audio interrupt` in the log: the interrupt stopped; the boot check's DMA error says
  why. If it stopped with the DMA running, the resume is not clean ([R13](#r13), reserve): stale bursts left in
  LPSPI4's transmit FIFO go out first, and the ring's position stays off for the session; a module that shows it
  needs the FIFOs flushed and `dma_next` re-derived from the DMA's source address at the resume.

## Revisions

<a id="r0"></a>

### R0 — 2026-11-17: initial decision

48 kHz on the four outputs, a `TONE` test applet; a timer interrupt and the FIFO with a hardware chip select first,
the DMA only if measurements ask for it; the interrupt owns the bus and lends chunks to the OLED; one 22 MHz clock
first, a per-peripheral clock as the fallback; a control / signal split in `oc-core`, a voice in integers; a channel
written only when its code changes; outputs at 0 V before a flash save.

<a id="r1"></a>

### R1 — 2026-11-17: lot 7a measured, the voice's shape (lot 7b)

* On the module, one 22 MHz clock: a clean screen everywhere, −3 V and +5 V right on the four outputs; the
  `outputs` step 3.0 µs on average (about 16 µs before), an OLED page 49 µs (about 145 µs at 8 MHz). One clock kept
  by default, `oled-spi-8mhz` as the fallback.
* An applet renders **output parameters** (`oc_core::audio::Params`): a held level or a **tone** per channel.
* The **voice** (`oc_core::audio::Voice`): a rate set at construction, a 32-bit phase per channel kept across
  parameter changes, one sample in millivolts per call.
* The engine keeps its own voice at the tick's rate (later removed, [R12](#r12)); Rack runs a voice at its rate
  (`oc_engine_audio`).
* A sine from a quarter-period table computed at compile time, interpolated.
* `TONE`: sine, triangle, saw, square on A–D; note and level on the encoders, CV1 in V/oct.

<a id="r2"></a>

### R2 — 2026-11-17: lot 7c, the interrupt

* GPT2 on the 24 MHz crystal (500 counts, 48 kHz exactly) rather than the PIT on PERCLK.
* A period: wait for the previous OLED chunk, release its chip select, queue the changed channels, compute the next
  sample meanwhile, wait for the DAC, then a chunk of OLED on PCS3. One sample of latency.
* `DBT` raised to 6 cycles (45 ns). The loop publishes `Engine::params` and the output calibration in `MAILBOX`;
  the engine no longer pages the screen.
* Three profile steps: `audio`, `audio_period`, `frame`. Before a ROM call, outputs at rest for three periods.
* The `unsafe` in a module of its own (`audio.rs`).

<a id="r3"></a>

### R3 — 2026-11-18: lot 7c on the module

* **GPT2's crystal input does not start**; its other inputs are PERCLK (1 MHz). The firmware falls back to **21
  PERCLK counts: 47 619 Hz**, the voice built at that rate.
* GPT2's compare flag clears in the 1 MHz domain: the interrupt waits for it.
* **The end of a send is read from the echo**; the OLED's chip-select release is confirmed by a barrier and a
  read-back before the DAC words (two buses that do not order their writes).
* Measured with `TONE`: `audio` 12.5 µs on average (about 60 % of the processor), about ±3 µs of jitter on the DAC
  write instant. These are the arguments for lot 7e.

<a id="r4"></a>

### R4 — 2026-11-18: lot 7e, the DAC by DMA

* After lot 7d (right from C1 to C6, disturbed around C7), the user chose DMA.
* PIT channel 0 (21 counts) triggers DMA channel 0 through the DMAMUX; the DMA writes 8 words (command and word per
  channel) from a ring of 8 slots in DTCM. Every channel written every period.
* A second PIT channel, offset, to compute the sample two slots ahead and send a chunk of screen; LPSPI4's
  frame-complete interrupt releases the OLED's chip select. GPT2 goes.

<a id="r5"></a>

### R5 — 2026-11-18: lot 7e on the module

* The RT1060's DMAMUX has no "always on" slot: the channel is configured `ENBL | TRIG | A_ON`, written directly.
* Each PIT access waits for its 1 MHz domain: **the interrupt is the DMA's end-of-copy interrupt**, no longer a PIT
  channel. The room for a screen chunk is computed on the cycle counter (12 600 cycles a period); the PIT is never
  read after start-up.
* The cycle counter starts at the head of `main`.
* Measured with `TONE`: `audio` 3.4 µs on average (about 16 % of the processor).

<a id="r6"></a>

### R6 — 2026-11-18: step closed

* Tuner on the DMA'd DAC: right and stable up to B7; C8 at the tuner's detection limit. The display wobbles by ±1 cent
  more often than before the DMA, cause not established.
* Rack's plugin builds with `oc_engine_audio`, not yet listened to.
* A 50 ms power-up self-test and a second log report at tick 3 000.

<a id="r7"></a>

### R7 — 2026-11-19: the voice prepared in the loop (D-040)

The interrupt recomputed the voice on each parameter change: up to 11 µs of 21 when a CV moves, measured with the
Supersaw (D-039). The loop now prepares a `Setup` outside the critical section; the interrupt applies it by
`Voice::apply`, a copy.

<a id="r8"></a>

### R8 — 2026-11-21: generators (D-044)

`oc_core::audio` names no applet any more: `Params`, `Setup` and `Voice` are generic over a `Generator`, the list of
an image's generators being `apps/sound.rs`. The interrupt is unchanged; `voice` 1.68 → 1.56 µs on the module.

<a id="r9"></a>

### R9 — 2026-11-21: `TONE` with settings and assignable inputs

After noise heard even on the sine (an unplugged input reads a few millivolts), `TONE` takes `RATCHET`'s and
`SUPERSAW`'s navigation and the input submenu of D-036, with **no input at start**. The audio path is unchanged.

<a id="r10"></a>

### R10 — 2026-11-25: the real-time path, one module per side

`oc-firmware`'s `audio.rs` held, under the DAC's name, all that the two interrupts own; it becomes `realtime/`:
`mod.rs` (the shared state, the mailbox), `dac.rs`, `screen.rs`, and `irq.rs` (formerly `audio_irq.rs`, the only
`unsafe`). Behaviour unchanged.

<a id="r11"></a>

### R11 — 2026-11-26: the real-time path in `oc-realtime`

`realtime/` leaves `oc-firmware` for the crate `oc-realtime`, compiled at `opt-level = 3` while the firmware is at
`s` (D-038, revision of the same day); the board's constants come from `oc-board`. Behaviour unchanged.

<a id="r12"></a>

### R12 — 2026-12-06: the text in force brought up to date (recorded on consolidation)

* The title and the index still said 48 kHz; the rate is 47 619 Hz since [R3](#r3).
* Since D-040's revision of 2026-11-22, the engine renders no voice: each backend plays its own, and the firmware
  reports what the interrupt played (`played`). [R1](#r1)'s engine voice is gone.
* Since D-046, a `Voice` and a `Setup` per instance slot; the loop hands on the patch and the changed setups.
* The pitch helpers [R9](#r9) put in `apps/tone.rs` live in `apps::common::note` since D-052.

<a id="r13"></a>

### R13 — 2026-12-09: the flash read before the audio path, a bounded rest (issue #81)

Three paths ran the boot ROM's flash driver, which masks the interrupts, with the DAC's DMA live or behind a wait
with no bound. Found by the review of 2026-12-09; not seen on the module.

* **Start-up.** `RomFlash::new` (the ROM's `init`) and the settings and patch loads ran after `realtime::start`.
  `sequential-storage` 8.0.2's `fetch_item` repairs a corrupted item before reading it again (`run_with_auto_repair!`
  → `try_repair` → `try_general_repair`, which erases a page whose state reads corrupted; an interrupted migration
  is redone, erase and writes): after a save cut by a power loss, the next start-up erased with the DMA live.
  `imxrt-hal` 0.6 leaves LPSPI4's `CFGR1.NOSTALL` at 0: once the receive FIFO is full (four bursts, about 84 µs),
  the transfers stall, the ring runs ahead of the bursts counted, and the slot the interrupt writes is off for the
  session. The engine, the settings and the last patch now come before `realtime::start`; the boot log gives the
  time both loads took and the sectors they erased (`settings and patch loaded in … us, n sector erases`).
* **The rest's wait.** `rest_outputs` waited for five periods with no bound: an interrupt stopped by a DMA error,
  which the boot survives, would hang the loop at the first save. The wait is bounded by a millisecond on the cycle
  counter, as `resume_outputs`' was, through `oc_drivers::wait::Wait`, tested on the host. On timeout the DMA is
  stopped all the same and the ring filled with 0 V: an interrupt that died with the DMA running would otherwise
  leave the last eight slots to replay as a loop at the resume. Before filling, the loop waits a few microseconds
  for the channel's minor loop to end (`ACTIVE`); each word is written whole, so a slot read as it changes is still a
  valid burst. The log says the outputs may hold the last level sent.
  Reserve: an interrupt that died with the DMA running leaves LPSPI4 stalled (`NOSTALL = 0`), up to two stale bursts
  in its transmit FIFO, which go out at the resume before the 0 V slots, and `dma_next` off from the DMA's source
  address for the session (`completed` lost the stalled bursts: 1 to 8 periods of latency). Flushing the FIFOs
  mid-frame and re-deriving the position from `SADDR` touch the DMA's `unsafe` and cannot be tried here: left for
  a module that shows the case, which the log names (`docs/plan/roadmap.md`).
* **`settings-stress`.** Its 300 saves ran after `realtime::start` without a rest: an erase during a screen chunk
  left the OLED selected while DAC bursts passed. Each batch of ten saves now runs at rest; the path runs between
  two batches until the progress frame is out (at most 50 ms).
