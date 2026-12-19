# D-027 — Calibration in `oc-core`, Phazerville's model and procedure

| | |
|---|---|
| **Identifier** | D-027 |
| **Date** | 2026-12-19 (last revision, [R-new-wizard-left](#r-new-wizard-left)) |
| **Author** | Pascal Havé |
| **Status** | adopted, revised |
| **Commits** | ADR in the initial commit; implemented in lots 4a (conversion) and 4d (calibration wizard) of step 4; [R3](#r3) recorded on consolidation, [R4](#r4) on review; [R-new-wizard-left](#r-new-wizard-left): branch `shared-sources`, with D-new-encoder-switches |
| **Relations** | **revises** D-006 (outputs: affine ⇒ a table per octave; constants neither adjustable nor persisted ⇒ measured and persisted) and D-002 (`AnalogIn` / `AnalogOut` traits); serves D-026; relies on D-028; its entry moved by D-054; Rack's and the browser's outputs, played in millivolts, follow D-040 and D-064 ([R4](#r4)) |

## 1. Context

Before this decision, the backends converted between codes and millivolts themselves.

* `oc-firmware/src/cv_in.rs` applied `CvInputCalibration`.
* The `Dac8565` driver applied `CvOutputCalibration`.
* `oc-core` saw millivolts only.

A calibration procedure must read raw codes and impose output codes. It must also replace the constants at run
time. Under D-002, it therefore lives in `oc-core`.

Since D-040 and D-064, VCV Rack and the browser simulator play the voices' millivolts at their own rate, without
going through DAC codes ([R4](#r4)).

Constraint: no exotic scheme. Following Phazerville keeps the module familiar to its users.

What Phazerville does (`ebabdaa`, `OC_calibration.{h,cpp}`, `OC_ADC.cpp`, `apps/SETTINGS.h`):

* **Outputs**:
  * a table of **11 points per channel**, one per octave from −3 V to +7 V (`calibrated_octaves[4][11]`);
  * linear interpolation between two points;
  * with a multimeter, the low point is set (octave 0, −3 V), then the high point (octave 8, +5 V);
  * a long press on `down` interpolates the other points;
  * fine-tuning octave by octave is possible afterwards;
  * "Start fresh?" restores the factory values and copies channel A to the others.
* **Inputs**:
  * a **zero per channel** (`offset[4]`), nominally at 2/3 of the 12-bit scale, about code 2730;
  * this zero is captured with the inputs unplugged, then adjustable;
  * a **single gain** (`pitch_cv_scale`) for the four inputs;
  * this gain is measured on **CV1**, by patching into it a calibrated output that produces 1 V then 3 V
    (Mutable Instruments' method).

The actual input range is therefore not ±5 V around mid-scale, contrary to what `board.rs` assumed. No past
measurement is kept. Only the procedure produces the module's values.

## 2. Options considered

**Boundary: who converts between codes and millivolts?**

* **A — the core.** The backends only produce and accept raw codes. `oc-core` converts them with the current
  calibration.
* **B — the backends.** They keep the conversion. `oc-core` pushes the calibration to them (`set_calibration`) and
  reads raw codes during the procedure.

**Model and procedure:**

* **Phazerville**, described in § 1;
* **Squares-and-Circles**: three points (0, −2 V, +2 V) per output channel, and a calibration per input by
  loopback.

**Factory values, used while the storage is empty or invalid:**

* **one per backend**: reference constants in `board.rs` for the firmware, an ideal converter for the simulator and
  Rack;
* **a single, shared set**: Phazerville's defaults serve all three backends.

**Adjusting the outputs in the wizard:**

* **octave by octave**, as Phazerville does outside "Start fresh?";
* **two points**, the table being redrawn as a straight line.

## 3. Decision

Boundary **A**, **Phazerville's** model, a **single** factory calibration ([R1](#r1)), outputs set on **two
points** ([R2](#r2)).

**Conversion:**

* The backends exchange raw codes (`AnalogIn::read_code`, `AnalogOut::write_code`).
* `Engine` converts them with its `Calibration`.

**Model:**

* Outputs: a table of 11 points per channel, one per octave, with linear interpolation. D-006's affine model becomes
  a special case of it.
* Inputs: an affine model. Each input has its own zero. The four inputs share one slope.

**Factory calibration** ([R1](#r1)):

* `Calibration::FACTORY` (in `oc_core::calibration`) holds Phazerville's defaults.
* Input: zero at code 2730, 10 V over 4096 codes, negative slope.
* Output: `kCalibrationDefaults` offset by `DAC_OFFSET`, then inverted. 0 V is at code 40 984.
* The simulators and Rack make their input codes with it (the mocks of `oc_core::testing`). At factory
  calibration, the four backends therefore read the same codes.
* Outputs ([R4](#r4)): the firmware and the terminal simulator write codes through the engine's calibration; VCV
  Rack and the browser simulator play `Player`'s millivolts directly (D-040, D-064). A trim of the outputs in the
  wizard therefore moves the module's and the terminal simulator's outputs, not Rack's nor the browser's.
* `oc-board` (formerly `board.rs`) holds no calibration constant any more.

**Procedure** ([R2](#r2)): `oc_core::wizard::CalibrationWizard` follows Phazerville's order: "Start fresh?", a
low point (−3 V, table point 0) and a high point (+5 V, point 8) for each DAC from A to D, the input zero, the input
gain on CV1 at +1 V then +3 V by loopback, "Save values?". The steps and controls are in the root `README.md`
(*Calibration wizard*) and the module comment of `wizard.rs`.

**Wizard rules:**

* **Two points per output channel.** Leaving the high point redraws the table as a straight line through the two
  points. This happens only if one of them was adjusted. Otherwise, walking through the steps would rewrite a
  factory table that is not exactly linear.
* **Copy of A.** Leaving A's high point copies A to B, C and D. This happens in "fresh" mode only, as in the
  reference.
* **Averaging.** On each step change, the wizard ignores 32 ticks. It then averages the ADC codes over 256 ticks.
* **Acceptance windows.** A zero more than 200 codes from the factory code is refused. A gain more than 10 % from
  the factory slope is refused. A single gain reading changes nothing.
* **Entry** ([R3](#r3)). The wizard opens on the settings in force, from `CALIBRATE` on the global settings page
  (D-054) or from the left encoder held at power-up (D-026). Aborting with the `up` + `down` chord restores them;
  "Save values?" stores the result.
* **Leaving** ([R-new-wizard-left](#r-new-wizard-left)). The left encoder's click aborts too, back to the page the wizard
  was opened from (D-new-encoder-switches): at once while nothing was measured, on a second click once a point was
  adjusted, a reading taken or a fresh start asked for. Anything else done in between stays in the wizard.

## 4. Why

* **Phazerville rather than Squares-and-Circles.** A familiar scheme makes the module approachable for its users.
  Squares-and-Circles calibrates the inputs better, but is less known. It remains the way out if the input gains
  diverge (§ 5).
* **A rather than B.** A single conversion, in the core, is tested once. Wherever a backend converts, it is this
  one, so it cannot diverge between backends; Rack and the browser simulator do not convert their outputs at all
  ([R4](#r4)). B changed less code, but each backend would have carried its own conversion and a state driven by the
  core. A's price, three backends to adapt, was paid once.
* **A shared factory calibration rather than one per backend** ([R1](#r1)). It is truer to D-002. An "ideal"
  converter would make the simulator diverge from the module precisely where calibration acts. On the outputs, Rack
  and the browser simulator accept that divergence since D-040 and D-064: they play the voices at their own rate, in
  millivolts ([R4](#r4)); the terminal simulator keeps the module's path.
* **Two points rather than octave-by-octave fine-tuning** ([R2](#r2)). The procedure stays short. The 11-point
  table keeps fine-tuning possible later, without changing the model.
* **A second click asked for rather than leaving at once** ([R-new-wizard-left](#r-new-wizard-left)). What was measured
  took a meter or a cable, and minutes; the chord, which takes two hands, still aborts at once.
* **32 ticks ignored before averaging** ([R2](#r2)). The outputs only take their new level on the next tick.
  Without this delay, the gain measurement is skewed.

## 5. What would change our mind

* Input gains clearly different from one channel to the next on the module. We would move to a gain per channel,
  Squares-and-Circles style, at the cost of a departure from Phazerville.
* Input noise that prevents a stable zero. We would lengthen the average.
* A measurable cost of the conversion in `oc-core` at D-023's rate. We would precompute.
* Outputs clearly non-linear between −3 V and +5 V. We would add octave-by-octave fine-tuning to the wizard.
* A need to hear a calibration's effect in Rack or the browser simulator. Their outputs would go through codes again
  ([R4](#r4)).

## Revisions

<a id="r0"></a>

### R0 — 2026-11-16: initial decision

Boundary A and Phazerville's model. Factory values planned per backend. Procedure outlined: low point, high point,
interpolation, octave-by-octave fine-tuning, "Start fresh?" at the start, "Save values?" at the end.

<a id="r1"></a>

### R1 — 2026-11-16, lot 4a: a single, shared factory calibration

* Replaces the per-backend factory values (firmware: constants in `board.rs`; simulator and Rack: an ideal
  converter) with `Calibration::FACTORY`, common to the three backends.
* Reason: the implementation showed that a single calibration, the module's, serves D-002 better.
* Measured effects:
  * the simulator's and Rack's inputs are quantised to 12 bits (≈ 2.44 mV: 1.000 V reads 1.001 V);
  * the input range becomes −3.333 V…+6.665 V instead of ±5 V;
  * the module's 0 V output moves from code 43 690 to code 40 984, ≈ 0.4 V apart before calibration;
  * two reference screens regenerated (`cv_passthrough`, `app_menu`), the diff explained by these two effects
    alone.

<a id="r2"></a>

### R2 — 2026-11-16, lot 4d: the wizard as implemented

* Fixes the wizard's 13 steps, controls and rules.
* Removes octave-by-octave fine-tuning from the wizard. The table still allows it.
* Adds the 32 ignored ticks before averaging. Without them, the end-to-end test (loopback OUT A → CV1) measured
  816 codes instead of 819 between 1 V and 3 V.
* Adds the entry through `SETUP`, in line with D-026.

<a id="r3"></a>

### R3 — 2026-12-06: the wizard opens on the settings in force (recorded on consolidation)

* Since D-054's revision of 2026-12-05 (bis), `CALIBRATE` is a line of the global settings page, no longer of
  `SETUP`.
* The wizard therefore opens on the settings in force, as from the power-up gesture, and no longer takes an unsaved
  draft of `SETUP` with it. Aborting restores the settings in force.
* The text in force had kept "from `SETUP`"; this revision records the change.
* Field 3 keeps the choices only; the steps and controls move to the root `README.md` and `wizard.rs`.

<a id="r4"></a>

### R4 — 2026-12-10: outputs played in millivolts in Rack and the browser (recorded on review)

* Field 3 said the three backends read and produce the same codes. Since D-040, Rack plays `Player`'s millivolts at
  its own rate and writes no DAC code; the browser simulator (D-064) does the same. The inputs still go through
  codes on every backend; the outputs go through the calibration on the module and in the terminal simulator only.
  Fields 1, 3, 4 and 5 and the header say so.
* `board.rs` became the `oc-board` crate (D-007); field 3 names it.
* Found by the code review of 2026-12-09 (issue #89).

<a id="r-new-wizard-left"></a>

### R-new-wizard-left — 2026-12-19: the left click leaves the wizard

* It did nothing there. It leaves, as on every page (D-new-encoder-switches), and asks first when something was measured:
  `PUSH L AGAIN TO LEAVE` on the bottom row.
* "Save values?" at `NO`, and that click, go back to `GLOBAL` when the wizard was opened from it.
