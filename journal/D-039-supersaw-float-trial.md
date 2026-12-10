# D-039 — The Supersaw in `f32`: tried against integer, adopted on measurement

| | |
|---|---|
| **Identifier** | D-039 |
| **Date** | 2026-12-10 (last revision, [R7](#r7)) |
| **Author** | Pascal Havé |
| **Status** | adopted, revised |
| **Commits** | `287e0f3` (ADR and code, lot 9a); `2895915` ([R1](#r1)); `14aad64` ([R2](#r2)); `6b1b25d` ([R3](#r3)); `db252e8` ([R4](#r4)); `a9cdd4d` ([R5](#r5)); issue #104 ([R7](#r7)) |
| **Relations** | revises D-005 (floating point inside DSP blocks, millivolts at their edges; revisions of 2026-11-19 and 2026-11-21); revises D-037 (its integer bank replaced, D-037 [R7](D-037-supersaw-applet.md#r7)); measured by D-029 (the `audio` and `voice` profiles of D-033's interrupt); its setup prepared by D-040; code budget of D-038; the DSP in `oc-dsp` since D-044 ([R6](#r6)) |

## 1. Context

D-005 fixed `i32` millivolts and "no floating point on the firmware's critical path", and said in its field 5 that an
audio oscillator would reopen the question. D-037 wrote the Supersaw in fixed point (ramp in 1.15, PolyBLEP correction
in 16.16 by an inverse `2^48 / dt`, high-pass in 2.30 with 8 guard bits) without reopening D-005, and without
measurement.

On 2026-11-19, reading that choice again, D-005's reasons held for control (exact conversions, a `u32` phase) but
poorly for DSP:

* the basic `f32` operations are deterministic in IEEE 754 (Rust does not contract them into FMA by itself);
* the Cortex-M7 has a hardware floating-point unit, whose access `cortex-m-rt` enables at start for an `eabihf` target;
  the target compiles for its single-precision subset, `f64` being emulated (`docs/agents/firmware.md`, "DSP in
  `f32`").

Unknown then: the real cost in the interrupt at 47 619 Hz (lazy stacking of the floating-point registers on entry;
`audio` measured at 3.9 µs out of 21 in integer), and the readability gained. A trial was asked for: an `f32` version
of the Supersaw beside the integer one, both in the applet, to compare on the module.

## 2. Options considered

**Where the choice between the two banks lives, for the trial:**

* A — a build feature (`supersaw-f32`): one version in the image, nothing more in ITCM; but two firmwares to flash to
  compare, and no comparison by ear from one moment to the next;
* **B — a setting of the applet** (`CALC INT` / `F32`): both in the image, switched live, `cargo probe stats`
  comparing them on the same module, note and patch;
* C — two applets (`SUPERSAW`, `SUPERSAW F`): nothing to change in the applet, but two menu entries and two states of
  settings to keep in step.

**What the `f32` bank computes in `f32`:**

* F1 — everything, phase included: a phase in `[0, 1)` advanced and wrapped in floating point; what one would write
  naturally, but a phase near 1 keeps a step of 2^-24;
* **F2 — the phase in `u32`, the rest in `f32`** ([R3](#r3)): the phase keeps its free wrap and its uniform
  precision, read as a fraction of a turn each sample; the two arithmetics mixed, in the phase only.

**What is prepared when the parameters change** ([R1](#r1)):

* both banks, so that switching `CALC` needs no preparation;
* **the picked bank only**.

**How the bank compares** ([R2](#r2), [R3](#r3)):

* in `f32` (`vcmp`, `vmrs`, a branch each);
* **in integers**: phases by their bits or as integers, levels rounded and bounded without a floating-point test.

**How a later block holds a level within its bounds** ([R7](#r7)):

* `max` then `min` of `f32`;
* **on the level's bits, in integers** (`oc_dsp::approx::hold`).

**Letting the compiler use the Cortex-M7's unit fully** ([R2](#r2)):

* `-C target-cpu=cortex-m7`, which gives FPv5's branch-free selections;
* **the generic `eabihf` target**.

**The outcome of the trial** ([R4](#r4)):

* keep the integer bank for the audio path;
* **keep the `f32` bank only, and write later DSP in `f32`**.

## 3. Decision

* `SUPERSAW`'s oscillator computes in `f32`, with integer phases (F2): a turn is `2^32`, each sample reads the phase
  as a fraction of a turn, the distance to a jump is taken in integers before it becomes a fraction ([R3](#r3)).
* No floating-point comparison per sample: phases decided in integers, a level rounded by adding a signed half
  (`copysign`), converted saturating, then bounded as an integer ([R2](#r2), [R3](#r3)).
* The preparation stays in integers (Szabo's detune curve, the gains, the normalisers, by `fixed::div_wide`), then is
  converted to `f32`; it runs only when the parameters change (D-040).
* One bank only: the integer bank, the `CALC` setting and the tests comparing the two banks are removed ([R4](#r4)).
  The bank is pinned by a checksum of its first samples (`crates/oc-core/tests/voice_samples.rs`) and measured against
  the ideal supersaw by the `aliasing` example.
* The DSP is named by its role, `Coefficients` and `Oscillator`, the `f32` being a detail of `oscillator.rs`
  ([R5](#r5)); it lives in `oc_dsp::supersaw`, the shared sawtooth and the `f32` edge helpers in `oc_dsp::blep`
  ([R6](#r6)).
* The target stays the generic `thumbv7em-none-eabihf`.
* **Later DSP blocks are written in `f32`**, accumulators in integers, millivolts at their edges (D-005); the rules
  are in `docs/agents/firmware.md`, "DSP in `f32`". `ACIDITY` (D-051) and `ENTROPIC` (D-061) follow them
  ([R6](#r6)), a level held within its bounds on its bits by `oc_dsp::approx::hold`, never by `max` and `min`
  ([R7](#r7)).

## 4. Why

* **A setting rather than a build feature or two applets, for the trial.** It compares both banks live, by ear and by
  `cargo probe stats`, on the same module, note and patch. A feature needs two firmwares and allows no instant
  comparison; two applets mean two menu entries and two states to keep in step.
* **The picked bank prepared rather than both** ([R1](#r1)). A moving CV changes the parameters every tick, and half
  the preparation was for a bank that did not run. The setup went from 424 to 320 bytes; on the module, the setup costs
  about 4.7 µs in `F32` and 7 to 9 µs in `INT` (the 64-bit divisions of the inverses, emulated).
* **Comparisons in integers rather than in `f32`** ([R2](#r2)). Each `f32` comparison is a `vcmp`, a transfer of the
  unit's flags (`vmrs`) and a branch; the pulse's second sawtooth added three per voice. For values at least zero, the
  order of the IEEE bits is that of the values. The `vcmp` / `vmrs` pairs of `next_sample` went from 79 to 13, `voice`
  from 1.56 to 1.18 µs at `SHAPE` 25 %.
* **A level held on its bits rather than by `max` and `min`** ([R7](#r7)). The generic target's FPv4 unit has no
  `VMAXNM` / `VMINNM`: a `max` then a `min` of `f32` is three `vcmp`, three `vmrs` and conditional moves with constant
  bounds (six with bounds known only at run time, each checked for NaN), not "two instructions" as `ACIDITY`'s and
  `ENTROPIC`'s lint expectations said. An `f32`'s magnitude orders as its bits do, so the bound is an integer `min` and
  the sign put back, to the same bits, NaN included.
* **The generic target rather than `-C target-cpu=cortex-m7`** ([R2](#r2)). The image it produced held no
  floating-point instruction any more (`.text` +11 KiB), and it is a toolchain change (D-004).
* **F2 rather than F1** ([R3](#r3)). An `f32` phase near the end of its turn keeps 24 bits, and the sum drifts: the
  bank was further from the ideal supersaw at low notes (C2 below 10 kHz: −28.5 dB with F1, −39.2 dB with F2). The
  mix of arithmetics held against F2 is confined to the phase.
* **The `f32` bank rather than the integer one** ([R4](#r4)). On the module, `voice` costs 1.07 / 0.78 µs
  (`SHAPE` 25 % / 0) against 1.37 / 1.25 µs in integer, the setup about 4.7 µs against 7 to 9; precision equals the
  integer bank's within 0.1 dB (`aliasing`). It is the case field 5 had set: `f32` at the same cost or less.
* **The preparation in integers rather than in `f32`.** Szabo's polynomial of degree 11 loses all its precision in
  `f32`, and `core` has no `sqrt` or `round` without `std`.
* **Measured on the module rather than on the host.** On the host the answers go the other way (comparisons by bits:
  29 → 39 ns); criterion benches remain a guard, not the measurement.

## 5. What would change our mind

* A defect heard at low notes: the two banks were never compared by ear there ([R4](#r4)); the integer bank is in
  the parent of `db252e8`.
* A DSP block that costs more in `f32` than in integers in the interrupt on the module: keep integers for that block,
  as R0's field 5 said for the Supersaw.
* `voice` on the module higher with the levels held on their bits than with `max` and `min` (the host already goes that
  way, where `fmaxnm` is one instruction): the comparisons back, where they cost less ([R7](#r7)).
* A move to `-C target-cpu=cortex-m7`, whose `VMAXNM` / `VMINNM` make `max` and `min` one instruction each: `hold` no
  longer needed ([R7](#r7)).

## Revisions

<a id="r0"></a>

### R0 — 2026-11-19: initial decision, a trial (lot 9a)

* B and F1, as a trial: the `CALC` setting on the applet's last line, no input, `INT` at start so that nothing
  changed until it was touched. D-037's integer bank stayed intact; `Bank` held both, set both on each change and ran
  only the picked one.
* D-005 revised: floating point enters `oc-core` for an audio bank's DSP only; control, published `Params`,
  conversions and calibration stay in `i32` millivolts, the bank renders millivolts. The `f32` bank's tests compared
  it to the integer bank within a tolerance.
* To settle by measurement on the module: `audio` in `INT` and `F32` at A2 and C8, detune 100 %; listening and the
  `aliasing` spectrum; `.text` before and after (D-038).
* Signals then: `F32` clearly costlier in the interrupt (beyond about 1 µs more on average): keep integer; `F32` at
  the same cost or less: write later DSP in `f32`, remove the integer bank; an audible or measured difference: look at
  the `f32` phase first (F2).

<a id="r1"></a>

### R1 — 2026-11-21: one bank prepared

* The loop prepared the setup twice a tick under a moving CV (the engine's voice and `audio::publish`, about 10 µs a
  tick, D-044), half of it for the bank not running. The setup now carries the picked bank's coefficients only (an
  enum `Fixed` / `Float`); the other keeps its phases, and switching, a change of parameters, prepares it anew.
* Samples bit for bit the same, switching included. Setup 424 → 320 bytes; on the module (`2895915`), setup about
  4.7 µs in `F32`, 7 to 9 µs in `INT`; in `F32`, `tick` 25.71 → 21.71 µs.
* Same survey, to settle the trial: `voice` in `INT` / `F32` 1.25 / 1.04 µs at `SHAPE` 0, but 1.37 / 1.57 µs at
  `SHAPE` 25 %: the pulse's second sawtooth cost about 0.1 µs in integer and 0.5 µs in `f32`.

<a id="r2"></a>

### R2 — 2026-11-21: phase comparisons by their bits (lot 9i)

* The extra cost of `SHAPE` in `F32` came from the comparisons, not the computation. The `f32` bank compares its
  phases by `to_bits()`. Samples bit for bit the same; `vcmp` / `vmrs` pairs in `next_sample` 79 → 13; `.text`
  −1 312 bytes.
* On the module (`14aad64`), `voice` in `F32`: 1.56 → 1.18 µs at `SHAPE` 25 %, 1.03 → 0.88 µs at 0; `INT` unchanged
  (1.36 and 1.25 µs). `F32` is now cheaper at both settings.
* Tried and dropped: `-C target-cpu=cortex-m7` (field 4).

<a id="r3"></a>

### R3 — 2026-11-21: F2, the phases in integers (lot 9j)

* The only measured shortfall of `F32` came from F1's phase. The `f32` bank moves to F2: `u32` phases, the distance
  to the jump taken in integers, the position against the jump decided in integers.
* Distance from the ideal supersaw equal to the integer bank's within 0.1 dB at every note. On the module (`6b1b25d`),
  `voice` in `F32` 1.15 µs at `SHAPE` 25 %, 0.86 µs at 0. `F32` checksum of `tests/voice_samples.rs` retaken.
* The last floating-point comparisons, in `millivolts`, go too: rounding by a signed half, saturating conversion,
  integer bound. On the module (`f67d414`), `voice` 1.15 → 1.07 µs at `SHAPE` 25 %, 0.86 → 0.78 µs at 0: −22 % and
  −38 % against `INT`.
* Both conditions set for settling are met; listening remained.

<a id="r4"></a>

### R4 — 2026-11-21: `F32` adopted, the integer bank removed

* Settled on this entry's measurements: the Supersaw keeps only its `f32` bank (F2, comparisons without floating
  point). Field 5's case "`F32` at the same cost or less" applies; the other two signals of [R0](#r0) are answered.
* Later DSP blocks are written in `f32`, accumulators in integers, by the rules in `docs/agents/firmware.md`; D-005
  is revised accordingly.
* Removed: the `CALC` setting (page 2 keeps `LEVEL` and `STEREO`), `Arithmetic`, `apps/supersaw/bank/fixed.rs`, the
  tests comparing the two banks, `SUPERSAW_CALC`. The common preparation stays in integers.
* Not done: comparing the two banks by ear at low notes.

<a id="r5"></a>

### R5 — 2026-11-25: the DSP named by its role, the relay layer removed

* `bank::Setup` / `bank::Bank` only relayed `float::Setup` / `float::Bank` once the integer bank was gone, and `bank`
  named two things (the settings in `SupersawParams`, the coefficients in `SupersawSetup`).
* `apps/supersaw/dsp/`: `mod.rs` keeps the settings (`Supersaw`), the parts, Szabo's curves and the preparation, now
  `Coefficients::new`; `oscillator.rs` (formerly `float.rs`) renders, as `Coefficients` and `Oscillator`.
* `apps/supersaw/generator.rs`: `SupersawGenerator`, `SupersawParams { saw, parts }`,
  `SupersawSetup { coefficients, parts }`, `SupersawState { oscillator, parts }`: one stage per context (D-040).
* Samples bit for bit the same; firmware `.text` −396 bytes, `.rodata` −56, `.data` −128 (`MAILBOX`).

<a id="r6"></a>

### R6 — 2026-12-06: recorded on consolidation

Drifts between the text and the code, found on consolidation:

* The DSP is no longer in `apps/supersaw/dsp/`: it moved to `oc_dsp::supersaw`, compiled for speed (D-044 and D-038,
  revisions of 2026-11-26); the applet re-exports it (`apps::supersaw::dsp`).
* The integer phase, its reading as a fraction of a turn and the `f32` edge helpers (`millivolts`, the comparison by
  bits) are in `oc_dsp::blep`, shared with `ACIDITY` (D-051).
* The rule "later DSP in `f32`" is applied by `ACIDITY` (D-051) and `ENTROPIC` (D-061).

<a id="r7"></a>

### R7 — 2026-12-10: levels held on their bits (issue #104)

* `ACIDITY` and `ENTROPIC` held their levels by `x.max(lo).min(hi)` under lint expectations saying "two instructions, no
  flags moved"; `oc_dsp::approx` said the same of `exp2` and `tanh`. On `thumbv7em-none-eabihf` each hold was up to
  three `vcmp` + `vmrs`: the audio interrupt held 54 pairs, 17 of them `ACIDITY`'s (`exp2`'s hold and floor, `tanh`'s
  hold, the cutoff's ceiling, the slide's snap), against the rule of field 3.
* Now: `oc_dsp::approx::hold` bounds the magnitude on the bits; `exp2`'s floor reads the sign of `x` minus its
  truncation, exact; the ceiling and the snap compare non-negative values by their bits (`blep::below`'s rule).
  `ENTROPIC`'s part is in D-061 [R7](D-061-entropic-noise-applet.md#r7). No pair left in the interrupt.
* Same samples to the bit: `the_voice_plays_the_same_samples` pins `ACIDITY` through the drive, the resonance, the
  ceiling and a slide, taken before the change; `exp2` and `tanh` are checked against their former forms over a stride
  of every `f32`. On the module (TLM, `7c606aa` against `cad5100`), `ACIDITY`'s `voice` 1.20 → 1.11 µs, four
  instances 4.14 → 3.83 µs: lower, where the host went the other way.
* Field 5 gains two signals: `voice` on the module higher than with `max` and `min`, and a move to
  `-C target-cpu=cortex-m7`.
