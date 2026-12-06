# D-011 — No UART; diagnostics over polled USB CDC and the boot LED

| | |
|---|---|
| **Identifier** | D-011 |
| **Date** | 2026-12-06 (last revision, [R3](#r3)) |
| **Author** | Pascal Havé |
| **Status** | adopted (retrospective), revised |
| **Commits** | `ec140ed` (no UART), `d173510` (consequence for Renode); revisions: `3f50a42` ([R1](#r1)), `4766d31` ([R2](#r2)), `fcd683d`, `9b8e75e`, `f8a30ba` ([R3](#r3)) |
| **Relations** | follows from the pinout of D-007; keeps the single context of D-008 for USB; Renode's smoke test in D-012; revised by D-029 (two USB ports, the probe); a panic's SOS in D-018 |

## 1. Context

The foundation plan foresaw a version banner on an LPUART, checked by a Renode smoke test (D-012). When the
firmware was written, the pinout (D-007) showed that **every** LPUART exposed on pins 0 to 23 collides with the
panel:

* LPUART2 (pins 14 and 15): the right encoder's button and its `B` line;
* LPUART6 (pins 0 and 1): `TR1` and `TR2`;
* LPUART4 (pins 7 and 8): the OLED's reset and chip select.

Driving one of these pins as an output is exactly the electrical risk the pin table forbids.

Needs that appeared later:

* A dark panel on the module said nothing about where the boot stopped ([R1](#r1)).
* The documentation still said the firmware had never run on the module ([R2](#r2)).
* Measuring the loop and the screen called for a two-way channel; the boot lines never reached a terminal opened
  late; periodic lines repeated what the probe shows ([R3](#r3)).

## 2. Options considered

**The host channel:**

* **A** — keep a UART, giving up a panel function.
* **B** — no host channel, the OLED alone.
* **C** — **USB CDC** on the Teensy's native USB port, polled from the loop, plus LED flashes on pin 13 at the boot
  stages, *before* the SPI controller takes that pad (SCK) ([R1](#r1)).
* **D** — semihosting or a debug probe.

**The USB device** ([R3](#r3)):

* one serial port through `imxrt-log`;
* one composite device with two serial ports, the text log and the binary probe (D-029).

**What the log carries** ([R3](#r3)):

* the boot stages, then a heartbeat line once a second (`tick=… last_us=…`);
* the boot and events only, live data through the probe.

**When the log sends** ([R3](#r3)):

* as soon as the host has configured the device;
* only once a program has opened the port.

## 3. Decision

**C.**

* The firmware drives no LPUART.
* USB is polled from the loop, its interrupts off.
* One composite device carries two serial ports: the text log first, the probe protocol second (D-029,
  [R3](#r3)). The log's backend is the firmware's own (`crates/oc-firmware/src/usb_log.rs`), in the line format
  `imxrt-log` used (`[LEVEL target]: message`).
* The log sends only once a program has opened the port (DTR). The boot lines wait at the head of a 4 KiB queue;
  once it is full, newer lines are dropped ([R3](#r3)).
* The log carries the boot stages and events only: settings and patches loaded or saved, errors, the restart into
  the bootloader. Live data goes through the probe (`cargo probe`, D-029, [R3](#r3)).
* The boot LED flashes 1, 2, then 3 times at the boot stages, before the SPI controller takes its pad.
* An OLED that fails to initialise is logged and **does not stop** the module.

## 4. Why

* **No UART rather than A.** Every LPUART on pins 0 to 23 drives a panel pin: an electrical risk.
* **C rather than B.** With the OLED alone, a dark panel (a real case, D-009) says nothing.
* **C rather than D.** The Teensy 4.0 exposes no SWD usable without modifying it.
* **Polled rather than interrupt-driven USB.** USB stays in the loop's single context (D-008).
* **The module keeps running without a screen.** The CV path matters more than the display.
* **Two ports rather than one** ([R3](#r3)). The probe's binary protocol stays apart from a log any serial monitor
  reads (D-029).
* **Sending once the port is open rather than once the device is configured** ([R3](#r3)). The first lines never
  appeared, even with a terminal opened as soon as the port showed; what the host did with those bytes was not
  established.
* **Boot and events rather than periodic lines** ([R3](#r3)). The heartbeat and the profile lines repeated what
  `cargo probe info` and `stats` show.

## 5. What would change our mind

* A log that must outlive a blocked loop or a panic. A panic's message goes out on no port today: nothing polls USB
  after it (D-029, revision of 2026-11-17). Keeping it across a restart is prepared in
  `docs/plan/panique-persistante.md`, to be decided in D-018; a USB interrupt is the other way.
* A debug module with SWD added to the board: `defmt` over RTT would replace the text log.

## Revisions

<a id="r0"></a>

### R0 — 2026-08-01: initial decision (retrospective, recorded on 2026-11-16)

* **B**: "There is deliberately no UART: every LPUART on pins 0-23 collides with the panel" (`ec140ed`).
* The Renode item, which relied on a UART banner, was left open with its alternatives written down (`d173510`,
  D-012).

<a id="r1"></a>

### R1 — 2026-08-02: USB CDC and the boot LED (`3f50a42`)

* Bringing up the OLED on the module: "Add USB CDC boot log and pre-SPI LED stage flashes so the next blank panel
  is diagnosable without a probe".
* The log, through `imxrt-log` and polled (`Interrupts::Disabled`), announced each stage (`adc ok`, `triggers ok`,
  `spi ok`, `oled init ok (SH1106)`…), then a heartbeat once a second (`tick=… last_us=…`).
* The LED flashed 1, 2, then 3 times before the SPI controller took its pad.
* An OLED that fails to initialise was logged and did not stop the module.
* The documents did not all follow: see [R2](#r2).

<a id="r2"></a>

### R2 — 2026-11-16: what was verified on the module, written down (lot 3a, `4766d31`)

* The review of 2026-11-16 found `README.md`, `AGENTS.md` and the "Unverified" section of `board.rs` saying the
  firmware had never run on real hardware. Yet `3f50a42` and `a8f3560` fix defects seen on the module, and
  `docs/audio/` reports trials on its Teensy.
* `README.md`, `AGENTS.md`, `TESTING.md` and `board.rs` now say what was verified on the module (OLED, USB log,
  LED, encoders, buttons) and what was not (CV inputs, outputs and calibration, triggers, Level 9 as a whole).

<a id="r3"></a>

### R3 — 2026-12-06: the USB side as D-029 changed it (recorded on consolidation)

D-029 named D-011 among the entries it revises, but this entry was not revised then.

* **Two serial ports, no `imxrt-log`** (2026-11-16, `fcd683d`): one composite device carries the text log and the
  probe's binary protocol. The log keeps `imxrt-log`'s line format.
* **The log waits for an open port** (D-029, revision of 2026-11-17, `9b8e75e`): the first port sends only once DTR
  is raised; the boot lines wait at the head of a 4 KiB queue.
* **No periodic lines** (D-029, revision of 2026-11-17, `f8a30ba`): the heartbeat `tick=… last_us=… settings=…`,
  the profile lines and the per-input extents leave the log; `cargo probe` shows them. The log keeps the boot and
  events.
