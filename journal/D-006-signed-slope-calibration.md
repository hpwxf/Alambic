# D-006 — Inverting stages expressed as data: a negative calibration slope

| | |
|---|---|
| **Identifier** | D-006 |
| **Date** | 2026-12-06 (last revision, [R2](#r2)) |
| **Author** | Pascal Havé |
| **Status** | adopted (retrospective), revised |
| **Commits** | `555f492` (`calibration.rs`), `ec140ed` (constants and assertions in `board.rs`); revisions: see [R1](#r1) and [R2](#r2) |
| **Relations** | revised by D-027 (the model, its values, the wizard, in `oc-core`); persisted by D-028; the millivolt of D-005 |

## 1. Context

Both analog stages of the module invert: the reference firmware computes `offset - raw` for the inputs and
`MAX_VALUE - value` for the outputs. Sooner or later a calibration per module is needed too. The question: where and
how to express the inversion, and with which values to start before the module is measured.

Since then, the calibration is measured on the module by a wizard and kept in flash, and its model is the reference
firmware's ([R1](#r1)).

## 2. Options considered

**How the inversion is expressed:**

* **A** — invert in code (`DAC_MAX - code`) when writing, as the reference does. Simple, but the inversion becomes
  a hidden detail of the driver, and a measured calibration has to reproduce it.
* **B** — a conversion whose **slope is signed**: the inversion is data (a negative slope), not code; a calibration
  per module changes only numbers.

**The model and its values** ([R1](#r1)):

* an affine conversion per direction, with provisional constants derived from the reference's source, neither
  adjustable nor persisted;
* the reference firmware's model, measured by a wizard and persisted: D-027.

## 3. Decision

**B**:

* An input is affine with a **signed** slope and resolution below the code: `CvInputCalibration { zero_code,
  nanovolts_per_code }`, the slope negative.
* An output is a table of one DAC code per octave, interpolated linearly; between two points the slope is signed,
  and the factory table **decreases** (D-027, [R1](#r1)).
* `Calibration::FACTORY`, in `oc_core::calibration`, holds the reference's defaults for every backend. A `const`
  block refuses at compile time a positive input slope, an output table that does not decrease, an input range
  without 0 V, and 0 V codes other than the reference's ([R2](#r2)).
* The model, the factory values, the wizard that measures a module and the persistence are D-027's and D-028's
  ([R1](#r1)).

## 4. Why

* **B rather than A.** With A, the inversion is a hidden detail of the driver, and a measured calibration has to
  reproduce it. With B, the message of `555f492` says, "an inverting front end or output stage is a data change, not
  a code change".
* **Resolution below the code.** Truncation error stays under one converter step.
* **Compile-time assertions.** A positive slope there is a hardware-modelling bug, and it would reach every backend;
  it must not build.

## 5. What would change our mind

* An input stage measured as non-linear before its bounds (saturating early): an affine conversion would no longer
  do for the inputs either, and they would need a table like the outputs'.
* The four inputs of one module diverging in gain beyond tolerance: a gain per channel. Today the inputs share one
  gain, measured on CV1 (D-027).

## Revisions

<a id="r0"></a>

### R0 — 2026-08-01: initial decision (recorded on 2026-11-16)

* Option B: `CvInputCalibration { zero_code, nanovolts_per_code }` and `CvOutputCalibration { zero_code,
  millicodes_per_volt }`, both affine with a signed slope.
* In `board.rs`, the constants were the nominal values with the slope negated, behind a `const _: () = {
  assert!(…) }` block; a provenance comment forbade "fixing" the sign without rereading it.
* The constants were **provisional**: derived from the reference's source, not measured, neither persisted nor
  adjustable (the foundation plan excluded persistent calibration). The input range was −5 V to +5 V, 0 V at
  mid-scale.
* What else was weighed at the time was not recorded.

<a id="r1"></a>

### R1 — 2026-11-16: measured, persisted, the reference firmware's model (D-027)

Both signals of R0's field 5 and both open points of the review of 2026-11-16 are taken up at once:

* **outputs**: the affine conversion becomes a **table of 11 points per octave and per channel** (−3 V to +7 V,
  linear interpolation), Phazerville's model; the signed slope stays the expression of the inversion between two
  points;
* **inputs**: affine kept, **a zero per channel**, a shared slope. The nominal zero is at two thirds of the 12-bit
  range (≈ 2730, Phazerville's `OC_calibration.h`), not at mid-scale. The open point "the −5 V to +5 V range is
  not sourced in the repository" is settled: that range was wrong;
* the values are **measured** by a wizard on the module and **persisted** (D-028). The open point "no calibration
  procedure nor storage exists; until then any 1 V/oct precision is theoretical" is settled;
* the conversion leaves the backends for `oc-core` (D-027, option A).

Signals of R0 made obsolete: "a non-linearity measured at level 9: a table by segments" (taken for the outputs) and
"channels diverging: calibration per channel, and persistence" (taken, except the inputs' gain).

<a id="r2"></a>

### R2 — 2026-12-06: the factory calibration in `oc-core` (recorded on consolidation)

* Since D-027's revision of 2026-11-16 (lot 4a), one factory calibration, `Calibration::FACTORY` in
  `oc_core::calibration`, serves the three backends; `board.rs` (now `oc-board`) holds no calibration constant.
  R1 still said the constants of `board.rs` were the factory values.
* The compile-time assertions moved with it, and check the inversion as a negative input slope and a decreasing
  output table.
