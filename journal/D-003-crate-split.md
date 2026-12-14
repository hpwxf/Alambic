# D-003 — Crate split; the target-only crates outside `default-members`

| | |
|---|---|
| **Identifier** | D-003 |
| **Date** | 2026-12-14 (last revision, [R-new-mpu](#r-new-mpu)) |
| **Author** | Pascal Havé |
| **Status** | adopted (retrospective), revised |
| **Commits** | `1524760` (five-member workspace), `ec140ed` (`oc-drivers`); revisions: see [R1](#r1) to [R4](#r4), [R-new-mpu](#r-new-mpu) |
| **Relations** | splits around the core of D-002; `oc-buildinfo` from D-025; `unsafe` modules from D-028, D-029, D-033, D-055, D-062, D-new-caches; `oc-protocol` and `oc-probe` from D-029; `oc-image`, `oc-halfkay`, `oc-web` from D-031; `oc-dsp`, `oc-board`, `oc-realtime` from D-038; the pin rule of D-007; firmware lints in D-017 |

## 1. Context

D-002 isolates the behaviour. Three kinds of code remain: the peripheral protocols (DAC8565, OLED, reading the
triggers and the panel), the wiring of one particular board, and the host tooling (simulator, C ABI, build and
flash). One practical constraint adds to it: the firmware compiles only for `thumbv7em-none-eabihf`.

Needs that appeared later:

* the build identifier must be computed outside `oc-core`, which has no build script ([R2](#r2));
* the boot ROM's flash API, the probe's reboot, the hardware CV conversion, the DMA and the arena need `unsafe`
  ([R3](#r3), [R4](#r4));
* the probe, the browser tools and the release profile brought crates of their own ([R4](#r4)).

## 2. Options considered

**Where the peripheral drivers live:**

* **A** — inside `oc-firmware`, as the foundation plan had it: five crates, `oc-core`, `oc-firmware` (drivers
  included), `oc-sim`, `oc-vcv-ffi`, `xtask`. The drivers are then testable on the target only.
* **B** — a crate of their own, `oc-drivers`, `no_std`, `forbid(unsafe_code)`, written **only** against
  `embedded-hal` 1.0 and tested on the host against simulated buses that record the bytes written ([R1](#r1)).

**The firmware in the workspace:**

* a normal member: every host `cargo build` fails or needs `--exclude`;
* a member left out of `default-members`.

**Where the firmware's `unsafe` goes** ([R3](#r3)):

* nowhere: `oc-firmware` without any `unsafe`;
* confined to modules of its own, each with a module-level `#![allow(unsafe_code)]` and a `SAFETY:` comment per
  block.

**Where speed-critical and board code goes** ([R4](#r4)):

* everything target-side in `oc-firmware`, one optimisation level for it all;
* crates split by what they need: the DSP (`oc-dsp`), the real-time path (`oc-realtime`), the board facts both
  firmware crates read (`oc-board`).

## 3. Decision

**B**, with the target-only crates outside `default-members`. Roles:

| Crate | Role |
|---|---|
| `oc-core` | all behaviour (D-002) |
| `oc-dsp` | the applets' signal processing, at `opt-level = 3` (D-038, [R4](#r4)) |
| `oc-drivers` | peripheral protocols over `embedded-hal` 1.0, tested on the host ([R1](#r1)) |
| `oc-firmware` | wiring of `teensy4-bsp` / `imxrt-hal` to the traits, the loop, USB, the settings flash; target only |
| `oc-board` | the pinout and the board's clocks, bus timings and real-time budgets (D-007); target only ([R4](#r4)) |
| `oc-realtime` | the audio interrupt, the DAC by DMA, the screen between bursts (D-033); target only ([R4](#r4)) |
| `oc-protocol`, `oc-probe` | probe messages and the host tool over the probe port (D-029, [R4](#r4)) |
| `oc-image`, `oc-halfkay`, `oc-web` | the pre-flash gate, the bootloader's reports, the browser tools (D-031, [R4](#r4)) |
| `oc-sim` | host backend and TUI (D-013) |
| `oc-vcv-ffi` | C ABI for Rack (D-015) |
| `oc-buildinfo` | build-script helper for the build identifier (D-025, [R2](#r2)) |
| `xtask` | single entry point for build, flash, VCV and web (D-016) |

* `oc-firmware`, `oc-board` and `oc-realtime` are outside `default-members`; bare `cargo build|test|clippy` touch the
  host only, and the target crates are linted apart (D-017).
* `oc-firmware`, `oc-board` and `oc-realtime` are `deny(unsafe_code)`. The exceptions are six modules, each with
  `#![expect(unsafe_code)]` and a `SAFETY:` comment per block: `oc-firmware`'s `flash_store.rs` (D-028), `reboot.rs`
  (D-029), `adc_chain.rs` (D-055), `arena.rs` (D-062) and `caches.rs` (D-new-caches), and `oc-realtime`'s `irq.rs`
  (D-033) ([R3](#r3), [R4](#r4), [R-new-mpu](#r-new-mpu)).
* `oc-core`, `oc-dsp`, `oc-drivers`, `oc-protocol` and `oc-halfkay` are `forbid(unsafe_code)`.
* `oc-drivers` depends on `embedded-hal` and `oc-core` only; adapters to the chip's DMA live in `oc-realtime`
  ([R4](#r4)).

## 4. Why

* **B rather than A** ([R1](#r1)). The drivers are "fully exercised on the host against recording mock buses", and
  `oc-firmware` becomes wiring. The gain showed at the first bring-up: the OLED defect (`3f50a42`, SSD1306
  addressing instead of SH1106, the LPSPI frame ceiling) was fixed in `oc-drivers`, with host tests, without
  touching behaviour.
* **Outside `default-members` rather than a normal member.** Bare cargo commands then work on the host; the price is
  a separate lint of the target crates, which CI runs (D-017).
* **`unsafe` confined to modules rather than none** ([R3](#r3)). No crate provides the RT1062 boot ROM's flash API,
  which takes calls through function pointers. The later exceptions are of the same kind: hardware no safe API
  covers, one module each.
* **Crates split by need rather than one target crate** ([R4](#r4)). The release profile optimises per crate: the
  DSP and the real-time path compile at `3`, the rest at `s`; the board facts are read by both firmware crates
  (D-038).

## 5. What would change our mind

* A second board (Teensy 4.1 / O.R.N.8, mentioned in local notes): the wiring would split into two firmware crates
  or one crate with features, and `oc-drivers` would gain the missing drivers (external ADC, codec) without
  changing its nature.
* `oc-drivers` having to depend on `imxrt-hal`: the "tested on the host" boundary would fall. Better then to keep
  the adapter in a target crate and `oc-drivers` pure, as was done for the DMA ([R4](#r4)).

## Revisions

<a id="r0"></a>

### R0 — 2026-08-01: initial decision (recorded on 2026-11-16)

* The foundation plan foresaw option A: five crates, the drivers inside `oc-firmware` (`1524760`).
* `oc-firmware` is left out of `default-members` in the same commit.
* What else was weighed at the time was not recorded.

<a id="r1"></a>

### R1 — 2026-08-01: `oc-drivers` (`ec140ed`)

* A sixth crate, `oc-drivers`, absent from the foundation plan, added when the firmware was written: option B.
* The commit message argues testability on the host and an `oc-firmware` "pure wiring with no `unsafe` of its own".
* Recorded here after the fact, on 2026-11-16.

<a id="r2"></a>

### R2 — 2026-11-16: `oc-buildinfo` (D-025)

* A seventh crate, `crates/oc-buildinfo`: a host library used only as a `[build-dependencies]` of `oc-firmware`,
  `oc-sim` and `oc-vcv-ffi`, to compute the build identifier (short hash + `-dirty`).
* `oc-core` does not depend on it and keeps no `build.rs`. Reasons in D-025.

<a id="r3"></a>

### R3 — 2026-11-16: `unsafe` in `oc-firmware` (D-028)

* `oc-firmware` stays `deny(unsafe_code)` but is no longer free of `unsafe`: writing the flash through the RT1062's
  ROM API takes calls through function pointers, and no crate provides it.
* They are confined to `oc-firmware/src/flash_store.rs`, behind a module-level `#![allow(unsafe_code)]`, each block
  with its `SAFETY:` comment (implemented in lot 4e).
* `oc-core` and `oc-drivers` stay `forbid(unsafe_code)`.

<a id="r4"></a>

### R4 — 2026-12-06: the crates added since (recorded on consolidation)

Crates and `unsafe` modules added by other decisions and not recorded here at the time:

* `oc-protocol` (2026-11-16, lot 3b2) and `oc-probe` (lot 3b4), for the live probe (D-029).
* `oc-image`, `oc-halfkay` and `oc-web` (2026-11-17), for the browser tools (D-031).
* `oc-dsp`, then `oc-board` and `oc-realtime` (D-038, revisions of 2026-11-26): the DSP and the real-time path
  compiled at `opt-level = 3` while the firmware compiles at `s`, and the pinout moved out of `oc-firmware` so that
  both firmware crates read it (D-007, revision of 2026-11-26). `oc-board` and `oc-realtime` join `oc-firmware`
  outside `default-members`.
* `unsafe` modules: `reboot.rs` (D-029, 2026-11-16), the interrupt module of the audio path (D-033, 2026-11-17),
  now `oc-realtime`'s `irq.rs`, `adc_chain.rs` (D-055, 2026-12-04) and `arena.rs` (D-062, 2026-12-06).
* The DMA came (D-033, lot 7e, 2026-11-18) without `oc-drivers` depending on the HAL: its adapter is in the target
  crates, as the signal of field 5 asked.

<a id="r-new-mpu"></a>

### R-new-mpu — 2026-12-14: a sixth `unsafe` module, `caches.rs`

* `oc-firmware`'s `caches.rs` writes the MPU's registers before the caches are turned on (D-new-caches); the regions
  themselves are data in `oc-drivers` (`mpu`), which stays `forbid(unsafe_code)` and is tested on the host.
