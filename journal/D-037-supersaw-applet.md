# D-037 — Supersaw applet: seven PolyBLEP sawtooths, one oscillator bank shared by the outputs

| | |
|---|---|
| **Identifier** | D-037 |
| **Date** | 2026-12-19 (last revision, [R-new-no-jack](#r-new-no-jack)) |
| **Author** | Pascal Havé |
| **Status** | adopted, revised |
| **Commits** | `69e54f3` (ADR, plan `docs/plan/etape-8-supersaw.md`); implementation in the lots of step 8 (`d1aaa57`, `3502881`) and step 9; revisions: see [R1](#r1) to [R8](#r8); [R-new-left-right](#r-new-left-right), [R-new-no-jack](#r-new-no-jack): branch `shared-sources`, step 28 |
| **Relations** | the first oscillator on D-033's audio path; adds an applet to D-021; its inputs through D-036's `oc_core::modulation` ([R1](#r1)); computed in `f32` since D-039 ([R7](#r7)); a generator of D-044 ([R6](#r6)), its DSP in `oc-dsp`; outputs through D-027's calibration; ports routed by D-046; `SHAPE`, `WIDTH`, `NOTE` and `LEVEL` shared with `ACIDITY` (D-051, D-052); the study in `docs/audio/` |

## 1. Context

The study in `docs/audio/` (step 2) is where the audio path started: the rack the module plays in has no playable
supersaw (seven detuned sawtooths around one pitch, in the manner of the JP-8000). The audio path exists since step 7
(D-033): the DAC fed by DMA at 47 619 Hz, a `Voice` in the DMA's interrupt, `audio` about 3.4 µs out of 21 µs under
`TONE`. The applet was asked for on 2026-11-18.

Facts for this choice:

* `Voice` then rendered, for each lane, a held level or a tone with a 32-bit phase; it recomputed its steps when the
  parameters changed, never per sample;
* a stereo supersaw spreads the **same** seven oscillators over two outputs: one state per lane is not enough;
* Adam Szabo's reverse engineering (*How to Emulate the Super Saw*, 2010) gives the detune curve (a polynomial of
  degree 11 on the knob), the relative offsets of the seven voices at full detune (−0.110 02 to +0.107 45), the two
  mix laws (centre `−0.553 66 x + 0.997 85`, sides `−0.737 64 x² + 1.284 1 x + 0.044 372`) and the high-pass tuned on
  the fundamental;
* PolyBLEP corrects the ramp's jump over ±1 sample: 30 to 40 dB less aliasing (study, § 9);
* the output stage (OPA2172, a pole near 72 kHz) does not filter the reconstruction images (study, § 10): no quality
  of computation removes them, an external low-pass remains the remedy;
* the outputs are not centred on 0 V: they reach −3 V below and +6 V above ([R2](#r2));
* on the module, an unplugged CV input reads a few millivolts of noise (±5 codes), which Rack does not ([R1](#r1)).

## 2. Options considered

**Outputs:**

* A the sum of the seven voices, B–D free;
* **A and B in stereo, C a sub-octave**;
* two independent supersaws.

**Controls:**

* **note, detune and mix apart**;
* detune alone, the mix tied to it by Szabo's law.

**Anti-aliasing:**

* **PolyBLEP alone, ×4 oversampling if listening asks for it**;
* ×4 from the start;
* both, switchable with the naive sawtooth.

**Shape in `oc-core`:**

* seven more `Saw` tones per lane (no mix laws, no high-pass, no stereo sharing);
* a new channel that carries the whole supersaw (two banks for A and B, kept in phase by construction);
* **an oscillator bank shared by the voice**, described once in the parameters, and outputs that each read a part of
  it.

**Computation:**

* integer, as the rest of the signal (D-005), the first choice;
* **`f32`**, the M7 having a floating-point unit ([R7](#r7), D-039).

**How the inputs move the settings** ([R1](#r1)):

* added without threshold, CV2 to the detune and CV3 to the mix, the first choice;
* a presence threshold (D-024);
* **each setting takes its input through D-036's shared submenu**, as `RATCHET`'s do.

**Against clipping on the outputs' 3 V side** ([R2](#r2)):

* cap `LEVEL` near 1.1 V;
* `LEVEL` as the peak of the sum (divide by Σg rather than √(Σg²));
* offset the sum towards +1.5 V;
* **invert the polarity: falling sawtooths**.

**Waveform** ([R4](#r4), [R5](#r5)):

* sawtooths only;
* **a blend from sawtooth to pulse (`SHAPE`), the pulse's width set apart (`WIDTH`)**, after the *Shape* setting of
  Acid Rain Technology's Ripsaw.

## 3. Decision

The applet's usage (settings, ranges, defaults, screen, probe) is in its guide,
[`crates/oc-core/src/apps/supersaw/README.md`](../crates/oc-core/src/apps/supersaw/README.md).

**Outputs:** three audio ports, `L` (A by default), `R` (B) and `SUB` (C), each routed to a jack or off
(D-046); D is left free.

* `STEREO OFF` (at start): `L` and `R` carry all seven voices.
* `STEREO ON`: the centre voice on both, the six others split, a wide, a middle and a narrow one on each side, of
  mixed signs (left: −0.110, −0.020, +0.062; right: −0.063, +0.020, +0.107).
* `SUB`: a PolyBLEP sawtooth an octave below, without the high-pass, at the same level.
* A part routed to no jack is not prepared (D-046).

**The bank:**

* One oscillator bank per instance, read by the outputs as parts: `Mono`, `Left`, `Right`, `Sub`. It is the supersaw
  generator of D-044 ([R6](#r6)); its DSP lives in `oc_dsp::supersaw` and the applet re-exports it
  (`apps::supersaw::dsp`, [R8](#r8)).
* Seven free-running 32-bit phases (no reset on a note, as the JP-8000), seeded at fixed, spread values: two voices
  never start in phase, and tests stay deterministic. Voice `i` runs at `f0 (1 + offset_i × detune(x))`.
* Detune: Szabo's curve as a 65-point table in 16.16, interpolated ([R8](#r8)); the polynomial is evaluated only in
  the tests, which bound the table's error. Mix: Szabo's two laws in 1.15.
* PolyBLEP on each sawtooth, by a multiplication by `1/dt` computed when the parameters change: no division per
  sample.
* High-pass: one pole, cut-off at the fundamental, coefficient `1 / (1 + 2π f/fs)`; on `Mono`, `Left` and `Right`,
  not on `Sub`.
* Level: the sum is divided by `√(g_c² + n g_s²)` (n = 6 in mono, 3 per side), so the perceived level hardly depends
  on the mix. `LEVEL` is the peak of one sawtooth, 0 to 3 V.
* Every part is a **falling** sawtooth ([R2](#r2)).
* `SHAPE` blends each voice from a sawtooth into a pulse, `saw(t) − s · saw(t − w)`, `WIDTH` setting `w` from a
  square (50 %) down to 5 % of the period; a loudness factor (`shape_loudness`) keeps the volume about the same over
  the course ([R4](#r4), [R5](#r5)). `SUB` stays a sawtooth.
* Everything that depends on the parameters alone is prepared when they change (D-040).
* The oscillator computes in `f32` with integer phases (D-039, [R7](#r7)); the preparation (detune curve, gains,
  normalisers) stays in integers.

**Anti-aliasing:** PolyBLEP alone; the ×4 oversampling is not done, on measurement ([R1](#r1)).

**Inputs** ([R1](#r1)): every setting but `STEREO` takes an input through `oc_core::modulation`'s submenu, none at
start ([R-new-no-jack](#r-new-no-jack)), so that an unplugged input moves nothing. The assignments are kept in the host's pool (D-056) and saved in the patch (D-050,
[R8](#r8)).

**Measurement:** `cargo probe stats` (`audio`, `voice`) on the module, listening, and on the host the `aliasing`
example, which renders the real bank and separates by FFT each voice's harmonics from what folded back.

## 4. Why

* **A and B in stereo, C a sub-octave, rather than A alone or two supersaws.** Chosen at review; no reason against
  the other two was recorded. One bank feeds every output it carries.
* **Note, detune and mix apart rather than the mix tied to the detune.** Chosen at review; the reason was not
  recorded at the time.
* **PolyBLEP alone rather than ×4 from the start.** ×4 only if aliasing is heard; measured instead ([R1](#r1)):
  below 10 kHz, what folds back stays at −45 dB or less below the harmonics from C2 to C8 (−57 dB up to C5); the
  strongest folded lines (−22 dBc at C8) all lie between 20 and 23.8 kHz.
* **A shared bank rather than seven tones per lane or a channel per supersaw.** Seven tones per lane have no mix laws,
  no high-pass and no stereo sharing; two banks for A and B would have to be kept in phase. One bank renders once per
  sample whatever the number of outputs that read it.
* **`f32` rather than integer.** Integer was chosen first without measurement; measured on the module, `f32` costs
  less and is as precise (D-039, [R7](#r7)).
* **Inputs through the shared submenu rather than added without threshold, or a presence threshold.** On the module,
  the screen "fidgeted" at high detune: the unplugged inputs' noise (CV1 −22 to +12 mV, CV2 −17 to +7, CV3 −22 to +7)
  was added to the detune and the mix, on the steepest part of Szabo's curve. An input not chosen touches nothing,
  where a threshold (D-024) was rejected at review.
* **Falling sawtooths rather than a capped `LEVEL`, a level as the peak of the sum, or an offset sum** ([R2](#r2)).
  The high-pass turns each rising sawtooth's jump into a deep spike towards −3 V, the side with 3 V of room; inverted,
  the spike goes towards +6 V. The ear does not hear the absolute polarity of a periodic sound: the spectrum is the
  same, and so are the `aliasing` example's tables. The highest level without clipping went from 1.00 V to 2.01 V.
  * A capped `LEVEL` (about 1.1 V) gives a weak output (about −13 dB rms under a ±5 V Eurorack sawtooth).
  * `LEVEL` as the peak of the sum makes the volume depend on the mix (about −8 dB at mix 100 % under mix 0 %).
  * An offset sum gains only +3.5 dB, puts a DC component on an audio output, and clicks at each change of applet.
* **`LEVEL` kept up to 3 V rather than capped at 2 V** ([R2](#r2)). Listened to after the inversion, the former
  worst case (`C3-mix0-3V-ab.wav`) was judged very correct, and a 2 V cap over-protective. At 3 V, rare peaks
  (0.05 % of samples at C4, mix 50 %) touch the +6 V bound, with no measurable distance from the ideal.
* **A blend `saw(t) − s · saw(t − w)` rather than sawtooths only** ([R4](#r4), [R5](#r5)). Asked for after the
  Ripsaw's *Shape*. It is exactly the blend of a sawtooth and a pulse of the same peak, and each term being corrected
  by PolyBLEP, the blend stays band-limited at any `s`. The shift costs one addition to the phase. At `SHAPE` 0 and
  `WIDTH` 50 % the bank is bit for bit what it was before.
* **The shift taken backwards (`t − w`) rather than forwards** ([R5](#r5)). The same pulse, but its narrow part comes
  out upwards, where the outputs have 6 V of room: the highest level without clipping is 1.55 V at 25 % rather than
  1.23 V.
* **`WIDTH` down to 5 % rather than lower.** Below, a pulse has so little power that keeping its loudness would
  raise the rounding with it.

## 5. What would change our mind

* Aliasing heard high on the keyboard: ×4 oversampling and a decimation filter, in the bank, for all its parts.
* An interrupt that no longer holds its period: computation in blocks (D-042).
* Disturbing reconstruction images: nothing in the computation, an external low-pass.
* A mono output found too poor with `STEREO ON`: mix part of the other side's voices in.
* Clipping heard at 3 V in a case the `aliasing` example does not measure (another note, a fast modulation of
  `DETUNE` or `MIX`): cap `LEVEL` at 2 V ([R2](#r2)).
* Another output stage (another build with other bounds): measure again, the bounds coming from
  `calibration::CV_OUT_MIN_MV` and `CV_OUT_MAX_MV` ([R2](#r2)).

## Revisions

<a id="r0"></a>

### R0 — 2026-11-18: initial decision

* A and B in stereo, C a sub-octave, D at 0 V; note, detune and mix apart; PolyBLEP first, ×4 only if aliasing is
  heard.
* One bank in `oc_core::audio`: `Params` carried, beside the four channels, a `Supersaw` (frequency, detune, mix,
  peak level), read by a channel `Channel::Supersaw(Part)`; one bank only, a second shared engine to generalise into
  a choice of engine.
* All in integers: ramp in 1.15, PolyBLEP correction in 16.16 by an inverse `2^48 / dt`, high-pass with a 64-bit
  state. The entry said the detune table had 33 points; it had 65 from its first commit ([R8](#r8)).
* Applet `SUPERSAW` at the end of `AppId`: `NOTE` (C1 to C8, A2 at start), `DETUNE` and `MIX` (50 % at start),
  `LEVEL` (0 to 3 V, 1 V at start), `STEREO`. CV1 added to the note in V/oct, CV2 to the detune and CV3 to the mix
  at 20 % per volt, CV4 free. The menu lost its empty line above `SETUP`.

<a id="r1"></a>

### R1 — 2026-11-18: inputs assignable through `oc_core::modulation` (D-036); ×4 settled on measurement

* On the module, the screen fidgeted at high detune: unplugged inputs' noise moved the detune and the mix. Rather
  than a presence threshold (D-024), the settings take their input through D-036's shared submenu, as in
  `RATCHET`.
* `NOTE`, `DETUNE`, `MIX` and `LEVEL` each take an input, `STEREO` none; at start, only `NOTE` (`CV1`, `ADD`). The
  noise of `CV1` stays on the note while it is assigned (about ±14 cents measured), left to input filtering.
* Effects: `NOTE` at one volt per octave (`SET` from C4 at 0 V, `MUL` scales the frequency, 5 V leaving it);
  `DETUNE` and `MIX` at 20 % per volt; `LEVEL` 0 to 3 V over 0 to 5 V, a VCA under `MUL`.
* Lot 8c′: an objective measurement was preferred to the ear. The `aliasing` example measured the folding
  (field 4): ×4 oversampling (lot 8d) is not done. The same measurement showed the sum clipped at −3 V beyond about
  1.1 V of `LEVEL`, settled by [R2](#r2).
* The assignments were not saved, as `RATCHET`'s (D-035); they are since D-050 ([R8](#r8)).

<a id="r2"></a>

### R2 — 2026-11-18: falling sawtooths against clipping (lot 8c″)

* Measured: over every note, detune and mix measured, the highest level without clipping was 1.00 V (worst case C5,
  detune 100 %, mix 50 %); at 3 V, 2.9 % of samples clipped at C4 (mix 50 %), 6.3 % at mix 0 %.
* Cause: the outputs span −3 V to +6 V, and the high-pass turns a rising sawtooth's jump into a deep spike downwards;
  at 1 V of `LEVEL`, the worst sum spans +0.8 V to −2.8 V.
* Options: cap `LEVEL`, `LEVEL` as the peak of the sum, offset the sum, invert the polarity (field 2). The inversion
  was found while checking the WAV pairs, which showed the peaks at −8.4 V against +2.4 V at 3 V.
* Decided: `Mono`, `Left`, `Right` and `Sub` are falling sawtooths; `LEVEL` keeps 3 V. Measured after: highest level
  without clipping 2.01 V; C4, detune 100 %, mix 0 / 50 / 100 %: 3.44 / 2.51 / 2.47 V (from 1.72 / 1.25 / 1.23 V);
  clipped samples at 3 V, C4, mix 50 %: 0.05 % (from 2.9 %); distance from the ideal at 3 V back to that without
  clipping.

<a id="r3"></a>

### R3 — 2026-11-19: settings on two pages, with `RATCHET`'s scroll bar

* With `CALC` (D-039), six settings no longer fitted beside the voice spread drawing. The settings without an input
  (`STEREO`, `CALC`) moved to page 2, with `gfx::controls::scroll_bar`, taken out of `RATCHET` for the purpose
  (D-030). Reference scenario `supersaw_page2`.

<a id="r4"></a>

### R4 — 2026-11-19: `SHAPE`, from sawtooth to square

* After the *Shape* setting of Acid Rain Technology's Ripsaw: each voice becomes `saw(t) − s · saw(t + ½)`, exactly
  `(1 − s) · saw + s · square`, band-limited at any `s`. The second sawtooth is computed only when `s` is not zero.
* Loudness: a voice's power is `(1 + s + s²) / 3` against 1/3 for the sawtooth; the root of the ratio
  (`shape_loudness`) enters the setup's normalisers (D-040).
* `SHAPE` on page 1, sawtooth at start, an input as `DETUNE` and `MIX`; a pictogram draws two periods of the played
  waveform. The sub-octave stays a sawtooth.
* Measured: folding below 10 kHz ≤ −44 dB as a square; highest level without clipping 2.01 V as a sawtooth, 1.49 V
  as a square; `LEVEL` keeps 3 V. Cost: one more corrected sawtooth per voice (37 → 48 ns per sample on the host).
* Written in both banks, D-039 being unsettled then.

<a id="r5"></a>

### R5 — 2026-11-19: `WIDTH`, the pulse's width

* The second sawtooth is shifted by `w`, 5 to 50 % of the period, taken backwards: `saw(t) − s · saw(t − w)`.
  `w` and `1 − w` give the same timbre, inverted, so 50 % is the other end of the course.
* Loudness: a voice's power becomes `(1 − s)² / 3 + 4 s w (1 − w)`; at 50 % the bank is bit for bit what it was.
* `WIDTH` on page 1 after `SHAPE`, square at start, an input over its course on 0 to 5 V; `LEVEL` moved to page 2
  with `STEREO` and `CALC` (to keep the voice spread on two rows). The `SHAPE` pictogram follows
  the width.
* Measured: at 5 %, folding below 10 kHz ≤ −46 dB up to C7, −33 to −37 dB at B7 and C8. The example now measures
  the headroom at 250 mV.

<a id="r6"></a>

### R6 — 2026-11-21: the bank in the applet (D-044)

* The bank leaves `oc_core::audio::supersaw` for the applet, behind the generator `SupersawBank`; the parts and their
  outputs become parameters of that generator (`SupersawParams`). Samples bit for bit the same.
* The signal "a second shared audio engine: a choice of engine in `Params`" is answered by D-044's generators and
  no longer applies.
* Since then: the generator is `SupersawGenerator` (D-039, revision of 2026-11-25) and the DSP lives in
  `oc_dsp::supersaw` ([R8](#r8)).

<a id="r7"></a>

### R7 — 2026-11-21: the bank in `f32` (D-039)

* The integer bank is removed: `SUPERSAW` runs on its `f32` bank with integer phases, cheaper on the module and as
  precise (D-039). Voices, Szabo's curves, parts, high-pass, `SHAPE` and `WIDTH` unchanged; the `CALC` setting goes,
  page 2 holds `LEVEL` and `STEREO`.

<a id="r8"></a>

### R8 — 2026-12-06: recorded on consolidation

Drifts between the text and the code, found on consolidation:

* The detune table has 65 points, not 33, since its first commit (`d1aaa57`, lot 8a).
* The DSP moved to `oc_dsp::supersaw`, compiled for speed (D-044 and D-038, revisions of 2026-11-26); the applet
  re-exports it as `apps::supersaw::dsp`. Its types are `Coefficients` and `Oscillator` (D-039, revision of
  2026-11-25).
* The assignments are kept in the host's pool (D-056) and saved in the patch (D-050), no longer "not saved".
* The outputs are three routed ports, `L/MONO`, `R/MONO` and `SUB` (D-046); D is free rather than held at 0 V, and a
  port routed nowhere is not prepared.
* `NOTE`, `LEVEL`, `SHAPE` and `WIDTH` are the shared settings of `apps::common` (D-052), `SHAPE` and `WIDTH` shared
  with `ACIDITY` (D-051).
* `SUPERSAW` sits in the menu's `SOUND` column (D-021, revision of 2026-11-26), no longer at the end of a list above
  `SETUP`.

<a id="r-new-left-right"></a>

### R-new-left-right — 2026-12-19: the ports `L/MONO` and `R/MONO` are named `L` and `R`

* An output's name has four letters at most (D-048, its revision of the same day). That either one carries the whole bank
  with `STEREO OFF` is the guide's to say.

<a id="r-new-no-jack"></a>

### R-new-no-jack — 2026-12-19: `NOTE` starts without an input

Asked for on use. `NOTE` took `CV1` in `ADD` at start, as an oscillator's V/oct jack. The module's inputs are shared by
four applets and by the cells, and a pitch comes as often from a port (`1:NOTE`) as from a jack: the input is given when
it is wanted, like every other. An unplugged `CV1` no longer moves the pitch either ([R1](#r1) measured about ±14
cents).
