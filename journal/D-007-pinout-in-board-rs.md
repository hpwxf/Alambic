# D-007 — The pinout in one place, the `oc-board` crate, derived from the reference firmware

| | |
|---|---|
| **Identifier** | D-007 |
| **Date** | 2026-12-15 (last revision, [R-new-pads](#r-new-pads)) |
| **Author** | Pascal Havé |
| **Status** | adopted (retrospective), revised |
| **Commits** | `ec140ed` (table and constants), `a8f3560` (pad configuration: 22 kΩ pull-up and hysteresis); revisions: see [R1](#r1) to [R3](#r3), [R-new-pads](#r-new-pads) |
| **Relations** | the crate split of D-003; `oc-board` made a crate by D-038; the DAC's chip select given to LPSPI4 by D-033; the calibration constants moved out by D-027 (D-006) |

## 1. Context

A wrong firmware cannot brick a Teensy 4.0: the HalfKay bootloader lives on a separate chip and the PROGRAM button
always restores it. The one real hardware risk is **electrical**: configuring as an output a pin the board drives as
an input (an analog CV input, for instance). The exact pinout of the TLM Audio build is not published; it has to be
derived.

Since then, the real-time path became a crate of its own, which reads the board's facts as the firmware does
([R2](#r2)). The test looked for pin tokens only: a GPIO line by its offset in a port (`without_pin(port, 3)`), or
the IOMUXC and GPIO registers, drive a pad without naming a pin (issue #95, [R-new-pads](#r-new-pads)).

## 2. Options considered

**Where pins are named:**

* **A** — where each is needed, in every firmware module. Usual, but a safety review must then read the whole
  firmware.
* **B** — a **single table**, documented and reviewed, in one file; everywhere else, code reasons in `oc-core` types
  (`CvChannel`, `TriggerChannel`, `Button`). The pinout is derived from `OC_gpio.cpp` / `OC_gpio.h` of the
  reference firmware ("old hardware" branch, default orientation), the Teensy 4.0 being pin-compatible with the 3.2
  on pins 0–23.

**How the rule is kept** ([R1](#r1)):

* by review: the table documents, `main.rs` reserves the pins;
* restated: "only `board.rs` and `main.rs`'s wiring sequence name pins, and they must agree";
* by construction: the table's file consumes the BSP's pin set and hands out typed groups, and a test fails if any
  other file names a pin.

## 3. Decision

**B**, enforced by construction ([R1](#r1)):

* `crates/oc-board/src/lib.rs` is the only file allowed to name a Teensy pin ([R2](#r2)). It holds the table, with
  each pin's direction and provenance.
* `board::split(Pins) -> BoardPins` consumes the BSP's pin set and returns **groups named by signal** (`cv`,
  `triggers`, `spi`, `dac`, `oled`, `panel`, `led_sck`) with private fields. Only each group's `claim` method turns
  it into peripherals, in the direction and pad configuration the table states. Unused pins stay in `Pins` and are
  dropped.
* The panel's digital inputs get a 22 kΩ pull-up and hysteresis (`DIGITAL_INPUT_CONFIG`, applied only by the table's file).
* ADC channels are resolved from the pad types (`imxrt-iomuxc`) and copied into `CV_ADC_CHANNELS` only for a
  consistency assertion. The order `CV1..CV4` (pins 19, 18, 20, 17) is not the pins' order, and the table says so.
* `xtask/tests/pin_rule.rs` fails if a source of `oc-firmware`, `oc-board` or `oc-realtime` other than the table's
  file reaches a pad in its code (comments and literals aside, D-017): a BSP pin token (`P13`, `p13`); a pad by its
  chip name (`GPIO_B0_03`, `gpio_b0`, `into_pads`); the IOMUXC or GPIO registers, by instance, module, register
  (`GDIR`, `SW_MUX_CTL_PAD_*`) or address; `without_pin` with an offset other than a port offset the table's file
  declares (`board::LED_GPIO2_OFFSET`), or with a port other than `gpio<N>`, `N` the offset's port; a `board` or an
  `oc_board` that may not be `oc-board`, declared, renamed to or imported from another crate; the `include` macro
  under any name, a `path` attribute, in `cfg_attr` too. A raw identifier is read by its name
  ([R-new-pads](#r-new-pads)). What it cannot see is the review's: an address not written as one literal (it needs
  `unsafe`, D-003), the `ral` modules under an alias, a `board` brought by a glob, by `board::{self}` or as a
  generic parameter, a port rebound under another's name, a pad driven inside another crate's function or macro. It
  runs on the host, in `cargo test` and in CI.
* `oc-board` also holds the board's other facts: clocks, the shared bus's timings, the real-time path's budgets
  ([R3](#r3)).

## 4. Why

* **B rather than A.** The safety review reads one file. The foundation plan made it the mitigation of its first
  risk (the TLM build's exact pinout unknown): risks "handled by a single, centralised pinout table, reviewed before
  the first flash, and not by the upload tool".
* **By construction rather than by review or a restated rule** ([R1](#r1)). The review of 2026-11-16 found the rule
  false in the code: `main.rs` reserved the 27 pins, and pin 12 was missing from the table. Only moving the
  reservation into the table's file makes the rule checkable.
* **A crate rather than a file of `oc-firmware`** ([R2](#r2)). The firmware and its real-time path, compiled at
  different optimisation levels, both read it (D-038).
* **The pad configuration in the table's file.** Without it, `Port::input` left the lines floating, and neither the
  encoders nor the buttons answered on the module (`a8f3560`).

## 5. What would change our mind

* A second board (Teensy 4.1): the table would become a trait or one module per board.
* A pinout error found on a module: a cross-check between the comment table and `split`, which the test does not
  cover today.
* A pad driven outside the table by a route the test does not see: a check on the image (the symbols that write the
  IOMUXC and GPIO blocks) rather than on the sources ([R-new-pads](#r-new-pads)).

## Revisions

<a id="r0"></a>

### R0 — 2026-08-01: initial decision (recorded on 2026-11-16)

* Option B: a single table in `crates/oc-firmware/src/board.rs`, made a hard rule in `AGENTS.md`: "`board.rs` is
  the **only** file allowed to name a Teensy pin".
* `main.rs` reserved the pins, by review against the table.
* On 2026-08-02, `a8f3560` added the pad configuration of the digital inputs.
* What else was weighed at the time was not recorded.

<a id="r1"></a>

### R1 — 2026-11-16, lot 3a: the rule made true and checked

* The pin reservation moves from `main.rs` to `board.rs`: `split` and the signal groups with their `claim` methods.
  `with_pullup` and `DIGITAL_INPUT_CONFIG` become private; `boot_led` receives `board::LedSckPin` rather than naming
  `P13`.
* Pin 12 (`SPI MISO`, input, claimed by LPSPI4 only because its pin set needs one) enters the table.
* `xtask/tests/pin_rule.rs` checks the rule. It does not check that the comment table matches `split`: the two are a
  few lines apart in the same file, which is enough for review.
* Behaviour unchanged, except the order of the GPIO2 reservations: the DAC's chip select and reset were taken
  together, before the OLED's.
* This settles the first two open points of the review of 2026-11-16: the rule not kept by the code, and pin 12
  missing from the table.

<a id="r2"></a>

### R2 — 2026-11-26: `board.rs` in a crate of its own, `oc-board`

* The file that names pins becomes `crates/oc-board/src/lib.rs`, as it was, so that the firmware and its real-time
  path, now a crate of its own (`oc-realtime`, D-038), both read it.
* The rule holds: `xtask/tests/pin_rule.rs` scans `oc-firmware`, `oc-board` and `oc-realtime`.

<a id="r3"></a>

### R3 — 2026-12-06: rows checked on the module, the board's other facts (recorded on consolidation)

Changes made elsewhere and not recorded here at the time:

* **The CV, trigger and DAC rows checked** (2026-11-17, `59faa2c`): with the probe at `TESTING.md` level 9
  (step 3), the CV input rows (17 to 20, channel order included), the trigger rows (0 to 3) and the DAC rows (9 and
  10, outputs checked with a multimeter). This settles the last open point of the review of 2026-11-16, which said
  only the OLED, encoders and buttons were checked. Still derived from source: the OLED controller on other builds
  and the DAC8565's simultaneous update mode.
* **The DAC's chip select in hardware** (D-033): pin 10 is muxed to LPSPI4's PCS0 by `DacPins::claim`, which keeps
  only the reset as a GPIO.
* **The board's other facts** (D-033, D-038): clocks, the shared bus's timings and the real-time path's budgets
  live in `oc-board` beside the pinout.

<a id="r-new-pads"></a>

### R-new-pads — 2026-12-15: pads reached without a pin name (issue #95)

* The test looked for `P13` and `p13` only, a line at a time cut at `//`. `gpio::Output::without_pin(port, 3)`, or
  a write to `GDIR` or to an IOMUXC register, drove a pad without either.
* It now reads code through the lexer of D-017 ([R-new-lexer](D-017-ci-and-lint-policy.md#r-new-lexer)) and also
  refuses the pads' chip names, the IOMUXC and GPIO register blocks (instances, `ral` modules, the registers that set
  a pad's function or direction, addresses in those blocks) and `without_pin` unless its offset is `board::NAME`,
  `NAME` a `const <SIGNAL>_GPIO<N>_OFFSET` of the table's file, and its port `gpio<N>` (`gpio2`): the LED's offset
  in `gpio1` is pin 0, a panel line. `boot_led.rs`, whose call is
  `without_pin(gpio2, board::LED_GPIO2_OFFSET)`, passes.
* So that `board::` means `oc-board`, a `board` declared (`mod`, `struct`, `enum`, `union`, `trait`, `type`),
  renamed to (`as`) or imported by a `use` from another crate is refused unless it binds `oc-board` (`oc_board as
  board`, `oc_board::{self as board}`); an import from the same crate (`use crate::{board, …}`, `use super::board`)
  leads to a binding checked where it is made. Any other `oc_board` is refused the same way. A field, a parameter or
  a pattern named `board` passes. The `include` macro, called or imported under any name, and `path = …` in an
  attribute, in `cfg_attr` too, which would bring code from a file the test does not read, are refused in the three
  crates. A raw identifier is read by its name (`r#p13` is `p13`).
* Each new form is a case of the test's own, seen failing against the former check first; the reviews found the
  local `mod board`, the board's other constants, `ral::{gpio}`, `include!`, the port of a board offset, raw
  identifiers, `include` renamed, `path` in `cfg_attr`, a local `oc_board`, a type named `board`, and false positives
  on fields, patterns and same-crate imports named `board`, closed in the same lot.
