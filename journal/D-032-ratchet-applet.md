# D-032 — The Ratchet applet: bursts of triggers, trigger outputs on the DAC, inputs by choice

| | |
|---|---|
| **Identifier** | D-032 |
| **Date** | 2026-12-19 (last revision, [R-new-brst](#r-new-brst)) |
| **Author** | Pascal Havé |
| **Status** | adopted, revised |
| **Commits** | `3009f84` (this entry, plan); implementation in `19e4f3e` (`docs/plan/etape-6-ratchet.md`); revisions: see [R1](#r1) to [R5](#r5); [R-new-brst](#r-new-brst): branch `shared-sources`, step 28 |
| **Relations** | adds an applet to D-021; first musical use of C+ (D-023: 1 kHz, edges captured, D-019); outputs through D-027's calibration; screen through `gfx` / `text` (D-030); no floating point (D-005); inputs assigned through D-035, then D-036 and D-056; ports routed by D-046 and D-048; the user guide, `crates/oc-core/src/apps/ratchet/README.md` (D-063) |

## 1. Context

The first musical applet asked for: a **ratchet**. A trigger arrives on `TR1`; it is sent on, and followed by a
few triggers whose number (or "while the gate is high") and spread in time are set, with a probability, a sync to
`TR1`'s tempo and CV inputs by choice.

It sets conventions for the applets that follow: level and width of a trigger sent by the DAC, the shape of the
settings and their inputs, pages of settings, quantisation to the tick.

Needs that appeared later:

* the screen showed neither the page in view clearly nor the burst under way ([R2](#r2));
* inputs needed scaling, bounds and more than two effects ([R3](#r3), D-035);
* `SHAPE` was shown as octaves by the parameter model ([R4](#r4)).

## 2. Options considered

**Outputs:**

* A a copy of `TR1`, B the burst;
* an extra end-of-burst output;
* A and B identical.

**Spread of the repeats:**

* a first interval and a *ratio* of the last to the first, a shape (constant, linear, exponential, logarithmic)
  bending only the curve between those bounds;
* a shape that gives the direction (accelerate, slow down) and an intensity, as one signed value;
* two placements: from a first interval, or within a burst's span.

**CV inputs:**

* fixed modulation (`CV1` → count, `CV2` → interval, `CV3` → ratio);
* an input chosen per setting, which the setting follows or which adds to it;
* an assignment submenu per setting: input, scale, shift, bounds, effect ([R3](#r3), D-035).

**A new edge during a burst:**

* restarts it;
* ignored until the end.

**When the settings and inputs are read:**

* at the edge, held for the whole burst;
* continuously, during the burst.

## 3. Decision

**Ports** ([R5](#r5)):

* `CLOCK`, an input port on `TR1` by default;
* `THRU` on A: one trigger per clock edge;
* `BRST` on B: the repeats, with the clock trigger copied first when `PASSTHRU ON` (the default).
* C and D stay free for another applet; every port is routed like any applet's (D-046), and can be read by, or
  read, an instance's port (D-048).

**Triggers:** 5 V for 5 ms through the calibration (D-027), half the interval when repeats come closer, at least
1 ms.

**A new edge restarts the burst.** The settings, inputs included, are latched at the edge and hold for the whole
burst.

**Settings:** `COUNT` (1 to 32, or `GATE`: repeats while the clock is high, 64 at most), the time (`FIRST` or
`SPAN`), `SHAPE`, `PROB` on page 1; `PASSTHRU`, `SYNC`, `MODE` on page 2. Ranges, defaults and the panel are in the
guide.

**Placement**, two models kept side by side to be compared in use ([R1](#r1)), chosen by `MODE`:

* `FIRST`: a first interval, then intervals changing geometrically up to `FIRST × 2^SHAPE` for the last;
* `SPAN`: the N repeats at positions `k / (N + 1)` of a span, bent by `(2^(c x) − 1) / (2^c − 1)`,
  `c = 2 |SHAPE|` (slowing down) or its mirror (accelerating).
* A `GATE` burst takes its shape over eight reference repeats, then keeps changing at the same rate (`FIRST`) or
  keeps its last interval (`SPAN`).

**`SHAPE`** is one signed value, −3.0 to +3.0 in tenths, an abstract coding rather than a unit ([R4](#r4)): an
exponential curve at −3.0, a straight line (even) at 0, a logarithmic one at +3.0; below 0 the burst accelerates,
above 0 it slows down; the absolute value is the intensity.

**`PROB`** is each repeat's chance; neither `THRU` nor the copied trigger is subject to it. A repeat that does not
fire lets its time pass, so the others keep their places. The draw is a xorshift seeded the same at every start:
the same inputs replay the same bursts.

**Sync and tempo:**

* The clock's tempo is the mean of the last four intervals between rising edges, one trigger a beat, forgotten
  after 2 s without an edge (`oc_core::tempo`, shared with `MELODY` since D-047).
* With `SYNC ON`, the time becomes one of fifteen fractions of the clock's period; without a known tempo, the time
  in milliseconds.

**Inputs:** `COUNT`, the time, `SHAPE` and `PROB` each take an assignment, edited in the submenu of D-035; none is
assigned at start. The scales of `SET` and `ADD` are those of the guide's *CV inputs* table.

**Timing:** a repeat falls on the first tick at or past its time, the remainder carried to the next, so intervals
are quantised to the tick without drifting. Intervals are bounded to 2 ms – 2 s, `SPAN` to 8 s.

**Integer computation:** `log2` and `exp2` in 16.16 fixed point (`oc_core::fixed`, tables of 65 points), within a
few units of `f64` (`tests/fixed.rs`).

**Screen:** the page's settings as a list beside a scroll bar, the tempo in the title bar, and a timeline of the
burst at the bottom ([R2](#r2)); details in the guide.

## 4. Why

* **A copy and B the burst rather than an end-of-burst output or identical outputs.** Rejected at review.
* **A signed `SHAPE` rather than a first interval and a ratio bent by a named shape.** The ratio model was tried:
  its shapes could hardly be heard apart (same bounds, same direction, some fifteen milliseconds of difference).
* **Both placements rather than one.** They are kept to be compared in use; the trial on the module did not settle
  it ([R1](#r1)).
* **An input chosen per setting rather than fixed modulation.** Rejected at review; the per-setting choice became
  the assignment submenu of D-035 ([R3](#r3)).
* **Restart on a new edge rather than ignore it.** Rejected at review.
* **Settings latched at the edge rather than read during the burst.** Not recorded at the time; the signal in
  field 5 says when to revisit it.
* **Fixed-point `log2` / `exp2` rather than floating point.** `oc-core` stays free of floating point outside DSP
  blocks (D-005).
* **`SHAPE` as a curve rather than octaves** ([R4](#r4)). It is a coding of the curve, not a quantity; the time
  setting is the duration.

## 5. What would change our mind

* The trial in use will settle `MODE FIRST` against `SPAN`: keep one, both, or merge them.
* Bursts that sound uneven because of the 1 ms quantisation (short intervals, strongly accelerating shapes): a finer
  rate for the trigger path (D-023, option A).
* A pulse width that downstream modules miss: make it adjustable.
* A modulation that must act during the burst, not only at the edge: continuous sampling.

## Revisions

<a id="r0"></a>

### R0 — 2026-11-17: initial decision

* A an impulse per edge of `TR1`; B the burst, the input trigger copied first with `PASSTHRU ON`; C and D at 0 V.
  Triggers 5 V for 5 ms, half the interval when repeats come closer.
* A new edge restarts the burst; settings and inputs latched at the edge.
* `COUNT`, `FIRST` / `SPAN`, `SHAPE`, `PROB` on page 1; `PASSTHRU`, `SYNC`, `MODE` on page 2; left encoder picks,
  right encoder changes; `up` starts a burst by hand; an arrow ▲ / ▼ in the title bar shows the other page.
* The two placement models, the signed `SHAPE`, `PROB` with a seeded xorshift, `SYNC` fractions of `TR1`'s period,
  the tempo in BPM and the dotted line of the next expected trigger on the timeline.
* Inputs: each of the four burst settings takes `--`, `CV1=`..`CV4=` (follows) or `CV1+`..`CV4+` (adds), a click on
  the right encoder toggling what it turns. Scales: count +4 a volt; time 1 V/oct on the rate (100 ms for `FIRST`,
  400 ms for `SPAN` at 0 V when following); `SHAPE` +1.0 a volt; `PROB` +20 % a volt.
* Ticks quantise without drift; `oc_core::fixed` for `log2` / `exp2`.
* The ratio model, tried first, rejected (field 4).

<a id="r1"></a>

### R1 — 2026-11-18 (lot 6d): trial on the module

* `RATCHET` tried on the module, now on the audio path (outputs by DMA, D-033): correct.
* `MODE FIRST` and `SPAN` both kept for now; the choice stays open (field 5).

<a id="r2"></a>

### R2 — 2026-11-18: screen, scroll bar, the burst under way

The decision is unchanged; only the screen is.

* The title bar's arrow gives way to a scroll bar left of the settings: a dotted track the height of the four rows,
  a solid thumb on the part of the page shown; rows move 4 pixels right.
* The timeline shrinks to 15 pixels (rows 48 to 63); pages keep four settings, the options stay on page 2.
* During a burst the timeline shows the burst under way (its latched settings): a playhead above follows the time
  elapsed, sent triggers are drawn bold, repeats dropped by `PROB` shrink to a dot. Outside a burst, it previews
  the current settings.

<a id="r3"></a>

### R3 — 2026-11-18: inputs in a submenu (D-035)

* The input choice by click (`--`, `CVn=`, `CVn+` on the right encoder) gives way to an assignment submenu: input,
  live reading and bounds seen, scale, shift, adjustable bounds, effect `SET` / `ADD` / `MUL`.
* The scales of R0 stay those of `SET` (the former `=`) and `ADD` (the former `+`).

<a id="r4"></a>

### R4 — 2026-11-21: `SHAPE` is not in octaves

* The parameter model (D-043) showed `SHAPE` in `OCT`. `SHAPE` is an abstract coding, from exponential through
  linear at 0 to logarithmic, not a quantity in octaves; the time setting (`FIRST` or `SPAN`) is a duration in
  milliseconds or, with `SYNC ON`, a fraction of `TR1`'s period.
* Behaviour unchanged: the description, the README, the documentation of `ratchet` and `burst`, and the parameter
  model (no unit, signed) now say so. The time's CV input still halves it at each volt.

<a id="r5"></a>

### R5 — 2026-12-06: recorded on consolidation

Drifts between the text and the code, found when the entry moved to English:

* A burst by hand is a click on the left encoder, not `up`, since D-046 gave `up` and `down` to the panel
  (`527f0bc`, 2026-11-24).
* The outputs are ports, `THRU` on A and `BURST` on B by default, and the clock an input port, `CLOCK` on `TR1`;
  C and D are free for another applet rather than held at 0 V (D-046). The ports can be read by another instance,
  and `CLOCK` can read another instance's port (D-048).
* The tempo is computed in `oc_core::tempo`, shared with `MELODY` (D-047, 2026-11-26), not inside the applet.
* The assignments live in the host's pool, not in the applet (D-056); `RATCHET` keeps only its submenu.

<a id="r-new-brst"></a>

### R-new-brst — 2026-12-19: the port `BURST` is named `BRST`

* An output's name has four letters at most (D-048, its revision of the same day). The probe's action, which starts a
  burst by hand, stays `BURST`.
