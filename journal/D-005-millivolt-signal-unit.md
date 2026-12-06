# D-005 — Internal signal unit: `i32` millivolts; floating point at the VCV boundary and inside DSP blocks

| | |
|---|---|
| **Identifier** | D-005 |
| **Date** | 2026-12-06 (last revision, [R3](#r3)) |
| **Author** | Pascal Havé |
| **Status** | adopted (retrospective), revised |
| **Commits** | `555f492` (`platform::MilliVolts`, calibration), `40e8c3f` (conversion to `float` in the Rack module); revisions: see [R1](#r1) to [R3](#r3) |
| **Relations** | conversions and calibration in D-006, then D-027; the DSP in `f32` decided by D-039; the DSP's crate from D-038; a unit below the millivolt for outputs proposed by D-041 |

## 1. Context

Signals go through a 12-bit ADC at the input and a 16-bit DAC at the output, over bipolar ranges (inputs about
−3.3 V to +6.7 V, outputs −3 V to +6 V, `calibration.rs`, [R3](#r3)). A unit is needed that the conversions, the
applets, the tests and the three backends share. The Cortex-M7 has a single- and double-precision FPU; VCV Rack
speaks `float` volts.

Since then, the audio applets compute oscillators and filters per sample, which are naturally written in floating
point ([R1](#r1), [R2](#r2)).

## 2. Options considered

**The unit shared by conversions, applets, tests and backends:**

* **A** — `f32` volts everywhere. Natural for DSP and aligned with Rack. But equality tests become tolerance
  tests, and bit-for-bit reproducibility (required of the simulator) depends on the order of operations.
* **B** — signed integer **millivolts** (`i32`), exact affine conversions to the ADC / DAC codes, `f32` only in the
  Rack module's C++.
* **C** — raw converter codes in the applets. No conversion, but every applet has to know the hardware.

**Inside a DSP block** ([R1](#r1), [R2](#r2)):

* fixed point, like the rest;
* `f32`, with integer accumulators, rendering millivolts at its edges.

## 3. Decision

**B**, with floating point inside DSP blocks ([R2](#r2)):

* `oc_core::platform::MilliVolts` is `i32`. Parameters, control, conversions and calibration stay in integer
  millivolts.
* The C ABI stays in `int32_t` millivolts; only `Alambic::process()` converts from and to Rack's `float` volts.
* A DSP block computes in `f32`, keeps what accumulates (phases) in integers, and renders millivolts at its edges.
  The blocks live in `oc-dsp` ([R3](#r3)); the rules are in `docs/agents/firmware.md`, "DSP in `f32`".
* Tests compare integers; `proptest` checks round trips over the whole range.

## 4. Why

* **B rather than A.** Tests compare exact values, and the backends render the same values bit for bit.
* **B rather than C.** An applet must not know the converters; the calibration does (D-027).
* **The millivolt as the step.** It is finer than the ADC's step (≈ 2.4 mV, 10 V over 4,096 codes) and coarser
  than the DAC's (≈ 0.15 mV, 10 V over 65,536 codes, [R3](#r3)). The calibration keeps a resolution below the code
  (D-006, D-027) so that truncation stays under one converter step.
* **`f32` rather than fixed point inside a DSP block** ([R2](#r2)). Measured on the module, the `f32` bank of the
  Supersaw was cheaper and as accurate (D-039). Basic `f32` operations are deterministic (IEEE 754, without FMA
  contraction), so the simulator, Rack and the module render the same samples.

## 5. What would change our mind

* A need for precision below the millivolt at the output (1 V/oct: 1 mV ≈ 1.2 cent): tenths of a millivolt, or DAC
  codes for fine tuning. D-041 holds the question, to settle by the output's measured noise floor.

## Revisions

<a id="r0"></a>

### R0 — 2026-08-01: initial decision (recorded on 2026-11-16)

* Option B. Foundation plan, Key Decision 6 (validated): internal unit `i32` millivolts, no floating point in the
  firmware's critical path, conversion to `f32` only at the VCV boundary.
* Ranges then: inputs −5 V to +5 V, outputs −3 V to +6 V.
* A signal then: an audio applet (an oscillator with PolyBLEP, a filter, oversampling) is naturally written in
  `f32`, which the M7 runs in hardware; the boundary between integer and floating point would have to be decided in
  `oc-core` rather than improvised per applet. Signal: the first applet converting to `f32` internally.

<a id="r1"></a>

### R1 — 2026-11-19: an audio bank in `f32`, on trial (D-039)

* The signal of R0 arrived: the Supersaw (D-037) was written in fixed point without reopening this entry.
* D-039 adds a second bank of the Supersaw in `f32`, chosen by the applet's `CALC` setting, to measure on the
  module what floating point costs in the audio interrupt.
* The boundary set: floating point enters `oc-core` only in the computation of an audio bank. `Params`, control,
  conversions and calibration stay in `i32` millivolts, and the bank renders rounded millivolts.
* "Equality tests rather than tolerance tests" holds only in part: basic `f32` operations are deterministic, so the
  backends render the same samples; only comparisons with the integer bank need a tolerance.

<a id="r2"></a>

### R2 — 2026-11-21: the DSP in `f32` (D-039 adopted)

* D-039 settles for `f32`: the Supersaw's bank is in `f32` only, and DSP blocks to come are written the same way.
* The boundary does not move: `Params`, control, conversions and calibration stay in `i32` millivolts, a block
  renders rounded millivolts, and what accumulates (phases) stays integer.

<a id="r3"></a>

### R3 — 2026-12-06: the input range and the DSP's crate (recorded on consolidation)

Changes made by other decisions and not recorded here at the time:

* **The input range** (D-027, 2026-11-16). The factory 0 V input code is at two thirds of the ADC range, not at
  mid-scale: the inputs read about −3.3 V to +6.7 V, not −5 V to +5 V. The DAC's step follows the factory table,
  10 V over the full range (≈ 0.15 mV); it was written ≈ 0.14 mV (9 V) before.
* **The DSP in `oc-dsp`** (D-038 and D-044, revisions of 2026-11-26). Floating point no longer enters `oc-core`:
  the blocks moved to `oc-dsp`, compiled for speed; the boundary is unchanged.
