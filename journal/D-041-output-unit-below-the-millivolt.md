# D-041 — Output unit below the millivolt: integer microvolts, or `f32` volts for the audio path

| | |
|---|---|
| **Identifier** | D-041 |
| **Date** | 2026-12-06 (last revision, [R1](#r1)) |
| **Author** | Pascal Havé |
| **Status** | proposed |
| **Commits** | `68dc1f7` (this entry alone, no code) |
| **Relations** | would revise D-005 (the signal unit; its field 5, "tenths of a millivolt or DAC codes for fine tuning"); touches D-006 and D-027 (conversion by the calibration, already finer than a code), D-033 (`Params`, `Voice`), D-015 (the C ABI in `int32_t` millivolts); D-039 settled the bank's arithmetic, not this ([R1](#r1)); D-047 leaves its pitch rounding to this entry |

## 1. Context

D-005 chose the `i32` millivolt for the whole signal because it is "finer than the ADC's step (≈ 2.4 mV) and coarser
than the DAC's (≈ 0.14 mV)".

The first half still holds. At the inputs the millivolt loses nothing; the limit is the ADC (a measured noise of
±5 codes, ≈ 3 cents a code at 1 V/oct).

The second half had no consequence while the outputs carried control levels. Since the audio path (D-033) and the
Supersaw (D-037), it has two:

* **Pitch CV**: 1 mV ≈ 1.2 cents at 1 V/oct, where the DAC gives 0.17 cent. D-005's field 5 already flagged it.
  `MELODY` rounds a semitone to the nearest millivolt, ≤ 0.5 mV ≈ 0.6 cent (D-047, [R1](#r1)).
* **Audio**: rounding each sample to the millivolt leaves about 9 000 levels (−3 to +6 V) instead of the DAC's
  65 536, about 3 bits fewer. The rounding noise (≈ 1 mV / √12 ≈ 0.29 mV RMS) is fixed; what matters is the signal
  level beside it. For a sine (6.02 N + 1.76 dB):
  * at 1 V peak, ≈ 68 dB at the millivolt against ≈ 85 dB at the DAC code;
  * at 100 mV, ≈ 48 against ≈ 65 dB;
  * at 10 mV, some twenty levels in all (≈ 28 dB).

  Such low levels are common: `MULT` on `LEVEL` makes the Supersaw a VCA under an envelope (D-036, D-037), and every
  note's end goes through them.

Since D-039 was settled for `f32` (2026-11-21), the DSP blocks compute in `f32` and render rounded millivolts at
their edges (D-005); the rounding happens there and nowhere else in the audio path ([R1](#r1)).

Not measured: the analog noise floor of the module's output stage. If it is above the rounding to the millivolt, a
finer unit gains nothing audible.

## 2. Options considered

* **A — keep the millivolt** everywhere. No work; the limits above remain.
* **B — `i32` microvolts for everything that goes out** (±2 147 V of range): `Params` levels, the voice's samples,
  the input of `CvOutputCalibration::to_code`, and for consistency the converted inputs (one signal unit).
  * It keeps all that justified D-005: integers, exact conversions, `Eq` / `Hash` on `Params` (change detection),
    tests and reference screens compared for equality, determinism across backends. The calibration already
    resolves finer than a code (D-006); it only has to receive the precision.
  * Cost: a mechanical but wide change (`MilliVolts` in `platform`, `audio`, the applets, `modulation`, the tests,
    Rack's C ABI in `int32_t` millivolts and its C++ module), and overflows to review where a product of millivolts
    fitted in `i32`.
* **C — `f32` volts for the audio path only**: the voice renders `f32` samples that the calibration turns straight
  into a DAC code; control (inputs, held levels, `Params`) stays in millivolts.
  * Less code touched, and the DSP blocks already compute in `f32` (D-039): only the rounding at their edge would go
    ([R1](#r1)).
  * Cost: two output units side by side (a held level in millivolts, a sample in volts), a second input to the
    calibration, comparisons with a tolerance where audio is tested; the pitch CV stays at the millivolt.

## 3. Decision

Not settled. B is preferred, subject to the measurement; C is the alternative if B's work proves disproportionate,
or if only the audio matters.

To settle: `TESTING.md` 9.3h, not run yet. The noise floor of output A under `TONE` (a sine at 1 V, then at 100 mV),
against the rounding to the millivolt (≈ 0.29 mV RMS, ≈ 68 dB under a 1 V peak sine over 0 to 23.8 kHz):

* a floor ≈ 68 dB under the 1 V sine, the same in volts at 100 mV: the output is limited by the rounding; B or C
  gain up to ≈ 17 dB;
* a floor clearly above the rounding: the output is limited by the analog stage; A is enough for audio, and only the
  pitch CV still argues for B.

## 4. Why

* **B rather than A, if the floor allows.** The millivolt was never chosen for its fineness. The microvolt keeps the
  properties D-005 rested on while going below the DAC's step.
* **B rather than C.** B also settles the pitch CV, which C leaves at the millivolt, and keeps one unit and equality
  in tests.
* **C rather than B, if B costs too much.** C touches the audio path alone.

## 5. What would change our mind

* A recording interface whose own floor is not at least 15 dB under the one measured: the measurement settles
  nothing; another chain is needed, or a test firmware comparing both units by ear.
* B overflowing `i32` computations in the applets or the modulation to the point of needing `i64` everywhere: C
  becomes the reasonable way.

## Revisions

<a id="r0"></a>

### R0 — 2026-11-19: initial entry (proposed)

* Options A, B and C as above; B preferred subject to the measurement of `TESTING.md` 9.3h; nothing decided.
* D-039 was then a trial between an integer and an `f32` bank, and C was described as natural "if D-039 keeps
  `f32` for the DSP".

<a id="r1"></a>

### R1 — 2026-12-06: context brought up to date (recorded on consolidation)

* D-039 settled for `f32` on 2026-11-21, and D-005 was revised: DSP blocks compute in `f32` and render rounded
  millivolts at their edges. C's premise holds; this entry stays open.
* `MELODY` (D-047, 2026-11-26) rounds its pitch CV to the millivolt and leaves the question here.
* `TESTING.md` 9.3h has still not been run on the module.
