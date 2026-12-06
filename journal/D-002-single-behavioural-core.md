# D-002 — A single behavioural core: `oc-core`, `no_std`, driven by platform traits

| | |
|---|---|
| **Identifier** | D-002 |
| **Date** | 2026-12-06 (last revision, [R2](#r2)) |
| **Author** | Pascal Havé |
| **Status** | adopted (retrospective), revised |
| **Commits** | `1524760` (workspace), `555f492` (traits, `Engine::tick`, diagnostic applet); revisions: see [R1](#r1) and [R2](#r2) |
| **Relations** | the crates around it in D-003; tested on the host by D-014; no cable presence (D-019); raw codes at the boundary from D-027; storage from D-028; the voice played by each backend (D-033, D-040); the DSP in `oc-dsp` (D-038, D-044); the arena lent per tick (D-062) |

## 1. Context

The same behaviour must run in three places: the Teensy 4.0, a native simulator and a VCV Rack 2 module. The usual
risk is to write the logic three times, once per target, and to find on the module what the simulator did not show.
Most of it must also be testable without hardware, since the firmware itself is not (D-014).

Two needs appeared later:

* the module's calibration must be measured once and apply the same way on every backend, and the settings must be
  kept in flash ([R1](#r1));
* the audio path renders samples at its own rate, in an interrupt on the module and once per `process()` in Rack,
  and its signal processing must be compiled for speed ([R2](#r2)).

## 2. Options considered

**Where behaviour lives:**

* **A** — the logic in the firmware; the simulator and VCV written apart, imitating the behaviour. The most direct
  path to the first milestone; three implementations diverge from the second applet on.
* **B** — a `no_std` crate that holds **all** the behaviour (conversions, debouncing, quadrature, applets, rendering
  into a framebuffer) and sees the world through six traits only: `AnalogIn`, `AnalogOut`, `DigitalIn`, `Controls`,
  `Clock`, `Display`. Each backend implements the traits; `Engine::tick` is the single entry point.
* **C** — an RTOS or framework (RTIC, Embassy) as the common base, with a host port. More tooling, and the simulator
  and VCV would have had to emulate the executor.

**What crosses the boundary** ([R1](#r1)):

* millivolts, each backend converting its own converter codes;
* raw converter codes, converted by `oc-core` with its calibration.

**Where a sample is rendered** ([R2](#r2)):

* in `Engine::tick`, at the tick's rate;
* by each backend at its own rate, with the voice `oc-core` defines (`Voice`, `Follower`, `Player`).

**Where the applets' signal processing lives** ([R2](#r2)):

* in `oc-core`, with the rest of the behaviour;
* in a crate of its own, `oc-dsp`, without applet, engine or platform.

## 3. Decision

**B**:

* `oc-core` is `#![no_std]` and `#![forbid(unsafe_code)]`.
* The engine is generic over the six traits (`Engine<A, O, D, C, K, S>`), not over trait objects.
* `Engine::tick` is the one function every backend calls for control; `Engine::tick_with` is the same tick with the
  arena lent for that tick (D-062, [R2](#r2)).
* `AnalogIn` and `AnalogOut` carry **raw converter codes**; the conversion to millivolts and the calibration live in
  `oc-core` (D-027, [R1](#r1)).
* Persistent storage enters through the standard `NorFlash` traits of `embedded-storage` (their asynchronous form,
  `embedded-storage-async`), not a trait of `oc-core`'s own (D-028, [R1](#r1)).
* No trait reports whether a cable is plugged in; presence is derived from the levels in `oc-core` (D-019, D-024,
  [R2](#r2)).
* The engine renders no voice: it publishes what each output carries, and each backend plays it at its own rate
  with the `Voice` and `Follower` of `oc-core` (D-040, [R2](#r2)).
* The applets' signal processing lives in `oc-dsp`, which `oc-core` re-exports; it knows nothing of applets, the
  engine or the platform (D-038, D-044, [R2](#r2)).
* The host backend `oc_core::testing` (mock platform, virtual clock, flash in memory) is public and shared by the
  tests, the benchmarks, the simulator and the C ABI for Rack.

## 4. Why

* **B rather than A.** Three implementations diverge from the second applet on.
* **B rather than C.** An RTOS adds tooling, and the simulator and VCV would have to emulate its executor.
* **Generic rather than trait objects.** No allocation, and monomorphisation on the target.
* **Raw codes rather than millivolts at the boundary** ([R1](#r1)). The conversion, and the calibration wizard that
  measures it, then exist once for every backend (D-027).
* **`NorFlash` rather than an own storage trait** ([R1](#r1)). Reasons in D-028.
* **Each backend plays the voice rather than the engine** ([R2](#r2)). A `Setup` depends on the sample rate, so the
  engine's could not serve the interrupt, and the engine prepared one for samples nobody played (D-040). The rule
  holds: the `Voice` every backend calls is `oc-core`'s code, tested once.
* **The DSP in `oc-dsp` rather than in `oc-core`** ([R2](#r2)). The release profile compiles `oc-dsp` at
  `opt-level = 3` while `oc-core` stays at `s`, and the granularity is the crate (D-038).
* **The boundary held in use.** The app menu (`a839a03`) needed **no** change to the firmware or to the C ABI. The
  simulator reuses the host backend `oc_core::testing` rather than write one (`84f9d86`), and so does the VCV ABI:
  what the TUI and Rack show is what the tests check.

## 5. What would change our mind

* A behaviour that a backend has to implement itself, outside `oc-core`, because neither the tick nor the types
  `oc-core` hands the backends can express it.
* A backend providing information the hardware cannot have: the promise "the simulator is a proxy for the hardware"
  would fall.

## Open points (review of 2026-11-16)

* `oc_core::testing` is a **public, unconditional** module that serves as the production backend of the simulator
  and of the VCV module. Its name misstates its use, and the module is compiled (then eliminated) in the firmware.
  To settle: rename it (`host`) and/or put it behind a `std` / `host` feature.

## Revisions

<a id="r0"></a>

### R0 — 2026-08-01: initial decision (recorded on 2026-11-16)

* Option B: all behaviour in `oc-core`, `no_std`, `forbid(unsafe_code)`, behind six platform traits, with
  `Engine::tick` as the single entry point. The engine is generic over the traits.
* The foundation plan lists it first among its "Key Decisions", marked as validated. What else was weighed at the
  time was not recorded.
* What would change our mind then: a behaviour depending on an execution context `tick()` cannot express (an ISR at
  another rate than the UI, a DMA), the question D-023 raised; and a backend providing what the hardware cannot
  have, already the case for `is_patched` (D-019).

<a id="r1"></a>

### R1 — 2026-11-16: raw codes and storage (D-027, D-028)

Two changes to the boundary between `oc-core` and the backends, within B:

* `AnalogIn` / `AnalogOut` move to **raw converter codes**; the conversion to millivolts and the calibration live in
  `oc-core` (D-027). The simulator and Rack model the module's converter.
* Persistent storage enters the platform as the standard `NorFlash` traits rather than a trait of `oc-core`'s own
  (D-028).

<a id="r2"></a>

### R2 — 2026-12-06: the boundary since the audio path (recorded on consolidation)

Changes made by other decisions and not recorded here at the time:

* **No cable presence** (D-019, revision of 2026-11-16, lot 3a). `AnalogIn::is_patched` left the platform traits on
  every backend (`c87b305`). The signal of R0 that named it no longer applies.
* **The execution context.** D-023 kept the 1 kHz tick (option C+, 2026-11-17) and did not split it. The audio
  path came as an interrupt beside the loop (D-033, 2026-11-17), and on 2026-11-22 the engine stopped rendering a
  voice: each backend plays the `Voice` of `oc-core` at its own rate (D-040). The signal of R0 about an ISR or a DMA
  is answered within B.
* **The DSP in `oc-dsp`** (D-038 and D-044, revisions of 2026-11-26). The applets' signal processing left
  `oc-core` for a crate compiled for speed, re-exported by `oc-core`.
* **The arena** (D-062, 2026-12-06). `Engine::tick_with` lends the backend's arena for one tick; `Engine::tick` is
  the same without it.
